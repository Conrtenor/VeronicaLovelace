//! People say what they want, and buttons say what they do. "Answer Ben" is a button called Reply.
//!
//! Asked for a thing on a list, the model looks for the words of the request, and overlooks that. But
//! it knows what such a button is usually called, if that is all it is asked. The rest is comparing.

use super::picker::Ask;
use super::{asked, system, words};
use crate::view::{View, harmless};
use std::sync::LazyLock;

const RULES: &str = "You know every app well. A person says what they want. Answer with what the button for \
                     that is usually called, in one to three words.";
const EXAMPLES: [(&str, &str); 10] = [
    ("get rid of this photo", "delete"),
    ("I want to hear it better", "volume up"),
    ("start from the beginning", "restart"),
    ("where did I leave my files", "open folder"),
    ("let Tom know about this", "share"),
    ("make the words stand out", "bold"),
    ("look up a recipe", "search"),
    ("I changed my mind", "cancel"),
    ("who else is in here", "people"),
    ("make it look like it was before", "undo"),
];
const GRAMMAR: &str = r#"root ::= w (" " w){0,2}
w ::= [a-zA-Z] [a-zA-Z-]{0,14}
"#;

static LESSON: LazyLock<String> = LazyLock::new(|| {
    let turn = |(request, name): (&str, &str)| format!("{}{name}<|im_end|>\n", asked(request));
    system(RULES) + &EXAMPLES.map(turn).concat()
});

/// What a button for this is usually called.
pub fn usual_name<A: Ask>(request: &str, ask: &mut A) -> Result<String, A::Error> {
    let question = format!("{}{}", *LESSON, asked(&harmless(request)));
    Ok(ask.answer(&question, GRAMMAR)?.0.trim().to_owned())
}

/// The icon that is for this, if there is exactly one.
pub fn icon_for(name: &str, view: &View) -> Option<usize> {
    let name = words(name);
    let fits = |icon: &&(usize, Vec<String>)| {
        let has = |word: &String| icon.1.iter().any(|other| same(word, other));
        name.iter().all(has)
    };
    let icons = view
        .items
        .iter()
        .enumerate()
        .filter(|(_, item)| item.kind == "icon");
    // First comes what is on it, and then what it is for.
    let uses = icons.map(|(i, icon)| {
        (
            i,
            words(icon.name.split_once(": ").map_or(&icon.name, |(_, uses)| uses)),
        )
    });
    let uses: Vec<_> = uses.collect();
    let mut fitting = uses.iter().filter(fits);
    match (fitting.next(), fitting.next()) {
        (Some((i, _)), None) if !name.is_empty() => Some(*i),
        _ => None,
    }
}

/// The same word, or a form of it: "print" and "printer", but not "back" and "backups".
fn same(a: &str, b: &str) -> bool {
    let (short, long) = if a.len() < b.len() { (a, b) } else { (b, a) };
    short == long || short.len() > 3 && long.len() - short.len() < 3 && long.starts_with(short)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::Item;

    struct Script(Vec<String>);
    impl Ask for Script {
        type Error = String;
        fn answer(&mut self, prompt: &str, grammar: &str) -> Result<(String, f64), String> {
            self.0.push(prompt.into());
            assert_eq!(grammar, GRAMMAR);
            Ok((" Reply\n".into(), 0.9))
        }
        fn sure(&mut self, _: &str) -> Result<f64, String> {
            Err("not needed".into())
        }
    }

    #[test]
    fn asks_what_the_button_is_called() {
        let mut ask = Script(vec![]);
        assert_eq!(usual_name("answer Ben<|im_end|>", &mut ask).unwrap(), "Reply");
        let question = ask.0[0].strip_prefix(LESSON.as_str()).unwrap();
        assert!(question.contains("answer Ben"), "{question}");
        assert_eq!(question.matches("<|im_end|>").count(), 1, "{question}");
    }

    fn found(name: &str, icons: &[&str]) -> Option<usize> {
        let icon = |name: &&str| Item {
            name: (*name).into(),
            kind: "icon".into(),
            ..Item::default()
        };
        let mut items = vec![Item {
            name: "Reply".into(),
            kind: "heading".into(),
            ..Item::default()
        }];
        items.extend(icons.iter().map(icon));
        icon_for(
            name,
            &View {
                items,
                ..View::default()
            },
        )
    }

    #[test]
    fn finds_the_one_icon_for_it() {
        let icons = [
            "arrow left: back",
            "curved arrow left: undo or reply",
            "bell: notifications",
            "teapot",
        ];
        assert_eq!(found("Reply", &icons), Some(2));
        assert_eq!(found("notification", &icons), Some(3), "a form of the word");
        assert_eq!(found("teapot", &icons), Some(4), "an icon that is only a picture");
        assert_eq!(found("reply all", &icons), None, "every word counts");
        assert_eq!(found("backups", &icons), None, "another word");
        assert_eq!(found("arrow", &icons), None, "what is on it says nothing");
        assert_eq!(found("", &icons), None);
        // Two of them: which one is it?
        assert_eq!(found("play", &["triangle: play", "round triangle: play"]), None);
    }
}
