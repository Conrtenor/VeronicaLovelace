//! "On January 8 at half past five": days and times are clear words. So no model is needed to understand them,
//! nor to find the calendar, the field or the button for them.

use super::calendar::{self, Day};
use super::form::{self, alike, meant, tells};
use super::{matcher, words};
use crate::view::{Item, View};

/// After midnight.
type Minutes = u32;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum When {
    Day(Day),
    /// "At 8" is one of these, and the first is more likely.
    At(Minutes, Option<Minutes>),
    After(Minutes),
    Before(Minutes),
    /// "In the evening"
    Within(Minutes, Minutes),
}

/// Many things have two of them: when you pick up a car, and when you bring it back.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Side {
    Begin,
    End,
}

/// A day or a time that you said.
#[derive(Debug, Clone, PartialEq)]
pub struct Moment {
    pub when: When,
    /// Your words for it.
    pub said: String,
    side: Option<Side>,
    /// Your words before it. They may say what it is for.
    beside: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Moments {
    pub all: Vec<Moment>,
    /// What you said besides them.
    pub rest: String,
}

/// What to do for a moment.
#[derive(Debug, Clone, PartialEq)]
pub enum Place {
    /// Write this there, or choose it in that list.
    Fill(usize, String),
    Click(usize),
    /// It is chosen already.
    Is(usize),
    /// The calendar that is open.
    Calendar,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Missing {
    Nowhere,
    /// There are several, and nothing says which one.
    Unclear,
}

/// These stand before a time. Without one of them, 8 is only a number.
const BEFORE_TIMES: [&str; 11] = [
    "after", "around", "at", "before", "by", "from", "past", "since", "till", "to", "until",
];
/// These stand before a day or a time and mean nothing without it.
const BEFORE: [&str; 12] = [
    "around", "at", "between", "by", "for", "from", "on", "since", "the", "till", "to", "until",
];
/// If one of these comes next, the number was not for something like "5 people".
const NEXT: [&str; 18] = [
    "and", "at", "but", "by", "for", "if", "in", "on", "or", "please", "sharp", "so", "then", "this", "till",
    "to", "until", "with",
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Part {
    Morning,
    Afternoon,
    Evening,
}

impl Part {
    /// "Dinner at 8" is in the evening.
    fn meant_by(word: &str) -> Option<Self> {
        match word {
            "morning" | "breakfast" | "brunch" => Some(Self::Morning),
            "afternoon" | "lunch" => Some(Self::Afternoon),
            "evening" | "night" | "tonight" | "dinner" | "drinks" | "supper" => Some(Self::Evening),
            _ => None,
        }
    }

    fn is_afternoon(self, hour: u32) -> bool {
        match self {
            Self::Morning => false,
            Self::Afternoon => !(9..12).contains(&hour),
            Self::Evening => hour < 12,
        }
    }

    fn hours(self) -> When {
        let (begin, end) = match self {
            Self::Morning => (5, 12),
            Self::Afternoon => (12, 17),
            Self::Evening => (17, 24),
        };
        When::Within(begin * 60, end * 60)
    }

    /// "In the evening", "at night" or "this morning", and how long that is.
    fn phrase(words: &[String]) -> Option<(usize, Self)> {
        let at = |i: usize| words.get(i).map_or("", String::as_str);
        let (n, word) = match (at(0), at(1), at(2)) {
            ("in", "the", word) => (3, word),
            ("at", "night", _) => (2, "night"),
            ("this", word, _) => (2, word),
            _ => return None,
        };
        let is_part = ["morning", "afternoon", "evening", "night"].contains(&word);
        Some((n, Self::meant_by(word).filter(|_| is_part)?))
    }
}

/// A time on the clock.
#[derive(Debug, Clone, Copy)]
struct Clock {
    hour: u32,
    minute: u32,
    /// Is it after noon? Only "5 pm" and "17:00" tell.
    afternoon: Option<bool>,
    /// It can be nothing else. 8 could be.
    sure: bool,
}

impl Clock {
    /// At the beginning of these words, and how many of them it is.
    fn read(words: &[String]) -> Option<(usize, Self)> {
        let at = |i: usize| words.get(i).map_or("", String::as_str);
        let sure = |hour, minute| Self {
            hour,
            minute,
            afternoon: None,
            sure: true,
        };
        let fixed = |hour| Self {
            afternoon: Some(hour == 12),
            ..sure(hour, 0)
        };
        match (at(0), at(1)) {
            ("noon" | "midday", _) => return Some((1, fixed(12))),
            ("midnight", _) => return Some((1, fixed(0))),
            ("12", "noon") => return Some((2, fixed(12))),
            _ => {}
        }
        // "A quarter to nine". "Ten to two" is mostly from ten to two.
        let i = usize::from(at(0) == "a");
        let minutes = match at(i) {
            "half" => Some(30),
            "quarter" => Some(15),
            "twenty-five" => Some(25),
            "twenty" => Some(20),
            word => number(word).filter(|n| [5, 10, 20, 25].contains(n)),
        };
        let hour = number(at(i + 2)).filter(|hour| (1..=12).contains(hour));
        match (minutes, at(i + 1), hour) {
            (Some(minutes), "past", Some(hour)) => return Some((i + 3, sure(hour, minutes))),
            (Some(15), "to", Some(hour)) if at(i) == "quarter" => {
                return Some((i + 3, sure(if hour == 1 { 12 } else { hour - 1 }, 45)));
            }
            _ => {}
        }
        let word = at(0);
        let end = word.find(|c: char| !c.is_ascii_digit() && !":.".contains(c));
        let (digits, half) = word.split_at(end.unwrap_or(word.len()));
        let mut n = 1;
        let (hour, minute) = match digits.split_once([':', '.']) {
            Some((hour, minute)) if minute.len() == 2 => (hour.parse().ok()?, Some(minute.parse().ok()?)),
            Some(_) => return None,
            None if digits.is_empty() => {
                let minute = match (at(1), at(2)) {
                    ("fifteen", _) => Some(15),
                    ("thirty", _) => Some(30),
                    ("forty-five", _) => Some(45),
                    _ => None,
                };
                n += usize::from(minute.is_some());
                (number(word)?, minute)
            }
            None => (number(digits)?, None),
        };
        let half = match half {
            "" => at(n),
            half if digits.is_empty() || ["am", "pm"].contains(&half) => half,
            _ => return None,
        };
        let half = if digits.is_empty() { at(n) } else { half };
        let afternoon = match half {
            "am" => Some(false),
            "pm" => Some(true),
            _ => None,
        };
        if afternoon.is_some() && !word.ends_with(half) {
            n += 1;
        }
        let is_clock = ["o'clock", "o’clock", "oclock"].contains(&at(n));
        n += usize::from(is_clock);
        let is_whole = hour > 12 || hour == 0 || digits.len() > 1 && digits.starts_with('0');
        if hour > 23
            || minute.is_some_and(|minute| minute > 59)
            || afternoon.is_some() && is_whole && hour > 12
        {
            return None;
        }
        let clock = Self {
            hour,
            minute: minute.unwrap_or(0),
            afternoon: afternoon.or(is_whole.then_some(hour >= 12)),
            sure: afternoon.is_some() || is_clock || minute.is_some() && !digits.contains('.'),
        };
        Some((n, clock))
    }

    /// When that is, and when it could be as well.
    fn times(self, part: Option<Part>) -> (Minutes, Option<Minutes>) {
        let is = |afternoon: bool| match (self.hour, afternoon) {
            (12, false) => self.minute,
            (hour @ 1..12, true) => (hour + 12) * 60 + self.minute,
            (hour, _) => hour * 60 + self.minute,
        };
        match (self.afternoon, part) {
            (Some(afternoon), _) => (is(afternoon), None),
            (None, Some(part)) => (is(part.is_afternoon(self.hour)), None),
            // Few things begin at 4 in the morning.
            (None, None) => {
                let likely = !(7..12).contains(&self.hour);
                (is(likely), Some(is(!likely)))
            }
        }
    }
}

fn number(word: &str) -> Option<u32> {
    let word = meant(word).pop()?;
    word.parse().ok().filter(|_| word.len() < 3)
}

fn plain(word: &str) -> String {
    let word = word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    match word.as_str() {
        "a.m" => "am".into(),
        "p.m" => "pm".into(),
        // "5p.m."
        _ => word.replace("a.m", "am").replace("p.m", "pm"),
    }
}

/// How many of these words are a day.
fn day_at(words: &[String], all: &str, today: Day) -> Option<(usize, Day)> {
    const PARTS: [&str; 13] = [
        "the", "of", "day", "days", "after", "in", "next", "this", "coming", "today", "tonight", "tomorrow",
        "week",
    ];
    let is_part = |word: &&String| {
        PARTS.contains(&word.as_str())
            || word.as_str() == "weeks"
            || number(word).is_some()
            || calendar::is_part(word)
    };
    if let Some(found) = calendar::with_name(words, today) {
        return Some(found);
    }
    let small = ["the", "of", "in", "after", "this"];
    let most = words.iter().take(7).take_while(is_part).count();
    let day = |n: usize| {
        let tells = |word: &String| {
            !small.contains(&word.as_str()) && word.contains(|c: char| c.is_alphabetic() || "/.-".contains(c))
        };
        words[..n].iter().any(tells).then_some(())?;
        calendar::said(&words[..n].join(" "), all, today)
    };
    let begins = |word: &String| !["of", "after", "day", "days", "week", "weeks"].contains(&word.as_str());
    words.first().filter(|word| begins(word))?;
    let longest = (1..=most).rev().find_map(day)?;
    let mut n = (1..=most).find(|&n| day(n) == Some(longest))?;
    // "The 12th" is enough in January, but its month belongs to it as well.
    let belongs =
        |word: &String| ["of", "the"].contains(&word.as_str()) || calendar::is_part_of(word, longest);
    let more = words[n..].iter().take_while(|word| belongs(word)).count();
    let small_at_end = |n: &usize| *n > 0 && small.contains(&words[*n - 1].as_str());
    n += more;
    while small_at_end(&n) {
        n -= 1;
    }
    Some((n, longest))
}

/// What shows another day, if this is about exactly one and that is not the one it shows now.
pub fn other_day(view: &View, question: &str, today: Day) -> Option<usize> {
    let mut days = said(question, today)
        .all
        .into_iter()
        .filter_map(|moment| match moment.when {
            When::Day(day) => Some(day),
            _ => None,
        });
    let (day, None) = (days.next()?, days.next()) else {
        return None;
    };
    let i = day_button(view, day, today).ok()?;
    (!view.items[i].name.ends_with(", on")).then_some(i)
}

/// A part of the request that is a day or a time.
struct Found {
    begin: usize,
    /// Where it begins without "at".
    core: usize,
    end: usize,
    /// `None` if it only belongs to another one.
    when: Option<When>,
    is_certain: bool,
}

/// All days and times in the request.
pub fn said(request: &str, today: Day) -> Moments {
    let raw: Vec<&str> = request.split_whitespace().collect();
    let words: Vec<String> = raw.iter().map(|word| plain(word)).collect();
    let mut found: Vec<Found> = vec![];
    // Where it says "the day before" another one.
    let mut shifted = vec![];
    let mut i = 0;
    while i < words.len() {
        let repeats = i > 0 && ["every", "each"].contains(&words[i - 1].as_str());
        match day_at(&words[i..], request, today).filter(|_| !repeats) {
            Some((n, day)) => {
                // "The day before Christmas Eve"
                let shift = match words[..i] {
                    [.., ref unit, ref way] if unit == "day" && way == "before" => -1,
                    [.., ref unit, ref way] if unit == "day" && way == "after" => 1,
                    _ => 0,
                };
                let start = if shift == 0 { i } else { i - 2 };
                shifted.extend((shift != 0).then_some(start));
                let day = day.plus(shift);
                let before = words[..start].iter().rev();
                let small = before.take_while(|word| BEFORE.contains(&word.as_str())).count();
                found.push(Found {
                    begin: start - small,
                    core: start,
                    end: i + n,
                    when: Some(When::Day(day)),
                    is_certain: true,
                });
                i += n;
            }
            None => i += 1,
        }
    }
    let has_day = !found.is_empty();
    let days: Vec<_> = found.iter().map(|day| day.core..day.end).collect();
    let in_day = |i: usize| days.iter().any(|day| day.contains(&i));
    // "Dinner on Friday at 8"
    let mut parts = words.iter().filter_map(|word| Part::meant_by(word));
    let part = parts.next().filter(|part| parts.all(|other| other == *part));

    let mut times: Vec<Found> = vec![];
    i = 0;
    while i < words.len() {
        if let Some((n, when, is_certain)) = between(&raw, &words, &in_day, i) {
            times.push(Found {
                begin: i,
                core: i,
                end: i + n,
                when: Some(when),
                is_certain,
            });
            i += n;
            continue;
        }
        // "On Friday evening"
        let after_day = i > 0 && in_day(i - 1) && !in_day(i);
        let short = Part::meant_by(&words[i])
            .filter(|_| {
                after_day && ["morning", "afternoon", "evening", "night"].contains(&words[i].as_str())
            })
            .map(|part| (1, part));
        if let Some((n, part)) = Part::phrase(&words[i..]).or(short) {
            times.push(Found {
                begin: i,
                core: i,
                end: i + n,
                when: Some(part.hours()),
                is_certain: true,
            });
            i += n;
            continue;
        }
        let time = (!in_day(i))
            .then(|| time_at(&raw, &words, i, part, &in_day))
            .flatten();
        i = time.as_ref().map_or(i + 1, |time| time.end);
        times.extend(time);
    }
    let is_part = |time: &Found| {
        ["in", "at", "this", "morning", "afternoon", "evening", "night"].contains(&words[time.core].as_str())
    };
    let is_clock = |time: &Found| !(matches!(time.when, Some(When::Within(..))) && is_part(time));
    let is_clear = has_day || times.iter().any(|time| time.is_certain && is_clock(time));
    times.retain(|time| time.is_certain || is_clear);
    // "In the evening, after 5 pm" is one time.
    if times.iter().any(is_clock) {
        for time in times.iter_mut().filter(|time| !is_clock(time)) {
            time.when = None;
        }
    }
    found.extend(times);
    found.sort_by_key(|found| found.begin);

    let is_taken = |i: &usize| found.iter().any(|found| (found.begin..found.end).contains(i));
    let mut rest: Vec<String> = vec![];
    for (i, word) in raw.iter().enumerate() {
        match rest.last_mut() {
            // The comma after a day now ends what was before it.
            Some(last) if is_taken(&i) => {
                if word.ends_with([',', ';']) && !last.ends_with([',', ';']) {
                    last.push(',');
                }
            }
            None if is_taken(&i) => {}
            _ => rest.push((*word).into()),
        }
    }
    let mut all: Vec<Moment> = vec![];
    let mut last = 0;
    for Found { core, end, when, .. } in found {
        let Some(when) = when else { continue };
        let said = raw[core..end].join(" ");
        let is_same = |other: &&Moment| is_day(other.when) == is_day(when);
        let before = all.iter().rev().find(is_same);
        let beside = words[last.min(core)..core].to_vec();
        let mut side = side(&beside, before.is_some());
        let is_pair = before.is_some_and(|other| other.beside.last().is_some_and(|word| word == "between"));
        if is_pair && beside.first().is_some_and(|word| word == "and") {
            side = Some(Side::End);
        }
        if side.is_none() && beside.iter().all(|word| BEFORE.contains(&word.as_str())) {
            // "Pick it up on Friday at 9"
            side = all
                .last()
                .filter(|other| is_day(other.when) != is_day(when))
                .and_then(|it| it.side);
        }
        if side == Some(Side::Begin) && before.is_some_and(|other| other.side == side) {
            side = Some(Side::End);
        }
        let is_same_day = all.last().is_some_and(|other| !is_day(other.when));
        let when = match (before.map(|other| other.when), when) {
            // "From 9 to 5", but not "on January 8 at 9 and on January 9 at 8"
            (Some(When::At(begin, _)), When::At(end, Some(other)))
                if side == Some(Side::End) && end <= begin && other > begin && is_same_day =>
            {
                When::At(other, None)
            }
            (_, when) => when,
        };
        let said = match when {
            // Nobody else knows which day is before that.
            When::Day(day) if shifted.contains(&core) => day.to_string(),
            _ => said,
        };
        all.push(Moment {
            when,
            said: said
                .trim_start_matches("the ")
                .trim_end_matches([',', ';', '!', '?', '.'])
                .into(),
            side,
            beside,
        });
        last = end;
    }
    Moments {
        all,
        rest: rest.join(" ").trim_end_matches([',', ';']).into(),
    }
}

impl Moments {
    /// "From 10 to 11" is one time, if there is nothing that only is for when it ends.
    pub fn for_this(mut self, view: &View) -> Self {
        let is_time = |i: &usize| !is_day(self.all[*i].when);
        let times: Vec<usize> = (0..self.all.len()).filter(is_time).collect();
        let &[first, second] = times.as_slice() else {
            return self;
        };
        let has_end = fields(view, false)
            .iter()
            .any(|field| field.side == Some(Side::End));
        let (begin, end) = (&self.all[first], &self.all[second]);
        let (When::At(from, _), When::At(to, _)) = (begin.when, end.when) else {
            return self;
        };
        if has_end || begin.side != Some(Side::Begin) || end.side != Some(Side::End) || from >= to {
            return self;
        }
        self.all[first].said = format!("between {} and {}", begin.said, end.said);
        self.all[first].when = When::Within(from, to);
        self.all.remove(second);
        self
    }
}

/// "Between 10 and 11", how many words that is, and whether it can only be about times.
fn between(
    raw: &[&str],
    words: &[String],
    in_day: &dyn Fn(usize) -> bool,
    i: usize,
) -> Option<(usize, When, bool)> {
    words.get(i).filter(|word| *word == "between")?;
    let (n, first) = Clock::read(&words[i + 1..])?;
    let and = i + 1 + n;
    words.get(and).filter(|word| *word == "and")?;
    let (n, second) = Clock::read(&words[and + 1..])?;
    let end = and + 1 + n;
    let is_alone = raw[end - 1].ends_with([',', '.', ';', '?', '!'])
        || in_day(end)
        || words.get(end).is_none_or(|word| NEXT.contains(&word.as_str()));
    let is_sure = first.sure || second.sure;
    let times = format!(
        "{} to {}",
        words[i + 1..and].join(" "),
        words[and + 1..end].join(" ")
    );
    match read_time(&times, true)? {
        (from, Some(to)) if is_alone || is_sure => Some((end - i, When::Within(from, to), is_sure)),
        _ => None,
    }
}

/// A time that begins with this word.
fn time_at(
    raw: &[&str],
    words: &[String],
    i: usize,
    part: Option<Part>,
    in_day: &dyn Fn(usize) -> bool,
) -> Option<Found> {
    let before = Some(words[i].as_str()).filter(|word| BEFORE_TIMES.contains(word));
    let mut core = i + usize::from(before.is_some());
    if before.is_some()
        && words
            .get(core)
            .is_some_and(|word| ["about", "around", "exactly"].contains(&word.as_str()))
    {
        core += 1;
    }
    let (n, clock) = Clock::read(&words[core.min(words.len())..])?;
    let mut end = core + n;
    if (core..end).any(in_day) {
        return None;
    }
    let ends = raw[end - 1].ends_with([',', '.', ';', '?', '!']);
    let own = Part::phrase(&words[end..]).filter(|_| !ends);
    let next = words.get(end).map(String::as_str);
    let is_alone = ends || own.is_some() || in_day(end) || next.is_none_or(|word| NEXT.contains(&word));
    if !clock.sure && (before.is_none() || !is_alone) {
        return None;
    }
    end += own.map_or(0, |(n, _)| n);
    let (time, other) = clock.times(own.map(|(_, part)| part).or(part));
    let (when, core) = match before {
        Some("after" | "past") => (When::After(time), i),
        Some("before" | "by") => (When::Before(time), i),
        _ => (When::At(time, other), core),
    };
    Some(Found {
        begin: i,
        core,
        end,
        when: Some(when),
        is_certain: clock.sure || own.is_some() || before == Some("at"),
    })
}

fn is_day(when: When) -> bool {
    matches!(when, When::Day(_))
}

/// Do these words say when it begins or when it ends? "To" only does after another day.
fn side(words: &[String], is_second: bool) -> Option<Side> {
    let clear = |(i, word): (usize, &String)| match (word.as_str(), words.get(i + 1).map(String::as_str)) {
        ("check", Some("in")) => Some(Side::Begin),
        ("check", Some("out")) => Some(Side::End),
        (word, _) => match word {
            "arrival" | "arrive" | "arrives" | "arriving" | "begin" | "beginning" | "begins" | "checkin"
            | "collect" | "depart" | "departing" | "departs" | "departure" | "leave" | "leaves"
            | "leaving" | "outbound" | "pick" | "pickup" | "start" | "starting" | "starts" => {
                Some(Side::Begin)
            }
            "back" | "checkout" | "drop" | "dropoff" | "end" | "ending" | "ends" | "finish" | "finishes"
            | "return" | "returning" | "returns" => Some(Side::End),
            _ => None,
        },
    };
    let small = |word: &String| match word.as_str() {
        "from" | "between" => Some(Side::Begin),
        "until" | "till" | "through" => Some(Side::End),
        "to" if is_second => Some(Side::End),
        _ => None,
    };
    words
        .iter()
        .enumerate()
        .rev()
        .find_map(clear)
        .or_else(|| words.iter().rev().find_map(small))
}

/// The month you want to see, if that is all you want.
pub fn month(request: &str, today: Day) -> Option<Day> {
    let raw: Vec<&str> = request.split_whitespace().collect();
    let words: Vec<String> = raw.iter().map(|word| plain(word)).collect();
    let i = words.iter().rposition(|word| calendar::month(word).is_some())?;
    // "May I see it?"
    let is_name = words[i] != "may" || i > 0 && raw[i].starts_with('M');
    let year = words.get(i + 1).and_then(|word| calendar::year(word));
    let is_last = i + 1 + usize::from(year.is_some()) == words.len();
    let rest = meant(&words[..i].join(" "));
    let small = ["calendar", "free", "month", "open", "see", "show", "turn", "what"];
    let is_all = rest
        .iter()
        .all(|word| !tells(word) || small.contains(&word.as_str()));
    let month = calendar::month(&words[i])?;
    let next = today.year + i32::from(month < today.month);
    (i > 0 && is_name && is_last && is_all).then_some(Day {
        year: year.unwrap_or(next),
        month,
        day: 1,
    })
}

/// A field or a list for days or times.
struct Field {
    at: usize,
    side: Option<Side>,
    /// What it is called, without the words that all of them have.
    name: Vec<String>,
    fit: Fit,
    /// "Date of birth". That is never next week.
    is_past: bool,
}

fn fields(view: &View, for_days: bool) -> Vec<Field> {
    let fits = |item: &&Item| {
        let is_field = ["field", "popup"].contains(&item.kind.as_str()) && !item.around && !item.dial;
        is_field
            && if for_days {
                is_for_days(item)
            } else {
                is_for_times(item)
            }
    };
    let field = |(at, item): (usize, &Item)| {
        let label = words(matcher::label(item));
        let common = ["date", "dates", "day", "days", "hour", "time", "times"];
        let is_common = |word: &String| common.contains(&word.as_str());
        let name: Vec<String> = label
            .iter()
            .filter(|word| tells(word) && !is_common(word))
            .cloned()
            .collect();
        let is_side = |word: &String| {
            word == "check" || word == "out" || side(std::slice::from_ref(word), true).is_some()
        };
        let side = side(&label, true);
        let fit = match () {
            () if name.iter().all(is_side) => Fit::Main,
            () if label.iter().any(is_common) || side.is_some() => Fit::Special,
            () => Fit::Last,
        };
        Field {
            at,
            side,
            fit,
            is_past: name.iter().any(|word| alike(word, "born")),
            name,
        }
    };
    let all = view.items.iter().enumerate();
    let mut fields: Vec<Field> = all.filter(|(_, item)| fits(item)).map(field).collect();
    // In a hotel, you arrive first and depart then.
    if let [first, second] = fields.as_mut_slice()
        && first.side == Some(Side::Begin)
        && second.side == first.side
    {
        second.side = Some(Side::End);
    }
    fields
}

fn is_for_days(item: &Item) -> bool {
    let any = Day {
        year: 2026,
        month: 12,
        day: 31,
    };
    calendar::is_for_days(&item.name)
        || day_like(&item.hint, any).is_some()
        || calendar::is_for_days(&item.hint)
}

fn is_for_times(item: &Item) -> bool {
    let says = |text: &str| {
        let words = words(text);
        let has = |word: &str| words.iter().any(|other| other == word);
        words.len() <= 5 && (has("time") || has("hour")) && !has("zone")
    };
    let is_when = || words(matcher::label(item)) == ["when"];
    let shows = item.kind == "popup" && (is_when() || read_time(matcher::value(item), true).is_some());
    says(matcher::label(item)) || says(&item.hint) || time_like(&item.hint, 0).is_some() || shows
}

/// How sure it is that a field is meant.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Fit {
    /// You said its name.
    Named,
    /// It is the one for days or times, like "Date" or "Starts".
    Main,
    /// It is for a day or a time, but it says which: "Entry time". A button for that day is better.
    Special,
    /// Only its form says that it takes a day or a time: "Remind me at".
    Last,
}

/// The one of these that this is for.
fn field_for(fields: &[Field], moment: &Moment, is_only: bool) -> Result<(usize, Fit), Missing> {
    let only = |fits: &dyn Fn(&&Field) -> bool| {
        let mut fitting = fields.iter().filter(fits);
        fitting
            .next()
            .filter(|_| fitting.next().is_none())
            .map(|field| field.at)
    };
    let is_named = |field: &&Field| {
        let is_said = |word: &String| moment.beside.iter().any(|other| alike(word, other));
        !field.name.is_empty() && field.name.iter().all(is_said)
    };
    if fields.is_empty() {
        return Err(Missing::Nowhere);
    }
    if let Some(at) = only(&is_named) {
        return Ok((at, Fit::Named));
    }
    let is_free = |field: &&Field| !field.is_past;
    let fits = [Fit::Main, Fit::Special, Fit::Last];
    let has = |fit: &Fit| fields.iter().filter(is_free).any(|field| field.fit == *fit);
    let fit = fits.into_iter().find(has).ok_or(Missing::Nowhere)?;
    // "On May 5" may still be your birthday, if there is no better place.
    let is_best = |field: &&Field| field.fit == fit && (is_free(field) || fit == Fit::Last);
    let by_side = |side: Side| only(&|field| is_best(field) && field.side == Some(side));
    // It may be about the other one, which is not there.
    let is_other =
        |field: &&Field| moment.side.is_some() && field.side.is_some() && moment.side != field.side;
    let at = moment
        .side
        .and_then(by_side)
        .or_else(|| {
            let mut best = fields.iter().filter(is_best);
            let first = best.next().filter(|_| best.next().is_none());
            first.filter(|field| !is_other(field)).map(|field| field.at)
        })
        // One day alone is when it begins.
        .or_else(|| by_side(Side::Begin).filter(|_| moment.side.is_none() && is_only));
    let missing = if fit == Fit::Main {
        Missing::Unclear
    } else {
        Missing::Nowhere
    };
    at.map(|at| (at, fit)).ok_or(missing)
}

/// Where this one goes.
pub fn place(view: &View, said: &Moments, which: usize, today: Day) -> Result<Place, Missing> {
    let moment = &said.all[which];
    let for_day = is_day(moment.when);
    let is_only = said
        .all
        .iter()
        .filter(|other| is_day(other.when) == for_day)
        .count()
        == 1;
    let all = fields(view, for_day);
    let field = field_for(&all, moment, is_only);
    let fill = |at: usize| {
        let item = &view.items[at];
        let text = match moment.when {
            _ if item.kind == "popup" => None,
            When::Day(day) => day_like(&item.hint, day),
            When::At(time, _) | When::After(time) | When::Before(time) => time_like(&item.hint, time),
            When::Within(..) => return Err(Missing::Nowhere),
        };
        Ok(Place::Fill(at, text.unwrap_or_else(|| moment.said.clone())))
    };
    let time = if for_day {
        Err(Missing::Nowhere)
    } else {
        time_button(view, moment.when, &said.rest)
    };
    match (field, time) {
        // "The English tour at 2 pm" is not when you come in.
        (Ok((_, Fit::Main)) | Err(Missing::Unclear), Ok((at, true))) if is_choice(&view.items[at]) => {}
        (Ok((at, Fit::Named | Fit::Main)), _) => return fill(at),
        (Err(Missing::Unclear), _) => return Err(Missing::Unclear),
        _ => {}
    }
    let button = match moment.when {
        When::Day(_) if calendar::is_calendar(&view.items) => return Ok(Place::Calendar),
        When::Day(day) => day_button(view, day, today),
        _ => time.map(|(at, _)| at),
    };
    match (button, field) {
        (Ok(at), _) if view.items[at].name.ends_with(", on") => Ok(Place::Is(at)),
        (Ok(at), _) => Ok(Place::Click(at)),
        (_, Ok((at, _))) => fill(at),
        // "Birthday" or "Wedding"?
        (Err(_), _) if !all.is_empty() => Err(Missing::Unclear),
        (Err(missing), _) => Err(missing),
    }
}

/// Without the days of a calendar. One that was not there at first belongs to the field that opened it.
pub fn without_calendar(mut view: View) -> View {
    if calendar::is_calendar(&view.items) {
        view.items.retain(|item| !calendar::is_day(&item.name));
    }
    view
}

/// Is this a day in the calendar, but not one that you said?
pub fn is_other_day(view: &View, at: usize, request: &str, today: Day) -> bool {
    let days: Vec<Day> = said(request, today)
        .all
        .into_iter()
        .filter_map(|moment| match moment.when {
            When::Day(day) => Some(day),
            _ => None,
        })
        .collect();
    let is_it = |day: &Day| calendar::next_step(&view.items, *day) == Some(calendar::Step::Take(at));
    let is_day = calendar::is_calendar(&view.items) && calendar::is_day(&view.items[at].name);
    is_day && !days.is_empty() && !days.iter().any(is_it)
}

fn is_button(item: &Item) -> bool {
    !item.around && ["button", "option", "tab", "link", "checkbox"].contains(&item.kind.as_str())
}

/// "Today", "Wed 23" and "Thu 24" side by side.
fn day_button(view: &View, wanted: Day, today: Day) -> Result<usize, Missing> {
    let days: Vec<(usize, Day)> = view
        .items
        .iter()
        .enumerate()
        .filter(|(_, item)| is_button(item))
        .filter_map(|(i, item)| Some((i, calendar::named(matcher::label(item), today)?)))
        .collect();
    let mut fitting = days.iter().filter(|(_, day)| *day == wanted);
    match (fitting.next(), fitting.next()) {
        // One alone goes back to today in many apps.
        (Some((i, _)), None) if days.len() > 1 => Ok(*i),
        (Some(_), Some(_)) => Err(Missing::Unclear),
        _ => Err(Missing::Nowhere),
    }
}

/// The time in this name, and when it ends. The `whole` name has to be about it.
fn read_time(name: &str, whole: bool) -> Option<(Minutes, Option<Minutes>)> {
    let name = name.replace(['–', '—', '-'], " to ");
    let words: Vec<String> = name
        .split_whitespace()
        .map(plain)
        .filter(|word| !word.is_empty())
        .collect();
    let begins = if whole { 0..1 } else { 0..words.len() };
    begins.into_iter().find_map(|i| {
        let (n, first) = Clock::read(words.get(i..)?)?;
        let second = words.get(i + n).filter(|word| *word == "to");
        let second = second.and_then(|_| Clock::read(&words[i + n + 1..]));
        let end = i + n + second.map_or(0, |(n, _)| n + 1);
        if whole && end != words.len() || !first.sure && second.is_none() {
            return None;
        }
        let begin = first.times(None).0;
        // "5 to 9 pm"
        let Some((_, second)) = second else {
            return Some((begin, None));
        };
        let end = second.times(None);
        let later = |begin: Minutes| {
            let ends = [Some(end.0), end.1];
            ends.into_iter().flatten().filter(|end| *end > begin).min()
        };
        let other = first.times(None).1.filter(|_| second.afternoon == Some(true));
        let begin = other
            .filter(|other| begin < *other && *other < end.0)
            .unwrap_or(begin);
        Some((begin, later(begin)))
    })
}

/// How well this fits, where less is better. `None` if it does not.
fn fits(when: When, (begin, end): (Minutes, Option<Minutes>)) -> Option<Minutes> {
    let is_in = |time: Minutes| end.is_some_and(|end| (begin..end).contains(&time));
    match when {
        When::At(time, _) if begin == time => Some(0),
        When::At(time, _) if is_in(time) => Some(1),
        When::At(_, Some(other)) if begin == other => Some(2),
        When::At(_, Some(other)) if is_in(other) => Some(3),
        When::After(time) => (begin >= time).then_some(begin),
        When::Before(time) if end.map_or(begin < time, |end| end <= time) => Some(24 * 60 - begin),
        When::Within(from, to) => (from..to).contains(&begin).then_some(begin),
        _ => None,
    }
}

/// The only one that fits best.
fn best(times: &[(usize, (Minutes, Option<Minutes>))], when: When) -> Result<usize, Missing> {
    let ranks: Vec<_> = times
        .iter()
        .filter_map(|(i, time)| Some((fits(when, *time)?, *i)))
        .collect();
    let first = ranks.iter().min().ok_or(Missing::Nowhere)?;
    let is_only = ranks.iter().filter(|rank| rank.0 == first.0).count() == 1;
    is_only.then_some(first.1).ok_or(Missing::Unclear)
}

/// The time of this button. It can have a name as well: "14:00 English".
fn time_of(item: &Item) -> Option<(Minutes, Option<Minutes>)> {
    is_button(item).then(|| read_time(matcher::label(item), false))?
}

/// Is it only there to be chosen? "Dentist 14:00" on a button may be something in your calendar.
fn is_choice(item: &Item) -> bool {
    item.kind == "option" || is_only_time(item)
}

fn is_only_time(item: &Item) -> bool {
    is_button(item) && read_time(matcher::label(item), true).is_some()
}

/// "10:00 AM" or "17:30". Several films can have the same times, and then you say which film. Also tells whether
/// you did.
fn time_button(view: &View, when: When, rest: &str) -> Result<(usize, bool), Missing> {
    let mut times: Vec<_> = view
        .items
        .iter()
        .enumerate()
        .filter_map(|(i, item)| Some((i, time_of(item)?)))
        .collect();
    let rest: Vec<String> = meant(rest).into_iter().filter(|word| tells(word)).collect();
    let named = |i: usize| {
        let title = meant(&format!("{} {}", title(view, i), matcher::label(&view.items[i])));
        rest.iter()
            .filter(|word| title.iter().any(|other| alike(word, other)))
            .count()
    };
    let most = times.iter().map(|(i, _)| named(*i)).max().unwrap_or(0);
    times.retain(|(i, _)| named(*i) == most && (most > 0 || is_only_time(&view.items[*i])));
    best(&times, when).map(|at| (at, most > 0))
}

/// Is there a place for all of them? Then this is what is still to do with the rest of your words. A time may
/// be missing, if days can be clicked: many pages only show it once you chose the day.
pub fn plan(view: &View, said: &Moments, today: Day) -> Option<Rest> {
    let places: Vec<_> = (0..said.all.len())
        .map(|which| place(view, said, which, today))
        .collect();
    let is_shown_later = |moment: &Moment| {
        !is_day(moment.when)
            && places
                .iter()
                .any(|place| matches!(place, Ok(Place::Calendar | Place::Click(_))))
    };
    // "On Friday or Saturday" is a question.
    if said
        .all
        .iter()
        .any(|moment| moment.beside.iter().any(|word| word == "or"))
    {
        return None;
    }
    let mut used: Vec<usize> = vec![];
    let mut known = vec![];
    for (moment, place) in said.all.iter().zip(&places) {
        match place {
            Ok(Place::Fill(at, _)) if used.contains(at) => return None,
            Ok(Place::Fill(at, _) | Place::Click(at) | Place::Is(at)) => {
                used.push(*at);
                known.push(matcher::label(&view.items[*at]).to_owned());
                known.push(title(view, *at));
            }
            Ok(Place::Calendar) => {}
            Err(Missing::Nowhere) if moment.when == When::Day(today) || is_shown_later(moment) => {}
            Err(_) => return None,
        }
    }
    let found = places.iter().any(Result::is_ok);
    let has_name = |item: &Item| time_of(item).is_some() && !is_only_time(item);
    let has_chosen = used.iter().any(|i| has_name(&view.items[*i]));
    let mut others = view.clone();
    let mut at = 0..;
    others.items.retain(|item| {
        let is_used = at.next().is_some_and(|i| used.contains(&i));
        let is_time = is_only_time(item) || has_chosen && has_name(item);
        let is_day = is_button(item) && calendar::named(matcher::label(item), today).is_some();
        // All days and times have their places, so the others are not for this.
        let is_field = item.kind == "field" && (is_for_days(item) || is_for_times(item));
        !(is_used || is_time || is_day || is_field)
    });
    let mut known = meant(&known.join(" "));
    known.extend(form::about(view));
    let comes_later = said
        .all
        .iter()
        .zip(&places)
        .any(|(moment, place)| place.is_err() && is_shown_later(moment));
    found.then_some(Rest {
        others,
        known,
        comes_later,
    })
}

/// What is left to do once the days and times have their places.
pub struct Rest {
    /// What else is there.
    pub others: View,
    /// Words that only say what the days and times are for.
    known: Vec<String>,
    comes_later: bool,
}

impl Rest {
    /// Could what this is about only be there once the day is chosen? "Lanes on Thursday at 6 pm"
    pub fn may_come_later(&self, text: &str) -> bool {
        const OTHERS: [&str; 6] = ["change", "edit", "move", "open", "see", "show"];
        let words = words(text);
        let is_order = |word: &String| ORDERS.contains(&word.as_str()) || OTHERS.contains(&word.as_str());
        self.comes_later && !words.iter().any(is_order)
    }

    /// These words are for this as well.
    pub fn knows(&mut self, view: &View, used: usize) {
        self.known.extend(meant(matcher::label(&view.items[used])));
        self.known.extend(meant(&title(view, used)));
    }
    /// Does this tell more than what the days and times are for?
    pub fn is_more(&self, text: &str) -> bool {
        says_more(text, &self.known)
    }
}

const ORDERS: [&str; 10] = [
    "cancel", "clear", "close", "delete", "remove", "save", "search", "send", "submit", "undo",
];

/// "Deliver it", "pick up the car" and "set the delivery day to" only say what the day is for.
fn says_more(rest: &str, known: &[String]) -> bool {
    const NOTHING: [&str; 41] = [
        "add", "book", "bring", "can", "change", "check", "choose", "come", "could", "create", "date",
        "dates", "day", "deliver", "get", "give", "how", "like", "move", "new", "o'clock", "open", "pick",
        "plan", "possible", "reserve", "schedule", "see", "select", "set", "show", "switch", "take", "then",
        "time", "turn", "visit", "watch", "what", "when", "which",
    ];

    let said = words(rest);
    // "Bring it" is an order, whatever the verb is.
    let is_order = said.len() > 1
        && ["a", "an", "it", "me", "my", "the", "this", "them", "us"].contains(&said[1].as_str())
        && !ORDERS.contains(&said[0].as_str());
    meant(rest).iter().skip(usize::from(is_order)).any(|word| {
        (tells(word) || form::is_number(word))
            && !NOTHING.contains(&word.as_str())
            && side(std::slice::from_ref(word), false).is_none()
            && !known.iter().any(|other| alike(word, other))
    })
}

/// What these buttons are for: "Dr. Fox", and then the times when they are free.
pub fn title(view: &View, button: usize) -> String {
    let is_time = |i: &usize| {
        let item = &view.items[*i];
        time_of(item).is_some() || item.kind == "option"
    };
    if time_of(&view.items[button]).is_none() {
        return String::new();
    }
    let mut above = (0..button).rev().skip_while(is_time).take(5);
    let mut title: Vec<&str> = vec![];
    for i in above.by_ref() {
        let item = &view.items[i];
        if !["heading", "text", "link"].contains(&item.kind.as_str()) || is_time(&i) {
            break;
        }
        title.push(&item.name);
        if item.kind == "heading" {
            break;
        }
    }
    title.reverse();
    title.join(" ")
}

/// "date" or "time" if this field only takes one of those, or nothing.
pub fn format_of(item: &Item) -> &'static str {
    if day_like(&item.hint, Day::after_1970(20_000)).is_some() {
        "date"
    } else if time_like(&item.hint, 600).is_some() {
        "time"
    } else {
        ""
    }
}

/// The text the way this field wants it, if it is for a day or a time. `None` if it wants one and that is none.
pub fn written(item: &Item, text: &str, all: &str, today: Day) -> Option<String> {
    let text = text.trim();
    let day = || day_like(&item.hint, calendar::said(text, all, today)?);
    let time = || {
        let sure = said(&format!("at {text}"), today).all;
        let time = sure.iter().find_map(|moment| match moment.when {
            When::At(time, _) | When::After(time) | When::Before(time) => Some(time),
            _ => None,
        });
        time_like(&item.hint, time?)
    };
    day()
        .or_else(time)
        .or_else(|| (!item.parts).then(|| text.to_owned()))
}

/// The day or the time you said, in a list of them.
pub fn choice(choices: &[Item], text: &str, today: Day) -> Option<usize> {
    let mut moments = said(text, today).all;
    let is_plain = moments.is_empty();
    if is_plain {
        // Alone, "after 4" could be anything. With a day it is a time, and so it is in a list of times.
        let with_day = |at: &str| said(&format!("tomorrow{at} {text}"), today).all.split_off(1);
        moments = [with_day(""), with_day(" at")]
            .into_iter()
            .find(|all| !all.is_empty())?;
    }
    let [moment] = moments.as_slice() else {
        return None;
    };
    let names = choices.iter().map(matcher::label).enumerate();
    if let When::Day(day) = moment.when {
        let mut days = names.filter(|(_, name)| calendar::named(name, today) == Some(day));
        return days.next().filter(|_| days.next().is_none()).map(|(i, _)| i);
    }
    let times: Vec<_> = names
        .filter_map(|(i, name)| Some((i, read_time(name, is_plain)?)))
        .collect();
    best(&times, moment.when).ok().filter(|_| times.len() > 1)
}

/// The runs of letters in this, and what is between them: "MM", "/", "DD", "/", "YYYY".
fn runs(hint: &str) -> Vec<(bool, String)> {
    let mut runs: Vec<(bool, String)> = vec![];
    let mut last = ' ';
    for c in hint.chars() {
        let is_letter = c.is_alphanumeric();
        // "MMDD" has no mark between them.
        let same = c == last || !is_letter || c.is_ascii_digit() && last.is_ascii_digit();
        match runs
            .last_mut()
            .filter(|(was_letter, _)| *was_letter == is_letter && same)
        {
            Some((_, run)) => run.push(c),
            None => runs.push((is_letter, c.into())),
        }
        last = c;
    }
    runs
}

/// The day as in this example or pattern, like "12/31/2026" or "MM/DD/YYYY".
fn day_like(hint: &str, day: Day) -> Option<String> {
    let whole = std::iter::once(hint.trim());
    whole.chain(hint.split_whitespace()).find_map(|hint| {
        let pattern = pattern(hint).unwrap_or_else(|| hint.to_lowercase());
        let runs = runs(&pattern);
        let letters: Vec<&String> = runs.iter().filter(|(is, _)| *is).map(|(_, run)| run).collect();
        let is_one = |run: &&&String| run.chars().all(|c| run.starts_with(c) && c.is_alphabetic());
        if letters.len() != 3 || letters.iter().filter(is_one).count() != 3 {
            return None;
        }
        let has = |letter: char, long: std::ops::RangeInclusive<usize>| {
            let mut found = letters
                .iter()
                .filter(|run| run.starts_with(letter) && long.contains(&run.len()));
            found.next().map(|run| (*run).clone())
        };
        // The year has four letters in most languages, and two for "yy".
        let year = letters
            .iter()
            .find(|run| run.len() == 4 && !run.starts_with('m'))
            .map(|run| (*run).clone());
        let year = year.or_else(|| has('y', 2..=2)).or_else(|| has('j', 2..=2))?;
        // In Turkish the month is "ay".
        let month = has('m', 1..=4).or_else(|| has('a', 1..=2))?;
        let mut others = letters.iter().filter(|run| ***run != year && ***run != month);
        let which = others.next().filter(|run| run.len() < 3)?;
        let write = |(is_letter, run): &(bool, String)| match run {
            run if !is_letter => run.clone(),
            run if *run == year && year.len() == 2 => format!("{:02}", day.year % 100),
            run if *run == year => day.year.to_string(),
            run if *run == month && month.len() > 2 => {
                let name = calendar::name_of(day.month);
                if month.len() == 3 {
                    name[..3].into()
                } else {
                    name.into()
                }
            }
            run if *run == month => padded(day.month, month.len()),
            _ => padded(day.day, which.len()),
        };
        // Only the case of the letters is gone.
        Some(runs.iter().map(write).collect())
    })
}

fn padded(number: u32, long: usize) -> String {
    format!("{number:0long$}")
}

/// "mm/dd/yyyy" for "12/31/2026".
fn pattern(hint: &str) -> Option<String> {
    let runs = runs(hint);
    let numbers: Vec<&str> = runs
        .iter()
        .filter(|(is, _)| *is)
        .map(|(_, run)| run.as_str())
        .collect();
    let [a, b, c] = numbers.as_slice() else {
        return None;
    };
    let is_number = |number: &&&str| number.chars().all(|c| c.is_ascii_digit());
    if numbers.iter().filter(is_number).count() != 3 {
        return None;
    }
    let is_big = |number: &str| number.parse::<u32>().is_ok_and(|number| number > 12);
    let mut letters = match (a.len(), c.len()) {
        (4, _) => ["y", "m", "d"],
        (_, 4) if is_big(b) => ["m", "d", "y"],
        (_, 4) if is_big(a) => ["d", "m", "y"],
        _ => return None,
    }
    .into_iter();
    let letter = |(is_number, run): &(bool, String)| match is_number {
        true => letters.next().unwrap_or_default().repeat(run.len()),
        false => run.clone(),
    };
    Some(runs.iter().map(letter).collect())
}

/// The time as in this example or pattern, like "10:00 AM" or "HH:MM".
fn time_like(hint: &str, time: Minutes) -> Option<String> {
    let mut words = hint.split_whitespace();
    let (word, mark) = words.by_ref().find_map(|word| {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '-');
        let mark = word.chars().find(|c| ":.".contains(*c))?;
        let (hours, minutes) = word.split_once(mark)?;
        let is_run = |run: &str, letter: char| {
            let is_letter = |c: char| c.to_ascii_lowercase() == letter || c == '-' || c.is_ascii_digit();
            (1..=2).contains(&run.len()) && run.chars().all(is_letter)
        };
        // Seconds may follow, but not a third number of a day.
        (is_run(hours, 'h') && is_run(minutes, 'm') && minutes.len() == 2).then_some((hours, mark))
    })?;
    let half = hint.split_whitespace().next_back().filter(|half| {
        let half = half.to_lowercase().replace('.', "");
        ["am", "pm", "am/pm", "a", "aa"].contains(&half.as_str())
    });
    let (hour, minute) = (time / 60, time % 60);
    let Some(half) = half else {
        return Some(format!("{}{mark}{minute:02}", padded(hour, word.len())));
    };
    let is_small = half.starts_with(char::is_lowercase) && half.len() > 1;
    let name = match (hour >= 12, is_small) {
        (false, false) => "AM",
        (false, true) => "am",
        (true, false) => "PM",
        (true, true) => "pm",
    };
    let hour = padded((hour + 11) % 12 + 1, word.len());
    Some(format!("{hour}{mark}{minute:02} {name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: Day = Day {
        year: 2026,
        month: 12,
        day: 22,
    };
    fn on(year: i32, month: u32, day: u32) -> When {
        When::Day(Day { year, month, day })
    }
    /// In the 24 hours of the day.
    fn at(hour: u32, minute: u32) -> When {
        When::At(hour * 60 + minute, None)
    }
    fn whens(request: &str) -> Vec<When> {
        let first = |when| match when {
            When::At(time, _) => When::At(time, None),
            when => when,
        };
        said(request, TODAY)
            .all
            .into_iter()
            .map(|it| first(it.when))
            .collect()
    }

    #[test]
    fn understands_times() {
        for (text, hour, minute) in [
            ("at 10", 10, 0),
            ("at 10:30", 10, 30),
            ("at 18:30", 18, 30),
            ("at 08:15", 8, 15),
            ("at 5", 17, 0),
            ("at 7", 7, 0),
            ("at seven", 7, 0),
            ("at 5 pm", 17, 0),
            ("5pm", 17, 0),
            ("at 5 p.m.", 17, 0),
            ("at 12 am", 0, 0),
            ("9.30 am", 9, 30),
            ("at 8 o'clock", 8, 0),
            ("at half past five", 17, 30),
            ("at half past seven in the evening", 19, 30),
            ("at a quarter to nine", 8, 45),
            ("quarter past 3", 15, 15),
            ("at ten past six", 18, 10),
            ("at nine thirty", 9, 30),
            ("at 2:30 in the afternoon", 14, 30),
            ("at 9 in the morning", 9, 0),
            ("at noon", 12, 0),
            ("at midnight", 0, 0),
            ("at around 8", 8, 0),
            ("Dinner at 8", 20, 0),
            ("breakfast at 6", 6, 0),
            ("lunch at 11", 11, 0),
        ] {
            assert_eq!(whens(text), [at(hour, minute)], "{text}");
        }
        assert_eq!(whens("after 5 pm"), [When::After(17 * 60)]);
        assert_eq!(whens("before noon"), [When::Before(12 * 60)]);
        assert_eq!(whens("after 8 in the evening"), [When::After(20 * 60)]);
        assert_eq!(whens("in the evening"), [When::Within(17 * 60, 24 * 60)]);
    }

    #[test]
    fn other_numbers_are_no_times() {
        for text in [
            "for 8 people",
            "a table for 8",
            "at 5 percent",
            "at 20 degrees",
            "from 5 to 9",
            "after 3 tries",
            "by 3",
            "turn it to 7",
            "at 3 stars or more",
            "at 25",
            "5:75",
            "every day",
            "every Friday",
            "repeat it every week",
        ] {
            assert_eq!(whens(text), [], "{text}");
        }
    }

    #[test]
    fn understands_several() {
        let january = |day| on(2027, 1, day);
        for (text, all) in [
            ("January 14 at 10", vec![january(14), at(10, 0)]),
            ("from January 8 to January 12", vec![january(8), january(12)]),
            (
                "from 9 to 5 on Friday",
                vec![at(9, 0), at(17, 0), on(2026, 12, 25)],
            ),
            (
                "on January 14 from 9 to 10:30",
                vec![january(14), at(9, 0), at(10, 30)],
            ),
            (
                "from 10 to 2 on January 9",
                vec![at(10, 0), at(14, 0), january(9)],
            ),
            (
                "tomorrow from 7 to 9 in the evening",
                vec![on(2026, 12, 23), at(19, 0), at(21, 0)],
            ),
            ("tonight at 8", vec![on(2026, 12, 22), at(20, 0)]),
            ("on Friday evening at 8", vec![on(2026, 12, 25), at(20, 0)]),
            ("Friday evening", vec![on(2026, 12, 25), When::Within(1020, 1440)]),
            ("a table for 8 on January 8 at 8:15", vec![january(8), at(8, 15)]),
            ("the day after tomorrow", vec![on(2026, 12, 24)]),
            ("on Wednesday the 23rd", vec![on(2026, 12, 23)]),
            (
                "from the 3rd to the 5th of February",
                vec![on(2027, 2, 3), on(2027, 2, 5)],
            ),
            (
                "bring it on February 20 in the evening, after 5 pm",
                vec![on(2027, 2, 20), When::After(1020)],
            ),
        ] {
            assert_eq!(whens(text), all, "{text}");
        }
    }

    #[test]
    fn tells_what_else_you_said() {
        let rest = |text: &str| said(text, TODAY).rest;
        assert_eq!(rest("January 14 at 10"), "");
        assert_eq!(rest("on the 12th of January at 7"), "");
        assert_eq!(rest("on January the 12th"), "");
        assert_eq!(rest("Lunch with Ada tomorrow at noon"), "Lunch with Ada");
        assert_eq!(rest("Dentist on January 14 from 9 to 10:30"), "Dentist");
        assert_eq!(
            rest("yoga on Friday at 6 pm, repeat it every week"),
            "yoga, repeat it every week"
        );
        assert_eq!(
            rest("a table for 8 on January 8, please"),
            "a table for 8, please"
        );
        assert_eq!(rest("on Friday evening at 8 with Ada"), "with Ada");
        assert_eq!(rest("Deliver it on March 3, 2028 at noon"), "Deliver it");
        assert_eq!(rest("make it bigger"), "make it bigger");
        let words = |text: &str| {
            said(text, TODAY)
                .all
                .into_iter()
                .map(|it| it.said)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            words("on the 12th of January, after 5 pm"),
            ["12th of January", "after 5 pm"]
        );
        assert_eq!(
            words("next Friday at half past 7"),
            ["next Friday", "half past 7"]
        );
    }

    fn view(items: &[(&str, &str, &str)]) -> View {
        let item = |(kind, name, hint): &(&str, &str, &str)| Item {
            kind: (*kind).into(),
            name: (*name).into(),
            hint: (*hint).into(),
            ..Item::default()
        };
        View {
            items: items.iter().map(item).collect(),
            ..View::default()
        }
    }
    /// What it does for each moment, in short.
    fn places(view: &View, request: &str) -> Vec<String> {
        let said = said(request, TODAY);
        let name = |i: usize| super::super::matcher::label(&view.items[i]).to_owned();
        let short = |which: usize| match place(view, &said, which, TODAY) {
            Ok(Place::Fill(i, text)) => format!("{} = {text}", name(i)),
            Ok(Place::Click(i)) => format!("click {i} {}", name(i)),
            Ok(Place::Is(i)) => format!("is {}", name(i)),
            Ok(Place::Calendar) => "calendar".into(),
            Err(missing) => format!("{missing:?}"),
        };
        (0..said.all.len()).map(short).collect()
    }

    fn car() -> View {
        view(&[
            ("heading", "Rent a car", ""),
            ("popup", "City: Istanbul", ""),
            ("field", "Pick-up date, empty", "YYYY-MM-DD"),
            ("field", "Pick-up time: 10:00", "HH:MM"),
            ("field", "Return date, empty", "YYYY-MM-DD"),
            ("field", "Return time: 10:00", "HH:MM"),
            ("button", "Show cars", ""),
        ])
    }

    #[test]
    fn knows_which_field_it_is_for() {
        let car = |request: &str| places(&car(), request);
        assert_eq!(
            car("from January 8 to January 12"),
            ["Pick-up date = 2027-01-08", "Return date = 2027-01-12"]
        );
        assert_eq!(
            car("Pick up the car on January 8 at 9 in the morning"),
            ["Pick-up date = 2027-01-08", "Pick-up time = 09:00"]
        );
        assert_eq!(
            car("bring it back on January 15 at 18:30"),
            ["Return date = 2027-01-15", "Return time = 18:30"]
        );
        assert_eq!(car("change the return time to 5 pm"), ["Return time = 17:00"]);
        assert_eq!(car("pick up tomorrow"), ["Pick-up date = 2026-12-23"]);
        assert_eq!(
            car("pick it up on January 8 at 9 and return it on January 9 at 8"),
            [
                "Pick-up date = 2027-01-08",
                "Pick-up time = 09:00",
                "Return date = 2027-01-09",
                "Return time = 08:00"
            ]
        );
        // One day alone is when it begins.
        assert_eq!(car("a car for January 8"), ["Pick-up date = 2027-01-08"]);
        assert_eq!(car("January 8 or January 9"), ["Unclear", "Unclear"]);
    }

    #[test]
    fn writes_it_as_the_field_wants_it() {
        let event = |date: &str, time: &str, request: &str| {
            let form = [
                ("field", "Title, empty", ""),
                ("field", "Date, empty", date),
                ("field", "Starts, empty", time),
                ("field", "Ends, empty", time),
            ];
            places(&view(&form), request)
        };
        let all = "Dentist on January 14 from 9 to half past two";
        let is = |day: &str, begin: &str, end: &str| {
            [
                format!("Date = {day}"),
                format!("Starts = {begin}"),
                format!("Ends = {end}"),
            ]
        };
        assert_eq!(
            event("MM/DD/YYYY", "HH:MM", all),
            is("01/14/2027", "09:00", "14:30")
        );
        assert_eq!(
            event("dd.mm.yyyy", "hh:mm", all),
            is("14.01.2027", "09:00", "14:30")
        );
        assert_eq!(
            event("TT.MM.JJJJ", "--:--", all),
            is("14.01.2027", "09:00", "14:30")
        );
        assert_eq!(
            event("GG.AA.YYYY", "14:00", all),
            is("14.01.2027", "09:00", "14:30")
        );
        assert_eq!(
            event("JJ/MM/AAAA", "10:00 AM", all),
            is("14/01/2027", "09:00 AM", "02:30 PM")
        );
        assert_eq!(
            event("M/D/YY", "h:mm am", all),
            is("1/14/27", "9:00 am", "2:30 pm")
        );
        assert_eq!(event("e.g. 12/31/2026", "HH:MM", all)[0], "Date = 01/14/2027");
        assert_eq!(event("2026-12-31", "HH:MM", all)[0], "Date = 2027-01-14");
        assert_eq!(event("MMM D, YYYY", "HH:MM", all)[0], "Date = Jan 14, 2027");
        // Without that, your own words are best. But then only the name says that it is for a day.
        assert_eq!(event("", "", "on Friday"), ["Date = Friday"]);
        assert_eq!(event("", "", "at 9"), ["Nowhere"]);
        assert_eq!(event("", "Add time", "at 9"), ["Starts = 9"]);
        assert_eq!(event("MM/DD/YYYY", "HH:MM", "at 9"), ["Starts = 09:00"]);
        assert_eq!(event("MM/DD/YYYY", "HH:MM", "it ends at 9"), ["Ends = 09:00"]);
        assert_eq!(event("MM/DD/YYYY", "HH:MM", "move the start to 11"), [""; 0]);
        assert_eq!(
            event("MM/DD/YYYY", "HH:MM", "move the start to 11:00"),
            ["Starts = 11:00"]
        );
    }

    #[test]
    fn names_of_fields_and_lists_tell_what_they_are_for() {
        let one = |item: (&str, &str, &str), request: &str| places(&view(&[item]), request);
        assert_eq!(
            one(("popup", "Pick a delivery day", ""), "on March 3"),
            ["Pick a delivery day = March 3"]
        );
        assert_eq!(
            one(("popup", "Check in, empty", "Add date"), "on March 3"),
            ["Check in = March 3"]
        );
        assert_eq!(one(("popup", "Time: 7:00 PM", ""), "at 8"), ["Time = 8"]);
        let when = ("popup", "When: As soon as possible", "");
        assert_eq!(one(when, "at 8 pm"), ["When = 8 pm"]);
        assert_eq!(one(("popup", "When it rains: Stay", ""), "at 8 pm"), ["Nowhere"]);
        assert_eq!(
            one(("popup", "Window: 9 am to 12 pm", ""), "after 5 pm"),
            ["Window = after 5 pm"]
        );
        assert_eq!(one(("field", "To, empty", "City"), "on March 3"), ["Nowhere"]);
        assert_eq!(one(("field", "Email, empty", ""), "at 8 pm"), ["Nowhere"]);
        assert_eq!(one(("popup", "Time zone: Istanbul", ""), "at 8 pm"), ["Nowhere"]);
        let two = view(&[
            ("field", "Birthday, empty", "MM/DD/YYYY"),
            ("field", "Appointment date, empty", "MM/DD/YYYY"),
        ]);
        assert_eq!(places(&two, "My birthday is May 5"), ["Birthday = 05/05/2027"]);
        assert_eq!(
            places(&two, "on May 5"),
            ["Appointment date = 05/05/2027"],
            "it says date"
        );
        let two = view(&[
            ("field", "Birthday, empty", "MM/DD/YYYY"),
            ("field", "Wedding, empty", "MM/DD/YYYY"),
        ]);
        assert_eq!(places(&two, "on May 5"), ["Unclear"]);
        // An arrival and a departure: the second is when it ends.
        let hotel = view(&[
            ("field", "Arrival, empty", "YYYY-MM-DD"),
            ("field", "Departure, empty", "YYYY-MM-DD"),
        ]);
        assert_eq!(
            places(&hotel, "from May 5 to May 7"),
            ["Arrival = 2027-05-05", "Departure = 2027-05-07"]
        );
    }

    #[test]
    fn takes_the_right_button_for_a_time() {
        let mut items = vec![("heading", "Choose a time", "")];
        items.extend(
            ["8:00 AM", "10:00 AM", "2:30 PM", "4:00 PM", "5:30 PM", "8:30 PM"].map(|t| ("button", t, "")),
        );
        let slots = view(&items);
        let slot = |request: &str| places(&slots, request).join("");
        assert_eq!(slot("at 10"), "click 2 10:00 AM");
        assert_eq!(slot("half past two"), "click 3 2:30 PM");
        assert_eq!(slot("at 8:30"), "click 6 8:30 PM", "the only one");
        assert_eq!(slot("at 8"), "click 1 8:00 AM");
        assert_eq!(slot("after 5 pm"), "click 5 5:30 PM");
        assert_eq!(slot("before noon"), "click 2 10:00 AM");
        assert_eq!(slot("in the afternoon"), "click 3 2:30 PM");
        assert_eq!(slot("at 3 pm"), "Nowhere");
        let options = view(&[
            ("option", "6 pm, off", ""),
            ("option", "7 pm, on", ""),
            ("option", "8 pm, off", ""),
        ]);
        assert_eq!(places(&options, "at 7"), ["is 7 pm"]);
        assert_eq!(places(&options, "at 8"), ["click 2 8 pm"]);
        // What is on at this time is something else.
        let events = view(&[
            ("button", "10:00 Team meeting", ""),
            ("button", "11:00 Lunch", ""),
        ]);
        assert_eq!(places(&events, "at 10"), ["Nowhere"]);
    }

    fn cinema() -> View {
        view(&[
            ("tab", "Today, on", ""),
            ("tab", "Wed 23, off", ""),
            ("tab", "Thu 24, off", ""),
            ("tab", "Fri 25, off", ""),
            ("heading", "Silent Harbor", ""),
            ("text", "Drama, 118 min", ""),
            ("button", "14:00", ""),
            ("button", "17:30", ""),
            ("button", "20:15", ""),
            ("heading", "Paper Moon", ""),
            ("text", "Comedy, 96 min", ""),
            ("button", "15:15", ""),
            ("button", "17:30", ""),
            ("button", "21:00", ""),
        ])
    }

    #[test]
    fn several_things_can_have_the_same_times() {
        let cinema = cinema();
        let to = |request: &str| places(&cinema, request);
        assert_eq!(
            to("Silent Harbor tonight at 20:15"),
            ["is Today", "click 8 20:15"]
        );
        assert_eq!(
            to("Paper Moon on Thursday at half past five"),
            ["click 2 Thu 24", "click 12 17:30"]
        );
        assert_eq!(to("Silent Harbor after 3 pm"), ["click 7 17:30"]);
        assert_eq!(to("at half past five"), ["Unclear"]);
        assert_eq!(to("at 9 pm"), ["click 13 21:00"], "there is only one");
        assert_eq!(to("What is on Friday?"), ["click 3 Fri 25"]);
        assert_eq!(to("show me what is on tomorrow"), ["click 1 Wed 23"]);
        assert_eq!(to("on January 8"), ["Nowhere"]);
        assert_eq!(title(&cinema, 12), "Paper Moon Comedy, 96 min");
        assert_eq!(title(&cinema, 0), "");
    }

    #[test]
    fn days_can_have_other_names() {
        for (name, day) in [
            ("Today", "today"),
            ("Tomorrow", "tomorrow"),
            ("Friday", "Friday"),
            ("Fri, Dec 25", "Friday"),
            ("25 Fri", "December 25"),
            ("January 3", "January 3"),
        ] {
            let tabs = view(&[("tab", "Mon 4, off", ""), ("tab", name, "")]);
            assert_eq!(places(&tabs, day), [format!("click 1 {name}")], "{name}");
        }
        let one = view(&[("button", "Today", ""), ("button", "Friday the best day", "")]);
        assert_eq!(
            places(&one, "today"),
            ["Nowhere"],
            "one alone goes to today in many apps"
        );
        assert_eq!(places(&one, "on Friday"), ["Nowhere"]);
    }

    #[test]
    fn knows_whether_there_is_more_to_do() {
        let more = |view: &View, request: &str| {
            let said = said(request, TODAY);
            plan(view, &said, TODAY).map(|rest| rest.is_more(&said.rest))
        };
        for (request, says_more) in [
            ("from January 8 to January 12", Some(false)),
            ("Pick up the car on January 8 at 9", Some(false)),
            ("bring it back on January 15 at 18:30", Some(false)),
            ("change the return time to 5 pm", Some(false)),
            ("a car in Izmir from the 3rd to the 5th of February", Some(true)),
            ("pick up on January 8 and show the cars", Some(true)),
            ("delete it on January 8", Some(true)),
            ("a big one on January 8", Some(true)),
            ("January 8 or January 9", None),
            ("show the cars", None),
        ] {
            assert_eq!(more(&car(), request), says_more, "{request}");
        }
        for (request, says_more) in [
            ("What is on Friday?", Some(false)),
            ("show me what is on tomorrow", Some(false)),
            ("book Silent Harbor at 2 pm", Some(false)),
            ("two seats for Silent Harbor at 2 pm", Some(true)),
            ("Silent Harbor tomorrow at 23:00", Some(false)),
            ("Silent Harbor at 23:00", None),
        ] {
            assert_eq!(more(&cinema(), request), says_more, "{request}");
        }
        let day = view(&[("popup", "Pick a delivery day", "")]);
        for (request, says_more) in [
            ("Deliver it on March 3", Some(false)),
            ("set the delivery day to March 3", Some(false)),
            ("tonight at 8", None),
            ("bring it on March 3 in the evening, after 5 pm", None),
        ] {
            assert_eq!(more(&day, request), says_more, "{request}");
        }
        for either in ["January 8 or January 9", "on the 30th or the 31st"] {
            assert_eq!(more(&museum(), either), None, "{either}");
        }
        let rest = plan(&cinema(), &said("two seats for Paper Moon at 9 pm", TODAY), TODAY).unwrap();
        let kinds: Vec<_> = rest.others.items.iter().map(|item| item.kind.as_str()).collect();
        assert_eq!(
            kinds,
            ["heading", "text", "heading", "text"],
            "nothing for days and times"
        );
    }

    #[test]
    fn an_open_calendar_is_a_place_for_days() {
        let mut items = vec![("text".to_owned(), "January 2027".to_owned())];
        items.extend((1..=31).map(|day| ("button".into(), format!("Friday, January {day}, 2027"))));
        let borrowed: Vec<_> = items
            .iter()
            .map(|(kind, name)| (kind.as_str(), name.as_str(), ""))
            .collect();
        let mut shown = view(&borrowed);
        assert_eq!(places(&shown, "January 14 at 10"), ["calendar", "Nowhere"]);
        // In an app for appointments it only shows them. The field is what you want.
        shown
            .items
            .push(view(&[("field", "Date, empty", "MM/DD/YYYY")]).items.remove(0));
        assert_eq!(places(&shown, "January 14"), ["Date = 01/14/2027"]);
    }

    /// A page for tickets, where other things have a day and a time as well.
    fn museum() -> View {
        let mut items = vec![
            ("button", "‹".to_owned(), ""),
            ("text", "December 2026".into(), ""),
        ];
        items.push(("button", "›".into(), ""));
        items.extend((22..32).map(|day| ("button", day.to_string(), "")));
        items.push(("heading", "Guided tour".into(), ""));
        items.push(("option", "No tour, on".into(), ""));
        for tour in ["10:30 English", "14:00 English", "14:00 Turkish"] {
            items.push(("option", format!("{tour}, off"), ""));
        }
        items.push(("popup", "Entry time: Any time".into(), ""));
        items.push(("field", "Remind me at, empty".into(), "HH:MM"));
        items.push(("field", "Membership starts on, empty".into(), "DD.MM.YYYY"));
        let items: Vec<_> = items
            .iter()
            .map(|(kind, name, hint)| (*kind, name.as_str(), *hint))
            .collect();
        view(&items)
    }

    #[test]
    fn what_is_for_something_special_has_to_be_named() {
        let to = |request: &str| places(&museum(), request);
        assert_eq!(to("on the 30th after 4"), ["calendar", "Entry time = after 4"]);
        assert_eq!(to("from January 9 at 3 pm"), ["calendar", "Entry time = 3 pm"]);
        assert_eq!(to("remind me at 8:15"), ["Remind me at = 08:15"]);
        assert_eq!(
            to("start my membership on February 1"),
            ["Membership starts on = 01.02.2027"]
        );
        assert_eq!(to("this Saturday morning"), ["calendar", "Entry time = morning"]);
        // Alone, it is the only place there is.
        let alone = view(&[("field", "Wedding, empty", "MM/DD/YYYY")]);
        assert_eq!(places(&alone, "May 5"), ["Wedding = 05/05/2027"]);
        // But nobody is born next week.
        let alone = view(&[("field", "Date of birth, empty", "MM/DD/YYYY")]);
        assert_eq!(places(&alone, "What is on Friday?"), ["Unclear"]);
        assert_eq!(
            places(&alone, "I was born on May 5, 1990"),
            ["Date of birth = 05/05/1990"]
        );
    }

    /// A row of days, sessions that have a time and a name, and a form for something else.
    fn swim() -> View {
        let days = [
            "Today, on",
            "Wed 23, off",
            "Thu 24, off",
            "Fri 25, off",
            "Sat 26, off",
            "Sun 27, off",
        ];
        let sessions = [
            "07:00 Lanes",
            "12:30 Family swim",
            "18:00 Lanes",
            "19:30 Aqua fit",
        ];
        let mut items = days.map(|day| ("checkbox", day, "")).to_vec();
        items.push(("heading", "Sessions", ""));
        items.extend(sessions.map(|session| ("button", session, "")));
        items.push(("field", "Full name, empty", ""));
        items.push(("field", "Date of birth, empty", "YYYY-MM-DD"));
        items.push(("field", "Membership from, empty", "YYYY-MM-DD"));
        items.push(("popup", "Phone reminder: None", ""));
        view(&items)
    }

    #[test]
    fn buttons_for_days_come_before_fields_for_something_special() {
        let to = |request: &str| places(&swim(), request);
        assert_eq!(to("what is on on Sunday?"), ["click 5 Sun 27"]);
        assert_eq!(to("family swim tomorrow"), ["click 1 Wed 23"]);
        assert_eq!(
            to("lanes on Thursday at 6 pm"),
            ["click 2 Thu 24", "click 9 18:00 Lanes"]
        );
        assert_eq!(
            to("aqua fit on Saturday evening"),
            ["click 4 Sat 26", "click 10 19:30 Aqua fit"]
        );
        assert_eq!(
            to("Thursday at 7 in the morning, lanes"),
            ["click 2 Thu 24", "click 7 07:00 Lanes"]
        );
        assert_eq!(
            to("on Thursday at 6 pm"),
            ["click 2 Thu 24", "Nowhere"],
            "it has another name"
        );
        assert_eq!(to("I was born on March 14, 1990"), ["Date of birth = 1990-03-14"]);
        assert_eq!(
            to("my membership starts on January 1"),
            ["Membership from = 2027-01-01"]
        );
        assert_eq!(
            to("change the membership start to the 15th"),
            ["Membership from = 2027-01-15"]
        );
        let more = |request: &str, text: &str| {
            let said = said(request, TODAY);
            plan(&swim(), &said, TODAY).map(|rest| rest.is_more(text))
        };
        assert_eq!(more("I was born on July 9, 2001", "and I was born"), Some(false));
        assert_eq!(more("lanes on Thursday at 6 pm", "lanes"), Some(false));
        assert_eq!(more("family swim tomorrow", "family swim"), Some(true));
    }

    #[test]
    fn a_calendar_that_one_field_left_open_is_not_for_the_others() {
        let mut open = museum();
        open.items.retain(|item| !item.name.starts_with("Membership"));
        let request = "from the 12th to the 16th of January";
        for name in ["Check in, empty", "Check out, empty"] {
            open.items.push(Item {
                name: name.into(),
                kind: "popup".into(),
                hint: "Add date".into(),
                ..Item::default()
            });
        }
        assert_eq!(
            places(&open, request),
            ["Check in = 12th", "Check out = 16th of January"]
        );
        for (item, name) in open
            .items
            .iter_mut()
            .rev()
            .zip(["Rent until, empty", "Rent from, empty"])
        {
            item.name = name.into();
        }
        assert_eq!(places(&open, request), ["calendar", "calendar"]);
        let closed = without_calendar(open.clone());
        assert_eq!(
            places(&closed, request),
            ["Rent from = 12th", "Rent until = 16th of January"]
        );
        assert_eq!(without_calendar(swim()), swim(), "that is no calendar");
    }

    #[test]
    fn a_time_with_a_name_can_be_what_you_said() {
        let to = |request: &str| places(&museum(), request);
        assert_eq!(to("the English tour at 2 pm"), ["click 16 14:00 English"]);
        assert_eq!(to("the tour in Turkish at 14:00"), ["click 17 14:00 Turkish"]);
        assert_eq!(to("on January 9 at 2 pm"), ["calendar", "Entry time = 2 pm"]);
        assert_eq!(
            to("the English tour at 5 pm"),
            ["Entry time = 5 pm"],
            "there is none"
        );
        let more = |request: &str| {
            let said = said(request, TODAY);
            plan(&museum(), &said, TODAY).map(|rest| rest.is_more(&said.rest))
        };
        assert_eq!(more("the English tour at 2 pm"), Some(false));
        assert_eq!(more("the English tour at 5 pm"), Some(true));
        // Something in your calendar is no place for something new.
        let form = [("button", "Dentist 14:00", ""), ("popup", "Time: 9:00", "")];
        assert_eq!(places(&view(&form), "Dentist at 14:00"), ["Time = 14:00"]);
    }

    #[test]
    fn in_a_list_of_times_a_number_is_a_time() {
        let hours = [
            "Any time",
            "10:00 – 11:00",
            "11:00 – 12:00",
            "13:00 – 14:00",
            "17:00 – 18:00",
        ];
        let items = hours.map(|name| ("option", name, ""));
        let pick = |text: &str| choice(&view(&items).items, text, TODAY).map(|i| hours[i]);
        assert_eq!(pick("after 4"), Some("17:00 – 18:00"));
        assert_eq!(pick("11"), Some("11:00 – 12:00"));
        assert_eq!(pick("morning"), Some("10:00 – 11:00"));
        assert_eq!(pick("between 10 and 11"), Some("10:00 – 11:00"));
        assert_eq!(pick("3"), None);
        assert_eq!(pick("any"), None);
        let nights = ["1 night", "2 nights"].map(|name| ("option", name, ""));
        assert_eq!(choice(&view(&nights).items, "2", TODAY), None);
    }

    #[test]
    fn understands_what_is_between() {
        assert_eq!(
            whens("tomorrow between 10 and 11"),
            [on(2026, 12, 23), When::Within(600, 660)]
        );
        assert_eq!(whens("between 2 and 4 pm"), [When::Within(14 * 60, 16 * 60)]);
        assert_eq!(whens("between 11:30 and 1"), [When::Within(690, 780)]);
        assert_eq!(whens("between 10 and 11"), [], "it could be anything");
        assert_eq!(whens("between 11:30 and 13:00"), [When::Within(690, 780)]);
        assert_eq!(whens("between 10 and 11 people"), []);
        assert_eq!(said("tomorrow between 10 and 11", TODAY).rest, "");
        assert_eq!(places(&car(), "between January 8 and January 12").len(), 2);
        assert_eq!(
            places(&car(), "between January 8 and January 12"),
            ["Pick-up date = 2027-01-08", "Return date = 2027-01-12"]
        );
        // One list takes both.
        let both = said("tomorrow from 10 to 11", TODAY).for_this(&museum());
        assert_eq!(both.all.len(), 2);
        assert_eq!(
            (both.all[1].when, both.all[1].said.as_str()),
            (When::Within(600, 660), "between 10 and 11")
        );
        assert_eq!(
            said("on January 8 from 9 to 10", TODAY)
                .for_this(&car())
                .all
                .len(),
            3
        );
    }

    #[test]
    fn some_days_have_names() {
        assert_eq!(whens("on New Year's Eve at 11"), [on(2026, 12, 31), at(11, 0)]);
        assert_eq!(whens("New Year’s Day"), [on(2027, 1, 1)]);
        assert_eq!(whens("dinner on Christmas Eve"), [on(2026, 12, 24)]);
        assert_eq!(whens("play Christmas songs"), []);
        assert_eq!(whens("the day before January 15"), [on(2027, 1, 14)]);
        assert_eq!(whens("the day after New Year's Day"), [on(2027, 1, 2)]);
        assert_eq!(said("a visit on New Year's Eve at 11", TODAY).rest, "a visit");
        assert_eq!(
            calendar::said("New Year's Eve", "", TODAY).map(When::Day),
            Some(on(2026, 12, 31))
        );
    }

    #[test]
    fn another_day_is_never_right() {
        let museum = museum();
        let place = |name: &str| museum.items.iter().position(|item| item.name == name).unwrap();
        let wrong = |request: &str, name: &str| is_other_day(&museum, place(name), request, TODAY);
        assert!(wrong("on the 30th after 4", "29"));
        assert!(!wrong("on the 30th after 4", "30"));
        assert!(!wrong("on the 30th after 4", "›"));
        assert!(!wrong("the day after that one", "29"), "you said no day");
        assert!(wrong("on January 30", "30"), "it is another month");
        assert!(!is_other_day(&car(), 0, "on the 30th", TODAY));
    }

    #[test]
    fn a_month_can_be_all_you_want() {
        let first = |year, month| Some(Day { year, month, day: 1 });
        assert_eq!(month("show me February", TODAY), first(2027, 2));
        assert_eq!(month("Go to May", TODAY), first(2027, 5));
        assert_eq!(month("open december", TODAY), first(2026, 12));
        assert_eq!(month("What is free in March 2028?", TODAY), first(2028, 3));
        for no_month in [
            "it may rain",
            "May I see it",
            "show me my mail",
            "the February report",
            "February 3",
        ] {
            assert_eq!(month(no_month, TODAY), None, "{no_month}");
        }
    }

    #[test]
    fn writes_what_the_model_found_as_the_field_wants_it() {
        let field = |hint: &str| Item {
            hint: hint.into(),
            ..view(&[("field", "When, empty", "")]).items.remove(0)
        };
        let to =
            |hint: &str, text: &str| written(&field(hint), text, "from the 3rd to the 5th of May", TODAY);
        assert_eq!(to("MM/DD/YYYY", "February 2").as_deref(), Some("02/02/2027"));
        assert_eq!(to("MM/DD/YYYY", "the 3rd").as_deref(), Some("05/03/2027"));
        assert_eq!(to("HH:MM", "noon").as_deref(), Some("12:00"));
        assert_eq!(to("HH:MM", "9").as_deref(), Some("09:00"));
        assert_eq!(
            to("HH:MM", "half past seven in the evening").as_deref(),
            Some("19:30")
        );
        assert_eq!(to("", "February 2").as_deref(), Some("February 2"));
        assert_eq!(to("MM/DD/YYYY", "soon").as_deref(), Some("soon"));
        // Nobody can type in the browser's own fields.
        let own = |text: &str| {
            written(
                &Item {
                    parts: true,
                    ..field("HH:MM")
                },
                text,
                text,
                TODAY,
            )
        };
        assert_eq!(own("soon"), None);
        assert_eq!(own("6 pm").as_deref(), Some("18:00"));
    }

    #[test]
    fn finds_it_in_a_list() {
        let choose = |names: &[&str], text: &str| {
            let items: Vec<_> = names.iter().map(|name| ("option", *name, "")).collect();
            choice(&view(&items).items, text, TODAY).map(|i| names[i].to_owned())
        };
        let windows = ["9 am to 12 pm", "12 pm to 5 pm", "Evening, 5 pm to 9 pm"];
        assert_eq!(choose(&windows, "after 5 pm").as_deref(), Some(windows[2]));
        assert_eq!(choose(&windows, "at 3 pm").as_deref(), Some(windows[1]));
        assert_eq!(choose(&windows, "in the morning").as_deref(), Some(windows[0]));
        assert_eq!(choose(&windows, "at noon").as_deref(), Some(windows[1]));
        let times = ["18:00", "18:30", "19:00"];
        assert_eq!(choose(&times, "at 7").as_deref(), Some("19:00"));
        assert_eq!(choose(&times, "at 9 pm"), None);
        assert_eq!(
            choose(&["Wed 23", "Thu 24"], "tomorrow").as_deref(),
            Some("Wed 23")
        );
        assert_eq!(choose(&["Small", "Large"], "at 7"), None);
        assert_eq!(
            choose(&["9–12", "12–17", "17–21"], "after 5 pm").as_deref(),
            Some("17–21")
        );
    }
}
