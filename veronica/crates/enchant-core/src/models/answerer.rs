//! Answers a question about what is on the screen. The reader says what it found, and this checks it: an answer
//! with a number that is nowhere on the page is worse than none.

use super::form::meant;
use super::page::Page;
use super::reader::Said;
use super::server::ModelError;
use super::words;
use crate::view::{Rect, harmless};

pub const RULES: &str = "You answer questions about the page that is open on someone's screen.
- Use only what the page says, and what follows from it. For a question about one case, use the rule on the page that covers it.
- Answer in one short sentence, with the exact names, numbers and times from the page.
- For yes or no questions, begin with Yes or No.
- For the cheapest, longest or most, compare all of them. To count, first list what counts.
- Only if the page says nothing about it, answer: Not on this page.";

/// Of a long page the reader first gets only what is about the question. Reading all of it takes seconds.
const FEW: usize = 5_000;
/// How many letters of a page each of them has room for.
const FOR_READER: usize = 16_000;
const FOR_SECOND: usize = 9_000;

/// Who is asked.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Who {
    Reader,
    /// The model that also picks things. It is wrong more often, but it never refuses.
    Second,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    pub text: String,
    /// Where on the page it says so.
    pub place: Option<Rect>,
}

/// `None` if the page does not say it. `now` is the day and the time in words.
pub fn answer(
    page: &Page,
    question: &str,
    now: &str,
    ask: &mut dyn FnMut(Who, &str) -> Result<Said, ModelError>,
) -> Result<Option<Answer>, ModelError> {
    let all = page.shown(question, FOR_READER);
    if all.is_empty() {
        return Ok(None);
    }
    let mut tries = vec![
        (Who::Second, page.shown(question, FOR_SECOND)),
        (Who::Reader, all),
    ];
    let few = page.shown(question, FEW);
    if few.len() < tries[1].1.len() && !is_about_all(question) {
        tries.push((Who::Reader, few));
    }
    while let Some((who, shown)) = tries.pop() {
        let is_last = tries.last().is_none_or(|(next, _)| *next == Who::Second);
        let mut told = String::from("The page:\n");
        // The same without the numbers of the lines, which are no numbers of the page.
        let mut plain = format!("{question}\n");
        for (number, line) in shown.iter().enumerate() {
            // The parts of a page stay apart.
            let ends = line
                .checked_sub(1)
                .is_some_and(|before| page.lines[before].text.is_empty());
            if ends && number > 0 {
                told.push('\n');
            }
            told += &format!("{}. {}\n", number + 1, page.lines[*line].text);
            plain += &format!("{}\n", page.lines[*line].text);
        }
        if is_about_now(question) {
            told += &format!("\nIt is now {now}.\n");
            plain += now;
        }
        told += &format!("\nThe question: {}", harmless(question));
        let said = match ask(who, &told) {
            Ok(said) => said,
            Err(ModelError::Interrupted) => return Err(ModelError::Interrupted),
            Err(_) if who == Who::Reader => {
                tries.truncate(1);
                continue;
            }
            Err(why) => return Err(why),
        };
        if is_missing(&said.answer) {
            if is_last {
                return Ok(None);
            }
            continue;
        }
        let lines = said.lines.iter().filter_map(|n| shown.get(n.checked_sub(1)?));
        let named: Vec<usize> = lines.copied().collect();
        let from: Vec<&str> = named.iter().map(|i| page.lines[*i].text.as_str()).collect();
        if !has_its_numbers(&said.answer, &plain, question, &from) {
            continue;
        }
        return Ok(Some(Answer {
            place: page.source(question, &said.answer, &named).map(|line| line.frame),
            text: said.answer.trim().into(),
        }));
    }
    Ok(None)
}

/// Does it say that the page has no answer?
fn is_missing(answer: &str) -> bool {
    let said = words(answer).join(" ");
    let without = [
        "not on this page",
        "not on the page",
        "not mentioned",
        "not mention",
        "not say",
        "not stated",
        "not specified",
        "no information",
        "not provide",
    ];
    // "No guarantee is mentioned on this page"
    let is_none = said.starts_with("no ")
        && (said.contains("mentioned on this page") || said.contains("mentioned on the page"));
    said.is_empty() || is_none || without.iter().any(|words| said.contains(words))
}

/// Is every number in the answer also in what it was told, or worked out `from` the lines it names? A small one
/// may be how many there are.
fn has_its_numbers(answer: &str, told: &str, question: &str, from: &[&str]) -> bool {
    let there = numbers(told);
    let small = |number: &String| number.len() == 1;
    let new = numbers(answer)
        .into_iter()
        .filter(|number| !small(number) && !there.contains(number));
    let mut new = new.peekable();
    if new.peek().is_none() {
        return true;
    }
    let possible = worked_out(question, from);
    new.all(|number| {
        let is_it = |other: &f64| {
            number
                .parse()
                .is_ok_and(|number: f64| (number - other).abs() < 0.006)
        };
        possible.iter().any(is_it)
    })
}

/// What two of these numbers make together, and all of a line.
fn worked_out(question: &str, from: &[&str]) -> Vec<f64> {
    if from.is_empty() {
        return vec![];
    }
    // "Two adults"
    let named = |text: &str| -> Vec<f64> {
        let words = words(text).into_iter();
        let words = words.filter(|word| !word.starts_with(|c: char| c.is_ascii_digit()));
        words
            .filter_map(|word| meant(&word).pop()?.parse().ok())
            .collect()
    };
    let (mut simple, mut times, mut all) = (named(question), vec![], vec![]);
    for line in [from, &[question]].concat() {
        let (clock, plain): (Vec<_>, Vec<_>) = numbers(line).into_iter().partition(|n| n.contains(':'));
        let plain: Vec<f64> = plain.iter().filter_map(|number| number.parse().ok()).collect();
        times.extend(clock.iter().filter_map(|time| {
            let (hour, minute) = time.split_once(':')?;
            Some(hour.parse::<f64>().unwrap_or(0.0) * 60.0 + minute.parse::<f64>().ok()?)
        }));
        all.push(plain.iter().sum());
        simple.extend(plain);
    }
    all.push(simple.iter().sum());
    simple.extend(from.iter().flat_map(|line| named(line)));
    for (i, a) in simple.iter().enumerate() {
        for b in &simple[i + 1..] {
            all.extend([a + b, (a - b).abs(), a * b]);
            // "20% off"
            all.extend([a * (1.0 - b / 100.0), b * (1.0 - a / 100.0)]);
        }
    }
    for (i, a) in times.iter().enumerate() {
        for b in &times[i + 1..] {
            let takes = (a - b).abs();
            all.extend([takes, (takes / 60.0).floor(), takes % 60.0]);
        }
    }
    all
}

/// "1,400" and "1400" are the same, and so are "09:12" and "9:12".
fn numbers(text: &str) -> Vec<String> {
    let mut all = vec![];
    let is_part = |c: char| c.is_ascii_digit() || [',', '.', ':'].contains(&c);
    for run in text.split(|c| !is_part(c)) {
        let run = run.trim_matches([',', '.', ':']);
        if !run.contains(|c: char| c.is_ascii_digit()) {
            continue;
        }
        let groups: Vec<&str> = run.split([',', '.']).collect();
        let is_long = groups.len() > 1 && groups[1..].iter().all(|group| group.len() == 3);
        let number = if is_long {
            groups.concat()
        } else {
            run.replace(',', ".")
        };
        let number = number.trim_start_matches('0');
        all.push(if number.is_empty() {
            "0".into()
        } else {
            number.to_owned()
        });
    }
    all
}

/// Is it about more than one place on the page? "The cheapest", "how many", "which of them"
fn is_about_all(question: &str) -> bool {
    const ALL: &[&str] = &[
        "all",
        "any",
        "anyone",
        "anything",
        "both",
        "compare",
        "count",
        "each",
        "every",
        "everyone",
        "everything",
        "least",
        "less",
        "list",
        "many",
        "more",
        "most",
        "others",
        "summary",
        "summarize",
        "together",
        "total",
        "worst",
        "best",
        "about",
    ];
    const NO: &[&str] = &[
        "guest", "interest", "latest", "nearest", "request", "rest", "test", "west",
    ];
    words(question).iter().any(|word| {
        ALL.contains(&word.as_str())
            || word.len() > 4 && word.ends_with("est") && !NO.contains(&word.as_str())
    })
}

/// Only then the time matters. Otherwise it could be mistaken for something on the page.
fn is_about_now(question: &str) -> bool {
    const NOW: &[&str] = &[
        "now",
        "today",
        "tonight",
        "tomorrow",
        "yesterday",
        "still",
        "yet",
        "currently",
        "week",
        "next",
        "left",
        "late",
        "open",
        "closed",
        "soon",
        "ago",
        "days",
    ];
    words(question).iter().any(|word| NOW.contains(&word.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::Item;

    fn page(lines: &[&str]) -> Page {
        let item = |(i, text): (usize, &&str)| Item {
            kind: "text".into(),
            name: (*text).into(),
            frame: Rect {
                x: 0.0,
                y: 30.0 * i as f64,
                width: 300.0,
                height: 20.0,
            },
            ..Item::default()
        };
        let items: Vec<Item> = lines.iter().enumerate().map(item).collect();
        Page::new("Safari", "Shop", &items)
    }
    fn said(lines: &[usize], answer: &str) -> Result<Said, ModelError> {
        Ok(Said {
            lines: lines.to_vec(),
            answer: answer.into(),
        })
    }

    #[test]
    fn answers_and_shows_where_it_says_so() {
        let page = page(&[
            "We are a small shop.",
            "Delivery takes 3 to 5 days.",
            "Closed on Sundays.",
        ]);
        let mut told = String::new();
        let found = answer(
            &page,
            "how long does delivery take?",
            "Tuesday, 9:00",
            &mut |who, prompt| {
                assert_eq!(who, Who::Reader);
                told = prompt.into();
                said(&[2], " Delivery takes 3 to 5 days. ")
            },
        );
        let found = found.unwrap().unwrap();
        assert_eq!(found.text, "Delivery takes 3 to 5 days.");
        assert_eq!(found.place.unwrap().y, 30.0);
        assert_eq!(
            told,
            "The page:\n1. We are a small shop.\n2. Delivery takes 3 to 5 days.\n3. Closed on Sundays.\n\n\
             The question: how long does delivery take?"
        );
    }

    #[test]
    fn tells_the_time_only_if_that_matters() {
        let page = page(&["Open from 9:00 to 17:00."]);
        let mut prompts = vec![];
        for question in ["are you still open?", "how much is it?"] {
            let _ = answer(&page, question, "Tuesday, 18:05", &mut |_, prompt| {
                prompts.push(prompt.contains("It is now Tuesday, 18:05."));
                said(&[1], "No.")
            });
        }
        assert_eq!(prompts, [true, false]);
    }

    #[test]
    fn a_number_from_nowhere_is_not_believed() {
        let page = page(&[
            "The lamp costs £1,400.",
            "We open at 09:30.",
            "There are three of them.",
        ]);
        let mut asked = vec![];
        let mut ask = |answers: [&'static str; 2]| {
            asked.clear();
            let found = answer(&page, "how much is it?", "", &mut |who, _| {
                asked.push(who);
                said(&[], answers[usize::from(who == Who::Second)])
            });
            (found.unwrap().map(|answer| answer.text), asked.len())
        };
        assert_eq!(ask(["It costs £1400.", ""]), (Some("It costs £1400.".into()), 1));
        assert_eq!(ask(["At 9:30.", ""]), (Some("At 9:30.".into()), 1));
        assert_eq!(
            ask(["There are 3.", ""]),
            (Some("There are 3.".into()), 1),
            "it may count"
        );
        assert_eq!(
            ask(["It costs £329.99.", "£1,400"]),
            (Some("£1,400".into()), 2),
            "the other one knows"
        );
        assert_eq!(ask(["It costs £329.99.", "£75"]), (None, 2));
    }

    #[test]
    fn a_number_may_be_worked_out_from_the_lines_it_names() {
        let is_fine = |answer: &str, question: &str, named: &[&str]| {
            let told = named.join("\n") + question;
            has_its_numbers(answer, &told, question, named)
        };
        let tickets = ["Adults | Price: €12", "Children | Price: €8"];
        assert!(is_fine(
            "Two adults cost €24.",
            "what do two adults cost?",
            &tickets
        ));
        assert!(is_fine(
            "Together that is €20.",
            "how much for one of each?",
            &tickets
        ));
        assert!(!is_fine("That is €35.", "how much for one of each?", &tickets));
        assert!(
            !is_fine("Two adults cost €24.", "what do two adults cost?", &[]),
            "it cannot say where from"
        );
        assert!(is_fine(
            "It is €120 cheaper.",
            "how much cheaper?",
            &["€879, was €999"]
        ));
        assert!(is_fine(
            "It costs €27.20.",
            "and for students?",
            &["€34 a month", "Students get 20% off"]
        ));
        assert!(is_fine(
            "€608",
            "what is it together?",
            &["Hotel €366, flights €212, castle €30."]
        ));
        let flat = ["The deposit is two months' rent.", "Rent: €870"];
        assert!(is_fine(
            "The deposit is €1,740.",
            "how much is the deposit?",
            &flat
        ));
        let train = ["11:25 | Arrives: 13:40"];
        assert!(is_fine(
            "It takes 2 hours and 15 minutes.",
            "how long is it?",
            &train
        ));
        assert!(is_fine("It takes 135 minutes.", "how long is it?", &train));
        assert!(!is_fine(
            "It takes 2 hours and 25 minutes.",
            "how long is it?",
            &train
        ));
    }

    #[test]
    fn the_date_and_the_number_of_a_line_are_not_on_the_page() {
        let lines: Vec<String> = (0..30)
            .map(|i| format!("Line {}", "abcdefghij".repeat(i % 3 + 1)))
            .collect();
        let page = page(&lines.iter().map(String::as_str).collect::<Vec<_>>());
        let ask = |question: &str, says: &'static str| {
            let now = "Tuesday, December 22, 2026, 18:05";
            answer(&page, question, now, &mut |_, _| said(&[1], says))
                .unwrap()
                .is_some()
        };
        assert!(
            !ask("how much is it?", "It costs €25."),
            "only the number of a line"
        );
        assert!(!ask("how much is it?", "It costs €22."), "only the date");
        assert!(ask("what day is it today?", "It is December 22."));
    }

    #[test]
    fn says_so_if_it_is_not_there() {
        let page = page(&["We are a small shop."]);
        let ask = |answered: &'static str| {
            let found = answer(&page, "do they have gift cards?", "", &mut |_, _| {
                said(&[], answered)
            });
            found.unwrap()
        };
        assert_eq!(ask("Not on this page."), None);
        assert_eq!(ask("No, the page does not mention gift cards."), None);
        assert_eq!(ask("No gift cards are mentioned on this page."), None);
        assert!(ask("No, only the ones they mentioned.").is_some());
        assert!(ask("No, we do not have gift cards.").is_some());
        // With nothing to read, nobody is asked. A model would make something up.
        let empty = answer(&Page::default(), "how much is it?", "", &mut |_, _| {
            panic!("asked")
        });
        assert_eq!(empty, Ok(None));
    }

    #[test]
    fn of_a_long_page_it_first_reads_what_is_about_the_question() {
        let mut lines = vec!["Nothing of this matters to anyone who only wants to know something else."; 150];
        lines[120] = "New laptops take twelve days.";
        let page = page(&lines);
        let mut asked = vec![];
        let mut ask = |question: &str, answers: [&'static str; 3]| {
            asked.clear();
            let found = answer(&page, question, "", &mut |who, prompt| {
                asked.push((who, prompt.len() < 6_000, prompt.contains("twelve days")));
                said(&[], answers[asked.len() - 1])
            });
            (found.unwrap().is_some(), asked.clone())
        };
        let few = (Who::Reader, true, true);
        let all = (Who::Reader, false, true);
        let second = (Who::Second, false, true);
        let question = "how long do laptops take?";
        assert_eq!(ask(question, ["Twelve days.", "", ""]), (true, vec![few]));
        // It may be somewhere else after all.
        assert_eq!(
            ask(question, ["Not on this page.", "Twelve days.", ""]),
            (true, vec![few, all])
        );
        assert_eq!(
            ask(question, ["Not on this page.", "Not on this page.", ""]),
            (false, vec![few, all])
        );
        assert_eq!(
            ask(question, ["45 days.", "46 days.", "Twelve days."]),
            (true, vec![few, all, second])
        );
        // For this it has to compare everything.
        assert_eq!(
            ask("which laptops take the longest?", ["Twelve days.", "", ""]),
            (true, vec![all])
        );
    }

    #[test]
    fn the_second_one_helps_if_the_reader_cannot() {
        let page = page(&["The money is taken on 28 September."]);
        let ask = |first: ModelError| {
            answer(&page, "when is it taken?", "", &mut |who, _| match who {
                Who::Reader => Err(first.clone()),
                Who::Second => said(&[1], "On 28 September."),
            })
        };
        let refused = ask(ModelError::Failed("may be unsafe".into())).unwrap();
        assert_eq!(refused.unwrap().text, "On 28 September.");
        assert!(ask(ModelError::Unreachable).unwrap().is_some());
        assert_eq!(ask(ModelError::Interrupted), Err(ModelError::Interrupted));
    }
}
