//! Takes pictures of a window. They stay in memory.

use core_foundation::array::{CFArray, CFArrayRef};
use core_foundation::base::{CFType, TCFType};
use core_foundation::dictionary::CFDictionary;
use core_foundation::number::CFNumber;
use core_foundation::string::CFString;
use enchant_core::action::Point;
use enchant_core::models::symbols::Shape;
use enchant_core::view::Rect;
use image::codecs::png::PngEncoder;
use image::imageops::{FilterType, overlay, resize};
use image::{ExtendedColorType, ImageEncoder, Rgba, RgbaImage};
use screencapturekit::prelude::*;
use screencapturekit::screenshot_manager::{CGImageExt, SCScreenshotManager};
use std::cmp::Reverse;
use std::collections::HashMap;
use std::fmt;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::thread::sleep;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub enum CaptureError {
    /// The person has not allowed screen recording.
    NotAllowed,
    /// The app in front has no window, or only hidden ones.
    NoWindow,
    Failed(String),
}

impl fmt::Display for CaptureError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::NotAllowed => f.write_str(
                "Veronica may not see the screen yet. Allow it in System Settings, \
                 Privacy & Security, Screen & System Audio Recording, then try again.",
            ),
            Self::NoWindow => f.write_str("I could not find it, and there is no open window to look in."),
            Self::Failed(why) => write!(f, "The screen could not be captured: {why}"),
        }
    }
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
    fn CGMainDisplayID() -> u32;
    fn CGWindowListCopyWindowInfo(which: u32, relative_to: u32) -> CFArrayRef;
}

/// The layer of open menus, which is `kCGPopUpMenuWindowLevel`.
const MENUS: f64 = 101.0;
const ON_SCREEN: u32 = 1 << 0;
const NOT_THE_DESKTOP: u32 = 1 << 4;

/// With this many pixels the model finds roughly where things are, in 0.8 s. A whole screen has
/// four times as many, takes 4.3 s, and shows small icons no better than a close-up does.
const ENOUGH: f64 = 520_000.0;
/// How many pixels a close-up has for each point.
const SHARP: f64 = 1.5;

struct Picture {
    /// RGBA.
    pixels: Vec<u8>,
    width: usize,
    height: usize,
    /// How many pixels there are for each point.
    scale: f64,
    /// Where the window is on the screen.
    frame: Rect,
}

/// The window to take a picture of.
pub struct Wanted<'a> {
    pub app_id: &'a str,
    pub title: &'a str,
    /// Where it was when it was read.
    pub place: Option<Rect>,
    /// Never a picture of a window with another title than these, if there are any. For tests.
    pub only: &'a [String],
}

impl Wanted<'_> {
    /// Which of the windows of its app it is. Titles can change at any moment, for example with every
    /// song, and two windows can have the same one. So its place counts more.
    fn among(&self, windows: &[(String, Rect)]) -> Option<usize> {
        let same = |a: f64, b: f64| (a - b).abs() < 1.0;
        let here = |at: &Rect| {
            self.place.as_ref().is_some_and(|place| {
                same(at.x, place.x)
                    && same(at.y, place.y)
                    && same(at.width, place.width)
                    && same(at.height, place.height)
            })
        };
        let fits = |(title, at): &(String, Rect)| (here(at), title == self.title);
        (0..windows.len())
            .filter(|i| self.only.is_empty() || self.only.contains(&windows[*i].0))
            .filter(|i| fits(&windows[*i]) != (false, false))
            // The first one, if several fit as well.
            .min_by_key(|i| Reverse(fits(&windows[*i])))
    }
}

/// In 2 of 200 pictures macOS did not have the window, although it was there. It is not known why, so
/// it looks a few times more, and says what it did find.
const TRIES: usize = 5;
const BREATH: Duration = Duration::from_millis(50);

/// The window and its place, or why it is not there.
fn find(wanted: &Wanted) -> Result<Result<(SCWindow, Rect), CaptureError>, CaptureError> {
    let content = SCShareableContent::get().map_err(failed)?;
    let mut windows = content.windows();
    let its = |w: &SCWindow| {
        let app = w.owning_application();
        app.is_some_and(|app| app.bundle_identifier() == wanted.app_id)
    };
    windows.retain(its);
    let all = windows.len();
    windows.retain(SCWindow::is_on_screen);
    let about = |w: &SCWindow| {
        let area = w.frame();
        let place = Rect {
            x: area.origin.x,
            y: area.origin.y,
            width: area.size.width,
            height: area.size.height,
        };
        (w.title().unwrap_or_default(), place)
    };
    let places: Vec<_> = windows.iter().map(about).collect();
    if places.is_empty() {
        return Ok(Err(CaptureError::NoWindow));
    }
    let Some(which) = wanted.among(&places) else {
        let titled = places.iter().filter(|(title, _)| title == wanted.title).count();
        return Ok(Err(failed(format!(
            "the window was not found: {all} of this app, {} on the screen, {titled} with this title",
            places.len()
        ))));
    };
    Ok(Ok((windows.swap_remove(which), places[which].1)))
}

/// A picture of one window and nothing else, as sharp as you like. The screen itself has 2 pixels
/// for each point.
///
/// `scale` gets the size of the window first, because that may decide how sharp it should be.
fn picture(wanted: &Wanted, scale: impl Fn(&Rect) -> f64) -> Result<Picture, CaptureError> {
    // Asking for the display connects us to the screen. Without that, macOS stops the program.
    // SAFETY: these take no arguments and can be called at any time.
    let (allowed, _) = unsafe { (CGPreflightScreenCaptureAccess(), CGMainDisplayID()) };
    if !allowed {
        // Puts Veronica in the System Settings list, where the person decides.
        // SAFETY: as above.
        unsafe { CGRequestScreenCaptureAccess() };
        return Err(CaptureError::NotAllowed);
    }
    let mut tries = 0;
    let (window, frame) = loop {
        match find(wanted)? {
            Ok(found) => break found,
            Err(_) if tries < TRIES => {
                tries += 1;
                sleep(BREATH);
            }
            Err(why) => return Err(why),
        }
    };
    let filter = SCContentFilter::create()
        .with_window(&window)
        .build()
        .map_err(failed)?;
    let scale = scale(&frame);
    let (width, height) = (frame.width * scale, frame.height * scale);
    let settings = SCStreamConfiguration::new()
        .with_width(width as u32)
        .with_height(height as u32)
        .with_shows_cursor(false)
        .with_ignores_shadows_single_window(true)
        .map_err(failed)?;
    let picture = SCScreenshotManager::capture_image(&filter, &settings).map_err(failed)?;
    Ok(Picture {
        pixels: picture.rgba_data().map_err(failed)?,
        width: width as usize,
        height: height as usize,
        scale,
        frame,
    })
}

/// A picture of a whole window as RGBA pixels, with this many of them for each point.
pub fn window(wanted: &Wanted, scale: u32) -> Result<(Vec<u8>, Rect), CaptureError> {
    let picture = picture(wanted, |_| scale.into())?;
    Ok((picture.pixels, picture.frame))
}

/// The picture of one small part of a window.
pub struct Icon {
    /// RGBA.
    pixels: Vec<u8>,
    width: usize,
    height: usize,
    /// The colour of the button it is on.
    button: [u8; 3],
}

impl Icon {
    /// Only the part that is drawn on, without the empty button around it. `None` if it is all empty.
    fn drawing(self) -> Option<Self> {
        let pixel =
            |i: usize| -> [u8; 3] { [self.pixels[4 * i], self.pixels[4 * i + 1], self.pixels[4 * i + 2]] };
        let mut often: HashMap<[u8; 3], usize> = HashMap::new();
        for i in 0..self.width * self.height {
            *often.entry(pixel(i)).or_default() += 1;
        }
        let (button, _) = often.into_iter().max_by_key(|(shade, times)| (*times, *shade))?;
        // Buttons are often round, so the page around it shows in the corners.
        let page = pixel(0);
        let differs =
            |a: [u8; 3], b: [u8; 3]| (0..3).map(|i| usize::from(a[i].abs_diff(b[i]))).sum::<usize>() > EMPTY;
        let drawn: Vec<(usize, usize)> = (0..self.width * self.height)
            .filter(|i| differs(pixel(*i), button) && differs(pixel(*i), page))
            .map(|i| (i % self.width, i / self.width))
            .collect();
        let from_side = |&(x, y): &(usize, usize)| x.min(y).min(self.width - 1 - x).min(self.height - 1 - y);
        // Many buttons have a line around them. Inside of it, nothing is drawn all the way round.
        let mut around = vec![false; self.width.min(self.height) / 2 + 1];
        drawn.iter().for_each(|spot| around[from_side(spot)] = true);
        let edge = around.iter().position(|drawn| !drawn).unwrap_or(0);
        let inside: Vec<_> = drawn.iter().filter(|spot| from_side(spot) > edge).collect();
        let shown = if inside.is_empty() {
            drawn.iter().collect()
        } else {
            inside
        };
        let left = shown.iter().map(|(x, _)| *x).min()?;
        let right = shown.iter().map(|(x, _)| x + 1).max()?;
        let top = shown.iter().map(|(_, y)| *y).min()?;
        let bottom = shown.iter().map(|(_, y)| y + 1).max()?;
        let line = |y: usize| &self.pixels[4 * (y * self.width + left)..4 * (y * self.width + right)];
        Some(Self {
            pixels: (top..bottom).flat_map(line).copied().collect(),
            width: right - left,
            height: bottom - top,
            button,
        })
    }

    /// What is drawn on a button. `None` if it is empty.
    pub fn new(pixels: Vec<u8>, width: usize, height: usize) -> Option<Self> {
        let button = [255; 3];
        let icon = Self {
            pixels,
            width,
            height,
            button,
        };
        icon.drawing()
    }

    pub fn shape(&self) -> Option<Shape> {
        Shape::of(&self.pixels, self.width, self.button)
    }

    /// The same picture always has the same number.
    pub fn look(&self) -> u64 {
        let mut look = DefaultHasher::new();
        (&self.pixels, self.width).hash(&mut look);
        look.finish()
    }

    /// On white, as a PNG.
    pub fn png(&self) -> Result<Vec<u8>, CaptureError> {
        let mut shown = RgbaImage::from_pixel(CELL, CELL, Rgba([255; 4]));
        let (width, height) = (self.width as u32, self.height as u32);
        let drawing = RgbaImage::from_raw(width, height, self.pixels.clone());
        if let Some(drawing) = drawing.filter(|_| width > 0 && height > 0) {
            let inside = f64::from(CELL - 2 * ROOM);
            let scale = (inside / f64::from(width.max(height))).min(LARGER);
            let size = |pixels: u32| ((f64::from(pixels) * scale).round() as u32).max(1);
            let drawing = resize(&drawing, size(width), size(height), FilterType::CatmullRom);
            let (left, top) = ((CELL - drawing.width()) / 2, (CELL - drawing.height()) / 2);
            overlay(&mut shown, &drawing, left.into(), top.into());
        }
        let mut png = vec![];
        PngEncoder::new(&mut png)
            .write_image(&shown, CELL, CELL, ExtendedColorType::Rgba8)
            .map_err(failed)?;
        Ok(png)
    }
}

/// How large the picture of an icon is, in pixels, with the room around it.
const CELL: u32 = 84;
const ROOM: u32 = 14;
/// Icons are made this many times larger at most.
const LARGER: f64 = 3.0;
/// Colours that differ less than this, over red, green and blue together, belong to an empty button.
const EMPTY: usize = 48;

/// What is drawn at these places on the screen, from one sharp picture of the window.
pub fn icons(wanted: &Wanted, places: &[Rect]) -> Result<Vec<Option<Icon>>, CaptureError> {
    let picture = picture(wanted, |_| 2.0)?;
    let icon = |place| {
        let (pixels, width, height) = picture.cut(place);
        Icon::new(pixels, width, height)
    };
    Ok(places.iter().map(icon).collect())
}

/// The whole window as a PNG, small enough for the model to read quickly, and where the window is.
pub fn whole(wanted: &Wanted) -> Result<(Vec<u8>, Rect), CaptureError> {
    let small = |frame: &Rect| (ENOUGH / (frame.width * frame.height)).sqrt().min(1.0);
    let picture = picture(wanted, small)?;
    Ok((picture.png(None)?, picture.frame))
}

/// One part of the window as a sharp PNG. `part` is a place on the screen.
pub fn close_up(wanted: &Wanted, part: &Rect) -> Result<Vec<u8>, CaptureError> {
    picture(wanted, |_| SHARP)?.png(Some(part))
}

impl Picture {
    fn png(&self, part: Option<&Rect>) -> Result<Vec<u8>, CaptureError> {
        let (pixels, width, height) = match part {
            Some(part) => self.cut(part),
            None => (self.pixels.clone(), self.width, self.height),
        };
        let mut png = vec![];
        PngEncoder::new(&mut png)
            .write_image(&pixels, width as u32, height as u32, ExtendedColorType::Rgba8)
            .map_err(failed)?;
        Ok(png)
    }

    /// The pixels of one part of the screen, and how many there are across and down. Never more
    /// than there is.
    fn cut(&self, part: &Rect) -> (Vec<u8>, usize, usize) {
        let pixels = |points: f64, most: usize| ((points * self.scale).round().max(0.0) as usize).min(most);
        let left = pixels(part.x - self.frame.x, self.width);
        let right = pixels(part.x + part.width - self.frame.x, self.width);
        let top = pixels(part.y - self.frame.y, self.height);
        let bottom = pixels(part.y + part.height - self.frame.y, self.height);
        let line = |y: usize| &self.pixels[4 * (y * self.width + left)..4 * (y * self.width + right)];
        let cut = (top..bottom).flat_map(line).copied().collect();
        (cut, right - left, bottom - top)
    }
}

/// Every window on the screen, from front to back. The system documents each as one dictionary.
fn windows() -> Option<CFArray<CFDictionary<CFString, CFType>>> {
    // SAFETY: the list is ours to free.
    unsafe {
        let list = CGWindowListCopyWindowInfo(ON_SCREEN | NOT_THE_DESKTOP, 0);
        (!list.is_null()).then(|| CFArray::wrap_under_create_rule(list))
    }
}

fn number(of: &CFDictionary<CFString, CFType>, key: &str) -> Option<f64> {
    let value = of.find(CFString::new(key))?.downcast::<CFNumber>()?;
    value.to_f64()
}

fn frame(window: &CFDictionary<CFString, CFType>) -> Option<Rect> {
    let area = window
        .find(CFString::new("kCGWindowBounds"))?
        .downcast::<CFDictionary>()?;
    // SAFETY: the system documents the area as text keys with numbers.
    let area = unsafe { CFDictionary::wrap_under_get_rule(area.as_concrete_TypeRef()) };
    Some(Rect {
        x: number(&area, "X")?,
        y: number(&area, "Y")?,
        width: number(&area, "Width")?,
        height: number(&area, "Height")?,
    })
}

/// Is this app's window the first one at this spot? Then a click there reaches it.
pub fn on_top(pid: i32, at: Point) -> bool {
    let Some(windows) = windows() else {
        return false;
    };
    // Higher layers only float over everything, like Veronica's own pointer.
    let normal = |window: &CFDictionary<_, _>| {
        number(window, "kCGWindowLayer").is_some_and(|l| (0.0..20.0).contains(&l))
    };
    let covers = |window: &CFDictionary<_, _>| {
        frame(window)
            .is_some_and(|f| (f.x..f.x + f.width).contains(&at.x) && (f.y..f.y + f.height).contains(&at.y))
    };
    let first = windows.iter().find(|window| normal(window) && covers(window));
    first.is_some_and(|window| number(&window, "kCGWindowOwnerPID") == Some(pid.into()))
}

/// The number macOS has for the window of this app that is here.
pub fn window_number(pid: i32, place: &Rect) -> Option<i64> {
    let near = |a: f64, b: f64| (a - b).abs() <= 2.0;
    let is_here = |f: Rect| {
        near(f.x, place.x) && near(f.y, place.y) && near(f.width, place.width) && near(f.height, place.height)
    };
    let windows = windows()?;
    let window = windows.iter().find(|window| {
        number(window, "kCGWindowOwnerPID") == Some(pid.into()) && frame(window).is_some_and(is_here)
    })?;
    number(&window, "kCGWindowNumber").map(|n| n as i64)
}

/// Where this app has a menu or a list open.
pub fn menu(pid: i32) -> Option<Rect> {
    windows()?
        .iter()
        .find(|window| {
            number(window, "kCGWindowLayer") == Some(MENUS)
                && number(window, "kCGWindowOwnerPID") == Some(pid.into())
        })
        .and_then(|window| frame(&window))
}

fn failed(why: impl fmt::Display) -> CaptureError {
    CaptureError::Failed(why.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_in_plain_words_that_there_is_no_window() {
        let why = CaptureError::NoWindow.to_string();
        assert_eq!(
            why,
            "I could not find it, and there is no open window to look in."
        );
    }

    #[test]
    fn a_window_is_known_by_its_place() {
        let at = |x: f64, width: f64| Rect {
            x,
            y: 40.0,
            width,
            height: 600.0,
        };
        let windows = [
            ("Inbox".to_owned(), at(0.0, 800.0)),
            ("Inbox".to_owned(), at(900.0, 800.0)),
            (String::new(), at(900.0, 20.0)),
            ("Song 2".to_owned(), at(100.0, 500.0)),
        ];
        let find = |title, place, only: &[String]| {
            let wanted = Wanted {
                app_id: "",
                title,
                place,
                only,
            };
            wanted.among(&windows)
        };
        assert_eq!(
            find("Inbox", Some(at(900.4, 800.0)), &[]),
            Some(1),
            "two have that title"
        );
        assert_eq!(
            find("Song 1", Some(at(100.0, 500.0)), &[]),
            Some(3),
            "the title just changed"
        );
        assert_eq!(
            find("Song 2", Some(at(300.0, 500.0)), &[]),
            Some(3),
            "it was moved"
        );
        assert_eq!(find("Inbox", None, &[]), Some(0));
        assert_eq!(find("Song 1", Some(at(300.0, 500.0)), &[]), None);
        let only = ["Song 1".to_owned()];
        assert_eq!(
            find("Song 1", Some(at(100.0, 500.0)), &only),
            None,
            "it may not see that one"
        );
    }

    #[test]
    fn the_same_icon_looks_the_same() {
        let icon = |shade: u8, width: usize| Icon {
            pixels: [shade, 0, 0, 255].repeat(width * 2),
            width,
            height: 2,
            button: [255; 3],
        };
        assert_eq!(icon(1, 4).look(), icon(1, 4).look());
        assert_ne!(icon(1, 4).look(), icon(2, 4).look());
        assert_ne!(icon(1, 4).look(), icon(1, 2).look());
    }

    #[test]
    fn an_icon_is_only_the_drawing_on_a_button() {
        // A light grey button on a white page, 40 wide and 30 high, with a drawing in it.
        let button = |drawing: std::ops::Range<usize>, shade: u8| {
            let mut pixels = vec![];
            for (y, x) in (0..30).flat_map(|y| (0..40).map(move |x| (y, x))) {
                let corner = !(2..38).contains(&x) && !(2..28).contains(&y);
                let drawn = (12..18).contains(&y) && drawing.contains(&x);
                let grey = if corner { 255 } else { 242 };
                pixels.extend([[grey; 3], [shade; 3]][usize::from(drawn)]);
                pixels.push(255);
            }
            let icon = Icon::new(pixels, 40, 30)?;
            Some((icon.width, icon.height, icon.pixels[0], icon.pixels.len()))
        };
        assert_eq!(button(15..25, 20), Some((10, 6, 20, 240)));
        assert_eq!(button(0..0, 20), None, "there is nothing on it");
        assert_eq!(button(15..25, 238), None, "too faint to see");
    }

    #[test]
    fn the_edge_of_a_button_is_not_part_of_the_drawing() {
        // White on white, 40 wide and 30 high, with a grey edge and round corners.
        let button = |round: i32, inside: &dyn Fn(i32, i32) -> bool| {
            let mut pixels = vec![];
            for (y, x) in (0..30).flat_map(|y| (0..40).map(move |x| (y, x))) {
                // How far it is from the middle of the nearest corner, or from the nearest side.
                let (across, down) = (round - x.min(39 - x), round - y.min(29 - y));
                let from_middle = f64::from(across.max(0)).hypot(f64::from(down.max(0)));
                let edge = (from_middle - f64::from(round)).abs() < 1.0;
                let shade = if inside(x, y) {
                    20
                } else {
                    [255, 180][usize::from(edge)]
                };
                pixels.extend([shade, shade, shade, 255]);
            }
            Icon::new(pixels, 40, 30).map(|icon| (icon.width, icon.height, icon.pixels[0]))
        };
        let cross = |x, y| (15..25).contains(&x) && (12..18).contains(&y);
        for round in [1, 6, 14] {
            assert_eq!(button(round, &cross), Some((10, 6, 20)), "{round}");
        }
        // A picture frame belongs to the picture that reaches it.
        assert_eq!(button(6, &|x, y| x == y + 5), Some((40, 30, 255)));
        // An edge with nothing in it may be a picture of a box.
        assert_eq!(button(6, &|_, _| false), Some((40, 30, 255)));
    }

    #[test]
    fn an_icon_is_shown_on_white() {
        let icon = |shade: [u8; 4], width: usize, height: usize| Icon {
            pixels: shade.repeat(width * height),
            width,
            height,
            button: [255; 3],
        };
        let (red, wide) = (icon([255, 0, 0, 255], 40, 40), icon([0, 0, 255, 255], 40, 20));
        // The window may have become smaller since, so that nothing of it is left.
        let gone = icon([0; 4], 0, 0);
        let shown = |icon: &Icon| {
            let shown = image::load_from_memory(&icon.png().unwrap()).unwrap().to_rgb8();
            assert_eq!(shown.dimensions(), (84, 84));
            move |x, y| shown.get_pixel(x, y).0
        };
        let (red, wide, gone) = (shown(&red), shown(&wide), shown(&gone));
        assert_eq!((red(0, 0), red(42, 42)), ([255; 3], [255, 0, 0]));
        // Twice as wide as high, so there is room above and below it.
        assert_eq!((wide(42, 42), wide(42, 15)), ([0, 0, 255], [255; 3]));
        assert_eq!(gone(42, 42), [255; 3]);
        // A small dot should not look like a large circle.
        let dot = shown(&icon([255, 0, 0, 255], 4, 4));
        assert_eq!((dot(42, 42), dot(42, 30)), ([255, 0, 0], [255; 3]));
    }

    #[test]
    fn a_close_up_is_cut_where_it_should_be() {
        // Every pixel says where it is: its column and its row.
        let at = |i: usize| [(i % 8) as u8, (i / 8) as u8, 0, 255];
        let picture = Picture {
            pixels: (0..8 * 6).flat_map(at).collect(),
            width: 8,
            height: 6,
            scale: 2.0,
            frame: Rect {
                x: 100.0,
                y: 50.0,
                width: 4.0,
                height: 3.0,
            },
        };
        let cut = |x, y, width, height| picture.cut(&Rect { x, y, width, height });
        let (pixels, width, height) = cut(101.0, 51.0, 2.0, 1.0);
        assert_eq!((width, height, pixels.len()), (4, 2, 32));
        assert_eq!((&pixels[..2], &pixels[28..30]), (&[2, 2][..], &[5, 3][..]));
        // The corner, which is where my first try went wrong.
        assert_eq!(cut(100.0, 50.0, 1.0, 1.0).0[..2], [0, 0]);
        // The window may have become smaller since.
        let (pixels, width, height) = cut(103.0, 52.0, 9.0, 9.0);
        assert_eq!((width, height, pixels.len()), (2, 2, 16));
    }
}
