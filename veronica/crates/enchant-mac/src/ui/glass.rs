//! What the pointer is made of: a drop of red glass with a white line that glows sky blue. The light on it is
//! worked out for every pixel, and comes from the top left of the screen however the arrow turns.

use super::form::{Form, is_inside, nearest};
use super::motion::Spot;

/// The square that a picture shows, in lengths of the arrow: where its left and its top are, and how wide it is.
pub const LEFT: f64 = -0.2;
pub const TOP: f64 = -0.7;
pub const SPAN: f64 = 1.4;

/// Where the light comes from on the screen, 1 long.
const LIGHT: Spot = (-0.622_244, -0.782_823);
/// From the darkest red to where the light gathers.
const REDS: [[f64; 3]; 5] = [
    [232.0, 0.0, 42.0],
    [255.0, 8.0, 48.0],
    [255.0, 34.0, 54.0],
    [255.0, 84.0, 66.0],
    [255.0, 158.0, 122.0],
];
/// How much the red takes away from what is behind it, and how strong its own shadow is.
const DENSE: f64 = 1.9;
const SHADOW: f64 = 0.16;
/// How far the shadow falls.
const FALLS: Spot = (0.03, 0.05);
/// The glow of the line: how wide its light and the line it comes from are, and how strong it is.
const GLOWS: [(f64, f64, f64); 2] = [(0.062, 0.03, 0.5), (0.0217, 0.02, 0.6)];
/// How high the drop is in its middle, and how wide its rounded edge is.
const HIGH: f64 = 0.2;
const EDGE: f64 = 0.05;

pub struct Glass {
    /// How many pixels a picture has on each side.
    pub size: usize,
    points: Vec<Option<Point>>,
    /// How visible the glow is at each pixel, and the shadow if it did not fall anywhere.
    glow: Vec<f64>,
    shadow: Vec<f64>,
}

/// What the glass is like at one pixel.
struct Point {
    at: Spot,
    /// How much of the pixel is red glass, and how much of it is the line.
    glass: f64,
    line: f64,
    /// How steep the red glass is here, how thick, and how far from its edge.
    slope: Spot,
    thick: f64,
    deep: f64,
    /// The folds of the liquid.
    folds: Spot,
    /// How steep the line is here, how far out from its middle this is, and how far from the line.
    bend: Spot,
    out: f64,
    away: f64,
    /// 0 at the notch, where the edge has no line.
    lined: f64,
}

impl Glass {
    /// `line` is how thick the white line is, from its middle to its edge.
    pub fn new(size: usize, line: f64) -> Self {
        let (form, skin) = (Form::new(), Skin::new());
        let pixel = SPAN / size as f64;
        let part = |edge: f64| (edge / pixel + 0.5).clamp(0.0, 1.0);
        let places = || (0..size * size).map(|i| place(i % size, i / size, size));
        let mut glows = GLOWS.map(|_| Vec::with_capacity(size * size));
        let mut shadow = Vec::with_capacity(size * size);
        let mut points = Vec::with_capacity(size * size);
        for at in places() {
            let (edge, off, _) = nearest(&form.body, at, true);
            let (away, aside, along) = nearest(&form.line, at, false);
            let inside = is_inside(&form.body, at);
            for (glow, (_, wide, _)) in glows.iter_mut().zip(GLOWS) {
                glow.push(part(wide / 2.0 - away));
            }
            // The line gets thinner towards its two ends.
            let end = (along.min((form.line.len() - 1) as f64 - along) / 60.0).min(1.0);
            let round = line * (0.6 + 0.4 * end);
            let (glass, line) = (part(if inside { edge } else { -edge }), part(round - away));
            shadow.push(glass);
            if glass == 0.0 && line == 0.0 {
                points.push(None);
                continue;
            }
            let deep = if inside { edge } else { 0.0 };
            let (height, steep) = if inside {
                skin.at(at, edge, off)
            } else {
                (0.0, (0.0, 0.0))
            };
            let height = height.max(1e-5);
            let slope = HIGH / skin.top.sqrt() / (2.0 * height.sqrt());
            let out = (away / round).min(0.995);
            let tilt = if away > 0.0 {
                -out / (1.0 - out * out).sqrt() / away
            } else {
                0.0
            };
            points.push(Some(Point {
                at,
                glass,
                line,
                slope: (slope * steep.0, slope * steep.1),
                thick: (height / skin.top).sqrt(),
                deep,
                folds: folds(at),
                bend: (tilt * aside.0, tilt * aside.1),
                out,
                away,
                lined: rise(0.05, 0.0, away - edge),
            }));
        }
        let mut glow = vec![0.0; size * size];
        for (mut mask, (wide, _, strong)) in glows.into_iter().zip(GLOWS) {
            blur(&mut mask, size, wide / pixel);
            for (all, one) in glow.iter_mut().zip(mask) {
                *all += strong * one * (1.0 - *all);
            }
        }
        blur(&mut shadow, size, 0.034 / pixel);
        Self {
            size,
            points,
            glow,
            shadow,
        }
    }

    /// The arrow for when it is turned by this angle: red, green, blue and alpha of each pixel. The colours are
    /// already dimmed by the alpha. The picture itself is not turned.
    pub fn picture(&self, angle: f64) -> Vec<u8> {
        let (sin, cos) = angle.sin_cos();
        let back = |(x, y): Spot| (x * cos + y * sin, y * cos - x * sin);
        let (light, falls) = (back(LIGHT), back(FALLS));
        let mut all = Vec::with_capacity(self.points.len() * 4);
        for (i, point) in self.points.iter().enumerate() {
            let (x, y) = place(i % self.size, i / self.size, self.size);
            let mut ink = Ink::default();
            let covered = point.as_ref().map_or(0.0, |point| point.glass);
            let shadow = read(&self.shadow, self.size, (x - falls.0, y - falls.1));
            ink.add([200.0, 20.0, 60.0], SHADOW * shadow * (1.0 - covered));
            ink.add([70.0, 190.0, 255.0], self.glow[i]);
            if let Some(point) = point {
                point.shine(light, &mut ink);
            }
            all.extend(ink.0.map(|part| part.round().clamp(0.0, 255.0) as u8));
            all.push((ink.1 * 255.0).round() as u8);
        }
        all
    }
}

impl Point {
    /// Adds the light that comes from here, if the lamp is that way.
    fn shine(&self, light: Spot, ink: &mut Ink) {
        let mut own = Ink::default();
        if self.glass > 0.0 {
            self.red(light, &mut own);
            own.dim(self.glass);
        }
        if self.line > 0.0 {
            let long = (self.bend.0.powi(2) + self.bend.1.powi(2) + 1.0).sqrt();
            let to = -(self.bend.0 * light.0 + self.bend.1 * light.1) / long;
            let mut line = own;
            line.add([232.0, 247.0, 255.0], 0.72);
            let blue = 0.35 + 0.65 * rise(-0.3, 1.0, -to);
            line.add([84.0, 192.0, 255.0], 0.62 * self.out.powf(1.8) * blue);
            line.add([255.0; 3], 0.92 * rise(-0.3, 0.9, to));
            line.dim(self.line);
            own.dim(1.0 - self.line);
            own = Ink(std::array::from_fn(|k| own.0[k] + line.0[k]), own.1 + line.1);
        }
        ink.cover(own);
    }

    fn red(&self, light: Spot, ink: &mut Ink) {
        let long = (self.slope.0.powi(2) + self.slope.1.powi(2) + 1.0).sqrt();
        let (x, y, up) = (-self.slope.0 / long, -self.slope.1 / long, 1.0 / long);
        let to = x * light.0 + y * light.1;
        // Light comes in on the lit side, spreads, and gathers on the far one.
        let along = -((self.at.0 - 0.5) * light.0 + self.at.1 * light.1);
        let gathers = rise(-0.55, 0.62, along);
        let pool = (-to).max(0.0) * (-7.0 * self.deep).exp();
        let bright = 0.20 + 0.34 * gathers + 0.55 * pool + 0.30 * (self.folds.0 - 0.5) + 0.07 * self.folds.1
            - 0.10 * to.max(0.0) * (1.0 - self.thick);
        ink.add(
            red(bright),
            0.98 * (1.0 - (-DENSE * (0.62 + 1.05 * self.thick)).exp()),
        );
        // Soft folds of light in the liquid.
        let fold = rise(0.2, 1.0, self.folds.1).powf(2.4) * self.thick * (0.4 + 0.6 * gathers);
        ink.add([255.0, 186.0, 150.0], 0.34 * fold);
        ink.add([255.0, 176.0, 120.0], 0.55 * pool.powf(1.5));
        // What it reflects: a large soft window with a bright middle, and the sky from the other side.
        let (ahead, aside) = (2.0 * up * to, 2.0 * up * (y * light.0 - x * light.1));
        let off = (ahead - 0.72).powi(2) + 0.55 * aside.powi(2);
        let edge = 0.05 + 0.95 * (1.0 - up).powi(4);
        ink.add([255.0, 190.0, 196.0], 0.34 * (-3.4 * off).exp());
        ink.add([255.0, 240.0, 240.0], 0.42 * (-9.0 * off).exp());
        ink.add([255.0; 3], 0.8 * (-26.0 * off).exp());
        let lit = rise(-0.15, 0.9, to) * (0.3 + 0.7 * self.lined);
        ink.add([255.0, 236.0, 238.0], 0.5 * edge * lit);
        ink.add(
            [196.0, 220.0, 255.0],
            0.5 * edge * rise(0.05, 0.95, -to) * self.lined,
        );
        // The glow of the line falls on the red too.
        ink.add([150.0, 222.0, 255.0], 0.34 * (-self.away.powi(2) / 0.0011).exp());
    }
}

/// A colour that is already dimmed, and how much it covers.
#[derive(Clone, Copy, Default)]
struct Ink([f64; 3], f64);

impl Ink {
    fn add(&mut self, colour: [f64; 3], alpha: f64) {
        let alpha = alpha.clamp(0.0, 1.0);
        self.cover(Self(colour.map(|part| part * alpha), alpha));
    }

    fn cover(&mut self, top: Self) {
        self.dim(1.0 - top.1);
        *self = Self(std::array::from_fn(|k| self.0[k] + top.0[k]), self.1 + top.1);
    }

    fn dim(&mut self, part: f64) {
        *self = Self(self.0.map(|colour| colour * part), self.1 * part);
    }
}

/// The surface of a liquid that fills the outline, worked out once on a coarse grid.
struct Skin {
    heights: Vec<f64>,
    top: f64,
}

impl Skin {
    const GRID: usize = 170;

    fn new() -> Self {
        let (n, body) = (Self::GRID, Form::new().body);
        let inside: Vec<bool> = (0..n * n)
            .map(|i| is_inside(&body, place(i % n, i / n, n)))
            .collect();
        let mut heights = vec![0.0; n * n];
        let press = (SPAN / n as f64).powi(2);
        for round in 0..840 {
            for y in 1..n - 1 {
                for x in (1 + (y + round) % 2..n - 1).step_by(2) {
                    let i = y * n + x;
                    if inside[i] {
                        let around = heights[i - 1] + heights[i + 1] + heights[i - n] + heights[i + n];
                        heights[i] += 1.93 * ((around + press) / 4.0 - heights[i]);
                    }
                }
            }
        }
        let top = heights.iter().copied().fold(0.0, f64::max);
        Self { heights, top }
    }

    /// How high it is here, and how steep. Close to the edge the grid is too coarse, so there it goes straight up.
    /// `off` is the way from the edge to here, which is this long.
    fn at(&self, at: Spot, edge: f64, off: Spot) -> (f64, Spot) {
        const STEP: f64 = 0.012;
        let height = |x: f64, y: f64| read(&self.heights, Self::GRID, (at.0 + x, at.1 + y));
        let edge = edge.max(1e-4);
        let (x, y) = (off.0 / edge, off.1 / edge);
        let steep = match EDGE - edge {
            rest if rest > 0.0 => height(x * rest, y * rest) / EDGE,
            _ => 0.0,
        };
        let far = rise(0.018, EDGE, edge);
        let slope = |ahead: f64, behind: f64, up: f64| {
            far * (ahead - behind) / (2.0 * STEP) + (1.0 - far) * steep * up
        };
        (
            far * height(0.0, 0.0) + (1.0 - far) * steep * edge,
            (
                slope(height(STEP, 0.0), height(-STEP, 0.0), x),
                slope(height(0.0, STEP), height(0.0, -STEP), y),
            ),
        )
    }
}

/// The middle of this pixel, in lengths of the arrow.
fn place(x: usize, y: usize, size: usize) -> Spot {
    let at = |i: usize, start: f64| start + (i as f64 + 0.5) * SPAN / size as f64;
    (at(x, LEFT), at(y, TOP))
}

/// The value at this place, between the ones of the pixels around it.
fn read(values: &[f64], size: usize, (x, y): Spot) -> f64 {
    let pixel = |v: f64, start: f64| {
        let v = ((v - start) / SPAN * size as f64 - 0.5).clamp(0.0, size as f64 - 1.001);
        (v as usize, v.fract())
    };
    let ((x, right), (y, down)) = (pixel(x, LEFT), pixel(y, TOP));
    let row = |i: usize| values[i] * (1.0 - right) + values[i + 1] * right;
    row(y * size + x) * (1.0 - down) + row((y + 1) * size + x) * down
}

/// Makes it as soft as light that spreads this many pixels.
fn blur(values: &mut Vec<f64>, size: usize, wide: f64) {
    let reach = (3.0 * wide).ceil() as isize;
    let weights: Vec<f64> = (-reach..=reach)
        .map(|i| (-(i as f64 / wide).powi(2) / 2.0).exp())
        .collect();
    let all: f64 = weights.iter().sum();
    // Along the rows, and turned over. Twice, so it is the right way around again.
    for _ in 0..2 {
        let mut new = vec![0.0; size * size];
        for (i, value) in values.iter().enumerate().filter(|(_, value)| **value != 0.0) {
            let (x, y) = ((i % size) as isize, i / size);
            for (to, weight) in (x - reach..).zip(&weights) {
                if (0..size as isize).contains(&to) {
                    new[to as usize * size + y] += value * weight / all;
                }
            }
        }
        *values = new;
    }
}

/// From 0 at `from` to 1 at `to`, soft at both ends.
fn rise(from: f64, to: f64, value: f64) -> f64 {
    let part = ((value - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// Slow swirls: how bright the liquid is here, and where its folds are.
fn folds((x, y): Spot) -> Spot {
    let p = (3.1 * x + 2.3 * y + 1.4 * (3.7 * y + 0.6).sin()).sin();
    let q = (-2.6 * x + 4.2 * y + 1.7 * (3.1 * x - 1.1).sin() + 2.0).sin();
    let (a, b) = (4.2 * x + 0.85 * p, 4.2 * y + 0.85 * q);
    (
        0.5 + 0.5 * (1.1 * a + 0.7 * b + q).sin(),
        (1.9 * a - 1.3 * b + 1.5 * p).sin(),
    )
}

fn red(bright: f64) -> [f64; 3] {
    let bright = 4.0 * bright.clamp(0.0, 0.9999);
    let (step, part) = (bright as usize, bright.fract());
    std::array::from_fn(|k| REDS[step][k] * (1.0 - part) + REDS[step + 1][k] * part)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::LazyLock;

    static GLASS: LazyLock<Glass> = LazyLock::new(|| Glass::new(150, 0.018));

    /// Red, green, blue and alpha at a place on the arrow, from 0 to 1, before dimming.
    fn at(picture: &[u8], (x, y): Spot) -> [f64; 4] {
        let pixel = |v: f64, start: f64| ((v - start) / SPAN * GLASS.size as f64) as usize;
        let i = 4 * (pixel(y, TOP) * GLASS.size + pixel(x, LEFT));
        let [r, g, b, a] = [0, 1, 2, 3].map(|k| f64::from(picture[i + k]) / 255.0);
        if a == 0.0 {
            [0.0; 4]
        } else {
            [r / a, g / a, b / a, a]
        }
    }

    #[test]
    fn it_is_bright_red_and_lets_a_little_through() {
        let picture = GLASS.picture(0.9);
        for place in [(0.35, 0.0), (0.5, 0.1), (0.6, -0.1)] {
            let [r, g, b, a] = at(&picture, place);
            assert!(r > 0.85 && g < 0.65 && b < 0.65, "{place:?} {r} {g} {b}");
            assert!((0.6..0.99).contains(&a), "{place:?} {a}");
        }
    }

    #[test]
    fn its_line_is_white_with_blue_and_glows_sky_blue() {
        let picture = GLASS.picture(0.9);
        let form = Form::new();
        for place in form.line.iter().step_by(10) {
            let [r, g, b, a] = at(&picture, *place);
            assert!(
                b >= r - 0.02 && g > 0.6 && b > 0.8 && a > 0.8,
                "{place:?} {r} {g} {b} {a}"
            );
        }
        // Halfway along a side, a little outside of it.
        let (far, (x, y), _) = nearest(&form.line, (0.5, -0.6), false);
        let glow = at(
            &picture,
            (0.5 - x * (1.0 - 0.05 / far), -0.6 - y * (1.0 - 0.05 / far)),
        );
        assert!(
            glow[2] > glow[0] + 0.2 && (0.05..0.5).contains(&glow[3]),
            "{glow:?}"
        );
        // It fades to nothing before the picture ends.
        for i in 0..GLASS.size {
            for (x, y) in [(i, 0), (0, i), (i, GLASS.size - 1), (GLASS.size - 1, i)] {
                assert!(picture[4 * (y * GLASS.size + x) + 3] <= 2, "{x},{y}");
            }
        }
    }

    #[test]
    fn the_light_stays_where_it_is_while_the_arrow_turns() {
        let Form { line, body } = Form::new();
        for turn in 0..8 {
            let angle = f64::from(turn) * std::f64::consts::TAU / 8.0;
            let picture = GLASS.picture(angle);
            // Where the brightest part of the red glass is, seen from its middle.
            let (mut sum, mut all, mut middle, mut count) = ((0.0, 0.0), 0.0, (0.0, 0.0), 0.0);
            for i in 0..40 {
                for j in 0..40 {
                    let place = (f64::from(i) / 40.0, f64::from(j) / 40.0 - 0.5);
                    if !is_inside(&body, place) || nearest(&line, place, false).0 < 0.05 {
                        continue;
                    }
                    let shine = (at(&picture, place)[1] - 0.55).max(0.0);
                    sum = (sum.0 + shine * place.0, sum.1 + shine * place.1);
                    middle = (middle.0 + place.0, middle.1 + place.1);
                    (all, count) = (all + shine, count + 1.0);
                }
            }
            assert!(all > 0.0, "no highlight at {angle}");
            let (x, y) = (sum.0 / all - middle.0 / count, sum.1 / all - middle.1 / count);
            let seen = (
                x * angle.cos() - y * angle.sin(),
                x * angle.sin() + y * angle.cos(),
            );
            assert!(-0.62 * seen.0 - 0.78 * seen.1 > 0.0, "{seen:?} at {angle}");
        }
    }
}
