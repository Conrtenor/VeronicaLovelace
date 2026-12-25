//! A small black bubble next to the pointer, with an answer, a question or what went wrong.

use super::motion::Spot;
use super::sprites::colour;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, ns_string};

const FONT: f64 = 13.0;
/// Beside the text, and above and below it.
const PADDING: (f64, f64) = (13.0, 7.0);
/// Text gets no wider than this, and longer ones end here.
const WIDEST: f64 = 320.0;
const MOST_LINES: isize = 9;
const ROUND: f64 = 15.0;
/// From the tip of the pointer to its left edge, or to its right one if there is no room on the right.
const RIGHT: f64 = 14.0;
const LEFT: f64 = 8.0;
/// From the tip down to it, or up to it if there is no room below. The line in between stays free.
const BELOW: f64 = 30.0;
const ABOVE: f64 = 22.0;
/// From the edges of the screen.
const GAP: f64 = 8.0;

pub struct Bubble {
    panel: Retained<NSPanel>,
    text: Retained<NSTextField>,
}

impl Bubble {
    pub fn new(main: MainThreadMarker) -> Self {
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(100.0, 30.0));
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
            NSPanel::alloc(main),
            frame,
            style,
            NSBackingStoreType::Buffered,
            false,
        );
        dress(&panel, ROUND, main);
        // Softly there, and softly gone.
        panel.setAnimationBehavior(NSWindowAnimationBehavior::UtilityWindow);
        let text = NSTextField::wrappingLabelWithString(ns_string!(""), main);
        text.setFont(Some(&NSFont::systemFontOfSize(FONT)));
        text.setTextColor(Some(&NSColor::whiteColor()));
        text.setMaximumNumberOfLines(MOST_LINES);
        // So that you can copy it.
        text.setSelectable(true);
        if let Some(view) = panel.contentView() {
            view.addSubview(&text);
        }
        Self { panel, text }
    }

    /// Next to the tip of the pointer.
    pub fn show(&self, text: &str, tip: Spot) {
        self.text.setStringValue(&NSString::from_str(text));
        let room = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(WIDEST, 1000.0));
        let needs = self
            .text
            .cell()
            .map_or(NSSize::new(WIDEST, 20.0), |cell| cell.cellSizeForBounds(room));
        let needs = NSSize::new(needs.width.ceil().min(WIDEST), needs.height.ceil());
        let size = (needs.width + 2.0 * PADDING.0, needs.height + 2.0 * PADDING.1);
        let Some(screen) = NSScreen::screens(self.panel.mtm()).firstObject() else {
            return;
        };
        let (all, free) = (screen.frame().size, screen.visibleFrame());
        let top = all.height - free.origin.y - free.size.height;
        let (x, y) = place(tip, size, (all.width, all.height), top);
        let frame = NSRect::new(
            NSPoint::new(x, all.height - y - size.1),
            NSSize::new(size.0, size.1),
        );
        self.panel.setFrame_display(frame, true);
        self.text
            .setFrame(NSRect::new(NSPoint::new(PADDING.0, PADDING.1), needs));
        self.panel.invalidateShadow();
        self.panel.orderFrontRegardless();
    }

    pub fn hide(&self) {
        if self.shown() {
            self.panel.orderOut(None);
        }
    }

    pub fn shown(&self) -> bool {
        self.panel.isVisible()
    }
}

/// A full black window with round corners, above the others and on every desktop.
pub fn dress(panel: &NSPanel, round: f64, main: MainThreadMarker) {
    // SAFETY: whoever made it keeps it alive.
    unsafe { panel.setReleasedWhenClosed(false) };
    panel.setTitle(ns_string!("Veronica"));
    panel.setFloatingPanel(true);
    panel.setHidesOnDeactivate(false);
    panel.setOpaque(false);
    panel.setBackgroundColor(Some(&NSColor::clearColor()));
    panel.setHasShadow(true);
    panel.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    // SAFETY: a constant from the system.
    panel.setAppearance(NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua }).as_deref());
    let view = NSView::initWithFrame(NSView::alloc(main), panel.frame());
    view.setWantsLayer(true);
    if let Some(layer) = view.layer() {
        layer.setBackgroundColor(Some(&colour(0.0, 0.0, 0.0, 1.0).CGColor()));
        layer.setCornerRadius(round);
    }
    panel.setContentView(Some(&view));
}

/// Where its top left corner goes: below the line that the pointer is at, or above it if there is no room. Never
/// outside of the screen, and never on the menu bar, which ends at `top`.
fn place(tip: Spot, (wide, high): (f64, f64), screen: (f64, f64), top: f64) -> Spot {
    let (right, below) = (tip.0 + RIGHT, tip.1 + BELOW);
    let x = if right + wide + GAP <= screen.0 {
        right
    } else {
        tip.0 - LEFT - wide
    };
    let y = if below + high + GAP <= screen.1 {
        below
    } else {
        tip.1 - ABOVE - high
    };
    (x.max(GAP), y.max(top + GAP))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: (f64, f64) = (1512.0, 982.0);

    #[test]
    fn it_leaves_the_line_free_that_the_pointer_is_at() {
        assert_eq!(place((600.0, 400.0), (200.0, 30.0), SCREEN, 33.0), (614.0, 430.0));
        // No room on the right.
        assert_eq!(
            place((1400.0, 400.0), (200.0, 30.0), SCREEN, 33.0),
            (1192.0, 430.0)
        );
        // No room below, so it goes above.
        assert_eq!(place((600.0, 930.0), (200.0, 30.0), SCREEN, 33.0), (614.0, 878.0));
    }

    #[test]
    fn it_stays_on_the_screen_and_below_the_menu_bar() {
        let at_home = place((1300.0, 8.0), (346.0, 80.0), SCREEN, 33.0);
        assert_eq!(at_home, (946.0, 41.0));
        // Wider than the room on either side, and higher than the room above and below.
        assert_eq!(place((150.0, 300.0), (1490.0, 60.0), SCREEN, 33.0).0, 8.0);
        assert_eq!(place((150.0, 500.0), (200.0, 900.0), SCREEN, 33.0).1, 41.0);
    }
}
