//! The pictures of the pointer. Each is drawn once, and larger than it is shown, so that it stays sharp when it is
//! turned.

use super::form::REST;
use super::glass::{Glass, LEFT, SPAN, TOP};
use super::motion::{LARGE, Spot};
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2_app_kit::*;
use objc2_core_foundation::{CGPoint, CGSize};
use objc2_core_graphics::CGImage;
use objc2_foundation::{NSAffineTransform, NSPoint, NSRect, NSSize};
use objc2_quartz_core::{CALayer, kCAFilterTrilinear};
use std::f64::consts::TAU;

/// How many pictures there are of the arrow, each with the light for another angle.
const TURNS: usize = 48;
/// Pixels on each side of such a picture, and how thick the white line is on it.
const PIXELS: usize = 150;
const LINE: f64 = 0.018;
/// The ring's own radius inside its picture.
pub const RING_RADIUS: f64 = 34.0;

pub fn colour(red: f64, green: f64, blue: f64, alpha: f64) -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(red, green, blue, alpha)
}

/// An empty picture.
pub fn blank(wide: usize, high: usize) -> Retained<NSBitmapImageRep> {
    // SAFETY: with no memory given, the picture makes and owns its own.
    let picture = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(), std::ptr::null_mut(), wide as isize, high as isize, 8, 4, true, false, NSDeviceRGBColorSpace, 4 * wide as isize, 32,
        )
    }
    .expect("a small picture always fits in memory");
    let colours = NSColorSpace::sRGBColorSpace();
    picture
        .bitmapImageRepByRetaggingWithColorSpace(&colours)
        .unwrap_or(picture)
}

/// Draws a picture of this size, with this many pixels for each point. (0, 0) is at the bottom left.
pub fn picture((width, height): (f64, f64), detail: f64, draw: impl FnOnce()) -> Retained<NSBitmapImageRep> {
    let picture = blank((width * detail) as usize, (height * detail) as usize);
    NSGraphicsContext::saveGraphicsState_class();
    let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&picture);
    NSGraphicsContext::setCurrentContext(context.as_deref());
    let place = NSAffineTransform::transform();
    place.scaleBy(detail);
    place.concat();
    draw();
    NSGraphicsContext::restoreGraphicsState_class();
    picture
}

/// The arrow with the light for every angle.
pub struct Arrows(Vec<Retained<CGImage>>);

impl Arrows {
    pub fn new() -> Self {
        let glass = Glass::new(PIXELS, LINE);
        let angles = (0..TURNS).map(|i| i as f64 * TAU / TURNS as f64);
        Self(angles.filter_map(|angle| image(&glass, angle)).collect())
    }

    pub fn at(&self, angle: f64) -> &Retained<CGImage> {
        let place = (angle / TAU * TURNS as f64).round() as isize;
        &self.0[place.rem_euclid(TURNS as isize) as usize]
    }
}

pub fn image(glass: &Glass, angle: f64) -> Option<Retained<CGImage>> {
    let (picture, pixels) = (blank(glass.size, glass.size), glass.picture(angle));
    // SAFETY: `blank` made room for four bytes for each pixel, without gaps between the rows.
    unsafe { std::ptr::copy_nonoverlapping(pixels.as_ptr(), picture.bitmapData(), pixels.len()) };
    picture.CGImage()
}

/// Draws the arrow with its tip here, the way it lies in the menu bar. It is this long.
pub fn draw_arrow(image: &CGImage, (x, y): Spot, long: f64, alpha: f64) {
    NSGraphicsContext::saveGraphicsState_class();
    if let Some(context) = NSGraphicsContext::currentContext() {
        context.setImageInterpolation(NSImageInterpolation::High);
    }
    let turn = NSAffineTransform::transform();
    turn.translateXBy_yBy(x, y);
    turn.rotateByRadians(-REST);
    turn.concat();
    let size = NSSize::new(SPAN * long, SPAN * long);
    let image = NSImage::initWithCGImage_size(NSImage::alloc(), image, size);
    let place = NSRect::new(NSPoint::new(LEFT * long, -(TOP + SPAN) * long), size);
    let all = NSRect::new(NSPoint::new(0.0, 0.0), size);
    image.drawInRect_fromRect_operation_fraction(place, all, NSCompositingOperation::SourceOver, alpha);
    NSGraphicsContext::restoreGraphicsState_class();
}

/// The arrow as large as it is while it works. Its tip is at the position of the layer, and it turns around it.
pub fn arrow() -> Retained<CALayer> {
    let layer = smooth(SPAN * LARGE);
    layer.setAnchorPoint(CGPoint::new(-LEFT / SPAN, 1.0 + TOP / SPAN));
    layer
}

/// The ring that spreads from a click.
pub fn ring() -> Retained<CALayer> {
    const SIZE: f64 = 2.0 * RING_RADIUS + 8.0;
    let ring = picture((SIZE, SIZE), 3.0, || {
        let circle = NSRect::new(
            NSPoint::new(4.0, 4.0),
            NSSize::new(2.0 * RING_RADIUS, 2.0 * RING_RADIUS),
        );
        let circle = NSBezierPath::bezierPathWithOvalInRect(circle);
        circle.setLineWidth(3.4);
        colour(1.0, 0.07, 0.22, 1.0).set();
        circle.stroke();
    });
    let layer = smooth(SIZE);
    show(&layer, ring.CGImage().as_deref());
    layer
}

/// A square layer that looks smooth when it is shown much smaller than its picture.
fn smooth(size: f64) -> Retained<CALayer> {
    let layer = CALayer::new();
    // SAFETY: a constant from the system.
    layer.setMinificationFilter(unsafe { kCAFilterTrilinear });
    layer.setBounds(NSRect::new(NSPoint::new(0.0, 0.0), CGSize::new(size, size)));
    layer
}

pub fn show(layer: &CALayer, image: Option<&CGImage>) {
    // SAFETY: a CGImage is one of the things a layer can show.
    unsafe { layer.setContents(image.map(|image| image.as_ref())) };
}
