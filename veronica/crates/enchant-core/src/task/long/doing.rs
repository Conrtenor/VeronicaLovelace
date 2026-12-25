//! Doing one thing: finding the way to it, filling in the form for it, and pressing the right button.

use super::doubt::{Change, doubt};
use super::finding::has_link;
use super::sight::{Form, Row, Sight, Thing, same};
use super::words::{
    GOES_AWAY, HOUR, NAMES_A_DAY, REMINDS_ME, digits, has_all, may_press, plain, telling, whom,
};
use super::{Lesson, Long, Outcome, one_of};
use crate::models::calendar::{self, Day};
use crate::models::planner::{is_little, stems};
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

macro_rules! pattern {
    ($name:ident, $text:expr) => {
        static $name: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(&format!("(?i){}", $text)).expect("a pattern that is written here"));
    };
}
pattern!(TICK, r"^(please )?(un)?(tick|check|mark|pack)\b");
pattern!(UNTICK, r"\b(untick|uncheck|unmark|reopen)\b");
pattern!(
    MONTH,
    r"\b(?:jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*\b"
);
pattern!(
    FROM_TO,
    r"\bfrom (\d{1,2}(?: (?:jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*)?|(?:jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]* \d{1,2}) (?:to|until|till) (\d{1,2} (?:jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*|(?:jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]* \d{1,2})\b"
);
pattern!(LATER, r"\b(extend|prolong|lengthen|longer|until|till)\b");
pattern!(ADDS_THAT, r"^(?:please )?(?:add|note|write)\b.*? that (.+)$");
pattern!(
    ORDERS_FOR,
    r"^(?:please )?(?:order|request|reserve) (?:an?|some|\d+|two|three) .+ for \w+"
);
pattern!(
    SOME_OF_THEM,
    r"^(?:please )?(take|remove|use|add|put) (\d+) (?:more )?(.+?)(?: (?:out|away|off|from|to|into|in)\b.*)?$"
);
pattern!(
    IS_LESS,
    r"^([-−–]|(one |1 )?(less|fewer)|minus|decrease|take one)"
);
pattern!(IS_MORE, r"^(\+|(one |1 )?more|plus|increase|add one)");
pattern!(ONLY_OPENS, r"^(edit|change|open|show|compose|write)\b");
pattern!(
    JOINS,
    r"^(?:please )?(?:add|put) (?-i:[A-Z])[\w-]+(?: (?-i:[A-Z])[\w-]+)+ (?:to|into|in) (?:the )?([\w-]+)$"
);
pattern!(
    FOR_WHOM,
    r"\bfor (?:the |an? )?(.+?)(?: (?:on|at|from|with|in|by|to|until) .*|[:,].*)?$"
);
pattern!(IS_NOT, r"\bnot\b");
pattern!(SAYS_YES, r"^(yes|ok|okay|confirm|continue)\b");
pattern!(
    SAYS_NO,
    r"^(no|keep|cancel|back|go back|don['’]?t|not now|close)\b"
);
pattern!(MAKES, r"type|write|add|put|create|make|rename|change|move|set");
pattern!(
    CREATES,
    r"^(please )?(create|make|add|write|start|open|enrol|register|report|book|plan|schedule|arrange|organi[sz]e|set up) (an?|another|one more)\b"
);
pattern!(
    IS_FOR_NEW,
    r"^\+?\s*(new|add|create|enrol|register|report|book)\b"
);
pattern!(IS_OWN_VERB, r"^(enrol|register|report|book)$");
pattern!(LEADS_BACK, r"^(all|back|go back)\b");
pattern!(CHANGES_TO, r" (to|as|into) ");
pattern!(SENDS_IT, r"^(send|reply|answer|submit)\b");
pattern!(
    BEGINS_ONE,
    r"^compose$|^(new|write|compose|send|start|reply with)\b.*\b(message|letter|(e-?)?mail|chat|conversation)$"
);
pattern!(
    DAY_OR_MONTH,
    r"^((mon|tues|wednes|thurs|fri|satur|sun)day|january|february|march|april|may|june|july|august|september|october|november|december)$"
);
pattern!(
    CHANGES,
    r"^(please )?(move|change|set|rename|relocate|update|correct)\b"
);
pattern!(
    IS_MAKER,
    r"^(author|writer|composer|artist|painter|singer|director|by)$"
);
pattern!(
    MADE_BY,
    r"\bby ((?-i:\p{Lu})[\w.'’-]+(?: (?-i:\p{Lu})[\w.'’-]+)*)"
);
pattern!(
    IS_NOBODY,
    r"^(it|them|him|her|that|those|these|everyone|everybody|all( of them)?)$"
);
pattern!(IS_PLACE, r"^(place|location|room|where|venue|folder)\b");
pattern!(LEADING, r"^(the|a|an) ");
pattern!(
    OPENS,
    r"^\+?\s*(new|add|create|edit|change|write|reply|answer|compose)\b"
);
pattern!(MAKES_ONE, r"^\+?\s*(new|create)\b");
pattern!(ADDS, r"^(please )?(add|put|write|note|make|create)\b");
pattern!(
    IS_WAY_OUT,
    r"^(back|cancel|close|discard|dismiss|go back|never mind|all)\b"
);
pattern!(IS_MESSAGE, r"body|message|text|letter|reply|content");
pattern!(IS_RECIPIENT, r"^(to|send to|recipients?|addressee|an|kime)$");
pattern!(ABOUT, r" about (.+)$");
pattern!(SAYS_WHAT, r"(?:: | that | whether )(.+)$");

pattern!(SETS_AS, r"^(?:please )?(?:set|mark)\b(?:.*?) (?:as|to) (.+)$");
pattern!(PARTICLE, r"^(up|back|away|off|out|in|over)$");
pattern!(
    ENDS_WITH_DAY,
    r" (on|to|for) (the )?\d{1,2}\.? (of )?(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*( \d{4})?$"
);

/// How many things it clicks for one step.
const MOST_CLICKS: usize = 14;
/// How often it may guess the way.
const MOST_GUESSES: f64 = 3.0;

pub(super) fn first_big(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or(String::new(), |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// The words with a capital letter, apart from the first word: "Tim" in "Set Tim's answer to confirmed".
/// Is this the form of something that is there already, and you want a new one?
pub(super) fn is_taken(what: &str, form: &Form) -> bool {
    let is_full = |field: &Thing| {
        let is_text = field.kind == "field" && !["date", "time"].contains(&field.format.as_str());
        is_text && !field.value.trim().is_empty() && field.value.parse::<f64>().is_err()
    };
    is_new(what) && form.fields.iter().any(is_full)
}

/// "Create a job" makes something new. "Add a remark to the job" does not.
pub(super) fn is_new(what: &str) -> bool {
    CREATES.is_match(what) && !what.split(": ").next().is_some_and(|what| what.contains(" to "))
}

/// Does this button begin what you want to have new?
fn begins(button: &str, said: &[String]) -> bool {
    let mut words = stems(button);
    words.retain(|word| !is_little(word));
    let has_verb = words
        .first()
        .is_some_and(|verb| IS_OWN_VERB.is_match(verb) && said.first() == Some(verb));
    IS_FOR_NEW.is_match(button) && (has_verb || words.iter().skip(1).any(|word| said.contains(word)))
}

/// "Set as paid" is what you mean by "mark it as paid".
fn sets_it_so(button: &str, what: &str) -> bool {
    let (Some(does), Some(said)) = (SETS_AS.captures(button), SETS_AS.captures(what)) else {
        return false;
    };
    plain(&does[1]) == plain(&said[1])
}

/// Does this button only lead back? "Close repair" does not if you said "close".
fn leads_back(button: &str, what: &str) -> bool {
    let is_said = stems(button)
        .first()
        .is_some_and(|verb| stems(what).contains(verb));
    LEADS_BACK.is_match(button) || IS_WAY_OUT.is_match(button) && !is_said
}

/// The one line that says most of these words. `None` if two say as many.
fn says_most<'a>(rows: impl Iterator<Item = &'a Row>, words: &[String]) -> Option<&'a Row> {
    let mut best: Option<(usize, &Row)> = None;
    let mut is_only = true;
    for row in rows {
        let says = stems(&row.text);
        let most = words.iter().filter(|word| says.contains(word)).count();
        let before = best.map_or(0, |(most, _)| most);
        if most > before {
            (best, is_only) = (Some((most, row)), true);
        } else if most == before {
            is_only = false;
        }
    }
    best.filter(|_| is_only).map(|(_, row)| row)
}

/// The same if this is the text.
fn may_replace_with(what: &str, field: &Thing, text: &str) -> bool {
    let is_wanted = |to: String| plain(&to) == plain(text);
    may_replace(what, field) || CHANGES.is_match(what) && goes_to(what).is_some_and(is_wanted)
}

/// "To the large hall" at the end, without the article.
fn goes_to(what: &str) -> Option<String> {
    let (_, to) = what.rsplit_once(" to ")?;
    let to = LEADING.replace(to.trim().trim_end_matches('.'), "").into_owned();
    Some(to).filter(|to| !to.is_empty())
}

/// Where something is moved to, for the field with the place.
fn place_for(what: &str, field: &Thing) -> Option<String> {
    let is_it = CHANGES.is_match(what) && IS_PLACE.is_match(&field.name) && field.kind == "field";
    let to = goes_to(what).filter(|_| is_it)?;
    let is_when = NAMES_A_DAY.is_match(&to) || HOUR.is_match(&to);
    (!is_when).then(|| first_big(&to))
}

/// May other text go into this field?
fn may_replace(what: &str, field: &Thing) -> bool {
    let value = field.value.trim();
    let is_text = field.kind == "field" && !["date", "time"].contains(&field.format.as_str());
    if !is_text || value.is_empty() || value.parse::<f64>().is_ok() {
        return true;
    }
    let said = stems(what);
    let mut name = stems(&field.name);
    name.retain(|word| !is_little(word));
    name.iter().any(|word| said.contains(word)) || plain(what).contains(&plain(value))
}

/// The names in a request, without those of a day and without what something is changed to.
pub(super) fn names_of(what: &str) -> Vec<String> {
    let before = what.split(" to ").next().unwrap_or(what);
    let before = before.split([':', '"']).next().unwrap_or(before);
    let mut names = big_words(before);
    names.retain(|name| !DAY_OR_MONTH.is_match(name));
    names
}

/// Is this page about someone or something else than you said?
fn is_someone_else(what: &str, sight: &Sight) -> bool {
    let names = names_of(what);
    let page = format!(" {} ", plain(&sight.text()));
    let has = |name: &String| page.contains(&format!(" {name} "));
    !names.is_empty() && !names.iter().any(has)
}

/// "A job for Hanna: winter tyres, due on Friday": what it is about.
fn content(what: &str) -> Option<String> {
    let (_, text) = what.split_once(": ").filter(|_| is_new(what))?;
    let text = text.split(", ").next()?.trim();
    (!text.is_empty()).then(|| first_big(text))
}

/// "Take 3 rackets out", "add two nets".
pub(super) fn is_some_of_them(what: &str) -> bool {
    SOME_OF_THEM.is_match(&digits(what))
}

/// "Take 3 rackets out": the button for one more or one less of them, and how often.
pub(super) fn more_or_less(what: &str, sight: &Sight) -> Option<(usize, usize)> {
    let said = digits(what);
    let some = SOME_OF_THEM.captures(&said)?;
    let times: usize = some[2].parse().ok().filter(|n| (1..=MOST_TIMES).contains(n))?;
    let is_less = !ADDS.is_match(what);
    let row = row_named(&some[3], sight)?;
    let is_it = |thing: &&Thing| {
        let pattern = if is_less { &IS_LESS } else { &IS_MORE };
        thing.kind == "button" && row.ids.contains(&thing.id) && pattern.is_match(&thing.name)
    };
    let mut buttons = sight.things.iter().filter(is_it);
    let only = buttons.next().filter(|_| buttons.next().is_none())?;
    Some((only.id, times))
}

/// One click for each, but not more than this.
const MOST_TIMES: usize = 20;

/// "Close Court 2": what to choose in the list that stands beside this name.
pub(super) fn choice_in_row(what: &str, sight: &Sight) -> Option<(usize, String)> {
    let said = stems(what);
    let row = row_named(what, sight)?;
    let list = sight.in_row(row, &["list"])?;
    let forms = sight.forms();
    if forms
        .iter()
        .any(|form| form.fields.iter().any(|field| field.id == list.id))
    {
        return None;
    }
    // "Close" is "closed".
    let begin = |word: &str| word.chars().take(4).collect::<String>();
    let is_it = |option: &&String| {
        let words = stems(option);
        let is_verb = words.len() == 1 && said.first().is_some_and(|verb| begin(verb) == begin(&words[0]));
        !words.is_empty() && (is_verb || words.iter().all(|word| said.contains(word)))
    };
    let mut fits = list.options.iter().filter(is_it);
    let only = fits.next().filter(|_| fits.next().is_none())?;
    Some((list.id, only.clone()))
}

/// The one line of a list whose name you said.
fn row_named<'a>(what: &str, sight: &'a Sight) -> Option<&'a Row> {
    let said = stems(what);
    let is_it = |row: &&Row| {
        let name = stems(row.text.split(" | ").next().unwrap_or_default());
        !row.around
            && row.text.contains(" | ")
            && !name.is_empty()
            && said.windows(name.len()).any(|some| some == name)
    };
    let mut rows = sight.rows.iter().filter(is_it);
    rows.next().filter(|_| rows.next().is_none())
}

/// Does this page speak of what you want to have cancelled or deleted? A label with one of the words is not enough.
fn speaks_of(what: &str, button: &str, sight: &Sight) -> bool {
    let (button, mut page) = (stems(button), stems(&sight.text()));
    // The name of the app is above every page: "Racket Club". The names of its other parts are not about this one.
    for row in sight.rows.iter().filter(|row| row.around) {
        let parts = sight.things.iter().filter(|thing| row.ids.contains(&thing.id));
        let parts: HashSet<String> = parts.flat_map(|part| stems(&part.name)).collect();
        page.extend(stems(&row.text).into_iter().filter(|word| !parts.contains(word)));
    }
    let mut words = telling(what);
    let verb = stems(what).first().cloned();
    words.retain(|word| !button.contains(word) && Some(word) != verb.as_ref());
    let there = words.iter().filter(|word| page.contains(word)).count();
    there * 2 >= words.len()
}

/// The button that says yes, if a click only led to the question whether you are sure.
pub(super) fn says_yes(what: &str, before: &Sight, now: &Sight) -> Option<usize> {
    if now.forms().len() > before.forms().len() {
        return None;
    }
    let is_new =
        |thing: &&Thing| thing.kind == "button" && !before.things.iter().any(|old| old.name == thing.name);
    let new: Vec<&Thing> = now.things.iter().filter(is_new).collect();
    let verb = stems(what).first().cloned();
    let is_yes = |thing: &&&Thing| {
        let words = stems(&thing.name);
        let says_it = words.len() > 1 && words.first() == verb.as_ref();
        (SAYS_YES.is_match(&thing.name) || says_it) && may_press(&thing.name, what)
    };
    let is_verb = |thing: &&&Thing| {
        let words = stems(&thing.name);
        words.len() == 1 && words.first() == verb.as_ref() && may_press(&thing.name, what)
    };
    let mut yes = new.iter().filter(is_yes);
    let mut just = new.iter().filter(is_verb);
    let only = match (yes.next(), yes.next()) {
        (Some(only), None) => only,
        (None, _) => just.next().filter(|_| just.next().is_none())?,
        _ => return None,
    };
    let has_no = new
        .iter()
        .any(|thing| thing.id != only.id && SAYS_NO.is_match(&thing.name));
    has_no.then_some(only.id)
}

/// "From 6 to 9 January", the way fields for dates want it.
pub(super) fn from_to(what: &str, today: Day) -> Option<[String; 2]> {
    let both = FROM_TO.captures(what)?;
    let end = both[2].to_owned();
    // "From 6 to 9 January" says the month once.
    let begin = match both[1].parse::<u32>() {
        Ok(day) => format!("{day} {}", MONTH.find(&end)?.as_str()),
        Err(_) => both[1].to_owned(),
    };
    let write = |text: &str| {
        let day = calendar::said(text, text, today)?;
        Some(format!("{:04}-{:02}-{:02}", day.year, day.month, day.day))
    };
    Some([write(&begin)?, write(&end)?])
}

/// If you name one day, it goes into one of several fields.
pub(super) fn takes_day(what: &str, fields: &[Thing], field: &Thing) -> bool {
    let days: Vec<&Thing> = fields.iter().filter(|field| field.format == "date").collect();
    if field.format != "date" || days.len() < 2 || NAMES_A_DAY.find_iter(what).count() != 1 {
        return true;
    }
    // "Departs" and "departure" begin alike.
    let begin = |word: &str| word.chars().take(5).collect::<String>();
    let said: Vec<String> = stems(what).iter().map(|word| begin(word)).collect();
    let is_named = |field: &&&Thing| {
        let words = stems(&field.name);
        words
            .iter()
            .any(|word| !is_little(word) && said.contains(&begin(word)))
    };
    let its = days.iter().find(is_named).or(if LATER.is_match(what) {
        days.last()
    } else {
        days.first()
    });
    its.is_some_and(|its| its.id == field.id)
}

/// Is the right one of a list chosen already?
fn is_already(what: &str, form: &Form) -> bool {
    let Some((_, wanted)) = what.rsplit_once(" to ") else {
        return false;
    };
    let is_it = |field: &Thing| {
        let value = stems(&field.value);
        field.kind == "list" && !value.is_empty() && stems(wanted) == value
    };
    form.fields.iter().any(is_it)
}

/// "Add a remark to the job": does this button make another job?
fn is_new_one(button: &str, what: &str) -> bool {
    let to = what.split_once(" to ").map(|(_, to)| stems(to));
    let mut words = stems(button);
    words.retain(|word| !is_little(word));
    let is_said = |to: Vec<String>| words.len() > 1 && words[1..].iter().all(|word| to.contains(word));
    ADDS.is_match(what) && MAKES_ONE.is_match(button) && !is_new(what) && to.is_some_and(is_said)
}

/// The only one of these that has a name you said.
fn named(options: &[String], what: &str) -> Option<String> {
    let names = big_words(what);
    let has = |option: &&String| {
        plain(option)
            .split(' ')
            .any(|word| names.iter().any(|name| name == word))
    };
    let mut having = options.iter().filter(has);
    having.next().filter(|_| having.next().is_none()).cloned()
}

pub(super) fn big_words(text: &str) -> Vec<String> {
    let words = text.split_whitespace().skip(1);
    let big = words.filter(|word| word.starts_with(char::is_uppercase));
    let bare = |word: &str| {
        let word = word.trim_end_matches(['.', ',', '?', '!', ':']);
        plain(
            word.strip_suffix("'s")
                .or(word.strip_suffix("’s"))
                .unwrap_or(word),
        )
    };
    big.map(bare).filter(|word| word.chars().count() > 2).collect()
}

/// Does it tell these words, or only little ones?
fn says_all(what: &str, words: &[String]) -> bool {
    let said = stems(what);
    !words.is_empty() && words.iter().all(|word| is_little(word) || said.contains(word))
}

/// Where one step is.
#[derive(Default)]
pub(super) struct Way {
    /// What was clicked, for the model.
    did: Vec<String>,
    /// What was tried on which screen.
    tried: HashSet<(String, usize)>,
    /// The forms that are filled in.
    filled: HashSet<String>,
    /// The parts of the app that it looked in.
    parts: HashSet<String>,
    guesses: f64,
    /// A button opened what is on the screen.
    opened: bool,
}

impl Way {
    fn has_opened(&self, thing: &str) -> bool {
        self.did.iter().any(|did| *did == format!("click {thing}"))
    }
}

pattern!(
    ADDS_REMARK,
    r"^(please )?(add|put|write|note|make|leave) (an?|the) (remark|note|comment)\b"
);
pattern!(IS_REMARK, r"\b(remarks?|notes?|comments?)\b");

/// "Publish it" is the choice "published" in a list. `None` if nothing like that can be chosen, or more than one.
fn chosen_by_verb(what: &str, form: &Form, sight: &Sight) -> Option<(Thing, String)> {
    let verb = stems(what).into_iter().find(|word| word != "please")?;
    let begins = |word: &str| {
        let begin: String = verb.chars().take(5).collect();
        verb.chars().count() > 3 && (word.starts_with(&begin) || verb == word)
    };
    let is_other =
        is_new(what) || ONLY_OPENS.is_match(what) || CHANGES_TO.is_match(what) || what.contains(": ");
    let has_button = sight.things.iter().any(|thing| {
        thing.kind == "button"
            && thing.id != form.button.id
            && stems(&thing.name).first().is_some_and(|word| begins(word))
    });
    if is_other || has_button {
        return None;
    }
    let lists = form.fields.iter().filter(|field| field.kind == "list");
    let mut fits = lists.flat_map(|list| {
        let options = list.options.iter().filter(|option| {
            let words = stems(option);
            words.len() == 1 && begins(&words[0])
        });
        options.map(|option| (list.clone(), option.clone()))
    });
    fits.next().filter(|_| fits.next().is_none())
}

impl Long<'_> {
    /// Does one thing. `about` is the thing it is for, if that is known. `false` if it found no way.
    pub(super) fn act(&mut self, what: &str, about: Option<&str>) -> Result<bool, Outcome> {
        self.line = None;
        self.act_on(what, about)
    }

    /// The line it is about, if there is one. An error if there are more, and nobody said which.
    fn line_of<'s>(&self, sight: &'s Sight, name: &str) -> Result<Option<&'s Row>, ()> {
        let has_name = |row: &&Row| {
            !row.around
                && match sight.in_row(row, &["link"]) {
                    Some(link) => same(&link.name, name),
                    None => plain(&row.text).starts_with(&plain(name)),
                }
        };
        let rows: Vec<&Row> = sight.rows.iter().filter(has_name).collect();
        match (&rows[..], &self.line) {
            ([], _) => Ok(None),
            ([only], _) => Ok(Some(only)),
            (rows, Some(line)) => {
                let is_it = |row: &&&Row| row.text == *line;
                rows.iter().find(is_it).map(|row| Some(*row)).ok_or(())
            }
            (rows, None) => Ok(rows.first().copied()),
        }
    }

    /// The same as `act`, about the line that `self.line` tells.
    pub(super) fn act_on(&mut self, what: &str, about: Option<&str>) -> Result<bool, Outcome> {
        self.app.tell(what);
        self.theirs = None;
        self.trail.clear();
        self.replaced = None;
        self.is_sure = false;
        self.makes_one = false;
        // A letter needs someone it goes to.
        let is_nobody = |whom: &str| IS_NOBODY.is_match(whom) || NAMES_A_DAY.is_match(whom);
        if whom(what).is_some_and(|whom| is_nobody(&whom)) {
            return Ok(false);
        }
        self.go_back()?;
        let mut about = about.map(str::to_owned);
        if TICK.is_match(what) && about.is_none() {
            self.go_to(what)?;
            let sight = self.app.see()?;
            let name = |thing: &Thing| stems(thing.name.split(',').next().unwrap_or_default());
            let forms = sight.forms();
            let is_saved = |thing: &Thing| forms.iter().any(|form| form.boxes.contains(thing));
            let boxes = sight
                .things
                .iter()
                .filter(|thing| !is_saved(thing))
                .filter(|thing| thing.kind == "checkbox" && says_all(what, &name(thing)));
            if let [only] = boxes.collect::<Vec<_>>()[..] {
                about = Some(only.name.clone());
            }
        }
        let is_order = ORDERS_FOR.is_match(what);
        let makes_new = is_new(what) || REMINDS_ME.is_match(what);
        if about.is_none() && whom(what).is_none() && !makes_new && !is_order {
            about = self.locate(what)?;
            self.theirs.clone_from(&about);
        }
        if about.is_none() && whom(what).is_none() && !is_new(what) {
            about = self.look_for_named(what)?;
        }
        let has_begun = (is_new(what) || is_order) && about.is_none() && self.look_for_new(what)?;
        let sight = self.app.see()?;
        if let Some(about) = &about
            && let Some(tick) = sight
                .things
                .iter()
                .find(|thing| thing.kind == "checkbox" && thing.name == *about)
        {
            if tick.on == UNTICK.is_match(what) {
                self.push(what, &sight, tick.id)?;
            }
            self.on = Some(about.clone());
            return Ok(true);
        }
        let is_here = |about: &String| {
            sight
                .things
                .iter()
                .any(|thing| plain(&thing.name).contains(&plain(about)))
        };
        if !has_begun && !about.as_ref().is_some_and(is_here) {
            self.go_to(what)?;
        }
        if let Some(row) = row_named(what, &self.app.see()?)
            && let mut now = self.app.see()?
            && let Some(list) = now.in_row(row, &["list"]).map(|list| list.id)
        {
            for thing in now
                .things
                .iter_mut()
                .filter(|thing| thing.id == list && thing.options.is_empty())
            {
                thing.options = self.app.options(list)?;
            }
            if let Some((list, choice)) = choice_in_row(what, &now) {
                self.app.write(list, &choice)?;
                return Ok(true);
            }
        }
        if let Some((button, times)) = more_or_less(what, &self.app.see()?) {
            let sight = self.app.see()?;
            let name = sight
                .things
                .iter()
                .find(|thing| thing.id == button)
                .map(|thing| thing.name.clone());
            for n in 0..times {
                let now = self.app.see()?;
                // It has another number if the page has changed. Which of two with the same name is not sure then.
                let same: Vec<usize> = now
                    .things
                    .iter()
                    .filter(|thing| Some(&thing.name) == name.as_ref())
                    .map(|thing| thing.id)
                    .collect();
                let id = match same[..] {
                    [only] => only,
                    _ if same.contains(&button) => more_or_less(what, &now).map_or(button, |(id, _)| id),
                    _ => {
                        return if n == 0 {
                            Ok(false)
                        } else {
                            Err(Outcome::Stuck(format!("I did it only {n} times: {what}.")))
                        };
                    }
                };
                self.push(what, &now, id)?;
            }
            return Ok(true);
        }
        // Without a button or a field for the number, it would do it only once.
        if is_some_of_them(what) && !self.app.see()?.forms().iter().any(|form| !form.fields.is_empty()) {
            return Ok(false);
        }
        let has_joined = about.is_none() && !has_begun && self.begin_to_add(what)?;
        let mut way = Way {
            opened: has_joined,
            parts: self.at.iter().cloned().collect(),
            ..Way::default()
        };
        for _ in 0..MOST_CLICKS {
            if let Some(end) = self.next_click(what, &mut about, &mut way)? {
                self.on = about.filter(|_| end);
                return Ok(end);
            }
        }
        Ok(false)
    }

    /// One more click towards it. Tells whether it worked once there is nothing more to do.
    pub(super) fn next_click(
        &mut self,
        what: &str,
        about: &mut Option<String>,
        way: &mut Way,
    ) -> Result<Option<bool>, Outcome> {
        let sight = self.app.see()?;
        let screen = sight.shown();
        let may = |thing: &&Thing| {
            thing.kind != "button" || may_press(&thing.name, what) && !is_new_one(&thing.name, what)
        };
        let things: Vec<&Thing> = sight.things.iter().filter(may).collect();
        let forms = sight.forms();
        // Something new starts with the button for it, and not with something of the same name.
        if is_new(what) && !way.opened && forms.iter().all(|form| is_taken(what, form)) {
            let said = stems(what);
            let is_for_it = |thing: &&&Thing| {
                begins(&thing.name, &said) && !way.tried.contains(&(screen.clone(), thing.id))
            };
            if let Some(start) = things.iter().find(is_for_it) {
                way.tried.insert((screen, start.id));
                way.did.push(format!("click {}", start.name));
                self.push(what, &sight, start.id)?;
                way.opened = true;
                return Ok(None);
            }
        }
        let is_about = |thing: &Thing| about.as_ref().is_some_and(|about| same(&thing.name, about));
        // What you name exactly comes first.
        if !things.iter().any(|thing| is_about(thing)) && whom(what).is_none() {
            let said = format!(" {} ", plain(what));
            let is_said = |link: &&Thing| said.contains(&format!(" {} ", plain(&link.name)));
            let mut named: Vec<&Thing> = sight.links().filter(is_said).collect();
            named.sort_by_key(|link| std::cmp::Reverse(link.name.len()));
            // "Tim's answer" is about Tim Novak, if there is no other Tim.
            let names = big_words(what);
            let has_name = |link: &&Thing| {
                let link = plain(&link.name);
                link.split(' ').any(|word| names.iter().any(|name| name == word))
            };
            let mut with_name = sight.links().filter(has_name);
            let only = with_name.next().filter(|_| with_name.next().is_none());
            // "Luca's job" is the one in the row with Luca.
            let mut rows = sight.rows.iter().filter(|row| !row.around).filter(|row| {
                let text = plain(&row.text);
                text.split(' ').any(|word| names.iter().any(|name| name == word))
            });
            let row = rows.next().filter(|_| rows.next().is_none());
            let is_list = sight.section(what).is_some();
            let in_row = row
                .filter(|_| is_list)
                .and_then(|row| sight.in_row(row, &["link"]));
            // A card has its name on top.
            let is_card =
                |row: &&Row| row.text.contains(" | ") && sight.in_row(row, &["link", "checkbox"]).is_none();
            let card = row.filter(is_card).and_then(|row| row.text.split(" | ").next());
            // "The repair of the shutter" is the only one that says "shutter".
            let by_words = || {
                let part = sight
                    .section(what)
                    .filter(|part| Some(&part.name) == self.at.as_ref())?;
                let here = stems(&format!("{} {}", part.name, sight.title()));
                let mut words = telling(CHANGES_TO.split(what).next().unwrap_or(what));
                let verb = stems(what).first().cloned();
                words.retain(|word| !here.contains(word) && Some(word) != verb.as_ref());
                let has_link = |row: &&Row| !row.around && sight.in_row(row, &["link"]).is_some();
                let row = says_most(sight.rows.iter().filter(has_link), &words)?;
                sight.in_row(row, &["link"])
            };
            let said = stems(what);
            let is_added = ADDS.is_match(what)
                && things
                    .iter()
                    .any(|thing| thing.kind == "button" && begins(&thing.name, &said));
            let by_words = if is_new(what) || is_added {
                None
            } else {
                by_words()
            };
            // Another line can begin with the same name, so it keeps all of this one.
            if let Some(link) = named.first().copied().or(only) {
                *about = Some(link.name.clone());
            } else if let Some(link) = in_row.or(by_words) {
                self.line = sight.row_of(link.id).map(|row| row.text.clone());
                *about = Some(link.name.clone());
            } else if let Some(name) = card.filter(|name| !name.trim().is_empty()) {
                self.line = row.map(|row| row.text.clone());
                *about = Some(name.trim().to_owned());
            }
        }
        // The page that opened when its line was clicked is its own, whatever it is called.
        let is_its_page = |about: &String| {
            let is_list = || sight.links().any(|link| same(&link.name, about));
            same(sight.title(), about) || way.has_opened(about) && !way.opened && !is_list()
        };
        let has_title = about.as_ref().is_some_and(is_its_page);
        if let Some(name) = about
            .as_ref()
            .filter(|about| !way.opened && !way.has_opened(about))
        {
            let in_name =
                |thing: &&&Thing| thing.kind == "button" && plain(&thing.name).contains(&plain(name));
            let link = things
                .iter()
                .find(|thing| thing.kind == "link" && same(&thing.name, name));
            // On its own page the name can be there more than once.
            let line = if has_title {
                Ok(None)
            } else {
                self.line_of(&sight, name)
            };
            let Ok(line) = line else {
                return Ok(Some(false));
            };
            let link = line
                .and_then(|line| sight.in_row(line, &["link"]))
                .and_then(|link| things.iter().find(|thing| thing.id == link.id))
                .or(link);
            if let (Some(link), None, false) = (link, things.iter().find(in_name), has_title) {
                way.did.push(format!("click {}", link.name));
                // The name can be written in another way there.
                *about = Some(link.name.clone());
                self.push(what, &sight, link.id)?;
                return Ok(None);
            }
        }
        let was_opened = way.opened || about.as_ref().is_some_and(|about| way.has_opened(about));
        if let Some(sent) = self.use_form(what, &forms, &sight, was_opened, way)? {
            return Ok(Some(sent));
        }
        // A button that says just what you said.
        let is_in_form = |thing: &Thing| {
            forms.iter().any(|form| {
                form.button.id == thing.id || form.fields.iter().chain(&form.boxes).any(|f| f.id == thing.id)
            })
        };
        let is_tried = |way: &Way, id| way.tried.contains(&(screen.clone(), id));
        let is_button =
            |thing: &&&Thing| thing.kind == "button" && !is_tried(way, thing.id) && !is_in_form(thing);
        let said = things.iter().filter(is_button).filter(|button| {
            if leads_back(&button.name, what) {
                return false;
            }
            if sets_it_so(&button.name, what) {
                return true;
            }
            // "Decline: Tom Berger" is said with "decline Tom's request".
            let mut words = stems(&button.name);
            let its = about.as_ref().map(|about| stems(about)).unwrap_or_default();
            if words.iter().any(|word| !its.contains(word) && !is_little(word)) {
                words.retain(|word| !its.contains(word));
            }
            says_all(what, &words)
        });
        let begins_so =
            |row: &&Row, about: &String| !row.around && plain(&row.text).starts_with(&plain(about));
        let in_list = about
            .as_ref()
            .filter(|about| !has_title && !way.has_opened(about));
        let Ok(line) = in_list.map(|about| self.line_of(&sight, about)).transpose() else {
            return Ok(Some(false));
        };
        let has_twins = self.line.is_some()
            && in_list
                .as_ref()
                .is_some_and(|about| sight.rows.iter().filter(|row| begins_so(row, about)).count() > 1);
        let row = line.flatten().or_else(|| {
            let about = about.as_ref()?;
            sight.rows.iter().find(|row| begins_so(row, about))
        });
        let is_mine = |button: &&&Thing| {
            let named = |about: &String| plain(&button.name).contains(&plain(about));
            row.is_some_and(|row| row.ids.contains(&button.id))
                || !has_twins && about.as_ref().is_none_or(named)
                || has_title
        };
        // "Star Oslo" is not for the star on the page of Rome.
        let is_right_page = |button: &&&Thing| {
            let (button, here) = (stems(&button.name), stems(&screen));
            let mut others = stems(what);
            others.retain(|word| !is_little(word) && !button.contains(word));
            about.is_some() || others.is_empty() || others.iter().any(|word| here.contains(word))
        };
        let mut mine: Vec<&&Thing> = said.filter(is_mine).filter(is_right_page).collect();
        // "Extend by a week" is for "extend the loan", if no other button there begins like that.
        let is_in_line = |button: &Thing| has_title || row.is_some_and(|row| row.ids.contains(&button.id));
        if let (true, true, Some(verb)) = (mine.is_empty(), has_title || row.is_some(), stems(what).first()) {
            // "Give it to Lea" is not "Give up".
            let said = plain(what);
            let is_other = |name: &str| {
                let after = plain(name).split(' ').nth(1).map(str::to_owned);
                after
                    .is_some_and(|word| PARTICLE.is_match(&word) && !said.split(' ').any(|said| said == word))
            };
            let begins =
                |button: &&&Thing| stems(&button.name).first() == Some(verb) && !is_other(&button.name);
            let mut begin = things
                .iter()
                .filter(is_button)
                .filter(begins)
                .filter(|button| is_in_line(button));
            mine.extend(begin.next().filter(|_| begin.next().is_none()));
        }
        if let Some(first) = mine.first().filter(|_| mine.len() == 1 || row.is_some()) {
            let longest = mine.iter().map(|button| button.name.len()).max();
            let button = mine
                .iter()
                .find(|button| Some(button.name.len()) == longest)
                .unwrap_or(first);
            if GOES_AWAY.is_match(&button.name) && !has_title && !speaks_of(what, &button.name, &sight) {
                return Ok(Some(false));
            }
            self.push(what, &sight, button.id)?;
            let now = self.app.see()?;
            if let Some(yes) = says_yes(what, &sight, &now) {
                self.app.press(yes)?;
                return Ok(Some(true));
            }
            let is_gone = !now.things.iter().any(|thing| thing.name == button.name);
            let is_over = is_gone && now.title() == sight.title() && !OPENS.is_match(&button.name);
            if now.forms().len() > forms.len() && !is_over {
                way.opened = true;
                way.did.push(format!("click {}", button.name));
                return Ok(None);
            }
            return Ok(Some(true));
        }
        let people = whom(what);
        // To tell someone, the way goes to a new message.
        if people.is_some() && !way.opened {
            let begin = things.iter().find(|thing| {
                let is_one = BEGINS_ONE.is_match(&thing.name) && !sight.is_around(thing.id);
                is_one && !is_tried(way, thing.id)
            });
            let mail = sight.mail().filter(|part| way.parts.insert(part.name.clone()));
            if let Some(next) = begin.copied().or(mail) {
                way.tried.insert((screen, next.id));
                way.did.push(format!("click {}", next.name));
                self.push(what, &sight, next.id)?;
                way.opened = begin.is_some();
                if begin.is_none() {
                    self.at = Some(next.name.clone());
                }
                return Ok(None);
            }
        }
        let is_about_other = |thing: &Thing| {
            // "Tell Lea about Marco" does not go to Marco.
            let name = plain(&thing.name);
            let is_person = |people: &String| {
                name.split(' ')
                    .any(|word| people.split(' ').any(|person| person == word))
            };
            thing.kind == "link"
                && plain(what).contains(&name)
                && people.as_ref().is_some_and(|p| !is_person(p))
        };
        let is_way_out = |thing: &Thing| {
            thing.kind == "button"
                && IS_WAY_OUT.is_match(&thing.name)
                && !plain(what).contains(&plain(&thing.name))
        };
        let mut left = things.clone();
        left.retain(|thing| {
            !is_about_other(thing) && !is_tried(way, thing.id) && !is_in_form(thing) && !is_way_out(thing)
        });
        if left.is_empty() || way.guesses > MOST_GUESSES {
            return Ok(Some(false));
        }
        let numbers: Vec<String> = left.iter().map(|thing| thing.id.to_string()).collect();
        let done = if way.did.is_empty() {
            " nothing".into()
        } else {
            format!("\n{}", way.did.join("\n"))
        };
        let prompt = format!("Do: {what}\nDone:{done}\nScreen:\n{screen}");
        let grammar = format!(
            "root ::= \"click \" ({})",
            one_of(numbers.iter().map(String::as_str))
        );
        let said = self.app.say(Lesson::Step, &prompt, &grammar)?;
        let id = said.rsplit(' ').next().and_then(|id| id.parse::<usize>().ok());
        let Some(thing) = left.iter().find(|thing| Some(thing.id) == id) else {
            return Ok(Some(false));
        };
        if let Some(about) = about
            .as_ref()
            .filter(|about| way.has_opened(about) && sight.is_around(thing.id))
        {
            // It was the wrong one with this name.
            if self.is_elsewhere(about, &mut way.parts)? {
                way.did.clear();
                way.opened = false;
                return Ok(None);
            }
            return Ok(Some(false));
        }
        way.tried.insert((screen, thing.id));
        if thing.kind == "button"
            && GOES_AWAY.is_match(&thing.name)
            && !has_title
            && !speaks_of(what, &thing.name, &sight)
        {
            return Ok(Some(false));
        }
        if thing.kind == "button"
            && !self.is_for(
                Lesson::Press,
                what,
                &format!("Screen: {}\nPress: {}", sight.title(), thing.name),
            )?
        {
            way.guesses += 0.5;
            return Ok(None);
        }
        if thing.kind == "link" {
            way.guesses += 1.0;
        }
        if sight.is_around(thing.id) {
            self.at = Some(thing.name.clone());
        }
        way.did.push(format!("click {}", thing.name));
        self.push(what, &sight, thing.id)?;
        way.opened = thing.kind == "button";
        let names = |forms: &[Form]| forms.first().map(Form::names);
        let after = names(&self.app.see()?.forms());
        // Something is only told once it is sent.
        if people.is_some() && !SENDS_IT.is_match(&thing.name) {
            return Ok(None);
        }
        let is_done = thing.kind == "checkbox"
            || thing.kind == "button"
                && !ONLY_OPENS.is_match(&thing.name)
                // "Timetable" on the page of a lesson goes back there, and does nothing.
                && sight.part(&thing.name).is_none()
                && (after.is_none() || after == names(&forms));
        Ok(is_done.then_some(true))
    }

    /// Clicks on this for a step. Asks you before it changes something that does not look like what you said.
    fn push(&mut self, what: &str, sight: &Sight, id: usize) -> Result<(), Outcome> {
        let Some(thing) = sight.things.iter().find(|thing| thing.id == id) else {
            return self.app.press(id);
        };
        let row = sight.row_of(id).map_or(String::new(), Row::full);
        let is_in_form = || sight.forms().iter().any(|form| form.button.id == id);
        let makes_one = |name: &str| IS_FOR_NEW.is_match(name);
        let only_opens = |name: &str| OPENS.is_match(name) || ONLY_OPENS.is_match(name) || makes_one(name);
        let is_way = !is_in_form() && sight.part(&thing.name).is_some_and(|part| part.id != id);
        if thing.kind == "link" || is_way || only_opens(&thing.name) && !is_in_form() {
            self.trail += &format!("\n{}\n{row}", thing.name);
            self.makes_one |= makes_one(&thing.name);
            self.app.changes();
            return self.app.press(id);
        }
        // Letters are always shown to you before they are sent.
        if self.is_sure || whom(what).is_some() {
            return self.app.press(id);
        }
        let mut shown = format!("{}\n{}\n{row}\n{}", self.trail, sight.text(), thing.name);
        for field in &sight.things {
            shown += &format!("\n{}", field.value);
        }
        // An empty form can have a day or a choice in it too.
        let was_there = !self.trail.is_empty() && !self.makes_one && !makes_one(sight.title());
        let why = doubt(&Change {
            request: &self.request,
            plan: &self.plan,
            what,
            shown: &shown,
            lines: &self.lines,
            replaced: self.replaced.as_deref().filter(|_| was_there),
        });
        if let Some(why) = why {
            let (name, title) = (&thing.name, sight.title());
            self.app
                .sure(&format!("press \"{name}\" on \"{title}\" to {what}"), &why)?;
            self.is_sure = true;
            // It may look different after your answer.
            let now = self.app.see()?;
            let is_same = |other: &&Thing| other.id == id && other.name == thing.name;
            if now.title() != sight.title() || !now.things.iter().any(|other| is_same(&other)) {
                return Err(Outcome::Stuck(
                    "The page changed while I asked you, so I did nothing.".into(),
                ));
            }
        }
        self.app.press(id)
    }

    fn is_for(&mut self, lesson: Lesson, what: &str, question: &str) -> Result<bool, Outcome> {
        let grammar = format!("root ::= {}", one_of(["yes", "no"]));
        let said = self
            .app
            .say(lesson, &format!("Do: {what}\n{question}"), &grammar)?;
        Ok(said == "yes")
    }

    /// Fills in the form for this, if there is one, and sends it. `None` if there is none.
    fn use_form(
        &mut self,
        what: &str,
        forms: &[Form],
        sight: &Sight,
        was_opened: bool,
        way: &mut Way,
    ) -> Result<Option<bool>, Outcome> {
        let people = whom(what);
        if people.is_none() && was_opened {
            for form in forms.iter().filter(|form| may_press(&form.button.name, what)) {
                let mut form = form.clone();
                for field in &mut form.fields {
                    if field.kind == "list" && field.options.is_empty() {
                        field.options = self.app.options(field.id)?;
                    }
                }
                let Some((list, choice)) = chosen_by_verb(what, &form, sight) else {
                    continue;
                };
                // "Confirm it for 9 January" changes the day too.
                let day = calendar::said(what, what, self.today).filter(|_| NAMES_A_DAY.is_match(what));
                let day = day.map(|day| format!("{:04}-{:02}-{:02}", day.year, day.month, day.day));
                let is_other_day =
                    |field: &Thing| field.format == "date" && Some(&field.value) != day.as_ref();
                if day.is_some() && form.fields.iter().any(is_other_day) {
                    continue;
                }
                if list.value == choice {
                    return Ok(Some(true));
                }
                self.replaced = Some(format!("{}: {}", list.name, list.value));
                self.app.write(list.id, &choice)?;
                let after = self.app.see()?;
                let now = after.forms().into_iter().find(|now| now.key() == form.key());
                let Some(now) = now else {
                    return Ok(Some(false));
                };
                self.push(what, &after, now.button.id)?;
                return Ok(Some(true));
            }
        }
        if GOES_AWAY.is_match(what) && people.is_none() {
            return Ok(None);
        }
        for form in forms {
            if is_taken(what, form) || way.filled.contains(&form.key()) || !may_press(&form.button.name, what)
            {
                continue;
            }
            // What you tell someone goes into a letter, not into any form.
            if people.is_some() && !form.fields.iter().any(|field| IS_MESSAGE.is_match(&field.name)) {
                continue;
            }
            let names = stems(&format!("{} {}", form.names(), form.button.name));
            let is_named = stems(what)
                .iter()
                .any(|word| word.len() > 3 && names.contains(word));
            let is_only = forms.len() == 1;
            let is_in_part = sight
                .section(what)
                .is_some_and(|part| Some(&part.name) == self.at.as_ref());
            let is_clear = is_named || is_only && (was_opened || ADDS.is_match(what) && is_in_part);
            let question = format!(
                "Screen: {}\nForm: {} [{}]",
                sight.title(),
                form.names(),
                form.button.name
            );
            let is_it = is_clear
                || (!way.did.is_empty() || MAKES.is_match(what))
                    && self.is_for(Lesson::Belongs, what, &question)?;
            if !is_it {
                continue;
            }
            if TICK.is_match(what)
                && people.is_none()
                && (was_opened || !is_someone_else(what, sight))
                && let Some(tick) = form.boxes.iter().find(|tick| says_all(what, &stems(&tick.name)))
            {
                let wants = !UNTICK.is_match(what) && !IS_NOT.is_match(what);
                if tick.on != wants {
                    self.app.press(tick.id)?;
                    let after = self.app.see()?;
                    let now = after.forms();
                    let Some(now) = now.iter().find(|now| now.key() == form.key()) else {
                        return Ok(Some(false));
                    };
                    self.push(what, &after, now.button.id)?;
                }
                return Ok(Some(true));
            }
            let is_filled = form
                .fields
                .iter()
                .any(|field| field.kind == "field" && !field.value.trim().is_empty());
            if is_filled
                && people.is_none()
                && !is_new(what)
                && is_someone_else(what, sight)
                && self.theirs.as_deref() != Some(sight.title())
            {
                continue;
            }
            if is_already(what, form) && people.is_none() {
                return Ok(Some(true));
            }
            way.filled.insert(form.key());
            // It is on that day already.
            if people.is_none() && self.is_on_that_day(what, form) {
                return Ok(Some(true));
            }
            if !self.fill(what, form, people.as_deref())? {
                continue;
            }
            let after = self.app.see()?;
            let now = after.forms().into_iter().find(|now| now.key() == form.key());
            let Some(now) = now else {
                return Ok(Some(false));
            };
            let is_empty = |field: &Thing| IS_MESSAGE.is_match(&field.name) && field.value.trim().is_empty();
            if people.is_some() && now.fields.iter().any(is_empty) {
                return Ok(Some(false));
            }
            self.push(what, &after, now.button.id)?;
            if is_new(what) && people.is_none() {
                self.see_that_it_is_taken(what, &now)?;
            }
            return Ok(Some(true));
        }
        Ok(None)
    }

    /// If the form for something new still stands there as it was, something is missing in it.
    fn see_that_it_is_taken(&mut self, what: &str, sent: &Form) -> Result<(), Outcome> {
        let left = |sight: &Sight, sent: &Form| {
            let mut forms = sight.forms().into_iter();
            forms.find(|form| form.key() == sent.key() && form.fields == sent.fields)
        };
        let sight = self.app.see()?;
        let Some(form) = left(&sight, sent) else {
            return Ok(());
        };
        // "A talk for the garden club": that may be what it wants to know first.
        let first = form.fields.iter().find(|field| field.kind == "field");
        let is_open = |field: &&Thing| field.format.is_empty() && field.value.trim().is_empty();
        if let (Some(field), Some(whom)) = (first.filter(is_open), FOR_WHOM.captures(what)) {
            self.app.write(field.id, &first_big(whom[1].trim()))?;
            let sight = self.app.see()?;
            let now = sight.forms().into_iter().find(|now| now.key() == sent.key());
            let now = now.ok_or_else(|| Outcome::Stuck("The form changed while I filled it in.".into()))?;
            self.push(what, &sight, now.button.id)?;
            if left(&self.app.see()?, &now).is_none() {
                return Ok(());
            }
        }
        let title = sight.title();
        Err(Outcome::Stuck(format!(
            "I filled in \"{title}\", but it was not taken: {what}."
        )))
    }

    /// Puts everything you said into the fields for it. `false` if there was nothing for them.
    fn fill(&mut self, what: &str, form: &Form, people: Option<&str>) -> Result<bool, Outcome> {
        let mut has_written = false;
        let mut used: Vec<String> = vec![];
        // Choices that you did not name.
        let mut guessed: Vec<(Thing, String)> = vec![];
        // "Add a remark to the stay: Fjord is broken" goes into the remark, and no list changes to "Fjord".
        let is_remark = |field: &&Thing| {
            field.kind == "field" && field.format.is_empty() && IS_REMARK.is_match(&field.name)
        };
        let remarks: Vec<&Thing> = form.fields.iter().filter(is_remark).collect();
        if let (true, None, [remark]) = (ADDS_REMARK.is_match(what), people, &remarks[..])
            && let Some((_, text)) = what.split_once(": ").filter(|_| remark.value.trim().is_empty())
        {
            self.app.write(remark.id, &first_big(text.trim()))?;
            return Ok(true);
        }
        for field in &form.fields {
            let mut field = field.clone();
            if field.kind == "list" && field.options.is_empty() {
                let sight = self.app.see()?;
                let list = sight
                    .things
                    .iter()
                    .find(|thing| thing.kind == "list" && thing.name == field.name);
                if let Some(list) = list {
                    field.options = self.app.options(list.id)?;
                }
                if field.options.is_empty() {
                    continue;
                }
            }
            let field = &field;
            let is_left = field.kind == "field" && field.format.is_empty() && field.value.trim().is_empty();
            if !takes_day(what, &form.fields, field) {
                continue;
            }
            let days: Vec<&Thing> = form
                .fields
                .iter()
                .filter(|field| field.format == "date")
                .collect();
            let text = match (&days[..], from_to(what, self.today)) {
                ([first, _], Some([begin, end])) if field.format == "date" => {
                    Some(if first.id == field.id { begin } else { end })
                }
                _ => self.text_for(what, form, field, people)?,
            };
            let rest = content(what).filter(|rest| is_left && people.is_none() && !used.contains(rest));
            // What is there already is no answer.
            let text = text.filter(|text| *text != field.value);
            let maker = MADE_BY
                .captures(what)
                .filter(|_| is_left && IS_MAKER.is_match(&field.name));
            let text = text.or_else(|| maker.map(|by| by[1].to_owned()));
            let Some(text) = text.or_else(|| place_for(what, field)).or(rest) else {
                continue;
            };
            // A number that you said once is for one field.
            let is_number = text.parse::<f64>().is_ok();
            // "To 60 butter rolls": the 60 is in its field already, and the rest says what they are.
            let is_that =
                CHANGES.is_match(what) && goes_to(what).is_some_and(|to| plain(&to) == plain(&text));
            let has_number = |number: regex::Match| used.iter().any(|text| text == number.as_str());
            if is_that && is_left && super::FIGURE.find_iter(&text).any(has_number) {
                continue;
            }
            let said = digits(what);
            let times = super::FIGURE
                .find_iter(&said)
                .filter(|number| number.as_str() == text)
                .count();
            if is_number && used.contains(&text) && times < 2 {
                continue;
            }
            used.push(text.clone());
            let names_it = || {
                let words = stems(&format!("{} {text}", field.name));
                stems(what)
                    .iter()
                    .any(|word| !is_little(word) && words.contains(word))
            };
            if field.kind == "list" && !field.value.is_empty() && !is_new(what) && !names_it() {
                guessed.push((field.clone(), text));
                continue;
            }
            if text == field.value || !may_replace_with(what, field, &text) {
                continue;
            }
            let sight = self.app.see()?;
            let same = |thing: &&Thing| thing.kind == field.kind && thing.name == field.name;
            if let Some(field) = sight.things.iter().find(same) {
                if !field.value.trim().is_empty() {
                    self.replaced = Some(format!("{}: {}", field.name, field.value));
                }
                self.app.write(field.id, &text)?;
                has_written = true;
            }
        }
        // If there is nothing else to fill in, it is meant.
        for (field, text) in guessed.into_iter().filter(|_| !has_written) {
            let sight = self.app.see()?;
            let same = |thing: &&Thing| thing.kind == field.kind && thing.name == field.name;
            if let Some(field) = sight.things.iter().find(same) {
                if !field.value.trim().is_empty() {
                    self.replaced = Some(format!("{}: {}", field.name, field.value));
                }
                self.app.write(field.id, &text)?;
                has_written = true;
                break;
            }
        }
        // "Add that he is allergic to nuts": there is only one place for it.
        let is_open = |field: &&Thing| {
            field.kind == "field" && field.format.is_empty() && field.value.trim().is_empty()
        };
        let mut open = form.fields.iter().filter(is_open);
        if let (false, None, Some(says), Some(field), None) = (
            has_written,
            people,
            ADDS_THAT.captures(what),
            open.next(),
            open.next(),
        ) {
            self.app.write(field.id, &first_big(&says[1]))?;
            has_written = true;
        }
        Ok(has_written)
    }

    /// Is the only thing you want to have a day, and is it there already?
    fn is_on_that_day(&self, what: &str, form: &Form) -> bool {
        let mut days = form.fields.iter().filter(|field| field.format == "date");
        let (Some(field), None) = (days.next(), days.next()) else {
            return false;
        };
        let is_only = NAMES_A_DAY.find_iter(what).count() == 1 && ENDS_WITH_DAY.is_match(what);
        let day = calendar::said(what, what, self.today)
            .filter(|_| is_only && !is_new(what) && !HOUR.is_match(what));
        day.is_some_and(|day| field.value == format!("{:04}-{:02}-{:02}", day.year, day.month, day.day))
    }

    /// What goes into this field. `None` if it stays as it is.
    fn text_for(
        &mut self,
        what: &str,
        form: &Form,
        field: &Thing,
        people: Option<&str>,
    ) -> Result<Option<String>, Outcome> {
        if field.kind == "list" {
            let said = field
                .options
                .iter()
                .filter(|option| !telling(option).is_empty() && has_all(what, &telling(option)));
            if let [only] = said.collect::<Vec<_>>()[..] {
                return Ok(Some(only.clone()));
            }
            // "Give Ada's desk to Ben" has two names.
            let to = || goes_to(what).and_then(|to| named(&field.options, &format!("to {to}")));
            if let Some(only) = named(&field.options, what).or_else(to) {
                return Ok(Some(only));
            }
        }
        let (is_date, is_time) = (field.format == "date", field.format == "time");
        if is_date && !NAMES_A_DAY.is_match(what) || is_time && !HOUR.is_match(what) {
            return Ok(None);
        }
        // One day, and one field for a day: the calendar knows which it is.
        if is_date
            && form.fields.iter().filter(|field| field.format == "date").count() == 1
            && NAMES_A_DAY.find_iter(what).count() == 1
            && !LATER.is_match(what)
            && let Some(day) = calendar::said(what, what, self.today)
        {
            return Ok(Some(format!("{:04}-{:02}-{:02}", day.year, day.month, day.day)));
        }
        // There is only one time in it, and one field for a time.
        if is_time && form.fields.iter().filter(|field| field.format == "time").count() == 1 {
            let mut hours = HOUR.captures_iter(what);
            if let (Some(hour), None) = (hours.next(), hours.next()) {
                return Ok(Some(format!("{:0>2}:{}", &hour[1], &hour[2])));
            }
        }
        let (grammar, like) = if is_date {
            let day = r#""keep" | ("19" | "20") [0-9][0-9] "-" [0-1][0-9] "-" [0-3][0-9]"#;
            (day.to_owned(), " Write it like 2027-01-31.")
        } else if is_time {
            (
                r#""keep" | [0-2][0-9] ":" [0-5][0-9]"#.to_owned(),
                " Write it like 18:30.",
            )
        } else if field.kind == "list" {
            (
                format!("\"keep\" | {}", one_of(field.options.iter().map(String::as_str))),
                "",
            )
        } else {
            ("[^\\n]{1,300}".to_owned(), "")
        };
        let now = if field.value.is_empty() {
            "empty".into()
        } else {
            format!("\"{}\"", field.value)
        };
        let question = format!("What goes into \"{}\"? Now it is {now}.{like}", field.name);
        let prompt = format!("Do: {what}\nForm: {}\n{question}", form.names());
        let said = self
            .app
            .say(Lesson::Form, &prompt, &format!("root ::= {grammar}"))?;
        let mut text = Some(said).filter(|said| !said.eq_ignore_ascii_case("keep"));
        if field.kind == "field"
            && !is_date
            && !is_time
            && text
                .as_ref()
                .is_some_and(|text| is_made_up(text, &format!("{what} {} {}", digits(what), field.value)))
        {
            let own = SAYS_WHAT
                .captures(what)
                .filter(|_| IS_MESSAGE.is_match(&field.name));
            text = own.map(|own| first_big(&own[1]));
        }
        let is_open = people.is_some() && text.is_none() && field.value.trim().is_empty();
        if is_open && IS_MESSAGE.is_match(&field.name) {
            text = SAYS_WHAT.captures(what).map(|own| first_big(&own[1]));
        }
        // The day or the hour may not get lost on the way.
        let about = ABOUT
            .captures(what)
            .filter(|_| people.is_some() && IS_MESSAGE.is_match(&field.name));
        if let (Some(about), Some(said)) = (about, &text)
            && !super::FIGURE
                .find_iter(&about[1])
                .all(|number| said.contains(number.as_str()))
        {
            text = Some(first_big(&about[1]));
        }
        if let (true, Some(people)) = (IS_RECIPIENT.is_match(&field.name), people) {
            let is_one = |text: &str| {
                let text = plain(text);
                text.split(' ')
                    .any(|word| word.chars().count() > 1 && people.split(' ').any(|p| p == word))
            };
            if !is_one(text.as_deref().unwrap_or(&field.value)) {
                text = Some(people.split(' ').map(first_big).collect::<Vec<_>>().join(" "));
            }
        }
        Ok(text)
    }

    /// "Add Ruben Haas to the Beginners": opens the form for someone new where the list says who is a beginner.
    fn begin_to_add(&mut self, what: &str) -> Result<bool, Outcome> {
        let Some(joins) = JOINS.captures(what) else {
            return Ok(false);
        };
        let group = stems(&joins[1]);
        let parts: Vec<String> = self.app.see()?.parts().map(|part| part.name.clone()).collect();
        for part in parts {
            let Some(id) = self.app.see()?.part(&part).map(|part| part.id) else {
                continue;
            };
            self.app.press(id)?;
            let sight = self.app.see()?;
            let mut new = sight.things.iter().filter(|thing| {
                thing.kind == "button" && !sight.is_around(thing.id) && IS_FOR_NEW.is_match(&thing.name)
            });
            let says_group = |row: &Row| {
                let mut cells = row.text.split(" | ");
                let is_group = cells.next().is_some_and(|name| stems(name) == group);
                !row.around && !is_group && cells.any(|cell| has_all(cell, &group))
            };
            if let (Some(new), None) = (new.next(), new.next())
                && sight.rows.iter().any(says_group)
            {
                self.app.press(new.id)?;
                self.at = Some(part);
                return Ok(self.app.see()?.forms().len() > sight.forms().len());
            }
        }
        self.go_back()?;
        Ok(false)
    }

    /// Goes to the part that has a button for something new of this kind. `false` if there is none.
    fn look_for_new(&mut self, what: &str) -> Result<bool, Outcome> {
        // "Create a booking: Lena, room 102" is about a booking.
        let kind = what.split([':', ',']).next().unwrap_or(what);
        let kind = kind.split(" for ").next().unwrap_or(kind);
        let said = stems(kind);
        let has_it = |sight: &Sight| {
            let mut buttons = sight.things.iter().filter(|thing| thing.kind == "button");
            buttons.any(|thing| begins(&thing.name, &said))
        };
        let sight = self.app.see()?;
        if has_it(&sight) {
            return Ok(true);
        }
        let start = self.at.clone();
        let parts: Vec<String> = sight.parts().map(|part| part.name.clone()).collect();
        for part in parts {
            let Some(id) = self.app.see()?.part(&part).map(|part| part.id) else {
                continue;
            };
            self.app.press(id)?;
            if has_it(&self.app.see()?) {
                self.at = Some(part);
                return Ok(true);
            }
        }
        if start.is_none() {
            self.at = sight.part(sight.title()).map(|part| part.name.clone());
        }
        self.go_back()?;
        Ok(false)
    }

    /// Something with at least two of your words as its whole name, in any part of the app. Stays there.
    fn look_for_named(&mut self, what: &str) -> Result<Option<String>, Outcome> {
        // "Order the book for Sofia" is not about Sofia.
        let thing = what.rsplit_once(" for ").map_or(what, |(thing, _)| thing);
        let said = stems(thing);
        let find = |sight: &Sight| {
            let is_said = |link: &&Thing| {
                let name = stems(&link.name);
                name.len() > 1 && said.windows(name.len()).any(|words| words == name)
            };
            let links = sight.links().filter(is_said);
            links
                .max_by_key(|link| link.name.len())
                .map(|link| link.name.clone())
        };
        let sight = self.app.see()?;
        if find(&sight).is_some() || sight.section(what).is_some() {
            return Ok(None);
        }
        // What you wrote to someone is not what you name.
        let mail = sight.mail().map(|part| part.name.clone());
        let start = self.at.clone();
        let parts: Vec<String> = sight.parts().map(|part| part.name.clone()).collect();
        for part in parts {
            if Some(&part) == mail.as_ref() || Some(&part) == start.as_ref() {
                continue;
            }
            let Some(id) = self.app.see()?.part(&part).map(|part| part.id) else {
                continue;
            };
            self.app.press(id)?;
            if let Some(name) = find(&self.app.see()?) {
                self.at = Some(part);
                return Ok(Some(name));
            }
        }
        if start.is_none() {
            self.at = sight.part(sight.title()).map(|part| part.name.clone());
        }
        self.go_back()?;
        Ok(None)
    }

    /// Looks for something with this name in the other parts of the app.
    fn is_elsewhere(&mut self, name: &str, seen: &mut HashSet<String>) -> Result<bool, Outcome> {
        let parts: Vec<String> = self.app.see()?.parts().map(|part| part.name.clone()).collect();
        for part in parts {
            if !seen.insert(part.clone()) {
                continue;
            }
            let Some(id) = self.app.see()?.part(&part).map(|part| part.id) else {
                continue;
            };
            self.app.press(id)?;
            if has_link(&self.app.see()?, name) {
                self.at = Some(part);
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// Does this text have more than a few words that nobody said?
fn is_made_up(text: &str, said: &str) -> bool {
    let said = plain(said);
    let start = |word: &str| word.chars().take(4).collect::<String>();
    let text = plain(text);
    let tells = |word: &&str| word.contains(|c: char| c.is_ascii_digit()) || word.chars().count() > 3;
    let words: Vec<&str> = text.split(' ').filter(tells).collect();
    let is_new = |word: &&&str| !said.split(' ').any(|other| other.starts_with(&start(word)));
    3 * words.iter().filter(is_new).count() > words.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_chooses_the_only_one_in_a_list_that_has_it() {
        let list = ["Ada Lindqvist", "Ben Osei", "Ben Hart"].map(String::from);
        assert_eq!(
            named(&list[..2], "lend Storm Etude to Ben"),
            Some("Ben Osei".into())
        );
        assert_eq!(named(&list, "lend Storm Etude to Ben"), None);
        assert_eq!(named(&list, "lend a book to someone"), None);
        let rooms = ["Blue room", "Hall"].map(String::from);
        assert_eq!(named(&rooms, "move Emil Hart to the hall"), None);
    }

    #[test]
    fn a_choice_that_is_right_already_needs_nothing() {
        let list = |value: &str| Thing {
            kind: "list".into(),
            value: value.into(),
            ..Thing::default()
        };
        let form = |value: &str| Form {
            boxes: vec![],
            fields: vec![list("Greta"), list(value)],
            button: Thing::default(),
        };
        assert!(is_already("set Skoda Fabia to finished", &form("finished")));
        assert!(!is_already("set Skoda Fabia to finished", &form("waiting")));
        // Who does it does not say that it is done.
        assert!(!is_already("give Greta's job to Milo", &form("waiting")));
    }

    #[test]
    fn what_is_added_to_something_needs_nothing_new() {
        assert!(is_new_one(
            "New job",
            "add a remark to Luca's job that he wants lights"
        ));
        assert!(!is_new_one("New job", "create a job for Luca"));
        assert!(!is_new_one("New remark", "add a remark to Luca's job"));
        assert!(!is_new_one("Add to list", "add milk to the shopping list"));
    }

    #[test]
    fn knows_the_buttons_that_send_and_those_that_begin_a_message() {
        assert!(SENDS_IT.is_match("Send reminder") && !SENDS_IT.is_match("New message"));
        for begins in [
            "New message",
            "Compose",
            "Write a letter",
            "Send message",
            "New e-mail",
        ] {
            assert!(BEGINS_ONE.is_match(begins), "{begins}");
        }
        for other in ["New job", "Send", "Messages", "Mark as paid"] {
            assert!(!BEGINS_ONE.is_match(other), "{other}");
        }
    }

    #[test]
    fn text_that_is_there_is_only_replaced_if_you_speak_of_it() {
        let field = |name: &str, value: &str| Thing {
            kind: "field".into(),
            name: name.into(),
            value: value.into(),
            ..Thing::default()
        };
        let work = field("Work", "strange noise");
        assert!(!may_replace("set Toyota Yaris to finished", &work));
        assert!(may_replace("change the work on the Toyota to new brakes", &work));
        assert!(may_replace(
            "rename scan0012.pdf to passport.pdf",
            &field("Name", "scan0012.pdf")
        ));
        assert!(may_replace("set Toyota Yaris to finished", &field("Work", "")));
        // What comes last after "to" is the new text.
        let place = field("Place", "Kitchen");
        assert!(may_replace_with(
            "move the workshop to the large hall",
            &place,
            "Large hall"
        ));
        assert!(may_replace_with(
            "change Sofia's email to a@b.example",
            &field("E-mail", "x@y"),
            "a@b.example"
        ));
        assert!(!may_replace_with(
            "set Toyota Yaris to finished",
            &work,
            "Toyota Yaris"
        ));
        assert_eq!(
            place_for("move the workshop to the large hall", &place).as_deref(),
            Some("Large hall")
        );
        assert_eq!(place_for("move the workshop to 8 January", &place), None);
        assert_eq!(place_for("move the workshop to the large hall", &work), None);
        let day = Thing {
            format: "date".into(),
            ..field("Due", "2027-01-05")
        };
        assert!(may_replace("move it to 8 January", &day));
        assert!(may_replace("order 5 of it", &field("How many", "1")));
    }

    #[test]
    fn the_text_after_a_colon_goes_into_the_field_that_is_left() {
        let what = "create a job for Hanna Berg: winter tyres for the Volvo V60, due on 12 January";
        assert_eq!(content(what).as_deref(), Some("Winter tyres for the Volvo V60"));
        assert_eq!(content("create a job for Hanna Berg"), None);
        assert_eq!(content("add a remark to the job: urgent"), None);
    }

    #[test]
    fn the_name_of_the_app_says_where_someone_is_removed_from() {
        let link = |id: usize, name: &str| Thing {
            id,
            kind: "link".into(),
            name: name.into(),
            ..Thing::default()
        };
        let rows = vec![
            Row::around("Racket Club [1] Teams [2] Members [3] Waiting list", &[1, 2, 3]),
            Row::new("Members", &[]),
            Row::new("[4] button Remove Ida Falk", &[4]),
        ];
        let things = vec![link(1, "Teams"), link(2, "Members"), link(3, "Waiting list")];
        let sight = Sight::new(rows, things);
        let speaks = |what| speaks_of(what, "Remove Ida Falk", &sight);
        assert!(speaks("remove Ida Falk from the club"));
        // The other parts of the app are not here.
        assert!(!speaks("remove Ida Falk from the waiting list"));
        assert!(!speaks("remove Ida Falk's booking"));
    }

    #[test]
    fn a_way_back_to_the_list_is_no_result() {
        for out in ["All sheet music", "Back", "Never mind", "Cancel"] {
            assert!(IS_WAY_OUT.is_match(out), "{out}");
        }
        assert!(!IS_WAY_OUT.is_match("Allow"));
    }
}
