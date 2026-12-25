//! Draws the icons that come with macOS, to recognise them in apps.

use super::capture::Icon;
use enchant_core::models::symbols::{Shape, Symbols};
use objc2::AnyThread;
use objc2::rc::{Retained, autoreleasepool};
use objc2_app_kit::*;
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::sync::LazyLock;

/// How large they are drawn, in points, and the room around them. In the apps they are smaller.
const LARGE: f64 = 60.0;
const ROOM: f64 = 10.0;

/// This takes about half a second.
static SYMBOLS: LazyLock<Symbols> = LazyLock::new(|| {
    Symbols::new(|name| {
        autoreleasepool(|_| {
            // SAFETY: constants from the system.
            let weights = unsafe { [NSFontWeightRegular, NSFontWeightBold] };
            let shape = |weight| drawn(name, LARGE, weight)?.shape();
            weights.into_iter().filter_map(shape).collect::<Vec<Shape>>()
        })
    })
});

/// Draws them in the background, so that the first request does not have to.
pub fn learn() {
    std::thread::spawn(|| LazyLock::force(&SYMBOLS));
}

/// What this icon shows and does, if it comes with macOS.
pub fn name(icon: &Icon) -> Option<&'static str> {
    SYMBOLS.name(&icon.shape()?)
}

/// Black on white. `None` if this version of macOS does not have it.
fn drawn(name: &str, size: f64, weight: NSFontWeight) -> Option<Icon> {
    let symbol =
        NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(name), None)?;
    let look = NSImageSymbolConfiguration::configurationWithPointSize_weight(size, weight);
    let symbol = symbol.imageWithSymbolConfiguration(&look)?;
    let NSSize { width, height } = symbol.size();
    let all = NSSize::new((width + 2.0 * ROOM).ceil(), (height + 2.0 * ROOM).ceil());
    let picture = empty_picture(all)?;
    NSGraphicsContext::saveGraphicsState_class();
    NSGraphicsContext::setCurrentContext(
        NSGraphicsContext::graphicsContextWithBitmapImageRep(&picture).as_deref(),
    );
    NSColor::whiteColor().setFill();
    NSRectFill(NSRect::new(NSPoint::ZERO, all));
    symbol.drawInRect(NSRect::new(NSPoint::new(ROOM, ROOM), symbol.size()));
    NSGraphicsContext::restoreGraphicsState_class();

    let (width, height) = (all.width as usize, all.height as usize);
    let (line, data) = (picture.bytesPerRow() as usize, picture.bitmapData());
    if data.is_null() {
        return None;
    }
    // SAFETY: the picture owns this many bytes, and it is still there.
    let bytes = unsafe { std::slice::from_raw_parts(data, line * height) };
    let pixels = bytes
        .chunks_exact(line)
        .flat_map(|row| &row[..4 * width])
        .copied()
        .collect();
    Icon::new(pixels, width, height)
}

fn empty_picture(size: NSSize) -> Option<Retained<NSBitmapImageRep>> {
    // SAFETY: with no memory given, the picture makes and owns its own.
    unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(), std::ptr::null_mut(), size.width as isize, size.height as isize, 8, 4, true, false, NSDeviceRGBColorSpace, 0, 0,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_them_as_small_as_in_apps() {
        // SAFETY: constants from the system.
        let (thin, thick) = unsafe { (NSFontWeightRegular, NSFontWeightSemibold) };
        let known = [
            ("crop", "crop: crop or trim the picture"),
            ("trash", "trash can: delete"),
            ("gobackward.10", "loop arrow left: skip back a few seconds"),
            ("magnifyingglass", "magnifying glass: search"),
            ("gearshape", "gear: settings"),
            ("square.and.arrow.up", "arrow out of a box: share or export"),
        ];
        for (symbol, what) in known {
            for (size, weight) in [(26.0, thin), (32.0, thick), (40.0, thin)] {
                let icon = drawn(symbol, size, weight).unwrap();
                assert_eq!(name(&icon), Some(what), "{symbol} {size}");
            }
        }
        // Other icons of macOS that are not on the list.
        for symbol in ["3.square.fill", "ladybug", "figure.run", "stop.fill"] {
            assert_eq!(name(&drawn(symbol, 32.0, thin).unwrap()), None, "{symbol}");
        }
    }

    #[test]
    fn macos_has_all_of_them() {
        // SAFETY: a constant from the system.
        let thin = unsafe { NSFontWeightRegular };
        let list = include_str!("../../../enchant-core/src/models/symbols.txt");
        let lines = list.lines().filter(|line| !line.starts_with('#'));
        let symbols = lines.flat_map(|line| line.split_once(" = ").unwrap().1.split(' '));
        let gone: Vec<_> = symbols
            .filter(|symbol| drawn(symbol, 20.0, thin).is_none())
            .collect();
        assert!(gone.is_empty(), "{gone:?}");
    }
}
