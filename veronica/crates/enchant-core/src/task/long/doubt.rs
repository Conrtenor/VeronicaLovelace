//! A last look before something is changed: is this what you said?
//!
//! It only compares words, so it takes no time. It finds what went wrong most often in apps that Veronica does not know:
//! the change was for something else, or something that was there already got lost.

use super::doing::is_new;
use super::finding::object_of;
use super::words::{plain, telling};
use crate::models::planner::{is_little, stems};
use regex::Regex;
use std::sync::LazyLock;

/// What is known when a button is about to be pressed.
pub(super) struct Change<'a> {
    /// All that you said.
    pub request: &'a str,
    /// All the steps of the plan.
    pub plan: &'a str,
    /// This step.
    pub what: &'a str,
    /// What is written on the page, and on the lines that led to it.
    pub shown: &'a str,
    /// The words of all lines that it saw in lists.
    pub lines: &'a [Vec<String>],
    /// What was in a field of something that is there already, and what is in it now.
    pub replaced: Option<&'a str>,
}

/// Those only told you something.
static TELLS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b\p{Lu}[\w-]*(?:['’]s \w+)? (?:just |has |have )?(?:wrote|told|said|says|asks?|asked|wants?|wanted|needs?|needed|sent|called|suggests?|suggested)\b")
        .expect("a pattern that is written here")
});
/// "Plan a rehearsal" is about a new one.
static A_NEW_ONE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:please )?\w+(?: up)? an? \w").expect("a pattern that is written here")
});

/// Pages write a day in their own way.
static IS_DAY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^((mon|tues|wednes|thurs|fri|satur|sun)day|(jan|feb|mar|apr|may|june?|july?|aug|sep|oct|nov|dec)([a-z]*(uary|ch|il|ust|ber))?|today|tomorrow)$")
        .expect("a pattern that is written here")
});

/// Why this may not be what you mean. `None` if nothing speaks against it.
pub(super) fn doubt(change: &Change) -> Option<String> {
    let shown = plain(change.shown);
    let shown: Vec<&str> = shown.split(' ').collect();
    let is_shown = |name: &String| {
        let words = plain(name);
        let mut words = words.split(' ').filter(|word| word.chars().count() > 2);
        words.all(|word| ["the", "and"].contains(&word) || shown.contains(&word))
    };
    // What the plan says in another step does not belong here. What it says nowhere got lost.
    let plan = plain(change.plan);
    let said = TELLS.replace_all(change.request, ",");
    let mut names = names_in(&said);
    names.retain(|name| !plan.contains(&plain(name)));
    // "The dinner that Ada suggested" is not Ada's.
    let told: Vec<String> = TELLS
        .find_iter(change.request)
        .filter(|_| is_new(change.what))
        .filter_map(|told| told.as_str().split_whitespace().next().map(plain))
        .collect();
    let mut of_step = names_in(object_of(change.what));
    of_step.retain(|name| !told.contains(&plain(name)));
    names.extend(of_step);
    if let Some(name) = names.iter().find(|name| !is_shown(name)) {
        return Some(format!("I do not see \"{name}\" there."));
    }
    let here = stems(change.shown);
    let verb = stems(change.what).into_iter().find(|word| word != "please");
    let elsewhere = |word: &String| change.lines.iter().any(|line| line.contains(word));
    let words = telling(object_of(change.what)).into_iter();
    let mut words = words
        .filter(|word| word.len() > 2 && word != "about" && !is_little(word) && Some(word) != verb.as_ref());
    if let Some(word) = words.find(|word| !here.contains(word) && elsewhere(word)) {
        return Some(format!("I do not see \"{word}\" there."));
    }
    let replaced = change.replaced.filter(|_| A_NEW_ONE.is_match(change.what));
    replaced.map(|was| format!("It changes something that is there already ({was})."))
}

/// Words with a capital letter that stand together, but not the first word and no days.
fn names_in(text: &str) -> Vec<String> {
    let mut names: Vec<String> = vec![];
    let mut goes_on = false;
    for word in text.split_whitespace().skip(1) {
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
        let bare = bare
            .strip_suffix("'s")
            .or(bare.strip_suffix("’s"))
            .unwrap_or(bare);
        let is_name = bare.starts_with(char::is_uppercase) && bare != "I" && !IS_DAY.is_match(bare);
        match names.last_mut().filter(|_| goes_on && is_name) {
            Some(name) => *name = format!("{name} {bare}"),
            None if is_name => names.push(bare.into()),
            None => {}
        }
        // "Ada, Ben" and "Ada's Rex" are two.
        goes_on = is_name && word.ends_with(bare);
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINES: [&str; 3] = [
        "Winter Tale, 6 January",
        "The Glass Bird, 8 January",
        "mirror for Sami",
    ];

    fn change(request: &str, plan: &str, what: &str, shown: &str, replaced: Option<&str>) -> Option<String> {
        let lines: Vec<_> = LINES.iter().map(|line| stems(line)).collect();
        doubt(&Change {
            request,
            plan,
            what,
            shown,
            lines: &lines,
            replaced,
        })
    }

    #[test]
    fn a_name_that_you_said_has_to_be_there() {
        let request = "Start the rehearsal of Winter Tale on Wednesday at the time Noah asks for";
        let plan = "Which time does Noah ask for?\nstart the rehearsal at that time";
        let what = "start the rehearsal on Wednesday at 11:30";
        let why = change(request, plan, what, "The Glass Bird\n8 January", None);
        assert_eq!(why.as_deref(), Some("I do not see \"Winter Tale\" there."));
        assert_eq!(
            change(request, plan, what, "Rehearsal of Winter Tale", None),
            None
        );
    }

    #[test]
    fn who_only_told_you_does_not_have_to_be_there() {
        let request = "Cancel the visit of Rex, Jon wrote me that he is fine";
        let what = "cancel the visit of Rex";
        assert_eq!(change(request, what, what, "Rex\nBooked", None), None);
        assert!(change(request, what, what, "Bruno\nBooked", None).is_some());
    }

    #[test]
    fn who_told_you_of_something_new_is_not_in_it() {
        let request = "Create a calendar event for the dinner that Hana suggested";
        let what = "create a calendar event for Hana's dinner at Casa Luma";
        assert_eq!(
            change(request, what, what, "New event\nDinner\nCasa Luma", None),
            None
        );
        assert!(change(what, what, what, "New event\nDinner\nCasa Luma", None).is_some());
    }

    #[test]
    fn a_word_that_is_on_another_line_tells_that_it_is_the_wrong_one() {
        let what = "put a hint on the mirror that it is made of glass";
        let why = change(what, what, what, "P-13\nlamp for Lea\nHint", None);
        assert_eq!(why.as_deref(), Some("I do not see \"mirror\" there."));
        assert_eq!(
            change(what, what, what, "P-12\nmirror for Sami\nHint", None),
            None
        );
        // Nothing in the app says "present", so that tells nothing.
        let what = "wrap the present";
        assert_eq!(change(what, what, what, "P-13\nlamp for Lea", None), None);
    }

    #[test]
    fn something_new_does_not_replace_what_is_there() {
        let what = "plan a rehearsal of The Glass Bird on 12 January";
        let shown = "The Glass Bird\n12 January";
        let why = change(what, what, what, shown, Some("Day: 8 January"));
        assert_eq!(
            why.as_deref(),
            Some("It changes something that is there already (Day: 8 January).")
        );
        assert_eq!(change(what, what, what, shown, None), None);
        let what = "move the rehearsal of The Glass Bird to 12 January";
        assert_eq!(change(what, what, what, shown, Some("Day: 8 January")), None);
    }

    #[test]
    fn about_is_no_word_to_look_for() {
        let what = "give the play about birds to Ada";
        let lines = [stems("a letter about tickets")];
        let why = doubt(&Change {
            request: what,
            plan: what,
            what,
            shown: "The Glass Bird, a play with birds, Ada",
            lines: &lines,
            replaced: None,
        });
        assert_eq!(why, None);
    }
}
