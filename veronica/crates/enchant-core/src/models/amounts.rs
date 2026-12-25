//! "Three of the green tea", "one more adult" and "a 15 percent tip" are each for one counter or slider. If
//! your words say which one, no model is needed for that, and nothing can be mistaken for it.

use super::form::{COMMANDS, SMALL, SPANS, alike, is_number, meant, says_no, tells};
use super::{matcher, picker, rows};
use crate::view::{Item, View};

/// These say nothing about which one it is.
const FILLERS: &[&str] = &[
    "add", "amount", "another", "buy", "change", "choose", "cost", "costs", "decrease", "dollar", "dollars",
    "down", "euro", "euros", "exactly", "extra", "fewer", "get", "give", "increase", "just", "less", "like",
    "lower", "max", "maximum", "more", "most", "move", "number", "now", "only", "order", "per", "percent",
    "quantity", "raise", "reduce", "remove", "select", "set", "take", "than", "thanks", "turn", "zero",
];

/// More or less of something, and what it is about.
const COMPARES: &[(&str, i64, &str)] = &[
    ("bigger", 1, "size"),
    ("larger", 1, "size"),
    ("smaller", -1, "size"),
    ("louder", 1, "volume"),
    ("quieter", -1, "volume"),
    ("brighter", 1, "brightness"),
    ("darker", -1, "brightness"),
    ("dimmer", -1, "brightness"),
    ("faster", 1, "speed"),
    ("slower", -1, "speed"),
    ("warmer", 1, "temperature"),
    ("cooler", -1, "temperature"),
    ("colder", -1, "temperature"),
    ("longer", 1, "duration"),
    ("shorter", -1, "duration"),
    ("higher", 1, ""),
    ("lower", -1, ""),
    ("up", 1, ""),
    ("down", -1, ""),
];
/// How much more.
const STRENGTHS: &[&str] = &[
    "all", "bit", "even", "far", "little", "lot", "much", "slightly", "way",
];

/// The counters and sliders that get a number, or a part more or less like "+10%", if there is nothing
/// else in the request.
pub fn amounts(view: &View, request: &str) -> Option<Vec<(usize, String)>> {
    let dials: Vec<(usize, Vec<String>)> = view
        .items
        .iter()
        .enumerate()
        .filter(|(_, item)| item.dial && !item.around)
        .map(|(i, item)| {
            let row = rows::words_beside(view, i).unwrap_or_default().join(" ");
            (i, meant(&format!("{} {row}", super::matcher::label(item))))
        })
        .collect();
    let found: Vec<(usize, String)> = pieces(request)
        .iter()
        .map(|piece| amount(view, &dials, piece))
        .collect::<Option<_>>()?;
    let twice = |i: usize| found[..i].iter().any(|(other, _)| *other == found[i].0);
    (!found.is_empty() && !(0..found.len()).any(twice)).then_some(found)
}

/// May this be about an amount? Only then is it worth looking.
pub fn has_amount(request: &str) -> bool {
    meant(request).iter().any(|word| is_number(word))
}

fn pieces(request: &str) -> Vec<String> {
    let mut pieces = vec![String::new()];
    for word in request.split_whitespace() {
        if !word.eq_ignore_ascii_case("and") {
            let piece = pieces.last_mut().expect("there is one from the beginning");
            *piece = format!("{piece} {word}");
        }
        if word.eq_ignore_ascii_case("and") || word.ends_with([',', ';']) {
            pieces.push(String::new());
        }
    }
    // "Please" may stand alone.
    pieces.retain(|piece| meant(piece).iter().any(|word| tells(word)));
    pieces
}

fn amount(view: &View, dials: &[(usize, Vec<String>)], piece: &str) -> Option<(usize, String)> {
    let said = meant(piece);
    let at = |word: &str| said.iter().position(|other| other == word);
    if says_when(piece, &said) {
        return None;
    }
    // "Jars" in "three jars of honey" only says how it is counted.
    let is_unit = |i: usize| i > 0 && is_number(&said[i - 1]) && said.get(i + 1).is_some_and(|w| w == "of");
    let compared = compared(&said);
    let compares = |word: &str| {
        let is_it = |(other, ..): &(&str, i64, &str)| *other == word;
        compared.is_some() && (STRENGTHS.contains(&word) || COMPARES.iter().any(is_it))
    };
    let says_which = |(i, word): &(usize, &String)| {
        tells(word)
            && !is_number(word)
            && !FILLERS.contains(&word.as_str())
            && !is_unit(*i)
            && !compares(word)
    };
    let mut which: Vec<&str> = said
        .iter()
        .enumerate()
        .filter(says_which)
        .map(|(_, word)| word.as_str())
        .collect();
    // "Louder" is about the volume.
    if let (true, Some((_, about))) = (which.is_empty(), &compared) {
        which.extend(Some(*about).filter(|about| !about.is_empty()));
    }
    let fits = |(_, words): &&(usize, Vec<String>)| {
        which
            .iter()
            .all(|word| words.iter().any(|other| alike(word, other)))
    };
    let mut fitting = dials.iter().filter(fits);
    let (i, _) = fitting.next().filter(|_| !which.is_empty())?;
    if fitting.next().is_some() {
        return None;
    }
    // "A lemonade" is one, if there is none yet.
    let is_one = ["a", "an"].contains(&said[0].as_str()) && matcher::value(&view.items[*i]) == "0";
    let value = match compared {
        Some((by, _)) => by,
        None => number(&view.items[*i], piece, &said, &at).or_else(|| is_one.then(|| "1".into()))?,
    };
    Some((*i, value))
}

/// "8 pm" is no amount, and nor is the 8 in "a lemonade at 8".
fn says_when(piece: &str, said: &[String]) -> bool {
    let is_when =
        |pair: &[String]| ["at", "for", "from", "until"].contains(&pair[0].as_str()) && is_number(&pair[1]);
    let is_one = said
        .first()
        .is_some_and(|word| ["a", "an"].contains(&word.as_str()));
    said.iter().any(|word| is_hour(piece, word)) || is_one && said.windows(2).any(is_when)
}

/// Is this number only in your words as "8 pm" or "8 o'clock"?
pub(super) fn is_hour(request: &str, number: &str) -> bool {
    let request = request
        .to_lowercase()
        .replace("o'clock", "oclock")
        .replace("o’clock", "oclock");
    let words: Vec<&str> = request
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let is_end = |word: &str| ["am", "pm", "oclock"].contains(&word);
    // Is it there, and does it say so? "Eight" is the same as "8".
    let hour = |i: usize| {
        let word = words[i].trim_end_matches("am").trim_end_matches("pm");
        let is_it = is_number(word) && meant(word).first().is_some_and(|word| word == number);
        is_it.then(|| word != words[i] || words.get(i + 1).is_some_and(|next| is_end(next)))
    };
    let mut hours = (0..words.len()).filter_map(hour).peekable();
    hours.peek().is_some() && hours.all(|is_hour| is_hour)
}

/// "A bit louder" is "+10%" of the volume. `None` if there is a number, because then that counts.
fn compared(said: &[String]) -> Option<(String, &'static str)> {
    let has = |word: &str| said.iter().any(|other| other == word);
    let mut ways = COMPARES.iter().filter(|(word, ..)| has(word));
    let (_, way, about) = ways.next().filter(|_| ways.next().is_none())?;
    if said.iter().any(|word| is_number(word)) || ["no", "not", "than"].iter().any(|word| has(word)) {
        return None;
    }
    let part = match () {
        () if has("all") && has("way") => 100,
        () if ["far", "lot", "much"].iter().any(|word| has(word)) => 30,
        () => 10,
    };
    Some((format!("{:+}%", way * part), about))
}

/// The number it should become.
fn number(item: &Item, piece: &str, said: &[String], at: &dyn Fn(&str) -> Option<usize>) -> Option<String> {
    let mut numbers = said.iter().filter(|word| is_number(word));
    let (first, second) = (numbers.next(), numbers.next());
    let is_limit = at("than").is_some();
    if second.is_some() || at("by").is_some() {
        return None;
    }
    if says_no(piece) && !is_limit {
        // "No tip" is 0, but "not 3" is no number at all.
        let is_none = first.is_none() && ["no", "without"].contains(&said[0].as_str());
        return is_none.then(|| "0".to_owned());
    }
    let compares = ["another", "extra", "fewer", "less", "more"]
        .iter()
        .any(|word| at(word).is_some());
    if first.is_none() && !compares {
        return None;
    }
    if let Some(number) = picker::counted(item, piece) {
        return Some(number.to_string());
    }
    first.filter(|number| number.parse::<f64>().is_ok()).cloned()
}

/// "Add two pairs" sets the counter for how many there will be, before anything is clicked. For numbers
/// that have no place yet.
pub fn quantity(view: &View, request: &str, left: &[String]) -> Option<(usize, String)> {
    const NAMES: [&str; 5] = ["amount", "count", "number", "qty", "quantity"];
    let counts = |i: &usize| {
        let item = &view.items[*i];
        let is_named = || {
            meant(matcher::label(item))
                .iter()
                .any(|word| NAMES.contains(&word.as_str()))
        };
        item.dial && !item.around && is_named()
    };
    let mut counters = (0..view.items.len()).filter(counts);
    let counter = counters.next().filter(|_| counters.next().is_none())?;
    let said = meant(request);
    let left: Vec<String> = left.iter().flat_map(|part| meant(part)).collect();
    // "Size 44", "at 5" and "in two weeks" are not how many you want.
    let is_count = |i: &usize| {
        let before = i.checked_sub(1).map(|i| said[i].as_str());
        let after = said.get(i + 1).map_or("", String::as_str);
        left.contains(&said[*i])
            && said[*i]
                .parse::<u8>()
                .is_ok_and(|number| (1..100).contains(&number))
            && before.is_none_or(|word| {
                *i == 1 || word == "and" || [SMALL, COMMANDS].iter().any(|list| list.contains(&word))
            })
            && !SPANS.contains(&after)
    };
    let mut counts = (0..said.len()).filter(is_count);
    let i = counts.next().filter(|_| counts.next().is_none())?;
    Some((counter, said[i].clone()))
}

/// "One size smaller" is the option before the one that is on. The inner one is `None` if there is no
/// such option.
pub fn next_size(view: &View, request: &str) -> Option<Option<usize>> {
    const SIZES: [&str; 9] = ["xxs", "xs", "s", "m", "l", "xl", "xxl", "xxxl", "xxxxl"];
    const OTHERS: [&str; 8] = ["get", "go", "next", "size", "sizes", "take", "thanks", "try"];
    let said = meant(request);
    let by = COMPARES
        .iter()
        .find(|(word, _, about)| {
            (*about == "size" || about.is_empty()) && said.iter().any(|other| other == word)
        })
        .map(|(_, by, _)| *by)?;
    let is_known = |word: &String| {
        !tells(word)
            || is_number(word)
            || OTHERS.contains(&word.as_str())
            || STRENGTHS.contains(&word.as_str())
            || COMPARES.iter().any(|(other, ..)| other == word)
    };
    if !said.iter().any(|word| word.starts_with("size")) || !said.iter().all(is_known) {
        return None;
    }
    let mut numbers = said.iter().filter(|word| is_number(word));
    let count: i64 = match (numbers.next(), numbers.next()) {
        (None, _) => 1,
        (Some(number), None) => number.parse().ok()?,
        _ => return None,
    };
    let size = |i: usize| -> Option<f64> {
        let label = matcher::label(&view.items[i]);
        let letters = SIZES.iter().position(|size| label.eq_ignore_ascii_case(size));
        letters.map(|i| i as f64).or_else(|| label.parse().ok())
    };
    let is_option = |i: &usize| view.items[*i].kind == "option" && size(*i).is_some();
    let is_on = |i: &usize| is_option(i) && view.items[*i].name.ends_with(", on");
    let mut on = (0..view.items.len()).filter(is_on);
    let on = on.next().filter(|_| on.next().is_none())?;
    let first = (0..=on).rev().take_while(is_option).last()?;
    let row: Vec<(usize, f64)> = (first..view.items.len())
        .take_while(is_option)
        .filter_map(|i| Some((i, size(i)?)))
        .collect();
    let steps = row.windows(2).map(|pair| (pair[1].1 - pair[0].1).abs());
    let step = steps.filter(|step| *step > 0.0).min_by(f64::total_cmp)?;
    let wanted = size(on)? + (by * count) as f64 * step;
    let is_it = |(_, size): &&(usize, f64)| (size - wanted).abs() < step / 4.0;
    Some(row.iter().find(is_it).map(|(i, _)| *i))
}

/// "Not more than 1200" is for "Highest rent", and "from 600" for "Lowest rent". The other one is `true`
/// if the request is about nothing else.
pub fn limits(view: &View, request: &str) -> (Vec<(usize, String)>, bool) {
    const UNITS: &[&str] = &[
        "cost",
        "day",
        "dollar",
        "euro",
        "hour",
        "kilometer",
        "meter",
        "min",
        "minute",
        "month",
        "night",
        "per",
        "please",
        "pound",
        "price",
        "week",
    ];
    let request = request.to_lowercase();
    let words: Vec<&str> = request.split_whitespace().map(bare).collect();
    let mut found: Vec<(usize, String)> = vec![];
    let mut last = None;
    let mut others = false;
    for i in 0..words.len() {
        let Some(number) = plain_number(words[i]) else {
            continue;
        };
        let after_low = last == Some((i.wrapping_sub(2), false)) && ["and", "to"].contains(&words[i - 1]);
        let is_time = words.get(i + 1).is_some_and(|word| ["am", "pm"].contains(word));
        let is_most = if after_low { Some(true) } else { bound(&words, i) };
        let place = is_most
            .filter(|_| !is_time)
            .and_then(|most| limit_for(view, &words, most));
        last = is_most.map(|most| (i, most));
        match place {
            Some(place) if found.iter().all(|(other, _)| *other != place) => found.push((place, number)),
            _ => others = true,
        }
    }
    let known = |word: &str| {
        let is_in_label = |(i, _): &(usize, String)| {
            let label = meant(matcher::label(&view.items[*i]));
            label.iter().any(|other| alike(word, other))
        };
        [MORE, LESS, LEAST, MOST, NO, &["between", "than"]]
            .iter()
            .any(|list| list.contains(&word))
            || UNITS.iter().any(|unit| alike(unit, word))
            || FILLERS.contains(&word)
            || found.iter().any(is_in_label)
    };
    let rest = words
        .iter()
        .filter(|word| tells(word) && plain_number(word).is_none() && !known(word));
    let is_all = !found.is_empty() && !others && rest.count() <= 1;
    (found, is_all)
}

const MORE: &[&str] = &[
    "above", "bigger", "greater", "higher", "larger", "later", "longer", "more", "older", "over",
];
const LESS: &[&str] = &[
    "below", "cheaper", "earlier", "fewer", "less", "lower", "shorter", "smaller", "under", "younger",
];
const LEAST: &[&str] = &[
    "after", "since", "least", "lowest", "min", "minimum", "shortest", "smallest",
];
const MOST: &[&str] = &[
    "before", "until", "highest", "largest", "longest", "max", "maximum", "most",
];
const NO: &[&str] = &["don't", "never", "no", "not", "nothing", "shouldn't", "without"];

fn bare(word: &str) -> &str {
    word.trim_matches(|c: char| !c.is_alphanumeric())
}

/// "1,200" and "six" as digits.
fn plain_number(word: &str) -> Option<String> {
    let digits = match word.split_once(',') {
        Some((begin, end)) if end.len() == 3 => format!("{begin}{end}"),
        _ => word.to_owned(),
    };
    if digits.starts_with(|c: char| c.is_ascii_digit()) && digits.parse::<f64>().is_ok() {
        return Some(digits);
    }
    let said = meant(word);
    said.into_iter()
        .next()
        .filter(|said| word.chars().all(char::is_alphabetic) && is_number(said))
}

/// Is this number the most that it may be, or the least? `None` if it is no limit.
fn bound(words: &[&str], i: usize) -> Option<bool> {
    let before = |n: usize| i.checked_sub(n).map_or("", |i| words[i]);
    let after = (
        words.get(i + 1).copied().unwrap_or(""),
        words.get(i + 2).copied().unwrap_or(""),
    );
    let is_not = words[..i].iter().rev().take(5).any(|word| NO.contains(word));
    let word = if before(1) == "than" { before(2) } else { before(1) };
    // "Older than 2010" is before that.
    let is_year = words[i].len() == 4 && words[i].starts_with(['1', '2']);
    let word = match word {
        "older" | "earlier" if is_year => "less",
        "newer" | "younger" | "later" if is_year => "more",
        "after" | "before" | "since" | "until" if !is_year => return None,
        word => word,
    };
    let most = match word {
        "to" => return (before(2) == "up").then_some(true),
        "between" | "from" => return Some(false),
        "within" => return Some(true),
        word if LEAST.contains(&word) => return Some(false),
        word if MOST.contains(&word) => return Some(true),
        word if LESS.contains(&word) => Some(!is_not),
        word if MORE.contains(&word) => Some(is_not),
        _ => None,
    };
    // "900 at most", "50 euros or less"
    let next = |n: usize| words.get(i + n).copied().unwrap_or("");
    let ends = |n: usize| match (next(n), next(n + 1)) {
        ("at", "most") | ("or", "less") | ("max" | "maximum", _) => Some(true),
        ("at", "least") | ("or", "more") | ("minimum", _) => Some(false),
        _ => None,
    };
    most.or_else(|| ends(1))
        .or_else(|| ends(2))
        .filter(|_| !after.0.is_empty() || most.is_some())
}

/// Is this field for the most or the least of something?
pub(super) fn is_limit(item: &Item) -> bool {
    is_for(item, LEAST) || is_for(item, MOST)
}

fn is_for(item: &Item, limit: &[&str]) -> bool {
    let label = meant(matcher::label(item));
    // "Cooking time (min)" is about minutes.
    let mut words = label.iter().enumerate();
    words.any(|(at, word)| limit.contains(&word.as_str()) && (word != "min" || at == 0))
}

/// The only field for the most or the least of something. If there are more, the one that you named.
fn limit_for(view: &View, words: &[&str], most: bool) -> Option<usize> {
    let label = |i: usize| meant(matcher::label(&view.items[i]));
    let is_limit = |i: &usize| {
        let item = &view.items[*i];
        item.kind == "field" && !item.around && !item.parts && is_for(item, if most { MOST } else { LEAST })
    };
    let fields: Vec<usize> = (0..view.items.len()).filter(is_limit).collect();
    let is_named = |i: &&usize| {
        let says_what =
            |word: &String| tells(word) && ![LEAST, MOST].iter().any(|list| list.contains(&word.as_str()));
        label(**i)
            .iter()
            .filter(|word| says_what(word))
            .any(|word| words.iter().any(|said| alike(said, word)))
    };
    match fields[..] {
        [field] => Some(field),
        _ => {
            let mut named = fields.iter().filter(is_named);
            named.next().filter(|_| named.next().is_none()).copied()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(lines: &[(&str, &str)]) -> View {
        let item = |(i, &(kind, name)): (usize, &(&str, &str))| Item {
            id: i,
            kind: kind.trim_start_matches("dial ").into(),
            name: name.into(),
            dial: kind.starts_with("dial"),
            ..Item::default()
        };
        View {
            items: lines.iter().enumerate().map(item).collect(),
            ..View::default()
        }
    }
    fn basket() -> View {
        let mut lines = vec![("heading", "Your basket")];
        for (name, about, number) in [
            ("Green tea", "Loose leaf, 100 g", "quantity: 1"),
            ("Forest honey", "Jar, 250 g", "quantity: 1"),
            ("Rice crackers", "Sea salt, 6 packs", "quantity: 2"),
        ] {
            lines.extend([
                ("heading", name),
                ("text", about),
                ("button", "Remove"),
                ("button", "Reduce quantity"),
                ("dial field", number),
                ("button", "Increase quantity"),
            ]);
        }
        lines.extend([
            ("checkbox", "Wrap it as a gift, off"),
            ("dial field", "Tip for the driver (%): 5"),
            ("button", "Check out"),
        ]);
        page(&lines)
    }
    /// The places are those of the numbers in the basket: tea 5, honey 11, crackers 17, tip 20.
    fn found(request: &str) -> Vec<(usize, String)> {
        amounts(&basket(), request).unwrap_or_default()
    }
    fn is(places: &[(usize, &str)]) -> Vec<(usize, String)> {
        places
            .iter()
            .map(|(i, number)| (*i, (*number).to_owned()))
            .collect()
    }

    #[test]
    fn a_number_is_for_the_row_you_named() {
        for request in [
            "I need three of the green tea",
            "change the green tea to 3",
            "3 green tea please",
            "make it three packs of green tea",
            "two more green tea",
        ] {
            assert_eq!(found(request), is(&[(5, "3")]), "{request}");
        }
        assert_eq!(found("one more honey please"), is(&[(11, "2")]));
        assert_eq!(found("another honey"), is(&[(11, "2")]));
        assert_eq!(found("remove one of the crackers"), is(&[(17, "1")]));
        assert_eq!(
            found("two honey and only one pack of crackers"),
            is(&[(11, "2"), (17, "1")])
        );
    }

    #[test]
    fn a_slider_gets_it_too() {
        for request in [
            "Give the driver a 15 percent tip",
            "set the tip to 15%",
            "a tip of 15, please",
        ] {
            assert_eq!(found(request), is(&[(20, "15")]), "{request}");
        }
        assert_eq!(found("No tip"), is(&[(20, "0")]));
        assert_eq!(found("no more than a 10 percent tip"), is(&[(20, "10")]));
    }

    #[test]
    fn anything_else_is_for_the_model() {
        for request in [
            "Remove the crackers", // all of them
            "add honey",           // that could be a button
            "make it three",       // of what?
            "raise the tip by 3",  // 8, and not 3
            "open the 3 star reviews of the green tea",
            "delete 2 honey",
            "two honey and wrap it",
            "not 3 green tea",
            "between 5 and 10 percent tip",
            "three of the tea and four of the tea",
            "",
        ] {
            assert_eq!(found(request), is(&[]), "{request}");
        }
        // It could be either of them.
        let two = page(&[("dial field", "Price from: 5"), ("dial field", "Price to: 9")]);
        assert_eq!(amounts(&two, "set the price to 7"), None);
    }

    fn shoes() -> View {
        page(&[
            ("text", "Colour: Black"),
            ("option", "Black, on"),
            ("option", "Red, off"),
            ("text", "Size (EU)"),
            ("option", "40, off"),
            ("option", "41, off"),
            ("option", "42, on"),
            ("option", "43, off"),
            ("option", "45, off"),
            ("text", "Quantity"),
            ("button", "Decrease quantity"),
            ("dial field", "quantity: 1"),
            ("button", "Increase quantity"),
            ("button", "Add to basket"),
        ])
    }

    #[test]
    fn a_thing_is_one_of_it() {
        let dinner = page(&[
            ("text", "Margherita"),
            ("button", "One less"),
            ("dial field", "Margherita: 0"),
            ("button", "One more"),
            ("text", "Lemonade"),
            ("button", "One less"),
            ("dial field", "Lemonade: 0"),
            ("button", "One more"),
        ]);
        let found = |request: &str| amounts(&dinner, request).unwrap_or_default();
        assert_eq!(found("two margheritas and a lemonade"), is(&[(2, "2"), (6, "1")]));
        assert_eq!(found("a margherita, please"), is(&[(2, "1")]));
        assert_eq!(found("the lemonade"), []);
        // When you want it is not how many you want.
        for request in [
            "a lemonade for 8 pm",
            "lemonade at 8 am",
            "a lemonade at 8",
            "2 lemonades at 7 o'clock",
        ] {
            assert_eq!(found(request), [], "{request}");
        }
        assert_eq!(found("8 lemonades"), is(&[(6, "8")]));
        // With one in the basket already, "a lemonade" may be about that one.
        let mut more = dinner.clone();
        more.items[6].name = "Lemonade: 1".into();
        assert_eq!(amounts(&more, "a lemonade"), None);
    }

    #[test]
    fn a_little_more_needs_no_number() {
        let view = page(&[
            ("text", "Text size"),
            ("dial field", "Text size: 14"),
            ("dial field", "Volume: 50"),
            ("dial field", "Brightness: 70"),
            ("button", "Save"),
        ]);
        for (request, place, by) in [
            ("make the text a bit bigger", 1, "+10%"),
            ("make the text smaller", 1, "-10%"),
            ("a much larger text please", 1, "+30%"),
            ("make it louder", 2, "+10%"),
            ("turn the volume down a little", 2, "-10%"),
            ("turn the brightness up", 3, "+10%"),
            ("a bit brighter", 3, "+10%"),
            ("turn the volume all the way up", 2, "+100%"),
        ] {
            assert_eq!(
                amounts(&view, request),
                Some(vec![(place, by.into())]),
                "{request}"
            );
        }
        for request in [
            "make the picture bigger",
            "make it bigger and save it",
            "turn it up",
            "text size",
        ] {
            let found = amounts(&view, request);
            assert!(found.is_none(), "{request}: {found:?}");
        }
    }

    #[test]
    fn how_many_goes_into_the_counter_first() {
        let left = |text: &str| vec![text.to_owned()];
        for (request, rest) in [
            ("add two pairs to the basket", "two"),
            ("put 2 of them in my basket", "2"),
            ("in red, and I need two", "two"),
        ] {
            assert_eq!(
                quantity(&shoes(), request, &left(rest)),
                Some((11, "2".into())),
                "{request}"
            );
        }
        for (request, rest) in [
            ("add size 44 to the basket", "44"),
            ("add it to the basket at 5", "5"),
            ("add it with the code 4711", "4711"),
            ("add it to the basket", "today"),
        ] {
            assert_eq!(quantity(&shoes(), request, &left(rest)), None, "{request}");
        }
        // Each row has its own counter, so nobody knows which one you mean.
        assert_eq!(quantity(&basket(), "add two of them", &left("two")), None);
    }

    #[test]
    fn a_size_can_be_the_next_one() {
        for (request, place) in [
            ("one size smaller please", Some(5)),
            ("take a size bigger", Some(7)),
            ("the next size up", Some(7)),
            ("two sizes smaller", Some(4)),
            ("two sizes bigger", None), // There is no 44.
        ] {
            assert_eq!(next_size(&shoes(), request), Some(place), "{request}");
        }
        for request in [
            "size 41",
            "smaller pictures",
            "which size is this",
            "a smaller basket",
        ] {
            assert_eq!(next_size(&shoes(), request), None, "{request}");
        }
        let shirt = page(&[
            ("option", "S, off"),
            ("option", "M, on"),
            ("option", "L, off"),
            ("option", "XL, off"),
        ]);
        assert_eq!(next_size(&shirt, "one size larger"), Some(Some(2)));
        assert_eq!(next_size(&shirt, "two sizes smaller"), Some(None));
    }

    #[test]
    fn a_limit_is_for_the_least_or_the_most() {
        let homes = page(&[
            ("popup", "Area: Everywhere"),
            ("field", "Lowest rent (€), empty"),
            ("field", "Highest rent (€), empty"),
            ("checkbox", "3, off"),
            ("checkbox", "Balcony, off"),
        ]);
        for (request, places, is_all) in [
            ("not more than 1200 euros", is(&[(2, "1200")]), true),
            ("up to 900", is(&[(2, "900")]), true),
            ("under €1,200 please", is(&[(2, "1200")]), true),
            ("it should cost 900 at most", is(&[(2, "900")]), true),
            ("at least 500", is(&[(1, "500")]), true),
            ("between 600 and 900", is(&[(1, "600"), (2, "900")]), true),
            ("from 600 to 900 euros", is(&[(1, "600"), (2, "900")]), true),
            (
                "three rooms with a balcony, not more than 1200 euros",
                is(&[(2, "1200")]),
                false,
            ),
            ("three rooms", vec![], false),
            ("the balcony is 12 m long", vec![], false),
        ] {
            assert_eq!(limits(&homes, request), (places, is_all), "{request}");
        }
        let recipes = page(&[
            ("dial field", "Longest cooking time in minutes: 120"),
            ("button", "Reset"),
        ]);
        let books = page(&[
            ("field", "Published after, empty"),
            ("field", "Published before, empty"),
        ]);
        for (request, place) in [
            ("nothing older than 2010", 0),
            ("newer than 2010", 0),
            ("from 2010 on", 0),
            ("older than 2010", 1),
            ("nothing newer than 2010", 1),
        ] {
            assert_eq!(limits(&books, request).0, is(&[(place, "2010")]), "{request}");
        }
        for request in [
            "nothing that takes longer than 45 minutes",
            "no more than 45 minutes",
            "at most 45 min",
        ] {
            assert_eq!(limits(&recipes, request), (is(&[(0, "45")]), true), "{request}");
        }
        assert_eq!(
            limits(&recipes, "at least 45 minutes").0,
            [],
            "there is no such field"
        );
        // Of two, you have to say which one you mean.
        let two = page(&[("field", "Max price, empty"), ("field", "Max size, empty")]);
        assert_eq!(limits(&two, "at most 100").0, []);
        assert_eq!(limits(&two, "a price of at most 100").0, is(&[(0, "100")]));
    }
}
