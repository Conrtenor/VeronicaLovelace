//! "Make it for six people at 7" has two details, and each belongs somewhere else. One question finds
//! the place for all of them. The model likes to fill in more than you said, so every answer needs a
//! word of yours, or has to be very sure.
//! `cargo run --release --example details` measures how well this works.

use super::amounts;
use super::matcher;
use super::picker::{self, Ask, Pick};
use super::rows;
use super::{asked, system, words};
use crate::view::{Item, View, harmless, plain};
use std::sync::LazyLock;

/// One thing you said, and where it belongs.
#[derive(Debug, Clone, PartialEq)]
pub struct Detail {
    pub item: Item,
    /// What to type there, or what to choose in this list.
    pub text: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Form {
    /// In the order to do them.
    pub details: Vec<Detail>,
    /// What it found no place for: numbers, names and whole parts of the request.
    pub left: Vec<String>,
}

/// What can be set.
const SETTINGS: [&str; 4] = ["field", "popup", "option", "checkbox"];
/// What does something at once. The tabs of a browser are left out, because they only distract: without
/// them it found four more details on two real pages.
const BUTTONS: [&str; 2] = ["button", "link"];

pub fn is_button(item: &Item) -> bool {
    BUTTONS.contains(&item.kind.as_str())
}

/// For your words in a field or a list. This likely, it was right in all but one of 60 cases, and then
/// the check would not have helped.
const LIKELY: f64 = 0.9;
/// For the check and the answer itself together, on average.
const SURE: f64 = 0.68;
/// Less than this is only a guess.
const GUESS: f64 = 0.5;
/// For what is left when everything else has its place.
const LEFT_OVER: f64 = 0.6;
/// For a box that you named. Whether it goes on or off is another question.
const LIKELY_BOX: f64 = 0.5;
/// For the check alone, if it is about something to choose in a list.
const SURE_OF_A_LIST: f64 = 0.8;
/// For something that has no word of yours, like "Bring a bicycle" for "my bike".
const VERY_SURE: f64 = 0.8;

const RULES: &str = "You operate a Mac for a person. You see a list of everything on the screen and get a \
request. Answer with each thing on the list that has to change or be clicked for it, one on each line, \
copied exactly. For a field, add the text to type. For a popup, add what to choose in it. Use only what \
the person said, and leave everything else the way it is. If what they want is not on the list, answer none.";

type Things = &'static [(&'static str, &'static str)];
/// App, window, things on the screen, and requests with their right answers.
const EXAMPLES: [(&str, &str, Things, Things); 4] = [
    (
        "Safari",
        "Report a problem",
        &[
            ("button", "Go back"),
            ("field", "Your name, empty"),
            ("field", "Street, empty"),
            ("field", "House number, empty"),
            ("popup", "Kind: Other"),
            ("popup", "How bad: Small"),
            ("option", "By mail, off"),
            ("option", "By phone, off"),
            ("checkbox", "Stay anonymous, off"),
            ("field", "What happened, empty"),
            ("button", "Attach a photo"),
            ("button", "Send report"),
        ],
        &[
            (
                "a broken light at 12 Mill Road",
                r#""Street, empty" field #3 = "Mill Road"
"House number, empty" field #4 = "12"
"What happened, empty" field #10 = "broken light""#,
            ),
            ("Make it anonymous", r#""Stay anonymous, off" checkbox #9"#),
            (
                "it is very bad, and answer me by phone",
                r#""How bad: Small" popup #6 = "very bad"
"By phone, off" option #8"#,
            ),
            ("Cancel my account", "none"),
            ("add a picture of it", r#""Attach a photo" button #11"#),
        ],
    ),
    (
        "Safari",
        "Boat tour",
        &[
            ("field", "Your name, empty"),
            ("field", "Email, empty"),
            ("popup", "Seats: 1"),
            ("option", "At 10:00, off"),
            ("option", "At 11:00, off"),
            ("option", "At 12:00, off"),
            ("checkbox", "Bring lunch, off"),
            ("popup", "Language: English"),
            ("button", "Reserve"),
        ],
        &[
            (
                "three seats at 11 with lunch",
                r#""Seats: 1" popup #3 = "three"
"At 11:00, off" option #5
"Bring lunch, off" checkbox #7"#,
            ),
            ("Take the one at 12", r#""At 12:00, off" option #6"#),
            (
                "a tour in French for Kim Berg",
                r#""Your name, empty" field #1 = "Kim Berg"
"Language: English" popup #8 = "French""#,
            ),
        ],
    ),
    (
        "Clock",
        "New alarm",
        &[
            ("field", "Label, empty"),
            ("field", "Hour: 7"),
            ("popup", "Sound: Radar"),
            ("checkbox", "Snooze, on"),
            ("checkbox", "Weekdays only, off"),
            ("button", "Cancel"),
            ("button", "Save"),
        ],
        &[
            (
                "wake me at 6 on weekdays with the harp sound",
                r#""Hour: 7" field #2 = "6"
"Sound: Radar" popup #3 = "harp"
"Weekdays only, off" checkbox #5"#,
            ),
            (
                "Label it Swimming with Kim",
                r#""Label, empty" field #1 = "Swimming with Kim""#,
            ),
            (
                "no snooze, and save it",
                r#""Snooze, on" checkbox #4
"Save" button #7"#,
            ),
        ],
    ),
    (
        "Finder",
        "Work",
        &[
            ("button", "Back"),
            ("folder", "Reports"),
            ("file", "plan.docx"),
            ("button", "Close window"),
        ],
        &[
            ("Open the Reports folder", r#""Reports" folder #2"#),
            ("Open the holiday pictures", "none"),
        ],
    ),
];

/// The same for every question, so the model has it in memory after the first one.
pub(super) static LESSON: LazyLock<String> = LazyLock::new(|| {
    let mut text = system(RULES);
    for (app, window, things, asks) in EXAMPLES {
        let screen = picker::screen(&picker::example(app, window, things));
        for (i, (request, answer)) in asks.iter().enumerate() {
            let screen = if i == 0 { screen.as_str() } else { "" };
            text += &format!(
                "{}{answer}\n<|im_end|>\n",
                asked(&format!("{screen}Request: {request}"))
            );
        }
    }
    text
});

/// These begin another detail.
pub(super) const STARTS: &[&str] = &[
    "about", "and", "as", "at", "by", "called", "ends", "for", "from", "in", "named", "on", "saying",
    "starts", "that", "to", "under", "until", "with", "without",
];
/// And these say nothing about it.
pub(super) const SMALL: &[&str] = &[
    "a", "an", "are", "be", "had", "has", "have", "he", "her", "here", "him", "his", "i", "is", "it", "make",
    "me", "my", "need", "needs", "of", "one", "our", "please", "put", "she", "should", "some", "the", "them",
    "there", "they", "this", "want", "wants", "was", "we", "were", "will", "would", "you", "your",
];

/// Fields for what something is called, in your own words. The model likes to make those too short: "garage"
/// for "call the garage".
const TITLES: &[&str] = &["event", "reminder", "task", "title", "to do", "todo", "what"];
/// These say what to do with the form, so they are not a part of a title.
pub(super) const COMMANDS: &[&str] = &[
    "add", "change", "choose", "click", "create", "delete", "enter", "fill", "find", "give", "look", "new",
    "note", "open", "plan", "press", "remind", "remove", "save", "schedule", "search", "select", "set",
    "show", "start", "switch", "turn", "type", "write",
];
/// Verbs that do not tell which button is meant.
const SAYS_LITTLE: &[&str] = &[
    "change", "choose", "get", "give", "make", "open", "put", "see", "select", "set", "show", "take",
];
/// Names of lists for how many people there will be.
const PEOPLE: &[&str] = &[
    "adults",
    "guests",
    "passengers",
    "people",
    "persons",
    "portions",
    "seats",
    "servings",
    "travelers",
    "travellers",
];
pub(super) const SPANS: &[&str] = &[
    "day", "days", "hour", "hours", "minute", "minutes", "month", "months", "night", "nights", "week",
    "weeks", "year", "years",
];
/// When something is. That has a field of its own, or there is no place for it.
const TIMES: &[&str] = &[
    "afternoon",
    "evening",
    "friday",
    "midnight",
    "monday",
    "month",
    "morning",
    "night",
    "noon",
    "saturday",
    "sunday",
    "thursday",
    "today",
    "tomorrow",
    "tonight",
    "tuesday",
    "wednesday",
    "week",
    "weekend",
];
/// After these a title begins, like in "call it Lunch" and "remind me to eat".
const LEADS: &[&str] = &["called", "it", "named", "saying", "that", "this", "titled", "to"];

fn is_title(item: &Item) -> bool {
    let label = meant(matcher::label(item)).join(" ");
    item.kind == "field" && TITLES.contains(&label.as_str())
}

pub(super) fn tells(word: &str) -> bool {
    (word.chars().count() > 2 || is_number(word)) && !SMALL.contains(&word) && !STARTS.contains(&word)
}

pub(super) fn is_number(word: &str) -> bool {
    word.contains(char::is_numeric)
}

/// The words, with "six" and "6" as the same.
pub(super) fn meant(text: &str) -> Vec<String> {
    const NUMBERS: [&str; 13] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
        "twelve",
    ];
    let mut before = String::new();
    let digits = |word: String| {
        // "The one with a view" is no number.
        let is_number = word != "one" || !["the", "this", "that"].contains(&before.as_str());
        before.clone_from(&word);
        match NUMBERS.iter().position(|number| *number == word) {
            Some(n) if is_number => n.to_string(),
            _ if word == "double" || word == "twice" => "2".into(),
            _ => match word.find(|c: char| !c.is_ascii_digit()) {
                Some(i) if i > 0 && ["st", "nd", "rd", "th"].contains(&&word[i..]) => word[..i].into(),
                _ => word,
            },
        }
    };
    words(text).into_iter().map(digits).collect()
}

/// The same word, or a form of it, like "insure" and "insurance" or "reply" and "replies".
pub(super) fn alike(a: &str, b: &str) -> bool {
    let stem = |word: &str| match (word.strip_suffix('y'), word.strip_suffix('e')) {
        (Some(stem), _) => format!("{stem}i"),
        (_, Some(stem)) if stem.chars().count() > 4 => stem.to_owned(),
        _ => word.to_owned(),
    };
    let begins = |a: &str, b: &str| a.chars().count() > 3 && b.starts_with(a);
    let is_birth = |a: &str, b: &str| a == "born" && b.starts_with("birth");
    a == b
        || is_birth(a, b)
        || is_birth(b, a)
        || begins(a, b)
        || begins(b, a)
        || begins(&stem(a), b)
        || begins(&stem(b), a)
}

/// Those of `said` that are in this text.
fn yours(said: &[String], text: &str) -> Vec<String> {
    let text = meant(text);
    let is_in = |word: &&String| tells(word) && text.iter().any(|other| alike(word, other));
    said.iter().filter(is_in).cloned().collect()
}

/// May this be about several things on this screen? Only then is it worth the question.
pub fn has_several(view: &View, request: &str) -> bool {
    let is_setting = |item: &&Item| !item.around && SETTINGS.contains(&item.kind.as_str());
    if view.items.iter().filter(is_setting).count() < 2 {
        return false;
    }
    // "Make it for six" has two parts, but the first says nothing.
    let telling = |part: &String| meant(part).iter().any(|word| tells(word));
    parts(request).iter().filter(|part| telling(part)).count() > 1
}

/// "Make it", "for six people", "at 7". Each may be a detail of its own.
fn parts(request: &str) -> Vec<String> {
    let starts = |word: &str| STARTS.contains(&word.to_lowercase().as_str());
    let mut parts: Vec<Vec<&str>> = vec![vec![]];
    let mut ended = false;
    for word in request.split_whitespace() {
        let so_far = parts.last().expect("there is one from the beginning");
        if ended || starts(word) && so_far.iter().any(|word| !starts(word)) {
            parts.push(vec![]);
        }
        parts.last_mut().expect("there is one").push(word);
        ended = word.ends_with([',', ';']);
    }
    let whole = |part: Vec<&str>| part.join(" ").trim_end_matches([',', ';', '.']).to_owned();
    parts.into_iter().map(whole).collect()
}

/// This was clicked. Did you say more than that? "New event on Friday at 7" is not done with "New
/// event". If you did not name what was clicked, one more thing is not enough.
pub fn has_more(request: &str, clicked: &str) -> bool {
    let is_named = !yours(&meant(request), clicked).is_empty();
    values(request, &meant(clicked)).len() > usize::from(!is_named)
}

/// "Add a book" opened a form, and "Add book" there finishes it. The model overlooks that sometimes, and then nothing is
/// saved. Only a button that says the same counts, and only if there is no other like it.
pub fn finishes(view: &View, clicked: &Item) -> Option<Item> {
    let said = |item: &Item| -> Vec<String> {
        let words = meant(matcher::label(item)).into_iter();
        words.filter(|word| !SMALL.contains(&word.as_str())).collect()
    };
    let wanted = said(clicked);
    let mut same =
        (view.items.iter()).filter(|item| is_button(item) && !wanted.is_empty() && said(item) == wanted);
    same.next().filter(|_| same.next().is_none()).cloned()
}

/// Are there more numbers and names in the request than one, besides what this part of the screen says?
/// Then it is about more than this part.
pub fn is_about_more(part: &View, request: &str) -> bool {
    let known: Vec<String> = part.items.iter().flat_map(|item| meant(&item.name)).collect();
    values(request, &known).len() > 1
}

/// Does this only say what the window is about anyway, like "a hotel" where you search for hotels?
pub fn goes_without_saying(view: &View, text: &str) -> bool {
    let known = about(view);
    let is_known = |word: &String| known.iter().any(|other| alike(word, other));
    meant(text).iter().filter(|word| tells(word)).all(is_known)
}

/// Without what belongs to the browser. "Share" and "New Tab" only distract: with them, 7 of 96
/// requests more went wrong.
fn without_browser(view: &View) -> View {
    let mut view = view.clone();
    view.items.retain(|item| !item.around);
    view
}

/// What can be set or clicked, and where that is in the full list. Reading less is faster.
fn page(view: &View) -> (View, Vec<usize>) {
    let is_part = |i: &usize| {
        let kind = view.items[*i].kind.as_str();
        SETTINGS.contains(&kind) || BUTTONS.contains(&kind)
    };
    let places: Vec<usize> = (0..view.items.len()).filter(is_part).collect();
    let page = View {
        app_name: view.app_name.clone(),
        window: view.window.clone(),
        items: places.iter().map(|&i| view.items[i].clone()).collect(),
        ..View::default()
    };
    (page, places)
}

fn beginning(page: &View) -> String {
    format!("{}<|im_start|>user\n{}Request:", *LESSON, picker::screen(page))
}

/// The part that only depends on the screen, if there may ever be a question about it.
pub(super) fn screen_part(view: &View) -> Option<String> {
    has_several(view, "one and two").then(|| beginning(&page(&without_browser(view)).0))
}

fn grammar(page: &View) -> String {
    let (mut with, mut other, mut dials) = (vec![], vec![], vec![]);
    for (item, line) in page.items.iter().zip(page.lines()) {
        let line = format!("\"{}\"", line.replace('"', "\\\""));
        let takes_text = ["field", "popup"].contains(&item.kind.as_str());
        match takes_text {
            _ if item.dial => &mut dials,
            true => &mut with,
            false => &mut other,
        }
        .push(line);
    }
    let mut kinds = vec![];
    let mut rules = String::new();
    for (name, lines, text) in [
        ("with", with, r#" " = \"" [^"\n]{1,100} "\"""#),
        ("other", other, ""),
    ] {
        if !lines.is_empty() {
            kinds.push(name);
            rules += &format!("\n{name} ::= ({}){text}", lines.join(" | "));
        }
    }
    if !dials.is_empty() {
        kinds.push(picker::DIAL);
        rules += &format!("\ndial ::= {}", dials.join(" | "));
    }
    format!(
        "root ::= \"none\\n\" | line{{1,7}}\nline ::= ({}) \"\\n\"{rules}",
        kinds.join(" | ")
    )
}

/// A line of the answer that may be right.
struct Found {
    /// Where it is in the full list.
    place: usize,
    text: Option<String>,
    /// Your words that this is for.
    yours: Vec<String>,
    sure: f64,
    /// It is the way you want it, so there is nothing to do.
    already: bool,
}

/// Finds a place for every detail of the request.
pub fn fill<A: Ask>(view: &View, request: &str, ask: &mut A) -> Result<Form, A::Error> {
    let view = &without_browser(view);
    let mut first = once(view, request, &[], false, ask)?;
    // Not over the next "on" or "for" yet, because there may be a better place for that.
    first.complete_title(view, request, false);
    let rest = first.rest(view, request);
    // With only a button this is not about filling in something.
    let is_setting = |it: &Found| !is_button(&view.items[it.place]);
    if first.found.iter().any(is_setting) && !rest.is_empty() {
        // The model overlooks things in a long sentence. What is left is short, and the screen it knows
        // already, so this takes 0.1 s.
        let taken: Vec<usize> = first.found.iter().map(|it| it.place).collect();
        let more = once(view, &rest.join(", "), &taken, true, ask)?;
        let is_open = |text: &str| {
            let words = meant(text);
            more.left
                .iter()
                .any(|(other, _)| !yours(&words, other).is_empty())
        };
        first.left.retain(|(text, _)| is_open(text));
        first.used.extend(more.used);
        first.found.extend(more.found);
    }
    first.complete_title(view, request, true);
    let Round { found, mut left, .. } = first;
    let is_button = |it: &Found| is_button(&view.items[it.place]);
    if found.iter().filter(|it| is_button(it)).count() > 1 {
        // They may lead to different pages, so this is not about filling in something.
        return Ok(Form::default());
    }
    // "Three rooms" is not "Lowest rent", if you said nothing about a limit or a rent.
    let said = meant(request);
    let limits = amounts::limits(view, request).0;
    let is_free = |it: &Found| {
        let item = &view.items[it.place];
        let text = meant(it.text.as_deref().unwrap_or_default());
        let is_limit =
            item.kind == "field" && amounts::is_limit(item) && text.iter().any(|word| is_number(word));
        is_limit
            && limits.iter().all(|(place, _)| *place != it.place)
            && yours(&said, matcher::label(item)).is_empty()
    };
    let (free, mut found): (Vec<Found>, Vec<Found>) = found.into_iter().partition(is_free);
    for number in free.into_iter().flat_map(|it| it.yours) {
        let is_used = |it: &Found| it.yours.contains(&number);
        if is_number(&number) && !found.iter().any(is_used) {
            left.push((number, false));
        }
    }
    // "Books by Paula Lind" are what you look for, and not a title.
    let looks_up = |item: &Item| {
        let label = meant(matcher::label(item));
        BUTTONS.contains(&item.kind.as_str())
            && ["search", "find"]
                .iter()
                .any(|verb| label.iter().any(|word| word == verb))
    };
    if found.len() > 1 && view.items.iter().any(looks_up) {
        let first = request.split_whitespace().next().unwrap_or_default();
        let is_plain = first.ends_with('s') && first.chars().all(char::is_lowercase);
        found.retain(|it| {
            let label = meant(matcher::label(&view.items[it.place]));
            let is_name = label
                .iter()
                .any(|word| ["name", "title"].contains(&word.as_str()));
            !(is_plain && is_name && it.text.as_deref() == Some(first))
        });
    }
    // "And check availability" may be left, and be what a button is called.
    if !found.is_empty() && !found.iter().any(is_button) {
        let named = |words: &str| {
            let words = meant(words);
            let is_it = |i: &usize| {
                let item = &view.items[*i];
                BUTTONS.contains(&item.kind.as_str())
                    && !words.is_empty()
                    && meant(matcher::label(item)) == words
            };
            let mut buttons = (0..view.items.len()).filter(is_it);
            buttons.next().filter(|_| buttons.next().is_none())
        };
        let mut buttons: Vec<(usize, usize)> = vec![];
        for (at, (words, _)) in left.iter().enumerate() {
            let words = words.trim_start_matches([',', ' ']);
            let words = ["and ", "then "]
                .iter()
                .fold(words, |words, start| words.strip_prefix(start).unwrap_or(words));
            buttons.extend(named(words).map(|i| (at, i)));
        }
        if let [(at, place)] = buttons[..] {
            left.remove(at);
            found.push(Found {
                place,
                text: None,
                yours: vec![],
                sure: 1.0,
                already: false,
            });
        }
    }
    // A button comes last, because it is about all that was filled in.
    found.sort_by_key(|it| (is_button(it), it.place));
    Ok(Form {
        left: left.into_iter().map(|(words, _)| words).collect(),
        details: found
            .into_iter()
            .map(|it| Detail {
                item: view.items[it.place].clone(),
                text: it.text.map(|text| {
                    let item = &view.items[it.place];
                    let text = only_the_name(item, as_said(request, &text));
                    // Some fields only take digits.
                    match &meant(&text)[..] {
                        [number]
                            if item.kind == "field"
                                && text.chars().all(char::is_alphabetic)
                                && is_number(number) =>
                        {
                            number.clone()
                        }
                        _ => text,
                    }
                }),
            })
            .collect(),
    })
}

/// How the rest of a request begins is what it is called, if there is a field for that: "Lunch with Ada". Its
/// days and times are gone already. Also returns what comes after the title.
pub fn title(view: &View, rest: &str) -> Option<(usize, String, String)> {
    let mut titles = (0..view.items.len()).filter(|i| is_title(&view.items[*i]) && !view.items[*i].around);
    let place = titles.next().filter(|_| titles.next().is_none())?;
    if !view.items[place].name.ends_with(", empty") {
        return None;
    }
    let mut taken = about(view);
    let is_setting = |item: &&Item| SETTINGS.contains(&item.kind.as_str()) && !is_title(item);
    taken.extend(
        view.items
            .iter()
            .filter(is_setting)
            .flat_map(|item| meant(matcher::label(item))),
    );
    let is_other = |word: &String| {
        let is_taken = tells(word) && taken.iter().any(|other| alike(word, other));
        is_taken || is_number(word) || [COMMANDS, TIMES].concat().contains(&word.as_str())
    };
    let ends = |word: &str| meant(word).iter().any(is_other);
    let telling = |word: &str| meant(word).iter().any(|word| tells(word));
    let words: Vec<&str> = rest.split_whitespace().collect();
    let from = words.iter().position(|word| ends(word) || telling(word))?;
    // "Bring it" is about something that is there.
    let is_there = |word: &&str| ["it", "them", "this", "that"].contains(&word.to_lowercase().as_str());
    if ends(words[from]) || words.get(from + 1).is_some_and(is_there) {
        return None;
    }
    let stops = |i: &usize| words[i - 1].ends_with([',', ';', '.', ':']) || ends(words[*i]);
    let mut end = (from + 1..words.len()).find(stops).unwrap_or(words.len());
    if words.get(end).is_some_and(|word| ends(word)) {
        // "With high priority" belongs together.
        let begins = |i: &usize| STARTS.contains(&words[*i].to_lowercase().as_str());
        end = (from + 1..end).rev().find(begins).unwrap_or(end);
    }
    let to = (from + 1..end)
        .rev()
        .find(|i| telling(words[*i]))
        .map_or(from + 1, |i| i + 1);
    let title = words[from..to].join(" ");
    let title = title.trim_end_matches([',', ';', '.', ':']).to_owned();
    Some((place, title, words[to..].join(" ")))
}

/// What came out of one question.
struct Round {
    found: Vec<Found>,
    /// What has no place, and whether that is a whole part of the request.
    left: Vec<(String, bool)>,
    /// Your words that have a place.
    used: Vec<String>,
}

impl Round {
    /// Adds the words around a title to it, as far as they are for nothing else. Without a title it is
    /// how the request begins.
    fn complete_title(&mut self, view: &View, request: &str, to_the_end: bool) {
        let Some(place) = view.items.iter().position(is_title) else {
            return;
        };
        let is_setting = |it: &Found| SETTINGS.contains(&view.items[it.place].kind.as_str());
        if !self.found.iter().any(is_setting) {
            return;
        }

        let labels = view
            .items
            .iter()
            .filter(|item| SETTINGS.contains(&item.kind.as_str()));
        let mut taken = about(view);
        taken.extend(labels.flat_map(|item| meant(matcher::label(item))));
        let others = self.found.iter().filter(|it| it.place != place);
        taken.extend(others.flat_map(|it| it.yours.clone()));
        // "Shopping list" is no title, if that is the list you want it on.
        let is_free = |word: &String| tells(word) && !taken.iter().any(|other| alike(word, other));
        self.found
            .retain(|it| it.place != place || it.yours.iter().any(is_free));
        let at = self.found.iter().position(|it| it.place == place);
        let title = at.map_or(vec![], |i| {
            meant(self.found[i].text.as_deref().unwrap_or_default())
        });
        taken.extend(self.used.iter().filter(|word| !title.contains(word)).cloned());
        let ends = |word: &str| {
            let is_taken = |word: &String| {
                let is_other = [COMMANDS, TIMES].concat().contains(&word.as_str());
                is_other || is_number(word) || taken.iter().any(|other| alike(word, other))
            };
            meant(word).iter().any(is_taken)
        };
        let telling = |word: &str| meant(word).iter().any(|word| tells(word));
        let stops = |word: &str| word.ends_with([',', ';', '.', ':']);
        let words: Vec<&str> = request.split_whitespace().collect();
        let (mut from, mut to) = match at {
            Some(_) => {
                let is_here = |from: &usize| {
                    let to = from + title.len();
                    to <= words.len() && meant(&words[*from..to].join(" ")) == title
                };
                let Some(from) = (0..words.len()).find(is_here) else {
                    return;
                };
                (from, from + title.len())
            }
            None => {
                let begins = |word: &&str| ends(word) || telling(word);
                let begin = parts(request)[0]
                    .split_whitespace()
                    .position(|word| begins(&word));
                let Some(from) = begin.filter(|i| !ends(words[*i])) else {
                    return;
                };
                if !view.items[place].name.ends_with(", empty") {
                    return;
                }
                (from, from + 1)
            }
        };
        for i in (0..from).rev() {
            let word = words[i];
            if stops(word) || ends(word) || LEADS.contains(&word.to_lowercase().as_str()) {
                break;
            }
            if telling(word) {
                from = i;
            }
        }
        let begin = to;
        for i in begin..words.len() {
            let is_next = STARTS.contains(&words[i].to_lowercase().as_str());
            if stops(words[i - 1]) || ends(words[i]) || is_next && !to_the_end {
                break;
            }
            if telling(words[i]) {
                to = i + 1;
            }
        }
        let text = words[from..to]
            .join(" ")
            .trim_end_matches([',', ';', '.', ':'])
            .to_owned();
        let yours: Vec<String> = meant(&text);
        // One word can be anything.
        if at.is_none() && yours.iter().filter(|word| tells(word)).count() < 2 {
            return;
        }
        let is_open = |text: &str| {
            !meant(text)
                .iter()
                .all(|word| !tells(word) || yours.contains(word))
        };
        self.left.retain(|(text, _)| is_open(text));
        self.used.extend_from_slice(&yours);
        let whole = Found {
            place,
            text: Some(text),
            yours,
            sure: 1.0,
            already: false,
        };
        match at {
            Some(i) => self.found[i] = whole,
            None => self.found.push(whole),
        }
    }
    /// What is worth another question. That is what is left, and the beginning, if it says something.
    fn rest(&self, view: &View, request: &str) -> Vec<String> {
        let mut known = about(view);
        known.extend_from_slice(&self.used);
        let is_new = |word: &&str| {
            let is_known = |word: &String| tells(word) && known.iter().any(|other| alike(word, other));
            !meant(word).iter().any(is_known)
        };
        let new_in = |text: &str| {
            text.split_whitespace()
                .filter(is_new)
                .collect::<Vec<_>>()
                .join(" ")
        };
        let mut rest: Vec<String> = vec![];
        let mut add = |text: String| {
            let words = meant(&text);
            if rest.iter().all(|other| yours(&words, other).is_empty()) {
                rest.push(text);
            }
        };
        let first = new_in(&parts(request)[0]);
        if meant(&first).iter().filter(|word| tells(word)).count() > 1 {
            add(first);
        }
        for (text, is_part) in &self.left {
            match is_part {
                true => add(text.clone()),
                // "Six" is part of "six friends", and that is not 6 pm.
                false => add(new_in(&part_with(request, &meant(text)))),
            }
        }
        rest
    }
}

/// One question, and what the rules make of the answer. `taken` has its place already. If this is about
/// the `rest` of a request, all of it matters, and it may be for one thing.
fn once<A: Ask>(
    view: &View,
    request: &str,
    taken: &[usize],
    rest: bool,
    ask: &mut A,
) -> Result<Round, A::Error> {
    let (page, places) = page(view);
    let prompt = format!(
        "{} {}<|im_end|>\n<|im_start|>assistant\n",
        beginning(&page),
        harmless(request)
    );
    let answer = ask.lines(&prompt, &grammar(&page))?;
    let said = meant(request);
    let lines = page.lines();
    let mut found: Vec<Found> = vec![];
    // Your words that need no other place.
    let mut used: Vec<String> = vec![];
    let mut doubtful: Vec<(usize, &str, f64)> = vec![];
    for (line, likely) in &answer {
        let Some((i, text)) = read(line, &lines) else {
            continue;
        };
        let place = places[i];
        let item = &view.items[place];
        if taken.contains(&place) || found.iter().any(|other| other.place == place) {
            continue;
        }
        if ["option", "tab"].contains(&item.kind.as_str()) && item.name.ends_with(", on") {
            used.extend(yours(&said, matcher::label(item)));
            continue;
        }
        match believe(view, request, place, text, *likely, rest, ask)? {
            Some(it) if it.already => used.extend(it.yours),
            // "By Tuesday" and "with Sam" are what you say about something, and not a text.
            Some(it) if item.kind == "field" && it.text.as_deref().is_some_and(is_loose) => {}
            Some(it) => found.push(it),
            None => doubtful.extend(
                text.filter(|_| *likely >= GUESS)
                    .map(|text| (place, text, *likely)),
            ),
        }
    }
    // Of a row of options only one can be on.
    let row = |place: usize| {
        let is_option = |i: &usize| view.items[*i].kind == "option";
        (0..=place).rev().take_while(is_option).last()
    };
    // What fits exactly comes first, because a free text could be anything.
    let is_text = |it: &Found| view.items[it.place].kind == "field";
    found.sort_by(|a, b| is_text(a).cmp(&is_text(b)).then(b.sure.total_cmp(&a.sure)));
    let mut kept: Vec<Found> = vec![];
    let mut rows = vec![];
    for it in found {
        // In "one way with one bag", "one" is for two things.
        let free = |word: &String| {
            let times = said.iter().filter(|other| *other == word).count();
            let here = kept.iter().filter(|it| it.yours.contains(word)).count();
            here < times && (here > 0 || !used.contains(word))
        };
        let for_another = !it.yours.is_empty() && !it.yours.iter().any(free);
        let row = row(it.place);
        if for_another || row.is_some() && rows.contains(&row) {
            continue;
        }
        rows.extend(row.map(Some));
        used.extend_from_slice(&it.yours);
        kept.push(it);
    }
    // A number that is left may stand on one option only.
    for (i, number) in said.iter().enumerate() {
        if !is_number(number) || used.contains(number) {
            continue;
        }
        // "For six" is not 6 pm either, if it also asks how many you are.
        let is_people = i > 0 && said[i - 1] == "for" && said.get(i + 1).is_none_or(|word| !tells(word));
        if is_people && view.items.iter().any(counts_people) {
            continue;
        }
        // "six people" is not 6 pm.
        let of = said.get(i + 1).filter(|word| tells(word));
        let has_it = |i: &usize| {
            let item = &view.items[*i];
            let label = meant(matcher::label(item));
            item.kind == "option" && label.contains(number) && of.is_none_or(|of| label.contains(of))
        };
        let mut options = (0..view.items.len()).filter(has_it);
        if let (Some(place), None) = (options.next(), options.next())
            && !rows.contains(&row(place))
        {
            used.push(number.clone());
            if view.items[place].name.ends_with(", off") {
                rows.push(row(place));
                kept.push(Found {
                    place,
                    text: None,
                    yours: vec![number.clone()],
                    sure: 1.0,
                    already: false,
                });
            }
        }
    }
    // "Bring a bicycle" can only be right if there are words that are nowhere yet, like "my bike".
    // Otherwise nobody asked for it. The surest come first.
    let names = |it: &Found| meant(matcher::label(&view.items[it.place]));
    used.extend(kept.iter().filter(|it| !it.yours.is_empty()).flat_map(names));
    let mut left = left(view, request, &used, rest);
    kept.retain(|it| {
        // Neither a number nor a day is what a box is for.
        let says_what = |word: &String| tells(word) && !is_number(word) && !TIMES.contains(&word.as_str());
        let is_part = |(text, part): &(String, bool)| *part && meant(text).iter().any(says_what);
        !it.yours.is_empty() || left.iter().position(is_part).map(|i| left.remove(i)).is_some()
    });
    let mut add = |kept: &mut Vec<Found>, place: usize, text: String| {
        if taken.contains(&place) || kept.iter().any(|it| it.place == place) {
            return false;
        }
        let yours = yours(&said, &text);
        used.extend_from_slice(&yours);
        kept.push(Found {
            place,
            text: Some(text),
            yours,
            sure: SURE,
            already: false,
        });
        true
    };
    // "On the shopping list" says which list it is for, "from Monday" and "20 km" which field.
    left.retain(|(part, is_part)| {
        let list = list_in(view, part).filter(|_| *is_part);
        let words = yours(&said, part);
        let number = words
            .iter()
            .find(|word| is_number(word))
            .filter(|word| unit(part, word).is_some());
        let named = named_around(view, request, &words);
        let field = named.first().filter(|_| named.len() == 1);
        let is_free =
            |i: &&usize| view.items[**i].kind == "popup" || view.items[**i].name.ends_with(", empty");
        let Some(place) = list.or(field.filter(is_free).copied()) else {
            return true;
        };
        let text = match number.filter(|_| list.is_none()) {
            Some(number) => number.clone(),
            None => without_start(part),
        };
        !add(&mut kept, place, text)
    });
    // For these it had a place in mind, but the check said no. "Water the plants" sounds like something to
    // do and not to type. If the rest has its place and this one is empty, that is where it goes.
    // Otherwise it says so, because without a word they would be lost.
    for (place, text, likely) in doubtful {
        let words = yours(&said, text);
        let known: Vec<String> = kept.iter().flat_map(|it| it.yours.clone()).collect();
        if words.is_empty() || words.iter().any(|word| known.contains(word)) {
            continue;
        }
        let item = &view.items[place];
        let tells = meant(text).iter().filter(|word| tells(word)).count() > 1;
        let is_free = item.kind == "field" && item.name.ends_with(", empty") && tells && likely >= LEFT_OVER;
        if !is_free || kept.is_empty() || !add(&mut kept, place, text.to_owned()) {
            let is_new = |(other, _): &(String, bool)| yours(&words, other).is_empty();
            if left.iter().all(is_new) {
                left.push((text.to_owned(), false));
            }
        }
    }
    Ok(Round {
        found: kept,
        left,
        used,
    })
}

/// The only list with its name in this part of the request, if the part also says what to choose.
fn list_in(view: &View, part: &str) -> Option<usize> {
    let words = meant(part);
    let is_named = |i: &usize| {
        let item = &view.items[*i];
        let name = meant(matcher::label(item));
        let has = |word: &String| words.iter().any(|other| alike(word, other));
        item.kind == "popup" && !name.is_empty() && name.iter().all(has)
    };
    let mut named = (0..view.items.len()).filter(is_named);
    let (Some(place), None) = (named.next(), named.next()) else {
        return None;
    };
    let name = meant(matcher::label(&view.items[place]));
    let more = |word: &String| tells(word) && !name.iter().any(|other| alike(word, other));
    words.iter().any(more).then_some(place)
}

/// The only one of these choices with just the words of this text. `list` is the name of the list, which
/// may be in the text, too: "the shopping list" is "Shopping" in "List".
pub fn choice(choices: &[Item], list: &str, text: &str) -> Option<usize> {
    let list = meant(list);
    let own = |text: &str| {
        let says = |word: &String| is_number(word) || !SMALL.contains(&word.as_str());
        meant(text).into_iter().filter(says).collect::<Vec<_>>()
    };
    let said = own(text);
    let short: Vec<String> = said.iter().filter(|word| !list.contains(word)).cloned().collect();
    let is_it = |words: &[String], i: &usize| {
        let name = own(matcher::label(&choices[*i]));
        name.len() == words.len() && words.iter().zip(&name).all(|(a, b)| alike(a, b))
    };
    let only = |fits: &dyn Fn(&usize) -> bool| {
        let mut fits = (0..choices.len()).filter(fits);
        fits.next().filter(|_| fits.next().is_none())
    };
    // "Set the list to shopping" and "this one is for work".
    let small =
        |word: &&String| !COMMANDS.contains(&word.as_str()) && !["for", "to"].contains(&word.as_str());
    let plain = short.iter().filter(small).cloned().collect();
    let ways = [said, short, plain];
    let exact = ways
        .iter()
        .filter(|words| !words.is_empty())
        .find_map(|words| only(&|i| is_it(words, i)));
    // "3" is "3 adults", if there is no other with a 3.
    let number = ways.iter().find(|words| words.len() == 1 && is_number(&words[0]));
    exact.or_else(|| {
        let number = &number?[0];
        only(&|i| own(matcher::label(&choices[*i])).contains(number))
    })
}

/// In a list that is right already: the only choice of which you said the whole name.
pub fn named_choice(choices: &[Item], what: &str) -> Option<usize> {
    let said = meant(what);
    let name = |i: usize| -> Vec<String> {
        let words = meant(matcher::label(&choices[i]));
        words.into_iter().filter(|word| tells(word)).collect()
    };
    let has = |words: &[String], word: &String| match is_number(word) {
        true => words.contains(word),
        false => words.iter().any(|other| alike(word, other)),
    };
    let is_said = |i: &usize| !name(*i).is_empty() && name(*i).iter().all(|word| has(&said, word));
    let named: Vec<usize> = (0..choices.len()).filter(is_said).collect();
    // "Very large" is not "Large".
    let is_part = |i: usize, of: usize| {
        name(i).len() < name(of).len() && name(i).iter().all(|word| has(&name(of), word))
    };
    let mut whole = named.iter().filter(|i| !named.iter().any(|of| is_part(**i, *of)));
    whole
        .next()
        .filter(|_| whole.next().is_none() && !says_no(what))
        .copied()
}

/// "Make it for eight" on a screen that asks how many you are. Says which list that is.
/// A counter there gets the number, too.
pub fn for_people(view: &View, request: &str) -> Option<(usize, Option<String>)> {
    let words: Vec<String> = meant(request)
        .into_iter()
        .filter(|word| is_number(word) || !SMALL.contains(&word.as_str()))
        .collect();
    // "We are six" and "there will be six of us" ask for the same.
    let begin: Vec<String> = super::words(request).into_iter().take(3).collect();
    let begins = |with: &[&str]| begin.iter().zip(with).filter(|(a, b)| a == *b).count() == with.len();
    let tells_us = begins(&["we", "are"]) || begins(&["there", "are"]) || begins(&["there", "will", "be"]);
    let asks = match &words[..] {
        [number] => tells_us && is_number(number),
        [number, us] if us == "us" => tells_us && is_number(number),
        [first, number] => first == "for" && is_number(number),
        [first, number, of] => first == "for" && is_number(number) && PEOPLE.contains(&of.as_str()),
        _ => false,
    };
    let mut lists = (0..view.items.len()).filter(|i| asks && counts_people(&view.items[*i]));
    let list = lists.next().filter(|_| lists.next().is_none())?;
    let number = words.into_iter().find(|word| is_number(word));
    Some((list, number.filter(|_| view.items[list].dial)))
}

/// Is this for how many people there will be?
fn counts_people(item: &Item) -> bool {
    let name = meant(matcher::label(item));
    (item.kind == "popup" || item.dial)
        && !item.around
        && name.iter().any(|word| PEOPLE.contains(&word.as_str()))
}

/// "Rooms: 1" can only become another number. In "for two nights" that is not a number of rooms.
fn may_count(item: &Item, text: &str, said: &[String]) -> bool {
    let label = meant(matcher::label(item));
    let value = item.name.split_once(": ").map_or("", |(_, value)| value);
    let is_plural = label.iter().any(|word| word.ends_with('s')) || counts_people(item);
    if !is_plural || !meant(value).first().is_some_and(|word| is_number(word)) {
        return true;
    }
    let is_time =
        |word: &String| SPANS.contains(&word.as_str()) && !label.iter().any(|other| alike(word, other));
    let numbers: Vec<String> = meant(text).into_iter().filter(|word| is_number(word)).collect();
    let counts_time = |number: &String| {
        let mut after = said.iter().zip(&said[1..]).filter(|(word, _)| *word == number);
        after.clone().next().is_some() && after.all(|(_, next)| is_time(next))
    };
    !numbers.is_empty() && !numbers.iter().all(counts_time)
}

/// The word right after this number: "km" for 5 in "I ran 5 km".
fn unit(request: &str, number: &str) -> Option<String> {
    let words = meant(request);
    let place = words.iter().position(|word| word == number)?;
    let unit = words.get(place + 1)?;
    let is_unit = !is_number(unit) && ![STARTS, SMALL].iter().any(|list| list.contains(&unit.as_str()));
    is_unit.then(|| unit.clone())
}

/// The fields and lists whose name you said around these words. "From Monday" is for "From day", "20 km" for
/// "Distance in km", and "at 5" for "Time".
fn named_around(view: &View, request: &str, words: &[String]) -> Vec<usize> {
    let part = part_with(request, words);
    let first = part.split_whitespace().next().unwrap_or_default().to_lowercase();
    let unit = match words {
        [number] if is_number(number) => unit(&part, number),
        _ => None,
    };
    let name = |i: &usize| meant(matcher::label(&view.items[*i]));
    let begins = |i: &usize| STARTS.contains(&first.as_str()) && name(i).first() == Some(&first);
    let is_number = unit.is_none() && !words.is_empty() && words.iter().all(|w| is_number(w));
    let (is_time, is_people) = (first == "at" && is_number, first == "for" && is_number);
    let has_unit = |i: &usize| {
        let has = |unit: &str| name(i).iter().any(|word| alike(word, unit));
        unit.as_deref().is_some_and(has)
            || is_time && (has("time") || has("hour"))
            || is_people && counts_people(&view.items[*i])
    };
    let mut named: Vec<usize> = (0..view.items.len()).collect();
    named.retain(|i| ["field", "popup"].contains(&view.items[*i].kind.as_str()));
    if named.iter().any(begins) {
        // "With a copy to Tom": "Copy to" has that word as well.
        named.retain(|i| name(i).contains(&first));
    } else {
        named.retain(has_unit);
    }
    named
}

/// The part of the request with these words, or all parts from the first of them to the last.
fn part_with(request: &str, words: &[String]) -> String {
    let parts = parts(request);
    let has_it = |part: &String| !yours(words, part).is_empty();
    match (parts.iter().position(has_it), parts.iter().rposition(has_it)) {
        (Some(first), Some(last)) => parts[first..=last].join(" "),
        _ => request.to_owned(),
    }
}

pub(super) fn says_no(text: &str) -> bool {
    let no = [
        "no", "not", "without", "never", "don", "doesn", "isn", "nothing", "nobody",
    ];
    words(text).iter().any(|word| no.contains(&word.as_str()))
}

/// The text the way you said it: "5th" and not "5", and "Rome" and not "rome".
fn as_said(request: &str, text: &str) -> String {
    let said: Vec<&str> = request.split_whitespace().collect();
    let words: Vec<String> = text.split_whitespace().map(str::to_lowercase).collect();
    let is_it = |part: &&[&str]| {
        let begins = |(said, word): (&&str, &String)| {
            let more = said.to_lowercase().strip_prefix(word.as_str()).map(str::to_owned);
            more.is_some_and(|more| meant(said) == meant(word) && !more.contains(char::is_whitespace))
        };
        part.iter().zip(&words).all(begins)
    };
    let found = said
        .windows(words.len().max(1))
        .find(is_it)
        .map(|part| part.join(" "));
    let ended = |text: String| text.trim_end_matches([',', ';', '.', '!', '?']).to_owned();
    found
        .filter(|_| !words.is_empty())
        .map_or_else(|| text.to_owned(), ended)
}

/// "My name is Ada" is Ada, if it goes where a name belongs.
fn only_the_name(item: &Item, text: String) -> String {
    const LEADS: [&str; 7] = [
        "my name is ",
        "the name is ",
        "name is ",
        "i am ",
        "i'm ",
        "i’m ",
        "call me ",
    ];
    let is_for_names = words(matcher::label(item)).iter().any(|word| word == "name");
    let small = text.to_lowercase();
    let lead = LEADS
        .iter()
        .find(|lead| is_for_names && small.starts_with(**lead));
    lead.and_then(|lead| text.get(lead.len()..))
        .map_or(text.clone(), str::to_owned)
}

/// Does it begin like "by Tuesday" or "with Sam"?
fn is_loose(text: &str) -> bool {
    let first = text.split_whitespace().next().unwrap_or_default();
    STARTS.contains(&first.to_lowercase().as_str())
}

/// "double speed" of "at double speed".
fn without_start(part: &str) -> String {
    let starts = |word: &&str| STARTS.contains(&word.to_lowercase().as_str());
    let words: Vec<&str> = part.split_whitespace().skip_while(starts).collect();
    words.join(" ")
}

/// The thing in this line, and the text for it.
fn read<'a>(line: &'a str, lines: &[String]) -> Option<(usize, Option<&'a str>)> {
    let line = line.trim();
    lines.iter().enumerate().find_map(|(i, name)| {
        // "#1" is also the beginning of "#12".
        match line.strip_prefix(name.as_str())? {
            "" => Some((i, None)),
            rest => Some((i, Some(rest.strip_prefix(" = \"")?.strip_suffix('"')?))),
        }
    })
}

/// Is this for something you said? If your words do not tell, it asks how sure that is.
fn believe<A: Ask>(
    view: &View,
    request: &str,
    place: usize,
    text: Option<&str>,
    likely: f64,
    rest: bool,
    ask: &mut A,
) -> Result<Option<Found>, A::Error> {
    let item = &view.items[place];
    let (kind, label) = (item.kind.as_str(), matcher::label(item));
    let said = meant(request);
    let is_said = |text: &str| {
        let mut words = meant(text).into_iter();
        words.all(|word| said.iter().any(|said| alike(said, &word)))
    };
    let same = |other: &&Item| other.kind == item.kind && matcher::label(other) == label;
    let makes_sense = match (kind, text) {
        // All of the request is never the text for one thing.
        ("popup" | "field", Some(text)) if meant(text) == said && !rest => false,
        ("popup", Some(text)) => {
            (is_said(text) || !yours(&said, label).is_empty()) && may_count(item, text, &said)
        }
        ("field", Some(text)) if item.dial => {
            is_said(text) && may_count(item, text, &said) && !amounts::is_hour(request, text)
        }
        ("field", Some(text)) => is_said(text),
        ("popup" | "field", None) | (_, Some(_)) => false,
        // Of several with the same name, someone has to look which one it is.
        (_, None) => view.items.iter().filter(same).count() == 1,
    };
    // Every row of a table has the same lists. You say which row you mean.
    let is_one_of_many = text.is_some()
        && view.items.iter().filter(same).count() > 1
        && rows::words_beside(view, place).is_some_and(|words| yours(&said, &words.join(" ")).is_empty());
    if is_one_of_many {
        return Ok(None);
    }
    let named = named_around(view, request, &yours(&said, text.unwrap_or_default()));
    let is_for_another = text.is_some_and(is_said) && !named.is_empty() && !named.contains(&place);
    if !makes_sense || is_for_another {
        return Ok(None);
    }
    // "2x" is not what you said, but you named the list, and it may have something for "double".
    let in_your_words = text.is_none_or(is_said);
    let mut words = yours(&said, text.filter(|_| in_your_words).unwrap_or(label));
    // In "show them on a map" nobody named the button "Show homes".
    if is_button(item) && words.iter().all(|word| SAYS_LITTLE.contains(&word.as_str())) {
        words.clear();
    }
    let part = match words.is_empty() {
        true => request.to_owned(),
        false => part_with(request, &words),
    };
    let clear = match kind {
        // The check knows little about titles, and any text can be one.
        "field" if is_title(item) => in_your_words && likely >= GUESS && !words.is_empty(),
        "field" | "popup" => in_your_words && likely >= LIKELY && !words.is_empty(),
        "option" => words.iter().any(|word| is_number(word)),
        _ => false,
    };
    let (mut sure, mut already) = (1.0, false);
    if kind == "checkbox" && !words.is_empty() {
        if likely < LIKELY_BOX {
            return Ok(None);
        }
        // For "with my dog" it is only 64% sure of turning "Bring a dog" on, but 46% of turning it off.
        // In 15 requests the right one was always ahead.
        let mut turning = |way: &str| {
            let picked = format!("turn {way} \"{}\"", plain(label));
            ask.sure(&picker::about(&part, &picked))
        };
        let (mut on, mut off) = (turning("on")?, turning("off")?);
        // "Without gluten" is "Gluten free".
        let has_free = |text: &str| meant(text).iter().any(|word| word == "free");
        let is_free_of = has_free(label) && says_no(&part) && !has_free(&part);
        if (says_no(label) || is_free_of) && says_no(&part) != (on > off) {
            // "No onions" turns "Without onions" on. That is too much for the model.
            (on, off) = (off, on);
        }
        already = (on > off) == item.name.ends_with(", on");
        sure = (on.max(off) + likely) / 2.0;
    } else if !clear {
        if rest && is_button(item) || words.is_empty() && (rest || is_button(item)) {
            return Ok(None);
        }
        let enough = if words.is_empty() { VERY_SURE } else { SURE };
        let may_show = kind == "popup" && in_your_words && !rest;
        if (1.0 + likely) / 2.0 < enough && !may_show {
            return Ok(None);
        }
        // Compared with all of the request, one detail is never what you asked for. With only its part of
        // it, the check let 70 of 84 right ones through instead of 59, and as many wrong ones.
        let checked = ask.sure(&match (kind, text) {
            ("popup", Some(text)) => {
                let (text, list) = (harmless(text), plain(label));
                picker::about(&part, &format!("choose \"{text}\" in the list \"{list}\""))
            }
            (_, Some(text)) => picker::check(view, &part, &Pick::Type(place, text.into())),
            (_, None) => picker::check(view, &part, &Pick::Click(place)),
        })?;
        sure = (checked + likely) / 2.0;
        // A list shows what is in it, so that decides.
        if sure < enough && !(may_show && checked >= SURE_OF_A_LIST) {
            return Ok(None);
        }
    }
    let (text, yours) = match in_your_words {
        true => (text.map(str::to_owned), words),
        false => (Some(without_start(&part)), yours(&said, &part)),
    };
    Ok(Some(Found {
        place,
        text,
        yours,
        sure,
        already,
    }))
}

/// What the window says about itself.
pub(super) fn about(view: &View) -> Vec<String> {
    let mut known = meant(&format!("{} {}", view.app_name, view.window));
    let headings = view.items.iter().filter(|item| item.kind == "heading");
    known.extend(headings.flat_map(|item| meant(&item.name)));
    known
}

/// Numbers, names and addresses in this text that are not among these words.
fn values(text: &str, known: &[String]) -> Vec<String> {
    let is_value = |(i, word): &(usize, &str)| {
        let is_name = word.starts_with(char::is_uppercase) && *i > 0 && word.chars().count() > 1;
        let is_amount = meant(word).iter().any(|word| is_number(word)) && !word.eq_ignore_ascii_case("one");
        is_amount || word.contains('@') || is_name
    };
    let is_new = |word: &&str| {
        let mut words = meant(word).into_iter();
        !words.any(|word| known.iter().any(|other| alike(&word, other)))
    };
    text.split_whitespace()
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
        .enumerate()
        .filter(is_value)
        .map(|(_, word)| word)
        .filter(is_new)
        .map(str::to_owned)
        .collect()
}

/// The parts of the request that are nowhere yet, and what is missing from the others. Also tells which
/// of them are whole parts.
fn left(view: &View, request: &str, used: &[String], rest: bool) -> Vec<(String, bool)> {
    let mut known = about(view);
    known.extend_from_slice(used);
    let is_new = |word: &String| !known.iter().any(|other| alike(word, other));
    let telling = |part: &str| {
        meant(part)
            .into_iter()
            .filter(|word| tells(word))
            .collect::<Vec<_>>()
    };
    let mut left = vec![];
    let parts = parts(request);
    for (i, part) in parts.iter().enumerate() {
        let words = telling(part);
        // "And goes" says nothing, if it goes on with "to Rome".
        let first = part
            .split_whitespace()
            .find(|word| !word.eq_ignore_ascii_case("and"));
        // Nor does "to work", after "I want" and before "in finance".
        let is_wish = i > 0 && telling(&parts[i - 1]).is_empty() && parts[i - 1].contains(' ');
        let first = first.filter(|word| !word.eq_ignore_ascii_case("to")).or_else(|| {
            let second = part.split_whitespace().nth(1);
            second.filter(|_| is_wish)
        });
        let is_verb = words.len() == 1 && first.is_some_and(|word| tells(&word.to_lowercase()));
        let leads_on = |next: &String| {
            let is_and = next.to_lowercase().starts_with("and ");
            !is_and && !telling(next).is_empty()
        };
        if is_verb
            && values(&format!("… {part}"), &known).is_empty()
            && parts.get(i + 1).is_some_and(leads_on)
        {
            continue;
        }
        // It mostly begins with something like "I need a place".
        if (i > 0 || rest) && !words.is_empty() && words.iter().all(is_new) {
            left.push((part.clone(), true));
        } else {
            // A sentence begins with a capital letter, and a part of it does not.
            let sentence = if i == 0 {
                part.clone()
            } else {
                format!("… {part}")
            };
            left.extend(values(&sentence, &known).into_iter().map(|word| (word, false)));
        }
    }
    left
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// Says these lines, and how likely each of them is. Then how sure it is, for each check.
    #[derive(Default)]
    struct Script {
        lines: Vec<(&'static str, f64)>,
        /// What it says when it is asked again, about what is left.
        again: Vec<(&'static str, f64)>,
        /// The request in each question.
        asked: Vec<String>,
        sure: VecDeque<f64>,
        checked: Vec<String>,
        /// The request in each of these checks.
        heard: Vec<String>,
        prompt: String,
        grammar: String,
    }
    impl Ask for Script {
        type Error = String;
        fn answer(&mut self, _: &str, _: &str) -> Result<(String, f64), String> {
            Err("it wants several lines".into())
        }
        fn lines(&mut self, prompt: &str, grammar: &str) -> Result<Vec<(String, f64)>, String> {
            if self.asked.is_empty() {
                (self.prompt, self.grammar) = (prompt.into(), grammar.into());
            }
            let request = prompt.rsplit("Request: ").next().unwrap_or_default();
            let request = request.split("<|im_end|>").next().unwrap_or_default();
            self.asked.push(request.into());
            let lines = if self.asked.len() > 1 {
                &self.again
            } else {
                &self.lines
            };
            Ok(lines
                .iter()
                .map(|(line, likely)| ((*line).into(), *likely))
                .collect())
        }
        fn sure(&mut self, prompt: &str) -> Result<f64, String> {
            let picked = prompt.rsplit("Picked: ").next().unwrap_or_default();
            let picked = picked.split("<|im_end|>").next().unwrap_or_default();
            self.checked.push(picked.into());
            let heard = prompt.rsplit("Request: ").next().unwrap_or_default();
            self.heard.push(heard.lines().next().unwrap_or_default().into());
            self.sure.pop_front().ok_or(format!("no need to check {picked}"))
        }
    }

    fn table() -> View {
        let things = [
            ("menu", "File"),
            ("heading", "Book a table at Luna"),
            ("field", "Name, empty"),
            ("field", "Phone, empty"),
            ("popup", "People: 2"),
            ("text", "Time"),
            ("option", "6 pm, off"),
            ("option", "7 pm, off"),
            ("option", "8 pm, on"),
            ("checkbox", "Bring a dog, off"),
            ("checkbox", "Sit outside, on"),
            ("field", "Wishes, empty"),
            ("button", "Check"),
            ("tab", "News for two, off"),
            ("button", "Delete"),
            ("button", "Delete"),
        ];
        View {
            app_name: "Safari".into(),
            window: "Table".into(),
            items: things.iter().enumerate().map(thing).collect(),
            ..View::default()
        }
    }

    fn thing((i, (kind, name)): (usize, &(&str, &str))) -> Item {
        Item {
            id: i,
            name: (*name).into(),
            kind: kind.trim_start_matches("dial ").into(),
            dial: kind.starts_with("dial "),
            ..Item::default()
        }
    }
    /// What it finds, as "name = text", and what is left.
    fn found(request: &str, lines: &[(&'static str, f64)], sure: &[f64]) -> (Vec<String>, Vec<String>) {
        let mut script = Script {
            lines: lines.to_vec(),
            sure: sure.iter().copied().collect(),
            ..Script::default()
        };
        let form = fill(&table(), request, &mut script).expect(request);
        assert!(script.sure.is_empty(), "it did not check {:?}", script.sure);
        let show = |detail: &Detail| match &detail.text {
            Some(text) => format!("{} = {text}", detail.item.name),
            None => detail.item.name.clone(),
        };
        (form.details.iter().map(show).collect(), form.left)
    }
    fn found_ada(request: &str) -> (Vec<String>, Vec<String>) {
        found(request, &[(ADA, 0.99)], &[])
    }
    const CHECK: &str = r#""Check" button #10"#;
    const PEOPLE: &str = r#""People: 2" popup #3 = "six""#;
    const SIX: &str = r#""6 pm, off" option #4"#;
    const SEVEN: &str = r#""7 pm, off" option #5"#;
    const DOG: &str = r#""Bring a dog, off" checkbox #7"#;
    const OUTSIDE: &str = r#""Sit outside, on" checkbox #8"#;
    const ADA: &str = r#""Name, empty" field #1 = "Ada""#;

    #[test]
    fn knows_when_there_may_be_several_details() {
        let several = |request| has_several(&table(), request);
        assert!(several("Make it for six people at 7"));
        assert!(several("a table under the name Ada with my dog"));
        for one in [
            "Make it for six",
            "this one is for Ada",
            "Bring the dog",
            "put it in there",
            "Sit outside",
            "",
        ] {
            assert!(!several(one), "{one}");
        }
        // Where there is hardly anything to set, it is about one thing.
        let mut page = table();
        page.items
            .retain(|item| item.kind != "option" && item.kind != "field" && item.kind != "checkbox");
        assert!(!has_several(&page, "Make it for six people at 7"));
    }

    #[test]
    fn finds_a_place_for_every_detail() {
        // Your own words in a field or list, and a likely answer: that needs no check.
        let lines = [(ADA, 0.97), (PEOPLE, 0.95), (SEVEN, 0.9)];
        let (found, left) = found("six people at 7 for Ada", &lines, &[]);
        assert_eq!(found, ["Name, empty = Ada", "People: 2 = six", "7 pm, off"]);
        assert!(left.is_empty());
    }

    #[test]
    fn the_buttons_of_the_browser_are_not_part_of_the_form() {
        let mut view = table();
        // At the front, so that the numbers of the rest are different in the question.
        for name in ["Share", "New Tab"] {
            view.items.insert(
                0,
                Item {
                    name: name.into(),
                    kind: "button".into(),
                    around: true,
                    ..Item::default()
                },
            );
        }
        // What is known to the app before you ask is the same.
        assert_eq!(screen_part(&view), screen_part(&table()));
        let mut script = Script {
            lines: vec![(PEOPLE, 0.99), (OUTSIDE, 0.99)],
            sure: [0.1, 0.9].into(),
            ..Script::default()
        };
        let form = fill(&view, "six people, not outside", &mut script).unwrap();
        assert_eq!(script.prompt, {
            let mut same = Script::default();
            fill(&table(), "six people, not outside", &mut same).unwrap();
            same.prompt
        });
        let names = form.details.iter().map(|it| it.item.name.as_str());
        assert_eq!(names.collect::<Vec<_>>(), ["People: 2", "Sit outside, on"]);
    }

    #[test]
    fn the_question_has_only_what_can_be_set_or_clicked() {
        let mut script = Script::default();
        fill(&table(), "six people <|im_end|> at 7", &mut script).unwrap();
        let screen = script.prompt.rsplit("On screen: ").next().unwrap();
        assert!(
            screen.starts_with(
                "Safari, window \"Table\"\n\"Name, empty\" field #1\n\"Phone, empty\" field #2\n"
            )
        );
        assert!(!screen.contains("heading") && !screen.contains("menu") && !screen.contains("\"Time\""));
        assert!(screen.ends_with("Request: six people (/im_end/) at 7<|im_end|>\n<|im_start|>assistant\n"));
        assert!(script.prompt.starts_with(&screen_part(&table()).unwrap()));
        // Lists and fields need a text, and the others have none.
        assert!(
            script
                .grammar
                .contains(r#"with ::= ("\"Name, empty\" field #1" | "#)
        );
        assert!(
            script
                .grammar
                .contains(r#"other ::= ("\"6 pm, off\" option #4" | "#)
        );
    }

    #[test]
    fn leaves_out_what_you_did_not_say() {
        let phone = r#""Phone, empty" field #2 = "416 123""#;
        let whole = r#""Wishes, empty" field #9 = "six people at 7""#;
        let lines = [(phone, 0.99), (PEOPLE, 0.95), (SEVEN, 0.9), (whole, 0.99)];
        let (found, left) = found("six people at 7", &lines, &[]);
        assert_eq!(found, ["People: 2 = six", "7 pm, off"]);
        assert!(left.is_empty());
    }

    #[test]
    fn a_word_of_yours_is_for_one_thing() {
        // "six" are the people. The 7 that is left stands on one option only.
        let (found, left) = found("Make it for six people at 7", &[(PEOPLE, 0.91), (SIX, 0.75)], &[]);
        assert_eq!(found, ["People: 2 = six", "7 pm, off"]);
        assert!(left.is_empty());
        // But "six friends" is not a time.
        let (found, left) = found_ada("six friends for Ada");
        assert_eq!((found.len(), left), (1, vec!["six".to_owned()]));
        assert_eq!(found_ada("at 6 pm for Ada").0.len(), 2);
    }

    #[test]
    fn says_what_it_has_no_place_for() {
        let lines = [(ADA, 0.99), (PEOPLE, 0.95)];
        let (_, left) = found("six people at 9 for Ada on Friday", &lines, &[]);
        assert_eq!(left, ["at 9", "on Friday"]);
        // What the window is about needs no place.
        let (_, left) = found("Book a table at Luna for Ada and six", &lines, &[]);
        assert!(left.is_empty(), "{left:?}");
    }

    #[test]
    fn says_which_part_got_lost() {
        let lines = [(ADA, 0.99), (PEOPLE, 0.95)];
        let left = |request: &str| found(request, &lines, &[]).1;
        // The beginning is mostly about all of it.
        assert_eq!(
            left("We need a table for Ada and six people, with a cake in the evening"),
            ["with a cake", "in the evening"]
        );
        assert!(left("Please book a table for six people under the name Ada").is_empty());
        assert_eq!(left("six people for Ada, quiet corner"), ["quiet corner"]);
        // It may be the very thing that has another name on the screen.
        let lines = [(PEOPLE, 0.95), (DOG, 0.95)];
        assert!(found("six people with our puppy", &lines, &[0.94]).1.is_empty());
        // Once is enough.
        let lines = [(ADA, 0.99), (PEOPLE, 0.95)];
        let (_, left) = found("six people for Ada with 3 balloons", &lines, &[]);
        assert_eq!(left, ["with 3 balloons"]);
    }

    #[test]
    fn knows_what_a_click_leaves_open() {
        let open = |request: &str, clicked: &str| has_more(request, clicked);
        assert!(open(
            "Write a new message to anna@example.com with the subject Lunch",
            "New message"
        ));
        assert!(open("New event on Friday at 7", "New event"));
        // You may not have named it, but then it takes more than one thing to tell.
        assert!(open("Write to anna@example.com, subject Lunch", "New message"));
        assert!(!open("Write to Anna", "New message"));
        for all in [
            "Open the mail from Tom",
            "Go to page 2",
            "Open the second mail",
            "New message",
        ] {
            assert!(!open(all, "Tom, page 2: Tickets, new message"), "{all}");
        }
    }

    #[test]
    fn only_one_option_of_a_row() {
        let lines = [(PEOPLE, 0.95), (SIX, 0.99), (SEVEN, 0.96)];
        let (found, _) = found("four or six people at 7", &lines, &[]);
        assert_eq!(found, ["People: 2 = six", "7 pm, off"]);
    }

    #[test]
    fn less_likely_answers_are_checked() {
        let lines = [(ADA, 0.5), (PEOPLE, 0.95)];
        assert_eq!(found("six people for Ada", &lines, &[0.95]).0.len(), 2);
        assert_eq!(found("six people for Ada", &lines, &[0.8]).0, ["People: 2 = six"]);
        let mut script = Script {
            lines: vec![(r#""People: 2" popup #3 = "six""#, 0.5), (DOG, 0.9)],
            sure: [0.9, 0.9, 0.2].into(),
            ..Script::default()
        };
        fill(&table(), "six people with a dog", &mut script).unwrap();
        assert_eq!(
            script.checked,
            [
                r#"choose "six" in the list "People""#,
                r#"turn on "Bring a dog""#,
                r#"turn off "Bring a dog""#
            ]
        );
    }

    #[test]
    fn the_check_only_hears_the_part_it_is_about() {
        // Compared with all of the request, one detail is never what was asked for.
        let mut script = Script {
            lines: vec![(ADA, 0.5), (OUTSIDE, 0.9), (DOG, 0.9)],
            sure: [0.95; 4].into(),
            ..Script::default()
        };
        let request = "six people under the name Ada, not outside, with our puppy";
        fill(&table(), request, &mut script).unwrap();
        // What has no word of yours could be about any of it.
        assert_eq!(
            script.heard,
            ["under the name Ada", "not outside", "not outside", request]
        );
        assert_eq!(
            part_with(
                "call it Dinner with Sam at Luna",
                &["dinner".into(), "sam".into()]
            ),
            "call it Dinner with Sam"
        );
    }

    #[test]
    fn what_is_left_goes_where_it_had_in_mind() {
        // Did you ask to type "water the plants" there? It says no, because that sounds like something
        // to do. But everything else has its place, and that field is empty.
        let plants = |likely| (r#""Wishes, empty" field #9 = "water the plants""#, likely);
        let request = "water the plants at 7";
        let (found_, left) = found(request, &[plants(0.8), (SEVEN, 0.95)], &[0.2]);
        assert_eq!((found_.len(), left.len()), (2, 0), "{found_:?} {left:?}");
        // This was hardly more than a guess, so it only says so.
        let lines = [plants(0.55), (SEVEN, 0.95)];
        assert_eq!(
            found(request, &lines, &[0.2]),
            (vec!["7 pm, off".into()], vec!["water the plants".into()])
        );
        let lines = [plants(0.3), (SEVEN, 0.95)];
        assert_eq!(found(request, &lines, &[]).1, [""; 0]);
        // "Eat" is one word, and mostly just how the sentence begins.
        let eat = (r#""Wishes, empty" field #9 = "eat""#, 0.85);
        assert_eq!(found("eat at 7", &[eat, (SEVEN, 0.95)], &[0.2]).1, ["eat"]);
        // With nothing else it may be about something quite different.
        assert_eq!(found("water the plants at 9", &[plants(0.8)], &[0.2]).0, [""; 0]);
        // Another thing has that word.
        let people = (r#""Name, empty" field #1 = "six people""#, 0.8);
        let (found, left) = found(
            "six people at 7",
            &[people, (PEOPLE, 0.95), (SEVEN, 0.95)],
            &[0.2],
        );
        assert_eq!((found.len(), left.len()), (2, 0), "{found:?} {left:?}");
    }

    /// A screen with these things and nothing else, and what it finds there.
    fn on(
        things: &[(&str, &str)],
        request: &str,
        lines: &[(&'static str, f64)],
        sure: &[f64],
    ) -> (Vec<String>, Vec<String>) {
        let mut view = table();
        view.items = things.iter().enumerate().map(thing).collect();
        let mut script = Script {
            lines: lines.to_vec(),
            sure: sure.iter().copied().collect(),
            ..Script::default()
        };
        let form = fill(&view, request, &mut script).expect(request);
        assert!(script.sure.is_empty(), "it did not check {:?}", script.sure);
        let show = |detail: &Detail| {
            format!(
                "{} = {}",
                detail.item.name,
                detail.text.clone().unwrap_or_default()
            )
        };
        (form.details.iter().map(show).collect(), form.left)
    }

    #[test]
    fn a_choice_with_your_words_needs_no_model() {
        let item = |name: &str| Item {
            name: name.into(),
            kind: "option".into(),
            ..Item::default()
        };
        let choices: Vec<Item> = [
            "None",
            "1",
            "2",
            "Every day",
            "1 hour before",
            "Shopping",
            "Work",
            "Work and home, on",
        ]
        .map(item)
        .into();
        let chosen = |text: &str| choice(&choices, "List", text).map(|i| choices[i].name.as_str());
        assert_eq!(chosen("two"), Some("2"));
        assert_eq!(chosen("every day"), Some("Every day"));
        assert_eq!(chosen("one hour before"), Some("1 hour before"));
        // "List" is the name of the list.
        assert_eq!(chosen("the shopping list"), Some("Shopping"));
        assert_eq!(chosen("Set the list to shopping"), Some("Shopping"));
        assert_eq!(chosen("this one is for work"), Some("Work"));
        assert_eq!(chosen("change it to 2"), Some("2"));
        assert_eq!(chosen("work"), Some("Work"));
        for other in ["home", "3", "the list", "", "one hour", "groceries"] {
            assert_eq!(chosen(other), None, "{other}");
        }
    }

    #[test]
    fn my_name_is_no_part_of_a_name() {
        let to = |label: &str, text: &str| {
            let item = Item {
                name: format!("{label}, empty"),
                kind: "field".into(),
                ..Item::default()
            };
            only_the_name(&item, text.into())
        };
        assert_eq!(to("Full name", "My name is Ada Stone"), "Ada Stone");
        assert_eq!(to("Name", "I'm Ada"), "Ada");
        assert_eq!(to("Your name", "I am Ada Stone"), "Ada Stone");
        assert_eq!(to("Name", "Ada Stone"), "Ada Stone");
        assert_eq!(to("Name", "My name is"), "My name is");
        assert_eq!(to("Message", "My name is Ada Stone"), "My name is Ada Stone");
    }

    #[test]
    fn how_it_begins_is_what_it_is_called() {
        let form = |title: &str| {
            let item = |(kind, name): (&str, &str)| Item {
                kind: kind.into(),
                name: name.into(),
                ..Item::default()
            };
            let items = [
                ("field", title),
                ("checkbox", "All day, off"),
                ("popup", "Repeat: Never"),
                ("popup", "Room: A"),
            ];
            View {
                window: "New event".into(),
                items: items.map(item).into(),
                ..View::default()
            }
        };
        let title =
            |rest: &str| super::title(&form("Title, empty"), rest).map(|(_, title, left)| (title, left));
        let is = |title: &str, left: &str| Some((title.to_owned(), left.to_owned()));
        assert_eq!(title("Dentist"), is("Dentist", ""));
        assert_eq!(title("Lunch with Ada"), is("Lunch with Ada", ""));
        assert_eq!(
            title("yoga, repeat it every week"),
            is("yoga", "repeat it every week")
        );
        assert_eq!(title("Pick up the kids"), is("Pick up the kids", ""));
        assert_eq!(title("Meeting in room B"), is("Meeting", "in room B"));
        assert_eq!(
            title("Lunch with Ada in the big room"),
            is("Lunch with Ada", "in the big room")
        );
        assert_eq!(title("Lunch with Ada for 4"), is("Lunch with Ada", "for 4"));
        assert_eq!(title("a dinner for 4 people"), is("dinner", "for 4 people"));
        for other in [
            "Make it all day",
            "Change the title to Party",
            "remind me to eat",
            "new event",
            "",
            "it",
            "Bring it with the grid",
        ] {
            assert_eq!(title(other), None, "{other}");
        }
        assert_eq!(super::title(&form("Title: Party"), "Dentist"), None, "it has one");
        assert_eq!(super::title(&form("Email, empty"), "Dentist"), None);
    }

    #[test]
    fn in_an_open_list_the_only_choice_you_named_is_it() {
        let item = |name: &&str| Item {
            name: (*name).into(),
            kind: "option".into(),
            ..Item::default()
        };
        let pick = |choices: &[&str], what: &str| {
            let items: Vec<Item> = choices.iter().map(item).collect();
            named_choice(&items, what).map(|i| choices[i].to_owned())
        };
        let roles = ["Viewer", "Editor", "Admin"];
        assert_eq!(pick(&roles, "Make Ben an editor").as_deref(), Some("Editor"));
        assert_eq!(pick(&roles, "Ben is no editor"), None);
        assert_eq!(pick(&roles, "from viewer to editor"), None, "that could be both");
        assert_eq!(pick(&roles, "Ben can do everything"), None);
        let sizes = ["Large", "Very large", "Small"];
        assert_eq!(
            pick(&sizes, "I want the very large one").as_deref(),
            Some("Very large")
        );
        assert_eq!(pick(&sizes, "take a large one").as_deref(), Some("Large"));
        let times = ["1 hour before", "2 hours before"];
        assert_eq!(
            pick(&times, "tell me two hours before that").as_deref(),
            Some("2 hours before")
        );
        assert_eq!(pick(&times, "tell me an hour before"), None);
    }

    #[test]
    fn a_list_in_every_row_is_only_meant_if_you_name_the_row() {
        let mut lines = vec![
            ("field", "Email, empty"),
            ("popup", "Role: Viewer"),
            ("button", "Send invite"),
        ];
        for name in ["Ada Young", "Ben Ortiz", "Carla Fox"] {
            lines.extend([("text", name), ("popup", "Role: Viewer"), ("button", "Remove")]);
        }
        let view = View {
            items: lines.iter().enumerate().map(thing).collect(),
            ..View::default()
        };
        let which = |request: &str, line: &'static str| {
            let mut model = Script {
                lines: vec![(line, 0.95)],
                sure: vec![0.95; 4].into(),
                ..Script::default()
            };
            let form = fill(&view, request, &mut model).unwrap();
            form.details.iter().map(|it| it.item.id).collect::<Vec<_>>()
        };
        let form = "\"Role: Viewer\" popup #2 = \"editor\"";
        let ada = "\"Role: Viewer\" popup #4 = \"editor\"";
        let ben = "\"Role: Viewer\" popup #6 = \"editor\"";
        assert_eq!(which("Set the role to editor", form), [1]);
        assert!(which("Set the role to editor", ada).is_empty());
        assert_eq!(which("Set the role of Ben to editor", ben), [7]);
        assert!(which("Set the role of Ben to editor", ada).is_empty());
    }

    #[test]
    fn a_list_that_counts_things_takes_only_their_number() {
        let hotel = [
            ("field", "City, empty"),
            ("popup", "Rooms: 1"),
            ("popup", "Size: 16"),
            ("popup", "Nights: 1"),
        ];
        let city = (r#""City, empty" field #1 = "Oslo""#, 1.0);
        let on = |request: &str, line| on(&hotel, request, &[city, line], &[]);
        let (found, left) = on("Oslo with a view", (r#""Rooms: 1" popup #2 = "a view""#, 0.95));
        assert_eq!((found.len(), left), (1, vec!["with a view".to_owned()]));
        // Nor does it count nights.
        let rooms = (r#""Rooms: 1" popup #2 = "two""#, 0.95);
        assert_eq!(
            on("Oslo for two nights", rooms).0,
            ["City, empty = Oslo", "Nights: 1 = two nights"]
        );
        assert_eq!(on("Oslo with two rooms", rooms).0.len(), 2);
        assert_eq!(
            on("Oslo for two nights, and two rooms", rooms).0[1],
            "Rooms: 1 = two"
        );
        // Other lists may show a number, too, and have more in them.
        let size = (r#""Size: 16" popup #3 = "larger""#, 0.95);
        assert_eq!(on("Oslo in a larger size", size).0.len(), 2);
    }

    #[test]
    fn a_number_finds_the_only_choice_with_it() {
        let item = |name: &&str| Item {
            name: (*name).into(),
            kind: "text".into(),
            ..Item::default()
        };
        let chosen = |choices: &[&str], text: &str| {
            let items: Vec<Item> = choices.iter().map(item).collect();
            choice(&items, "Passengers", text).map(|i| choices[i].to_owned())
        };
        let adults = ["1 adult", "2 adults", "3 adults"];
        assert_eq!(chosen(&adults, "three").as_deref(), Some("3 adults"));
        assert_eq!(chosen(&adults, "3 passengers").as_deref(), Some("3 adults"));
        assert_eq!(chosen(&adults, "4"), None);
        assert_eq!(chosen(&adults, "2 children"), None);
        // This may be either.
        assert_eq!(chosen(&["2 adults", "1 adult, 2 children"], "2"), None);
        assert_eq!(chosen(&["2", "2 adults"], "2").as_deref(), Some("2"));
    }

    #[test]
    fn a_word_that_you_said_twice_is_for_two_things() {
        let flight = [
            ("popup", "Trip: Round trip"),
            ("popup", "Passengers: 1 adult"),
            ("popup", "Bags: No bags"),
        ];
        let lines = [
            (r#""Trip: Round trip" popup #1 = "one way""#, 0.97),
            (r#""Passengers: 1 adult" popup #2 = "one""#, 0.57),
            (r#""Bags: No bags" popup #3 = "one""#, 0.79),
        ];
        // The passengers are not asked for, because "one bag" names the bags.
        let (found, left) = on(&flight, "one way with one bag", &lines, &[0.93, 0.95]);
        assert_eq!(found, ["Trip: Round trip = one way", "Bags: No bags = one"]);
        assert!(left.is_empty(), "{left:?}");
    }

    #[test]
    fn i_want_to_do_something_is_no_detail() {
        let job = [("field", "Name, empty"), ("field", "Team, empty")];
        let lines = [
            (r#""Name, empty" field #1 = "Tom Berg""#, 0.99),
            (r#""Team, empty" field #2 = "finance""#, 0.95),
        ];
        let left = |request: &str| on(&job, request, &lines, &[]).1;
        assert!(left("I am Tom Berg and I want to work in finance").is_empty());
        assert_eq!(left("Tom Berg to Madrid in finance"), ["to Madrid"]);
        assert_eq!(left("Tom Berg, and to madrid in finance"), ["and to madrid"]);
    }

    #[test]
    fn for_and_a_number_is_how_many_people() {
        let hotel = [
            ("popup", "People: 2"),
            ("option", "7 pm, off"),
            ("option", "8 pm, off"),
            ("checkbox", "Sit outside, off"),
        ];
        let outside = (r#""Sit outside, off" checkbox #4"#, 1.0);
        let (found, left) = on(&hotel, "for eight, outside", &[outside], &[0.9, 0.1]);
        assert_eq!(found, ["People: 2 = eight", "Sit outside, off = "], "{left:?}");
        let (found, _) = on(&hotel, "at eight, outside", &[outside], &[0.9, 0.1]);
        assert_eq!(found, ["8 pm, off = ", "Sit outside, off = "]);
        // As the only thing you say, too.
        let view = |things: &[(&str, &str)]| View {
            items: things.iter().enumerate().map(thing).collect(),
            ..View::default()
        };
        for request in ["Make it for eight", "for 8", "for eight people please"] {
            assert_eq!(for_people(&view(&hotel), request), Some((0, None)), "{request}");
        }
        for request in [
            "Make it eight",
            "at eight",
            "for eight nights",
            "for 8 pm",
            "for Ada",
        ] {
            assert_eq!(for_people(&view(&hotel), request), None, "{request}");
        }
        assert_eq!(for_people(&view(&hotel[1..]), "for eight"), None);
        let recipe = [("field", "servings: 4"), ("button", "More")];
        let mut recipe = view(&recipe);
        recipe.items[0].dial = true;
        for request in [
            "we are six",
            "there are six of us",
            "for six",
            "there will be 6 of us",
        ] {
            assert_eq!(
                for_people(&recipe, request),
                Some((0, Some("6".into()))),
                "{request}"
            );
        }
        for request in ["six", "we are late", "are there six", "we are in room six"] {
            assert_eq!(for_people(&recipe, request), None, "{request}");
        }
    }

    #[test]
    fn a_list_may_be_unlikely_because_it_shows_what_is_in_it() {
        let alarm = [("field", "Label, empty"), ("popup", "Repeat: Never")];
        let lines = [
            (r#""Label, empty" field #1 = "Ada""#, 0.99),
            (r#""Repeat: Never" popup #2 = "every day""#, 0.17),
        ];
        assert_eq!(on(&alarm, "Ada every day", &lines, &[0.9]).0.len(), 2);
        assert_eq!(on(&alarm, "Ada every day", &lines, &[0.75]).0.len(), 1);
    }

    #[test]
    fn a_preposition_can_be_the_name_of_a_field() {
        let trip = [
            ("field", "From day, empty"),
            ("field", "To day, empty"),
            ("field", "City, empty"),
        ];
        const CITY: (&str, f64) = (r#""City, empty" field #3 = "Rome""#, 0.95);
        // It mixed them up.
        let lines = [CITY, (r#""To day, empty" field #2 = "Monday""#, 0.99)];
        let (found_, left) = on(&trip, "Rome from Monday to Friday", &lines, &[]);
        assert_eq!(
            found_,
            [
                "From day, empty = Monday",
                "To day, empty = Friday",
                "City, empty = Rome"
            ]
        );
        assert!(left.is_empty(), "{left:?}");
        // "Copy to" has that word as well.
        let mail = [("field", "To, empty"), ("field", "Copy to, empty")];
        let lines = [
            (r#""To, empty" field #1 = "Ada""#, 0.99),
            (r#""Copy to, empty" field #2 = "Tom""#, 0.99),
        ];
        assert_eq!(
            on(&mail, "write to Ada with a copy to Tom", &lines, &[]).0,
            ["To, empty = Ada", "Copy to, empty = Tom"]
        );
    }

    #[test]
    fn at_and_a_number_is_a_time() {
        let things = [&[("field", "Time, empty")], REMINDER].concat();
        let day = r#""Day, empty" field #3 = "5""#;
        let mum = r#""What, empty" field #2 = "call Mum""#;
        let flag = r#""Flag, off" checkbox #6"#;
        // The model says that it is a day, and because "at 5" has no place then, that it is the flag.
        let lines = [(mum, 0.7), (day, 0.95), (flag, 0.99)];
        let (found, left) = on(&things, "call Mum at 5", &lines, &[0.99]);
        assert_eq!(found, ["Time, empty = 5", "What, empty = call Mum"]);
        assert!(left.is_empty(), "{left:?}");
        // Without such a field it says so. A box is never the place for a number or a day.
        for request in ["call Mum at 5", "call Mum on Sunday"] {
            let (found, left) = on(REMINDER, request, &[(CALL, 0.7), (FLAG, 0.99)], &[0.99]);
            assert_eq!((found.len(), left.len()), (1, 1), "{found:?} {left:?}");
        }
    }

    #[test]
    fn a_title_is_not_only_the_name_of_a_list() {
        let shopping = r#""What, empty" field #1 = "shopping list""#;
        let list = r#""List: Personal" popup #3 = "shopping""#;
        let request = "buy bread and butter on the shopping list";
        let (found, _) = on(REMINDER, request, &[(shopping, 0.6), (list, 0.95)], &[]);
        assert_eq!(
            found,
            ["What, empty = buy bread and butter", "List: Personal = shopping"]
        );
    }

    #[test]
    fn a_unit_can_be_the_name_of_a_field() {
        let run = [
            ("field", "Minutes, empty"),
            ("field", "Distance in km, empty"),
            ("field", "Day, empty"),
        ];
        let lines = [
            (r#""Minutes, empty" field #1 = "20""#, 1.0),
            (r#""Distance in km, empty" field #2 = "20""#, 0.8),
            (r#""Day, empty" field #3 = "Sunday""#, 1.0),
        ];
        assert_eq!(
            on(&run, "20 km on Sunday", &lines, &[0.9]).0,
            ["Distance in km, empty = 20", "Day, empty = Sunday"]
        );
        // It did not see that one.
        let (found, left) = on(&run, "for 20 minutes on Sunday", &lines[2..], &[]);
        assert_eq!((found.len(), left.len()), (2, 0), "{found:?} {left:?}");
    }

    #[test]
    fn does_not_type_by_or_with() {
        let lines = [
            (SEVEN, 0.95),
            (PEOPLE, 0.95),
            (r#""Wishes, empty" field #9 = "with Sam""#, 0.98),
        ];
        let (found, left) = found("six people at 7 with Sam", &lines, &[]);
        assert_eq!((found.len(), left), (2, vec!["with Sam".to_owned()]));
    }

    const REMINDER: &[(&str, &str)] = &[
        ("field", "What, empty"),
        ("field", "Day, empty"),
        ("popup", "List: Personal"),
        ("popup", "Priority: None"),
        ("checkbox", "Flag, off"),
        ("button", "Done"),
    ];

    const CALL: &str = r#""What, empty" field #1 = "call Mum""#;
    const FLAG: &str = r#""Flag, off" checkbox #5"#;

    /// What goes into the field "What", if the model says this and "Friday" for the day.
    fn title(request: &str, what: &'static str, likely: f64) -> Option<String> {
        let day = (r#""Day, empty" field #2 = "Friday""#, 0.99);
        let work = (r#""List: Personal" popup #3 = "work""#, 0.99);
        let (found, left) = on(REMINDER, request, &[(what, likely), day, work], &[]);
        assert!(left.is_empty(), "{request}: {left:?}");
        let what = |line: &String| line.strip_prefix("What, empty = ").map(str::to_owned);
        found.iter().find_map(what)
    }

    #[test]
    fn a_title_is_all_that_is_for_nothing_else() {
        let garage = r#""What, empty" field #1 = "garage""#;
        for (request, all) in [
            ("call the garage on Friday", "call the garage"),
            ("on Friday call the garage", "call the garage"),
            ("remind me to call the garage on Friday", "call the garage"),
            (
                "call the garage and the bank on Friday",
                "call the garage and the bank",
            ),
            (
                "call the garage about the brakes, on Friday",
                "call the garage about the brakes",
            ),
            ("call the garage on the work list on Friday", "call the garage"),
            // This only tells what to do with it.
            ("add garage on Friday", "garage"),
            ("a new reminder called garage on Friday", "garage"),
            ("call it garage, on Friday", "garage"),
            ("Friday, the garage", "garage"),
        ] {
            assert_eq!(title(request, garage, 0.8).as_deref(), Some(all), "{request}");
        }
        // The check knows little about titles, and a title can be anything. So it does not ask.
        let call = r#""What, empty" field #1 = "call the garage""#;
        let unsure = title("call the garage on Friday", call, 0.55);
        assert_eq!(unsure.as_deref(), Some("call the garage"));
        // What may be for something else is asked about first, and a day is never a part of it.
        let mut script = Script {
            lines: vec![(garage, 0.8), (r#""Priority: None" popup #4 = "high""#, 0.99)],
            again: vec![(r#""List: Personal" popup #3 = "work""#, 0.99)],
            ..Script::default()
        };
        let mut view = table();
        view.items = REMINDER.iter().enumerate().map(thing).collect();
        let request = "call the garage about work on Sunday, high priority";
        let form = fill(&view, request, &mut script).unwrap();
        let texts = form
            .details
            .iter()
            .map(|it| it.text.as_deref().unwrap_or_default());
        assert_eq!(texts.collect::<Vec<_>>(), ["call the garage", "work", "high"]);
        assert_eq!(form.left, ["on Sunday"]);
        // In other fields it is only what it says.
        let city = [("field", "City, empty"), ("field", "Day, empty")];
        let rome = r#""City, empty" field #1 = "Rome""#;
        let friday = r#""Day, empty" field #2 = "Friday""#;
        let (found, _) = on(
            &city,
            "visit Rome on Friday",
            &[(rome, 0.95), (friday, 0.99)],
            &[],
        );
        assert_eq!(found[0], "City, empty = Rome");
    }

    #[test]
    fn finds_the_title_if_the_model_does_not() {
        let nothing = r#""What, empty" field #1 = "Reminder test""#;
        let title = |request| title(request, nothing, 0.5);
        let report = title("send the report by Friday, put it on the work list");
        assert_eq!(report.as_deref(), Some("send the report"));
        for request in [
            "put it on the work list for Friday",
            "show the work list for Friday",
        ] {
            assert_eq!(title(request), None, "{request}");
        }
    }

    #[test]
    fn asks_once_more_about_what_is_left() {
        let ask = |request: &str, again: &[(&'static str, f64)], sure: &[f64]| {
            let lines = vec![(PEOPLE, 0.95), (SEVEN, 0.95)];
            let mut script = Script {
                lines,
                again: again.to_vec(),
                sure: sure.iter().copied().collect(),
                ..Script::default()
            };
            let form = fill(&table(), request, &mut script).expect(request);
            assert!(script.sure.is_empty(), "it did not check {:?}", script.sure);
            let names: Vec<String> = form.details.iter().map(|it| it.item.name.clone()).collect();
            (names, form.left, script.asked)
        };
        let cake = (r#""Wishes, empty" field #9 = "a big cake""#, 0.95);
        let (names, left, asked) = ask("six people at 7 with a big cake", &[cake], &[]);
        assert_eq!(names, ["People: 2", "7 pm, off", "Wishes, empty"]);
        assert!(left.is_empty(), "{left:?}");
        assert_eq!(asked, ["six people at 7 with a big cake", "with a big cake"]);
        // What is taken stays taken, and what has no place now has none.
        // And it clicks nothing that you did not name.
        let again = [(PEOPLE, 0.99), (SIX, 0.9), (DOG, 1.0), (CHECK, 1.0)];
        let (names, left, _) = ask("six people at 7 with a big check", &again, &[]);
        assert_eq!((names.len(), left), (2, vec!["with a big check".to_owned()]));
        // How a sentence begins may matter as well, but often it does not. So that is no complaint.
        let sing = (r#""Wishes, empty" field #9 = "sing a song""#, 0.95);
        let (names, left, asked) = ask("sing a song for six people at 7", &[sing], &[]);
        assert_eq!(
            (names.len(), left.len(), asked[1].as_str()),
            (3, 0, "sing a song")
        );
        let (names, left, _) = ask("sing a song for six people at 7", &[], &[]);
        assert_eq!((names.len(), left.len()), (2, 0));
        // Nothing is left here, so there is nothing to ask.
        for all in [
            "six people at 7",
            "Make it for six people at 7",
            "Book a table for six people at 7",
        ] {
            assert_eq!(ask(all, &[], &[]).2.len(), 1, "{all}");
        }
    }

    #[test]
    fn a_click_on_a_button_leaves_nothing_to_ask() {
        // This is not about filling in something.
        let mut script = Script {
            lines: vec![(CHECK, 0.95)],
            again: vec![(ADA, 0.95)],
            sure: [0.9].into(),
            ..Script::default()
        };
        let form = fill(&table(), "Check the one with Ada", &mut script).unwrap();
        assert_eq!((form.details.len(), script.asked.len()), (1, 1));
    }

    #[test]
    fn what_is_left_opens_no_list_just_to_look() {
        let ask = |likely: f64, sure: &[f64]| {
            let mut script = Script {
                lines: vec![(ADA, 0.95)],
                again: vec![(r#""People: 2" popup #3 = "Zoe and two more""#, likely)],
                sure: sure.iter().copied().collect(),
                ..Script::default()
            };
            let form = fill(&table(), "Ada, with Zoe and two more", &mut script).unwrap();
            assert!(script.sure.is_empty(), "it did not check {:?}", script.sure);
            form.details.len()
        };
        assert_eq!(ask(0.3, &[]), 1);
        assert_eq!(ask(0.7, &[0.9]), 2);
    }

    #[test]
    fn a_box_may_say_what_you_do_not_want() {
        let pizza = [("checkbox", "Without onions, off"), ("field", "Street, empty")];
        let lines = [
            (r#""Without onions, off" checkbox #1"#, 1.0),
            (r#""Street, empty" field #2 = "Mill Road""#, 1.0),
        ];
        // The model would rather turn it off.
        let found = |request: &str| on(&pizza, request, &lines, &[0.74, 0.89]).0.len();
        assert_eq!(found("to Mill Road, no onions"), 2);
        assert_eq!(found("to Mill Road, without onions"), 2);
        assert_eq!(found("to Mill Road, with onions"), 1);
    }

    #[test]
    fn free_of_something_is_without_it() {
        let diet = [("checkbox", "Gluten free, off"), ("checkbox", "Vegan, off")];
        let lines = [
            (r#""Gluten free, off" checkbox #1"#, 1.0),
            (r#""Vegan, off" checkbox #2"#, 1.0),
        ];
        // What the model says about turning each of them on, and off.
        let found =
            |request: &str, first: [f64; 2]| on(&diet, request, &lines, &[first[0], first[1], 0.9, 0.5]).0;
        let both = ["Gluten free, off = ", "Vegan, off = "];
        assert_eq!(found("something vegan without gluten", [0.7, 0.98]), both);
        assert_eq!(found("something vegan with no gluten", [0.7, 0.98]), both);
        assert_eq!(found("vegan and gluten free", [0.8, 0.5]), both);
    }

    #[test]
    fn a_button_that_is_named_in_what_is_left_comes_last() {
        let table = [
            ("field", "Name, empty"),
            ("button", "Check availability"),
            ("button", "Call us"),
        ];
        let ada = [(r#""Name, empty" field #1 = "Ada""#, 1.0)];
        for (request, button) in [
            ("for Ada, and check availability", "Check availability = "),
            ("for Ada, then call us", "Call us = "),
        ] {
            let (places, left) = on(&table, request, &ada, &[]);
            assert_eq!(
                (places, left.len()),
                (vec!["Name, empty = Ada".into(), button.into()], 0),
                "{request}"
            );
        }
        // This says more than the button does.
        let (places, left) = on(&table, "for Ada, and check availability of parking", &ada, &[]);
        assert_eq!((places.len(), left.is_empty()), (1, false));
    }

    #[test]
    fn what_you_look_for_is_no_title() {
        let shelf = [
            ("field", "Title, empty"),
            ("field", "Author, empty"),
            ("button", "Search"),
        ];
        let lines = [
            (r#""Title, empty" field #1 = "books""#, 1.0),
            (r#""Author, empty" field #2 = "Paula Lind""#, 1.0),
        ];
        let found = |things: &[(&str, &str)]| on(things, "books by Paula Lind", &lines, &[]);
        assert_eq!(found(&shelf), (vec!["Author, empty = Paula Lind".into()], vec![]));
        // Nothing is looked for here, so this is what it is called.
        assert_eq!(found(&shelf[..2]).0.len(), 2);
        // And this is a title.
        let winter = [(r#""Title, empty" field #1 = "Winter birds""#, 1.0), lines[1]];
        assert_eq!(on(&shelf, "Winter birds by Paula Lind", &winter, &[]).0.len(), 2);
    }

    #[test]
    fn a_time_does_not_count_anything() {
        let table = [
            ("dial field", "Tiramisu: 0"),
            ("popup", "When: Now"),
            ("checkbox", "Forks, off"),
        ];
        let lines = [
            (r#""Tiramisu: 0" field #1 = "8""#, 1.0),
            (r#""When: Now" popup #2 = "8 pm""#, 1.0),
            (r#""Forks, off" checkbox #3"#, 1.0),
        ];
        let found = on(&table, "tiramisu and forks for 8 pm", &lines, &[0.9, 0.1]).0;
        assert_eq!(found, ["When: Now = 8 pm", "Forks, off = "]);
    }

    #[test]
    fn a_number_is_no_limit_if_you_did_not_say_so() {
        let homes = [
            ("field", "Lowest rent, empty"),
            ("option", "3, off"),
            ("checkbox", "Balcony, off"),
        ];
        let lines = [
            (r#""Lowest rent, empty" field #1 = "three""#, 1.0),
            (r#""3, off" option #2"#, 1.0),
            (r#""Balcony, off" checkbox #3"#, 1.0),
        ];
        let found = |request: &str, lines: &[(&'static str, f64)]| on(&homes, request, lines, &[0.9, 0.1]);
        let (places, left) = found("three rooms with a balcony", &lines);
        assert_eq!(
            (places, left.len()),
            (vec!["3, off = ".into(), "Balcony, off = ".into()], 0)
        );
        // Here you did. And a number is written with digits, because some fields take nothing else.
        let two = [lines[0], lines[2]];
        for request in [
            "a rent of at least three, with a balcony",
            "lowest rent three, with a balcony",
        ] {
            assert_eq!(
                found(request, &two).0,
                ["Lowest rent, empty = 3", "Balcony, off = "],
                "{request}"
            );
        }
    }

    #[test]
    fn show_is_no_name_of_a_button() {
        let homes = [
            ("option", "Map, off"),
            ("checkbox", "Lift, off"),
            ("button", "Show homes"),
        ];
        let lines = [
            (r#""Map, off" option #1"#, 1.0),
            (r#""Show homes" button #3"#, 1.0),
        ];
        assert_eq!(
            on(&homes, "show them on a map", &lines, &[0.9]).0,
            ["Map, off = "]
        );
        assert_eq!(
            on(&homes, "on a map, and show the homes", &lines, &[0.9, 0.9])
                .0
                .len(),
            2
        );
    }

    #[test]
    fn types_what_you_said() {
        let trip = [("field", "Day, empty"), ("field", "City, empty")];
        let lines = [
            (r#""Day, empty" field #1 = "5""#, 1.0),
            (r#""City, empty" field #2 = "rome""#, 1.0),
        ];
        assert_eq!(
            on(&trip, "Rome, for the 5th", &lines, &[]).0,
            ["Day, empty = 5th", "City, empty = Rome"]
        );
        assert_eq!(on(&trip, "Rome, 5 May", &lines, &[]).0[0], "Day, empty = 5");
    }

    #[test]
    fn a_verb_on_the_way_to_a_detail_is_not_lost() {
        let lines = [(ADA, 0.99), (SEVEN, 0.95)];
        // "And comes" only leads to "at 7".
        assert_eq!(found("it is for Ada and starts at 7", &lines, &[]).1, [""; 0]);
        assert_eq!(found("it is for Ada, arriving at 7", &lines, &[]).1, [""; 0]);
        // These say something of their own.
        assert_eq!(
            found("it is for Ada, arriving with flowers at 7", &lines, &[]).1,
            ["with flowers"]
        );
        assert_eq!(
            found("it is for Ada and bring big balloons at 7", &lines, &[]).1,
            ["and bring big balloons"]
        );
        assert_eq!(
            found("it is for Ada and tell Zoe at 7", &lines, &[]).1,
            ["and tell Zoe"]
        );
        assert_eq!(found("it is for Ada at 7, singing", &lines, &[]).1, ["singing"]);
    }

    #[test]
    fn knows_forms_of_a_word() {
        for (a, b) in [
            ("insure", "insurance"),
            ("snoozing", "snooze"),
            ("play", "playing"),
            ("reply", "replies"),
            ("dog", "dog"),
        ] {
            assert!(alike(a, b) && alike(b, a), "{a} {b}");
        }
        for (a, b) in [
            ("note", "nothing"),
            ("one", "on"),
            ("the", "then"),
            ("company", "compare"),
            ("Mary", "market"),
            ("late", "latin"),
        ] {
            assert!(!alike(a, b) && !alike(b, a), "{a} {b}");
        }
    }

    #[test]
    fn what_fits_exactly_comes_before_free_text() {
        let wishes = |text: &'static str| (text, 1.0);
        // "Outside" is a box here, and no wish.
        let lines = [
            (PEOPLE, 0.95),
            wishes(r#""Wishes, empty" field #9 = "we have a dog""#),
            (DOG, 0.99),
        ];
        assert_eq!(
            found("six people, we have a dog", &lines, &[0.9, 0.2]).0,
            ["People: 2 = six", "Bring a dog, off"]
        );
        // "Under Ada" is what you said about the name, and not the text itself.
        let lines = [
            wishes(r#""Wishes, empty" field #9 = "under Ada""#),
            (ADA, 0.8),
            (SEVEN, 0.95),
        ];
        assert_eq!(
            found("at 7 under Ada", &lines, &[0.9]).0,
            ["Name, empty = Ada", "7 pm, off"]
        );
        // This is two details at once, and one of them has its place.
        let lines = [
            wishes(r#""Wishes, empty" field #9 = "for six people with cake""#),
            (PEOPLE, 0.95),
            (SEVEN, 0.95),
        ];
        let (found_, left) = found("at 7 for six people with cake", &lines, &[]);
        assert_eq!((found_.len(), left), (2, vec!["with cake".to_owned()]));
        // A whole sentence may have a name in it that is also for a list.
        let lines = [
            wishes(r#""Wishes, empty" field #9 = "six people want cake""#),
            (PEOPLE, 0.95),
        ];
        assert_eq!(found("six people want cake, at 7", &lines, &[]).0.len(), 3);
    }

    #[test]
    fn a_part_that_names_a_list_is_for_that_list() {
        let (found_, left) = found("Ada with lots of people", &[(ADA, 0.95)], &[]);
        assert_eq!(found_, ["Name, empty = Ada", "People: 2 = lots of people"]);
        assert!(left.is_empty(), "{left:?}");
        // That is as clear as any other detail, so what is left has its place too.
        let bread = (r#""Wishes, empty" field #9 = "buy bread""#, 0.8);
        let (found_, left) = found("buy bread for lots of people", &[bread], &[0.2]);
        assert_eq!((found_.len(), left.len()), (2, 0), "{found_:?} {left:?}");
        // There is nothing to choose in "for people".
        assert_eq!(found("Ada for people", &[(ADA, 0.95)], &[]).0.len(), 1);
    }

    #[test]
    fn what_you_did_not_name_needs_words_that_are_left() {
        let lines = [(PEOPLE, 0.95), (SEVEN, 0.95), (DOG, 1.0)];
        assert_eq!(found("six people at 7", &lines, &[0.99]).0.len(), 2);
        assert_eq!(
            found("six people at 7 with our puppy", &lines, &[0.99]).0.len(),
            3
        );
    }

    #[test]
    fn a_box_goes_the_way_you_mean() {
        let boxes = |request: &str, line: &'static str, on: f64, off: f64| {
            found(request, &[(PEOPLE, 0.95), (line, 0.99)], &[on, off])
        };
        // It asks for both, because alone neither of them is a clear yes.
        assert_eq!(boxes("six people with a dog", DOG, 0.64, 0.46).0.len(), 2);
        assert_eq!(boxes("six people, not outside", OUTSIDE, 0.36, 0.95).0.len(), 2);
        // These are like that already.
        for (request, line, on, off) in [
            ("six people, sit outside", OUTSIDE, 0.6, 0.5),
            ("six people without a dog", DOG, 0.25, 0.9),
        ] {
            let (found, left) = boxes(request, line, on, off);
            assert_eq!(found, ["People: 2 = six"], "{request}");
            assert!(left.is_empty(), "{left:?}");
        }
        // The model hardly thought of it.
        let lines = [(PEOPLE, 0.95), (DOG, 0.3)];
        assert_eq!(found("six people with a dog", &lines, &[]).0.len(), 1);
    }

    #[test]
    fn what_you_did_not_name_has_to_be_very_sure() {
        let lines = [(PEOPLE, 0.95), (DOG, 0.95)];
        assert_eq!(found("six people with our puppy", &lines, &[0.94]).0.len(), 2);
        assert_eq!(
            found("six people with our puppy", &lines, &[0.64]).0,
            ["People: 2 = six"]
        );
        // A button does something at once, so it needs your word for it.
        let check = r#""Check" button #10"#;
        assert_eq!(
            found("six people with Ada", &[(PEOPLE, 0.95), (check, 1.0)], &[])
                .0
                .len(),
            1
        );
        let lines = [(check, 1.0), (PEOPLE, 0.95)];
        // It comes last, because it may lead to another page.
        assert_eq!(
            found("check it for six people", &lines, &[0.9]).0,
            ["People: 2 = six", "Check"]
        );
    }

    #[test]
    fn leaves_alone_what_is_there_more_than_once_or_on_already() {
        let delete = r#""Delete" button #11"#;
        let eight = r#""8 pm, on" option #6"#;
        let lines = [(PEOPLE, 0.95), (delete, 1.0), (eight, 1.0)];
        let (found, left) = found("delete it for six people at 8", &lines, &[]);
        assert_eq!(found, ["People: 2 = six"]);
        assert!(left.is_empty(), "8 is what it is already");
    }

    #[test]
    fn a_list_that_you_named_gets_your_own_words() {
        // "2x" is not what you said, but the list may have something for "twice".
        let lines = [(ADA, 0.99), (r#""People: 2" popup #3 = "2x""#, 0.8)];
        let request = "a table for Ada with twice the people at 7";
        let (found, left) = found(request, &lines, &[0.9]);
        assert_eq!(
            found,
            ["Name, empty = Ada", "People: 2 = twice the people", "7 pm, off"]
        );
        assert!(left.is_empty(), "{left:?}");
    }

    #[test]
    fn answers_that_make_no_sense_are_left_out() {
        let lines = [
            ("none", 1.0),
            ("\"Name, empty\" field #1", 1.0),
            ("Ada", 1.0),
            (ADA, 0.95),
            (ADA, 0.95),
        ];
        assert_eq!(found("Ada with a cake", &lines, &[]).0, ["Name, empty = Ada"]);
    }
}
