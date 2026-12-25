//! Orders to scroll: which way, how far, how fast, where, and until when. No model is needed for them.

use super::typos;
use crate::action::{Pace, Part, Way};
use crate::hearing::is_its_name;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Far {
    /// This many times what you can see.
    Pages(f64),
    /// To the top or the bottom.
    End,
    /// Until you say stop.
    On,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Order {
    /// `None` if you did not say it.
    pub way: Option<Way>,
    pub far: Far,
    pub pace: Pace,
    pub part: Part,
    /// What has to be on the screen, in your words.
    pub until: Option<String>,
    /// "Scroll more" goes on the way it went before.
    pub again: bool,
    /// What is in the part to scroll, if you named something, like "the comments".
    pub near: Option<String>,
}

/// A little is this much of what you can see.
pub const LITTLE: f64 = 0.25;

const DOWN: &[&str] = &["down", "downward", "downwards", "lower"];
const UP: &[&str] = &["up", "upward", "upwards", "higher"];
const FEW: &[&str] = &["bit", "little", "slightly", "tad", "tiny", "touch"];
const MANY: &[&str] = &["far", "long", "lot", "much"];
const SLOW: &[&str] = &[
    "calmly", "gently", "slow", "slower", "slowly", "smooth", "smoothly",
];
const FAST: &[&str] = &["fast", "faster", "quick", "quickly", "rapidly"];
const MORE: &[&str] = &["again", "even", "farther", "further", "more"];
const VERY: &[&str] = &["extremely", "really", "so", "super", "very"];
const ENDLESS: &[&str] = &["continuously", "endlessly", "forever", "non-stop", "nonstop"];
const UNITS: &[&str] = &["page", "pages", "screen", "screens", "time", "times"];
const UNTIL: &[&str] = &["til", "till", "until", "untill"];
const POLITE: &[&str] = &[
    "hey", "just", "now", "ok", "okay", "please", "pls", "plz", "thanks", "thx",
];
const SMALL: &[&str] = &[
    "a", "an", "at", "by", "for", "me", "of", "one", "some", "speed", "the",
];
/// These can stand for a thing as well, so they need the word "scroll".
const THIS: &[&str] = &["full", "here", "it", "that", "there", "this", "whole"];
const PLACES: &[&str] = &["in", "inside", "on", "over", "through", "within"];
const SIDES: &[&str] = &["column", "half", "list", "pane", "panel", "part", "side"];
const SEEING: &[&str] = &["find", "hit", "meet", "notice", "reach", "read", "see", "spot"];

/// What this order says, or `None` if it is none, or has something in it that is not about scrolling.
pub fn parse(request: &str) -> Option<Order> {
    let clean = |word: &&str| {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric());
        word.to_lowercase()
    };
    let raw: Vec<&str> = request.split_whitespace().collect();
    let raw = without_name(&raw, clean);
    let said: Vec<String> = raw.iter().map(clean).collect();
    let said: Vec<&str> = said.iter().map(String::as_str).collect();
    // "Go back, scroll up" are two orders.
    let begins = |word: &&str| word.starts_with("scroll");
    if said.first().is_some_and(|word| ["go", "back"].contains(word)) && said.iter().any(begins) {
        return None;
    }
    let mut order = Order {
        way: None,
        far: Far::Pages(1.0),
        pace: Pace::Usual,
        part: Part::Main,
        until: None,
        again: false,
        near: None,
    };
    let limit = said.iter().position(|word| UNTIL.contains(word));
    let limit = limit.or_else(|| said.iter().position(|word| *word == "to"));
    let head = &said[..limit.unwrap_or(said.len())];
    let verb = read_head(head, &mut order)?;
    let Some(limit) = limit else {
        let is_order = match verb {
            Verb::Scroll => true,
            Verb::Go | Verb::None => matches!(order.way, Some(Way::Up | Way::Down)),
            Verb::Back => false,
        };
        return is_order.then_some(order);
    };
    let (mut from, mut to) = (limit + 1, said.len());
    while to > from && [&["", "slowly"], POLITE].concat().contains(&said[to - 1]) {
        if said[to - 1] == "slowly" {
            order.pace = Pace::Slow;
        }
        to -= 1;
    }
    let is_until = said[limit] != "to";
    if is_until {
        if is_stop(&said[from..to]) {
            order.far = Far::On;
            return (verb == Verb::Scroll || order.way.is_some()).then_some(order);
        }
        (from, to) = what_shows(&said, from, to);
    }
    if let Some([word, whose, noun]) = said.get(to.saturating_sub(3).max(from + 1)..to)
        && ["from", "in", "on"].contains(word)
        && ["my", "the", "this"].contains(whose)
        && let Some(part) = part_called(noun)
    {
        (order.part, to) = (part, to - 3);
    }
    let what = said.get(from..to).filter(|what| !what.is_empty())?;
    if let Some((way, part, is_clear)) = end(what) {
        order.way = Some(way);
        order.far = Far::End;
        if part != Part::Main {
            order.part = part;
        }
        return (verb == Verb::Scroll || verb != Verb::None && is_clear).then_some(order);
    }
    if let ([] | ["the"], [side @ ("left" | "right")]) = what.split_at(what.len() - 1)
        && !is_until
    {
        order.way = Some(if *side == "left" { Way::Left } else { Way::Right });
        return (verb == Verb::Scroll).then_some(order);
    }
    order.far = Far::Pages(1.0);
    let words = raw[from..to].join(" ");
    let until = words.trim_end_matches(['.', ',', '!', '?', ';']).trim();
    order.until = Some(until.to_owned()).filter(|until| !until.is_empty());
    let is_order = verb == Verb::Scroll || verb == Verb::Go && order.way.is_some();
    order.until.is_some().then_some(order).filter(|_| is_order)
}

/// "A little more", right after scrolling: the whole order. `None` if it is anything else.
pub fn goes_on(request: &str) -> Option<String> {
    const TIMES: &[&str] = &["once", "one", "time"];
    let said = request.trim_end_matches(['.', '!', '?', ',', ' ']).to_lowercase();
    let words: Vec<&str> = said.split_whitespace().collect();
    let is_slower = |word: &&str| ["faster", "slower"].contains(word);
    let is_more = |word: &&str| MORE.contains(word) || is_slower(word);
    let is_how = |word: &&str| {
        [POLITE, SMALL, FEW, MANY, TIMES]
            .iter()
            .any(|all| all.contains(word))
    };
    let is_all = words.iter().all(|word| is_more(word) || is_how(word));
    (is_all && words.iter().any(is_more)).then(|| format!("scroll {said} again"))
}

/// "Veronica, scroll down" and "scroll down, Veronica" are said to it. In "until you see Veronica" that is a person.
fn without_name<'a, 'b>(raw: &'a [&'b str], clean: impl Fn(&&str) -> String) -> &'a [&'b str] {
    let is = |word: &&str| is_its_name(&clean(word));
    match raw {
        [first, rest @ ..] if is(first) => rest,
        [hey, name, rest @ ..] if POLITE.contains(&clean(hey).as_str()) && is(name) => rest,
        [rest @ .., before, name] if before.ends_with(',') && is(name) => &raw[..rest.len() + 1],
        _ => raw,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Verb {
    Scroll,
    /// "Go down", which can also be about something else.
    Go,
    /// "Back to the top".
    Back,
    None,
}

/// Everything before "until" and "to". `None` if a word in it is not about scrolling.
fn read_head(head: &[&str], order: &mut Order) -> Option<Verb> {
    let words: Vec<&str> = head
        .iter()
        .map(|word| meant(word).unwrap_or(word))
        .filter(|word| !word.is_empty() && !POLITE.contains(word))
        .collect();
    let mut rest = &words[..];
    if let [ask, "you", more @ ..] = rest
        && ["can", "could", "will", "would"].contains(ask)
    {
        rest = more;
    }
    let mut verb = match rest {
        ["go" | "move" | "keep" | "continue", ..] => Verb::Go,
        ["back"] => Verb::Back,
        _ => Verb::None,
    };
    let (mut is_more, mut names_this) = (false, false);
    while let [first, more @ ..] = rest {
        let mut next = more;
        match rest {
            ["scroll" | "scrolling", ..] => verb = Verb::Scroll,
            ["don't" | "dont", "stop", "scrolling", after @ ..] => {
                (verb, order.far, next) = (Verb::Scroll, Far::On, after);
            }
            ["page", "up" | "down", ..] if verb == Verb::None => verb = Verb::Scroll,
            ["go", "on", "scrolling", ..] => (order.far, next) = (Far::On, &more[1..]),
            ["go" | "move", ..] if rest.len() == words.len() => {}
            ["keep" | "continue", "scrolling", ..] => order.far = Far::On,
            ["keep" | "continue", "going", after @ ..] => (order.far, next) = (Far::On, after),
            ["back", ..] if more.iter().any(|word| UP.contains(word) || DOWN.contains(word)) => {}
            ["back"] => {
                if verb == Verb::Scroll {
                    order.way = Some(Way::Up);
                }
            }
            ["all", "the", "way", after @ ..] => (order.far, next) = (Far::End, after),
            ["completely" | "entirely" | "fully", ..] => order.far = Far::End,
            ["half", ..] => order.far = Far::Pages(0.5),
            ["left" | "right", side, after @ ..] if SIDES.contains(side) => {
                (order.part, next) = (side_part(first), after);
            }
            ["left", ..] => order.way = Some(Way::Left),
            ["right" | "sideways", ..] => order.way = Some(Way::Right),
            ["once", ..] => order.far = Far::Pages(1.0),
            ["twice", ..] => order.far = Far::Pages(2.0),
            ["couple", ..] => order.far = Far::Pages(2.0),
            ["few", ..] => order.far = Far::Pages(3.0),
            [number, unit, after @ ..] if UNITS.contains(unit) && count(number).is_some() => {
                (order.far, next) = (Far::Pages(count(number)?), after);
            }
            // Those are more often about the volume.
            ["lower" | "higher", ..] if verb == Verb::None => return None,
            [very, pace, after @ ..] if VERY.contains(very) && SLOW.contains(pace) => {
                (order.pace, next) = (Pace::Slowest, after);
            }
            [word, ..] if VERY.contains(word) => {}
            [word, ..] if DOWN.contains(word) => order.way = Some(Way::Down),
            [word, ..] if UP.contains(word) => order.way = Some(Way::Up),
            [word, ..] if FEW.contains(word) => order.far = Far::Pages(LITTLE),
            [word, ..] if MANY.contains(word) => order.far = Far::Pages(3.0),
            [word, ..] if SLOW.contains(word) => order.pace = Pace::Slow,
            [word, ..] if FAST.contains(word) => order.pace = Pace::Fast,
            [word, ..] if MORE.contains(word) => is_more = true,
            [word, ..] if ENDLESS.contains(word) => order.far = Far::On,
            [word, ..] if PLACES.contains(word) => {
                let mut place = more;
                while let ["the" | "this" | "my" | "that", after @ ..] = place {
                    place = after;
                }
                if *word == "through" {
                    order.far = Far::On;
                }
                next = match place {
                    ["left" | "right", side, after @ ..] if SIDES.contains(side) => after,
                    ["left" | "right", after @ ..] => after,
                    [noun, after @ ..] if part_called(noun).is_some() => after,
                    _ => name_in(place, order)?,
                };
                if order.near.is_none() {
                    order.part = part_called(place[0]).unwrap_or_else(|| side_part(place[0]));
                }
            }
            ["the" | "my", noun, ..] if verb == Verb::Scroll && !is_known(noun) => {
                next = name_in(more, order)?
            }
            [word, ..] if THIS.contains(word) => names_this = true,
            [word, ..] if SMALL.contains(word) || UNITS.contains(word) => {}
            [word, ..] => order.part = part_called(word)?,
            [] => {}
        }
        rest = next;
    }
    if verb != Verb::Scroll && names_this {
        return None;
    }
    order.again = is_more && order.way.is_none();
    Some(verb)
}

/// The word about scrolling that was meant, if this has a slip in it.
fn meant(word: &str) -> Option<&'static str> {
    const VERBS: &[&str] = &["scroll", "scrolling"];
    let all = [VERBS, DOWN, UP, FEW, SLOW, FAST, MORE];
    let mut known = all.iter().flat_map(|words| words.iter());
    if let Some(same) = known.clone().find(|known| **known == word) {
        return Some(same);
    }
    let is_near = |known: &&&str| known.len() > 3 && typos::slips(word, known).is_some();
    let is_other = [MANY, VERY, ENDLESS, UNITS, POLITE, SMALL, THIS, PLACES, SIDES]
        .iter()
        .any(|words| words.contains(&word));
    known.find(is_near).copied().filter(|_| !is_other)
}

/// Can this word say how to scroll?
fn is_known(word: &str) -> bool {
    let others = [
        "all",
        "back",
        "beginning",
        "bottom",
        "couple",
        "end",
        "few",
        "half",
        "left",
        "once",
        "right",
        "sideways",
        "start",
        "top",
        "twice",
        "way",
    ];
    let all = [
        MANY, VERY, ENDLESS, UNITS, POLITE, SMALL, THIS, PLACES, SIDES, &others,
    ];
    meant(word).is_some() || part_called(word).is_some() || all.iter().any(|words| words.contains(&word))
}

/// Takes the name of a thing from the beginning of this, and returns what comes after it.
fn name_in<'a, 'b>(words: &'a [&'b str], order: &mut Order) -> Option<&'a [&'b str]> {
    const JOINS: &[&str] = &["and", "bar", "then", "wheel"];
    let end = words
        .iter()
        .position(|word| is_known(word))
        .unwrap_or(words.len());
    let (name, rest) = words.split_at(end);
    let is_name = (1..=4).contains(&name.len()) && !name.iter().any(|word| JOINS.contains(word));
    order.near = is_name.then(|| name.join(" "));
    is_name.then_some(rest)
}

fn count(word: &str) -> Option<f64> {
    const NUMBERS: &[&str] = &[
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    ];
    let named = NUMBERS.iter().position(|number| *number == word).map(|i| i + 1);
    let number = named.or_else(|| word.parse().ok())?;
    (1..=50).contains(&number).then_some(number as f64)
}

fn side_part(side: &str) -> Part {
    if side == "left" { Part::Left } else { Part::Right }
}

fn part_called(noun: &str) -> Option<Part> {
    match noun {
        "chat" | "conversation" | "messages" => Some(Part::Chat),
        "chats" | "contacts" | "inbox" | "list" | "menu" | "sidebar" => Some(Part::List),
        "app" | "feed" | "page" | "screen" | "site" | "website" | "window" => Some(Part::Main),
        _ => None,
    }
}

/// "The bottom of the page": which way that is, in which part, and whether it can only be about scrolling.
fn end(what: &[&str]) -> Option<(Way, Part, bool)> {
    let what = what.strip_prefix(&["the"]).unwrap_or(what);
    let what = what.strip_prefix(&["very"]).unwrap_or(what);
    let (way, is_clear) = match *what.first()? {
        "top" => (Way::Up, true),
        "beginning" => (Way::Up, true),
        "start" => (Way::Up, false),
        "bottom" | "end" => (Way::Down, true),
        _ => return None,
    };
    match &what[1..] {
        [] => Some((way, Part::Main, is_clear)),
        ["of", noun] | ["of", "the" | "this" | "my", noun] => Some((way, part_called(noun)?, is_clear)),
        _ => None,
    }
}

/// "Until I say stop".
fn is_stop(what: &[&str]) -> bool {
    let is_told = ["i", "told", "you"].contains(what.first().unwrap_or(&""));
    matches!(what, ["stop"] | ["i", "stop", ..] | ["i", "say", "so"])
        || is_told && what.last() == Some(&"stop")
}

/// Takes "you see" from the beginning, and "shows up" from the end.
fn what_shows(said: &[&str], mut from: usize, mut to: usize) -> (usize, usize) {
    let after = match &said[from..to] {
        ["i" | "it" | "we" | "you", "can" | "could", see, ..] if SEEING.contains(see) => 3,
        [
            "i" | "it" | "we" | "you",
            "are" | "get" | "come",
            "at" | "to" | "across",
            ..,
        ] => 3,
        ["i" | "it" | "we" | "you", see, ..] if SEEING.contains(see) => 2,
        ["there", "is" | "are", ..] => 2,
        ["there's", ..] => 1,
        [see, ..] if SEEING.contains(see) => 1,
        _ => 0,
    };
    from += after;
    let before = match &said[from..to] {
        [.., "is" | "are", "on", "the", "screen"] => 4,
        [.., "is" | "are", "on", "screen"] | [.., "come" | "comes", "into", "view"] => 3,
        [.., "is" | "are", "visible" | "there" | "shown"] => 2,
        [.., "show" | "shows" | "come" | "comes" | "pop" | "pops", "up"] => 2,
        [.., "appear" | "appears" | "shows"] => 1,
        _ => 0,
    };
    to -= before;
    (from, to)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Way, how far, how fast, where, and until when, if that is not the usual.
    fn read(request: &str) -> Option<String> {
        let order = parse(request)?;
        let mut said = vec![order.way.map_or("-".into(), |way| format!("{way:?}"))];
        match order.far {
            Far::Pages(1.0) => {}
            Far::Pages(LITTLE) => said.push("little".into()),
            Far::Pages(n) => said.push(n.to_string()),
            Far::End => said.push("end".into()),
            Far::On => said.push("on".into()),
        }
        if order.pace != Pace::Usual {
            said.push(format!("{:?}", order.pace));
        }
        if order.part != Part::Main {
            said.push(format!("in {:?}", order.part));
        }
        if order.again {
            said.push("again".into());
        }
        said.extend(order.near.map(|near| format!("at {near}")));
        said.extend(order.until.map(|until| format!("to {until}")));
        Some(said.join(" ").to_lowercase())
    }

    fn check(all: &[(&str, &str)]) {
        for (request, wanted) in all {
            assert_eq!(read(request).as_deref(), Some(*wanted), "{request}");
        }
    }

    #[test]
    fn which_way_and_how_far() {
        check(&[
            ("scroll", "-"),
            ("scroll down", "down"),
            ("Scroll up.", "up"),
            ("please scroll down now", "down"),
            ("can you scroll down?", "down"),
            ("scroll up little", "up little"),
            ("scroll up a little bit", "up little"),
            ("scroll a bit down", "down little"),
            ("scroll down slightly", "down little"),
            ("scroll down half a page", "down 0.5"),
            ("scroll half a page down", "down 0.5"),
            ("scroll down 3 pages", "down 3"),
            ("scroll two screens up", "up 2"),
            ("scroll down twice", "down 2"),
            ("scroll down a few times", "down 3"),
            ("scroll down one page", "down"),
            ("scroll down a page", "down"),
            ("scroll down a lot", "down 3"),
            ("scroll far down", "down 3"),
            ("scroll left", "left"),
            ("scroll to the right", "right"),
            ("scroll sideways a bit", "right little"),
            ("page down", "down"),
            ("go down a bit", "down little"),
            ("go further down", "down"),
            ("go back up", "up"),
            ("down", "down"),
            ("a bit up", "up little"),
            ("further down", "down"),
            ("scroll back up", "up"),
            ("scroll back", "up"),
            ("scroll more", "- again"),
            ("scroll a bit more", "- little again"),
            ("scroll down more", "down"),
            ("scroll a bit lower", "down little"),
            ("scroll again", "- again"),
        ]);
    }

    #[test]
    fn how_fast() {
        check(&[
            ("scroll slowly down", "down slow"),
            ("scroll down slowly", "down slow"),
            ("scroll slowly", "- slow"),
            ("slowly scroll up", "up slow"),
            ("scroll up very slowly", "up slowest"),
            ("scroll down really slow", "down slowest"),
            ("scroll down smoothly", "down slow"),
            ("scroll down fast", "down fast"),
            ("quickly scroll up a little", "up little fast"),
            ("scroll down a little slowly", "down little slow"),
        ]);
    }

    #[test]
    fn to_the_end_or_until_you_say_stop() {
        check(&[
            ("scroll to the top", "up end"),
            ("scroll to top", "up end"),
            ("scroll all the way down", "down end"),
            ("scroll all the way up slowly", "up end slow"),
            ("scroll down to the bottom of the page", "down end"),
            ("scroll to the end", "down end"),
            ("scroll back to the beginning", "up end"),
            ("scroll until the end", "down end"),
            ("scroll until you reach the bottom", "down end"),
            ("go to the top", "up end"),
            ("go to the bottom of the page", "down end"),
            ("go all the way down", "down end"),
            ("back to the top", "up end"),
            ("keep scrolling", "- on"),
            ("keep scrolling down slowly", "down on slow"),
            ("continue scrolling up", "up on"),
            ("scroll down until i say stop", "down on"),
            ("scroll slowly until I tell you to stop", "- on slow"),
            ("scroll down nonstop", "down on"),
            ("scroll through the page slowly", "- on slow"),
        ]);
    }

    #[test]
    fn until_something_shows() {
        check(&[
            ("scroll till you see reviews", "- to reviews"),
            ("scroll until you see the reviews", "- to the reviews"),
            ("scroll down until I see Contact us", "down to contact us"),
            ("scroll up till you find a cake", "up to a cake"),
            ("scroll slowly until you see x", "- slow to x"),
            (
                "scroll down slowly till you get to Shipping",
                "down slow to shipping",
            ),
            ("scroll until reviews show up", "- to reviews"),
            ("scroll until the price is visible", "- to the price"),
            ("scroll until there is a red lamp", "- to a red lamp"),
            ("scroll to the reviews", "- to the reviews"),
            (
                "scroll down to the comments section",
                "down to the comments section",
            ),
            ("go down to the reviews", "down to the reviews"),
            ("scroll untill you see \"up and down\"", "- to \"up and down\""),
            ("scroll up to the first message", "up to the first message"),
            ("scroll until you see the top story", "- to the top story"),
            ("keep scrolling until you see jale", "- to jale"),
        ]);
        let order = parse("scroll till you see Contact Us").unwrap();
        assert_eq!(order.until.unwrap(), "Contact Us", "in your own letters");
    }

    #[test]
    fn in_a_part_of_the_window() {
        check(&[
            ("scroll the chat up", "up in chat"),
            ("scroll up in the conversation a bit", "up little in chat"),
            ("scroll down in the list", "down in list"),
            ("scroll the sidebar down", "down in list"),
            ("scroll down on the left", "down in left"),
            ("scroll the right side up", "up in right"),
            ("scroll this page down", "down"),
            ("scroll down the page slowly", "down slow"),
            ("scroll down here", "down"),
            ("scroll in the list until you see jale", "- in list to jale"),
            ("scroll until you see jale in the list", "- in list to jale"),
            ("scroll up to the cake in this chat", "up in chat to the cake"),
            ("scroll until you see a lamp on the page", "- to a lamp"),
        ]);
    }

    #[test]
    fn at_something_that_you_name() {
        check(&[
            ("scroll right in the offers", "right at offers"),
            ("scroll the comments down slowly", "down slow at comments"),
            (
                "scroll down a bit in the order details",
                "down little at order details",
            ),
            (
                "scroll in the comments until you see jale",
                "- at comments to jale",
            ),
            ("scroll down on instagram", "down at instagram"),
        ]);
    }

    #[test]
    fn slips_are_no_problem() {
        check(&[
            ("scrol down", "down"),
            ("scrool down slowly", "down slow"),
            ("srcoll up a litle", "up little"),
            ("scroll dwon", "down"),
            ("scroll slowley down", "down slow"),
            ("scrol down a bit pls", "down little"),
            ("plz scroll up", "up"),
        ]);
    }

    #[test]
    fn everything_else_is_not_about_scrolling() {
        for request in [
            "",
            "open the second one",
            "go back",
            "go to the reviews",
            "go to the top story",
            "go up a folder",
            "turn the volume up",
            "move it up",
            "move the lamp down",
            "press down",
            "right",
            "more",
            "again",
            "top",
            "stop",
            "slowly",
            "a little",
            "scroll wheel",
            "go down the list of names and pick one",
            "scroll down and open the second one",
            "scroll bar",
            "lower",
            "a bit higher",
            "click scroll down",
            "go",
            "page",
            "the page",
            "keep it",
            "go to start",
            "until you see reviews",
        ] {
            assert_eq!(read(request), None, "{request}");
        }
    }

    #[test]
    fn never_breaks() {
        let request = "please keep scrolling the left side back down very slowly a few pages to the end until you see it";
        let words: Vec<&str> = request.split(' ').collect();
        for from in 0..words.len() {
            for to in from..=words.len() {
                parse(&words[from..to].join(" "));
            }
        }
    }

    #[test]
    fn its_own_name_can_be_a_person_too() {
        for call in [
            "hey Veronica scroll down",
            "Veronica, scroll down",
            "scroll down, Veronica",
        ] {
            assert_eq!(read(call).as_deref(), Some("down"), "{call}");
        }
        let until = read("scroll down until you see Veronica");
        assert_eq!(until.as_deref(), Some("down to veronica"));
        assert_eq!(read("scroll to Veronica").as_deref(), Some("- to veronica"));
    }

    #[test]
    fn more_goes_on_only_after_scrolling() {
        for (request, whole) in [
            ("A little more.", "scroll a little more again"),
            ("more", "scroll more again"),
            ("again", "scroll again again"),
            ("one more time", "scroll one more time again"),
            ("a bit slower please", "scroll a bit slower please again"),
            ("even further", "scroll even further again"),
        ] {
            assert_eq!(goes_on(request).as_deref(), Some(whole), "{request}");
            assert!(parse(whole).is_some_and(|order| order.again), "{whole}");
        }
        assert_eq!(
            parse("scroll a little more again").unwrap().far,
            Far::Pages(LITTLE)
        );
        for other in [
            "scroll a little more",
            "up",
            "tell me more",
            "more options",
            "it",
            "please",
            "the",
            "one",
            "once",
            "do it again",
            "page",
            "a lot",
            "slowly",
            "",
        ] {
            assert_eq!(goes_on(other), None, "{other}");
        }
    }
}
