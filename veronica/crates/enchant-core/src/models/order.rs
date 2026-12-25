//! "Open the second video": the things on a page that are all of one kind, and which one of them is meant.
//! Results have the same kind of address, and stand below or beside each other.

use super::beyond::Whole;
use super::{matcher, sites, words};
use crate::view::{Item, View};
use std::collections::BTreeMap;

/// What you may call them. A button, tab or file has its own rules.
const THINGS: &[&str] = &[
    "account",
    "article",
    "channel",
    "chat",
    "conversation",
    "email",
    "entry",
    "hit",
    "image",
    "item",
    "link",
    "mail",
    "match",
    "message",
    "news",
    "one",
    "person",
    "photo",
    "picture",
    "post",
    "product",
    "result",
    "song",
    "story",
    "thing",
    "track",
    "video",
];
const VERBS: &[&str] = &[
    "check", "choose", "click", "go", "open", "pick", "play", "press", "read", "see", "select", "show",
    "take", "tap", "view", "watch",
];
/// Fewer than this are no list.
const FEWEST: usize = 3;

/// The thing with this number on the screen, if that is all the request is about.
pub fn nth(view: &View, request: &str) -> Option<usize> {
    let (n, thing) = number_of(request)?;
    let mut lists = lists(view);
    let is_aside = |list: &List| list.items.iter().any(|i| view.items[*i].aside);
    if !lists.iter().all(is_aside) {
        lists.retain(|list| !is_aside(list));
    }
    let is_named = |list: &&List| !thing.is_empty() && list.kind.trim_end_matches('s') == thing;
    let largest = lists.iter().map(|list| list.room).fold(0.0, f64::max);
    let main = || {
        // A video and its channel have the same room. What comes first is what the list is about.
        let all = lists.iter().filter(|list| list.room > largest * 0.7);
        all.min_by_key(|list| list.items[0])
    };
    let list = lists.iter().find(is_named).or_else(main)?;
    list.items.get(n).copied()
}

/// Does it count things? Then it may mean one that you cannot see yet.
pub fn counts(request: &str) -> bool {
    number_of(request).is_some()
}

/// The same if that one is further down than you can see. It counts from the first one that you can see.
pub fn further_down(whole: &Whole, request: &str) -> Option<usize> {
    number_of(request)?;
    let is_above = |item: &Item| whole.is_out(item) && whole.away(item) < 0.0;
    let places: Vec<usize> = (0..whole.view.items.len())
        .filter(|i| !is_above(&whole.view.items[*i]))
        .collect();
    let rest = View {
        items: places.iter().map(|i| whole.view.items[*i].clone()).collect(),
        ..whole.view.clone()
    };
    let i = places[nth(&rest, request)?];
    whole.is_out(&whole.view.items[i]).then_some(i)
}

/// "Open the second video" is 1 and "video".
fn number_of(request: &str) -> Option<(usize, String)> {
    let said = words(request);
    let mut said: Vec<&str> = said.iter().map(String::as_str).collect();
    said.retain(|word| !["please", "me"].contains(word));
    let at = said.iter().position(|word| *word == "the")?;
    let is_verb = VERBS.contains(said.first()?) && said[1..at].iter().all(|word| ["on", "to"].contains(word));
    let n = match said.get(at + 1).copied()? {
        "first" | "1st" | "top" => 0,
        "second" | "2nd" => 1,
        "third" | "3rd" => 2,
        "fourth" | "4th" => 3,
        "fifth" | "5th" => 4,
        "sixth" | "6th" => 5,
        "seventh" | "7th" => 6,
        "eighth" | "8th" => 7,
        "ninth" | "9th" => 8,
        "tenth" | "10th" => 9,
        _ => return None,
    };
    let thing = match said[at + 2..] {
        [] => "",
        [thing] | ["search", thing] => thing.trim_end_matches('s'),
        _ => return None,
    };
    let is_known = thing.is_empty() || THINGS.contains(&thing) || THINGS.contains(&said[at + 2]);
    (at > 0 && is_verb && is_known).then(|| (n, thing.to_owned()))
}

struct List {
    /// The part of the address that all of them have, like "watch".
    kind: String,
    /// In the order of the page. Each once, though its picture may be a link as well.
    items: Vec<usize>,
    /// How much room all of them have together. The lines of a menu are close to each other, and results are not.
    room: f64,
}

fn lists(view: &View) -> Vec<List> {
    let mut all: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, item) in view.items.iter().enumerate().filter(|(_, item)| !item.around) {
        for kind in kinds(view, item) {
            all.entry(kind).or_default().push(i);
        }
    }
    let make = |(kind, items): (String, Vec<usize>)| list(view, kind, items);
    all.into_iter().filter_map(make).collect()
}

/// What this has in common with others of its list.
fn kinds(view: &View, item: &Item) -> Vec<String> {
    if item.leads.is_empty() {
        let is_row = ["button", "link", "option"].contains(&item.kind.as_str());
        let place = (item.frame.x.round(), item.frame.width.round());
        return Vec::from_iter(is_row.then(|| format!("at {} {}", place.0, place.1)));
    }
    if !sites::is_same_site(&item.leads, &view.address) {
        return vec!["elsewhere".into()];
    }
    let path = sites::parts(&item.leads).map_or("", |(_, path)| path);
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let mut parts: Vec<String> = path
        .split('/')
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect();
    parts.dedup();
    parts
}

fn list(view: &View, kind: String, all: Vec<usize>) -> Option<List> {
    let page = |i: usize| {
        let leads = &view.items[i].leads;
        leads.split('#').next().unwrap_or_default()
    };
    let mut items: Vec<usize> = vec![];
    for i in all {
        let is_new = page(i).is_empty() || items.iter().all(|other| page(*other) != page(i));
        if is_new {
            items.push(i);
        }
    }
    // "Add to basket" is there many times as well, but it is not what the list is about.
    let mut names: Vec<&str> = items.iter().map(|i| matcher::label(&view.items[*i])).collect();
    names.sort_unstable();
    names.dedup();
    if items.len() < FEWEST || names.len() * 3 < items.len() * 2 {
        return None;
    }
    let corners: Vec<(f64, f64)> = items
        .iter()
        .map(|i| (view.items[*i].frame.x, view.items[*i].frame.y))
        .collect();
    let nearest = |(i, a): (usize, &(f64, f64))| {
        let others = corners.iter().enumerate().filter(|(j, _)| *j != i);
        others
            .map(|(_, b)| (a.0 - b.0).hypot(a.1 - b.1))
            .fold(f64::INFINITY, f64::min)
    };
    let mut gaps: Vec<f64> = corners.iter().enumerate().map(nearest).collect();
    gaps.sort_by(f64::total_cmp);
    let room = gaps[gaps.len() / 2] * items.len() as f64;
    Some(List { kind, items, room })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::Rect;

    fn item(name: &str, kind: &str, leads: &str, (x, y, width, height): (f64, f64, f64, f64)) -> Item {
        Item {
            name: name.into(),
            kind: kind.into(),
            leads: leads.into(),
            frame: Rect { x, y, width, height },
            ..Item::default()
        }
    }
    fn found<'a>(view: &'a View, request: &str) -> Option<&'a str> {
        nth(view, request).map(|i| view.items[i].name.as_str())
    }
    /// Like a page with videos: places on the left, and each video with a picture, a title and a channel.
    fn videos() -> View {
        let site = "https://www.youtube.com";
        let mut items = vec![item("YouTube Home", "link", site, (10.0, 10.0, 90.0, 20.0))];
        for (i, name) in ["Subscriptions", "History", "Playlists", "You"]
            .iter()
            .enumerate()
        {
            let y = 60.0 + 40.0 * i as f64;
            items.push(item(
                name,
                "link",
                &format!("{site}/feed/{name}"),
                (10.0, y, 180.0, 32.0),
            ));
        }
        for i in 0..6 {
            let (x, y) = (220.0 + 300.0 * f64::from(i % 3), 60.0 + 260.0 * f64::from(i / 3));
            let watch = format!("{site}/watch?v=x{i}");
            items.push(item(&format!("{i}:20"), "link", &watch, (x, y, 280.0, 158.0)));
            items.push(item(
                &format!("Video {i}"),
                "link",
                &watch,
                (x, y + 160.0, 280.0, 20.0),
            ));
            items.push(item(
                &format!("Maker {i}"),
                "link",
                &format!("{site}/@maker{i}"),
                (x, y + 185.0, 80.0, 16.0),
            ));
            items.push(item(
                "More actions",
                "button",
                "",
                (x + 250.0, y + 160.0, 20.0, 20.0),
            ));
        }
        View {
            address: format!("{site}/"),
            items,
            ..View::default()
        }
    }

    #[test]
    fn counts_the_results_and_nothing_else() {
        let page = videos();
        for (request, wanted) in [
            ("open the first video", Some("0:20")),
            ("play the second video", Some("1:20")),
            ("Watch the third one", Some("2:20")),
            ("click on the 5th result", Some("4:20")),
            ("open the first search result", Some("0:20")),
            ("open the top one", Some("0:20")),
            ("open the second", Some("1:20")),
            // These are something else.
            ("open the first tab", None),
            ("click the second button", None),
            ("open the first video about cats", None),
            ("go to first class", None),
            ("open first name", None),
            ("the first one", None),
            ("open the", None),
            ("the", None),
            ("", None),
        ] {
            assert_eq!(found(&page, request), wanted, "{request}");
        }
        // There is no seventh, and no list on a page with two links.
        let mut short = page.clone();
        short.items.truncate(3);
        assert_eq!(found(&short, "open the first one"), None);
    }

    #[test]
    fn a_menu_is_not_the_list_even_with_few_results() {
        let site = "https://www.amazon.com";
        let mut items = vec![];
        for (i, name) in ["Account", "Orders", "Basket"].iter().enumerate() {
            let at = (560.0 + 170.0 * i as f64, 20.0, 150.0, 24.0);
            items.push(item(name, "link", &format!("{site}/gp/{name}"), at));
            let at = (10.0, 60.0 + 40.0 * i as f64, 170.0, 32.0);
            items.push(item(
                &format!("My {name}"),
                "link",
                &format!("{site}/feed/{name}"),
                at,
            ));
        }
        for i in 0..3 {
            let at = (220.0 + 264.0 * f64::from(i), 300.0, 90.0, 20.0);
            items.push(item(&format!("Lamp {i}"), "link", &format!("{site}/dp/{i}"), at));
        }
        let mut page = View {
            address: format!("{site}/s?k=lamp"),
            items,
            ..View::default()
        };
        assert_eq!(found(&page, "open the second result"), Some("Lamp 1"));
        // The page itself can say what is only for getting around.
        for (i, item) in page
            .items
            .iter_mut()
            .enumerate()
            .filter(|(i, _)| i % 2 == 0 && *i < 6)
        {
            (item.frame.x, item.aside) = (300.0 * i as f64, true);
        }
        assert_eq!(found(&page, "open the second result"), Some("Lamp 1"));
        // But if nothing else is a list, it is meant.
        page.items.truncate(6);
        page.items.retain(|item| item.aside);
        assert_eq!(found(&page, "open the second link"), Some("Orders"));
    }

    #[test]
    fn results_can_lead_anywhere() {
        let mut items = vec![];
        for (i, name) in ["All", "Images", "News", "Maps"].iter().enumerate() {
            let at = (100.0 + 60.0 * i as f64, 80.0, 50.0, 20.0);
            items.push(item(
                name,
                "link",
                &format!("https://www.google.com/search?tbm={i}"),
                at,
            ));
        }
        for i in 0..4 {
            let at = (100.0, 140.0 + 120.0 * f64::from(i), 500.0, 40.0);
            items.push(item(
                &format!("Lamp {i}"),
                "link",
                &format!("https://lamps{i}.com/"),
                at,
            ));
        }
        let page = View {
            address: "https://www.google.com/search?q=lamps".into(),
            items,
            ..View::default()
        };
        assert_eq!(found(&page, "open the first result"), Some("Lamp 0"));
        assert_eq!(found(&page, "open the third link"), Some("Lamp 2"));
    }

    #[test]
    fn rows_without_addresses_count_as_well() {
        let row =
            |i: usize, name: &str| item(name, "button", "", (0.0, 100.0 + 60.0 * i as f64, 300.0, 60.0));
        let mut items: Vec<Item> = ["ozan", "lea", "kerem"]
            .iter()
            .enumerate()
            .map(|(i, name)| row(i, name))
            .collect();
        items.push(item("Send", "button", "", (700.0, 600.0, 40.0, 30.0)));
        let chats = View {
            items,
            ..View::default()
        };
        assert_eq!(found(&chats, "open the second chat"), Some("lea"));
        assert_eq!(found(&chats, "open the fourth chat"), None);
    }
}
