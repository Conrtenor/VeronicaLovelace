//! The place of the pointer in the menu bar, the sign that it listens, and what is in its menu.

use super::ears::{CHOICES, Ears};
use super::form::REST;
use super::inbox::{Buttons, MODES};
use super::keys::Shortcut;
use super::motion::{SMALL, Spot};
use super::sprites::{self, Arrows, colour};
use enchant_core::safety::policy::Mode;
use objc2::rc::Retained;
use objc2::runtime::Sel;
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, sel};
use objc2_app_kit::*;
use objc2_core_graphics::CGImage;
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, ns_string};
use std::cell::Cell;
use std::time::{Duration, Instant};

/// The arrow alone, and where its tip is, from the top right.
const SIZE: (f64, f64) = (23.0, 22.0);
const TIP: Spot = (19.5, 2.5);
/// With the sign that it listens: a pale red pill around it, with bars that move while you speak.
const WIDE: f64 = 61.0;
const BARS: usize = 5;
/// How long the bars go on after a word, and how long each picture of them stays.
const SPEAKS: Duration = Duration::from_millis(600);
const BEAT: Duration = Duration::from_millis(80);

/// What it says when your mouse rests on it and there is nothing to do.
pub const RESTS: &str = "Veronica";

/// Stays as long as this is kept.
pub struct Icon {
    item: Retained<NSStatusItem>,
    modes: Vec<Retained<NSMenuItem>>,
    listens: Vec<Retained<NSMenuItem>>,
    languages: Retained<NSMenu>,
    arrow: Retained<CGImage>,
    shows: Cell<Option<Sign>>,
    /// When it heard you last.
    heard: Cell<Option<Instant>>,
}

/// What the icon looks like.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Sign {
    /// The pointer is out. Only a pale one is left in its place.
    is_out: bool,
    /// It listens. The number counts the pictures of the moving bars, and is 0 while nobody speaks.
    listens: Option<usize>,
}

impl Icon {
    pub fn new(
        buttons: &Buttons,
        shortcut: Shortcut,
        can_hear: bool,
        arrows: &Arrows,
        main: MainThreadMarker,
    ) -> Self {
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        let menu = NSMenu::new(main);
        let add = |title: &str, action: Sel| {
            let new = entry(title, Some(action), "", main);
            // SAFETY: the actions below are methods of `Buttons`, which the caller keeps.
            unsafe { new.setTarget(Some(buttons)) };
            menu.addItem(&new);
            new
        };
        add(&format!("Ask Veronica ({})", shortcut.name), sel!(open:));
        add("Stop (Control+Escape)", sel!(stop:));
        menu.addItem(&NSMenuItem::separatorItem(main));
        let mut modes = vec![];
        for (tag, (_, title)) in MODES.iter().enumerate() {
            let item = add(title, sel!(mode:));
            item.setTag(tag as isize);
            modes.push(item);
        }
        menu.addItem(&NSMenuItem::separatorItem(main));
        let mut listens = vec![];
        for (tag, (_, title)) in CHOICES.iter().enumerate().filter(|_| can_hear) {
            let item = add(title, sel!(listen:));
            item.setTag(tag as isize);
            listens.push(item);
        }
        let languages = NSMenu::new(main);
        if can_hear {
            let holder = entry("Languages", None, "", main);
            holder.setSubmenu(Some(&languages));
            menu.addItem(&holder);
            menu.addItem(&NSMenuItem::separatorItem(main));
        }
        add("Quit Veronica", sel!(quit:));
        item.setMenu(Some(&menu));
        let icon = Self {
            item,
            modes,
            listens,
            languages,
            arrow: arrows.at(REST).clone(),
            shows: Cell::new(None),
            heard: Cell::new(None),
        };
        icon.look(false, false, main);
        icon
    }

    /// Shows whether the pointer is out, and whether it listens.
    pub fn look(&self, is_out: bool, listens: bool, main: MainThreadMarker) {
        let since = self
            .heard
            .get()
            .map(|at| at.elapsed())
            .filter(|since| *since < SPEAKS);
        if since.is_none() {
            self.heard.set(None);
        }
        let beat = since.map_or(0, |since| 1 + (since.as_millis() / BEAT.as_millis()) as usize);
        let sign = Sign {
            is_out,
            listens: listens.then_some(beat),
        };
        if self.shows.replace(Some(sign)) == Some(sign) {
            return;
        }
        if let Some(button) = self.item.button(main) {
            button.setImage(Some(&sign.picture(&self.arrow)));
        }
    }

    /// It heard a word, so the bars move.
    pub fn hears(&self) {
        self.heard.set(Some(Instant::now()));
    }

    /// Do its bars move?
    pub fn moves(&self) -> bool {
        self.heard.get().is_some()
    }

    /// What it is doing, for when you rest your mouse on it.
    pub fn tell(&self, doing: &str, main: MainThreadMarker) {
        if let Some(button) = self.item.button(main) {
            button.setToolTip(Some(&NSString::from_str(doing)));
        }
    }

    /// Where the tip of the arrow is on the screen, from its top left.
    pub fn tip(&self, main: MainThreadMarker) -> Option<Spot> {
        let button = self.item.button(main)?;
        let (frame, image) = (button.window()?.frame(), button.image()?.size());
        let screen = NSScreen::screens(main).firstObject()?.frame().size;
        let right = frame.origin.x + (frame.size.width + image.width) / 2.0;
        let top = frame.origin.y + (frame.size.height + image.height) / 2.0;
        Some((right - TIP.0, screen.height - top + TIP.1))
    }

    /// Lists the languages, with ticks at those it listens in. `fetching` is the id of one that is on its way.
    pub fn show_languages(
        &self,
        ears: &Ears,
        fetching: Option<&str>,
        buttons: &Buttons,
        main: MainThreadMarker,
    ) {
        self.languages.removeAllItems();
        let mut before_were_known = false;
        for (tag, language) in ears.languages.iter().enumerate() {
            let is_known = language.yours || language.installed;
            if before_were_known && !is_known {
                self.languages.addItem(&NSMenuItem::separatorItem(main));
            }
            before_were_known = is_known;
            let more = match language.installed {
                true => "",
                false if fetching == Some(&language.id) => " (downloading…)",
                false => " (download…)",
            };
            let title = format!("{}{more}", language.name);
            let item = entry(&title, Some(sel!(speak:)), "", main);
            // SAFETY: `speak:` is a method of `Buttons`, which the caller keeps.
            unsafe { item.setTarget(Some(buttons)) };
            item.setTag(tag as isize);
            if language.installed && ears.speaks(language) {
                item.setState(NSControlStateValueOn);
            }
            self.languages.addItem(&item);
        }
    }

    /// Puts ticks at the ways it listens.
    pub fn show_listening(&self, ears: &Ears) {
        for (item, (choice, _)) in self.listens.iter().zip(CHOICES) {
            item.setState(if ears.is(choice) {
                NSControlStateValueOn
            } else {
                NSControlStateValueOff
            });
        }
    }

    /// Puts the tick at this mode.
    pub fn show(&self, mode: Mode) {
        for (item, (its, _)) in self.modes.iter().zip(MODES) {
            let on = if its == mode {
                NSControlStateValueOn
            } else {
                NSControlStateValueOff
            };
            item.setState(on);
        }
    }
}

impl Sign {
    /// The arrow is always at the right end, so it stays where it is when the sign appears.
    fn picture(self, arrow: &CGImage) -> Retained<NSImage> {
        let size = (if self.listens.is_some() { WIDE } else { SIZE.0 }, SIZE.1);
        let picture = sprites::picture(size, 2.0, || {
            let pill = |x: f64, y: f64, wide: f64, high: f64| {
                let place = NSRect::new(NSPoint::new(x, y), NSSize::new(wide, high));
                let round = wide.min(high) / 2.0;
                NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(place, round, round).fill();
            };
            if let Some(beat) = self.listens {
                colour(1.0, 0.16, 0.32, 0.3).set();
                pill(0.0, 0.0, size.0, size.1);
                colour(1.0, 0.22, 0.36, 1.0).set();
                for (i, high) in bars(beat).into_iter().enumerate() {
                    pill(9.0 + 6.0 * i as f64, (size.1 - high) / 2.0, 3.0, high);
                }
            }
            let tip = (size.0 - TIP.0, size.1 - TIP.1);
            sprites::draw_arrow(arrow, tip, SMALL, if self.is_out { 0.3 } else { 1.0 });
        });
        let image = NSImage::initWithSize(NSImage::alloc(), NSSize::new(size.0, size.1));
        picture.setSize(NSSize::new(size.0, size.1));
        image.addRepresentation(&picture);
        image.setAccessibilityDescription(Some(match self.listens {
            Some(_) => ns_string!("Veronica is listening"),
            None => ns_string!("Veronica"),
        }));
        image
    }
}

/// How high the bars are in this picture. All the same while nobody speaks.
fn bars(beat: usize) -> [f64; BARS] {
    std::array::from_fn(|i| match beat {
        0 => 5.0,
        _ => 4.0 + 9.0 * (beat as f64 * 0.9 + i as f64 * 1.3).sin().abs(),
    })
}

impl Drop for Icon {
    fn drop(&mut self) {
        NSStatusBar::systemStatusBar().removeStatusItem(&self.item);
    }
}

/// Copy, paste and so on only work in a text field if the app has a menu with them, even if
/// nobody ever sees that menu.
pub fn editing(app: &NSApplication, main: MainThreadMarker) {
    let edit = NSMenu::new(main);
    for (title, action, key) in [
        ("Undo", sel!(undo:), "z"),
        ("Redo", sel!(redo:), "Z"),
        ("Cut", sel!(cut:), "x"),
        ("Copy", sel!(copy:), "c"),
        ("Paste", sel!(paste:), "v"),
        ("Select All", sel!(selectAll:), "a"),
    ] {
        edit.addItem(&entry(title, Some(action), key, main));
    }
    let bar = NSMenu::new(main);
    for menu in [NSMenu::new(main), edit] {
        let holder = entry("", None, "", main);
        holder.setSubmenu(Some(&menu));
        bar.addItem(&holder);
    }
    app.setMainMenu(Some(&bar));
}

fn entry(title: &str, action: Option<Sel>, key: &str, main: MainThreadMarker) -> Retained<NSMenuItem> {
    let (title, key) = (NSString::from_str(title), NSString::from_str(key));
    // SAFETY: every action used here takes one thing, the sender.
    unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(main), &title, action, &key) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bars_only_move_while_you_speak() {
        assert!(bars(0).iter().all(|high| *high == bars(0)[0]));
        assert!(bars(1) != bars(2) && bars(1) != bars(0));
        for beat in 0..20 {
            assert!(bars(beat).iter().all(|high| (3.0..16.0).contains(high)), "{beat}");
        }
    }
}
