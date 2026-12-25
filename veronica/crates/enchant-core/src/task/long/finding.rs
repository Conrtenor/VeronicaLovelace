//! Finding out: answers to questions, and which things you mean.

use super::days::Days;
use super::doing::{big_words, names_of};
use super::sight::{Row, Sight, Thing, same, without_count};
use super::words::{self, Limit, day_written, has_all, plain, telling};
use super::{Lesson, Long, Outcome, one_of};
use crate::models::calendar::{self, Day};
use crate::models::planner::{Best, is_little, stems};
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

macro_rules! pattern {
    ($name:ident, $text:expr) => {
        static $name: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(&format!("(?i){}", $text)).expect("a pattern that is written here"));
    };
}
pattern!(QUOTED, r#": "([^"\n]*)""#);
pattern!(OWES, r"\bow(e|es|ed|ing)\b");
pattern!(
    OWES_ANYTHING,
    r"\bow(e|es|ed|ing)( us| me)?( something| anything| money)?$"
);
pattern!(
    AMOUNT,
    r"\d[\d.,]* ?(eur|usd|gbp|chf|try|tl|€|\$|£|₺)|(€|\$|£|₺) ?\d[\d.,]*"
);
pattern!(EXCEPT, r",? (?:except|but not|other than)(?: for)? ");
pattern!(UNDO, r"^(undo|restore|put back)\b");
pattern!(
    SO_MANY,
    r"^(?:the |my )?(?:first|last|next|top|newest|latest|oldest|both|\d+|two|three|four|five|six|seven|eight|nine|ten)\b"
);
pattern!(THE_ONES, r"^the ones?");
pattern!(THE, r"^(the )?");
pattern!(IS_FIELD, r#"^(\w+ ?)*: ""#);
pattern!(
    IN_A_LETTER,
    r"\b(from|in|of) (the|his|her|their|my|that|this|\w+'s) (last |new )?(e?mail|message|note|letter|recipe|invoice|text|post)\b"
);
pattern!(
    IN_SOMETHING,
    r"^(all |every )?(things?|everything|what|ingredients?|parts?)\b.* (for|from|in|of|says?|wants?|needs?|asks?)\b"
);

pattern!(
    SOMEONE_SAYS,
    r"\b(asks?|asked|asking|wants?|wanted|wrote|writes?|says?|said|suggests?|letter|e?mail|message)\b"
);

pattern!(
    WROTE_IT,
    r"\b(suggest(s|ed)?|propose[sd]?|wrote|writes?)\b|, from (?-i:[A-Z])\w+\??$|\bdoes (?-i:[A-Z])[\w-]*(?: (?-i:[A-Z])[\w-]*)? (ask|want|wish|suggest)\b"
);

pattern!(YES_OR_NO, r"^(is|are|was|were|has|have|does|do|did|can|will) ");
pattern!(SAYS_NO, r"^no(, |\.|$)");
pattern!(PLACE, r" (in|of|on|from|for|at|that|which|who|with|to) ");
pattern!(
    SAYS_MORE,
    r": | that (?:it|he|she|they|we|you|i|the|there)\b|, | because "
);
pattern!(
    DAY_SAID,
    r"\b\d{1,2}\.? (of )?(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*\b( \d{4})?"
);
pattern!(
    TIME_SAID,
    r" (at )?\d{1,2}([:.]\d\d\b( ?(am|pm))?| ?(am|pm|o['’]clock)\b)"
);
pattern!(IS_REACHED, r"@|\b0\d[\d ]{5,}|\+\d[\d ]{6,}|\b(phone|e-?mail)\b");
pattern!(WRITES_TO, r"\b(message|mail|letter|chat|write to)\b");
pattern!(DAY_OF_WEEK, r"\b(mon|tues|wednes|thurs|fri|satur|sun)day\b");
pattern!(
    ENDS_THE,
    r"^(please )?(cancel|delete|remove|erase|trash|call off|archive)\b"
);
pattern!(
    SETS_A_VALUE,
    r"^(please )?(change|set|update|correct|raise|lower|increase|reduce) "
);
pattern!(TO_WHAT, r" (to|as|into|until) ");
pattern!(
    PUTS_IN,
    r"^(please )?(add|put|write|note|make|create|leave) (an?|the) (remark|note|comment|hint|reminder|warning)\b"
);
pattern!(ALL_GONE, r"\b(out of stock|sold out|used up|run out|none left)\b");
pattern!(IS_ZERO, r"(^|[ |,])0( [a-z|]|,|$)");
pattern!(
    WHO_DID,
    r"^which (\w+) (?:has |have )?\w+ (?:the |an? |some )?([^?]+)\??$"
);

pattern!(ASKS_WHICH, r"^(who|whose|which)\b");
pattern!(IS_BUSY, r"\b(is|are) \w+ing\b");

/// More than this many pages are not looked into, one after the other.
const MOST_PAGES: usize = 15;
/// How many pages it reads for one question.
const MOST_READ: usize = 20;
/// How many lists it looks at.
const MOST_LISTS: usize = 6;

/// One of the things you mean.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Found {
    /// What to call it.
    pub name: String,
    /// All that the list says about it.
    pub text: String,
}

/// A list as it was before something was done to its lines.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct List {
    /// The part of the app it is in.
    at: Option<String>,
    title: String,
    lines: Vec<String>,
}

/// "Photos except those of the dog" as both parts.
fn split_except(what: &str) -> (&str, Option<&str>) {
    match EXCEPT.find(what) {
        Some(found) => (&what[..found.start()], Some(&what[found.end()..])),
        None => (what, None),
    }
}

/// The part with the messages, if this is about what someone asks for or writes.
pub(super) fn letters<'a>(sight: &'a Sight, what: &str) -> Option<&'a Thing> {
    sight
        .mail()
        .filter(|_| SOMEONE_SAYS.is_match(what) || WROTE_IT.is_match(what))
}

/// Does this line have a name that you said?
fn has_name(line: &str, what: &str) -> bool {
    let line = plain(line);
    let names = big_words(what);
    names.iter().any(|name| line.split(' ').any(|word| word == name))
}

/// Does this text have one of these names?
fn says_one(text: &str, names: &[String]) -> bool {
    let text = plain(text);
    text.split(' ').any(|word| names.iter().any(|name| name == word))
}

/// Does this answer speak of something in the list, though its line does not have the name that others there have?
fn is_of_another(sight: &Sight, answer: &str, names: &[String]) -> bool {
    let rows = || sight.rows.iter().filter(|row| !row.around);
    let answer = plain(answer);
    let link = sight.links().map(|link| plain(&link.name));
    let Some(link) = link
        .filter(|name| !name.is_empty())
        .find(|name| answer.contains(name))
    else {
        return false;
    };
    if says_one(&answer, names) || !rows().any(|row| says_one(&row.text, names)) {
        return false;
    }
    !rows().any(|row| plain(&row.text).contains(&link) && says_one(&row.text, names))
}

/// Is there a "not" before one of these words?
fn denies(text: &str, words: &[String]) -> bool {
    let text = plain(text);
    let all: Vec<&str> = text.split(' ').collect();
    all.iter().enumerate().any(|(i, word)| {
        let before = &all[i.saturating_sub(2)..i];
        let is_not = before.iter().any(|word| ["not", "no", "never"].contains(word));
        is_not && stems(word).iter().any(|word| words.contains(word))
    })
}

fn is_named(sight: &Sight, link: &Thing, names: &[String]) -> bool {
    says_one(sight.row_of(link.id).map_or(&link.name, |row| &row.text), names)
}

fn first_word(text: &str) -> &str {
    text.split(' ').next().unwrap_or_default()
}

impl Long<'_> {
    /// Is this line one of the things you want? From 0 to 1.
    fn fits(&mut self, line: &str, what: &str) -> Result<f64, Outcome> {
        let (what, except) = split_except(what);
        if let Some(except) = except {
            let except = THE_ONES.replace(except, first_word(what)).into_owned();
            if self.fits(line, &THE.replace(&except, ""))? > 0.5 {
                return Ok(0.0);
            }
        }
        self.app
            .likely(Lesson::Fits, &format!("They want: {what}\nLine: {line}"))
    }

    /// Opens the part of the app that has its name in this.
    pub(super) fn go_to(&mut self, what: &str) -> Result<bool, Outcome> {
        let Some(part) = self.app.see()?.section(what).cloned() else {
            return Ok(false);
        };
        self.at = Some(part.name);
        self.app.press(part.id)?;
        Ok(true)
    }

    /// Opens the part of the app where this most likely is.
    fn go_near(&mut self, goal: &str, seen: &mut HashSet<String>) -> Result<(), Outcome> {
        if self.go_to(goal)? {
            return Ok(());
        }
        let sight = self.app.see()?;
        let parts: Vec<&Thing> = sight.parts().filter(|part| !seen.contains(&part.name)).collect();
        if parts.len() < 2 {
            return Ok(());
        }
        let names: Vec<&str> = parts.iter().map(|part| part.name.as_str()).collect();
        let prompt = format!("Looking for: {goal}\nParts: {}", names.join(", "));
        let grammar = format!("root ::= {}", one_of(names.iter().copied()));
        let said = self.app.say(Lesson::Part, &prompt, &grammar)?;
        if let Some(part) = parts.iter().find(|part| part.name == said) {
            self.at = Some(said.clone());
            seen.insert(said);
            self.app.press(part.id)?;
        }
        Ok(())
    }

    /// Opens what most likely leads to it. `false` if there is nothing left to open.
    fn go_on(&mut self, goal: &str, seen: &mut HashSet<String>) -> Result<bool, Outcome> {
        let sight = self.app.see()?;
        let links = sight
            .things
            .iter()
            .filter(|thing| thing.kind == "link" && !seen.contains(&self.page_of(&sight, thing)));
        let links: Vec<&Thing> = links.collect();
        if links.is_empty() {
            return Ok(false);
        }
        let ids: Vec<usize> = links.iter().map(|link| link.id).collect();
        let numbers: Vec<String> = ids.iter().map(ToString::to_string).collect();
        let prompt = format!("Looking for: {goal}\n{}", sight.offering(&ids));
        let grammar = format!("root ::= {}", one_of(numbers.iter().map(String::as_str)));
        let said = self.app.say(Lesson::Go, &prompt, &grammar)?;
        let Some(link) = links.iter().find(|link| link.id.to_string() == said) else {
            return Ok(false);
        };
        seen.insert(self.page_of(&sight, link));
        if sight.is_around(link.id) {
            self.at = Some(link.name.clone());
        }
        self.app.press(link.id)?;
        Ok(true)
    }

    /// How it remembers that it was there.
    fn page_of(&self, sight: &Sight, link: &Thing) -> String {
        if sight.is_around(link.id) {
            return link.name.clone();
        }
        page_in(self.at.as_deref(), &link.name)
    }

    /// Goes back to the part it was in.
    pub(super) fn go_back(&mut self) -> Result<(), Outcome> {
        if let Some(at) = &self.at
            && let Some(id) = self.app.see()?.part(at).map(|part| part.id)
        {
            self.app.press(id)?;
        }
        Ok(())
    }

    /// The answer to this on the page that is open.
    fn read(&mut self, question: &str) -> Result<Option<String>, Outcome> {
        // The model that reads takes a quote for the end.
        let page = QUOTED.replace_all(&self.app.see()?.text(), ": $1").into_owned();
        self.read_in(question, page)
    }

    /// The answer to this in the text of a page.
    pub(super) fn read_in(&mut self, question: &str, page: String) -> Result<Option<String>, Outcome> {
        let answer = self.app.read(question, &page, self.today)?;
        let known = format!("{page} {question} {}", self.today.year).to_lowercase();
        // It may not make up numbers.
        let is_there = |number: &str| known.contains(number.to_lowercase().trim_end_matches(['.', ':']));
        let is_true = |answer: &String| {
            let words = answer.split(|c: char| !(c.is_alphanumeric() || "@+.:-_".contains(c)));
            let mut numbers = words.filter(|word| word.contains(|c: char| c.is_ascii_digit()));
            // "Is it paid?" can be answered with "No, it is open."
            let is_no = YES_OR_NO.is_match(question) && SAYS_NO.is_match(answer);
            !answer.is_empty() && (is_no || !words::is_none(answer)) && numbers.all(is_there)
        };
        let answer = answer
            .filter(is_true)
            .filter(|answer| !only_repeats(question, answer));
        if answer.is_some() {
            self.source = Some(page);
        }
        Ok(answer)
    }

    /// Goes to the part of the app whose list says most of these words, if one says at least two.
    /// `false` if none does, and then it stays here.
    fn look_around(&mut self, asked: &[String], seen: &HashSet<String>) -> Result<bool, Outcome> {
        let most_in = |sight: &Sight| {
            let in_row = |row: &Row| {
                let words = stems(&row.text);
                asked.iter().filter(|word| words.contains(word)).count()
            };
            let rows = sight.rows.iter().filter(|row| !row.around);
            rows.map(in_row).max().unwrap_or(0)
        };
        let sight = self.app.see()?;
        if asked.len() < 2 || most_in(&sight) > 1 {
            return Ok(most_in(&sight) > 1);
        }
        if self.at.is_none() {
            // To come back here afterwards.
            self.at = sight.part(sight.title()).map(|part| part.name.clone());
        }
        let parts: Vec<String> = sight.parts().map(|part| part.name.clone()).collect();
        let mut best: Option<(usize, String)> = None;
        for part in parts {
            if seen.contains(&part) || self.at.as_ref() == Some(&part) {
                continue;
            }
            let Some(id) = self.app.see()?.part(&part).map(|part| part.id) else {
                continue;
            };
            self.app.press(id)?;
            let most = most_in(&self.app.see()?);
            if most > best.as_ref().map_or(1, |(most, _)| *most) {
                best = Some((most, part.clone()));
            }
            if most == asked.len() {
                self.at = Some(part);
                return Ok(true);
            }
        }
        let is_found = best.is_some();
        if let Some((_, part)) = best {
            self.at = Some(part);
        }
        self.go_back()?;
        Ok(is_found)
    }

    /// Looks for the answer, on more pages if it has to. `further` if this page is where the question came from.
    pub(super) fn find(&mut self, question: &str, further: bool) -> Result<Option<String>, Outcome> {
        let mut seen = HashSet::new();
        if further {
            let sight = self.app.see()?;
            let here = sight.things.iter().filter(|thing| !sight.is_around(thing.id));
            seen.extend(here.map(|thing| self.page_of(&sight, thing)));
            seen.insert(self.at.clone().unwrap_or_else(|| sight.title().into()));
            self.go_on(question, &mut seen)?;
        } else {
            let sight = self.app.see()?;
            match letters(&sight, question) {
                Some(part) if sight.section(question).is_none() || WROTE_IT.is_match(question) => {
                    self.at = Some(part.name.clone());
                    seen.insert(part.name.clone());
                    self.app.press(part.id)?;
                }
                _ => self.go_near(question, &mut seen)?,
            }
        }
        let asked = telling(question);
        // An answer from a page that has none of your words.
        let mut maybe = None;
        // A page that is not about the one you named does not answer it, whatever it says.
        let mut names = names_of(question);
        // "Bill 904": bills are not called "Bill".
        let sight = self.app.see()?;
        names.retain(|name| !sight.parts().any(|part| stems(&part.name) == stems(name)));
        let mut came_by = String::new();
        for n in 0..MOST_READ {
            let sight = self.app.see()?;
            // Who wrote about what is no answer: the letters are.
            let is_mail = self
                .at
                .as_ref()
                .is_some_and(|at| Sight::is_mail(at) && at == sight.title());
            let has_theirs = is_mail
                && sight.links().any(|link| {
                    !seen.contains(&self.page_of(&sight, link)) && is_named(&sight, link, &names)
                });
            let is_about = names.is_empty() || says_one(&sight.text(), &names) || says_one(&came_by, &names);
            if is_about
                && !has_theirs
                && let Some(answer) = self.read(question)?
                && !is_of_another(&sight, &answer, &names)
            {
                let words = stems(&sight.text());
                if asked.is_empty() || asked.iter().any(|word| words.contains(word)) {
                    return self.make_sure(question, answer, &sight).map(Some);
                }
                maybe.get_or_insert(answer);
            }
            if n == 0 && !further && sight.section(question).is_none() {
                let is_better = self.look_around(&asked, &seen)?;
                if let Some(answer) = maybe.take_if(|_| !is_better) {
                    let sight = self.app.see()?;
                    return self.make_sure(question, answer, &sight).map(Some);
                }
            }
            let is_new = |link: &&Thing| !seen.contains(&self.page_of(&sight, link));
            if n > 0 && self.at.is_some() && !sight.links().any(|link| is_new(&link)) {
                self.go_back()?;
            }
            let sight = self.app.see()?;
            let is_new = |link: &&Thing| !seen.contains(&self.page_of(&sight, link));
            let mut best: Option<(&Thing, usize)> = None;
            for link in sight.links().filter(is_new) {
                let row = sight.row_of(link.id).map_or(&link.name, |row| &row.text);
                let words = stems(row);
                let same = words
                    .iter()
                    .filter(|word| word.len() > 2 && asked.contains(word))
                    .count();
                if same > best.map_or(0, |(_, most)| most) {
                    best = Some((link, same));
                }
            }
            // The right part of the app, but the list does not say it: look into each.
            let is_right =
                self.at.is_some() && sight.section(question).map(|part| &part.name) == self.at.as_ref();
            let next = best
                .map(|(link, _)| link)
                .or_else(|| sight.links().find(is_new).filter(|_| is_right));
            if next.is_none_or(|link| !names.is_empty() && !is_named(&sight, link, &names))
                && !names.is_empty()
                && self.go_to_name(&names, &mut seen)?
            {
                continue;
            }
            if let Some(link) = next {
                came_by = sight
                    .row_of(link.id)
                    .map(|row| row.text.clone())
                    .unwrap_or_default();
                seen.insert(self.page_of(&sight, link));
                self.app.press(link.id)?;
            } else if !self.go_on(question, &mut seen)? {
                break;
            }
        }
        match maybe {
            None => self.find_in_letters(question, &asked),
            maybe => Ok(maybe),
        }
    }

    /// The letters that say most of these words may tell what no list does.
    fn find_in_letters(&mut self, question: &str, asked: &[String]) -> Result<Option<String>, Outcome> {
        let sight = self.app.see()?;
        let Some((part, id)) = sight.mail().map(|part| (part.name.clone(), part.id)) else {
            return Ok(None);
        };
        self.app.press(id)?;
        let letters: Vec<String> = self.app.see()?.links().map(|link| link.name.clone()).collect();
        let mut best: Vec<(usize, String)> = vec![];
        for letter in letters.into_iter().take(MOST_PAGES) {
            let link = self
                .app
                .see()?
                .links()
                .find(|link| link.name == letter)
                .map(|link| link.id);
            let Some(link) = link else {
                continue;
            };
            self.app.press(link)?;
            let page = self.app.see()?.text();
            let words = stems(&page);
            let most = asked.iter().filter(|word| words.contains(word)).count();
            if most > 1 {
                best.push((most, page));
            }
            if let Some(id) = self.app.see()?.part(&part).map(|part| part.id) {
                self.app.press(id)?;
            }
        }
        best.sort_by_key(|(most, _)| std::cmp::Reverse(*most));
        for (_, page) in best {
            if let Some(answer) = self.read_in(question, page)? {
                return Ok(Some(answer));
            }
        }
        Ok(None)
    }

    /// If the answer is about something in a list, its own page says more.
    fn make_sure(&mut self, question: &str, answer: String, sight: &Sight) -> Result<String, Outcome> {
        let said = plain(&answer);
        let mut links = sight.links().filter(|link| !plain(&link.name).is_empty());
        let Some(link) = links.find(|link| said.contains(&plain(&link.name))) else {
            return Ok(answer);
        };
        self.opened = Some(link.name.clone());
        self.app.press(link.id)?;
        let more = self.read(question)?;
        self.go_back()?;
        Ok(match more {
            Some(more) if plain(&more).contains(&plain(&link.name)) => more,
            Some(more) => format!("{}: {more}", link.name),
            None => answer,
        })
    }

    /// The words that tell the things apart here. The name of the part it is in does not.
    fn words_of(&self, what: &str, sight: &Sight) -> Vec<String> {
        let here = stems(&format!(
            "{} {}",
            self.at.as_deref().unwrap_or_default(),
            sight.title()
        ));
        let mut words = telling(what);
        words.retain(|word| !here.contains(word));
        words
    }

    /// All whose day is one of those you mean. `None` if you mean no days, or no list has them.
    pub(super) fn by_days(&mut self, what: &str) -> Result<Option<Vec<Found>>, Outcome> {
        let Some(days) = Days::said(what, self.today) else {
            return Ok(None);
        };
        let start = self.app.see()?;
        let section = start.section(what).map(|part| part.name.clone());
        let mut parts: Vec<String> = section.iter().cloned().collect();
        let others = start.parts().map(|part| part.name.clone());
        parts.extend(others.filter(|part| Some(part) != section.as_ref()));
        for part in parts {
            let Some(id) = self.app.see()?.part(&part).map(|part| part.id) else {
                continue;
            };
            self.app.press(id)?;
            let sight = self.app.see()?;
            let rows = sight.rows.iter().filter(|row| !row.around && !row.ids.is_empty());
            let rows: Vec<(&Row, String)> = rows.map(|row| (row, sight.with_heads(row))).collect();
            let is_right = Some(&part) == section.as_ref();
            let has = |line: &str| {
                days.has(line, self.today)
                    .filter(|(_, by_name)| *by_name || is_right)
            };
            let here = stems(&format!("{part} {}", sight.title()));
            let fits: Vec<&(&Row, String)> = rows.iter().filter(|(_, line)| has(line).is_some()).collect();
            let Some((_, line)) = fits.first() else {
                continue;
            };
            let mut rest = days.rest(line);
            rest.retain(|word| !here.contains(word));
            // The list does not say all that you want to know.
            if rest.iter().any(|word| {
                !rows
                    .iter()
                    .any(|(_, line)| has_all(line, std::slice::from_ref(word)))
            }) {
                continue;
            }
            let is_meant = |line: &str| has(line).is_some_and(|(fits, _)| fits) && has_all(line, &rest);
            let found = fits.into_iter().filter(|(_, line)| is_meant(line));
            let found: Vec<Found> = found.map(|(row, _)| found_in(&sight, row)).collect();
            if found.is_empty() && days.is_weekday {
                continue;
            }
            self.at = Some(part);
            return Ok(Some(found));
        }
        if let Some(part) = start.part(start.title()) {
            let part = part.name.clone();
            if let Some(id) = self.app.see()?.part(&part).map(|part| part.id) {
                self.app.press(id)?;
            }
        }
        Ok(None)
    }

    /// Goes to the next part of the app that has something with one of these names that was not opened yet.
    fn go_to_name(&mut self, names: &[String], seen: &mut HashSet<String>) -> Result<bool, Outcome> {
        let parts: Vec<String> = self.app.see()?.parts().map(|part| part.name.clone()).collect();
        for part in parts {
            if self.at.as_ref() == Some(&part) {
                continue;
            }
            let Some(id) = self.app.see()?.part(&part).map(|part| part.id) else {
                continue;
            };
            self.app.press(id)?;
            let sight = self.app.see()?;
            // A line that cannot be opened is read where it is, and once is enough.
            let is_new = |row: &Row| {
                let page = sight
                    .in_row(row, &["link"])
                    .map_or(part.clone(), |link| page_in(Some(&part), &link.name));
                !row.around && !seen.contains(&page) && says_one(&row.text, names)
            };
            if sight.rows.iter().any(is_new) {
                seen.insert(part.clone());
                self.at = Some(part);
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The lines of a list that speak of this group and say this about it.
    pub(super) fn of_group(&mut self, group: &str, what: &str) -> Result<Vec<Found>, Outcome> {
        let (group, what) = (stems(group), telling(what));
        let parts: Vec<String> = self.app.see()?.parts().map(|part| part.name.clone()).collect();
        for part in parts {
            let Some(id) = self.app.see()?.part(&part).map(|part| part.id) else {
                continue;
            };
            self.app.press(id)?;
            let sight = self.app.see()?;
            let says = |row: &&Row| {
                let line = sight.with_heads(row);
                let words = stems(&line);
                !row.around && has_all(&line, &group) && what.iter().any(|word| words.contains(word))
            };
            let rows = sight.rows.iter().filter(|row| row.text.contains(" | "));
            let found: Vec<Found> = rows.filter(says).map(|row| found_in(&sight, row)).collect();
            if !found.is_empty() {
                self.at = Some(part);
                return Ok(found);
            }
        }
        Ok(vec![])
    }

    /// All things that you mean with this. `to` is where they go, so they are not there yet.
    pub(super) fn each(
        &mut self,
        what: &str,
        sure: f64,
        to: Option<&str>,
        only_one: bool,
    ) -> Result<Vec<Found>, Outcome> {
        if let Some(found) = self.by_days(what)? {
            return Ok(found);
        }
        let mut seen = HashSet::new();
        if let Some(to) = to
            && self.app.see()?.section(what).is_none()
        {
            seen.insert(to.to_owned());
        }
        self.go_near(what, &mut seen)?;
        // The best so far that it was not sure of, and where that was.
        let mut maybe: Option<(f64, Vec<Found>, Option<String>)> = None;
        let mut is_inside = false;
        for n in 0..MOST_LISTS {
            let sight = self.app.see()?;
            let rows: Vec<&Row> = sight
                .rows
                .iter()
                .filter(|row| !row.around && !row.text.is_empty() && !row.ids.is_empty())
                .filter(|row| !IS_FIELD.is_match(&row.text))
                .collect();
            let (chances, by_words) = self.judge(what, &rows, &sight, only_one)?;
            let fits = rows.iter().zip(&chances).filter(|(_, chance)| **chance > sure);
            let fits: Vec<&Row> = fits.map(|(row, _)| *row).collect();
            let best = chances.iter().copied().fold(0.0, f64::max);
            let is_section = sight.section(what).is_some();
            let found = |rows: &[&Row]| rows.iter().map(|row| found_in(&sight, row)).collect::<Vec<_>>();
            if !fits.is_empty() && !by_words && best < 0.9 && n < 4 && !is_section {
                if maybe.as_ref().is_none_or(|(chance, ..)| best > *chance) {
                    maybe = Some((best, found(&fits), self.at.clone()));
                }
                self.go_near(what, &mut seen)?;
                continue;
            }
            // "What he asks for in his mail" is not the mail, but what it says.
            let is_in = IN_A_LETTER.is_match(what) || IN_SOMETHING.is_match(what) && !is_section;
            if let ([row], true, true) = (&fits[..], is_in, n < 5)
                && let Some(link) = sight.in_row(row, &["link"])
                && seen.insert(self.page_of(&sight, link))
            {
                is_inside = true;
                self.app.press(link.id)?;
                continue;
            }
            if !fits.is_empty() {
                return Ok(found(&fits));
            }
            let least = if n > 0 && is_in && is_inside { 15 } else { 50 };
            // The heads of a table are no text.
            let is_text = |row: &&Row| {
                let is_long = row.text.chars().count() > least && !row.text.contains(" | ");
                !row.around && row.ids.is_empty() && is_long
            };
            if sight.rows.iter().any(|row| is_text(&row)) {
                let page = sight.text();
                let mut things = self.app.things(what, &page)?;
                things
                    .retain(|thing| !thing.is_empty() && page.to_lowercase().contains(&thing.to_lowercase()));
                if !things.is_empty() {
                    let found = |thing: String| Found {
                        text: thing.clone(),
                        name: thing,
                    };
                    return Ok(things.into_iter().map(found).collect());
                }
            }
            // Orders are where it says "Orders", or nowhere.
            let thing = PLACE.split(what).next().unwrap_or(what);
            let is_list = is_section && sight.section(thing).map(|part| &part.name) == self.at.as_ref();
            if is_list && !is_in && rows.iter().any(|row| sight.in_row(row, &["link"]).is_some()) {
                break;
            }
            if !self.go_on(what, &mut seen)? {
                break;
            }
        }
        let Some((_, found, at)) = maybe else {
            return Ok(vec![]);
        };
        self.at = at;
        self.go_back()?;
        Ok(found)
    }

    /// Whom these belong to, if their lines name one who is in another part of the app: letters go to people.
    pub(super) fn people_of(&mut self, all: Vec<Found>) -> Result<Vec<Found>, Outcome> {
        // "Ada Holm" is a name. "2 tents" is not.
        let is_name = |text: &str| {
            let mut words = text.split_whitespace().filter(|word| word.len() > 3);
            words.all(|word| word.starts_with(char::is_uppercase))
                && !text.contains(|c: char| c.is_ascii_digit())
        };
        if all.iter().all(|one| is_name(&one.name)) {
            return Ok(all);
        }
        let sight = self.app.see()?;
        let is_other = |part: &&Thing| Some(&part.name) != self.at.as_ref() && !Sight::is_mail(&part.name);
        let parts: Vec<String> = sight
            .parts()
            .filter(is_other)
            .map(|part| part.name.clone())
            .collect();
        let mut names: Vec<String> = vec![];
        let mut lists: Vec<(String, Vec<String>)> = vec![];
        for part in parts {
            let Some(id) = self.app.see()?.part(&part).map(|part| part.id) else {
                continue;
            };
            self.app.press(id)?;
            let links = self
                .app
                .see()?
                .links()
                .map(|link| link.name.clone())
                .collect::<Vec<_>>();
            let is_there = |name: &&String| is_name(name) && all.iter().any(|one| has_words(&one.text, name));
            let there: Vec<String> = links.iter().filter(is_there).cloned().collect();
            if !there.is_empty() {
                lists.push((part, there));
            }
        }
        // Plays and actors both have names. Only people have a number, an address or a button to write to them.
        let is_one = lists.len() < 2;
        for (part, there) in &lists {
            if is_one || self.is_of_people(part, &there[0])? {
                names.extend(there.iter().cloned());
            }
        }
        // If no list says that it is of people, a line may have only one of the names.
        let is_sure = !names.is_empty();
        if !is_sure {
            names.extend(lists.into_iter().flat_map(|(_, there)| there));
            names.sort();
            names.dedup();
        }
        self.go_back()?;
        let mut people: Vec<Found> = vec![];
        for one in all {
            let line = format!(" {} ", plain(&one.text));
            let own = format!(" {} ", plain(&one.name));
            let its = |name: &&String| {
                let name = format!(" {} ", plain(name));
                line.contains(&name) && !own.contains(&name)
            };
            // One line can be about several.
            let mut there: Vec<String> = names.iter().filter(its).cloned().collect();
            if there.is_empty() || !is_sure && there.len() > 1 {
                there = vec![one.name.clone()];
            }
            for name in there {
                if !people.iter().any(|other| other.name == name) {
                    let text = one.text.clone();
                    people.push(Found { name, text });
                }
            }
        }
        Ok(people)
    }

    /// Can the one with this name in this part of the app be written to?
    fn is_of_people(&mut self, part: &str, name: &str) -> Result<bool, Outcome> {
        let Some(id) = self.app.see()?.part(part).map(|part| part.id) else {
            return Ok(false);
        };
        self.app.press(id)?;
        let sight = self.app.see()?;
        let Some(link) = sight.links().find(|link| link.name == name) else {
            return Ok(false);
        };
        self.app.press(link.id)?;
        let sight = self.app.see()?;
        let writes = |thing: &Thing| thing.kind == "button" && WRITES_TO.is_match(&thing.name);
        Ok(IS_REACHED.is_match(&sight.text()) || sight.things.iter().any(writes))
    }

    /// The line in the lists of the app that this step is about: the only one that says most of its words. Words that
    /// few lines have count more. Goes to its part. `None` if two say as much, or if a name or a number is missing.
    pub(super) fn locate(&mut self, what: &str) -> Result<Option<String>, Outcome> {
        // A time is what it gets, and not what it is.
        let object = TIME_SAID.replace_all(object_of(what), "").into_owned();
        // "On Friday" is the day that the list has.
        let object = on_the_day(&object, self.today);
        let object = object.as_str();
        let mut words = telling(object);
        let verb = stems(what).into_iter().find(|word| word != "please");
        // "Ada's" is "ada" and an "s".
        words.retain(|word| Some(word) != verb.as_ref() && (word.len() > 1 || word.parse::<u8>().is_ok()));
        words.dedup();
        if words.is_empty() {
            return Ok(None);
        }
        let start = self.at.clone();
        let sight = self.app.see()?;
        let section = sight.section(object).map(|part| part.name.clone());
        let here = sight.part(sight.title()).map(|part| part.name.clone());
        let is_wanted = |part: &&Thing| !Sight::is_mail(&part.name) || section.as_ref() == Some(&part.name);
        let mut parts: Vec<String> = sight
            .parts()
            .filter(is_wanted)
            .map(|part| part.name.clone())
            .collect();
        // The one you name first, then the one that is open.
        parts.sort_by_key(|part| (section.as_ref() != Some(part), here.as_ref() != Some(part)));
        let mut lines: Vec<Line> = vec![];
        for part in &parts {
            let Some(id) = self.app.see()?.part(part).map(|part| part.id) else {
                continue;
            };
            if self.app.see()?.title() != part {
                self.app.press(id)?;
            }
            let sight = self.app.see()?;
            for row in sight.rows.iter().filter(|row| !row.around) {
                let Some(link) = sight.in_row(row, &["link"]) else {
                    continue;
                };
                lines.push(Line {
                    part: part.clone(),
                    heads: heads_of(&sight.with_heads(row)),
                    name: link.name.clone(),
                    text: row.text.clone(),
                    says: stems(&row.full()),
                });
            }
        }
        self.lines = lines.iter().map(|line| line.says.clone()).collect();
        let found = the_one(object, &words, section.as_deref(), &lines);
        if let Some(line) = found {
            self.at = Some(line.part.clone());
            self.line = Some(line.text.clone());
            self.go_back()?;
            return Ok(Some(line.name.clone()));
        }
        self.at = start.or(here);
        self.go_back()?;
        Ok(None)
    }

    /// "Which customer ordered the chairs?"
    /// The one line with one of the customers and the chairs in it says that.
    pub(super) fn who_did(&mut self, question: &str) -> Result<Option<String>, Outcome> {
        let Some(did) = WHO_DID.captures(question) else {
            return Ok(None);
        };
        let what = telling(&did[2]);
        let sight = self.app.see()?;
        let Some(who) = sight.section(&did[1]).map(|part| part.name.clone()) else {
            return Ok(None);
        };
        let mut parts: Vec<String> = sight.parts().map(|part| part.name.clone()).collect();
        parts.retain(|part| *part != who && !Sight::is_mail(part));
        parts.insert(0, who);
        let (mut names, mut found): (Vec<String>, HashSet<String>) = (vec![], HashSet::new());
        for (n, part) in parts.iter().enumerate() {
            let Some(id) = self.app.see()?.part(part).map(|part| part.id) else {
                continue;
            };
            self.app.press(id)?;
            let sight = self.app.see()?;
            if n == 0 {
                names = sight.links().map(|link| link.name.clone()).collect();
                continue;
            }
            for row in sight
                .rows
                .iter()
                .filter(|row| !row.around && has_all(&sight.with_heads(row), &what))
            {
                let line = format!(" {} ", plain(&row.text));
                let is_in = |name: &&String| line.contains(&format!(" {} ", plain(name)));
                found.extend(names.iter().filter(is_in).cloned());
            }
        }
        self.go_back()?;
        let mut found = found.into_iter();
        Ok(found
            .next()
            .filter(|_| !what.is_empty() && found.next().is_none()))
    }

    /// The list that is open now.
    pub(super) fn list(&mut self) -> Result<List, Outcome> {
        let sight = self.app.see()?;
        let lines = sight.rows.iter().filter(|row| !row.around);
        Ok(List {
            at: self.at.clone(),
            title: sight.title().into(),
            lines: lines.map(|row| row.text.clone()).collect(),
        })
    }

    /// Those that you mean and that were not in this list before. It looks nowhere else.
    pub(super) fn new_in(&mut self, list: &List, what: &str, sure: f64) -> Result<Vec<Found>, Outcome> {
        // "The first two" are not two more once those are gone.
        if SO_MANY.is_match(what) || !self.is_open(list)? {
            return Ok(vec![]);
        }
        let sight = self.app.see()?;
        // What it saw before and left alone stays.
        let is_new = |row: &&Row| {
            let can_undo = sight
                .things
                .iter()
                .any(|thing| row.ids.contains(&thing.id) && UNDO.is_match(&thing.name));
            !row.around && !row.ids.is_empty() && !can_undo && !list.lines.contains(&row.text)
        };
        let rows: Vec<&Row> = sight.rows.iter().filter(is_new).collect();
        if rows.is_empty() {
            return Ok(vec![]);
        }
        if Days::said(what, self.today).is_some() {
            let found = self.by_days(what)?.unwrap_or_default();
            if self.at != list.at {
                self.at.clone_from(&list.at);
                self.go_back()?;
                return Ok(vec![]);
            }
            let is_new = |one: &Found| rows.iter().any(|row| row.text == one.text);
            return Ok(found.into_iter().filter(is_new).collect());
        }
        let (chances, by_words) = self.judge(what, &rows, &sight, false)?;
        let sure = if by_words { sure } else { sure.max(0.9) };
        let fits = rows.iter().zip(&chances).filter(|(_, chance)| **chance > sure);
        Ok(fits.map(|(row, _)| found_in(&sight, row)).collect())
    }

    /// The names of those whose line is there as before.
    pub(super) fn still_in(&mut self, list: &List, all: &[Found]) -> Result<Vec<String>, Outcome> {
        if !self.is_open(list)? {
            return Ok(vec![]);
        }
        let now = self.list()?;
        let count = |lines: &[String], text: &String| lines.iter().filter(|line| *line == text).count();
        let is_there = |one: &&Found| {
            let before = count(&list.lines, &one.text);
            before > 0 && count(&now.lines, &one.text) >= before
        };
        Ok(all.iter().filter(is_there).map(|one| one.name.clone()).collect())
    }

    /// Goes back to this list, and says whether it is really there.
    fn is_open(&mut self, list: &List) -> Result<bool, Outcome> {
        self.at.clone_from(&list.at);
        self.go_back()?;
        Ok(self.app.see()?.title() == list.title)
    }

    /// How likely each row is meant, and whether your words alone tell that.
    fn judge(
        &mut self,
        what: &str,
        rows: &[&Row],
        sight: &Sight,
        only_one: bool,
    ) -> Result<(Vec<f64>, bool), Outcome> {
        let (plainly, except) = split_except(what);
        // "For 8 people" is about how many fit in, if the lines say that.
        let fits_in: Vec<Option<bool>> = match self.room {
            Some(room) => {
                let lines = rows.iter().map(|row| words::places(&sight.with_heads(row)));
                lines.map(|places| places.map(|places| places >= room)).collect()
            }
            None => vec![],
        };
        let has_room = !fits_in.is_empty() && fits_in.iter().all(Option::is_some);
        let without_room = words::without_room(plainly);
        let plainly = if has_room { without_room.as_str() } else { plainly };
        let limit = Limit::said(plainly);
        let rest = limit.as_ref().map_or(plainly, |(_, rest)| rest.as_str());
        let limit = limit.as_ref().map(|(limit, _)| limit);
        let words = self.words_of(rest, sight);
        let full: Vec<String> = rows.iter().map(|row| row.full()).collect();
        let within: Vec<Option<bool>> = full
            .iter()
            .map(|line| match limit {
                // "Owes 0.00 EUR" is nothing.
                _ if OWES.is_match(plainly) && owed(line) == Some(false) => Some(false),
                Some(limit) => limit.allows(line),
                None => Some(true),
            })
            .enumerate()
            .map(|(i, within)| {
                if has_room && fits_in[i] == Some(false) {
                    Some(false)
                } else {
                    within
                }
            })
            .collect();
        if OWES_ANYTHING.is_match(plainly) && except.is_none() {
            let owed: Option<Vec<bool>> = full.iter().map(|line| owed(line)).collect();
            if let Some(owed) = owed.filter(|owed| !owed.is_empty()) {
                return Ok((
                    owed.into_iter().map(|yes| f64::from(u8::from(yes))).collect(),
                    true,
                ));
            }
        }
        // "0 pieces" is out of stock.
        if ALL_GONE.is_match(plainly) && !ALL_GONE.is_match(&full.join("\n")) {
            let gone: Vec<f64> = full
                .iter()
                .map(|line| f64::from(u8::from(IS_ZERO.is_match(line))))
                .collect();
            let is_not = denies(plainly, &stems("out sold used run none"));
            if gone.contains(&1.0) {
                let turn = |yes: f64| if is_not { 1.0 - yes } else { yes };
                let rest = telling(&ALL_GONE.replace(plainly, ""));
                let here: Vec<String> = rest
                    .into_iter()
                    .filter(|word| full.iter().any(|line| has_all(line, std::slice::from_ref(word))))
                    .collect();
                let lines = full.iter().zip(gone);
                let chances = lines.map(|(line, gone)| if has_all(line, &here) { turn(gone) } else { 0.0 });
                return Ok((chances.collect(), true));
            }
        }
        let is_section = sight.section(plainly).is_some();
        // "Not sold out" are those that do not say "sold out", if some say it and none says that it is not.
        let denied: Vec<String> = words
            .iter()
            .filter(|word| denies(plainly, std::slice::from_ref(word)))
            .cloned()
            .collect();
        let says = |line: &String| {
            stems(line)
                .windows(denied.len().max(1))
                .any(|some| some == denied)
        };
        let is_other_way = !denied.is_empty()
            && full.iter().any(says)
            && !full.iter().all(says)
            && !full.iter().any(|line| denies(line, &denied));
        let words = if is_other_way {
            words.into_iter().filter(|word| !denied.contains(word)).collect()
        } else {
            words
        };
        let within: Vec<Option<bool>> = full
            .iter()
            .zip(within)
            .map(|(line, within)| {
                if is_other_way && says(line) {
                    Some(false)
                } else {
                    within
                }
            })
            .collect();
        // "Fee not paid" has the word "paid" in it.
        let wants_not = denies(plainly, &words);
        let says_not: Vec<bool> = full.iter().map(|line| denies(line, &words)).collect();
        let can_tell = !wants_not || says_not.contains(&true);
        let by_words: Vec<bool> = full
            .iter()
            .zip(&within)
            .zip(&says_not)
            .map(|((line, within), says_not)| {
                if !can_tell || *says_not != wants_not {
                    false
                } else if words.is_empty() {
                    *within == Some(true) && is_section
                } else {
                    *within != Some(false) && has_all(line, &words)
                }
            })
            .collect();
        let is_here = |at: &String| {
            stems(without_count(at))
                .iter()
                .all(|word| stems(plainly).contains(word))
        };
        let tells = !words.is_empty() || limit.is_some() || self.at.as_ref().is_some_and(is_here);
        if within.iter().all(Option::is_some) && by_words.contains(&true) && tells {
            let mut chances: Vec<f64> = by_words.iter().map(|yes| f64::from(u8::from(*yes))).collect();
            if let Some(except) = except {
                self.leave_out(except, plainly, &full, &mut chances, sight)?;
            }
            return Ok((chances, true));
        }
        // No line has these.
        let nowhere: Vec<&String> = words
            .iter()
            .filter(|word| !full.iter().any(|line| has_all(line, &[(*word).clone()])))
            .collect();
        let links: Vec<Option<&Thing>> = rows.iter().map(|row| sight.in_row(row, &["link"])).collect();
        let is_in_part = self.at.as_ref().is_some_and(|at| sight.part(at).is_some());
        let is_near = sight.section(what).is_some() || nowhere.len() < words.len();
        let can_look = !links.is_empty() && links.len() <= MOST_PAGES && links.iter().all(Option::is_some);
        let mut chances = vec![];
        // If none of your words is in the list, but it is the right one, its lines may say it in another way.
        let says_otherwise = is_section && nowhere.len() == words.len();
        if is_in_part && !nowhere.is_empty() && is_near && can_look {
            let there: Vec<String> = words
                .iter()
                .filter(|word| !nowhere.contains(word))
                .cloned()
                .collect();
            for ((link, line), within) in links.iter().flatten().zip(&full).zip(&within) {
                let has_one = only_one && chances.iter().any(|chance| *chance > 0.5);
                let chance = if *within == Some(false) || !has_all(line, &there) || has_one {
                    0.0
                } else {
                    self.look_into(link, line, what, rest, &words)?
                };
                chances.push(chance);
            }
            if !says_otherwise || chances.iter().any(|chance| *chance > 0.0) {
                return Ok((chances, false));
            }
            chances.clear();
        }
        for (row, within) in rows.iter().zip(&within) {
            chances.push(if *within == Some(false) {
                0.0
            } else {
                self.fits(&sight.with_heads(row), what)?
            });
        }
        Ok((chances, false))
    }

    /// Takes those out that you do not mean.
    fn leave_out(
        &mut self,
        except: &str,
        what: &str,
        lines: &[String],
        chances: &mut [f64],
        sight: &Sight,
    ) -> Result<(), Outcome> {
        let words = self.words_of(except, sight);
        let is_named = |line: &String| !words.is_empty() && has_all(line, &words);
        if lines.iter().any(is_named) {
            for (line, chance) in lines.iter().zip(chances) {
                if is_named(line) {
                    *chance = 0.0;
                }
            }
            return Ok(());
        }
        let except = THE_ONES.replace(except, first_word(what)).into_owned();
        for (line, chance) in lines.iter().zip(chances) {
            if *chance > 0.0 && self.fits(line, &except)? > 0.5 {
                *chance = 0.0;
            }
        }
        Ok(())
    }

    /// Opens this to see whether it is meant, and goes back.
    fn look_into(
        &mut self,
        link: &Thing,
        line: &str,
        what: &str,
        rest: &str,
        words: &[String],
    ) -> Result<f64, Outcome> {
        let now = self.app.see()?;
        let Some(id) = now
            .things
            .iter()
            .find(|thing| thing.name == link.name)
            .map(|thing| thing.id)
        else {
            return Ok(0.0);
        };
        self.app.press(id)?;
        let sight = self.app.see()?;
        let page = sight.text().replace('\n', "; ");
        let here = self.words_of(rest, &sight);
        let is_other = denies(rest, words) != denies(&format!("{page} {line}"), words);
        let chance = if is_other && has_all(&page, &here) {
            0.0
        } else if has_all(&page, &here) || has_all(&format!("{page} {line}"), words) {
            1.0
        } else if here.len() < 3 && !(IS_BUSY.is_match(what) && has_name(line, what)) {
            0.0
        } else {
            self.fits(&page, what)?
        };
        self.go_back()?;
        Ok(chance)
    }

    /// The one of these things that is best, and the same with what makes it the best.
    pub(super) fn pick(&mut self, best: Best, things: &str) -> Result<Option<(String, String)>, Outcome> {
        self.room = words::room_for(things);
        let all = self.each(things, super::SURE, None, false);
        self.room = None;
        let all = all?;
        if all.is_empty() {
            return Ok(None);
        }
        let worth: Option<Vec<f64>> = all.iter().map(|one| words::worth(&one.text, best)).collect();
        let Some(worth) = worth else {
            let question = format!("Which of these is the {} of {things}?", best.name());
            return Ok(self.find(&question, false)?.map(|one| (one.clone(), one)));
        };
        let sign = if words::is_least(best) { 1.0 } else { -1.0 };
        let first = all
            .into_iter()
            .zip(worth)
            .min_by(|(_, a), (_, b)| (a * sign).total_cmp(&(b * sign)));
        Ok(first.map(|(one, _)| {
            let is = words::worth_said(&one.text, best).map(|is| format!("{} ({is})", one.name));
            (one.name.clone(), is.unwrap_or(one.name))
        }))
    }
}

pattern!(KIND_OF, r"^(?:please )?\w+ (?:the |my )?(\w+) of ");

/// A line of a list that can be opened.
struct Line {
    part: String,
    /// The heads of its columns.
    heads: Vec<String>,
    name: String,
    text: String,
    says: Vec<String>,
}

/// Are these words in this line, next to each other?
fn has_words(line: &str, words: &str) -> bool {
    format!(" {} ", plain(line)).contains(&format!(" {} ", plain(words)))
}

/// "On Friday" as "on 8 January 2027".
fn on_the_day(object: &str, today: Day) -> String {
    let Some(name) = DAY_OF_WEEK.find(object) else {
        return object.into();
    };
    let day = calendar::said(name.as_str(), name.as_str(), today);
    day.map_or(object.into(), |day| {
        object.replacen(name.as_str(), &day_written(day), 1)
    })
}

fn heads_of(line: &str) -> Vec<String> {
    let cells = line.split(" | ").filter(|_| line.contains(" | "));
    cells
        .filter_map(|cell| cell.split_once(": "))
        .flat_map(|(head, _)| stems(head))
        .collect()
}

/// "The garden door" in "put a remark on the garden door that it is heavy".
pub(super) fn object_of(what: &str) -> &str {
    let what = SAYS_MORE.split(what).next().unwrap_or(what);
    if PUTS_IN.is_match(what) {
        return what;
    }
    match TO_WHAT.find(what) {
        Some(to) => &what[..to.start()],
        None => what,
    }
}

/// The only line that says most of these words.
fn the_one<'a>(object: &str, words: &[String], section: Option<&str>, lines: &'a [Line]) -> Option<&'a Line> {
    let part_says = |line: &Line, word: &String| stems(&line.part).contains(word);
    let has = |line: &Line, word: &String| line.says.contains(word);
    let day = DAY_SAID
        .find(object)
        .map(|day| stems(day.as_str()))
        .unwrap_or_default();
    // Another day is how it is now, if you do not end it.
    let said: Vec<&String> = words
        .iter()
        .filter(|word| ENDS_THE.is_match(object) || !day.contains(word))
        .collect();
    let all = stems(object);
    let is_must = |word: &String| {
        names_of(object).iter().any(|name| stems(name).contains(word))
            || word.chars().all(|c| c.is_ascii_digit())
    };
    // "Truck 3" is not "job 3".
    let has_number = |line: &Line, word: &String| {
        let before = all
            .iter()
            .position(|one| one == word)
            .and_then(|at| all.get(at.checked_sub(1)?));
        let is_kind = |kind: &&String| !is_little(kind) && !all.first().is_some_and(|verb| verb == *kind);
        before
            .filter(is_kind)
            .is_none_or(|kind| has(line, kind) || part_says(line, kind))
    };
    // "The book for Ada" is a book, and not Ada.
    let head = object.split_once(" for ").filter(|_| !PUTS_IN.is_match(object));
    let head: Vec<&String> = match head {
        Some((head, _)) => {
            let head = stems(head);
            said.iter().copied().filter(|word| head.contains(word)).collect()
        }
        None => vec![],
    };
    // "Change the number of people for the club": that is a value the club has. No list has to say "number".
    let is_value = SETS_A_VALUE.is_match(object)
        && !lines.iter().any(|line| {
            head.iter()
                .any(|word| has(line, word) || line.heads.contains(word))
        });
    // "The loan of the bridge" is in the list of loans, and is not the bridge.
    let kind = KIND_OF
        .captures(object)
        .map(|kind| stems(&kind[1]))
        .unwrap_or_default();
    let is_kind = section.is_some_and(|part| {
        let part = stems(part);
        !kind.is_empty() && kind.iter().all(|word| part.contains(word))
    });
    let worth = |line: &Line| {
        let mut worth = 0.0;
        if !head.is_empty()
            && !is_value
            && !head
                .iter()
                .any(|word| has(line, word) || line.heads.contains(word))
        {
            return 0.0;
        }
        for word in words.iter().filter(|word| !is_kind || !kind.contains(word)) {
            let lines_with = lines.iter().filter(|line| has(line, word)).count();
            let is_number = word.chars().all(|c| c.is_ascii_digit()) && said.contains(&word);
            if is_number && !has_number(line, word) {
                return 0.0;
            }
            if has(line, word) {
                worth += 1.0 / (lines_with as f64).sqrt();
            } else if line.heads.contains(word) {
                worth += 0.4;
            } else if said.contains(&word) && is_must(word) && !part_says(line, word) {
                return 0.0;
            }
        }
        if worth > 0.0 {
            let name = telling(&line.name);
            let mine = name
                .iter()
                .filter(|word| words.contains(word) && !day.contains(word))
                .count();
            // It is called that, and not only about that.
            worth += 0.5 * mine as f64 / name.len().max(1) as f64;
            let in_section = if is_kind { 1.5 } else { 0.6 };
            worth += if section == Some(&line.part) {
                in_section
            } else {
                0.0
            };
        }
        worth
    };
    let mut best: Vec<(f64, &Line)> = lines.iter().map(|line| (worth(line), line)).collect();
    best.sort_by(|a, b| b.0.total_cmp(&a.0));
    let next = best.get(1).map_or(0.0, |(worth, _)| *worth);
    let (worth, line) = best.first()?;
    // Most of what you said about it has to be there.
    let is_said = |word: &&String| has(line, word) || part_says(line, word);
    let there = said.iter().copied().filter(is_said).count();
    // "The due date of Pia": the list has Pia, and no line has a due date.
    let is_name = |word: &&String| names_of(object).iter().any(|name| stems(name).contains(word));
    let mut there_are = said.iter().copied().filter(|word| has(line, word)).peekable();
    let only_name = there_are.peek().is_some() && there_are.all(|word| is_name(&word));
    let is_nowhere = |word: &String| !lines.iter().any(|line| has(line, word));
    let mut missing = said.iter().copied().filter(|word| !is_said(word));
    let is_enough = if is_kind && section == Some(&line.part) {
        true
    } else if only_name {
        missing.all(is_nowhere)
    } else {
        there * 2 >= said.len()
    };
    (*worth > next + 0.05 && is_enough).then_some(line)
}

/// Is there an amount in this line that is more than nothing? `None` if there is no amount.
fn owed(line: &str) -> Option<bool> {
    let mut amounts = AMOUNT.find_iter(line).peekable();
    amounts.peek()?;
    Some(amounts.any(|amount| amount.as_str().contains(|c: char| ('1'..='9').contains(&c))))
}

fn found_in(sight: &Sight, row: &Row) -> Found {
    let name = match sight.in_row(row, &["link", "checkbox"]) {
        Some(thing) => thing.name.clone(),
        None => row
            .text
            .split(", ")
            .next()
            .and_then(|text| text.split(" | ").next())
            .unwrap_or_default()
            .into(),
    };
    Found {
        name,
        text: row.text.clone(),
    }
}

/// Is there a link with just this name?
pub(super) fn has_link(sight: &Sight, name: &str) -> bool {
    sight
        .things
        .iter()
        .any(|thing| thing.kind == "link" && same(&thing.name, name))
}

/// "Which guest has the Island pitch?" is not answered by "Island".
pub(super) fn only_repeats(question: &str, answer: &str) -> bool {
    let (asked, says) = (stems(question), telling(answer));
    ASKS_WHICH.is_match(question)
        && !asked.iter().any(|word| word == "or")
        && !says.is_empty()
        && says.iter().all(|word| asked.contains(word))
}

/// A page by its name and the part it is in: the page of Ada in "Bookings" is not the one in "Guests".
fn page_in(part: Option<&str>, name: &str) -> String {
    format!("{} / {name}", part.unwrap_or_default())
}
