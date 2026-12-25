//! Tells questions from things to do. A question goes to the one who reads, and everything else to the one
//! with hands. This needs no model, so it costs no time.
//!
//! If there is any doubt it is something to do. The worker can open what has the answer, but the reader cannot
//! press a button.

use super::splitter::asks_for_text;

#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Do(String),
    Ask(String),
}

const ASKING: &[&str] = &[
    "what", "what's", "whats", "who", "who's", "whos", "whose", "which", "why", "how", "how's",
];
/// These also begin things like "where it says name, write Sam". Then no verb comes next.
const PLACES: &[&str] = &["when", "where"];
const VERBS: &[&str] = &[
    "am", "are", "can", "could", "did", "do", "does", "had", "has", "have", "is", "may", "might", "must",
    "shall", "should", "was", "were", "will", "would",
];
/// Nothing to do begins with these.
const ONLY_ASKING: &[&str] = &["am", "are", "did", "does", "has", "is", "was", "were"];
const PEOPLE: &[&str] = &["i", "we", "they", "he", "she", "people"];
const THINGS: &[&str] = &[
    "it",
    "the",
    "there",
    "this",
    "that",
    "these",
    "those",
    "my",
    "our",
    "his",
    "her",
    "their",
    "anyone",
    "anybody",
    "someone",
    "everyone",
    "everything",
    "a",
    "an",
    "all",
    "any",
    "one",
];
/// "Can you" is only polite. What comes after it says what to do.
const POLITE: &[&str] = &["can", "could", "will", "would"];
const LEADS_IN: &[&str] = &[
    "until", "till", "since", "from", "by", "at", "in", "to", "for", "with", "about",
];
const BEFORE: &[&str] = &[
    "please", "hey", "hi", "ok", "okay", "so", "and", "then", "veronica", "well", "now", "also",
];
/// What someone says who only wants to know something.
const WANTS_TO_KNOW: &[&str] = &[
    "do you know",
    "can you tell me",
    "could you tell me",
    "would you tell me",
    "i want to know",
    "i wonder",
    "i would like to know",
    "i'd like to know",
    "find out",
    "let me know",
];
const RETELL: &[&str] = &["summarise", "summarize", "explain", "sum up", "give me a summary"];
/// Something will happen, and only then someone wants to hear about it.
const LATER: &[&str] = &[
    "there",
    "something",
    "someone",
    "somebody",
    "anything",
    "anyone",
    "a",
    "an",
    "new",
    "i",
];

/// What of this is to do, and what is a question about what is there then.
pub fn sort(request: &str) -> Vec<Part> {
    let request = request.trim();
    if is_question(request) {
        return vec![Part::Ask(request.into())];
    }
    if let Some((first, question)) = question_after(request) {
        return vec![Part::Do(first.into()), Part::Ask(question.into())];
    }
    vec![Part::Do(request.into())]
}

/// "Open the help page and tell me how long it takes", or the same as two sentences.
fn question_after(request: &str) -> Option<(&str, &str)> {
    let lower = request.to_ascii_lowercase();
    let ends = |text: &str| text.trim_end_matches([' ', ',', '.', ';', '!']).len();
    for join in [" and tell me ", ", tell me ", " then tell me ", ". tell me "] {
        if let Some(at) = lower.rfind(join) {
            let question = &request[at + join.len() - "tell me ".len()..];
            let first = &request[..at];
            let first = first
                .strip_suffix(" and")
                .or(first.strip_suffix(","))
                .unwrap_or(first);
            if is_question(question) {
                return Some((&first[..ends(first)], question));
            }
        }
    }
    if asks_for_text(request) {
        return None; // The question may be what to write.
    }
    let (at, _) = request
        .match_indices(['.', '!', ';'])
        .rfind(|(i, _)| request[i + 1..].starts_with(' '))?;
    let question = request[at + 1..].trim();
    (is_question(question) && at > 0).then(|| (&request[..at], question))
}

fn is_question(text: &str) -> bool {
    let lower = text.trim().to_lowercase().replace('’', "'");
    // "Which books are due? Open that mail" is about the mail.
    if let Some((_, last)) = lower.trim_end_matches(['?', ' ']).rsplit_once(['?', '.', '!'])
        && last.starts_with(' ')
        && !asks(last)
    {
        return false;
    }
    asks(&lower)
}

fn asks(lower: &str) -> bool {
    let ends_asking = lower.trim_end().ends_with('?');
    let mut words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|word| !word.is_empty())
        .collect();
    while words.first().is_some_and(|word| BEFORE.contains(word)) {
        words.remove(0);
    }
    // "Until when", "at what time".
    if words.len() > 2 && LEADS_IN.contains(&words[0]) && (ASKING.contains(&words[1]) || words[1] == "when") {
        return true;
    }
    let words = words.as_slice();
    let after = |start: &str| rest_after(words, start);
    if RETELL.iter().any(|verb| after(verb).is_some()) {
        return true;
    }
    if let Some(rest) = WANTS_TO_KNOW.iter().find_map(|start| after(start)) {
        return tells_of(rest);
    }
    if let Some(rest) = after("tell me") {
        return tells_of(rest) || matches!(rest, ["about" | "the" | "my" | "its" | "their", _, ..]);
    }
    if let Some(rest) = after("show me") {
        return matches!(
            rest,
            ["how", "long" | "much" | "many" | "far" | "old" | "often", ..]
        );
    }
    // "What is on today, and open it" has something to do in it.
    if joined_verb(words) {
        return false;
    }
    let (Some(first), next) = (words.first(), words.get(1)) else {
        return false;
    };
    let next = next.copied().unwrap_or_default();
    match *first {
        "how" | "what" if next == "about" || next == "if" => false,
        first if ASKING.contains(&first) => true,
        "when's" | "where's" => true,
        first if PLACES.contains(&first) => ends_asking || VERBS.contains(&next),
        first if POLITE.contains(&first) && next == "you" => false,
        first if ONLY_ASKING.contains(&first) => words.len() > 1,
        "do" | "have" | "had" => PEOPLE.contains(&next) || (next == "you" && ends_asking),
        first if VERBS.contains(&first) => PEOPLE.contains(&next) || THINGS.contains(&next) || ends_asking,
        // Whoever begins with themselves says what they need, and is only polite in the end.
        "i" | "we" | "i'm" | "i've" | "my" | "let" | "let's" => false,
        first => ends_asking && !DOING.contains(&first),
    }
}

fn rest_after<'a, 'b>(words: &'a [&'b str], start: &str) -> Option<&'a [&'b str]> {
    let same = start.split(' ').zip(words).filter(|(a, b)| a == *b).count();
    (same == start.split(' ').count()).then(|| &words[same..])
}

/// "How long it takes", "if they are open", but not "when something new comes".
fn tells_of(rest: &[&str]) -> bool {
    match rest {
        ["when", next, _, ..] => !LATER.contains(next),
        [first, _, ..] => ASKING.contains(first) || ["where", "if", "whether"].contains(first),
        _ => false,
    }
}

fn joined_verb(words: &[&str]) -> bool {
    let joins = |pair: &[&str]| ["and", "then"].contains(&pair[0]) && DOING.contains(&pair[1]);
    words.windows(2).any(joins)
}

/// Verbs that begin something to do.
const DOING: &[&str] = &[
    "add", "archive", "book", "buy", "call", "cancel", "change", "check", "choose", "clear", "click",
    "close", "copy", "delete", "download", "enter", "go", "hide", "hit", "launch", "make", "mark", "move",
    "mute", "open", "order", "pause", "pick", "play", "press", "print", "put", "read", "remove", "rename",
    "reply", "save", "scroll", "search", "select", "send", "set", "share", "show", "start", "stop", "switch",
    "take", "tick", "turn", "type", "uncheck", "untick", "write",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn questions_go_to_the_reader() {
        for question in [
            "how long does delivery take?",
            "How long does delivery take",
            "who has not answered yet?",
            "what's the cheapest one",
            "when are you open?",
            "when does it start",
            "where are the boxes",
            "is there a lift?",
            "until when are they open on Wednesday",
            "at what time does it start",
            "are they open on Tuesday",
            "does the Pico work with a dimmer",
            "did I use more than last year",
            "can I bring my dog",
            "could the dog come too?",
            "do they do x-rays?",
            "do we need cash",
            "will it rain tomorrow",
            "do you know who wrote this",
            "can you tell me how much it costs?",
            "tell me how long it takes",
            "tell me when it closes",
            "tell me the price",
            "please tell me if they are open",
            "so, what does it cost?",
            "I want to know whether dogs are allowed",
            "show me how much it costs",
            "the total?",
            "wifi password?",
            "summarise this page",
            "explain this",
            "What are the opening hours and where is it?",
            "It is late. Is the shop still open?",
        ] {
            assert_eq!(sort(question), [Part::Ask(question.into())], "{question}");
        }
    }

    #[test]
    fn everything_else_goes_to_the_worker() {
        for command in [
            "open the help page",
            "can you turn on dark mode?",
            "could you open the first one",
            "would you close this please?",
            "do it again",
            "do the second one",
            "do this for all of them",
            "do not disturb me",
            "have it delivered on Friday",
            "tell the kitchen no onions please",
            "tell Ben yes",
            "tell me when there are new ones",
            "tell me when something new comes",
            "tell me more",
            "I have a toothache, can I come tomorrow?",
            "Which books do I have to bring back? Open that mail",
            "what is the cheapest train and book it",
            "where it says name write Sam",
            "when the film is over turn off the light",
            "how about the green one",
            "what about size 42?",
            "show me the packing list",
            "show me what is new",
            "write how are you? in the message",
            "Search for what is love",
            "type who is there?",
            "open it?",
            "any colour is fine",
            "we are six",
            "one more salad",
            "",
        ] {
            assert_eq!(sort(command), [Part::Do(command.into())], "{command}");
        }
    }

    #[test]
    fn a_question_can_come_after_something_to_do() {
        let both = |first: &str, question: &str| vec![Part::Do(first.into()), Part::Ask(question.into())];
        assert_eq!(
            sort("Open the help page and tell me how long delivery takes"),
            both("Open the help page", "tell me how long delivery takes")
        );
        assert_eq!(
            sort("go to opening hours, then tell me if they are open on Sunday"),
            both("go to opening hours", "tell me if they are open on Sunday")
        );
        assert_eq!(
            sort("Open the bill. How much do I have to pay?"),
            both("Open the bill", "How much do I have to pay?")
        );
        let write = "Write to Ben: I am late. When does it start?";
        assert_eq!(sort(write), [Part::Do(write.into())], "that is what to write");
    }
}
