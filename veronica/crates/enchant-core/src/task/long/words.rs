//! What words, amounts and times mean, as far as code can tell without a model.

use crate::models::calendar::Day;
use crate::models::planner::{Best, is_little, stems};
use regex::{Captures, Regex};
use std::sync::LazyLock;

/// A pattern that does not care about capital letters.
macro_rules! pattern {
    ($name:ident, $text:expr) => {
        pub(super) static $name: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(&format!("(?i){}", $text)).expect("a pattern that is written here"));
    };
}

pattern!(
    MONTH,
    r"^(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*$"
);
pattern!(
    MONEY,
    r"(\d[\d.,]*)\s*(?:eur\w*|€|usd|dollars?|\$|tl|gbp|£)|[€$£]\s*(\d[\d.,]*)"
);
pattern!(SIZE, r"(\d[\d.,]*)\s*(kb|mb|gb|tb)\b");
pattern!(TIME, r"(\d[\d.,]*)\s*(min|minutes?|h|hours?)\b");
pattern!(
    MORE,
    r"\b(?:larger|bigger|greater|more|longer|higher|heavier|over|above|older)\b(?: expensive)?(?: than)?\s*([€$£]?\s*\d[\d.,]*\s*\S*)"
);
pattern!(
    LESS,
    r"\b(?:smaller|less|fewer|shorter|lower|lighter|cheaper|under|below|up to|at most)\b(?: than)?\s*([€$£]?\s*\d[\d.,]*\s*\S*)"
);
pattern!(
    STARS,
    r"(?:rated|rating|score|stars?|★)\D{0,4}(\d(?:[.,]\d)?)|(\d(?:[.,]\d)?)\s*(?:stars?|★|of 5|/ ?5)"
);
pattern!(WEIGHT, r"(\d+(?:[.,]\d+)?)\s*(KB|MB|GB|TB|kg|g|cm|m|inch)\b");
pattern!(CLOCK, r"\b(\d{1,2})(?::(\d\d))? ?(am\b|pm\b|a\.m\.|p\.m\.)");
pattern!(
    FROM_THEN,
    r"\b(an?|one|two|three|half an|\d+|the) (minute|hour|day|evening|morning|week)s? (before|after)\b(.*)"
);
pattern!(
    DATE,
    r"(\d{1,2})(?:st|nd|rd|th|\.)? (?:of )?(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)\w*(?: (\d{4}))?"
);
pattern!(HOUR, r"(\d{1,2}):(\d\d)");
pattern!(
    NAMES_A_DAY,
    r"\b(\d{1,2}\.? (of )?(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)|(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)\w* \d|\d{4}-\d|\d{1,2}[./]\d|(mon|tues|wednes|thurs|fri|satur|sun)day|today|tomorrow|day after)"
);
pattern!(
    TELL,
    r"^(please )?(send|thank|tell|ask|remind|write to|text|message|mail|reply|answer|let|invite)\b"
);
pattern!(LETS, r"^(please )?let\b");
pattern!(LETS_KNOW, r"\bknow\b");
pattern!(SENDS_A, r"^(please )?send (an?|the|my|this|that) ");
pattern!(SENDS_IT, r"^(?:please )?send (\S+)(?: \S+){0,3} to ");
pattern!(SENDS_BACK, r"^(please )?send .*\b(back|away|off)$");
pattern!(
    IS_LETTER,
    r"^(please )?send (an?|the|my|this|that) (\w+ )?(e?mail|message|letter|reminder|note|report|answer|reply|invitation|invoice|file|photo|picture|list|link|document)s?\b"
);
pattern!(TO_A_PLACE, r" to (the|a|an) [^:]+$");
pattern!(THANKS, r"^(?:please )?thank (.+?)(?: (?:for|that|because)\b.*)?$");
pattern!(BY_MAIL, r" (by|per|via) (e?mail|message|text)\b");
pattern!(ISO_DAY, r"\b(\d{4})-(\d\d)-(\d\d)\b");
pattern!(REMINDS_ME, r"^(please )?remind (me|myself|us)\b");
pattern!(WHAT_TO_DO, r"^(?:please )?(?:ask|remind|tell|invite) (.+?) to ");
pattern!(
    ONLY_SAVES,
    r"^(save|update|edit) (the |this )?(order|booking|payment|transfer|purchase)$"
);
pattern!(WHAT_TO_SAY, r": | that | whether | if | about ");
pattern!(ARTICLE, r"^(to|a|the|an) ");
pattern!(
    NONE,
    r"^(no|none|not|nothing|there (is|are) no)\b|\b(do(es)?|is|are) not (mention|say|contain|show|list|provide|specif|includ|mentioned|given|listed|shown|specified|stated|on th)|n't (mention|say)|\bno (information|mention)\b"
);
pattern!(
    GOES_AWAY,
    r"\b(delete|remove|erase|trash|cancel|call off|clear|empty|archive|unsubscribe)\b"
);

/// Buttons like these, and the words in a request without which nobody asked for that.
static ASKED: LazyLock<[(Regex, Regex); 6]> = LazyLock::new(|| {
    let words =
        |text: &str| Regex::new(&format!(r"(?i)\b({text})\b")).expect("a pattern that is written here");
    [
        (
            "delete|trash|erase",
            "delete|remove|erase|trash|throw|clear|empty|cancel|get rid",
        ),
        (
            "remove|archive|unsubscribe|unfollow|block|report",
            "delete|remove|erase|clear|empty|archive|unsubscribe|unfollow|block|report|take",
        ),
        (
            "order|buy|pay|paid|checkout|purchase|settle|refund|transfer",
            "order|buy|pay|check ?out|purchase|book|settle|refund|transfer|paid",
        ),
        (
            "call off|cancel|decline|reject|withdraw|revoke",
            "call off|cancel|decline|reject|withdraw|revoke|delete|remove|refuse|say no",
        ),
        (
            "book",
            "order|buy|pay|check ?out|purchase|book|bookings?|reserve|reservation",
        ),
        (
            "send|reply|forward|post|publish|share",
            "send|thank|reply|answer|forward|post|publish|share|write|tell|ask|remind|text|message|mail|invite|let",
        ),
    ]
    .map(|(button, request)| (words(button), words(request)))
});

/// Lower case, without punctuation.
pub fn plain(text: &str) -> String {
    let text = text.to_lowercase();
    let words = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty());
    words.collect::<Vec<_>>().join(" ")
}

/// Does this line have all these words, as `stems`?
pub fn has_all(line: &str, wanted: &[String]) -> bool {
    let there = stems(line);
    let same_month =
        |a: &str, b: &str| b.len() > 2 && MONTH.is_match(a) && MONTH.is_match(b) && a.get(..3) == b.get(..3);
    wanted.iter().all(|word| {
        let is_it = |other: &String| {
            other == word || same_month(word, other) || word.chars().count() > 4 && other.starts_with(&**word)
        };
        there.iter().any(is_it)
    })
}

/// The words that tell which things are meant.
pub fn telling(text: &str) -> Vec<String> {
    stems(text).into_iter().filter(|word| !is_little(word)).collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Unit {
    Money,
    Size,
    Time,
}

fn number(text: &str) -> Option<f64> {
    let digits = |c: char| !c.is_ascii_digit();
    text.replace(',', ".").trim_end_matches(digits).parse().ok()
}

/// The first amount of this unit in a text, or of any.
fn amount(text: &str, only: Option<Unit>) -> Option<(Unit, f64)> {
    let of = |unit, pattern: &Regex| {
        let found = pattern
            .captures(text)
            .filter(|_| only.is_none_or(|only| only == unit))?;
        let value = number(found.get(1).or(found.get(2))?.as_str())?;
        let times = match (unit, found.get(2).map(|unit| unit.as_str().to_lowercase())) {
            (Unit::Size, Some(unit)) => size_of(&unit),
            (Unit::Time, Some(unit)) if unit.starts_with('h') => 60.0,
            _ => 1.0,
        };
        Some((unit, value * times))
    };
    of(Unit::Money, &MONEY)
        .or_else(|| of(Unit::Size, &SIZE))
        .or_else(|| of(Unit::Time, &TIME))
}

fn size_of(unit: &str) -> f64 {
    match unit {
        "kb" => 1e-3,
        "gb" | "kg" => 1e3,
        "tb" => 1e6,
        "m" => 100.0,
        _ => 1.0,
    }
}

/// "Under 40 euros", "larger than 100 MB".
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limit {
    unit: Unit,
    value: f64,
    more: bool,
}

impl Limit {
    /// The limit in what you said, and the rest of it.
    pub fn said(text: &str) -> Option<(Self, String)> {
        let limit = |pattern: &Regex, more| {
            let found = pattern.captures(text)?;
            let (unit, value) = amount(&found[1], None)?;
            Some((Self { unit, value, more }, text.replacen(&found[0], " ", 1)))
        };
        limit(&LESS, false).or_else(|| limit(&MORE, true))
    }

    /// Does this line keep to it? `None` if it does not say.
    pub fn allows(&self, line: &str) -> Option<bool> {
        let (_, value) = amount(line, Some(self.unit))?;
        Some(if self.more {
            value > self.value
        } else {
            value < self.value
        })
    }
}

/// How good this line is, when things are compared. More is better. `None` if it does not say.
fn measure(line: &str, best: Best) -> Option<f64> {
    match best {
        Best::Cheapest | Best::MostExpensive => amount(line, Some(Unit::Money)).map(|(_, value)| value),
        Best::BestRated | Best::WorstRated => {
            let found = STARS.captures(line)?;
            number(found.get(1).or(found.get(2))?.as_str())
        }
        Best::Largest | Best::Smallest => {
            let found = WEIGHT.captures(line)?;
            Some(number(&found[1])? * size_of(&found[2].to_lowercase()))
        }
        // Dates are written in too many ways.
        Best::Newest | Best::Oldest => None,
    }
}

/// The price, the rating or the size that this line says, for this comparison.
pub fn worth(line: &str, best: Best) -> Option<f64> {
    measure(line, best)
}

/// The same as it is written there: "40 EUR".
pub fn worth_said(line: &str, best: Best) -> Option<String> {
    let pattern = match best {
        Best::Cheapest | Best::MostExpensive => &MONEY,
        Best::Largest | Best::Smallest => &WEIGHT,
        _ => return None,
    };
    Some(pattern.find(line)?.as_str().trim().to_owned())
}

/// Is less better?
pub fn is_least(best: Best) -> bool {
    matches!(
        best,
        Best::Cheapest | Best::WorstRated | Best::Smallest | Best::Oldest
    )
}

/// "3 pm" as "15:00", the way most fields want it.
pub fn clock(text: &str) -> String {
    let long = |found: &Captures| {
        let hour: u32 = found[1].parse().unwrap_or_default();
        let half = if found[3].to_lowercase().starts_with('p') {
            12
        } else {
            0
        };
        format!(
            "{:02}:{}",
            hour % 12 + half,
            found.get(2).map_or("00", |minutes| minutes.as_str())
        )
    };
    CLOCK.replace_all(text, long).into_owned()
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

/// Works out "one hour before 12 January at 8:30". Stays as it is if something is missing for that.
pub fn reckon(text: &str, today: Day) -> String {
    let then = |found: &Captures| moment(found, today).unwrap_or_else(|| found[0].to_owned());
    FROM_THEN.replace(text, then).into_owned()
}

/// "22 January 2027"
pub fn day_written(day: Day) -> String {
    let month = MONTHS.get(day.month.saturating_sub(1) as usize).unwrap_or(&"");
    format!("{} {month} {}", day.day, day.year)
}

/// Days like 2027-01-22 the way people write them.
pub fn for_people(text: &str) -> String {
    let written = |found: &Captures| {
        let number = |n: usize| found[n].parse::<u32>().unwrap_or_default();
        let (month, day) = (number(2), number(3));
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return found[0].to_owned();
        }
        let year = found[1].parse().unwrap_or_default();
        day_written(Day { year, month, day })
    };
    ISO_DAY.replace_all(text, written).into_owned()
}

fn moment(found: &Captures, today: Day) -> Option<String> {
    let (count, unit, rest) = (found[1].to_lowercase(), found[2].to_lowercase(), &found[4]);
    let halves = match count.as_str() {
        "half an" => 1,
        "a" | "an" | "one" | "the" => 2,
        "two" => 4,
        "three" => 6,
        number => 2 * number.parse::<i64>().ok()?,
    };
    let minutes = match unit.as_str() {
        "minute" => 1,
        "hour" => 60,
        "week" => 7 * 1440,
        _ => 1440,
    };
    let date = DATE.captures(rest)?;
    let clock = HOUR.captures(rest);
    if minutes < 1440 && clock.is_none() {
        return None;
    }
    let short = |name: &&str| name[..3].eq_ignore_ascii_case(&date[2]);
    let month = MONTHS.iter().position(short)? as u32 + 1;
    let in_year = |year| Day {
        year,
        month,
        day: date[1].parse().unwrap_or(1),
    };
    let day = match date.get(3) {
        Some(year) => in_year(year.as_str().parse().ok()?),
        None => Some(in_year(today.year))
            .filter(|day| *day >= today)
            .unwrap_or(in_year(today.year + 1)),
    };
    let of_day = match &clock {
        Some(clock) => clock[1].parse::<i64>().ok()? * 60 + clock[2].parse::<i64>().ok()?,
        None => 12 * 60,
    };
    let away = halves * minutes / 2
        * if found[3].eq_ignore_ascii_case("before") {
            -1
        } else {
            1
        };
    let at = day.since_1970() * 1440 + of_day + away;
    let (day, of_day) = (Day::after_1970(at.div_euclid(1440)), at.rem_euclid(1440));
    let time = if minutes < 1440 {
        format!(" at {:02}:{:02}", of_day / 60, of_day % 60)
    } else {
        String::new()
    };
    Some(format!(
        "on {} {} {}{time}",
        day.day,
        MONTHS[day.month as usize - 1],
        day.year
    ))
}

/// "Three" as "3", for fields that take a number.
pub fn digits(text: &str) -> String {
    const NUMBERS: [&str; 11] = [
        "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
    ];
    let digit = |word: &str| {
        let number = NUMBERS
            .iter()
            .position(|number| number.eq_ignore_ascii_case(word));
        number.map_or(word.to_owned(), |i| (i + 2).to_string())
    };
    text.split(' ').map(digit).collect::<Vec<_>>().join(" ")
}

pattern!(
    FOR_SO_MANY,
    r" (?:for|with room for|that fits?|that holds?) (\d+)(?: (?:people|persons?|guests?|adults|players|of us))?$"
);
pattern!(
    PLACES,
    r"\b(?:people|persons?|guests?|seats?|places|capacity|sleeps|fits|holds|room for|for)\b:? (\d+)\b|\b(\d+) (?:people|persons?|guests?|seats?|places)\b"
);

/// "A boat for 8 people": how many have to fit in.
pub fn room_for(things: &str) -> Option<f64> {
    FOR_SO_MANY.captures(&digits(things))?[1].parse().ok()
}

pub fn without_room(things: &str) -> String {
    FOR_SO_MANY.replace(&digits(things), "").into_owned()
}

/// How many fit in, if this line says it.
pub fn places(line: &str) -> Option<f64> {
    let found = PLACES.captures(line)?;
    found.get(1).or(found.get(2))?.as_str().parse().ok()
}

/// Whom you want to tell something, if this is about that.
pub fn whom(what: &str) -> Option<String> {
    // "Let Sven drive" is for Sven to do, and "let Sven know" is a message.
    let lets_do = LETS.is_match(what) && !LETS_KNOW.is_match(what);
    if !TELL.is_match(what) || REMINDS_ME.is_match(what) || lets_do {
        return None;
    }
    let what = BY_MAIL.replace(what, "");
    if let Some(thanks) = THANKS.captures(&what) {
        return Some(ARTICLE.replace(&plain(&thanks[1]), "").into_owned());
    }
    let is_letter = IS_LETTER.is_match(&what);
    let to_place = SENDS_A.is_match(&what) && !is_letter && TO_A_PLACE.is_match(&what);
    if to_place {
        return None;
    }
    if SENDS_A.is_match(&what) {
        // "Send the report to Lea": the one it goes to comes last.
        let to = SENDS_A.replace(&what, "");
        let who = WHAT_TO_SAY.split(&to).next()?.rsplit_once(" to ")?.1;
        return Some(ARTICLE.replace(&plain(who), "").into_owned());
    }
    // "Send truck 1 to the workshop" is no letter.
    if SENDS_IT
        .captures(&what)
        .is_some_and(|it| !it[1].starts_with(char::is_uppercase))
        || SENDS_BACK.is_match(&what)
    {
        return None;
    }
    let who = WHAT_TO_SAY.split(&what).next().unwrap_or_default();
    if let Some(who) = WHAT_TO_DO.captures(who) {
        return Some(ARTICLE.replace(&plain(&who[1]), "").into_owned());
    }
    let who = plain(&TELL.replace(who, ""));
    Some(ARTICLE.replace(&who, "").into_owned())
}

/// Buttons that delete, buy or send something are only pressed if this request is about that.
pub fn may_press(button: &str, request: &str) -> bool {
    // "Save order" saves it, and orders nothing.
    if ONLY_SAVES.is_match(button.trim()) {
        return true;
    }
    ASKED
        .iter()
        .all(|(such, asked)| !such.is_match(button) || asked.is_match(request))
}

/// "The page does not say it" is no answer.
pub fn is_none(answer: &str) -> bool {
    NONE.is_match(answer)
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
    fn what_you_send_is_not_whom_you_send_it_to() {
        assert_eq!(whom("send a reminder for 1040"), None);
        assert_eq!(whom("send the report to Lea"), Some("lea".into()));
        assert_eq!(whom("send Lea the report"), Some("lea the report".into()));
        assert_eq!(
            whom("tell the piano service that it is fine"),
            Some("piano service".into())
        );
    }

    #[test]
    fn finds_words_in_a_line() {
        let has = |line: &str, words: &str| has_all(line, &stems(words));
        assert!(has("Spotify | Your weekly mails", "mail spotify"));
        assert!(has("Invoice, 12 Dec", "December"), "months are often short");
        assert!(!has("Invoice, 12 Dec", "March"));
        assert!(!has("Invoice", "invoice paid"));
        assert!(has("Newsletters", "newsletter"));
    }

    #[test]
    fn knows_limits() {
        let limit = |text: &str| Limit::said(text).map(|(limit, rest)| (limit, rest.trim().to_owned()));
        let (large, rest) = limit("files larger than 1.5 GB").unwrap();
        assert_eq!(rest, "files");
        assert_eq!(large.allows("film.mov, 1600 MB"), Some(true));
        assert_eq!(large.allows("film.mov, 900 KB"), Some(false));
        assert_eq!(large.allows("film.mov, 12 EUR"), None, "that is no size");
        let (cheap, _) = limit("kettles under 40 euros").unwrap();
        assert_eq!(cheap.allows("Copper kettle, 39,90 EUR"), Some(true));
        assert_eq!(cheap.allows("Copper kettle, €45"), Some(false));
        let (short, _) = limit("recipes that take less than 30 minutes").unwrap();
        assert_eq!(short.allows("Beef stew, 2 hours"), Some(false));
        assert!(limit("files from Lea").is_none());
    }

    #[test]
    fn compares() {
        assert_eq!(worth("Kettle, 1150.00 EUR", Best::Cheapest), Some(1150.0));
        assert_eq!(worth("Kettle, rated 4.5", Best::BestRated), Some(4.5));
        assert_eq!(worth("a.zip, 2 GB", Best::Largest), Some(2000.0));
        assert_eq!(worth("Kettle", Best::Cheapest), None);
    }

    #[test]
    fn writes_times_the_long_way() {
        assert_eq!(clock("at 3 pm or 12:15 am"), "at 15:00 or 00:15");
        assert_eq!(clock("at 12 p.m. sharp"), "at 12:00 sharp");
        assert_eq!(clock("3 pmx"), "3 pmx");
    }

    #[test]
    fn counts_from_a_day_or_a_time() {
        let said = |text: &str| reckon(text, TODAY);
        assert_eq!(
            said("remind me one hour before 12 January at 0:30"),
            "remind me on 11 January 2027 at 23:30"
        );
        assert_eq!(
            said("move it to the day after Tuesday 5 January, 10:00"),
            "move it to on 6 January 2027"
        );
        assert_eq!(said("call two days before 1 March"), "call on 27 February 2027");
        assert_eq!(
            said("call me one hour before lunch"),
            "call me one hour before lunch"
        );
        assert_eq!(
            said("call me an hour before 5 May"),
            "call me an hour before 5 May",
            "no time"
        );
    }

    #[test]
    fn knows_whom_a_message_is_for() {
        assert_eq!(
            whom("tell Lea Brandt by mail that I am late").as_deref(),
            Some("lea brandt")
        );
        assert_eq!(whom("Send Marco: The code is 4711").as_deref(), Some("marco"));
        assert_eq!(whom("ask Omar whether he can come").as_deref(), Some("omar"));
        assert_eq!(whom("delete the mail to Lea"), None);
        assert!(may_press("Send", "thank June for paying"));
        assert!(may_press("Book", "create a booking for Lena"));
        assert!(!may_press("Book and pay", "create a booking for Lena"));
        assert!(!may_press("Pay", "extend the booking of June"));
        assert_eq!(whom("thank June for paying").as_deref(), Some("june"));
        assert_eq!(whom("thank Omar").as_deref(), Some("omar"));
    }

    #[test]
    fn buttons_that_delete_buy_or_send_need_a_request_for_that() {
        assert!(!may_press("Delete", "rename the file"));
        assert!(may_press("Delete event", "cancel the meeting"));
        assert!(!may_press("Order now", "put the lamp in the cart"));
        assert!(!may_press("Send", "move the meeting"));
        assert!(may_press("Send", "tell Lea that I am late"));
        assert!(!may_press("Call off lesson", "lend Ben a book"));
        assert!(!may_press("Decline", "answer Ben"));
        assert!(!may_press("Mark as paid", "send a reminder for 1040"));
        assert!(may_press("Mark as paid", "mark 1040 as paid"));
        assert!(may_press("Call off lesson", "cancel Ben's lesson"));
        assert!(may_press("Cancel meeting", "call off the meeting"));
        assert!(!may_press("Settle January of Ada", "lend Ada a chair"));
        assert!(may_press("Settle January of Ada", "pay the fee of Ada"));
        assert!(may_press("Save", "rename the file"));
    }

    #[test]
    fn knows_an_answer_that_is_none() {
        for none in [
            "No meeting.",
            "The page does not mention a taxi.",
            "There are no mails",
        ] {
            assert!(is_none(none), "{none}");
        }
        assert!(!is_none("Marco's number is 555 0101."));
    }
}
