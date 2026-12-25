//! "After 7 January", "this week": days that are compared, so that no model has to do it.

use super::words::telling;
use crate::models::calendar::{self, Day};
use regex::Regex;
use std::sync::LazyLock;

const MONTH: &str = r"(?:jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*";
fn pattern(text: &str) -> Regex {
    Regex::new(&format!("(?i){}", text.replace("MONTH", MONTH))).expect("a pattern that is written here")
}
static SAID: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"\b(?:(after|since|from|before|until|till|by|on) (?:the )?(\d{1,2}(?:st|nd|rd|th|\.)? (?:of )?MONTH(?: \d{4})?|MONTH \d{1,2}(?:, \d{4})?)|(today|tomorrow|this week|next week|on (?:mon|tues|wednes|thurs|fri|satur|sun)day))\b",
    )
});
static WRITTEN: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"\b(?:\d{4}-\d\d-\d\d|\d{1,2}\.? MONTH\b\.?(?: \d{4})?|MONTH \d{1,2}\b(?:, \d{4})?)")
});
static ISO: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(\d{4})-(\d\d)-(\d\d)$"));

/// Words for the same column of a list.
const ALIKE: [[&str; 2]; 5] = [
    ["leave", "departure"],
    ["go", "departure"],
    ["come", "arrival"],
    ["begin", "start"],
    ["finish", "end"],
];
/// These say nothing about which ones are meant.
const ANYONE: [&str; 8] = ["who", "which", "what", "people", "person", "one", "all", "thing"];

/// The days that you mean, both ends with them.
#[derive(Debug, Clone, PartialEq)]
pub struct Days {
    first: i64,
    last: i64,
    /// Your other words.
    words: Vec<String>,
    /// "On Friday" can also be one that is over.
    pub is_weekday: bool,
}

/// The day that is nearest to today, if the year is not said.
fn day(text: &str, today: Day) -> Option<i64> {
    if let Some(iso) = ISO.captures(text) {
        let year = iso[1].parse().ok()?;
        let (month, day) = (iso[2].parse().ok()?, iso[3].parse().ok()?);
        return Some(Day { year, month, day }.since_1970());
    }
    Some(calendar::said(text, text, today.plus(-182))?.since_1970())
}

fn is_like(word: &str, head: &str) -> bool {
    let begin = |word: &str| word.chars().take(5).collect::<String>();
    begin(word) == begin(head)
        || ALIKE.iter().any(|pair| {
            let [a, b] = pair.map(|other| begin(other) == begin(word) || begin(other) == begin(head));
            a && b && word != head
        })
}

impl Days {
    pub fn said(what: &str, today: Day) -> Option<Self> {
        let said = SAID.captures(what)?;
        let now = today.since_1970();
        let monday = now - today.weekday();
        let (first, last) = match (said.get(1), said.get(3)) {
            (_, Some(near)) => match near.as_str().to_lowercase().as_str() {
                "today" => (now, now),
                "tomorrow" => (now + 1, now + 1),
                "this week" => (monday, monday + 6),
                on if on.starts_with("on ") => {
                    let day = calendar::said(on, on, today)?.since_1970();
                    (day, day)
                }
                _ => (monday + 7, monday + 13),
            },
            (Some(how), _) => {
                let day = day(&said[2], today)?;
                match how.as_str().to_lowercase().as_str() {
                    "after" => (day + 1, i64::MAX),
                    "since" | "from" => (day, i64::MAX),
                    "before" => (i64::MIN, day - 1),
                    "on" => (day, day),
                    _ => (i64::MIN, day),
                }
            }
            _ => return None,
        };
        let mut words = telling(&what.replacen(&said[0], " ", 1));
        words.retain(|word| !ANYONE.contains(&word.as_str()));
        let is_weekday = said
            .get(3)
            .is_some_and(|near| near.as_str().to_lowercase().starts_with("on "));
        Some(Self {
            first,
            last,
            words,
            is_weekday,
        })
    }

    /// Is this line of a list one of them, and is its day in a column that you named? `None` without a day.
    pub fn has(&self, line: &str, today: Day) -> Option<(bool, bool)> {
        let dated = |cell: &'_ str| {
            let (head, text) = cell.split_once(": ").unwrap_or(("", cell));
            let day = day(WRITTEN.find(text)?.as_str(), today)?;
            Some((telling(head), day))
        };
        let all: Vec<(Vec<String>, i64)> = line.split(" | ").filter_map(dated).collect();
        let is_named = |(head, _): &&(Vec<String>, i64)| {
            head.iter()
                .any(|head| self.words.iter().any(|word| is_like(word, head)))
        };
        let mut named = all.iter().filter(is_named);
        let (day, by_name) = match (named.next(), named.next(), &all[..]) {
            (Some((_, day)), None, _) => (*day, true),
            (None, _, [(_, day)]) => (*day, false),
            _ => return None,
        };
        Some(((self.first..=self.last).contains(&day), by_name))
    }

    /// The words that tell more than the column with the day.
    pub fn rest(&self, line: &str) -> Vec<String> {
        let heads = line.split(" | ").filter_map(|cell| cell.split_once(": "));
        let heads: Vec<String> = heads.flat_map(|(head, _)| telling(head)).collect();
        let is_head = |word: &&String| heads.iter().any(|head| is_like(word, head));
        self.words.iter().filter(|word| !is_head(word)).cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: Day = Day {
        year: 2027,
        month: 1,
        day: 4,
    };

    #[test]
    fn knows_which_days_you_mean() {
        let has = |what: &str, line: &str| Days::said(what, TODAY).and_then(|days| days.has(line, TODAY));
        let stay = "Guest: June | Arrival: 8 Jan | Departure: 10 Jan";
        assert_eq!(
            has("guests that arrive after 7 January", stay),
            Some((true, true))
        );
        assert_eq!(
            has("guests that arrive after 8 January", stay),
            Some((false, true))
        );
        assert_eq!(has("guests that leave by January 10", stay), Some((true, true)));
        assert_eq!(has("guests that pay after 7 January", stay), None);
        assert_eq!(
            has("jobs due this week", "Job: Golf | Due: 2027-01-10"),
            Some((true, true))
        );
        assert_eq!(
            has("jobs due next week", "Job: Golf | Due: 10 January"),
            Some((false, true))
        );
        // The one that is nearest, and not the next one.
        assert_eq!(
            has("lessons before today", "Lesson | 30 Dec"),
            Some((false, false))
        );
        assert_eq!(
            has("lessons after 28 December", "Lesson | 30 Dec"),
            Some((true, false))
        );
        assert_eq!(Days::said("write to June about May", TODAY), None);
    }
}
