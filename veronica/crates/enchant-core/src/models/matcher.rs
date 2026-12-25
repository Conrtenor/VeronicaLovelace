//! What needs no model: requests that name exactly one thing on the screen, word for word.
//! This takes no time, and it cannot be talked into anything else.

use super::picker::Pick;
use super::words;
use crate::view::{Item, View};

/// The one thing this request names, or `None` if that is not clear.
pub fn named(view: &View, request: &str) -> Option<Pick> {
    if let Some(typed) = typing(view, request) {
        return Some(typed);
    }
    let said = words(request);
    let said: Vec<&str> = said
        .iter()
        .map(String::as_str)
        .filter(|w| *w != "please")
        .collect();
    let (verb, what) = match said.as_slice() {
        ["click" | "tap" | "press" | "hit", "on", what @ ..] => (Verb::Click, what),
        ["click" | "tap" | "press" | "hit" | "choose" | "pick", what @ ..] => (Verb::Click, what),
        ["tick" | "check" | "cross", "off", what @ ..]
        | ["mark", what @ .., "as", "not", "done" | "finished" | "completed"]
        | ["mark", what @ .., "as", "done" | "finished" | "completed"] => (Verb::Tick, what),
        ["select" | "highlight" | "mark", what @ ..] => (Verb::Click, what),
        ["go" | "switch", "to", what @ ..] | ["open" | "show" | "go", what @ ..] => (Verb::Open, what),
        ["turn" | "switch", "on" | "off", what @ ..] => (Verb::Tick, what),
        ["turn" | "switch", what @ .., "on" | "off"] => (Verb::Tick, what),
        [
            "tick" | "check" | "untick" | "uncheck" | "enable" | "disable",
            what @ ..,
        ] => (Verb::Tick, what),
        // "Write a review" can be what it says on a button.
        what => {
            let i = the_only(view, what)?;
            let is_button = ["button", "link"].contains(&view.items[i].kind.as_str());
            return is_button.then_some(Pick::Click(i));
        }
    };
    let i = the_only(view, what)?;
    let tickable = ["checkbox", "option"].contains(&view.items[i].kind.as_str());
    match (verb, view.items[i].kind.as_str()) {
        (Verb::Tick, _) if !tickable => None,
        (Verb::Open, "checkbox") => None,
        (Verb::Open, "file" | "folder" | "app") => Some(Pick::Open(i)),
        _ => Some(Pick::Click(i)),
    }
}

enum Verb {
    Click,
    Open,
    Tick,
}

/// "Type X into the Y field", in your own words. Or just "Type X" if there is only one field.
fn typing(view: &View, request: &str) -> Option<Pick> {
    let (verb, rest) = request.trim().split_once(' ')?;
    if !["type", "write", "enter", "put"].contains(&verb.to_lowercase().as_str()) {
        return None;
    }
    let is_field = |item: &Item| item.kind == "field" && !item.dial;
    let fields = || (0..view.items.len()).filter(|&i| is_field(&view.items[i]));
    let typed = |i: usize, text: &str| (!text.is_empty()).then(|| Pick::Type(i, text.to_owned()));
    let quoted = |text: &str| Some(text.strip_prefix('"')?.strip_suffix('"')?.to_owned());
    // "Type hello in the comments" and so on.
    let says_where = words(rest)
        .iter()
        .any(|w| ["in", "into", "on", "at", "to", "under"].contains(&w.as_str()));
    let literal = quoted(rest.trim()).filter(|text| !text.contains('"'));
    let literal =
        literal.or_else(|| (verb.eq_ignore_ascii_case("type") && !says_where).then(|| rest.trim().into()));
    if let (Some(text), Some(i)) = (literal, only(fields())) {
        let name = view.items[i].name.to_lowercase();
        let is_for_text = !["search", "address"].iter().any(|other| name.contains(other));
        return if is_for_text { typed(i, &text) } else { None };
    }
    // This keeps every letter in its place, so the position fits the original, too.
    let lower = rest.to_ascii_lowercase();
    let (at, join) = [" into ", " in "]
        .iter()
        .find_map(|join| Some((lower.rfind(join)?, join)))?;
    let (text, place) = (rest[..at].trim(), words(&rest[at + join.len()..]));
    let place: Vec<&str> = place.iter().map(String::as_str).collect();

    let field = match essence(without_kind(&place).0).as_str() {
        "" => None,
        // People say this whatever the field is called.
        "search" => only(fields().filter(|&i| words(label(&view.items[i])).iter().any(|w| w == "search")))
            .or_else(|| only(fields().filter(|&i| is_for_search(&view.items[i])))),
        name => only(fields().filter(|&i| essence_of(label(&view.items[i])) == name)),
    }?;
    typed(field, &quoted(text).unwrap_or_else(|| text.to_owned()))
}

/// Is this field for looking something up? Many websites are not in English.
pub fn is_for_search(field: &Item) -> bool {
    const WORDS: &[&str] = &[
        "ara", "arama", "aratin", "bul", "buscar", "find", "suche", "suchen",
    ];
    let said = super::fold(label(field));
    said.iter()
        .any(|word| word.starts_with("search") || WORDS.contains(&word.as_str()))
}

/// The only thing with this name. Things you can click come before plain words.
fn the_only(view: &View, what: &[&str]) -> Option<usize> {
    let (short, kinds) = without_kind(what);
    let find = |name: String, kinds: &[&str]| {
        let fits = |&i: &usize| {
            let item = &view.items[i];
            let is_file = item.kind == "file" || item.kind == "app";
            let stem = item
                .name
                .rsplit_once('.')
                .map(|(stem, _)| stem)
                .filter(|_| is_file);
            let named = essence_of(label(item)) == name || stem.is_some_and(|stem| essence_of(stem) == name);
            named && (kinds.is_empty() || kinds.contains(&item.kind.as_str()))
        };
        let all: Vec<usize> = (0..view.items.len()).filter(fits).collect();
        let plain = |i: &usize| ["text", "heading", "image"].contains(&view.items[*i].kind.as_str());
        match all.iter().filter(|i| !plain(i)).count() {
            0 => only(all.into_iter()),
            _ => only(all.into_iter().filter(|i| !plain(i))),
        }
    };
    if essence(what).is_empty() {
        return None;
    }
    // "Next page" is a name, and "File menu" is a name and a kind.
    find(essence(what), &[]).or_else(|| {
        let name = essence(short);
        (!name.is_empty() && !kinds.is_empty())
            .then(|| find(name, kinds))
            .flatten()
    })
}

fn only(mut all: impl Iterator<Item = usize>) -> Option<usize> {
    let first = all.next()?;
    all.next().is_none().then_some(first)
}

/// Takes "button", "field" and so on from the end, and tells what that can be.
fn without_kind<'a, 'b>(what: &'a [&'b str]) -> (&'a [&'b str], &'static [&'static str]) {
    let kinds: &[&str] = match what.last() {
        Some(&"button") => &["button", "popup"],
        Some(&"menu") => &["menu", "menu item", "popup"],
        Some(&"list" | &"dropdown") => &["popup"],
        Some(&"tab") => &["tab", "option"],
        Some(&"option") => &["option"],
        Some(&"link") => &["link"],
        Some(&"box") => &["checkbox", "field", "password field"],
        Some(&"checkbox") => &["checkbox"],
        Some(&"field") => &["field", "password field"],
        Some(&"folder") => &["folder"],
        Some(&"file" | &"document") => &["file"],
        _ => return (what, &[]),
    };
    (&what[..what.len() - 1], kinds)
}

/// The button right after this field, if its name is the first word of the request.
pub fn verb_button_after<'a>(view: &'a View, field: &Item, request: &str) -> Option<&'a Item> {
    let after = view.items.iter().skip_while(|item| item.id != field.id).nth(1)?;
    let verb = words(request).into_iter().next()?;
    (after.kind == "button" && words(&after.name) == [verb]).then_some(after)
}

/// You only said "search", and there is one button that starts with it, like "Search flights".
pub fn button_for_verb(view: &View, request: &str) -> Option<usize> {
    const VERBS: [&str; 16] = [
        "add",
        "apply",
        "book",
        "calculate",
        "confirm",
        "continue",
        "find",
        "order",
        "post",
        "publish",
        "register",
        "save",
        "search",
        "send",
        "submit",
        "update",
    ];
    let verb = name_in(request).filter(|verb| VERBS.contains(&verb.as_str()))?;
    let starts = |i: &usize| {
        let item = &view.items[*i];
        item.kind == "button" && !item.around && words(&item.name).first() == Some(&verb)
    };
    let mut buttons = (0..view.items.len()).filter(starts);
    buttons.next().filter(|_| buttons.next().is_none())
}

/// The name without what it is set to, or what is written in it.
pub fn label(item: &Item) -> &str {
    let name = item.name.as_str();
    match item.kind.as_str() {
        "checkbox" | "option" | "tab" => name
            .strip_suffix(", on")
            .or(name.strip_suffix(", off"))
            .unwrap_or(name),
        "field" | "popup" => match name.strip_suffix(", empty") {
            Some(label) => label,
            None => name.split_once(": ").map_or(name, |(label, _)| label),
        },
        "menu item" => last_part(name),
        _ => name,
    }
}

/// What a field or a list is set to.
pub fn value(item: &Item) -> &str {
    item.name
        .split_once(": ")
        .map_or(item.name.as_str(), |(_, value)| value)
}

/// What is left to compare. Spaces do not count, so "wifi" is "Wi-Fi".
fn essence(what: &[&str]) -> String {
    const SMALL: [&str; 6] = ["the", "a", "an", "my", "this", "that"];
    what.iter().filter(|w| !SMALL.contains(w)).copied().collect()
}

fn essence_of(name: &str) -> String {
    let name = words(name);
    essence(&name.iter().map(String::as_str).collect::<Vec<_>>())
}

/// The one menu command that has your words as its name, or as the beginning of it.
pub fn command(commands: &[Item], request: &str) -> Option<usize> {
    let name = name_in(request)?;
    let all = || 0..commands.len();
    let begins = |i: &usize| {
        let whole = words(last_part(&commands[*i].name));
        (1..whole.len()).any(|n| essence_of(&whole[..n].join(" ")) == name)
    };
    // "Undo" is often called "Undo Typing" and so on.
    match all()
        .filter(|&i| essence_of(last_part(&commands[i].name)) == name)
        .count()
    {
        0 => only(all().filter(begins)),
        _ => only(all().filter(|&i| essence_of(last_part(&commands[i].name)) == name)),
    }
}

/// Something that has exactly your words as its name.
pub fn with_name<'a>(items: &'a [Item], request: &str) -> Option<&'a Item> {
    let name = name_in(request)?;
    items.iter().find(|item| essence_of(label(item)) == name)
}

/// What is left of "please click Undo".
fn name_in(request: &str) -> Option<String> {
    let said = words(request);
    let said: Vec<&str> = said
        .iter()
        .map(String::as_str)
        .filter(|w| *w != "please")
        .collect();
    let without_verb = match said.as_slice() {
        ["click" | "choose" | "press" | "use" | "pick", what @ ..] => what,
        all => all,
    };
    Some(essence(without_verb)).filter(|name| !name.is_empty())
}

/// Between the name of a menu and what is in it. The model reads `>` as something else.
pub const SUBMENU: &str = " › ";

/// "Bold" for "Format › Font › Bold". The name of a command tells where it is.
pub fn last_part(command: &str) -> &str {
    command.rsplit(SUBMENU).next().unwrap_or(command)
}

/// Does it want something on that is on already, or off that is off?
pub fn is_so_already(item: &Item, request: &str) -> bool {
    if !["checkbox", "option"].contains(&item.kind.as_str()) {
        return false;
    }
    let said = words(request);
    let wants_on = match said.first().map(String::as_str) {
        Some("tick" | "check" | "cross" | "enable") => true,
        Some("mark") if said.iter().any(|w| w == "as") => !said.iter().any(|w| w == "not"),
        Some("untick" | "uncheck" | "disable") => false,
        Some("turn" | "switch") => match said.iter().find(|w| *w == "on" || *w == "off") {
            Some(state) => state == "on",
            None => return false,
        },
        _ => return false,
    };
    item.name.ends_with(if wants_on { ", on" } else { ", off" })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(items: &[(&str, &str)]) -> View {
        let item = |(kind, name): &(&str, &str)| Item {
            name: (*name).into(),
            kind: (*kind).into(),
            ..Item::default()
        };
        View {
            items: items.iter().map(item).collect(),
            ..View::default()
        }
    }
    fn desk() -> View {
        view(&[
            ("menu", "File"),
            ("folder", "Letters"),
            ("file", "Dear Sam.txt"),
            ("button", "Add lamp"),
            ("checkbox", "Gift wrap, off"),
            ("field", "Name, empty"),
            ("field", "Search lamps: old words"),
            ("button", "Buy"),
            ("button", "Buy"),
            ("text", "Search"),
            ("button", "Search"),
            ("text", "Sound"),
            ("button", "Next page"),
            ("checkbox", "Wi-Fi, on"),
        ])
    }

    #[test]
    fn a_verb_alone_is_for_the_only_button_that_starts_with_it() {
        let view = |things: &[(&str, &str)]| {
            let item = |&(kind, name): &(&str, &str)| Item {
                kind: kind.into(),
                name: name.into(),
                ..Item::default()
            };
            View {
                items: things.iter().map(item).collect(),
                ..View::default()
            }
        };
        let page = [
            ("field", "Search, empty"),
            ("button", "Search flights"),
            ("button", "Save draft"),
            ("button", "Save and send"),
            ("button", "Back to the top"),
        ];
        let found = |request: &str| button_for_verb(&view(&page), request);
        assert_eq!(found("search"), Some(1));
        assert_eq!(found("Search, please"), Some(1));
        for other in ["save", "send", "back", "search for Rome", ""] {
            assert_eq!(found(other), None, "{other}");
        }
        let mut browser = view(&page);
        browser.items[1].around = true;
        assert_eq!(button_for_verb(&browser, "search"), None);
    }

    #[test]
    fn things_named_word_for_word() {
        let named = |request: &str| named(&desk(), request);
        for (request, at) in [
            ("Click Add lamp", 3),
            ("click on the add lamp button.", 3),
            ("Open the File menu", 0),
            ("tick gift wrap", 4),
            ("Tick the gift wrap box", 4),
            ("Go to the next page", 12),
            ("Click Search", 10), // The word beside it cannot be clicked.
            ("open sound", 11),
            ("turn off the wi-fi", 13),
            ("Click the name field", 5),
        ] {
            assert_eq!(named(request), Some(Pick::Click(at)), "{request}");
        }
        for (request, at) in [
            ("Open the Letters folder", 1),
            ("open Dear Sam", 2),
            ("Open dear sam.txt", 2),
        ] {
            assert_eq!(named(request), Some(Pick::Open(at)), "{request}");
        }
        assert_eq!(named("Select the letters folder"), Some(Pick::Click(1)));
    }

    #[test]
    fn a_task_that_is_done_gets_ticked() {
        let list = view(&[
            ("checkbox", "Buy milk, off"),
            ("button", "Delete Buy milk"),
            ("checkbox", "Write to Anna, on"),
            ("button", "Delete Write to Anna"),
            ("file", "Budget"),
        ]);
        let named = |request: &str| {
            let Some(Pick::Click(i)) = named(&list, request) else {
                return None;
            };
            Some((i, is_so_already(&list.items[i], request)))
        };
        for request in [
            "Mark buy milk as done",
            "mark buy milk as completed",
            "tick off buy milk",
            "Check off buy milk",
        ] {
            assert_eq!(named(request), Some((0, false)), "{request}");
        }
        assert_eq!(named("Mark write to Anna as done"), Some((2, true)));
        assert_eq!(named("Tick off write to Anna"), Some((2, true)));
        assert_eq!(named("Mark write to Anna as not done"), Some((2, false)));
        assert_eq!(named("Mark buy milk as not done"), Some((0, true)));
        assert_eq!(named("Mark budget as done"), None, "there is no box to tick");
        assert_eq!(named("Mark budget"), Some((4, false)));
    }

    #[test]
    fn text_for_a_field_that_is_named() {
        let named = |request: &str| named(&desk(), request);
        let typed = |at, text: &str| Some(Pick::Type(at, text.into()));
        assert_eq!(
            named("Type Ada Lovelace into the name field"),
            typed(5, "Ada Lovelace")
        );
        assert_eq!(
            named("write \"salt in the soup\" in the name box"),
            typed(5, "salt in the soup")
        );
        assert_eq!(
            named("Type Green Lamps into the search field"),
            typed(6, "Green Lamps")
        );
        assert_eq!(named("Enter 12 in name"), typed(5, "12"));
        assert_eq!(named("Type see you in the morning"), None);
        assert_eq!(named("Write hello"), None);
    }

    #[test]
    fn a_search_field_can_be_in_another_language() {
        let shop = view(&[("field", "Ara Amazon.com.tr, empty"), ("field", "E-posta, empty")]);
        let typed = |text: &str| Some(Pick::Type(0, text.into()));
        assert_eq!(
            named(&shop, "Type red lamps into the search field"),
            typed("red lamps")
        );
        // The one that says "search" comes first.
        let both = view(&[("field", "Search, empty"), ("field", "Find a store, empty")]);
        assert_eq!(
            named(&both, "Type red lamps into the search field"),
            typed("red lamps")
        );
        let letter = view(&[("field", "Para, empty"), ("field", "Name, empty")]);
        assert_eq!(named(&letter, "Type red lamps into the search field"), None);
    }

    #[test]
    fn the_only_field_there_is() {
        let page = view(&[("menu", "File"), ("field", "Dear Sam, how are you?")]);
        let typed = |text: &str| Some(Pick::Type(1, text.into()));
        assert_eq!(named(&page, "Type Best wishes"), typed("Best wishes"));
        assert_eq!(named(&page, "write \"See you in May\""), typed("See you in May"));
        // This may be something to think up, or say where.
        assert_eq!(named(&page, "Write a greeting"), None);
        assert_eq!(named(&page, "Type hello in the comments"), None);
        let page = view(&[("field", "Search or enter website name, empty")]);
        assert_eq!(named(&page, "Type hello"), None);
    }

    #[test]
    fn a_request_that_is_the_name_of_a_button() {
        let page = view(&[
            ("heading", "Write a review"),
            ("field", "Your comment, empty"),
            ("button", "Write a review"),
            ("link", "Log in"),
            ("text", "Good morning"),
            ("button", "Buy"),
            ("button", "Buy"),
        ]);
        assert_eq!(named(&page, "write a review"), Some(Pick::Click(2)));
        assert_eq!(named(&page, "Log in, please"), Some(Pick::Click(3)));
        assert_eq!(named(&page, "Good morning"), None, "nothing to click");
        assert_eq!(named(&page, "Buy"), None, "two of them");
        assert_eq!(named(&page, "Write a review of it"), None);
    }

    #[test]
    fn tabs_by_name() {
        let page = view(&[("tab", "Lamp shop, off"), ("tab", "News, on"), ("text", "News")]);
        assert_eq!(named(&page, "Go to the lamp shop tab"), Some(Pick::Click(0)));
        assert_eq!(named(&page, "switch to news"), Some(Pick::Click(1)));
    }

    #[test]
    fn everything_else_needs_a_model() {
        for request in [
            "Click Buy",             // two of them
            "Click the green one",   // described, not named
            "Delete Dear Sam",       // opening it would be wrong
            "Tick Add lamp",         // not something to tick
            "Open the Letters file", // it is a folder
            "Don't click Add lamp",
            "Add the green lamp",
            "Click",
            "Open the",
            "",
        ] {
            assert_eq!(named(&desk(), request), None, "{request}");
        }
    }

    #[test]
    fn menu_commands_by_name() {
        let names = [
            "New Window",
            "Undo",
            "Zoom In",
            "Open…",
            "Font › Bold",
            "Speech › Start",
            "Dictation › Start",
            "Save As…",
            "Redo Typing",
            "Quit TextEdit",
            "New Folder",
        ];
        let items = view(&names.map(|name| ("menu item", name))).items;
        for (request, at) in [
            ("Zoom in", Some(2)),
            ("undo", Some(1)),
            ("click New Window", Some(0)),
            ("make a new window", None), // Not its name, so a model has to say.
            ("open", Some(3)),
            ("Bold", Some(4)),
            ("start", None), // Two of them.
            ("save as.", Some(7)),
            ("redo", Some(8)),
            ("quit", Some(9)),
            ("new", None),
            ("not zoom", None),
            ("don't undo", None),
            ("", None),
        ] {
            assert_eq!(command(&items, request), at, "{request}");
        }
    }

    #[test]
    fn knows_when_it_is_so_already() {
        let item = |name: &str| Item {
            name: name.into(),
            kind: "checkbox".into(),
            ..Item::default()
        };
        for (request, name, already) in [
            ("Turn on wifi", "Wi-Fi, on", true),
            ("turn the wifi on", "Wi-Fi, on", true),
            ("Tick gift wrap", "Gift wrap, on", true),
            ("Turn off wifi", "Wi-Fi, off", true),
            ("untick gift wrap", "Gift wrap, off", true),
            ("Turn off wifi", "Wi-Fi, on", false),
            ("Tick gift wrap", "Gift wrap, off", false),
            // Says nothing about on or off.
            ("Click gift wrap", "Gift wrap, on", false),
        ] {
            assert_eq!(is_so_already(&item(name), request), already, "{request}, {name}");
        }
        let button = Item {
            name: "Lights, on".into(),
            kind: "button".into(),
            ..Item::default()
        };
        assert!(!is_so_already(&button, "Turn on lights"));
    }
}
