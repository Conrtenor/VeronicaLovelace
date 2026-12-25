//! `veronica pointer`: shows off the pointer, or saves its frames as one picture to look at.

use crate::ui::motion::{Ride, Way};
use crate::ui::pointer::{Pointer, Stage};
use crate::ui::sprites::{self, colour};
use objc2::MainThreadMarker;
use objc2_app_kit::*;
use objc2_foundation::{NSAffineTransform, NSDictionary, NSPoint, NSRect, NSSize};
use std::path::Path;
use std::time::Duration;

/// Flies around the screen once.
pub fn tour() -> Result<(), String> {
    let main = MainThreadMarker::new().ok_or("the pointer needs the main thread")?;
    let mut pointer = Pointer::new(main)?;
    for (x, y) in [
        (400.0, 300.0),
        (1400.0, 320.0),
        (1250.0, 850.0),
        (1330.0, 830.0),
        (380.0, 800.0),
        (900.0, 500.0),
    ] {
        pointer.show((x, y), Duration::from_millis(650));
    }
    pointer.go_home();
    Ok(())
}

/// Twelve moments of one trip, on light and dark backgrounds.
pub fn frames(file: &str) -> Result<(), String> {
    const CELL: (f64, f64) = (215.0, 125.0);
    let mut ride = Ride::new((20.0, 95.0));
    ride.set_off((160.0, 32.0), Way::Click);
    let landed = ride.time();
    let on_the_way = [0.3, 0.45, 0.55, 0.65, 0.8, 1.0].map(|part| part * landed);
    let after = [0.04, 0.08, 0.13, 0.2, 0.3, 0.6].map(|after| landed + after);
    let stage = Stage::new(CELL.0, CELL.1);
    let sheet = sprites::picture((CELL.0 * 3.0, CELL.1 * 4.0), 3.0, || {
        for (i, t) in on_the_way.into_iter().chain(after).enumerate() {
            NSGraphicsContext::saveGraphicsState_class();
            let place = NSAffineTransform::transform();
            place.translateXBy_yBy(CELL.0 * (i % 3) as f64, CELL.1 * (3 - i / 3) as f64);
            place.concat();
            let shade = [0.96, 0.13][(i + i / 3) % 2];
            colour(shade, shade, shade + 0.02, 1.0).set();
            let cell = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(CELL.0, CELL.1));
            NSBezierPath::bezierPathWithRect(cell).fill();
            ride.go_to(t);
            stage.draw(&ride);
            if let Some(context) = NSGraphicsContext::currentContext() {
                stage.root.renderInContext(&context.CGContext());
            }
            NSGraphicsContext::restoreGraphicsState_class();
        }
    });
    save(&sheet, Path::new(file))
}

fn save(picture: &NSBitmapImageRep, file: &Path) -> Result<(), String> {
    // SAFETY: no properties are given.
    let png = unsafe {
        picture.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    };
    std::fs::write(file, png.ok_or("the picture could not be saved")?.to_vec()).map_err(|e| e.to_string())
}
