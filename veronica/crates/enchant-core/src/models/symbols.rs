//! Icons that come with the system. An icon with the same shape as one of them needs no model.
//!
//! The model took a crop button for a square, and "back 10 seconds" for a clock. Here the shape alone
//! decides, so this is right or silent, and takes a few milliseconds instead of a hundred.

use std::sync::LazyLock;

pub(super) const FILE: &str = include_str!("symbols.txt");

/// Shapes are compared as this many cells across and down.
const SIDE: usize = 24;
/// How many points are looked at for each cell, across and down.
const POINTS: usize = 4;
/// How much of the room a shape fills.
const FILLS: f32 = 0.86;
/// A drawing that differs less than this from the empty button is too faint to see.
const FAINT: f32 = 0.08;
/// From here on, a point belongs to the drawing and not to its soft edge.
const DRAWN: f32 = 0.35;
/// How much alike two shapes must be to be the same, and how much more than any other. With this, 80
/// of 100 symbols were recognised in small sizes, thin, thick and on dark, and none was mistaken.
const SAME: f32 = 0.95;
const CLEARLY: f32 = 0.02;

/// What is drawn on an icon, whatever its size and colours.
#[derive(Debug, Clone)]
pub struct Shape(Vec<f32>);

impl Shape {
    /// From RGBA pixels. `empty` is the colour that nothing is drawn with. `None` if that is all.
    pub fn of(pixels: &[u8], width: usize, empty: [u8; 3]) -> Option<Self> {
        let grey = |c: &[u8]| 0.3 * f32::from(c[0]) + 0.59 * f32::from(c[1]) + 0.11 * f32::from(c[2]);
        let empty = grey(&empty);
        let ink: Vec<f32> = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| (grey(c) - empty).abs() / 255.0)
            .collect();
        let most = ink.iter().copied().fold(0.0, f32::max);
        if most < FAINT {
            return None;
        }
        let at = |x: isize, y: isize| {
            let inside = x >= 0 && y >= 0 && (x as usize) < width;
            let ink = inside.then(|| ink.get(y as usize * width + x as usize)).flatten();
            ink.map_or(0.0, |ink| ink / most)
        };
        let drawn = || {
            (0..ink.len())
                .filter(|i| ink[*i] / most > DRAWN)
                .map(|i| (i % width, i / width))
        };
        let (left, right) = (drawn().map(|p| p.0).min()?, drawn().map(|p| p.0).max()? + 1);
        let (top, bottom) = (drawn().map(|p| p.1).min()?, drawn().map(|p| p.1).max()? + 1);
        let middle = ((left + right) as f32 / 2.0, (top + bottom) as f32 / 2.0);
        let points = SIDE * POINTS;
        let step = (right - left).max(bottom - top) as f32 / (points as f32 * FILLS);
        let place = |i: usize, middle: f32| middle + (i as f32 + 0.5 - points as f32 / 2.0) * step - 0.5;
        let mut cells = vec![0.0; SIDE * SIDE];
        for (down, across) in (0..points).flat_map(|y| (0..points).map(move |x| (y, x))) {
            let (x, y) = (place(across, middle.0), place(down, middle.1));
            let (column, row) = (x.floor() as isize, y.floor() as isize);
            let (right, below) = (x - x.floor(), y - y.floor());
            let line = |row| at(column, row) * (1.0 - right) + at(column + 1, row) * right;
            cells[down / POINTS * SIDE + across / POINTS] +=
                line(row) * (1.0 - below) + line(row + 1) * below;
        }
        Some(Self(alike_in_light(&softened(&cells))))
    }

    /// 1 is the same shape.
    fn like(&self, other: &Self) -> f32 {
        self.0.iter().zip(&other.0).map(|(a, b)| a * b).sum()
    }
}

/// A line that is a little thicker or further left should still count as the same.
fn softened(cells: &[f32]) -> Vec<f32> {
    let soft = |i: usize| {
        let (x, y) = (i % SIDE, i / SIDE);
        let (mut sum, mut weights) = (0.0, 0.0);
        for (row, column) in (y.saturating_sub(1)..=(y + 1).min(SIDE - 1))
            .flat_map(|row| (x.saturating_sub(1)..=(x + 1).min(SIDE - 1)).map(move |column| (row, column)))
        {
            let weight = [1.0, 2.0][usize::from(row == y)] * [1.0, 2.0][usize::from(column == x)];
            sum += weight * cells[row * SIDE + column];
            weights += weight;
        }
        sum / weights
    };
    (0..cells.len()).map(soft).collect()
}

/// So that multiplying two of them tells how alike they are.
fn alike_in_light(cells: &[f32]) -> Vec<f32> {
    let mean = cells.iter().sum::<f32>() / cells.len() as f32;
    let length = cells.iter().map(|c| (c - mean).powi(2)).sum::<f32>().sqrt();
    cells.iter().map(|c| (c - mean) / length.max(1e-6)).collect()
}

/// The icons of the system, drawn once.
pub struct Symbols(Vec<(&'static str, Shape)>);

impl Symbols {
    /// `draw` gives the shapes a symbol of the system can have, for example thin and thick.
    pub fn new(draw: impl Fn(&str) -> Vec<Shape>) -> Self {
        let mut all = vec![];
        for (name, symbols) in LINES.iter() {
            let shapes = symbols.iter().flat_map(|symbol| draw(symbol));
            all.extend(shapes.map(|shape| (*name, shape)));
        }
        Self(all)
    }

    /// What this icon shows and does, if it is one of them.
    pub fn name(&self, shape: &Shape) -> Option<&'static str> {
        let like: Vec<_> = self
            .0
            .iter()
            .map(|(name, known)| (*name, known.like(shape)))
            .collect();
        let (name, best) = like.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1))?;
        let others = like
            .iter()
            .filter(|(other, _)| *other != name)
            .map(|(_, like)| *like);
        (best >= SAME && best - others.fold(0.0, f32::max) >= CLEARLY).then_some(name)
    }
}

/// What it is called, and the names the system has for it.
static LINES: LazyLock<Vec<(&'static str, Vec<&'static str>)>> = LazyLock::new(|| {
    let lines = FILE.lines().filter(|line| !line.starts_with('#'));
    let read = |line: &'static str| {
        let (name, symbols) = line.split_once(" = ")?;
        Some((name, symbols.split(' ').collect()))
    };
    lines.filter_map(read).collect()
});

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// A drawing on a square button. `ink` says where, from 0 to 1 across and down.
    fn drawn(size: usize, colour: u8, empty: u8, ink: impl Fn(f32, f32) -> bool) -> Option<Shape> {
        let place = |i: usize| (i as f32 + 0.5) / size as f32;
        let pixel = |i: usize| {
            let shade = if ink(place(i % size), place(i / size)) {
                colour
            } else {
                empty
            };
            [shade, shade, shade, 255]
        };
        let pixels: Vec<u8> = (0..size * size).flat_map(pixel).collect();
        Shape::of(&pixels, size, [empty; 3])
    }

    fn ring(x: f32, y: f32) -> bool {
        (0.3..0.4).contains(&(x - 0.5).hypot(y - 0.5))
    }

    fn cross(x: f32, y: f32) -> bool {
        let (x, y) = ((x - 0.5).abs(), (y - 0.5).abs());
        x.max(y) < 0.4 && x.min(y) < 0.06
    }

    fn symbols() -> Symbols {
        Symbols::new(|name| match name {
            "plus" => vec![drawn(80, 0, 255, cross).unwrap()],
            "record.circle" => vec![drawn(80, 0, 255, ring).unwrap()],
            _ => vec![],
        })
    }

    #[test]
    fn knows_a_symbol_in_any_size_and_colour() {
        let symbols = symbols();
        for (size, colour, empty) in [(32, 0, 255), (40, 60, 245), (48, 230, 30), (100, 90, 160)] {
            let name = |ink: fn(f32, f32) -> bool| symbols.name(&drawn(size, colour, empty, ink).unwrap());
            assert_eq!(name(cross), Some("plus: add"), "{size}");
            assert_eq!(name(ring), Some("dot in a circle: record"), "{size}");
        }
        // Somewhere else on the button.
        let small = drawn(80, 0, 255, |x, y| cross(x * 2.0, y * 2.0)).unwrap();
        assert_eq!(symbols.name(&small), Some("plus: add"));
    }

    #[test]
    fn says_nothing_about_other_shapes() {
        let symbols = symbols();
        let name = |ink: &dyn Fn(f32, f32) -> bool| symbols.name(&drawn(40, 0, 255, ink).unwrap());
        assert_eq!(name(&|x, _| (0.4..0.6).contains(&x)), None);
        assert_eq!(name(&|x, y| ring(x, y) || cross(x, y)), None);
        assert_eq!(
            name(&|x, y| cross(x, y) && y < 0.56),
            None,
            "half of it is missing"
        );
    }

    #[test]
    fn says_nothing_if_two_are_equally_close() {
        let both = Symbols::new(|name| match name {
            "plus" | "xmark" => vec![drawn(80, 0, 255, cross).unwrap()],
            _ => vec![],
        });
        assert_eq!(both.name(&drawn(40, 0, 255, cross).unwrap()), None);
        // Two drawings of the same thing are no problem.
        let same = Symbols::new(|name| match name {
            "plus" | "plus.circle" => vec![drawn(80, 0, 255, cross).unwrap()],
            _ => vec![],
        });
        assert_eq!(same.name(&drawn(40, 0, 255, cross).unwrap()), Some("plus: add"));
    }

    #[test]
    fn an_empty_button_has_no_shape() {
        assert!(drawn(40, 250, 255, cross).is_none(), "too faint to see");
        assert!(drawn(40, 0, 255, |_, _| false).is_none());
        assert!(Shape::of(&[], 0, [255; 3]).is_none());
    }

    #[test]
    fn calls_things_what_the_model_calls_them() {
        let mut seen = HashSet::new();
        for (name, symbols) in LINES.iter() {
            assert!(name.contains(": "), "{name}");
            for symbol in symbols {
                assert!(seen.insert(*symbol), "{symbol} is there twice");
            }
        }
        assert!(seen.len() > 200, "{}", seen.len());
        // The same picture should not have two names, depending on who read it.
        let uses: HashSet<_> = include_str!("uses.txt")
            .lines()
            .filter_map(|l| Some(l.split_once(" = ")?.1))
            .collect();
        let pictures: HashSet<_> = uses.iter().filter_map(|name| name.split(':').next()).collect();
        for (name, _) in LINES.iter() {
            let picture = name.split(':').next().unwrap();
            assert!(uses.contains(name) || !pictures.contains(picture), "{name}");
        }
    }
}
