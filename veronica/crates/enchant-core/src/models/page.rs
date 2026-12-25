//! A whole page as text, also what is below the edge of the window. Questions are answered from this.

use super::words;
use crate::view::{Item, Rect, harmless};
use std::collections::HashSet;

/// Words that are in nearly every question and say nothing about where the answer is.
const EMPTY: &[&str] = &[
    "a", "am", "an", "and", "any", "are", "at", "be", "can", "did", "do", "does", "for", "from", "get",
    "has", "have", "how", "i", "if", "in", "is", "it", "long", "many", "me", "much", "my", "of", "on", "or",
    "s", "tell", "that", "the", "there", "they", "this", "to", "was", "what", "when", "where", "which",
    "who", "why", "will", "with", "would", "you", "your",
];

/// The kind of what stands at the top of a column in a table.
pub const COLUMN: &str = "column";
/// The kind of what stands in a table with such columns.
pub const CELL: &str = "cell";

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Line {
    pub text: String,
    pub frame: Rect,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Page {
    pub app: String,
    pub window: String,
    /// In reading order. An empty one stands between parts that do not belong together.
    pub lines: Vec<Line>,
}

/// Does the new one stand on the same line, after the old one?
pub(crate) fn is_beside(old: &Rect, new: &Rect) -> bool {
    (old.y..old.y + old.height).contains(&new.middle().1)
        && new.x >= old.x + old.width - 2.0
        && new.height < 2.5 * old.height
}

impl Page {
    /// Puts together what stands on one line, like a row of a table.
    pub fn new(app: &str, window: &str, items: &[Item]) -> Self {
        let mut lines: Vec<Line> = vec![];
        // The names of the columns of the table it is in.
        let mut columns: Vec<&Item> = vec![];
        for item in items {
            let mut text = said(item);
            if text.is_empty() {
                continue;
            }
            let new = item.frame;
            let beside = |old: &Line| is_beside(&old.frame, &new);
            let goes_on = lines.last().is_some_and(beside);
            if item.kind == COLUMN {
                // The next table has columns of its own.
                columns.retain(|column| (column.frame.y - new.y).abs() < new.height);
                columns.push(item);
            } else if let Some(name) = over(&columns, item, !goes_on) {
                text = format!("{name}: {text}");
            }
            if let Some(last) = lines.last_mut() {
                let old = last.frame;
                if goes_on {
                    last.text = format!("{} | {text}", last.text);
                    last.frame.width = new.x + new.width - old.x;
                    continue;
                }
                // Back up again: the next column, or the next card.
                if new.y + new.height <= old.y + 2.0 || item.kind == "heading" {
                    lines.push(Line::default());
                }
            }
            lines.push(Line { text, frame: new });
        }
        Self {
            app: app.into(),
            window: window.into(),
            lines,
        }
    }

    /// Which lines to show someone who has room for about this many letters. If there are more, those with the
    /// words of the question stay, and what is around them.
    pub fn shown(&self, question: &str, most: usize) -> Vec<usize> {
        let size = |line: &Line| line.text.len() + 1;
        let whole: usize = self.lines.iter().map(size).sum();
        let mut shown: Vec<usize> = if whole <= most {
            (0..self.lines.len()).collect()
        } else {
            self.about(question, most, size).into_iter().collect()
        };
        shown.retain(|i| !self.lines[*i].text.is_empty());
        shown.sort_unstable();
        shown
    }

    /// All of it.
    pub fn text(&self) -> String {
        let lines: Vec<&str> = self.lines.iter().map(|line| line.text.as_str()).collect();
        lines.join("\n").trim().to_owned()
    }

    /// The lines that say most about this, with those around them.
    fn about(&self, question: &str, most: usize, size: impl Fn(&Line) -> usize) -> HashSet<usize> {
        const AROUND: usize = 4;
        let asked = telling(question);
        let lines: Vec<Vec<String>> = self.lines.iter().map(|line| words(&line.text)).collect();
        // A word that is everywhere says little.
        let worth = |word: &String| {
            let with = lines
                .iter()
                .filter(|line| line.iter().any(|w| alike(w, word)))
                .count();
            1.0 / with.max(1) as f64
        };
        let worths: Vec<f64> = asked.iter().map(worth).collect();
        let score = |line: &Vec<String>| -> f64 {
            let has = |word: &String| line.iter().any(|w| alike(w, word));
            let found = asked.iter().zip(&worths).filter(|(word, _)| has(word));
            found.map(|(_, worth)| worth).sum()
        };
        let mut best: Vec<(usize, f64)> = lines.iter().map(score).enumerate().collect();
        best.sort_by(|(i, a), (j, b)| b.total_cmp(a).then(i.cmp(j)));
        let (mut keep, mut room) = (HashSet::new(), most);
        for (i, _) in best {
            for near in i.saturating_sub(AROUND)..(i + AROUND + 1).min(self.lines.len()) {
                let needs = size(&self.lines[near]);
                if keep.contains(&near) {
                    continue;
                }
                if needs > room {
                    return keep;
                }
                room -= needs;
                keep.insert(near);
            }
        }
        keep
    }

    /// Where on the page this was said: the line that shares the most with the answer, if there is one. The reader
    /// may have `named` some, and then it is one of those.
    pub fn source(&self, question: &str, answer: &str, named: &[usize]) -> Option<&Line> {
        let (asked, told) = (telling(question), telling(answer));
        let count = |line: &Line, these: &[String]| {
            let has = words(&line.text);
            these
                .iter()
                .filter(|word| has.iter().any(|w| alike(w, word)))
                .count()
        };
        // What the answer adds counts most, and above all its numbers.
        let new: Vec<String> = told.iter().filter(|w| !asked.contains(w)).cloned().collect();
        let numbers: Vec<String> = new.iter().filter(|w| is_number(w)).cloned().collect();
        let score = |line: &Line| 4 * count(line, &numbers) + 2 * count(line, &new) + count(line, &asked);
        let mut best: Option<(usize, &Line)> = None;
        let is_named = |i: &usize| named.is_empty() || named.contains(i);
        let lines = (0..self.lines.len()).filter(is_named).map(|i| &self.lines[i]);
        for line in lines.filter(|line| !line.text.is_empty()) {
            let score = score(line);
            if (count(line, &new) > 0 || !named.is_empty()) && best.is_none_or(|(most, _)| score > most) {
                best = Some((score, line));
            }
        }
        best.map(|(_, line)| line)
    }
}

/// The name of the column that this is in. What a row begins with says what the row is about, so it needs none.
pub(crate) fn over<'a>(columns: &[&'a Item], cell: &Item, begins_row: bool) -> Option<&'a str> {
    let starts = |column: &&Item| cell.frame.x >= column.frame.x - 2.0;
    let which = columns.iter().rposition(starts)?;
    let named = cell.kind == CELL && cell.frame.y >= columns[which].frame.y && !(begins_row && which == 0);
    named.then_some(columns[which].name.as_str())
}

/// The words that say something, once each.
pub(super) fn telling(text: &str) -> Vec<String> {
    let mut all = words(text);
    all.retain(|word| !EMPTY.contains(&word.as_str()));
    let mut seen = HashSet::new();
    all.retain(|word| seen.insert(word.clone()));
    all
}

fn is_number(word: &str) -> bool {
    word.contains(|c: char| c.is_ascii_digit())
}

/// The same word or a form of it: "deliver" and "delivery", "dog" and "dogs".
pub(super) fn alike(a: &str, b: &str) -> bool {
    let (short, long) = if a.len() < b.len() { (a, b) } else { (b, a) };
    let Some(end) = long.strip_prefix(short).filter(|_| !is_number(short)) else {
        return short == long;
    };
    end.is_empty() || (short.len() > 3 && end.len() < 4) || (short.len() == 3 && end == "s")
}

/// What it says, and what it is if that matters.
fn said(item: &Item) -> String {
    // Everyone knows what these mean, more than "on" or a picture of a box.
    const BOXES: &[(&str, &str)] = &[("☑", "[x]"), ("☒", "[x]"), ("✅", "[x]"), ("☐", "[ ]")];
    let mut name = harmless(&item.name);
    for (picture, sign) in BOXES {
        name = name.replace(picture, sign);
    }
    if item.kind == "checkbox" {
        match name.rsplit_once(", ") {
            Some((what, "on")) => return format!("[x] {what}"),
            Some((what, "off")) => return format!("[ ] {what}"),
            _ => {}
        }
    }
    match item.kind.as_str() {
        _ if name.is_empty() => name,
        "heading" => format!("# {name}"),
        "button" => format!("[{name}]"),
        "image" => format!("(picture: {name})"),
        _ => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(kind: &str, name: &str, (x, y): (f64, f64), (width, height): (f64, f64)) -> Item {
        Item {
            kind: kind.into(),
            name: name.into(),
            frame: Rect { x, y, width, height },
            ..Item::default()
        }
    }

    fn shop() -> Page {
        let items = [
            item("heading", "Delivery", (0.0, 0.0), (200.0, 30.0)),
            item("text", "Standard", (0.0, 40.0), (80.0, 20.0)),
            item("text", "3 to 5 working days", (100.0, 40.0), (150.0, 20.0)),
            item("text", "€4.90", (300.0, 40.0), (50.0, 20.0)),
            item("text", "Express", (0.0, 70.0), (80.0, 20.0)),
            item("text", "1 working day", (100.0, 70.0), (150.0, 20.0)),
            item("text", "€12", (300.0, 70.0), (50.0, 20.0)),
            item(
                "text",
                "Returns are free for 30 days.",
                (500.0, 0.0),
                (300.0, 20.0),
            ),
            item("button", "Send", (500.0, 30.0), (80.0, 30.0)),
        ];
        Page::new("Safari", "Shop", &items)
    }

    #[test]
    fn a_row_is_one_line_and_columns_stay_apart() {
        assert_eq!(
            shop().text(),
            "# Delivery\nStandard | 3 to 5 working days | €4.90\nExpress | 1 working day | €12\n\n\
             Returns are free for 30 days.\n[Send]"
        );
    }

    #[test]
    fn cells_carry_the_name_of_their_column() {
        let items = [
            item(COLUMN, "Day", (0.0, 0.0), (40.0, 20.0)),
            item(COLUMN, "Morning", (100.0, 0.0), (60.0, 20.0)),
            item(COLUMN, "Afternoon", (300.0, 0.0), (80.0, 20.0)),
            item(CELL, "Tuesday", (0.0, 30.0), (60.0, 20.0)),
            item(CELL, "8:00 to 12:00", (100.0, 30.0), (100.0, 20.0)),
            item(CELL, "closed", (300.0, 30.0), (50.0, 20.0)),
            item("text", "We have a lift.", (0.0, 70.0), (400.0, 20.0)),
            item(COLUMN, "What", (0.0, 100.0), (40.0, 20.0)),
            item(COLUMN, "Price", (200.0, 100.0), (60.0, 20.0)),
            item(CELL, "Check", (0.0, 130.0), (60.0, 20.0)),
            item(CELL, "€20", (200.0, 130.0), (40.0, 20.0)),
        ];
        assert_eq!(
            Page::new("Safari", "Doctor", &items).text(),
            "Day | Morning | Afternoon\nTuesday | Morning: 8:00 to 12:00 | Afternoon: closed\n\
             We have a lift.\nWhat | Price\nCheck | Price: €20"
        );
        // Often there is nothing in the corner.
        let page = Page::new("Safari", "Doctor", &items[1..6]);
        let row = "Tuesday | Morning: 8:00 to 12:00 | Afternoon: closed";
        assert_eq!(page.lines.last().unwrap().text, row);
    }

    #[test]
    fn a_long_page_keeps_what_the_question_is_about() {
        let mut items: Vec<Item> = (0..400)
            .map(|i| {
                item(
                    "text",
                    &format!("Something else {i}"),
                    (0.0, 30.0 * f64::from(i)),
                    (300.0, 20.0),
                )
            })
            .collect();
        items[333].name = "Dogs are welcome in the garden.".into();
        let page = Page::new("Safari", "Long", &items);
        let shown = page.shown("can I bring my dog?", 1500);
        assert!(shown.windows(3).any(|near| near == [332, 333, 334]), "{shown:?}");
        assert!((50..90).contains(&shown.len()), "{}", shown.len());
        // Without anything to go by it is the beginning.
        assert_eq!(page.shown("why?", 1500)[..3], [0, 1, 2]);
        assert_eq!(
            page.shown("why?", 100_000).len(),
            400,
            "there is room for all of it"
        );
    }

    #[test]
    fn boxes_look_like_boxes() {
        let items = [
            item("checkbox", "Book the hotel, on", (0.0, 0.0), (200.0, 20.0)),
            item("checkbox", "Ask Marta, off", (0.0, 30.0), (200.0, 20.0)),
            item("text", "☑ Castle tickets", (0.0, 60.0), (200.0, 20.0)),
            item("text", "• ☐ Travel insurance", (0.0, 90.0), (200.0, 20.0)),
        ];
        assert_eq!(
            Page::new("Notes", "To do", &items).text(),
            "[x] Book the hotel\n[ ] Ask Marta\n[x] Castle tickets\n• [ ] Travel insurance"
        );
    }

    #[test]
    fn finds_where_it_was_said() {
        let page = shop();
        let source = |question, answer| page.source(question, answer, &[]).map(|line| line.text.as_str());
        assert_eq!(
            source(
                "how long does express delivery take?",
                "Express delivery takes 1 working day."
            ),
            Some("Express | 1 working day | €12")
        );
        assert_eq!(
            source("how much is the standard delivery?", "It costs €4.90."),
            Some("Standard | 3 to 5 working days | €4.90")
        );
        assert_eq!(
            source("can I return it?", "Yes, returns are free for 30 days."),
            Some("Returns are free for 30 days.")
        );
        assert_eq!(source("is there parking?", "I do not know."), None);
        // "Yes" is nowhere, but the reader knows where it says so.
        let named = page.source("is it quick?", "Yes.", &[2]).unwrap();
        assert!(named.text.starts_with("Express"));
    }
}
