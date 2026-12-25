//! Veronica's own pointer, so you can see where it is working. It never moves yours.

use super::motion::{LARGE, Ride, Spot, Way};
use super::sprites::{self, Arrows};
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_core_foundation::{CGAffineTransform, CGPoint};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSPoint, NSRect, NSSize};
use objc2_quartz_core::{CALayer, CATransaction};
use std::time::{Duration, Instant};

/// Time between two pictures. The screen shows up to 120 in a second.
const FRAME: f64 = 1.0 / 120.0;
/// It waits this far below its place in the menu bar.
const BELOW: f64 = 34.0;

/// Clicks go straight through it. Lives on the main thread.
pub struct Pointer {
    pub app: Retained<NSApplication>,
    window: Retained<NSWindow>,
    stage: Stage,
    screen: Spot,
    /// Its place in the menu bar. It comes from there, and goes back there.
    home: Spot,
    ride: Ride,
    /// When it set off the last time.
    begun: Instant,
    /// When it goes home.
    leaves: Option<Instant>,
    /// It is not in the menu bar.
    is_out: bool,
    /// The beat goes on evenly from here.
    beats: Instant,
}

impl Pointer {
    pub fn new(main: MainThreadMarker) -> Result<Self, String> {
        let app = NSApplication::sharedApplication(main);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        app.finishLaunching();
        let screen = NSScreen::screens(main)
            .firstObject()
            .ok_or("no screen was found")?
            .frame();

        // SAFETY: a normal window made on the main thread, and kept alive by `window`.
        let window = unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(main),
                screen,
                NSWindowStyleMask::Borderless,
                NSBackingStoreType::Buffered,
                false,
            );
            window.setReleasedWhenClosed(false);
            window
        };
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setHasShadow(false);
        window.setIgnoresMouseEvents(true);
        window.setLevel(NSScreenSaverWindowLevel);
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
        // Drawing its pictures takes a moment, so it happens before they are needed.
        let stage = Stage::new(screen.size.width, screen.size.height);
        let view = NSView::initWithFrame(NSView::alloc(main), screen);
        view.setLayer(Some(&stage.root));
        view.setWantsLayer(true);
        window.setContentView(Some(&view));
        let screen = (screen.size.width, screen.size.height);
        // Until it knows its place: from above the screen, where the menu bar has its icons.
        let home = (screen.0 - 240.0, -30.0);
        Ok(Self {
            app,
            window,
            stage,
            screen,
            home,
            ride: Ride::new(home),
            begun: Instant::now(),
            leaves: None,
            is_out: false,
            beats: Instant::now(),
        })
    }

    pub fn arrows(&self) -> &Arrows {
        &self.stage.arrows
    }

    /// You may plug in another screen at any time, or change how much fits on it.
    pub fn fit(&mut self, main: MainThreadMarker) {
        let Some(screen) = NSScreen::screens(main).firstObject() else {
            return;
        };
        let frame = screen.frame();
        let size = (frame.size.width, frame.size.height);
        if size != self.screen {
            self.screen = size;
            self.window.setFrame_display(frame, false);
            self.stage.fit(size);
            if self.is_out {
                self.stage.draw(&self.ride);
            }
        }
    }

    /// This is its place in the menu bar, if the menu bar is there.
    pub fn lives_at(&mut self, home: Option<Spot>) {
        let on_screen = |(x, y): &Spot| (0.0..self.screen.0).contains(x) && (0.0..60.0).contains(y);
        if let Some(home) = home.filter(on_screen) {
            self.home = home;
        }
    }

    /// Sets off to click there. Returns when it lands.
    pub fn fly(&mut self, to: Spot) -> Instant {
        self.set_off(to, Way::Click);
        self.begun + Duration::from_secs_f64(self.ride.arrives())
    }

    /// Comes out of the menu bar, because there is something to do. If it is out already, it stays.
    pub fn wake(&mut self) {
        if !self.is_out || self.ride.goes_home() {
            self.set_off((self.home.0, self.home.1.max(0.0) + BELOW), Way::Wait);
        }
        self.leaves = None;
    }

    fn set_off(&mut self, to: Spot, way: Way) {
        if !self.is_out {
            self.ride = Ride::new(self.home);
        }
        self.ride.set_off(to, way);
        (self.begun, self.leaves) = (Instant::now(), None);
        if !self.is_out {
            self.is_out = true;
            self.stage.draw(&self.ride);
            self.window.orderFrontRegardless();
        }
    }

    /// Goes home after this long, but never before it has landed.
    pub fn leave(&mut self, after: Duration) {
        if self.is_out && !self.ride.goes_home() {
            let landed = self.begun + Duration::from_secs_f64(self.ride.time());
            let then = landed.max(Instant::now()) + after;
            self.leaves = Some(self.leaves.map_or(then, |leaves| leaves.min(then)));
        }
    }

    pub fn shown(&self) -> bool {
        self.is_out
    }

    /// Does it look different in the next picture?
    pub fn moves(&self) -> bool {
        self.is_out && !self.ride.is_still()
    }

    /// Where its tip is, or will be in a moment.
    pub fn spot(&self) -> Spot {
        if self.is_out { self.ride.goal() } else { self.home }
    }

    /// Draws one picture, and handles what macOS has for us until the next one is due.
    pub fn beat(&mut self) {
        self.draw();
        events(&self.app, self.until_next(), &|_| false, &|| false);
    }

    /// The time until the next picture. On a fixed beat, so that small delays do not add up.
    pub fn until_next(&self) -> Duration {
        Duration::from_secs_f64(FRAME - self.beats.elapsed().as_secs_f64() % FRAME)
    }

    pub fn draw(&mut self) {
        if !self.is_out {
            return;
        }
        if self.leaves.is_some_and(|leaves| Instant::now() >= leaves) {
            self.set_off(self.home, Way::Home);
        }
        let moves = self.moves();
        self.ride.go_to(self.begun.elapsed().as_secs_f64());
        if moves {
            self.stage.draw(&self.ride);
        }
        if self.ride.goes_home() && self.ride.is_still() {
            self.window.orderOut(None);
            self.is_out = false;
        }
    }

    /// Returns when it lies still. A window that waits for your answer would stop it halfway.
    pub fn settle(&mut self) {
        while self.moves() {
            self.beat();
        }
    }

    /// Goes back into the menu bar, and returns when it is there.
    pub fn go_home(&mut self) {
        self.leave(Duration::ZERO);
        while self.is_out {
            self.beat();
        }
    }

    /// Flies there and stays for `hold`.
    pub fn show(&mut self, to: Spot, hold: Duration) {
        let end = self.fly(to) + hold;
        while Instant::now() < end {
            self.beat();
        }
    }
}

/// Handles what macOS has for us, for this long or until `enough`. `takes` may keep an event for
/// itself.
pub fn events(
    app: &NSApplication,
    most: Duration,
    takes: &dyn Fn(&NSEvent) -> bool,
    enough: &dyn Fn() -> bool,
) {
    let until = NSDate::dateWithTimeIntervalSinceNow(most.as_secs_f64());
    // SAFETY: a constant from the system.
    let mode = unsafe { NSDefaultRunLoopMode };
    while !enough()
        && let Some(event) =
            app.nextEventMatchingMask_untilDate_inMode_dequeue(NSEventMask::Any, Some(&until), mode, true)
    {
        if !takes(&event) {
            app.sendEvent(&event);
        }
    }
}

/// The layers of the pointer on one large transparent layer.
pub struct Stage {
    pub root: Retained<CALayer>,
    size: Spot,
    arrows: Arrows,
    arrow: Retained<CALayer>,
    ring: Retained<CALayer>,
}

impl Stage {
    pub fn new(width: f64, height: f64) -> Self {
        let root = CALayer::new();
        root.setBounds(NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(width, height)));
        let (ring, arrow) = (sprites::ring(), sprites::arrow());
        for layer in [&ring, &arrow] {
            layer.setOpacity(0.0);
            root.addSublayer(layer);
        }
        Self {
            root,
            size: (width, height),
            arrows: Arrows::new(),
            arrow,
            ring,
        }
    }

    /// The screen has another size now.
    pub fn fit(&mut self, size: Spot) {
        self.size = size;
        let size = NSSize::new(size.0, size.1);
        self.root.setFrame(NSRect::new(NSPoint::new(0.0, 0.0), size));
    }

    pub fn draw(&self, ride: &Ride) {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        // It turns, and the light on it stays where it is.
        sprites::show(&self.arrow, Some(self.arrows.at(ride.angle)));
        self.put(&self.arrow, ride.at, ride.angle, ride.size / LARGE, 1.0);
        let (radius, visible) = ride.ring().unwrap_or((1.0, 0.0));
        self.put(
            &self.ring,
            ride.goal(),
            0.0,
            radius / sprites::RING_RADIUS,
            visible,
        );
        CATransaction::commit();
        CATransaction::flush();
    }

    fn put(&self, layer: &CALayer, (x, y): Spot, angle: f64, scale: f64, alpha: f64) {
        // Up is up here, while the angle counts with y downwards. That turns it around.
        let (sin, cos) = (-angle).sin_cos();
        layer.setPosition(CGPoint::new(x, self.size.1 - y));
        layer.setAffineTransform(CGAffineTransform {
            a: scale * cos,
            b: scale * sin,
            c: -scale * sin,
            d: scale * cos,
            tx: 0.0,
            ty: 0.0,
        });
        layer.setOpacity(alpha as f32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_finds_its_place_on_another_screen() {
        let mut stage = Stage::new(1800.0, 1169.0);
        let ride = Ride::new((300.0, 100.0));
        let place = |stage: &Stage| {
            stage.draw(&ride);
            let at = stage.arrow.position();
            (at.x, at.y)
        };
        // Up is up there.
        assert_eq!(place(&stage), (300.0, 1069.0));
        stage.fit((2560.0, 1440.0));
        assert_eq!(place(&stage), (300.0, 1340.0));
        assert_eq!(stage.root.bounds().size.width, 2560.0);
    }
}
