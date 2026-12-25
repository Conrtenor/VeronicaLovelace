//! "Quit Safari", "close Notes and Mail" or "minimise the Claude window": which app, and how to be done with it.

use crate::action::Leaving;

/// One app to be done with.
#[derive(Debug, Clone, PartialEq)]
pub struct Leave {
    pub app: String,
    pub how: Leaving,
}

const POLITE: &[&str] = &["can", "could", "just", "now", "please", "would", "you"];

/// What it says to do, and the words after that.
fn verb<'a>(said: &'a [&'a str]) -> Option<(Leaving, &'a [&'a str])> {
    Some(match said {
        ["force", "quit", rest @ ..]
        | ["close" | "exit" | "get", "out", "of", rest @ ..]
        | ["get", "rid", "of", rest @ ..]
        | ["close" | "shut", "down", rest @ ..]
        | [
            "close" | "exit" | "kill" | "quit" | "shut" | "terminate",
            rest @ ..,
        ] => (Leaving::Quit, rest),
        ["hide", rest @ ..] => (Leaving::Hide, rest),
        ["minimise" | "minimize", rest @ ..] => (Leaving::Minimise, rest),
        _ => return None,
    })
}

fn words(text: &str) -> Vec<String> {
    let clean = |word: &str| word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let mut words: Vec<String> = text.split_whitespace().map(clean).collect();
    words.retain(|word| !word.is_empty());
    // "Close, close Safari": people say it twice, and sometimes it is only heard twice.
    words.dedup();
    words
}

/// What is to be closed or put away, in the words of the person. `None` if this is about something else.
pub fn object(text: &str) -> Option<Vec<String>> {
    let said = words(text);
    let said: Vec<&str> = said.iter().map(String::as_str).collect();
    let polite = said.iter().take_while(|word| POLITE.contains(word)).count();
    let (_, rest) = verb(&said[polite..])?;
    Some(rest.iter().map(|word| (*word).to_owned()).collect())
}

/// "Close Foobar" sounds like an app, even if there is none. "Close the court" and "close ticket 5" do not.
pub fn is_of_some_app(text: &str) -> bool {
    const POINTS: &[&str] = &[
        "all", "every", "it", "my", "our", "that", "the", "these", "this", "those",
    ];
    let object = object(text).unwrap_or_default();
    let has_number = object
        .iter()
        .any(|word| word.contains(|c: char| c.is_ascii_digit()));
    (1..=3).contains(&object.len()) && !POINTS.contains(&object[0].as_str()) && !has_number
}

/// All apps that it names, if it names nothing else.
pub fn parse(text: &str, is_app: &dyn Fn(&str) -> bool) -> Option<Vec<Leave>> {
    if text.contains(['"', '“']) {
        return None;
    }
    let said = words(text);
    let mut said: Vec<&str> = said.iter().map(String::as_str).collect();
    while said.last().is_some_and(|last| POLITE.contains(last)) {
        said.pop();
    }
    let polite = said.iter().take_while(|word| POLITE.contains(word)).count();
    let (how, rest) = verb(&said[polite..])?;
    if let Some(one) = named(rest, how, is_app) {
        return Some(vec![one]);
    }
    let parts = rest.split(|word| *word == "and");
    parts.map(|part| named(part, how, is_app)).collect()
}

fn named(said: &[&str], how: Leaving, is_app: &dyn Fn(&str) -> bool) -> Option<Leave> {
    let said = match said {
        ["the" | "my", rest @ ..] => rest,
        _ => said,
    };
    let (said, how) = match said {
        [name @ .., "window"] if how == Leaving::Quit => (name, Leaving::Close),
        [name @ .., "window" | "app" | "application"] => (name, how),
        _ => (said, how),
    };
    let name = said.join(" ");
    let name = name.trim_end_matches("'s").trim_end_matches("’s");
    (!name.is_empty() && is_app(name)).then(|| Leave {
        app: name.to_owned(),
        how,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Leaving::*;

    fn all(text: &str) -> Vec<(String, Leaving)> {
        let is_app = |name: &str| ["safari", "notes", "claude", "text edit"].contains(&name);
        let all = parse(text, &is_app).unwrap_or_default();
        all.into_iter().map(|one| (one.app, one.how)).collect()
    }

    #[test]
    fn knows_which_app_and_how() {
        for (text, app, how) in [
            ("Quit Safari", "safari", Quit),
            ("Close Safari.", "safari", Quit),
            ("please close the Safari app", "safari", Quit),
            ("could you close down Text Edit please", "text edit", Quit),
            ("get out of notes", "notes", Quit),
            ("Close the Safari window", "safari", Close),
            ("close Safari's window", "safari", Close),
            ("hide Notes", "notes", Hide),
            ("Minimize minimize the Claude window", "claude", Minimise),
            ("minimise Claude", "claude", Minimise),
        ] {
            assert_eq!(all(text), [(app.to_owned(), how)], "{text}");
        }
        assert_eq!(
            all("Quit Safari and Notes"),
            [("safari".into(), Quit), ("notes".into(), Quit)]
        );
    }

    #[test]
    fn a_name_alone_sounds_like_an_app() {
        for text in ["close Foobar", "quit Final Cut", "minimise foo"] {
            assert!(is_of_some_app(text), "{text}");
        }
        for text in [
            "close the court",
            "close Court 2",
            "close ticket 5",
            "close",
            "open Foobar",
            "hide my name",
        ] {
            assert!(!is_of_some_app(text), "{text}");
        }
    }

    #[test]
    fn other_things_are_not_apps() {
        for text in [
            "close the window",
            "close this",
            "close Court 2",
            "close",
            "quit",
            "close all Safari windows",
            "close Safari and the popup",
            "open Safari",
            "Close \"Safari\"",
            "how do I quit Safari",
        ] {
            assert_eq!(all(text), [], "{text}");
        }
    }
}
