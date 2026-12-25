//! The shape of the pointer: an arrow whose outline rolls up into an open spiral in each wing. Only numbers, no
//! drawing. The tip is at (0, 0), the arrow points to the left and is about 1 long, and y counts downwards.

use super::motion::Spot;

/// The corners it was drawn from: tip, left wing, notch and right wing, in points.
const CORNERS: [Spot; 4] = [(0.0, 0.0), (7.6, 25.5), (12.2, 14.9), (23.4, 9.8)];
/// How long that arrow is.
const LONG: f64 = 26.0;
/// How it lies when it rests: this far turned from pointing to the left.
pub const REST: f64 = 0.884_701_452;
/// How much wider it is on every side, so that the spirals have room.
const WIDER: f64 = 0.052;
/// How round the tip and the notch are.
const TIP: f64 = 0.19;
const NOTCH: f64 = 0.06;
/// A spiral begins this wide, gets this much narrower each time around, and goes around this often.
const WIDE: f64 = 0.18;
const NARROWER: f64 = 0.108;
const TIMES: f64 = 1.5;
/// How many points there are for each time around.
const STEPS: usize = 60;

pub struct Form {
    /// The white line, in one go: out of one spiral, around the tip and into the other. Its ends stay open.
    pub line: Vec<Spot>,
    /// The edge of the glass, all the way around. There is no line at the notch between the wings.
    pub body: Vec<Spot>,
}

impl Form {
    pub fn new() -> Self {
        let (sin, cos) = REST.sin_cos();
        let flat = CORNERS.map(|(x, y)| ((x * cos + y * sin) / LONG, (y * cos - x * sin) / LONG));
        let [tip, left, notch, right] = widened(flat, WIDER);
        let (one, other) = (roll(tip, left, notch), roll(tip, right, notch));
        let front = corner(one.path[0], tip, other.path[0], TIP);
        // Where the two back edges meet.
        let (from, to) = (one.path[one.leaves], other.path[other.leaves]);
        let far = cross(minus(to, from), other.back) / cross(one.back, other.back);
        let meet = (from.0 + one.back.0 * far, from.1 + one.back.1 * far);
        let back = corner(from, meet, to, NOTCH);

        let (coming, going) = (one.path.iter().rev(), other.path.iter());
        let mut line: Vec<Spot> = coming.chain(&front).chain(going).copied().collect();
        let (coming, going) = (one.path[..=one.leaves].iter().rev(), &other.path[..=other.leaves]);
        let mut body: Vec<Spot> = coming
            .chain(&front)
            .chain(going)
            .chain(back.iter().rev())
            .copied()
            .collect();
        // The outer edge of the line touches the spot, not its middle.
        let first = front.iter().map(|at| at.0).fold(f64::MAX, f64::min) - 0.032;
        for at in line.iter_mut().chain(&mut body) {
            at.0 -= first;
        }
        Self { line, body }
    }
}

struct Roll {
    /// From where it touches the side of the arrow to its inner end.
    path: Vec<Spot>,
    /// Here it runs along the back edge. Further on it is inside the glass.
    leaves: usize,
    /// The way along the back edge, to the notch.
    back: Spot,
}

/// Rolls up the side from the tip to this wing.
fn roll(tip: Spot, wing: Spot, notch: Spot) -> Roll {
    let side = way(tip, wing);
    let round = |i: usize| i as f64 / STEPS as f64;
    let spiral: Vec<Spot> = (0..=(TIMES * STEPS as f64) as usize)
        .map(|i| {
            let (angle, wide) = (round(i) * std::f64::consts::TAU, WIDE - NARROWER * round(i));
            (wide * angle.cos(), -side.1.signum() * wide * angle.sin())
        })
        .collect();
    // Turned so that it goes on the way the side does.
    let begins = way(spiral[0], spiral[1]);
    let (sin, cos) = (side.1.atan2(side.0) - begins.1.atan2(begins.0)).sin_cos();
    let turned = spiral.iter().map(|(x, y)| (x * cos - y * sin, x * sin + y * cos));
    let turned: Vec<Spot> = turned.collect();
    let along = |at: Spot| at.0 * side.0 + at.1 * side.1;
    let most = turned.iter().map(|at| along(*at)).fold(f64::MIN, f64::max);
    let far = along(wing) - 0.03 - most - along(tip) + along(turned[0]);
    let at = minus((tip.0 + side.0 * far, tip.1 + side.1 * far), turned[0]);
    let path: Vec<Spot> = turned.iter().map(|(x, y)| (x + at.0, y + at.1)).collect();
    let back = way(wing, notch);
    let off = |i: usize| cross(way(path[i], path[i + 1]), back);
    let leaves = (15..50).find(|i| off(*i) * off(i + 1) <= 0.0).unwrap_or(50);
    Roll { path, leaves, back }
}

/// The same corners with every side moved outwards.
fn widened(corners: [Spot; 4], by: f64) -> [Spot; 4] {
    let side = |i: usize| {
        let (from, to) = (corners[i % 4], corners[(i + 1) % 4]);
        let along = way(from, to);
        ((from.0 - along.1 * by, from.1 + along.0 * by), along)
    };
    std::array::from_fn(|i| {
        let ((from, along), (next, on)) = (side(i + 3), side(i));
        let far = cross(minus(next, from), on) / cross(along, on);
        (from.0 + along.0 * far, from.1 + along.1 * far)
    })
}

/// A round corner at `at`, on the way from `from` to `to`.
fn corner(from: Spot, at: Spot, to: Spot, round: f64) -> Vec<Spot> {
    let (a, b) = (way(at, from), way(at, to));
    let half = (a.0 * b.0 + a.1 * b.1).acos() / 2.0;
    let middle = way((0.0, 0.0), (a.0 + b.0, a.1 + b.1));
    let centre = (
        at.0 + middle.0 * round / half.sin(),
        at.1 + middle.1 * round / half.sin(),
    );
    let angle = |along: Spot| {
        let touch = minus(
            (
                at.0 + along.0 * round / half.tan(),
                at.1 + along.1 * round / half.tan(),
            ),
            centre,
        );
        touch.1.atan2(touch.0)
    };
    let begins = angle(a);
    let turn = super::motion::turn(angle(b) - begins);
    let points = (0..=30).map(|i| (begins + turn * f64::from(i) / 30.0).sin_cos());
    points
        .map(|(sin, cos)| (centre.0 + round * cos, centre.1 + round * sin))
        .collect()
}

fn minus(a: Spot, b: Spot) -> Spot {
    (a.0 - b.0, a.1 - b.1)
}

fn cross(a: Spot, b: Spot) -> f64 {
    a.0 * b.1 - a.1 * b.0
}

/// The way from one place to another, 1 long.
fn way(from: Spot, to: Spot) -> Spot {
    let (x, y) = minus(to, from);
    (x / x.hypot(y), y / x.hypot(y))
}

/// How far this place is from the path, the way from there to here, and where on the path that is, in points of it.
pub fn nearest(path: &[Spot], at: Spot, closed: bool) -> (f64, Spot, f64) {
    let (mut best, mut found) = (f64::MAX, ((0.0, 0.0), 0.0));
    for i in 0..path.len() - usize::from(!closed) {
        let (from, to) = (path[i], path[(i + 1) % path.len()]);
        let (side, here) = (minus(to, from), minus(at, from));
        let long = (side.0 * side.0 + side.1 * side.1).max(1e-12);
        let part = ((here.0 * side.0 + here.1 * side.1) / long).clamp(0.0, 1.0);
        let off = (here.0 - side.0 * part, here.1 - side.1 * part);
        let away = off.0 * off.0 + off.1 * off.1;
        if away < best {
            (best, found) = (away, (off, i as f64 + part));
        }
    }
    (best.sqrt(), found.0, found.1)
}

pub fn is_inside(body: &[Spot], (x, y): Spot) -> bool {
    let sides = body.iter().zip(body.iter().cycle().skip(1));
    let crossed =
        sides.filter(|(a, b)| (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0);
    crossed.count() % 2 == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn far(a: Spot, b: Spot) -> f64 {
        (a.0 - b.0).hypot(a.1 - b.1)
    }

    #[test]
    fn the_tip_is_where_it_clicks() {
        let form = Form::new();
        let first = form
            .body
            .iter()
            .copied()
            .fold((9.0, 9.0), |a, b| if b.0 < a.0 { b } else { a });
        assert!(
            (0.0..0.05).contains(&first.0) && first.1.abs() < 0.08,
            "{first:?}"
        );
        let end = form.body.iter().map(|at| at.0).fold(0.0, f64::max);
        assert!((0.8..1.05).contains(&end), "{end}");
    }

    #[test]
    fn the_line_flows_without_a_corner() {
        let line = Form::new().line;
        assert!(line.len() > 100);
        let way = |a: Spot, b: Spot| (b.1 - a.1).atan2(b.0 - a.0);
        let steps: Vec<Spot> = line.iter().copied().fold(vec![], |mut all, at| {
            if all.last().is_none_or(|last| far(*last, at) > 1e-4) {
                all.push(at);
            }
            all
        });
        for part in steps.windows(3) {
            let turn = way(part[1], part[2]) - way(part[0], part[1]);
            let turn = turn.sin().atan2(turn.cos()).abs();
            assert!(turn < 0.2, "{turn} at {:?}", part[1]);
        }
    }

    #[test]
    fn the_spirals_end_inside_and_do_not_meet() {
        let form = Form::new();
        let (one, other) = (form.line[0], form.line[form.line.len() - 1]);
        assert!(is_inside(&form.body, one) && is_inside(&form.body, other));
        assert!(
            far(one, other) > 0.4 && one.1 * other.1 < 0.0,
            "{one:?} {other:?}"
        );
        // The notch between the wings has no line.
        let notch = form
            .body
            .iter()
            .copied()
            .filter(|at| at.1.abs() < 0.08 && at.0 > 0.3);
        for at in notch {
            assert!(nearest(&form.line, at, false).0 > 0.08, "{at:?}");
        }
    }

    #[test]
    fn it_still_has_the_shape_of_the_old_arrow() {
        let body = Form::new().body;
        // The old one, from its tip along its middle: a wing, the notch and the other wing.
        for (corner, most) in [((0.96, 0.36), 0.12), ((0.74, 0.0), 0.13), ((0.87, -0.4), 0.14)] {
            let away = nearest(&body, corner, true).0;
            assert!(away < most, "{away} at {corner:?}");
        }
        assert!(is_inside(&body, (0.4, 0.0)) && !is_inside(&body, (0.95, 0.0)));
    }

    #[test]
    fn measures_the_way_to_a_path() {
        let square = [(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)];
        let (away, way, place) = nearest(&square, (1.0, 0.5), true);
        assert!((away - 0.5).abs() < 1e-9 && way == (0.0, 0.5) && (place - 0.5).abs() < 1e-9);
        assert_eq!(nearest(&square, (-1.0, 1.0), true).0, 1.0);
        // Without the side that closes it.
        assert!(nearest(&square, (-1.0, 1.0), false).0 > 1.4);
        assert!(is_inside(&square, (1.0, 1.0)) && !is_inside(&square, (3.0, 1.0)));
    }
}
