//! Often the screen itself says where your words belong: a name in the search field, a phone number below
//! "By phone", and "it is urgent" at "How urgent is it?". So these ask no model, or only about that part.

use super::form::{COMMANDS, SMALL, STARTS, alike, meant, tells};
use super::{matcher, splitter, words};
use crate::view::{Item, View};

/// "Find the orders of Maria" is for the only search field, and this is what to type there.
pub fn search(view: &View, request: &str) -> Option<(usize, String)> {
    let mut said = request.split_whitespace();
    match said.next()?.to_lowercase().as_str() {
        "find" => {}
        "look" => drop(said.next().filter(|word| word.eq_ignore_ascii_case("up"))?),
        _ => return None,
    }
    let said: Vec<&str> = said
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
        .collect();
    let is_command = |word: &&str| COMMANDS.contains(&word.to_lowercase().as_str());
    let does_more = said
        .windows(2)
        .any(|pair| pair[0].eq_ignore_ascii_case("and") && is_command(&pair[1]));
    if does_more || splitter::is_thing_to_click(&said.join(" ")) {
        return None;
    }
    let is_search = |i: &usize| {
        let item = &view.items[*i];
        let name = words(matcher::label(item));
        let is_named = || {
            name.iter()
                .any(|word| ["filter", "find", "search"].contains(&word.as_str()))
        };
        item.kind == "field" && !item.around && !item.dial && is_named()
    };
    let mut fields = (0..view.items.len()).filter(is_search);
    let field = fields.next().filter(|_| fields.next().is_none())?;
    // What this page is about does not have to be searched, like "orders" where all of them are.
    let title = view.items.iter().find(|item| item.kind == "heading");
    let own = [
        title.map_or("", |item| &item.name),
        matcher::label(&view.items[field]),
    ];
    let mut known = meant(&format!("{} {} {}", view.app_name, view.window, own.join(" ")));
    known.extend(["please", "thanks", "everything"].map(str::to_owned));
    let is_new = |word: &&str| {
        let word = word.trim_end_matches("'s").trim_end_matches("’s").to_lowercase();
        let is_small = [SMALL, STARTS].iter().any(|list| list.contains(&word.as_str()));
        !is_small && !known.iter().any(|other| alike(&word, other))
    };
    let (first, last) = (said.iter().position(is_new)?, said.iter().rposition(is_new)?);
    let text = said[first..=last].join(" ");
    let text = text.trim_end_matches("'s").trim_end_matches("’s");
    Some((field, text.to_owned()))
}

/// "Tell the kitchen no onions" is for the field "Note for the kitchen", and this is what to type there.
pub fn message(view: &View, request: &str) -> Option<(usize, String)> {
    let (tell, rest) = request.trim().split_once(' ')?;
    let (the, rest) = rest.split_once(' ')?;
    let (who, text) = rest.split_once(' ')?;
    if !tell.eq_ignore_ascii_case("tell") || !the.eq_ignore_ascii_case("the") {
        return None;
    }
    let who = words(who);
    let is_for_them = |i: &usize| {
        let item = &view.items[*i];
        let label = words(matcher::label(item));
        item.kind == "field" && !item.around && !item.dial && who.iter().all(|who| label.contains(who))
    };
    let mut fields = (0..view.items.len()).filter(is_for_them);
    let field = fields.next().filter(|_| fields.next().is_none())?;
    let text = text.trim();
    let text = text
        .strip_prefix("that ")
        .or(text.strip_prefix("to "))
        .unwrap_or(text);
    let text = text
        .strip_suffix("please")
        .unwrap_or(text)
        .trim_end_matches([' ', ',']);
    (!text.is_empty()).then(|| (field, text.to_owned()))
}

/// "Call me back on 0555 123 45 67" where there is no field for a number yet, but an option "Phone".
pub fn contact(view: &View, request: &str) -> Option<usize> {
    let is_mail = request
        .split_whitespace()
        .any(|word| word.contains('@') && word.contains('.'));
    let names: &[&str] = match () {
        () if is_mail => &["email", "mail"],
        () if has_phone_number(request) => &["call", "cell", "mobile", "phone", "telephone"],
        () => return None,
    };
    let is_named = |item: &Item| {
        let name = words(matcher::label(item));
        !item.around && name.iter().any(|word| names.contains(&word.as_str()))
    };
    if view
        .items
        .iter()
        .any(|item| item.kind == "field" && is_named(item))
    {
        return None;
    }
    let is_way = |i: &usize| {
        let item = &view.items[*i];
        ["checkbox", "option"].contains(&item.kind.as_str()) && is_named(item)
    };
    let mut ways = (0..view.items.len()).filter(is_way);
    let way = ways.next().filter(|_| ways.next().is_none())?;
    view.items[way].name.ends_with(", off").then_some(way)
}

/// At least seven digits, with nothing but spaces and signs between them.
fn has_phone_number(text: &str) -> bool {
    let mut digits = 0;
    text.chars().any(|c| {
        digits = match c {
            '0'..='9' => digits + 1,
            ' ' | '-' | '(' | ')' | '/' | '.' => digits,
            _ => 0,
        };
        digits >= 7
    })
}

/// Only the options below the question that this answers. "It is urgent" is for "How urgent is it?".
pub fn about_options(view: &View, part: &str) -> Option<View> {
    const HOW_MUCH: [&str; 14] = [
        "all",
        "bit",
        "don",
        "extremely",
        "isn",
        "little",
        "not",
        "pretty",
        "quite",
        "really",
        "super",
        "too",
        "totally",
        "very",
    ];
    let said: Vec<String> = meant(part)
        .into_iter()
        .filter(|word| tells(word) && !HOW_MUCH.contains(&word.as_str()))
        .collect();
    if said.is_empty()
        || words(part)
            .first()
            .is_some_and(|verb| COMMANDS.contains(&verb.as_str()))
    {
        return None;
    }
    let is_said = |name: &str| {
        let name = meant(name);
        said.iter()
            .all(|word| name.iter().any(|other| alike(word, other)))
    };
    let options = |i: usize| {
        let rest = view.items[i + 1..].iter();
        rest.take_while(|item| item.kind == "option").count()
    };
    let asks = |i: &usize| {
        let item = &view.items[*i];
        ["heading", "text"].contains(&item.kind.as_str()) && options(*i) > 1 && is_said(&item.name)
    };
    let mut questions = (0..view.items.len()).filter(asks);
    let i = questions.next().filter(|_| questions.next().is_none())?;
    Some(View {
        items: view.items[i..=i + options(i)].to_vec(),
        icons: vec![],
        ..view.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::Item;

    fn page(lines: &[(&str, &str)]) -> View {
        let item = |(i, &(kind, name)): (usize, &(&str, &str))| Item {
            id: i,
            kind: kind.into(),
            name: name.into(),
            ..Item::default()
        };
        View {
            items: lines.iter().enumerate().map(item).collect(),
            ..View::default()
        }
    }
    fn orders() -> View {
        page(&[
            ("heading", "Orders"),
            ("field", "Search customers, empty"),
            ("popup", "Status: All"),
            ("button", "Export"),
            ("link", "#1042"),
            ("text", "Maria Lopez"),
            ("button", "Next"),
        ])
    }
    fn help() -> View {
        page(&[
            ("heading", "How can we help?"),
            ("popup", "Topic: Please choose"),
            ("field", "Order number, empty"),
            ("field", "Your message, empty"),
            ("text", "How urgent is it?"),
            ("option", "Low, off"),
            ("option", "Normal, on"),
            ("option", "High, off"),
            ("text", "How should we answer?"),
            ("option", "Email, on"),
            ("option", "Phone, off"),
            ("checkbox", "Send me a copy, off"),
            ("button", "Send request"),
        ])
    }

    #[test]
    fn what_you_want_to_find_goes_into_the_search_field() {
        for (request, text) in [
            ("find the orders of Maria", "Maria"),
            ("Find Maria's order", "Maria"),
            ("find me the order from Maria Lopez please", "Maria Lopez"),
            ("look up order 1042", "1042"),
            ("find lamps", "lamps"),
            ("find a blue lamp", "blue lamp"),
        ] {
            assert_eq!(search(&orders(), request), Some((1, text.into())), "{request}");
        }
        for request in [
            "find the export button", // Something to click.
            "find",
            "show the orders of Maria",
            "find Maria and open her order", // More than a search.
            "find the orders",               // They are all here.
        ] {
            assert_eq!(search(&orders(), request), None, "{request}");
        }
        assert_eq!(search(&help(), "find Maria"), None, "there is nowhere to search");
        // What is found on the page is not what the page is about.
        let mut recipes = orders();
        recipes.items[0].name = "Recipes".into();
        recipes.items[1].name = "Search recipes, empty".into();
        recipes.items[5] = Item {
            name: "Lentil soup".into(),
            kind: "heading".into(),
            ..Item::default()
        };
        assert_eq!(search(&recipes, "find a soup"), Some((1, "soup".into())));
        assert_eq!(
            search(&recipes, "find the recipe with lentils"),
            Some((1, "lentils".into()))
        );
    }

    #[test]
    fn what_you_tell_someone_goes_into_the_note_for_them() {
        let dinner = page(&[
            ("field", "Address, empty"),
            ("field", "Note for the kitchen, empty"),
            ("button", "Place order"),
        ]);
        for (request, text) in [
            ("tell the kitchen no onions please", "no onions"),
            (
                "Tell the kitchen that I am allergic to nuts",
                "I am allergic to nuts",
            ),
            ("tell the kitchen: Thank you!", "Thank you!"),
        ] {
            assert_eq!(message(&dinner, request), Some((1, text.into())), "{request}");
        }
        for request in [
            "tell the driver to hurry",
            "tell the kitchen",
            "tell me when the kitchen is open",
        ] {
            assert_eq!(message(&dinner, request), None, "{request}");
        }
    }

    #[test]
    fn how_to_reach_you_says_which_way_you_want() {
        for (request, place) in [
            ("call me back on 0555 123 45 67", Some(10)),
            ("My number is +90 555 1234567", Some(10)),
            ("answer me at sam@mail.org", None), // That is on already.
            ("the order number is 48213", None),
            ("call me back", None), // The model can do that.
        ] {
            assert_eq!(contact(&help(), request), place, "{request}");
        }
        let mut now = help();
        now.items[2].name = "Phone number, empty".into();
        assert_eq!(contact(&now, "call me on 0555 123 45 67"), None, "it goes there");
    }

    #[test]
    fn an_answer_is_for_the_question_that_the_page_asks() {
        let names = |part: &str| -> Vec<String> {
            let view = about_options(&help(), part);
            view.map_or(vec![], |view| {
                view.items.into_iter().map(|item| item.name).collect()
            })
        };
        let urgent = ["How urgent is it?", "Low, off", "Normal, on", "High, off"];
        for part in [
            "it is urgent",
            "it's not urgent at all",
            "very urgent!",
            "it isn't that urgent",
        ] {
            assert_eq!(names(part), urgent, "{part}");
        }
        for part in [
            "the lamp is urgent", // About something else, too.
            "change how urgent it is",
            "it is late",
            "is it",
            "answer me by phone", // "Phone" says it better.
        ] {
            assert_eq!(names(part).len(), 0, "{part}");
        }
    }
}
