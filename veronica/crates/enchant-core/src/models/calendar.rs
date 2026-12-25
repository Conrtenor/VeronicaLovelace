//! Days: what you mean by "the 12th" or "next Friday", and where that is in a calendar on the screen.

use super::words;
use crate::view::Item;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const WEEKDAYS: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];

impl Day {
    /// The day this long after the first of January 1970.
    pub fn after_1970(days: i64) -> Self {
        // Years that begin in March end with the day that is not always there.
        let days = days + 719_468;
        let (era, of_era) = (days.div_euclid(146_097), days.rem_euclid(146_097));
        let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year + year / 4 - year / 100);
        let month = (5 * of_year + 2) / 153;
        Self {
            year: (year + era * 400 + i64::from(month > 9)) as i32,
            month: (if month < 10 { month + 3 } else { month - 9 }) as u32,
            day: (of_year - (153 * month + 2) / 5 + 1) as u32,
        }
    }

    pub(crate) fn since_1970(self) -> i64 {
        let year = i64::from(self.year) - i64::from(self.month < 3);
        let (era, of_era) = (year.div_euclid(400), year.rem_euclid(400));
        let month = (i64::from(self.month) + 9) % 12;
        let of_year = (153 * month + 2) / 5 + i64::from(self.day) - 1;
        era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
    }

    pub(crate) fn plus(self, days: i64) -> Self {
        Self::after_1970(self.since_1970() + days)
    }

    /// 0 is Monday.
    pub(crate) fn weekday(self) -> i64 {
        (self.since_1970() + 3).rem_euclid(7)
    }

    /// Is there such a day? The 31st of April is none.
    fn exists(self) -> bool {
        Self::after_1970(self.since_1970()) == self
    }

    /// "Tuesday, December 22, 2026"
    pub fn in_full(self) -> String {
        const NAMES: [&str; 7] = [
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
            "Sunday",
        ];
        format!("{}, {self}", NAMES[self.weekday() as usize])
    }

    pub fn month_and_year(self) -> String {
        format!("{} {}", name_of(self.month), self.year)
    }

    /// Counts the months, to tell which one comes first.
    fn months(self) -> i32 {
        self.year * 12 + self.month as i32
    }
}

impl std::fmt::Display for Day {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}, {}", name_of(self.month), self.day, self.year)
    }
}

/// A day of which some may be missing.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Part {
    year: Option<i32>,
    month: Option<u32>,
    day: Option<u32>,
}

pub(super) fn month(word: &str) -> Option<u32> {
    let is_it = |name: &&str| {
        let name = name.to_lowercase();
        word == name || word == &name[..3] || word == "sept" && name == "september"
    };
    MONTHS.iter().position(is_it).map(|i| i as u32 + 1)
}

/// 15 for "15" and "15th".
fn day(word: &str) -> Option<u32> {
    let end = word.find(|c: char| !c.is_ascii_digit()).unwrap_or(word.len());
    let (number, rest) = word.split_at(end);
    let fits = ["", "st", "nd", "rd", "th"].contains(&rest) && number.len() < 3;
    number.parse().ok().filter(|day| fits && (1..=31).contains(day))
}

pub(super) fn year(word: &str) -> Option<i32> {
    let is_year = word.len() == 4 && (word.starts_with("19") || word.starts_with("20"));
    word.parse().ok().filter(|_| is_year)
}

fn weekday(word: &str) -> Option<i64> {
    let is_it = |name: &&str| *name == word || word.len() == 3 && name.starts_with(word);
    WEEKDAYS.iter().position(is_it).map(|i| i as i64)
}

pub(super) fn name_of(month: u32) -> &'static str {
    MONTHS[month as usize - 1]
}

/// Can this word be a part of a day?
pub(super) fn is_part(word: &str) -> bool {
    month(word).or(day(word)).is_some()
        || year(word).is_some()
        || weekday(word).is_some()
        || in_numbers(word).is_some()
}

/// Can it be a part of this day? In "Wednesday the 23rd", both are.
pub(super) fn is_part_of(word: &str, whole: Day) -> bool {
    let is_day = word.ends_with(char::is_alphabetic) && day(word) == Some(whole.day);
    is_day
        || month(word) == Some(whole.month)
        || year(word) == Some(whole.year)
        || weekday(word) == Some(whole.weekday())
}

/// The day that is called this, like "Today", "Wed 23" or "January 3". Nothing else may be in the name.
pub(super) fn named(name: &str, today: Day) -> Option<Day> {
    let words = words(name);
    let is_near = |word: &str| ["today", "tomorrow"].contains(&word);
    let tells = |word: &String| is_near(word) || month(word).is_some() || weekday(word).is_some();
    if !words.iter().any(tells) || !words.iter().all(|word| is_near(word) || is_part(word)) {
        return None;
    }
    let fits = |date: &Day| {
        words.iter().all(|word| match word.as_str() {
            "today" => *date == today,
            "tomorrow" => *date == today.plus(1),
            word => is_part_of(word, *date) || day(word) == Some(date.day),
        })
    };
    // "January" alone is no day.
    let has_day = words
        .iter()
        .any(|word| is_near(word) || weekday(word).is_some() || day(word).is_some());
    let mut days = (0..366).map(|n| today.plus(n));
    days.find(fits).filter(|_| has_day)
}

/// "2027-01-15", "1/15/2027" and "15.1.2027".
fn in_numbers(text: &str) -> Option<Part> {
    text.split_whitespace().find_map(|word| {
        let word = word.trim_matches(|c: char| !c.is_ascii_digit());
        let mark = word.chars().find(|c| !c.is_ascii_digit())?;
        let parts: Vec<&str> = word.split(mark).collect();
        let (y, m, d) = match (mark, parts.as_slice()) {
            ('-', [y, m, d]) if y.len() == 4 => (*y, *m, *d),
            ('/', [m, d, y]) => (*y, *m, *d),
            ('/', [m, d]) => ("", *m, *d),
            ('.' | '-', [d, m, y]) => (*y, *m, *d),
            _ => return None,
        };
        let (mut m, mut d) = (day(m)?, day(d)?);
        if m > 12 {
            // Not everyone writes the month first.
            (m, d) = (d, m);
        }
        let year = match y.len() {
            0 => None,
            2 => Some(2000 + y.parse::<i32>().ok()?),
            _ => Some(year(y)?),
        };
        (m <= 12).then_some(Part {
            year,
            month: Some(m),
            day: Some(d),
        })
    })
}

/// "Friday, January 15th, 2027", "16th of January", "January 2027", or `None` if there is no month.
fn with_month(text: &str) -> Option<Part> {
    let words = words(text);
    let at = |i: Option<usize>| i.and_then(|i| words.get(i)).map(String::as_str);
    let found = words.iter().enumerate().find_map(|(i, word)| {
        let month = month(word)?;
        let before = match at(i.checked_sub(1)) {
            Some("of") => at(i.checked_sub(2)),
            before => before,
        };
        let (next, last) = (at(Some(i + 1)), at(Some(i + 2)));
        let part = match (before.and_then(day), next.and_then(day)) {
            // "15 January 27" is rare, and "at 7 January 15" is, too.
            (_, Some(day)) => Part {
                year: last.and_then(year),
                month: Some(month),
                day: Some(day),
            },
            (Some(day), None) => Part {
                year: next.and_then(year),
                month: Some(month),
                day: Some(day),
            },
            (None, None) => Part {
                year: next.and_then(year),
                month: Some(month),
                day: None,
            },
        };
        // "It may rain" is about no month.
        let is_sure = part.day.is_some() || part.year.is_some() || words.len() == 1;
        is_sure.then_some(part)
    });
    found.or_else(|| in_numbers(text))
}

/// So many days of the month before can be in the first week of a calendar.
const MOST_BEFORE: usize = 7;

/// These are always on the same day.
const NAMED: [(&[&str], u32, u32); 7] = [
    (&["new", "year", "eve"], 12, 31),
    (&["new", "years", "eve"], 12, 31),
    (&["new", "year", "day"], 1, 1),
    (&["new", "years", "day"], 1, 1),
    (&["christmas", "eve"], 12, 24),
    (&["christmas", "day"], 12, 25),
    (&["valentines", "day"], 2, 14),
];

/// "New Year's Eve", if these words begin with something like that, and how many words it is.
pub(super) fn with_name(words: &[String], today: Day) -> Option<(usize, Day)> {
    let plain = |word: &String| word.to_lowercase().replace(['\'', '’'], "");
    let is_it = |(name, ..): &&(&[&str], u32, u32)| {
        words.len() >= name.len() && words.iter().zip(*name).all(|(word, part)| plain(word) == **part)
    };
    let (name, month, day) = NAMED.iter().find(is_it)?;
    let mut days = (0..366).map(|n| today.plus(n));
    Some((
        name.len(),
        days.find(|other| (other.month, other.day) == (*month, *day))?,
    ))
}

/// The day you mean with this part of what you said.
pub fn said(text: &str, all: &str, today: Day) -> Option<Day> {
    let whole: Vec<String> = text.split_whitespace().map(str::to_owned).collect();
    if let Some((_, day)) = (0..whole.len()).find_map(|i| with_name(&whole[i..], today)) {
        return Some(day);
    }
    let words = words(text);
    let has = |word: &str| words.iter().any(|other| other == word);
    // The next one that fits.
    let next = |fits: &dyn Fn(Day) -> bool| (0..366 * 8).map(|n| today.plus(n)).find(|day| fits(*day));
    if let Some(Part {
        year,
        month,
        day: Some(day),
    }) = with_month(text)
    {
        let is_it = |other: Day| {
            other.day == day && Some(other.month) == month && year.is_none_or(|year| year == other.year)
        };
        return next(&is_it).or_else(|| {
            let day = Day {
                year: year?,
                month: month?,
                day,
            };
            day.exists().then_some(day)
        });
    }
    if has("today") || has("tonight") {
        return Some(today);
    }
    if has("tomorrow") {
        return Some(today.plus(if has("after") { 2 } else { 1 }));
    }
    if let Some(weekday) = words.iter().find_map(|word| weekday(word)) {
        let days = (weekday - today.weekday()).rem_euclid(7);
        // On a Tuesday, "next Friday" is not the one in three days.
        let this_week = today.weekday() + days < 7;
        let days = if days == 0 || has("next") && this_week {
            days + 7
        } else {
            days
        };
        return Some(today.plus(days));
    }
    let after = |unit: &str| {
        let i = words.iter().position(|word| word.trim_end_matches('s') == unit)?;
        let number = words.get(i.checked_sub(1)?)?;
        let small = ["a", "one", "two", "three", "four", "five", "six"];
        let small = small
            .iter()
            .position(|word| word == number)
            .map(|n| n.max(1) as i64);
        has("in").then(|| small.or(number.parse().ok()))?
    };
    if let Some(days) = after("day").or_else(|| Some(after("week")? * 7)) {
        return Some(today.plus(days));
    }
    // "From the 12th to the 16th of January": the first one is in January, too.
    let is_alone = words
        .iter()
        .filter(|word| !["the", "on"].contains(&word.as_str()))
        .count()
        == 1;
    let says_so = |word: &&String| is_alone || word.ends_with(char::is_alphabetic);
    let day = words.iter().filter(says_so).find_map(|word| day(word))?;
    let mut months = all
        .split(" to ")
        .chain([all])
        .filter_map(|part| with_month(part)?.month);
    let month = months.next().filter(|month| months.all(|other| other == *month));
    next(&|other: Day| other.day == day && month.is_none_or(|month| month == other.month))
}

/// What to do in a calendar to get to a day.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    /// This is the day.
    Take(usize),
    /// This leads to a month that is closer.
    Turn(usize),
}

/// The months that a calendar shows, and where their names are. The last ones are from the days in it.
fn months(items: &[Item]) -> Vec<(i32, Option<usize>)> {
    let read = |(i, item): (usize, &Item)| {
        let part = with_month(&item.name)?;
        let first = Day {
            year: part.year?,
            month: part.month?,
            day: 1,
        };
        Some((first.months(), part.day.is_none().then_some(i)))
    };
    let all: Vec<_> = items.iter().enumerate().filter_map(read).collect();
    let (names, days): (Vec<_>, Vec<_>) = all.into_iter().partition(|(_, at)| at.is_some());
    if names.is_empty() { days } else { names }
}

/// Is this a day in a calendar?
pub(super) fn is_day(name: &str) -> bool {
    day(name.trim()).is_some() || with_month(name).is_some_and(|part| part.day.is_some())
}

/// Is this a calendar? It has many days, or at least the last ones of a month.
pub fn is_calendar(items: &[Item]) -> bool {
    let number = |item: &Item| day(item.name.trim());
    let full = |item: &Item| with_month(&item.name).filter(|part| part.day.is_some());
    let days = items
        .iter()
        .filter(|item| number(item).is_some() || full(item).is_some());
    let months = months(items);
    if days.count() >= 20 {
        return !months.is_empty();
    }
    // What is over is often greyed out. Then there are still the last days, and what turns the page.
    let is_shown = |(month, _): &(i32, Option<usize>)| {
        let next = Day {
            year: month.div_euclid(12),
            month: month.rem_euclid(12) as u32 + 1,
            day: 1,
        };
        let last = next.plus(-1);
        items.iter().any(|item| {
            let is_in = |part: Part| part.month == Some(last.month);
            number(item) == Some(last.day) || full(item).is_some_and(is_in)
        })
    };
    let turns = |forward: bool| items.iter().any(|item| turns(item, forward));
    months.iter().any(is_shown) && (turns(true) || turns(false))
}

/// Is something with this name for a day?
pub(super) fn is_for_days(name: &str) -> bool {
    const NAMES: [&str; 4] = ["calendar", "date", "dates", "day"];
    let words = words(name);
    let is_named = words.iter().any(|word| NAMES.contains(&word.as_str()));
    let shows_one = || with_month(name).is_some_and(|part| part.day.is_some());
    words.len() <= 6 && (is_named || shows_one())
}

/// "Pick a date" opens a calendar, and so does a button that shows the day that is chosen now. So they are
/// lists of days. In an open calendar every button is a day, and those are what they are.
pub fn mark_buttons(items: &mut [Item]) {
    if is_calendar(items) {
        return;
    }
    let is_button = |item: &&mut Item| item.kind == "button" && !item.around;
    for item in items
        .iter_mut()
        .filter(is_button)
        .filter(|item| is_for_days(&item.name))
    {
        item.kind = "popup".into();
    }
}

/// What to click next to get to this day. `None` if there is no way.
pub fn next_step(items: &[Item], wanted: Day) -> Option<Step> {
    let is_it = |item: &Item| {
        with_month(&item.name).is_some_and(|part| {
            let same_year = part.year.is_none_or(|year| year == wanted.year);
            part.day == Some(wanted.day) && part.month == Some(wanted.month) && same_year
        })
    };
    let months = months(items);
    if let Some(&(_, at)) = months.iter().find(|(month, _)| *month == wanted.months()) {
        if let Some(i) = items.iter().position(is_it) {
            return Some(Step::Take(i));
        }
        // Only numbers. Before the 1st there can be the last days of the month before.
        let begin = at? + 1;
        let end = months
            .iter()
            .filter_map(|(_, i)| *i)
            .find(|i| *i > begin)
            .unwrap_or(items.len());
        let number = |i: &usize| day(items[*i].name.trim());
        let days: Vec<usize> = (begin..end).filter(|i| number(i).is_some()).collect();
        let first = days.iter().position(|i| number(i) == Some(1));
        // If most of the month is over, its first days are gone. Then the 1st is in the next month.
        let is_end = first.is_none_or(|first| first > MOST_BEFORE);
        let (begin, end) = match (is_end, first) {
            (true, first) => (*days.first()?, first.map_or(end, |first| days[first])),
            (false, first) => (days[first?], end),
        };
        return (begin..end)
            .find(|i| number(i) == Some(wanted.day))
            .map(Step::Take);
    }
    let first = months.iter().map(|(month, _)| *month).min()?;
    let forward = wanted.months() > first;
    items.iter().position(|item| turns(item, forward)).map(Step::Turn)
}

/// Does this turn the page of a calendar?
fn turns(item: &Item, forward: bool) -> bool {
    let (wants, marks) = if forward {
        (["next", "forward", "later"], ["›", "»", ">", "→", "❯"])
    } else {
        (["previous", "prev", "earlier"], ["‹", "«", "<", "←", "❮"])
    };
    let name = words(&item.name);
    let has = |word: &str| name.iter().any(|other| other == word);
    !has("year") && (wants.into_iter().any(has) || marks.contains(&item.name.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: Day = Day {
        year: 2026,
        month: 12,
        day: 22,
    };
    fn on(year: i32, month: u32, day: u32) -> Option<Day> {
        Some(Day { year, month, day })
    }

    #[test]
    fn counts_days() {
        assert_eq!(on(1970, 1, 1), Some(Day::after_1970(0)));
        assert_eq!(on(2028, 2, 29), Some(Day::after_1970(21_243)));
        for n in -40_000..80_000 {
            assert_eq!(Day::after_1970(n).since_1970(), n);
        }
        assert_eq!(TODAY.weekday(), 1, "a Tuesday");
        assert_eq!(TODAY.in_full(), format!("Tuesday, {TODAY}"));
        assert_eq!(TODAY.to_string(), "December 22, 2026");
    }

    #[test]
    fn knows_which_day_you_mean() {
        let said = |text: &str| said(text, text, TODAY);
        assert_eq!(said("January 15"), on(2027, 1, 15));
        assert_eq!(said("the 15th of January"), on(2027, 1, 15));
        assert_eq!(said("Dec 24"), on(2026, 12, 24));
        assert_eq!(said("3 March 2028"), on(2028, 3, 3));
        assert_eq!(said("2027-02-03"), on(2027, 2, 3));
        assert_eq!(said("2/3/2027"), on(2027, 2, 3));
        assert_eq!(said("23.2.2027"), on(2027, 2, 23));
        assert_eq!(said("the 24th"), on(2026, 12, 24));
        assert_eq!(said("the 5th"), on(2027, 1, 5), "the next one");
        assert_eq!(said("the 31st"), on(2026, 12, 31));
        assert_eq!(said("today"), Some(TODAY));
        assert_eq!(said("tomorrow"), on(2026, 12, 23));
        assert_eq!(said("the day after tomorrow"), on(2026, 12, 24));
        assert_eq!(said("Friday"), on(2026, 12, 25));
        assert_eq!(said("next Friday"), on(2027, 1, 1));
        assert_eq!(said("next Monday"), on(2026, 12, 28));
        assert_eq!(said("in two weeks"), on(2027, 1, 5));
        assert_eq!(said("in 3 days"), on(2026, 12, 25));
        for no_day in ["at 7 pm", "Rome", "it may rain", "April 31", "7.30"] {
            assert_eq!(said(no_day), None, "{no_day}");
        }
    }

    #[test]
    fn the_month_can_be_somewhere_else() {
        let all = "from the 12th to the 16th of January for three adults";
        assert_eq!(said("12th", all, TODAY), on(2027, 1, 12));
        assert_eq!(said("the 16th of January", all, TODAY), on(2027, 1, 16));
        let all = "from the 28th of January to the 2nd of February";
        assert_eq!(said("28th of January", all, TODAY), on(2027, 1, 28));
        assert_eq!(said("the 2nd", "leave on the 2nd", TODAY), on(2027, 1, 2));
    }

    fn items(names: &[String]) -> Vec<Item> {
        let item = |name: &String| Item {
            name: name.clone(),
            kind: "text".into(),
            ..Item::default()
        };
        names.iter().map(item).collect()
    }
    /// A calendar with only numbers, which also shows some days of the months around it.
    fn numbers(month: &str, before: std::ops::Range<u32>, days: u32) -> Vec<Item> {
        let mut names: Vec<String> = ["‹", month, "›", "Mo", "Tu"].map(String::from).into();
        names.extend(before.chain(1..days + 1).chain(1..11).map(|day| day.to_string()));
        items(&names)
    }

    #[test]
    fn only_the_last_days_of_a_month_can_be_left() {
        let mut names = vec!["‹".to_owned(), "December 2026".into(), "›".into()];
        names.extend((22..=31).chain(1..=3).map(|day: u32| day.to_string()));
        let shown = items(&names);
        let step = |year, month, day| next_step(&shown, Day { year, month, day });
        assert_eq!(step(2026, 12, 30), Some(Step::Take(3 + 8)));
        assert_eq!(step(2026, 12, 3), None, "that 3 is in January");
        assert_eq!(step(2027, 1, 3), Some(Step::Turn(2)));
        assert_eq!(
            next_step(
                &shown[..13],
                Day {
                    year: 2026,
                    month: 12,
                    day: 31
                }
            ),
            Some(Step::Take(12))
        );
    }

    #[test]
    fn finds_a_day_by_its_full_name() {
        let mut names = vec![
            "Previous Month".to_owned(),
            "January 2027".into(),
            "Next Month".into(),
        ];
        names.extend((1..=31).map(|day| format!("Choose Friday, January {day}th, 2027")));
        let shown = items(&names);
        assert!(is_calendar(&shown));
        let step = |month, day| {
            let year = 2027;
            next_step(&shown, Day { year, month, day })
        };
        assert_eq!(step(1, 15), Some(Step::Take(17)));
        assert_eq!(step(3, 1), Some(Step::Turn(2)));
        let earlier = Day {
            year: 2026,
            month: 12,
            day: 24,
        };
        assert_eq!(next_step(&shown, earlier), Some(Step::Turn(0)));
    }

    #[test]
    fn finds_a_day_by_its_number() {
        let shown = numbers("February 2027", 25..32, 28);
        assert!(is_calendar(&shown));
        let step = |month, day| {
            next_step(
                &shown,
                Day {
                    year: 2027,
                    month,
                    day,
                },
            )
        };
        let name = |step: Option<Step>| match step {
            Some(Step::Take(i)) => (i, shown[i].name.as_str()),
            other => panic!("{other:?}"),
        };
        assert_eq!(name(step(2, 5)), (16, "5"));
        assert_eq!(name(step(2, 28)), (39, "28"), "not the one of January");
        assert_eq!(step(4, 5), Some(Step::Turn(2)));
        assert_eq!(step(1, 28), Some(Step::Turn(0)), "it could be in the wrong month");
    }

    #[test]
    fn buttons_for_a_day_are_lists_of_days() {
        let marked = |names: &[&str]| {
            let mut shown = items(&names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>());
            for item in &mut shown {
                item.kind = "button".into();
            }
            mark_buttons(&mut shown);
            let lists = shown.into_iter().filter(|item| item.kind == "popup");
            lists.map(|item| item.name).collect::<Vec<_>>()
        };
        let names = [
            "Pick a delivery day",
            "Add dates",
            "March 3, 2027",
            "Today",
            "Check out",
            "Update",
        ];
        assert_eq!(marked(&names), names[..3]);
        assert_eq!(marked(&["Tell me about the best day of the year"]), [""; 0]);
        let days: Vec<String> = (1..=31).map(|day| format!("Friday, March {day}, 2027")).collect();
        let mut open: Vec<&str> = days.iter().map(String::as_str).collect();
        open.push("March 2027");
        assert_eq!(marked(&open), [""; 0], "it is open already");
    }

    #[test]
    fn of_two_months_it_takes_the_right_one() {
        let mut shown = numbers("March 2027", 0..0, 31);
        shown.truncate(36);
        let second = shown.len();
        shown.extend(numbers("April 2027", 0..0, 30));
        let step = next_step(
            &shown,
            Day {
                year: 2027,
                month: 4,
                day: 3,
            },
        );
        assert_eq!(step, Some(Step::Take(second + 7)));
        let step = next_step(
            &shown,
            Day {
                year: 2027,
                month: 3,
                day: 3,
            },
        );
        assert_eq!(step, Some(Step::Take(7)));
    }

    #[test]
    fn late_in_the_month_few_days_are_left() {
        // The days before today are greyed out.
        let with = |days: &[String]| {
            let mut names = vec![
                "Previous month".to_owned(),
                "December 2026".into(),
                "Next month".into(),
            ];
            names.extend_from_slice(days);
            is_calendar(&items(&names))
        };
        let full = |day: u32| format!("Thursday, December {day}, 2026");
        let numbers = |days: std::ops::Range<u32>| days.map(|day| day.to_string()).collect::<Vec<_>>();
        assert!(with(&(22..32).map(full).collect::<Vec<_>>()));
        assert!(with(&[full(31)]));
        assert!(with(&numbers(22..32)));
        assert!(!with(&numbers(1..9)), "those are pages");
        assert!(!with(&[]));
        // Nothing turns it.
        assert!(!is_calendar(&items(&["December 2026".into(), full(31)])));
    }

    #[test]
    fn a_list_of_things_is_no_calendar() {
        let sizes: Vec<String> = (30..60).map(|n| n.to_string()).collect();
        assert!(!is_calendar(&items(&sizes)));
        let people: Vec<String> = (1..=30).map(|n| n.to_string()).collect();
        assert!(!is_calendar(&items(&people)), "it has no month");
    }
}
