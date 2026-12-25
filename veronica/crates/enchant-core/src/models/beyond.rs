//! What is out of sight: further up or down the page, or in a list beside it. It finds what you mean there, and
//! where to scroll. None of this needs a model.

use super::page::{alike, telling};
use super::{fold, matcher, messages, topics, typos};
use crate::action::{Part, Point, Way};
use crate::view::{Item, Rect, View};
use std::collections::HashSet;

/// Everything in the window, also what is out of sight.
#[derive(Debug, Clone, Default)]
pub struct Whole {
    /// What is out of sight has the place where it would be.
    pub view: View,
    /// The part of the screen where you can see it.
    pub shown: Rect,
}

/// Words that say what to do with a thing, and nothing about which one.
const VERBS: &[&str] = &[
    "check", "choose", "click", "find", "go", "hit", "open", "pick", "play", "please", "press", "read",
    "scroll", "see", "select", "show", "take", "tap", "tick", "view", "visit", "want", "watch",
];
/// What people call a part of a page. "The reviews section" may just say "Reviews".
const KINDS: &[&str] = &[
    "area",
    "button",
    "chapter",
    "heading",
    "headline",
    "link",
    "message",
    "paragraph",
    "part",
    "section",
    "text",
    "title",
    "word",
    "words",
];
/// Longer texts have many words in them by chance.
const LONG: usize = 14;

impl Whole {
    pub fn is_out(&self, item: &Item) -> bool {
        let (a, b) = (&item.frame, &self.shown);
        let beside = |a: f64, size: f64, b: f64, room: f64| a + size <= b + 1.0 || a >= b + room - 1.0;
        beside(a.x, a.width, b.x, b.width) || beside(a.y, a.height, b.y, b.height)
    }

    /// Things on the page itself, and whether each is out of sight.
    fn things(&self) -> impl Iterator<Item = (usize, &Item, bool)> {
        let all = self.view.items.iter().enumerate();
        all.filter(|(_, item)| !item.around && item.frame.width > 0.0 && item.frame.height > 0.0)
            .map(|(i, item)| (i, item, self.is_out(item)))
    }

    /// How far the middle of this is from the middle of what you see. More than 0 is further down.
    pub fn away(&self, item: &Item) -> f64 {
        item.frame.middle().1 - self.shown.middle().1
    }

    /// Is it out of sight on the other side than the one you want to go to?
    fn is_against(&self, item: &Item, way: Option<Way>) -> bool {
        match way {
            Some(Way::Up) => self.is_out(item) && self.away(item) > 0.0,
            Some(Way::Down) => self.is_out(item) && self.away(item) < 0.0,
            _ => false,
        }
    }

    /// Something out of sight that fits this request better than all you can see.
    pub fn better(&self, request: &str) -> Option<usize> {
        let asked = asked_in(request);
        let all: Vec<(usize, &Item, bool, Vec<String>)> = self
            .things()
            .map(|(i, item, out)| (i, item, out, fold(matcher::label(item))))
            .filter(|(.., name)| (1..=LONG).contains(&name.len()))
            .collect();
        let is_known = |word: &String| all.iter().any(|(.., name)| name.iter().any(|w| alike(w, word)));
        let known: Vec<bool> = asked.iter().map(is_known).collect();
        let has = |name: &[String], n: usize| {
            let slip = |w: &String| !known[n] && typos::slips(&asked[n], w).is_some();
            name.iter().any(|w| alike(w, &asked[n]) || slip(w))
        };
        let count = |name: &[String]| (0..asked.len()).filter(|n| has(name, *n)).count();
        let seen = |n: usize| all.iter().any(|(_, _, out, name)| !out && has(name, n));
        let missing: Vec<usize> = (0..asked.len()).filter(|n| !seen(*n)).collect();
        let shown = all.iter().filter(|(_, _, out, _)| !out);
        let best_shown = shown.map(|(.., name)| count(name)).max().unwrap_or(0);
        let fits = |name: &[String]| {
            let fit = count(name);
            let is_new = missing.iter().any(|n| has(name, *n));
            fit > 0 && fit * 2 >= asked.len() && (fit > best_shown || is_new)
        };
        let out = all.iter().filter(|(_, _, out, name)| *out && fits(name));
        let best = out.min_by(|(_, a, _, x), (_, b, _, y)| {
            let is_plain = |item: &Item| ["text", "heading", "image"].contains(&item.kind.as_str());
            count(y)
                .cmp(&count(x))
                .then(a.aside.cmp(&b.aside))
                .then(x.len().cmp(&y.len()))
                .then(is_plain(a).cmp(&is_plain(b)))
                .then(self.away(a).abs().total_cmp(&self.away(b).abs()))
        });
        best.map(|(i, ..)| *i)
    }

    /// What you want to scroll to, in your words. It may be on the screen already.
    pub fn find(&self, said: &str, way: Option<Way>) -> Option<usize> {
        let quoted = said.trim().trim_matches(['"', '“', '”']);
        let words = fold(quoted);
        let mut what = &words[..];
        while let [first, rest @ ..] = what
            && !rest.is_empty()
            && ["a", "an", "any", "my", "some", "the", "where"].contains(&first.as_str())
        {
            what = rest;
        }
        let short = match what {
            [rest @ .., kind] if !rest.is_empty() && KINDS.contains(&kind.as_str()) => rest,
            [kind, link, rest @ ..]
                if !rest.is_empty()
                    && KINDS.contains(&kind.as_str())
                    && ["about", "called", "with"].contains(&link.as_str()) =>
            {
                rest
            }
            _ => what,
        };
        let found = self.closest(what, way).or_else(|| self.closest(short, way));
        found.or_else(|| {
            let i = topics::leads_to(&self.view, &short.join(" "))?;
            let item = &self.view.items[i];
            (!item.around && !self.is_against(item, way)).then_some(i)
        })
    }

    /// The thing with this name, or with these words in it. The same words count more than their order, and
    /// that more than words with a slip.
    fn closest(&self, what: &[String], way: Option<Way>) -> Option<usize> {
        let is_there = |name: &[String], word: &String| name.iter().any(|w| alike(w, word));
        let is_near = |name: &[String], word: &String| {
            let slip = |w: &String| typos::slips(word, w).is_some();
            name.iter().any(|w| alike(w, word) || slip(w))
        };
        let rank = |item: &Item| {
            let name = fold(matcher::label(item));
            if name == what {
                Some(0)
            } else if name.windows(what.len()).any(|part| part == what) {
                Some(1)
            } else if what.iter().all(|word| is_there(&name, word)) {
                Some(2)
            } else {
                what.iter().all(|word| is_near(&name, word)).then_some(3)
            }
        };
        if what.is_empty() {
            return None;
        }
        let all = self.things().filter_map(|(i, item, out)| {
            // A heading is where that part begins, and a link with the same name only leads there.
            let is_link = rank(item)? == 0 && item.kind != "heading";
            let away = if out { self.away(item).abs() } else { 0.0 };
            (!self.is_against(item, way)).then_some((i, (rank(item)?, item.aside, is_link), away))
        });
        let best = all.min_by(|(_, a, x), (_, b, y)| a.cmp(b).then(x.total_cmp(y)));
        best.map(|(i, ..)| i)
    }

    /// Where to turn the wheel for this, the best place first. A page may have parts that scroll on their own,
    /// and only what is out of sight tells where those are.
    pub fn places(&self, way: Way, part: Part) -> Vec<Point> {
        let mut panes = self.panes(matches!(way, Way::Left | Way::Right));
        let field = messages::message_field(&self.view).map(|i| self.view.items[i].frame);
        let middle = self.shown.middle().0;
        // You write below the chat, and the list beside it has nothing there.
        let has_field = |pane: &Pane| {
            let shared = |field: Rect| pane.to.min(field.x + field.width) - pane.from.max(field.x);
            field.is_some_and(|field| shared(field) > (pane.to - pane.from) / 2.0)
        };
        panes.retain(|pane| match part {
            Part::Main => true,
            Part::Chat => field.is_none() || has_field(pane),
            Part::List => !has_field(pane) && (pane.to - pane.from) < self.shown.width * 0.6,
            Part::Left => (pane.from + pane.to) / 2.0 <= middle,
            Part::Right => (pane.from + pane.to) / 2.0 >= middle,
        });
        let room = |pane: &Pane| pane.room(way);
        panes.sort_by(|a, b| {
            let has_none = |pane: &Pane| room(pane) < 1.0;
            let size = |pane: &Pane| pane.to - pane.from;
            has_none(a).cmp(&has_none(b)).then(size(b).total_cmp(&size(a)))
        });
        // It is at its end already, so nothing has to be guessed. One try shows whether more loads there.
        let is_at_end = part == Part::Main && !self.goes_on(way) && self.goes_on(way.back());
        if is_at_end {
            let size = |pane: &Pane| pane.to - pane.from;
            let widest = panes.iter().map(size).fold(0.0, f64::max);
            // Only a list beside a chat can be meant then, and no narrow bar.
            let is_meant =
                |pane: &Pane| size(pane) == widest || room(pane) >= 1.0 && size(pane) * 3.0 > widest;
            panes.retain(is_meant);
            panes.truncate(1);
        }
        let is_sideways = matches!(way, Way::Left | Way::Right);
        let mut spots: Vec<Point> = panes.iter().map(|pane| self.spot(pane, is_sideways)).collect();
        // Lists that only have what you see in them do not tell that there is more.
        let guesses: &[(f64, f64)] = match part {
            Part::Main if is_at_end => &[],
            Part::Main => &[(0.5, 0.5), (0.7, 0.5), (0.2, 0.6), (0.5, 0.75)],
            Part::Chat | Part::Right => &[(0.7, 0.5), (0.85, 0.5)],
            Part::List | Part::Left => &[(0.2, 0.6), (0.1, 0.5), (0.3, 0.5)],
        };
        spots.extend(guesses.iter().map(|place| point(self.shown.spot(*place))));
        spots
    }

    /// Is there more on this side?
    pub fn goes_on(&self, way: Way) -> bool {
        self.room(way) > 1.0
    }

    /// How much there is to see on this side, as far as anyone knows.
    pub fn room(&self, way: Way) -> f64 {
        let panes = self.panes(matches!(way, Way::Left | Way::Right));
        let largest = panes
            .iter()
            .max_by(|a, b| (a.to - a.from).total_cmp(&(b.to - b.from)));
        largest.map_or(0.0, |pane| pane.room(way))
    }

    /// Which way to go if you did not say it: down, but an open chat only goes up.
    pub fn usual_way(&self, part: Part) -> Way {
        let at = self.places(Way::Up, part)[0];
        let panes = self.panes(false);
        let pane = panes.iter().find(|pane| (pane.from..pane.to).contains(&at.x));
        let is_end = |pane: &Pane| pane.after < 1.0 && pane.before >= 1.0;
        if pane.is_some_and(is_end) {
            Way::Up
        } else {
            Way::Down
        }
    }

    /// A spot in the middle of this part. The wheel would change a field or a slider that it is over.
    fn spot(&self, pane: &Pane, is_sideways: bool) -> Point {
        let middle = (pane.from + pane.to) / 2.0;
        let is_free = |at: &Point| {
            let is_dial = |item: &&Item| item.dial || ["field", "popup"].contains(&item.kind.as_str());
            !self
                .view
                .items
                .iter()
                .filter(is_dial)
                .any(|item| item.covers((at.x, at.y)))
        };
        let at = |part: &f64| {
            if is_sideways {
                Point {
                    x: self.shown.spot((*part, 0.0)).0,
                    y: middle,
                }
            } else {
                Point {
                    x: middle,
                    y: self.shown.spot((0.0, *part)).1,
                }
            }
        };
        let spots: Vec<Point> = [0.5, 0.4, 0.6, 0.3, 0.7].iter().map(at).collect();
        *spots.iter().find(|spot| is_free(spot)).unwrap_or(&spots[0])
    }

    /// The columns that go on above or below what you see. Sideways, the rows that go on at the left or right.
    fn panes(&self, is_sideways: bool) -> Vec<Pane> {
        // Along the way it scrolls, and across it.
        let turn = |f: &Rect| {
            if is_sideways {
                ((f.x, f.width), (f.y, f.height))
            } else {
                ((f.y, f.height), (f.x, f.width))
            }
        };
        let ((begin, length), (left, room)) = turn(&self.shown);
        let mut panes: Vec<Pane> = vec![];
        let mut things: Vec<Rect> = self.things().map(|(_, item, _)| item.frame).collect();
        things.sort_by(|a, b| turn(a).1.0.total_cmp(&turn(b).1.0));
        for frame in things {
            let ((at, size), (from, wide)) = turn(&frame);
            let (from, to) = (from.max(left), (from + wide).min(left + room));
            let (before, after) = (begin - at, at + size - begin - length);
            let is_out = at + size <= begin + 1.0 || at >= begin + length - 1.0;
            // What is out of sight on both sides is only there for people who cannot see.
            if !is_out || to - from < 2.0 {
                continue;
            }
            match panes.last_mut().filter(|pane| from < pane.to) {
                Some(pane) => {
                    pane.to = pane.to.max(to);
                    pane.before = pane.before.max(before);
                    pane.after = pane.after.max(after);
                }
                None => panes.push(Pane {
                    from,
                    to,
                    before: before.max(0.0),
                    after: after.max(0.0),
                }),
            }
        }
        panes
    }

    /// What is out of sight and can be used, in groups for a model. The nearest comes first.
    pub fn groups(&self, size: usize, most: usize) -> Vec<View> {
        let is_plain = |item: &Item| ["text", "image"].contains(&item.kind.as_str());
        let mut out: Vec<&Item> = self
            .things()
            .filter(|(_, item, out)| *out && !item.name.is_empty() && !is_plain(item))
            .map(|(_, item, _)| item)
            .collect();
        // Below comes before above, because most pages begin at the top.
        let far = |item: &Item| {
            let away = self.away(item);
            if away < 0.0 { -2.0 * away } else { away }
        };
        out.sort_by(|a, b| far(a).total_cmp(&far(b)));
        let group = |items: &[&Item]| {
            let mut items: Vec<Item> = items.iter().map(|item| (*item).clone()).collect();
            items.sort_by_key(|item| item.id);
            View {
                items,
                icons: vec![],
                ..self.view.clone()
            }
        };
        out.chunks(size).take(most).map(group).collect()
    }

    /// Their names, to know what is new later.
    pub fn names(&self) -> HashSet<(String, String)> {
        let name = |item: &Item| (item.kind.clone(), item.name.clone());
        self.view.items.iter().map(name).collect()
    }
}

/// A part of the window that scrolls on its own.
struct Pane {
    from: f64,
    to: f64,
    /// How much of it is out of sight on either side.
    before: f64,
    after: f64,
}

impl Pane {
    fn room(&self, way: Way) -> f64 {
        match way {
            Way::Up | Way::Left => self.before,
            Way::Down | Way::Right => self.after,
        }
    }
}

/// The words that tell which thing is meant.
fn asked_in(request: &str) -> Vec<String> {
    let mut asked = telling(&fold(request).join(" "));
    asked.retain(|word| !VERBS.contains(&word.as_str()));
    asked
}

/// Is there something with all of these words on the screen already?
pub fn can_see(view: &View, request: &str) -> bool {
    let asked = asked_in(request);
    let has_all = |item: &Item| {
        let name = fold(matcher::label(item));
        name.len() <= LONG && asked.iter().all(|word| name.iter().any(|w| alike(w, word)))
    };
    !asked.is_empty() && view.items.iter().any(|item| !item.around && has_all(item))
}

/// What opens or presses a thing. These say nothing about which one.
const OPENING: &[&str] = &[
    "choose", "click", "go", "hit", "open", "pick", "play", "please", "press", "read", "see", "select",
    "show", "tap", "view", "visit", "watch",
];
/// People say what it is, and it may not have that in its name.
const WHAT_IT_IS: &[&str] = &[
    "button",
    "chat",
    "contact",
    "conversation",
    "item",
    "link",
    "one",
    "page",
    "person",
    "row",
    "tab",
    "thing",
];
/// With one of these, the words say more than the name.
const MORE_THAN_NAMES: &[&str] = &["another", "except", "no", "not", "other", "without"];

/// Everything to click that has all of your words in its name, each only once. If there is more than one, only you
/// can say which one you mean.
pub fn with_all_words(view: &View, request: &str) -> Vec<usize> {
    let said = fold(request);
    let mut asked = telling(&said.join(" "));
    let says_more = said.iter().any(|word| MORE_THAN_NAMES.contains(&word.as_str()));
    asked.retain(|word| {
        ![OPENING, WHAT_IT_IS]
            .iter()
            .any(|all| all.contains(&word.as_str()))
    });
    if asked.is_empty() || says_more {
        return vec![];
    }
    let is_button = |item: &Item| ["button", "link", "tab"].contains(&item.kind.as_str()) && !item.around;
    let mut found: Vec<(usize, Vec<String>)> = vec![];
    for (i, item) in view.items.iter().enumerate().filter(|(_, item)| is_button(item)) {
        let name = fold(matcher::label(item));
        let has_all = asked.iter().all(|word| name.iter().any(|w| alike(w, word)));
        let is_new = found.iter().all(|(_, other)| *other != name);
        if has_all && name.len() <= LONG && is_new {
            found.push((i, name));
        }
    }
    // "Open Jale" is more likely Jale than a photo with her.
    let begins = |name: &[String]| name.len() >= asked.len() && name[..asked.len()] == asked[..];
    if found.iter().any(|(_, name)| begins(name)) {
        found.retain(|(_, name)| begins(name));
    }
    if found.iter().any(|(i, _)| !view.items[*i].aside) {
        found.retain(|(i, _)| !view.items[*i].aside);
    }
    found.into_iter().map(|(i, _)| i).collect()
}

fn point((x, y): (f64, f64)) -> Point {
    Point { x, y }
}

/// This thing in a view that was read later, when it was here.
pub fn same<'a>(view: &'a View, item: &Item) -> Option<&'a Item> {
    const NEAR: f64 = 60.0;
    let far = |other: &Item| {
        let (a, b) = (other.frame.middle(), item.frame.middle());
        (a.0 - b.0).hypot(a.1 - b.1)
    };
    let is_it = |other: &&Item| {
        other.kind == item.kind && matcher::label(other) == matcher::label(item) && far(other) < NEAR
    };
    let all = view.items.iter().filter(is_it);
    all.min_by(|a, b| far(a).total_cmp(&far(b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, kind: &str, (x, y, width, height): (f64, f64, f64, f64)) -> Item {
        Item {
            name: name.into(),
            kind: kind.into(),
            frame: Rect { x, y, width, height },
            ..Item::default()
        }
    }
    fn whole(items: Vec<Item>) -> Whole {
        let mut view = View {
            items,
            ..View::default()
        };
        for (id, item) in view.items.iter_mut().enumerate() {
            item.id = id;
        }
        let shown = Rect {
            x: 100.0,
            y: 100.0,
            width: 1000.0,
            height: 800.0,
        };
        Whole { view, shown }
    }
    /// A shop: each lamp 150 further down, and what every shop has at the end.
    fn shop(is_named: bool) -> Whole {
        let mut items = vec![item("Reviews", "link", (900.0, 110.0, 60.0, 20.0))];
        for (i, name) in ["Red", "Blue", "Green", "Brass", "Oak", "Glass", "Paper", "Steel"]
            .iter()
            .enumerate()
        {
            let y = 150.0 + 200.0 * i as f64;
            let button = if is_named {
                format!("Add {name} lamp to cart")
            } else {
                "Add to cart".into()
            };
            items.push(item(&format!("{name} lamp"), "heading", (120.0, y, 200.0, 24.0)));
            items.push(item(&button, "button", (120.0, y + 60.0, 160.0, 24.0)));
        }
        items.push(item("Reviews", "heading", (120.0, 2000.0, 200.0, 24.0)));
        items.push(item(
            "A very nice lamp, thank you",
            "text",
            (120.0, 2040.0, 400.0, 20.0),
        ));
        items.push(item("Shipping", "heading", (120.0, 2400.0, 200.0, 24.0)));
        items.push(item("Contact us", "button", (120.0, 2800.0, 200.0, 24.0)));
        whole(items)
    }
    /// A list of people on the left and a chat on the right, which begins far up.
    fn chat() -> Whole {
        let mut items = vec![];
        for (i, name) in ["Ada", "Ben", "Can", "Dora", "Emil", "Fay", "Jale", "Hana"]
            .iter()
            .enumerate()
        {
            let y = 120.0 + 180.0 * i as f64;
            items.push(item(
                &format!("{name} hello there"),
                "button",
                (100.0, y, 300.0, 60.0),
            ));
        }
        for i in 0..20 {
            let name = if i == 3 {
                "The birthday cake was great".into()
            } else {
                format!("Message number {i}")
            };
            items.push(item(
                &name,
                "text",
                (450.0, 780.0 - 100.0 * (19 - i) as f64, 300.0, 30.0),
            ));
        }
        items.push(item("Message, empty", "field", (450.0, 850.0, 600.0, 30.0)));
        whole(items)
    }
    fn better<'a>(whole: &'a Whole, request: &str) -> Option<&'a str> {
        whole.better(request).map(|i| whole.view.items[i].name.as_str())
    }
    fn found<'a>(whole: &'a Whole, what: &str, way: Option<Way>) -> Option<(&'a str, &'a str)> {
        let item = &whole.view.items[whole.find(what, way)?];
        Some((item.name.as_str(), item.kind.as_str()))
    }

    #[test]
    fn knows_what_is_out_of_sight() {
        let shop = shop(true);
        let out = |name: &str| {
            let item = shop.view.items.iter().rfind(|item| item.name == name);
            shop.is_out(item.unwrap())
        };
        assert!(out("Oak lamp") && out("Contact us") && !out("Red lamp") && !out("Brass lamp"));
        let beside = item("Next", "button", (1200.0, 300.0, 40.0, 40.0));
        assert!(shop.is_out(&beside));
    }

    #[test]
    fn something_out_of_sight_can_fit_better() {
        let shop = shop(true);
        for (request, wanted) in [
            ("add the oak lamp to the cart", Some("Add Oak lamp to cart")),
            ("click contact us", Some("Contact us")),
            ("open the steel lamp", Some("Steel lamp")),
            ("click contcat us", Some("Contact us")),
            // These are on the screen.
            ("add the red lamp to the cart", None),
            ("open the brass lamp", None),
            ("open the reviews", None),
            ("add a lamp", None),
            // And these are nowhere.
            ("open the settings", None),
            ("make the letters bigger", None),
            ("", None),
            ("click it", None),
        ] {
            assert_eq!(better(&shop, request), wanted, "{request}");
        }
        assert_eq!(
            better(&chat(), "open the chat with jale"),
            Some("Jale hello there")
        );
        assert_eq!(better(&chat(), "open ben"), None);
        // Then there is no need to read the rest.
        assert!(can_see(&shop.view, "add the red lamp to the cart") && can_see(&shop.view, "open reviews"));
        assert!(!can_see(&shop.view, "open the pink lamp") && !can_see(&shop.view, "click it"));
    }

    #[test]
    fn the_words_beside_a_button_can_tell_which_one_it_is() {
        let shop = shop(false);
        assert_eq!(better(&shop, "add the oak lamp to the cart"), Some("Oak lamp"));
        assert_eq!(better(&shop, "add the red lamp to the cart"), None);
    }

    #[test]
    fn your_words_can_fit_one_or_several() {
        let shop = shop(true);
        let names = |whole: &Whole, request: &str| -> Vec<String> {
            let found = with_all_words(&whole.view, request);
            found.iter().map(|i| whole.view.items[*i].name.clone()).collect()
        };
        assert_eq!(
            names(&shop, "add the oak lamp to the cart"),
            ["Add Oak lamp to cart"]
        );
        assert_eq!(names(&shop, "click the contact us button"), ["Contact us"]);
        assert_eq!(names(&shop, "open the lamp").len(), 8);
        for request in [
            "open",
            "add the pink lamp to the cart",
            "tick contact",
            "open the lamp without oak",
        ] {
            assert_eq!(names(&shop, request), Vec::<String>::new(), "{request}");
        }
        let rows = |all: &[&str]| {
            let row = |(i, name): (usize, &&str)| item(name, "button", (100.0, 60.0 * i as f64, 300.0, 60.0));
            whole(all.iter().enumerate().map(row).collect())
        };
        let list = rows(&[
            "Jale Ek · hi",
            "Photo by Jale",
            "Jale Arslan · ok",
            "Ben · Jale is here",
        ]);
        assert_eq!(names(&list, "open jale"), ["Jale Ek · hi", "Jale Arslan · ok"]);
        assert_eq!(names(&list, "open the chat with jale ek"), ["Jale Ek · hi"]);
        assert_eq!(
            names(&rows(&["Next", "Next"]), "click next"),
            ["Next"],
            "both do the same"
        );
    }

    #[test]
    fn finds_what_to_scroll_to() {
        let shop = shop(true);
        for (what, wanted) in [
            ("reviews", Some(("Reviews", "heading"))),
            ("the reviews section", Some(("Reviews", "heading"))),
            ("Contact us", Some(("Contact us", "button"))),
            ("the contact us button", Some(("Contact us", "button"))),
            ("a very nice lamp", Some(("A very nice lamp, thank you", "text"))),
            ("\"thank you\"", Some(("A very nice lamp, thank you", "text"))),
            ("the oak lamp", Some(("Oak lamp", "heading"))),
            ("shiping", Some(("Shipping", "heading"))),
            // Shops call it that.
            ("delivery", Some(("Shipping", "heading"))),
            ("a unicorn", None),
            ("the", None),
            ("", None),
        ] {
            assert_eq!(found(&shop, what, None), wanted, "{what}");
        }
        assert_eq!(
            found(&chat(), "the birthday cake", Some(Way::Up)),
            Some(("The birthday cake was great", "text"))
        );
        assert_eq!(found(&chat(), "the birthday cake", Some(Way::Down)), None);
    }

    #[test]
    fn the_nearest_one_that_way_is_meant() {
        let at = |y: f64| item("Photo", "image", (120.0, y, 100.0, 100.0));
        let page = whole(vec![at(-2000.0), at(-300.0), at(1500.0), at(4000.0)]);
        assert_eq!(page.find("a photo", Some(Way::Down)), Some(2));
        assert_eq!(page.find("a photo", Some(Way::Up)), Some(1));
        assert_eq!(page.find("a photo", None), Some(1));
    }

    #[test]
    fn turns_the_wheel_over_the_right_part() {
        let first = |whole: &Whole, way, part| {
            let at = whole.places(way, part)[0];
            (at.x, at.y)
        };
        let chat = chat();
        assert_eq!(first(&chat, Way::Up, Part::Main), (600.0, 500.0));
        // The chat is at its end, so only the list goes on.
        assert_eq!(first(&chat, Way::Down, Part::Main), (250.0, 500.0));
        assert_eq!(first(&chat, Way::Down, Part::List), (250.0, 500.0));
        assert_eq!(first(&chat, Way::Up, Part::List), (250.0, 500.0));
        assert_eq!(first(&chat, Way::Up, Part::Chat), (600.0, 500.0));
        assert_eq!(first(&chat, Way::Down, Part::Left), (250.0, 500.0));
        assert_eq!(first(&chat, Way::Up, Part::Right), (600.0, 500.0));
        assert_eq!(
            chat.places(Way::Down, Part::Main).len(),
            1,
            "it does not have to guess"
        );
        // Nothing tells where it goes on, so the middle comes first.
        assert_eq!(first(&whole(vec![]), Way::Down, Part::Main), (600.0, 500.0));
    }

    #[test]
    fn a_narrow_bar_at_the_side_is_not_meant() {
        let files = whole(vec![
            item("Tags", "text", (100.0, 1000.0, 150.0, 20.0)),
            item("Paper 1.txt", "file", (260.0, -900.0, 800.0, 20.0)),
        ]);
        let places = files.places(Way::Down, Part::Main);
        assert_eq!(places.iter().map(|at| at.x).collect::<Vec<_>>(), [660.0]);
        assert_eq!(
            files.places(Way::Down, Part::Left)[0].x,
            175.0,
            "unless you say so"
        );
    }

    #[test]
    fn the_wheel_stays_off_fields_and_sliders() {
        let field = item("Amount: 5", "field", (100.0, 480.0, 1000.0, 40.0));
        let below = item("The end", "text", (100.0, 3000.0, 1000.0, 20.0));
        let at = whole(vec![field, below]).places(Way::Down, Part::Main)[0];
        assert_eq!((at.x, at.y), (600.0, 420.0));
    }

    #[test]
    fn a_row_can_go_on_to_the_right() {
        let mut items = vec![item("The end", "text", (120.0, 3000.0, 900.0, 20.0))];
        for i in 0..9 {
            items.push(item(
                &format!("Offer {i}"),
                "link",
                (120.0 + 250.0 * i as f64, 300.0, 220.0, 120.0),
            ));
        }
        let at = whole(items).places(Way::Right, Part::Main)[0];
        assert_eq!((at.x, at.y), (600.0, 360.0));
    }

    #[test]
    fn the_model_gets_the_nearest_first_and_no_plain_texts() {
        let shop = shop(true);
        let groups = shop.groups(4, 3);
        let names =
            |view: &View| -> Vec<String> { view.items.iter().map(|item| item.name.clone()).collect() };
        assert_eq!(groups.len(), 3);
        assert_eq!(
            names(&groups[0]),
            [
                "Oak lamp",
                "Add Oak lamp to cart",
                "Glass lamp",
                "Add Glass lamp to cart"
            ]
        );
        assert!(
            !groups
                .iter()
                .flat_map(names)
                .any(|name| name.contains("thank you"))
        );
    }

    #[test]
    fn finds_a_thing_again_after_it_moved_into_sight() {
        let now = item("Add to cart", "button", (120.0, 500.0, 100.0, 20.0));
        let other = item("Add to cart", "button", (120.0, 700.0, 100.0, 20.0));
        let view = View {
            items: vec![other, now.clone()],
            ..View::default()
        };
        assert_eq!(
            same(&view, &item("Add to cart", "button", (122.0, 503.0, 100.0, 20.0))),
            Some(&now)
        );
        assert_eq!(
            same(&view, &item("Add to cart", "button", (120.0, 100.0, 100.0, 20.0))),
            None
        );
    }
}
