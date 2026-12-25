//! Scrolls, and reaches what is out of sight. It never touches your mouse.

use super::*;
use crate::body::input::{Over, wheel};
use enchant_core::models::beyond::Whole;

/// How long it may take to read all of a window before it does something. Questions have more time.
const GLANCE: Duration = Duration::from_millis(600);
/// A step of the wheel, about as often as the screen is drawn.
const BEAT: Duration = Duration::from_millis(16);
/// How often it looks whether the page still moves.
const CHECK: Duration = Duration::from_millis(90);
/// If it did not move for this long, it is at its end.
const ENDED: Duration = Duration::from_millis(350);
/// How long an app may take to begin.
const ANSWER: Duration = Duration::from_millis(250);
/// It stands still if nothing changed for this long.
const STILL: Duration = Duration::from_millis(50);
/// The most for one turn of the wheel.
const MOST: f64 = 20_000.0;
/// By how many things it sees that something moves.
const PROBES: usize = 6;
/// How many rows of one list it reads to find something that is out of sight.
const MOST_ROWS: usize = 400;
const VISIBLE: &str = "AXScrollToVisible";

/// Where some things were.
type Places = Vec<(CFType, (f64, f64))>;

impl App {
    /// Everything in the window, also what is out of sight. `show` can bring that up.
    pub fn whole(&mut self) -> Option<Whole> {
        let window = self.window().or(self.place)?;
        if self.far.end == self.things.len() {
            self.things.truncate(self.far.start);
        }
        let begin = self.things.len();
        let mut walk = self.walk_all(GLANCE, true);
        for icon in &walk.icons {
            walk.items.extend(named_by_address(icon, &walk.address));
        }
        for item in &mut walk.items {
            item.id += begin;
            if [page::CELL, page::COLUMN].contains(&item.kind.as_str()) {
                item.kind = "text".into();
            }
        }
        self.things.append(&mut walk.things);
        self.far = begin..self.things.len();
        let mut items = join_labels(walk.items);
        items.retain(|item| !OF_THE_WINDOW.contains(&item.name.as_str()));
        let view = View {
            items,
            icons: vec![],
            ..self.view.clone()
        };
        let shown = walk
            .port
            .and_then(|port| common(&port, &window))
            .unwrap_or(window);
        Some(Whole { view, shown })
    }

    /// Turns the wheel at this place until the page went so far to the right and down, or ends. Goes on as long as
    /// it `may`, and returns how far it really went.
    pub fn scroll_by(
        &self,
        at: Point,
        (dx, dy): (f64, f64),
        seconds: f64,
        may: &dyn Fn() -> bool,
    ) -> Result<(f64, f64), String> {
        let gone = "The window is gone.";
        let frame = self.window().ok_or(gone)?;
        let window = capture::window_number(self.pid, &frame).ok_or(gone)?;
        let over = Over {
            pid: self.pid,
            window,
            frame,
            at,
        };
        let far = dx.abs().max(dy.abs());
        let probes = self.near(at);
        let begun = Instant::now();
        let (mut sent, mut looked) = (0.0, begun);
        let (mut moved, mut since) = ((0.0, 0.0), begun);
        while may() && sent < far {
            let part = if seconds > 0.0 {
                begun.elapsed().as_secs_f64() / seconds
            } else {
                1.0
            };
            let step = (eased(part, seconds) * far - sent).min(MOST).floor();
            if step >= 1.0 || part >= 1.0 {
                let step = step.max(1.0);
                let turn = |all: f64| (step * all / far).round() as i32;
                if !wheel(&over, turn(dx), turn(dy)) {
                    return Ok((0.0, 0.0));
                }
                sent += step;
            }
            if looked.elapsed() > CHECK {
                looked = Instant::now();
                let now = moved_by(&probes);
                if now != moved {
                    (moved, since) = (now, looked);
                } else if since.elapsed() > if now == (0.0, 0.0) { ANSWER } else { ENDED } {
                    break;
                }
            }
            sleep(BEAT);
        }
        Ok(at_rest(|| moved_by(&probes), may))
    }

    /// Brings something that `whole` found into sight, and returns how far the page went for that.
    pub fn show(&self, item: &Item, may: &dyn Fn() -> bool) -> Result<(f64, f64), String> {
        let thing = self.things.get(item.id).ok_or("It is gone.")?;
        let before = vec![(thing.clone(), place_of(thing).ok_or("It is gone.")?)];
        perform(thing, VISIBLE);
        let moved = at_rest(|| moved_by(&before), may);
        let window = self.window().ok_or("The window is gone.")?;
        let now = read(thing).0.frame.middle();
        let is_in = |now: f64, from: f64, size: f64| (from..from + size).contains(&now);
        if is_in(now.0, window.x, window.width) && is_in(now.1, window.y, window.height) {
            return Ok(moved);
        }
        // Not every app knows how to do that.
        let middle = window.middle();
        let away = (now.0 - middle.0, now.1 - middle.1);
        let is_beside = !is_in(now.0, window.x, window.width);
        let over = Point {
            x: if is_beside { middle.0 } else { now.0 },
            y: if is_beside {
                now.1.clamp(window.y + 5.0, window.y + window.height - 5.0)
            } else {
                middle.1
            },
        };
        let way = if is_beside { (away.0, 0.0) } else { (0.0, away.1) };
        self.scroll_by(over, way, 0.0, may)?;
        Ok(moved_by(&before))
    }

    /// Some things around this place, by which it can see that something moves. What is above or below it moves
    /// with it, and so does what is around it.
    fn near(&self, at: Point) -> Places {
        let items = self.view.items.iter().filter(|item| {
            let frame = &item.frame;
            !item.around && item.kind != "menu" && (frame.x..frame.x + frame.width).contains(&at.x)
        });
        let mut items: Vec<&Item> = items.collect();
        let far = |item: &Item| (item.frame.middle().1 - at.y).abs();
        items.sort_by(|a, b| far(a).total_cmp(&far(b)));
        let known = items
            .iter()
            .take(PROBES)
            .filter_map(|item| self.things.get(item.id))
            .cloned();
        let mut there = self.at((at.x, at.y));
        let mut around = vec![];
        for _ in 0..4 {
            let Some(thing) = there else { break };
            there = get(&thing, kAXParentAttribute);
            around.push(thing);
        }
        known
            .chain(around)
            .filter_map(|thing| place_of(&thing).map(|place| (thing, place)))
            .collect()
    }
}

/// The rows of a list with those that are out of sight on both sides of what you see.
pub(super) fn with_all_rows(list: &CFType, shown: Vec<CFType>) -> Vec<CFType> {
    let all = |what: &str| get(list, what).map(|all| elements(&all)).unwrap_or_default();
    let mut rows = all(kAXRowsAttribute);
    if rows.is_empty() {
        rows = all(kAXChildrenAttribute);
    }
    let marks: Vec<usize> = rows.iter().map(mark_of).collect();
    let is_shown: HashSet<usize> = shown.iter().map(mark_of).collect();
    let near = near_shown(&marks, &is_shown, MOST_ROWS);
    let known: HashSet<usize> = marks[near.clone()].iter().copied().collect();
    let others = shown.into_iter().filter(|thing| !known.contains(&mark_of(thing)));
    others.chain(rows.drain(near)).collect()
}

/// At most this many rows, with those that you can see in their middle if there are more.
fn near_shown(rows: &[usize], shown: &HashSet<usize>, most: usize) -> Range<usize> {
    let first = rows.iter().position(|row| shown.contains(row)).unwrap_or(0);
    let last = rows.iter().rposition(|row| shown.contains(row)).unwrap_or(first);
    let from = ((first + last) / 2)
        .saturating_sub(most / 2)
        .min(rows.len().saturating_sub(most));
    from..rows.len().min(from + most)
}

/// How much of the way is done after this part of the time. A quick turn ends softly, and a slow one goes evenly.
fn eased(part: f64, seconds: f64) -> f64 {
    let part = part.clamp(0.0, 1.0);
    if seconds > 1.0 {
        part
    } else {
        1.0 - (1.0 - part).powi(3)
    }
}

/// Where it is, without asking for anything else.
fn place_of(thing: &CFType) -> Option<(f64, f64)> {
    Some(pair(&get(thing, kAXPositionAttribute)?, kAXValueTypeCGPoint))
}

/// How far the page went, seen by these. What stays at its place, like a bar at the top, does not count.
fn moved_by(places: &Places) -> (f64, f64) {
    let went = places.iter().filter_map(|(thing, before)| {
        let now = place_of(thing)?;
        Some((before.0 - now.0, before.1 - now.1))
    });
    let size = |way: &(f64, f64)| way.0.abs().max(way.1.abs());
    went.max_by(|a, b| size(a).total_cmp(&size(b)))
        .unwrap_or_default()
}

/// Waits until it moves and stands still again, or until it is clear that it does not move.
fn at_rest(moved: impl Fn() -> (f64, f64), may: &dyn Fn() -> bool) -> (f64, f64) {
    let begun = Instant::now();
    let (mut last, mut since) = (moved(), begun);
    loop {
        sleep(BEAT);
        let now = moved();
        if now != last {
            (last, since) = (now, Instant::now());
        }
        let patience = if now == (0.0, 0.0) { ANSWER } else { STILL };
        if since.elapsed() > patience || begun.elapsed() > ENDED || !may() {
            return now;
        }
    }
}

/// The part that both have.
fn common(a: &Rect, b: &Rect) -> Option<Rect> {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    let width = (a.x + a.width).min(b.x + b.width) - x;
    let height = (a.y + a.height).min(b.y + b.height) - y;
    (width > 0.0 && height > 0.0).then_some(Rect { x, y, width, height })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quick_turn_ends_softly_and_a_slow_one_goes_evenly() {
        assert_eq!(
            (eased(0.0, 0.3), eased(1.0, 0.3), eased(2.0, 0.3)),
            (0.0, 1.0, 1.0)
        );
        assert!(eased(0.5, 0.3) > 0.8);
        assert_eq!(eased(0.5, 4.0), 0.5);
    }

    #[test]
    fn reads_the_rows_around_those_that_you_can_see() {
        let rows: Vec<usize> = (100..200).collect();
        let near = |shown: Range<usize>, most| near_shown(&rows, &shown.collect(), most);
        assert_eq!(near(150..160, 400), 0..100, "all, if there are not many");
        assert_eq!(near(150..160, 20), 44..64);
        assert_eq!((near(100..110, 20), near(190..200, 20)), (0..20, 80..100));
        assert_eq!(near(0..0, 20), 0..20);
        assert_eq!(near_shown(&[], &HashSet::new(), 20), 0..0);
    }

    #[test]
    fn a_page_is_seen_in_its_window() {
        let rect = |x, y, width, height| Rect { x, y, width, height };
        let window = rect(100.0, 100.0, 800.0, 600.0);
        assert_eq!(common(&rect(100.0, -900.0, 800.0, 5000.0), &window), Some(window));
        assert_eq!(
            common(&rect(300.0, 180.0, 900.0, 520.0), &window),
            Some(rect(300.0, 180.0, 600.0, 520.0))
        );
        assert_eq!(common(&rect(0.0, 0.0, 50.0, 50.0), &window), None);
    }
}
