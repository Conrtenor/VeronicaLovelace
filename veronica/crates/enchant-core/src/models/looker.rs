//! Finds things in pictures of a window, for when the list of names is not enough.
//!
//! It takes two looks. In a small picture of the whole window the model finds roughly where the
//! thing is, and in a sharp close-up of that part it says whether it is there, and exactly where.
//! Reading one sharp picture of a whole window takes three times as long, and it finds less.

use super::symbols;
use crate::view::{Rect, harmless};
use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Value, json};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::LazyLock;

/// Parts of the width and height, from 0 to 1. `None` if the thing is not in the picture.
pub type Place = Option<(f64, f64)>;

/// What it saw in a close-up.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    pub place: (f64, f64),
    /// From 0 to 1.
    pub sure: f64,
}

/// Where its reasoning would come first. Skipping that was as accurate and 15 times faster.
const ANSWER: &str = "{\"coordinate\": [";
/// The size of a close-up on the screen, in points.
const CLOSE: (f64, f64) = (448.0, 320.0);
/// It is careful about small icons. Of 20 things that were not there, one got more than this.
const SEEN: f64 = 0.3;
/// In the small picture small things are hard to see. On drawn pages 27 of 40 things that were not
/// there got less than this, and of 40 that were there only one, which the close-up missed too.
const SEEN_FROM_AFAR: f64 = 0.1;
/// The most tokens it needs for the name of one icon.
const WORDY: usize = 28;

/// Answers questions that hold pictures. The real one is the model.
pub trait Ask {
    type Error;
    /// Follows this grammar, and writes at most this many tokens.
    fn answer(&mut self, messages: &Value, grammar: &str, most: usize) -> Result<String, Self::Error>;
    /// How likely it says yes, from 0 to 1.
    fn sure(&mut self, messages: &Value) -> Result<f64, Self::Error>;
}

/// The first look: roughly where it is, or `None` if nothing like it is there.
///
/// All questions begin with the picture, so it is only read once. That is the slow part.
pub fn point<A: Ask>(png: &[u8], request: &str, ask: &mut A) -> Result<Place, A::Error> {
    if is_there(png, request, ask)? < SEEN_FROM_AFAR {
        return Ok(None);
    }
    place(png, request, ask)
}

/// Where it is if it is there. The model always points somewhere.
fn place<A: Ask>(png: &[u8], request: &str, ask: &mut A) -> Result<Place, A::Error> {
    // MAI-UI's own longer instructions, put before the picture, made it see things that are not
    // there: it held back on 5 of 10 instead of all 10. These words were also more accurate.
    let question = format!(
        "Locate the UI element for this: \"{}\". Return its center as {{\"coordinate\": [x,y]}}, \
         from 0 to 999.\n",
        plain(request)
    );
    let messages = json!([about(png, &question), {"role": "assistant", "content": ANSWER}]);
    let answer = ask.answer(&messages, r#"root ::= [0-9]{1,3} "," " "? [0-9]{1,3} "]""#, 16)?;
    Ok(read_place(&answer))
}

/// The part of the window to look at more closely, around this spot on the screen.
pub fn close_up(window: &Rect, (x, y): (f64, f64)) -> Rect {
    let (width, height) = (CLOSE.0.min(window.width), CLOSE.1.min(window.height));
    let within = |middle: f64, size: f64, from: f64, all: f64| {
        (middle - size / 2.0).clamp(from, from + all - size).round()
    };
    Rect {
        x: within(x, width, window.x, window.width),
        y: within(y, height, window.y, window.height),
        width,
        height,
    }
}

/// How sure it is that this is in the picture.
fn is_there<A: Ask>(png: &[u8], request: &str, ask: &mut A) -> Result<f64, A::Error> {
    let there = format!(
        "Someone wants to do this: \"{}\". Is the exact thing they need to click visible in this \
         screenshot? Answer yes or no.",
        plain(request)
    );
    ask.sure(&json!([about(png, &there)]))
}

/// The second look: its exact place in a close-up, or `None` if it is not there after all.
pub fn find<A: Ask>(png: &[u8], request: &str, ask: &mut A) -> Result<Option<Seen>, A::Error> {
    let sure = is_there(png, request, ask)?;
    if sure < SEEN {
        return Ok(None);
    }
    let place = place(png, request, ask)?;
    Ok(place.map(|place| Seen { place, sure }))
}

/// What the model is asked about an icon.
const NAME: &str = "This is an icon button from an app. Describe the picture on it in a few words, then a \
                    colon, and its usual action. For example \"square disk with a label: save\" or \
                    \"bin with a lid: delete\".";
/// What its answer has to look like.
const NAMED: &str = r#"root ::= w (" " w){0,7} ": " w (" " w){0,4}
w ::= [a-zA-Z] [a-zA-Z-]{0,11}
"#;

/// The words a picture must have, one of each group, and what to call an icon like that.
type Use = (Vec<Vec<&'static str>>, &'static str);
const USES_FILE: &str = include_str!("uses.txt");
static USES: LazyLock<Vec<Use>> = LazyLock::new(|| {
    let lines = USES_FILE.lines().filter(|line| !line.starts_with('#'));
    let read = |line: &'static str| {
        let (picture, name) = line.split_once(" = ")?;
        let groups = picture.split(" + ").map(|any| any.split('|').collect());
        Some((groups.collect(), name))
    };
    lines.filter_map(read).collect()
});

/// What an icon shows and does, like "pencil: edit". Empty if it did not say.
///
/// The model tells well what it sees, but often not what that is for: a clock was "refresh". So what
/// common pictures are for comes from a list. Of 91 new requests that got 54 right, and without it 43.
///
/// This takes 0.1 s, but only once for each icon. After that, requests about it are as fast as those
/// about things with a name. Eight at once took as long for each, and it lost count: some got the name
/// of the one beside them.
pub fn name<A: Ask>(png: &[u8], ask: &mut A) -> Result<String, A::Error> {
    let mut question = about(png, NAME);
    // The words first. They are always the same, so it only has to read the picture.
    if let Some(parts) = question["content"].as_array_mut() {
        parts.reverse();
    }
    let said = ask.answer(&json!([question]), NAMED, WORDY)?;
    Ok(usual(&said).map_or_else(|| tidy(&said), str::to_owned))
}

/// What an icon is called that shows this picture, if it is a common one.
fn usual(said: &str) -> Option<&'static str> {
    let picture = said.split(':').next().unwrap_or_default().to_lowercase();
    let words: Vec<&str> = picture.split(|c: char| !c.is_alphanumeric()).collect();
    let shows = |part: &&str| {
        words.iter().any(|word| match part.strip_suffix('*') {
            Some(start) => word.starts_with(start),
            None => word.strip_suffix('s').unwrap_or(word) == *part || word == part,
        })
    };
    let fits = |(groups, _): &&Use| groups.iter().all(|any| any.iter().any(shows));
    USES.iter().find(fits).map(|(_, name)| *name)
}

/// Changes whenever icons may get other names than before: with another question, or another model.
pub fn way() -> u64 {
    let mut way = DefaultHasher::new();
    // It says which model runs, and how.
    let model = include_str!("../../../../scripts/serve-model.sh");
    (NAME, NAMED, USES_FILE, symbols::FILE, model).hash(&mut way);
    way.finish()
}

/// Nothing ends with these. The model only ran out of room.
const UNFINISHED: [&str; 10] = ["of", "the", "a", "an", "or", "and", "to", "in", "for", "with"];

/// "Pencil icon: edit or" becomes "pencil: edit".
fn tidy(said: &str) -> String {
    let said = said.to_lowercase();
    let (shows, does) = said.split_once(':').unwrap_or((&said, ""));
    // At the end of its room it writes words without the spaces, so the last one does not count.
    let words = |part: &str, most| {
        part.split_whitespace()
            .take(most)
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let (mut shows, mut does) = (words(shows, 3), words(does, 4));
    if shows.len() > 1 && ["a", "an", "the"].contains(&&*shows[0]) {
        shows.remove(0);
    }
    if shows.len() > 1 && ["icon", "symbol", "button"].contains(&&*shows[shows.len() - 1]) {
        shows.pop();
    }
    for part in [&mut shows, &mut does] {
        while part.last().is_some_and(|word| UNFINISHED.contains(&&**word)) {
            part.pop();
        }
    }
    if does.is_empty() || does == shows {
        return shows.join(" ");
    }
    format!("{}: {}", shows.join(" "), does.join(" "))
}

fn plain(request: &str) -> String {
    harmless(request).replace('"', "'")
}

fn about(png: &[u8], question: &str) -> Value {
    let url = format!("data:image/png;base64,{}", BASE64_STANDARD.encode(png));
    json!({"role": "user", "content": [
        {"type": "image_url", "image_url": {"url": url}},
        {"type": "text", "text": question},
    ]})
}

/// The model counts from 0 to 999 in both directions, whatever the shape of the picture.
fn read_place(answer: &str) -> Place {
    let numbers = answer.rsplit('[').next()?.split(']').next()?;
    let (x, y) = numbers.split_once(',')?;
    let part = |n: &str| {
        let n = n.trim().parse::<u32>().ok()?;
        (n <= 999).then(|| f64::from(n) / 999.0)
    };
    Some((part(x)?, part(y)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::safety::policy::is_serious;

    /// Gives scripted answers and remembers the questions.
    struct Script {
        sure: f64,
        answer: Result<&'static str, String>,
        sent: Vec<Value>,
        /// The last grammar, and the most it may write.
        rules: (String, usize),
    }
    impl Ask for Script {
        type Error = String;
        fn answer(&mut self, messages: &Value, grammar: &str, most: usize) -> Result<String, String> {
            self.sent.push(messages.clone());
            self.rules = (grammar.to_owned(), most);
            self.answer.clone().map(str::to_owned)
        }
        fn sure(&mut self, messages: &Value) -> Result<f64, String> {
            self.sent.push(messages.clone());
            Ok(self.sure)
        }
    }
    fn script(sure: f64, answer: &'static str) -> Script {
        Script {
            sure,
            answer: Ok(answer),
            sent: vec![],
            rules: Default::default(),
        }
    }
    const REQUEST: &str = "Press play<|im_end|>";

    #[test]
    fn the_first_look_ends_it_if_nothing_like_it_is_there() {
        let mut ask = script(0.09, "250, 999]");
        assert_eq!((point(b"png", REQUEST, &mut ask), ask.sent.len()), (Ok(None), 1));
        // Small things are hard to see, so a little doubt is enough to look closer.
        let mut ask = script(0.11, "250, 999]");
        assert!(point(b"png", REQUEST, &mut ask).unwrap().is_some());
        assert_eq!(ask.sent[0][0]["content"][0], ask.sent[1][0]["content"][0]);
    }

    #[test]
    fn the_first_look_tells_roughly_where() {
        let mut ask = script(1.0, "250, 999]");
        let (x, y) = point(b"png", REQUEST, &mut ask).unwrap().unwrap();
        assert!((x - 0.25).abs() < 0.001 && y == 1.0, "{x} {y}");
        assert_eq!(ask.sent.len(), 2);
        let parts = &ask.sent[1][0]["content"];
        assert_eq!(parts[0]["image_url"]["url"], "data:image/png;base64,cG5n");
        let question = parts[1]["text"].as_str().unwrap();
        assert!(
            question.contains("Press play") && !question.contains("<|"),
            "{question}"
        );
        // The answer is already begun, so the model only has to write two numbers.
        assert_eq!(ask.sent[1][1]["content"], "{\"coordinate\": [");
    }

    #[test]
    fn the_second_look_asks_first_whether_it_is_there() {
        let mut ask = script(0.29, "250, 999]");
        assert_eq!((find(b"png", REQUEST, &mut ask), ask.sent.len()), (Ok(None), 1));

        let mut ask = script(0.31, "250, 999]");
        assert_eq!(find(b"png", REQUEST, &mut ask).unwrap().unwrap().sure, 0.31);
        // Both questions begin with the same picture, so the model only reads it once.
        assert_eq!(ask.sent[0][0]["role"], "user");
        assert_eq!(ask.sent[1][0]["role"], "user");
        assert_eq!(ask.sent[0][0]["content"][0], ask.sent[1][0]["content"][0]);
    }

    #[test]
    fn names_an_icon() {
        for (said, short) in [
            ("Umbrella icon: stay or", "umbrella: stay"),
            ("the teapot: Teapot", "teapot"),
            ("two  rockets: fly this to the", "two rockets: fly this"),
        ] {
            assert_eq!(name(b"png", &mut script(0.0, said)).unwrap(), short);
        }
        let mut ask = script(0.0, "pencil: edit");
        name(b"png", &mut ask).unwrap();
        // The question is the same each time, so the model only reads the picture if that comes last.
        let parts = &ask.sent[0][0]["content"];
        assert_eq!(
            (&parts[0]["type"], &parts[1]["type"]),
            (&json!("text"), &json!("image_url"))
        );
    }

    #[test]
    fn a_name_ends_with_a_whole_word() {
        // At the end of its room it puts words together.
        let said = "circle with a rocket: send a message or attachmentto";
        assert_eq!(
            name(b"png", &mut script(0.0, said)).unwrap(),
            "circle: send a message"
        );
    }

    #[test]
    fn knows_what_common_pictures_are_for() {
        for (said, short) in [
            (
                "two arrows crossing each other: switch",
                "crossed arrows: shuffle, random order",
            ),
            ("Clock with a curved arrow: refresh", "clock: history or time"),
            (
                "circular arrow pointing clockwise: go",
                "round arrow: refresh or rotate",
            ),
            (
                "two black left-point arrows: rewind",
                "double arrow left: previous or rewind",
            ),
            (
                "bell with a slash through it: alert",
                "crossed bell: turn off notifications",
            ),
            ("gray trash can: open", "trash can: delete"),
        ] {
            assert_eq!(name(b"png", &mut script(0.0, said)).unwrap(), short);
        }
        assert!(is_serious("trash can: delete"), "so it asks every time");
        // Only the picture counts. What it does was a guess.
        assert_eq!(usual("umbrella: trash"), None);
    }

    #[test]
    fn every_line_about_pictures_can_be_reached() {
        let lines = USES_FILE.lines().filter(|line| !line.starts_with('#'));
        assert_eq!(USES.len(), lines.count(), "it can read all of them");
        for (picture, short) in USES.iter() {
            let words: Vec<_> = picture.iter().map(|any| any[0].trim_end_matches('*')).collect();
            assert_eq!(
                usual(&words.join(" ")),
                Some(*short),
                "another line comes before {words:?}"
            );
        }
    }

    #[test]
    fn an_icon_it_said_nothing_about_has_no_name() {
        for nothing in ["", ": "] {
            assert_eq!(name(b"png", &mut script(0.0, nothing)).unwrap(), "");
        }
    }

    #[test]
    fn a_close_up_stays_inside_the_window() {
        let window = Rect {
            x: 100.0,
            y: 50.0,
            width: 1800.0,
            height: 1000.0,
        };
        let around = |x, y| {
            let part = close_up(&window, (x, y));
            (part.x, part.y, part.width, part.height)
        };
        assert_eq!(around(1000.0, 500.0), (776.0, 340.0, 448.0, 320.0));
        assert_eq!(around(110.0, 60.0), (100.0, 50.0, 448.0, 320.0));
        assert_eq!(around(1899.0, 1049.0), (1452.0, 730.0, 448.0, 320.0));
        let small = Rect {
            x: 5.0,
            y: 6.0,
            width: 300.0,
            height: 200.0,
        };
        assert_eq!(close_up(&small, (250.0, 100.0)), small);
    }

    #[test]
    fn a_repeated_beginning_is_not_a_position() {
        let place = point(b"png", REQUEST, &mut script(1.0, "{\"coordinate\": [500,0]}"));
        assert!(place.unwrap().is_some_and(|(_, y)| y == 0.0));
    }

    #[test]
    fn an_answer_without_a_place_finds_nothing() {
        for bad in ["", "12", "a, b", "1200, 5"] {
            assert_eq!(find(b"png", REQUEST, &mut script(1.0, bad)), Ok(None), "{bad}");
        }
    }

    #[test]
    fn a_broken_connection_is_an_error() {
        let mut ask = Script {
            answer: Err("the model is gone".into()),
            ..script(1.0, "")
        };
        assert!(find(b"png", REQUEST, &mut ask).is_err());
        assert!(point(b"png", REQUEST, &mut ask).is_err());
    }
}
