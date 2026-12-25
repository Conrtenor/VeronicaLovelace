//! How the pointer moves: its tip leads, and the rest swings behind it like the last waggon of a train. It comes
//! out of the menu bar, and goes back there. Only numbers, no drawing. Positions count from the top left of the
//! screen.

use super::form::REST;

pub type Spot = (f64, f64);

/// How long the arrow is in the menu bar, and while it works.
pub const SMALL: f64 = 17.0;
pub const LARGE: f64 = 1.3 * SMALL;

/// Why it goes there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Way {
    Click,
    /// It only waits there.
    Wait,
    /// Back into the menu bar.
    Home,
}

/// The pointer at one moment, and where it is going.
#[derive(Debug, Clone, Copy)]
pub struct Ride {
    from: Spot,
    to: Spot,
    way: Way,
    /// Seconds since it set off.
    t: f64,
    /// Where the tip is.
    pub at: Spot,
    /// How far it is turned around its tip. The arrow points to the left at 0, and turns clockwise.
    pub angle: f64,
    /// How fast it turns.
    spin: f64,
    /// How long it is, in points.
    pub size: f64,
}

/// The time between two steps of the swing.
const STEP: f64 = 1.0 / 480.0;
/// It turns no faster than this, in radians per second, so that it keeps its weight.
const FASTEST: f64 = 13.0;
/// How long the ring of a click takes.
const RING: f64 = 0.38;
/// Whatever happens, it lies still this long after it landed.
const SETTLES: f64 = 1.6;

impl Ride {
    /// Lies still here, in the menu bar.
    pub fn new(at: Spot) -> Self {
        Self {
            from: at,
            to: at,
            way: Way::Home,
            t: SETTLES,
            at,
            angle: REST,
            spin: 0.0,
            size: SMALL,
        }
    }

    /// Goes there from where it is now.
    pub fn set_off(&mut self, to: Spot, way: Way) {
        *self = Self {
            from: self.at,
            to,
            way,
            t: 0.0,
            ..*self
        };
    }

    /// Where it is going, or already is.
    pub fn goal(&self) -> Spot {
        self.to
    }

    pub fn goes_home(&self) -> bool {
        self.way == Way::Home
    }

    /// How long the trip takes, in seconds.
    pub fn time(&self) -> f64 {
        let far = distance(self.from, self.to);
        match self.way {
            Way::Home => (0.35 + far / 2600.0).min(0.85),
            _ => (0.09 + far / 5500.0).min(0.32),
        }
    }

    /// When it looks like it is there, although it still settles a little.
    pub fn arrives(&self) -> f64 {
        0.85 * self.time()
    }

    /// Goes on until this long after it set off.
    pub fn go_to(&mut self, t: f64) {
        while self.t < t && !self.is_still() {
            let next = (self.t + STEP).min(t);
            let (at, step) = (self.tip(next), next - self.t);
            let speed = ((at.0 - self.at.0) / step, (at.1 - self.at.1) / step);
            (self.at, self.t) = (at, next);
            self.swing(speed, step);
            if self.t > self.time() + SETTLES || self.is_almost_still() {
                (self.angle, self.spin, self.size) = (REST, 0.0, self.wants());
            }
        }
        self.t = self.t.max(t);
    }

    pub fn is_still(&self) -> bool {
        self.lies() && self.spin == 0.0 && self.angle == REST && self.size == self.wants()
    }

    fn is_almost_still(&self) -> bool {
        let size = (self.size - self.wants()).abs() < 0.03;
        self.lies() && size && self.spin.abs() < 0.03 && turn(self.angle - REST).abs() < 0.004
    }

    /// The tip is there, and the ring is gone.
    fn lies(&self) -> bool {
        self.t >= self.time() + if self.way == Way::Click { RING } else { 0.0 }
    }

    /// The ring that spreads where it clicks: how large, and how visible.
    pub fn ring(&self) -> Option<(f64, f64)> {
        let part = (self.t - self.time()) / RING;
        (self.way == Way::Click && (0.0..1.0).contains(&part)).then_some((4.0 + 18.0 * part, 1.0 - part))
    }

    /// How long it should be here.
    fn wants(&self) -> f64 {
        match self.way {
            Way::Home => SMALL + (LARGE - SMALL) * (distance(self.at, self.to) / 170.0).min(1.0),
            _ => LARGE,
        }
    }

    /// The tip pulls, and what is behind it follows. Without a pull it falls back to how it lies.
    fn swing(&mut self, (x, y): Spot, step: f64) {
        let speed = x.hypot(y);
        let pull = if speed > 1.0 {
            turn((-y).atan2(-x) - self.angle) * speed / (1.3 * self.size)
        } else {
            0.0
        };
        let falls = 9.0 * turn(REST - self.angle) * (1.0 - speed / 90.0).max(0.0);
        let rate = (pull + falls).clamp(-FASTEST, FASTEST);
        self.spin += (rate - self.spin) * (1.0 - (-24.0 * step).exp());
        self.angle += self.spin * step;
        let grows = if self.way == Way::Home { 14.0 } else { 9.0 };
        self.size += (self.wants() - self.size) * (1.0 - (-grows * step).exp());
    }

    /// Where the tip is. It sets off gently, races, lands softly, and swings a little upwards.
    fn tip(&self, t: f64) -> Spot {
        let part = (t / self.time()).clamp(0.0, 1.0);
        if part == 1.0 {
            return self.to;
        }
        let p = part.powf(0.8);
        let p = p * p * p * (10.0 - 15.0 * p + 6.0 * p * p);
        let (dx, dy) = (self.to.0 - self.from.0, self.to.1 - self.from.1);
        let far = dx.hypot(dy);
        let swing = (std::f64::consts::PI * p).sin() * (far * 0.03).min(22.0) / far.max(1.0);
        let up = if dx >= 0.0 { swing } else { -swing };
        (self.from.0 + dx * p + dy * up, self.from.1 + dy * p - dx * up)
    }
}

/// The same angle, the short way around.
pub fn turn(angle: f64) -> f64 {
    angle.sin().atan2(angle.cos())
}

fn distance(a: Spot, b: Spot) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: Spot = (1200.0, 5.0);
    const FRAME: f64 = 1.0 / 120.0;

    /// Every frame of a trip, until long after it.
    fn trip(ride: &mut Ride, to: Spot, way: Way) -> Vec<Ride> {
        ride.set_off(to, way);
        let frames = (1..=360).map(|i| {
            ride.go_to(f64::from(i) * FRAME);
            *ride
        });
        frames.collect()
    }

    #[test]
    fn it_lands_exactly_on_the_spot_in_time() {
        for (to, most) in [
            ((1190.0, 20.0), 0.13),
            ((900.0, 400.0), 0.25),
            ((-2000.0, 1500.0), 0.34),
        ] {
            let mut ride = Ride::new(HOME);
            ride.set_off(to, Way::Click);
            let time = ride.time();
            assert!(time <= most && ride.arrives() < 0.9 * time, "{time} to {to:?}");
            ride.go_to(ride.arrives());
            let (rest, all) = (distance(ride.at, to), distance(HOME, to));
            assert!(rest < 0.03 * all, "{rest} of {all} left");
            ride.go_to(time);
            assert_eq!(ride.at, to);
        }
    }

    #[test]
    fn the_rest_of_it_follows_the_tip() {
        for (to, back) in [
            ((1200.0, 1100.0), -std::f64::consts::FRAC_PI_2),
            ((100.0, 60.0), 0.0),
            ((2300.0, 50.0), std::f64::consts::PI),
        ] {
            let mut ride = Ride::new(HOME);
            ride.set_off(to, Way::Click);
            let before = turn(ride.angle - back).abs();
            ride.go_to(0.9 * ride.time());
            let after = turn(ride.angle - back).abs();
            assert!(after < 0.6 * before, "{before} {after} to {to:?}");
        }
    }

    #[test]
    fn it_never_whips_around() {
        let mut ride = Ride::new(HOME);
        for to in [(1100.0, 900.0), (1900.0, 300.0), (200.0, 310.0)] {
            let frames = trip(&mut ride, to, Way::Click);
            for two in frames.windows(2) {
                let turned = turn(two[1].angle - two[0].angle).abs();
                assert!(turned < 0.11, "{turned} at {:?}", two[0].at);
            }
        }
    }

    #[test]
    fn it_comes_to_rest_the_way_it_lies_in_the_menu_bar() {
        let mut ride = Ride::new(HOME);
        assert!(ride.is_still() && ride.size == SMALL && ride.angle == REST);
        let frames = trip(&mut ride, (400.0, 700.0), Way::Click);
        assert!(!frames[60].is_still());
        assert!(ride.is_still() && turn(ride.angle - REST) == 0.0, "{ride:?}");
    }

    #[test]
    fn it_is_a_little_larger_while_it_works_and_fits_again_at_home() {
        let mut ride = Ride::new(HOME);
        let out = trip(&mut ride, (400.0, 700.0), Way::Click);
        assert!(out.windows(2).all(|two| two[1].size >= two[0].size) && ride.size == LARGE);
        let back = trip(&mut ride, HOME, Way::Home);
        assert!(back.windows(2).all(|two| two[1].size <= two[0].size));
        assert!(
            ride.is_still() && ride.size == SMALL && ride.at == HOME,
            "{ride:?}"
        );
        // It takes its time, so that you see where it goes.
        let there = back.iter().take_while(|ride| ride.at != HOME).count();
        assert!((40..110).contains(&there), "{there}");
    }

    #[test]
    fn a_new_order_on_the_way_does_not_make_it_jump() {
        let mut ride = Ride::new(HOME);
        ride.set_off((200.0, 900.0), Way::Click);
        ride.go_to(0.1);
        let before = ride;
        ride.set_off((900.0, 100.0), Way::Click);
        ride.go_to(0.001);
        assert!(distance(before.at, ride.at) < 5.0 && turn(before.angle - ride.angle).abs() < 0.05);
    }

    #[test]
    fn a_ring_spreads_where_it_clicks_and_nowhere_else() {
        for way in [Way::Click, Way::Wait, Way::Home] {
            let mut ride = Ride::new(HOME);
            let rings = trip(&mut ride, (400.0, 700.0), way)
                .iter()
                .filter_map(Ride::ring)
                .count();
            assert_eq!(rings > 20, way == Way::Click, "{rings} for {way:?}");
            assert_eq!(ride.ring(), None);
        }
    }

    #[test]
    fn going_nowhere_is_fine() {
        let mut ride = Ride::new(HOME);
        for ride in trip(&mut ride, HOME, Way::Click) {
            assert!(ride.at == HOME && ride.angle.is_finite() && ride.size.is_finite());
        }
    }

    #[test]
    fn a_long_pause_between_two_pictures_does_no_harm() {
        let mut ride = Ride::new(HOME);
        ride.set_off((400.0, 700.0), Way::Click);
        ride.go_to(5000.0);
        assert!(ride.at == (400.0, 700.0) && ride.is_still());
    }
}
