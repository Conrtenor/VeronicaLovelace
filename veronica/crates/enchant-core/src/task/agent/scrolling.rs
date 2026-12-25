//! Scrolling when you ask for it, and reaching what is out of sight when you need something there.

use super::*;
use crate::action::{Pace, Part, Way};
use crate::models::beyond::{self, Whole};
use crate::models::scrolling::{self, Far, Order};
use std::collections::HashSet;

/// A page is this much of what you can see. A little of the old one stays, so nothing is skipped.
const PAGE: f64 = 0.85;
/// Farther than any page goes. It ends where the page ends.
const ENDLESS: f64 = 1e6;
/// How often it goes on because more was loaded, if you want to get to the end.
const MAX_LOADS: usize = 5;
/// How often it goes on until it sees something. Some pages never end.
const MAX_SEARCH: usize = 60;
/// How many things out of sight the model gets at once, and how often.
const GROUP: usize = 40;
const MAX_GROUPS: usize = 6;

/// Something out of sight that was brought up, where it is now.
type Shown = (View, Option<Item>);

/// How many seconds a page takes.
fn seconds(pace: Pace, pages: f64) -> f64 {
    let one = match pace {
        Pace::Slowest => 9.0,
        Pace::Slow => 4.0,
        Pace::Usual => 0.35,
        Pace::Fast => 0.12,
    };
    one * pages
}

fn is_slow(pace: Pace) -> bool {
    matches!(pace, Pace::Slow | Pace::Slowest)
}

fn sideways(way: Way) -> bool {
    matches!(way, Way::Left | Way::Right)
}

fn page_of(whole: &Whole, way: Way) -> f64 {
    PAGE * if sideways(way) {
        whole.shown.width
    } else {
        whole.shown.height
    }
}

fn name_of(way: Way) -> &'static str {
    match way {
        Way::Up => "up",
        Way::Down => "down",
        Way::Left => "to the left",
        Way::Right => "to the right",
    }
}

fn end_of(way: Way) -> &'static str {
    match way {
        Way::Up => "at the top",
        Way::Down => "at the bottom",
        Way::Left | Way::Right => "at the end",
    }
}

/// Where to turn the wheel, the best place first.
fn places_for(order: &Order, whole: &Whole, way: Way) -> Vec<Point> {
    let named = order.near.as_ref().and_then(|near| whole.find(near, None));
    let item = named.map(|i| &whole.view.items[i]);
    // Where it is itself, if you can see it, or else that part of the window.
    let over = item.map(|item| {
        let (x, y) = item.frame.middle();
        let (left, top) = (whole.shown.x + 5.0, whole.shown.y + 5.0);
        let is_out = whole.is_out(item);
        Point {
            x: x.clamp(left, left + whole.shown.width - 10.0),
            y: if is_out {
                whole.shown.middle().1
            } else {
                y.clamp(top, top + whole.shown.height - 10.0)
            },
        }
    });
    over.into_iter().chain(whole.places(way, order.part)).collect()
}

/// Its name for the person, not a whole paragraph.
fn short(item: &Item) -> String {
    let name = matcher::label(item);
    match name.char_indices().nth(60) {
        Some((end, _)) => format!("{}…", name[..end].trim_end()),
        None => name.into(),
    }
}

impl Task<'_> {
    /// Scrolls the way you said it. If something was `opened` before, it may still be loading.
    pub(super) fn scroll(&mut self, said: &str, view: &View, opened: bool) -> Result<String, Outcome> {
        let order = scrolling::parse(said).ok_or_else(|| Outcome::NotFound(said.into()))?;
        self.may_scroll = None;
        let nothing = || Outcome::Failed("There is nothing to scroll here.".into());
        let mut whole = self.body.whole().ok_or_else(nothing)?;
        let last = *self.mind.way();
        let way = order.way.or(last.filter(|_| order.again));
        if let Some(what) = &order.until {
            return self.scroll_to(&order, way, what, whole);
        }
        let way = way.unwrap_or_else(|| whole.usual_way(order.part));
        *self.mind.way() = Some(way);
        let page = page_of(&whole, way);
        let (far, time) = match order.far {
            // That is a part of what you see, and not of a page.
            Far::Pages(n) if n < 1.0 => (n * page / PAGE, seconds(order.pace, n)),
            Far::Pages(n) => (n * page, seconds(order.pace, n)),
            Far::End if !is_slow(order.pace) => (ENDLESS, 0.0),
            Far::End => (ENDLESS, seconds(order.pace, ENDLESS / page)),
            Far::On => {
                // Nobody says stop if it is over in a moment.
                let pace = match order.pace {
                    Pace::Usual => Pace::Slow,
                    Pace::Fast => Pace::Usual,
                    slow => slow,
                };
                (ENDLESS, seconds(pace, ENDLESS / page))
            }
        };
        let mut spot = self.turn(&places_for(&order, &whole, way), way, far, time)?;
        if spot.is_none() && opened && self.settle(view, LOADING, View::eq)?.1 {
            whole = self.body.whole().ok_or_else(nothing)?;
            spot = self.turn(&places_for(&order, &whole, way), way, far, time)?;
        }
        let Some(spot) = spot else {
            return match whole.goes_on(way.back()) {
                true => Ok(format!("stay {}", end_of(way))),
                false => Err(nothing()),
            };
        };
        let loads = match order.far {
            Far::Pages(_) => 0,
            Far::End => MAX_LOADS,
            Far::On => usize::MAX,
        };
        // Old messages load at the top of a chat, but a page begins there.
        let may_load = way != Way::Up || messages::message_field(view).is_some();
        let mut known = whole.names();
        for _ in 0..loads {
            if !may_load {
                break;
            }
            let Some(more) = self.more_than(&known)? else {
                break;
            };
            known = more.names();
            if self.turn(&[spot], way, far, time)?.is_none() {
                break;
            }
        }
        Ok(format!(
            "{} in {}",
            said.trim_end_matches(['.', '!']).to_lowercase(),
            view.app_name
        ))
    }

    /// Turns the wheel this far, at the first of these places where that does something, and says which one that is.
    fn turn(&mut self, places: &[Point], way: Way, far: f64, seconds: f64) -> Result<Option<Point>, Outcome> {
        let (dx, dy) = match way {
            Way::Up => (0.0, -far),
            Way::Down => (0.0, far),
            Way::Left => (-far, 0.0),
            Way::Right => (far, 0.0),
        };
        for at in places {
            let action = Action::Scroll {
                at: *at,
                dx,
                dy,
                seconds,
            };
            self.still_running()?;
            let target = self.body.target(&action, None);
            let target = target.ok_or_else(|| Outcome::Stuck("The screen changed.".into()))?;
            // Your yes is for all of one order, but only in this app.
            let verdict = lock(self.policy).check(&action, &target);
            let is_new = self.may_scroll.as_ref() != Some(&target.app_id);
            if is_new || matches!(verdict, Verdict::Refuse(_)) {
                self.permit(&action, &target)?;
                self.may_scroll = Some(target.app_id.clone());
            }
            self.body.point(*at);
            self.perform(&action, &describe(&action, &target))?;
            let (x, y) = self.body.moved();
            if x.abs().max(y.abs()) >= 1.0 {
                return Ok(Some(*at));
            }
        }
        Ok(None)
    }

    /// Waits until there is something that was not there before. `None` if nothing comes.
    fn more_than(&mut self, known: &HashSet<(String, String)>) -> Result<Option<Whole>, Outcome> {
        let begun = Instant::now();
        loop {
            let whole = self.body.whole();
            self.still_running()?;
            if let Some(whole) = whole
                && !whole.names().is_subset(known)
            {
                return Ok(Some(whole));
            }
            if begun.elapsed() > LOADING {
                return Ok(None);
            }
            sleep(PAUSE);
        }
    }

    /// Scrolls until you can see this. Where that is, is mostly known before it moves.
    fn scroll_to(
        &mut self,
        order: &Order,
        way: Option<Way>,
        what: &str,
        whole: Whole,
    ) -> Result<String, Outcome> {
        let going = way.unwrap_or_else(|| whole.usual_way(order.part));
        *self.mind.way() = Some(going);
        let app = whole.view.app_name.clone();
        let slow = is_slow(order.pace);
        let mut whole = whole;
        let mut spot = None;
        let mut is_end = false;
        for _ in 0..MAX_SEARCH {
            if let Some(i) = whole.find(what, way) {
                return self.go_to_thing(order.pace, what, whole, i);
            }
            if is_end {
                break;
            }
            // All that is known was looked at, so it can go to the end of that.
            let page = page_of(&whole, going);
            let far = if slow { page } else { page.max(whole.room(going)) };
            let time = if slow {
                seconds(order.pace, 1.0)
            } else {
                seconds(order.pace, 1.0).min(0.5)
            };
            let known = whole.names();
            let places = spot.map_or_else(|| places_for(order, &whole, going), |spot| vec![spot]);
            let moved = self.turn(&places, going, far, time)?;
            spot = moved.or(spot);
            let now = self
                .body
                .whole()
                .filter(|now| moved.is_some() && (slow || !now.names().is_subset(&known)));
            whole = match now {
                Some(now) => now,
                None => match self.more_than(&known)? {
                    Some(more) => more,
                    None => break,
                },
            };
            // Something may change on a page that is at its end, but then this was the last look.
            is_end = moved.is_none() && !whole.goes_on(going);
        }
        let app = if app.is_empty() {
            String::new()
        } else {
            format!(" in {app}")
        };
        let far = if is_end || spot.is_some() {
            "to the end"
        } else {
            "as far as I could"
        };
        let what = what.trim_matches(['"', '“', '”']);
        self.log("not seen", json!({"app": app}));
        let way = name_of(going);
        Err(Outcome::NotFound(format!(
            "I scrolled {way} {far} and did not see \"{what}\"."
        )))
    }

    /// Goes to something that it knows.
    fn go_to_thing(
        &mut self,
        pace: Pace,
        what: &str,
        mut whole: Whole,
        mut i: usize,
    ) -> Result<String, Outcome> {
        let app = whole.view.app_name.clone();
        let label = short(&whole.view.items[i]);
        if !whole.is_out(&whole.view.items[i]) {
            return Ok(format!("see \"{label}\" in {app}"));
        }
        if is_slow(pace) {
            let item = &whole.view.items[i];
            let away = whole.away(item);
            let way = if away < 0.0 { Way::Up } else { Way::Down };
            // Where it is tells which part has to move.
            let (left, right) = (whole.shown.x + 5.0, whole.shown.x + whole.shown.width - 5.0);
            let over = Point {
                x: item.frame.middle().0.clamp(left, right),
                y: whole.shown.middle().1,
            };
            let places = [vec![over], whole.places(way, Part::Main)].concat();
            let time = seconds(pace, away.abs() / page_of(&whole, way));
            self.turn(&places, way, away.abs(), time)?;
            if let Some(now) = self.body.whole()
                && let Some(there) = now.find(what, None)
            {
                (whole, i) = (now, there);
            }
        }
        if whole.is_out(&whole.view.items[i]) && self.show(&whole, i)?.is_none() {
            return Err(Outcome::Stuck(format!(
                "I found \"{label}\", but could not get there."
            )));
        }
        Ok(format!("scroll to \"{label}\" in {app}"))
    }

    /// Brings this into sight, and tells where it is then. `None` if that did not work.
    pub(super) fn show(&mut self, whole: &Whole, i: usize) -> Result<Option<Shown>, Outcome> {
        let item = &whole.view.items[i];
        let action = Action::Show { id: item.id };
        self.still_running()?;
        let Some(what) = self.get_permission(&action, Some(item))? else {
            return Ok(None);
        };
        self.perform(&action, &what)?;
        let (x, y) = self.body.moved();
        if x.abs().max(y.abs()) < 1.0 {
            return Ok(None);
        }
        // That is surely something else, so it only waits until the screen stands still.
        let view = self.settle(&whole.view, SCROLLING, View::eq)?.0;
        let mut there = item.clone();
        (there.frame.x, there.frame.y) = (there.frame.x - x, there.frame.y - y);
        let now = beyond::same(&view, &there).cloned();
        Ok(Some((view, now)))
    }

    /// If something out of sight fits what you said better than all that you can see, it brings that up. Returns
    /// the screen then, and the thing if that is surely the one.
    pub(super) fn bring_up(&mut self, what: &str, view: &View) -> Result<Option<Shown>, Outcome> {
        let is_here = || matcher::named(view, what).is_some() || beyond::can_see(view, what);
        if splitter::asks_for_text(what) || !order::counts(what) && is_here() {
            return Ok(None);
        }
        let Some(whole) = self.body.whole() else {
            return Ok(None);
        };
        if let Some(i) = order::further_down(&whole, what) {
            return self.show(&whole, i);
        }
        let Some(i) = whole.better(what) else {
            return Ok(None);
        };
        let all = beyond::with_all_words(&whole.view, what);
        if all.len() > 1 && all.iter().any(|i| whole.is_out(&whole.view.items[*i])) {
            return Err(which_one(&whole.view, &all));
        }
        // "Close the window" is a command, whatever a page has on it.
        if what.split_whitespace().count() <= SHORT
            && matches!(
                self.command_named(None, what)?,
                Named::Command(_) | Named::Greyed(_)
            )
        {
            return Ok(None);
        }
        let only = all.first().copied();
        let shown = self.show(&whole, only.unwrap_or(i))?;
        Ok(shown.map(|(view, thing)| (view, thing.filter(|_| only.is_some()))))
    }

    /// Nothing that you can see fits. The model gets what is out of sight, and what only loads further down or up.
    pub(super) fn look_out_of_sight(
        &mut self,
        view: &View,
        what: &str,
    ) -> Result<Option<(Plan, View)>, Outcome> {
        let mut known = None;
        for way in [Way::Down, Way::Up] {
            let Some(whole) = self.body.whole() else {
                return Ok(None);
            };
            let seen = Whole {
                view: view.clone(),
                shown: whole.shown,
            };
            let known = known.get_or_insert_with(|| seen.names());
            if let Some(found) = self.look_along(way, whole, known, what)? {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    /// The same in one direction. If there is nothing, it goes back to where it began.
    fn look_along(
        &mut self,
        way: Way,
        mut whole: Whole,
        known: &mut HashSet<(String, String)>,
        what: &str,
    ) -> Result<Option<(Plan, View)>, Outcome> {
        let (mut gone, mut spot) = (0.0, None);
        for _ in 0..MAX_PAGES {
            let is_new = |item: &Item| !known.contains(&(item.kind.clone(), item.name.clone()));
            whole.view.items.retain(is_new);
            // If only one has all your words, no model has to say which one it is.
            if let [i] = beyond::with_all_words(&whole.view, what)[..]
                && let Some((view, Some(now))) = self.show(&whole, i)?
            {
                return Ok(Some((use_item(&now, 1, None), view)));
            }
            for group in whole.groups(GROUP, MAX_GROUPS) {
                let Some((actions, Some(item))) = self.decide_by_list(&group, what, true)? else {
                    continue;
                };
                let i = whole.view.items.iter().position(|other| other.id == item.id);
                if let Some(i) = i
                    && let Some((view, Some(now))) = self.show(&whole, i)?
                {
                    return Ok(Some(((moved_to(actions, &item, &now), Some(now)), view)));
                }
            }
            known.extend(whole.names());
            // It would be a nuisance if you had to approve this.
            let Some(all) = self.body.whole().filter(|all| all.goes_on(way)) else {
                break;
            };
            let places = [spot.unwrap_or_else(|| all.places(way, Part::Main)[0])];
            let far = page_of(&all, way).max(all.room(way));
            let action = Action::Scroll {
                at: places[0],
                dx: 0.0,
                dy: if way == Way::Up { -far } else { far },
                seconds: 0.0,
            };
            let target = self.body.target(&action, None);
            let verdict = target.map(|target| lock(self.policy).check(&action, &target));
            if verdict != Some(Verdict::Allow) {
                break;
            }
            let Some(moved) = self.turn(&places, way, far, 0.0)? else {
                break;
            };
            spot = Some(moved);
            gone += self.body.moved().1.abs();
            let Some(more) = self.more_than(known)? else {
                break;
            };
            whole = more;
        }
        if let Some(spot) = spot {
            self.turn(&[spot], way.back(), gone, 0.0)?;
        }
        Ok(None)
    }
}

/// Asks back, because all of these fit what you said.
pub(super) fn which_one(view: &View, all: &[usize]) -> Outcome {
    const MOST: usize = 4;
    let mut names: Vec<String> = all
        .iter()
        .take(MOST)
        .map(|i| format!("\"{}\"", short(&view.items[*i])))
        .collect();
    let last = names.pop().unwrap_or_default();
    let names = format!("{} and {last}", names.join(", "));
    let more = if all.len() > MOST { " and more" } else { "" };
    Outcome::Stuck(format!(
        "I found more than one: {names}{more}. Say more of the name."
    ))
}

/// The same actions for the thing where it is now.
fn moved_to(actions: Vec<Action>, from: &Item, now: &Item) -> Vec<Action> {
    let (from, to) = (from.frame.middle(), now.frame.middle());
    let moved = |action: Action| match action {
        Action::Click { at, button, count } => Action::Click {
            at: Point {
                x: at.x + to.0 - from.0,
                y: at.y + to.1 - from.1,
            },
            button,
            count,
        },
        other => other,
    };
    actions.into_iter().map(moved).collect()
}
