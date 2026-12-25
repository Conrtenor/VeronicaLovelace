//! Messages to people: who gets what, and where all of that is on the screen. None of this asks a model. A message
//! that reached the wrong person cannot be taken back, so what is not clear is not done.

use super::splitter::is_thing_to_click;
use super::{fold, matcher, sites, spots, typos};
use crate::view::{Item, View};

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    /// To whom, and what. Without quotes a name of several words can be read in several ways. An empty text only
    /// opens the chat.
    pub ways: Vec<(String, String)>,
    /// The app or the website, if you said that.
    pub place: Option<String>,
    /// Otherwise it may be something else, like "message Broken lamp" for a form.
    pub is_certain: bool,
    /// "Write hi to Kerem" is only a message where the chats are. In a letter it is something to type.
    pub is_vague: bool,
}

const TEXTING: &[&str] = &["dm", "message", "msg", "text"];
const POLITE: &[&str] = &[
    "can", "could", "hey", "ok", "please", "veronica", "will", "would", "you",
];
/// What stands between the name and the text.
const FILL: &[&str] = &[
    "a", "and", "dm", "message", "say", "saying", "says", "text", "that", "the", "with",
];
const NOUNS: &[&str] = &["dm", "message", "text"];
/// Whoever the open chat is with.
const PRONOUNS: &[&str] = &["her", "him", "them"];
const VERBS: &[&str] = &["answer", "message", "reply", "send", "tell", "text", "write"];
/// No name begins with these.
const NOT_PEOPLE: &[&str] = &[
    "a",
    "all",
    "an",
    "as",
    "at",
    "bigger",
    "bold",
    "box",
    "color",
    "colour",
    "everybody",
    "everyone",
    "field",
    "font",
    "for",
    "if",
    "in",
    "into",
    "it",
    "larger",
    "me",
    "name",
    "on",
    "size",
    "smaller",
    "style",
    "subject",
    "that",
    "the",
    "this",
    "title",
    "to",
    "us",
    "when",
];

/// Apps for messages that are no websites, or not only.
const APPS: &[&str] = &[
    "imessage", "messages", "signal", "skype", "slack", "teams", "viber",
];

fn is_place(name: &str) -> bool {
    APPS.contains(&name.to_lowercase().as_str()) || sites::chats(name).is_some()
}

/// The name for whoever the open chat is with: "text him hey".
pub const OPEN_CHAT: &str = "";

/// "Send it": is that about what is written already?
pub fn is_to_send(request: &str) -> bool {
    const WHAT: &[&str] = &[
        "already", "button", "dm", "draft", "her", "him", "i", "is", "it", "message", "msg", "my", "now",
        "off", "please", "reply", "teh", "text", "that", "the", "them", "there", "this", "to", "typed",
        "what", "written", "wrote", "you",
    ];
    const FIRST: &[&str] = &["and", "just", "now", "so", "then", "yes"];
    if request.contains(['"', '“', '”', '„']) {
        return false;
    }
    let words: Vec<String> = request.split_whitespace().map(bare).collect();
    let is_first = |word: &&String| [POLITE, FIRST].concat().contains(&word.as_str());
    let words = &words[words.iter().take_while(is_first).count()..];
    let words = match words {
        [press, the, rest @ ..]
            if ["click", "hit", "press", "tap"].contains(&press.as_str()) && the == "the" =>
        {
            rest
        }
        [press, rest @ ..] if ["click", "hit", "press", "tap"].contains(&press.as_str()) => rest,
        words => words,
    };
    let is_known = |word: &String| {
        WHAT.contains(&word.as_str()) || typos::slips(word, "message").is_some() && word != "messages"
    };
    matches!(words, [verb, what @ ..] if verb_of(verb) == "send" && what.iter().all(is_known))
}

/// "Write hi": what to write, if it does not say where.
pub fn to_write(request: &str) -> Option<String> {
    const PLACES: &[&str] = &["as", "at", "for", "in", "into", "on", "to", "under"];
    const THINGS: &[&str] = &["a", "an", "down", "it", "my", "something", "that", "the", "this"];
    let plain = request.replace(['“', '”', '„'], "\"");
    let parts: Vec<&str> = plain.split('"').collect();
    let mut said: Vec<&str> = parts[0].split_whitespace().collect();
    let skip = said.iter().take_while(|word| is_one(word, POLITE)).count();
    said.drain(..skip);
    let (verb, rest) = said.split_first()?;
    if verb_of(&bare(verb)) != "write" || verb.ends_with(':') {
        return None;
    }
    let text = match parts[1..] {
        [text, after] if after.trim().is_empty() => {
            let is_lead = |word: &&str| is_one(word, &["down", "here", "in"]);
            rest.iter().all(is_lead).then(|| text.trim().to_owned())?
        }
        [] => {
            let has_place = rest.iter().any(|word| is_one(word, PLACES));
            let is_thing = rest.first().is_some_and(|word| is_one(word, THINGS));
            (!has_place && !is_thing).then(|| rest.join(" "))?
        }
        _ => return None,
    };
    (!text.is_empty()).then_some(text)
}

/// "Mesage" and "txt" are meant as "message" and "text". But "test", "sent" and "replay" are words of their own.
fn verb_of(said: &str) -> &str {
    let letters = |word: &str| {
        let mut letters: Vec<char> = word.chars().collect();
        letters.sort_unstable();
        letters
    };
    let is_meant = |verb: &&&str| {
        let is_swapped = letters(said) == letters(verb);
        let is_missing = said.len() + 1 == verb.len();
        let is_long = verb.len() > 5 && said.strip_suffix('s') != Some(verb);
        typos::slips(said, verb) == Some(1) && (is_swapped || is_missing || is_long)
    };
    if VERBS.contains(&said) {
        return said;
    }
    VERBS.iter().find(is_meant).copied().unwrap_or(said)
}

/// "Write hi and send it": what comes before that.
pub fn before_sending(request: &str) -> Option<&str> {
    let joins = [" and ", " then ", ", ", ". "];
    let last = joins
        .iter()
        .filter_map(|join| request.rfind(join).map(|at| (at, at + join.len())))
        .max()?;
    let first = request[..last.0].trim_end_matches([',', ' ']);
    let first = first.strip_suffix(" and").unwrap_or(first);
    (is_to_send(&request[last.1..]) && !first.is_empty()).then_some(first)
}

/// The names on the list, and above the open chat, that are almost this one.
pub fn nearly(view: &View, who: &str) -> Vec<String> {
    let who = fold(who);
    let field = message_field(view).map(|i| &view.items[i]);
    let above = field.map(|field| header(view, field)).unwrap_or_default();
    // With nothing more than a name it can be any button, like "Reels".
    let is_row = |item: &&Item| {
        let is_open = field.is_some_and(|field| in_column(item, field));
        is_person(item) && !item.around && !is_open && name_in(item).len() > who.len()
    };
    let rows = view.items.iter().filter(is_row);
    let slips = |item: &Item| {
        let name: Vec<String> = name_in(item).into_iter().take(who.len()).collect();
        let slips = who.iter().zip(&name).map(|(said, name)| typos::slips(said, name));
        let all = slips.sum::<Option<usize>>().filter(|_| name.len() == who.len())?;
        (all > 0).then(|| (all, name.join(" ")))
    };
    let mut found: Vec<(usize, String)> = rows.chain(above).filter_map(slips).collect();
    found.sort();
    found.dedup();
    let fewest = found.first().map(|(slips, _)| *slips);
    found.retain(|(slips, _)| Some(*slips) == fewest);
    found.into_iter().map(|(_, name)| name).collect()
}

/// The words of a row, without those for the picture.
fn name_in(item: &Item) -> Vec<String> {
    let words = fold(&without_picture(matcher::label(item)));
    let lead = words
        .iter()
        .take_while(|word| LEADS.contains(&word.as_str()))
        .count();
    words[lead..].to_vec()
}

fn is_person(item: &Item) -> bool {
    ["button", "link", "option", "tab", "text"].contains(&item.kind.as_str())
}

/// Text Ozan "hey" on Instagram.
pub fn parse(request: &str) -> Option<Message> {
    // A line break would already send the first part.
    let plain = request
        .replace(['“', '”', '„', '«', '»'], "\"")
        .replace(['\n', '\r'], " ");
    let parts: Vec<&str> = plain.split('"').collect();
    let (before, quoted, after) = match parts[..] {
        [all] => (all, None, ""),
        [before, quoted, after] => (before, Some(quoted.trim()), after),
        _ => return None,
    };
    let mut before: Vec<&str> = before.split_whitespace().collect();
    let skip = before.iter().take_while(|word| is_one(word, POLITE)).count();
    before.drain(..skip);
    let mut said = before.into_iter();
    // With a colon, "text: Dear Sam" is what a field should say.
    let verb = said.next().filter(|verb| !verb.ends_with(':'))?;
    let verb = bare(verb);
    let verb = verb_of(&verb);
    let rest: Vec<&str> = said.collect();
    match quoted {
        Some(text) => with_quotes(verb, rest, text, after),
        None => only_chat(verb, rest.clone())
            .or_else(|| without_quotes(verb, rest.clone()))
            .or_else(|| loosely(verb, rest)),
    }
}

fn with_quotes<'a>(verb: &str, mut who: Vec<&'a str>, text: &str, after: &'a str) -> Option<Message> {
    let mut after: Vec<&str> = after.split_whitespace().collect();
    let place = take_place(&mut after);
    let place = place.or_else(|| {
        without_fill(&mut who);
        take_place(&mut who)
    });
    without_fill(&mut who);
    let mut says_to = without_lead(&mut who);
    let is_answer = ["answer", "reply", "say", "send"].contains(&verb);
    if is_answer && who.is_empty() && after.is_empty() && !says_to && !text.is_empty() {
        return Some(vague(OPEN_CHAT.into(), text.into(), place));
    }
    if let Some((to, name)) = after.split_first() {
        if !to.eq_ignore_ascii_case("to") || !who.is_empty() {
            return None;
        }
        (who, says_to) = (name.to_vec(), true);
    }
    let is_message = match verb {
        "write" | "reply" => says_to,
        "send" | "tell" | "answer" => true,
        _ => TEXTING.contains(&verb),
    };
    let who = is_message.then(|| name_of(&who))??;
    (!text.is_empty()).then(|| Message {
        ways: vec![(who, text.into())],
        place,
        is_certain: true,
        is_vague: false,
    })
}

/// Is this surely something to tell someone, wherever it is said?
pub fn is_surely_one(request: &str) -> bool {
    parse(request).is_some_and(|message| !message.is_vague) || after(request).is_some()
}

/// "Open the chat with Ozan", "chat with Ozan" and "open Ozan's chat". It can go on with "and say hi".
fn only_chat(verb: &str, mut said: Vec<&str>) -> Option<Message> {
    const CHATS: &[&str] = &["chat", "conversation", "dm", "dms", "messages"];
    let writes = |two: &[&str]| is_one(two[0], &["and"]) && is_one(two[1], &["say", "send", "type", "write"]);
    let mut text = String::new();
    if let Some(at) = said.windows(2).position(writes) {
        text = said[at + 2..].join(" ");
        said.truncate(at);
    }
    let place = take_place(&mut said);
    let mut said = &said[..];
    match verb {
        "open" | "show" | "chat" => {}
        "go" if is_one(said.first()?, &["in", "into", "to"]) => said = &said[1..],
        _ => return None,
    }
    if verb != "chat" && is_one(said.first()?, &["my", "the"]) {
        said = &said[1..];
    }
    let who = match said {
        ["with", who @ ..] if verb == "chat" => name_alone(who)?,
        [what, "with", who @ ..] if is_one(what, CHATS) => name_alone(who)?,
        [who @ .., what] if is_one(what, CHATS) => {
            let name = name_alone(who)?;
            let owner = name.strip_suffix("'s").or(name.strip_suffix("’s"));
            match owner {
                Some(owner) => owner.to_owned(),
                None if one_of_many(&name) => return None,
                None => match who {
                    [who @ .., group] if !who.is_empty() && is_one(group, &["group"]) => who.join(" "),
                    _ => name,
                },
            }
        }
        _ => return None,
    };
    (!is_place(&who)).then(|| vague(who, text, place))
}

/// "Open the last chat" and "open a new chat" name nobody.
fn one_of_many(name: &str) -> bool {
    const TELLING: &[&str] = &[
        "active", "all", "any", "archived", "bottom", "chats", "current", "empty", "first", "group", "help",
        "last", "latest", "live", "my", "new", "newest", "next", "old", "oldest", "open", "other", "pinned",
        "previous", "recent", "second", "support", "team", "that", "third", "this", "top", "unread", "video",
        "voice",
    ];
    let first = name.split_whitespace().next().unwrap_or_default().to_lowercase();
    TELLING.contains(&first.as_str())
}

/// "Send Kerem a message", "write to Kerem", "write hi to Kerem" and "reply to Kerem with ok".
fn loosely(verb: &str, mut said: Vec<&str>) -> Option<Message> {
    let place = take_place(&mut said);
    if verb == "send" {
        let has_noun = said.iter().any(|word| is_one(word, NOUNS));
        without_fill(&mut said);
        without_lead(&mut said);
        return has_noun
            .then(|| name_alone(&said))?
            .map(|who| vague(who, String::new(), place));
    }
    if !["answer", "reply", "say", "write"].contains(&verb) {
        return None;
    }
    if without_lead(&mut said) {
        let with = said.iter().position(|word| is_one(word, &["with"]));
        let (who, text) = said.split_at(with.unwrap_or(said.len()));
        let text = text.get(1..).unwrap_or_default().join(" ");
        return name_alone(who).map(|who| vague(who, text, place));
    }
    let Some(to) = said.iter().rposition(|word| is_one(word, &["to"])) else {
        // "Reply ok" and "say hi" are for the open chat.
        let skip = usize::from(said.first().is_some_and(|word| is_one(word, &["with"])));
        let text = said[skip..].join(" ");
        let is_text = ["reply", "say"].contains(&verb) && !["", "all"].contains(&bare(&text).as_str());
        return is_text.then(|| vague(OPEN_CHAT.into(), text, place));
    };
    let (text, who) = (said[..to].join(" "), &said[to + 1..]);
    let is_text = !["it", "that", "them", "this"].contains(&bare(&text).as_str());
    is_text
        .then(|| name_alone(who))?
        .map(|who| vague(who, text, place))
}

fn vague(who: String, text: String, place: Option<String>) -> Message {
    Message {
        ways: vec![(who, text)],
        is_certain: place.is_some(),
        place,
        is_vague: true,
    }
}

/// A name, and nothing that has to be done after it.
fn name_alone(said: &[&str]) -> Option<String> {
    let goes_on = said
        .iter()
        .any(|word| is_one(word, &["and", "then"]) || word.ends_with(','));
    name_of(said).filter(|name| !goes_on && (name == OPEN_CHAT || !is_thing_to_click(name)))
}

fn without_quotes(verb: &str, mut said: Vec<&str>) -> Option<Message> {
    let place = take_place(&mut said);
    let is_texting = TEXTING.contains(&verb);
    // Where the text begins: after "saying", "that", "and say" or a colon.
    let begins = |i: &usize| {
        let next = || said.get(i + 1).is_some_and(|next| is_one(next, &["say", "says"]));
        is_one(said[*i], &["saying", "that"])
            || is_one(said[*i], &["and"]) && next()
            || said[*i].ends_with(':')
    };
    let Some(at) = (0..said.len()).find(begins) else {
        // Then the name can be one word or more, and maybe there is no text at all.
        let is_short = is_texting && said.len() <= 3;
        let whole = name_alone(&said)
            .filter(|_| is_short)
            .map(|who| (who, String::new()));
        let longest = 3.min(said.len().checked_sub(1)?);
        let way = |n: usize| Some((name_of(&said[..n])?, said[n..].join(" ")));
        let shorter = (1..=longest).rev().filter_map(way);
        let mut ways: Vec<(String, String)> = whole.into_iter().chain(shorter).collect();
        ways.dedup();
        let is_one = (is_texting || verb == "tell") && !ways.is_empty();
        return is_one.then_some(Message {
            is_vague: ways.iter().all(|(_, text)| text.is_empty()),
            is_certain: place.is_some(),
            place,
            ways,
        });
    };
    let has_name_in_it = said[at].ends_with(':');
    let mut who = said[..at + usize::from(has_name_in_it)].to_vec();
    let has_noun = who.iter().any(|word| is_one(word, NOUNS));
    without_fill(&mut who);
    let says_to = without_lead(&mut who);
    let is_message = match verb {
        "write" | "reply" => says_to,
        "send" => has_noun,
        "tell" => true,
        _ => is_texting,
    };
    let who = is_message.then(|| name_of(&who))??;
    let text = &said[at + 1..];
    let skip = text
        .iter()
        .take_while(|word| is_one(word, &["say", "says"]))
        .count();
    let text = text[skip..].join(" ");
    (!text.is_empty()).then(|| Message {
        ways: vec![(who, text)],
        place,
        is_certain: true,
        is_vague: false,
    })
}

/// The same message on this app or website. `None` if there are no messages, or if it says another place.
pub fn on(request: &str, place: &str) -> Option<String> {
    let is_open = parse(request).is_some_and(|message| message.place.is_none());
    (is_open && is_place(place)).then(|| format!("{request} on {place}"))
}

/// "Open Instagram and text Ozan "hey"" is something to do, and a message.
pub fn after(request: &str) -> Option<(&str, &str)> {
    let quote = request.find(['"', '“', '„', '«']).unwrap_or(request.len());
    let mut joins: Vec<(usize, usize)> = [" and ", " then ", ", ", ". "]
        .iter()
        .flat_map(|join| {
            request
                .match_indices(join)
                .map(|(at, join)| (at, at + join.len()))
        })
        .filter(|(at, _)| *at < quote)
        .collect();
    joins.sort_unstable();
    joins.into_iter().find_map(|(end, begin)| {
        let rest = request[begin..]
            .trim_start_matches("and ")
            .trim_start_matches("then ");
        let first = request[..end].trim_end_matches([',', ' ']);
        let is_message = parse(rest).is_some_and(|message| message.is_certain || opens_chats(first));
        is_message.then_some((first, rest))
    })
}

/// Is that "open Instagram" or "go to my messages"?
fn opens_chats(request: &str) -> bool {
    let mut said: Vec<&str> = request.split_whitespace().collect();
    take_place(&mut said);
    let what = match said[..] {
        [verb, ref what @ ..] if is_one(verb, &["launch", "open", "start", "visit"]) => what,
        [verb, "to", ref what @ ..] if is_one(verb, &["go", "switch"]) => what,
        _ => return false,
    };
    let what = match what {
        ["my" | "the", what @ ..] => what,
        what => what,
    };
    let what = what.join(" ");
    is_place(&what) || spots::named(&what) == Some("messages")
}

fn bare(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()
}

fn is_one(word: &str, of: &[&str]) -> bool {
    of.contains(&bare(word).as_str())
}

/// Takes "on Instagram" off the end.
fn take_place(said: &mut Vec<&str>) -> Option<String> {
    let on = said
        .iter()
        .rposition(|word| is_one(word, &["in", "on", "over", "using", "via", "with"]))?;
    let place = said[on + 1..].join(" ");
    let place = place.trim_end_matches(['.', ',', '!']);
    let place = if is_place(place) {
        place
    } else {
        sites::meant(place).filter(|name| is_place(name))?
    };
    let place = place.to_owned();
    said.truncate(on);
    Some(place)
}

fn without_fill(said: &mut Vec<&str>) {
    while said.pop_if(|word| is_one(word, FILL)).is_some() {}
}

/// Takes "a message to" off the beginning. Was there a "to"?
fn without_lead(said: &mut Vec<&str>) -> bool {
    let is_lead = |word: &&&str| is_one(word, NOUNS) || is_one(word, &["a", "the"]);
    let lead = said.iter().take_while(is_lead).count();
    let says_to = said.get(lead).is_some_and(|word| is_one(word, &["to"]));
    if says_to {
        said.drain(..=lead);
    }
    says_to
}

fn name_of(said: &[&str]) -> Option<String> {
    let first = said.first()?;
    if is_one(first, PRONOUNS) {
        return (said.len() == 1).then(|| OPEN_CHAT.to_owned());
    }
    let name = said.join(" ");
    let name = name.trim_matches([',', ':', ' ']);
    (said.len() < 5 && !is_one(first, NOT_PEOPLE) && !name.is_empty()).then(|| name.to_owned())
}

/// What may stand before the name in a row, mostly for the picture.
const LEADS: &[&str] = &[
    "avatar",
    "fotografi",
    "image",
    "of",
    "photo",
    "picture",
    "profil",
    "profile",
    "resmi",
    "unread",
    "user",
];

/// The label without the words for the picture, to show it to a person.
pub fn without_picture(label: &str) -> String {
    let is_lead = |word: &&str| {
        let parts = fold(word);
        !parts.is_empty() && parts.iter().all(|part| LEADS.contains(&part.as_str()))
    };
    let words: Vec<&str> = profile_of(label).split_whitespace().skip_while(is_lead).collect();
    words.join(" ")
}

/// The link above a chat on Instagram: "Open the profile page of burak_tanar".
fn profile_of(label: &str) -> &str {
    const LEAD: &str = "open the profile page of ";
    let label = label.trim();
    let has_lead = label
        .get(..LEAD.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(LEAD));
    if has_lead { &label[LEAD.len()..] } else { label }
}

/// How well this begins with that name, where 0 is the best.
fn begins_with(label: &str, who: &str) -> Option<u8> {
    if is_group_with(label, who) {
        return None;
    }
    let (label, who) = (fold(profile_of(label)), fold(who));
    let lead = label
        .iter()
        .take_while(|word| LEADS.contains(&word.as_str()))
        .count();
    let label = &label[lead..];
    let (last, first) = who.split_last()?;
    if label == who {
        return Some(0);
    }
    if label.starts_with(&who) {
        return Some(1);
    }
    let goes_on = |word: &String| last.chars().count() > 3 && word.starts_with(last.as_str());
    (label.starts_with(first) && label.get(first.len()).is_some_and(goes_on)).then_some(2)
}

/// "🎉 burak_e, lea.m" is a group. Instagram shows who is in it, by user name.
fn is_group_with(label: &str, who: &str) -> bool {
    let who = fold(who);
    let mut words = label.split_whitespace();
    let first = words.find(|word| fold(word).first().is_some_and(|word| Some(word) == who.first()));
    let Some(name) = first.and_then(|word| word.strip_suffix(',')) else {
        return false;
    };
    let is_part = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "_.".contains(c);
    name.chars().all(is_part) && !name.chars().all(|c| c.is_ascii_lowercase())
}

/// "Burak Tan buraktan7" is what websites show for a person with that user name.
fn has_user_name(label: &str, who: &str) -> bool {
    let (label, name) = (fold(&without_picture(label)), fold(who));
    let is_one_word = !name.is_empty() && !who.trim().contains(' ');
    is_one_word && label.len() <= name.len() + 4 && label.ends_with(&name)
}

/// Is this the whole name, and nothing more?
pub fn is_exactly(label: &str, who: &str) -> bool {
    begins_with(label, who) == Some(0)
}

/// Is this below or above the field, and not in the list beside it?
fn in_column(item: &Item, field: &Item) -> bool {
    let (x, _) = item.frame.middle();
    let (left, right) = (field.frame.x, field.frame.x + field.frame.width);
    (left - 80.0..right + 80.0).contains(&x)
}

/// Everything that may be this person in a list of chats. More than one if that is not clear, or if the same name
/// is there more than once.
pub fn people(view: &View, who: &str) -> Vec<usize> {
    let field = message_field(view).map(|i| &view.items[i]);
    // What was found for a user name has it at the end.
    let search = search_field(view).map(|i| matcher::value(&view.items[i]));
    let is_found = search.is_some_and(|text| fold(text) == fold(who));
    let fits = |i: usize| {
        let item = &view.items[i];
        // Beside the list is the open chat, and people write names in there.
        let is_open = field.is_some_and(|field| in_column(item, field));
        let label = matcher::label(item);
        let well = begins_with(label, who).or((is_found && has_user_name(label, who)).then_some(3))?;
        (is_person(item) && !item.around && !is_open).then_some((i, well))
    };
    let all: Vec<(usize, u8)> = (0..view.items.len()).filter_map(fits).collect();
    let best = all.iter().map(|(_, well)| *well).min();
    let is_best = |(i, well): &(usize, u8)| (Some(*well) == best).then_some(*i);
    let mut best: Vec<usize> = all.iter().filter_map(is_best).collect();
    let is_hit = |i: &usize| is_about_messages(matcher::label(&view.items[*i]));
    if !best.iter().all(is_hit) {
        best.retain(|i| !is_hit(i));
    }
    best
}

/// Above a chat on Instagram is a link that says this, and the name of the chat is only written inside it.
pub fn hides_name(label: &str) -> bool {
    label.to_lowercase().ends_with(" of the chat") || profile_of(label) != label.trim()
}

/// Is this a letter with a subject? There the text is not all that is sent.
pub fn is_letter(view: &View) -> bool {
    const SUBJECTS: &[&str] = &["asunto", "betreff", "konu", "objet", "oggetto", "subject"];
    let is_subject = |word: &String| SUBJECTS.contains(&word.as_str());
    let mut fields = view.items.iter().filter(|item| is_field(item));
    fields.any(|item| fold(matcher::label(item)).iter().any(is_subject))
}

/// Below the people it found, Instagram lists the chats that have the word in them: "burak 9 matched messages".
pub fn is_about_messages(label: &str) -> bool {
    let words: Vec<String> = fold(label);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    matches!(words[..], [.., count, "matched", "message" | "messages"] if count.parse::<u32>().is_ok())
}

/// Do all of these have the same name?
pub fn is_one_person(view: &View, people: &[usize]) -> bool {
    let name = |i: &usize| fold(matcher::label(&view.items[*i]));
    people.windows(2).all(|two| name(&two[0]) == name(&two[1]))
}

fn is_field(item: &Item) -> bool {
    item.kind == "field" && !item.around && !item.dial && !item.secure
}

const FOR_MESSAGES: &[&str] = &[
    "imessage",
    "mensaje",
    "mesaj",
    "mesaji",
    "message",
    "nachricht",
    "reply",
    "yanit",
];

/// Where you write to the open chat.
pub fn message_field(view: &View) -> Option<usize> {
    let is_for_messages = |item: &Item| {
        let name = fold(matcher::label(item));
        name.iter().any(|word| FOR_MESSAGES.contains(&word.as_str()))
    };
    view.items
        .iter()
        .rposition(|item| is_field(item) && !matcher::is_for_search(item) && is_for_messages(item))
}

/// Where you look for a person.
pub fn search_field(view: &View) -> Option<usize> {
    view.items
        .iter()
        .position(|item| is_field(item) && matcher::is_for_search(item))
}

/// The names at the top of a chat are in its first line, or in the one below.
const TOP: f64 = 45.0;

/// The name of the open chat, if it is with this person: from the field, from above the chat or from the window.
pub fn open_chat(view: &View, field: usize, who: &str) -> Option<String> {
    let field = &view.items[field];
    let is_them = |name: &str| begins_with(name, who).is_some();
    let said = matcher::label(field).split_whitespace();
    let is_small = |word: &&str| {
        let word = fold(word);
        let small = ["a", "send", "to", "write"];
        word.iter()
            .all(|word| FOR_MESSAGES.contains(&word.as_str()) || small.contains(&word.as_str()))
    };
    let named = said.skip_while(is_small).collect::<Vec<_>>().join(" ");
    if is_them(&named) {
        return Some(named.trim_start_matches('@').to_owned());
    }
    let above = header(view, field);
    let person = above
        .iter()
        .find(|item| item.kind != "text" && has_user_name(matcher::label(item), who));
    if let Some(person) = person {
        return Some(matcher::label(person).to_owned());
    }
    above
        .into_iter()
        .map(matcher::label)
        .chain([view.window.as_str()])
        .find(|name| is_them(name))
        .map(|name| profile_of(name).to_owned())
}

/// What stands above the open chat.
pub fn header<'a>(view: &'a View, field: &Item) -> Vec<&'a Item> {
    let is_above = |item: &&Item| {
        let is_title = matcher::label(item) == view.window;
        !item.around && !is_title && item.frame.y < field.frame.y && in_column(item, field)
    };
    let above: Vec<&Item> = view.items.iter().filter(is_above).collect();
    let top = above
        .iter()
        .map(|item| item.frame.y)
        .fold(f64::INFINITY, f64::min);
    above
        .into_iter()
        .filter(|item| item.frame.y < top + TOP)
        .collect()
}

/// How far above or below the field its button may be.
const BESIDE: f64 = 40.0;

/// Is this a button that sends something?
fn sends(item: &Item) -> bool {
    const SENDS: &[&str] = &[
        "enviar",
        "envoyer",
        "gonder",
        "invia",
        "send",
        "senden",
        "verzenden",
    ];
    const WITH_IT: &[&str] = &["button", "message", "mesaj", "mesaji", "now"];
    let name = fold(matcher::label(item));
    let is_known = |word: &String| SENDS.contains(&word.as_str()) || WITH_IT.contains(&word.as_str());
    let is_button = ["button", "link"].contains(&item.kind.as_str()) && !item.around;
    is_button && name.iter().any(|word| SENDS.contains(&word.as_str())) && name.iter().all(is_known)
}

/// Is this a form? It has its button somewhere else, and there Return only begins a new line.
pub fn is_form(view: &View, field: &Item) -> bool {
    send_button(view, field).is_none() && view.items.iter().any(sends)
}

/// The button that sends what is in this field. Without one, Return does.
pub fn send_button(view: &View, field: &Item) -> Option<usize> {
    let away = |i: &usize| (view.items[*i].frame.middle().1 - field.frame.middle().1).abs();
    let is_beside = |i: &usize| {
        let item = &view.items[*i];
        item.frame.x >= field.frame.x && away(i) <= field.frame.height / 2.0 + BESIDE && sends(item)
    };
    let mut all = (0..view.items.len()).filter(is_beside);
    all.next().filter(|_| all.next().is_none())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::Rect;

    /// Who, what and where, separated by bars. The first way to read it.
    fn read(request: &str) -> Option<String> {
        let message = parse(request)?;
        let (who, text) = &message.ways[0];
        let place = message.place.map_or(String::new(), |place| format!(" | {place}"));
        Some(format!("{who} | {text}{place}"))
    }

    #[test]
    fn understands_who_and_what() {
        for (request, wanted) in [
            ("text ozan \"hey\"", "ozan | hey"),
            ("Text Ozan “Hey, are you there?”", "Ozan | Hey, are you there?"),
            ("text lambalar krali \"hey\"", "lambalar krali | hey"),
            ("send ozan the message \"hey\"", "ozan | hey"),
            ("please send ozan a message saying \"hey\"", "ozan | hey"),
            ("can you send ozan \"hey\"", "ozan | hey"),
            ("send \"hey\" to ozan", "ozan | hey"),
            ("write \"hey\" to my mom", "my mom | hey"),
            ("send a message to ozan saying \"hey\"", "ozan | hey"),
            ("message ozan: \"hey\"", "ozan | hey"),
            ("dm lea.m \"ok\"", "lea.m | ok"),
            ("tell ozan \"I'm late\"", "ozan | I'm late"),
            ("reply to ozan \"ok\"", "ozan | ok"),
            ("text ozan \"hey\" on instagram", "ozan | hey | instagram"),
            ("text ozan on Instagram \"hey\"", "ozan | hey | Instagram"),
            ("send \"hey\" to ozan on whatsapp", "ozan | hey | whatsapp"),
            // Without quotes there has to be a word where the text begins.
            ("tell ozan that I'm late", "ozan | I'm late"),
            (
                "message ozan saying see you at 8, and bring cake",
                "ozan | see you at 8, and bring cake",
            ),
            ("send a message to ozan saying hey", "ozan | hey"),
            ("text ozan: call me", "ozan | call me"),
            // Only the chat.
            ("text ozan", "ozan | "),
            ("text ozan in instagram", "ozan |  | instagram"),
            ("message ozan kaya on Instagram", "ozan kaya |  | Instagram"),
            ("chat with ozan", "ozan | "),
            ("open the chat with ozan on instagram", "ozan |  | instagram"),
            ("open ozan's chat", "ozan | "),
            ("go into Lambalar group chat", "Lambalar | "),
            ("go in the Lambalar chat", "Lambalar | "),
            ("open the Lambalar group chat", "Lambalar | "),
            (
                "go to Ozan Kaya’s messages on instagram",
                "Ozan Kaya |  | instagram",
            ),
            (
                "send ozan a message that says hey on instagram",
                "ozan | hey | instagram",
            ),
            ("tell ozan that I'm on spotify", "ozan | I'm on spotify"),
            // A line break would send the first half.
            ("text ozan \"one\ntwo\"", "ozan | one two"),
        ] {
            assert_eq!(read(request).as_deref(), Some(wanted), "{request}");
        }
    }

    #[test]
    fn a_name_may_have_more_than_one_word() {
        let message = parse("text ozan kaya I'm late").unwrap();
        let ways: Vec<(&str, &str)> = message
            .ways
            .iter()
            .map(|(who, text)| (&who[..], &text[..]))
            .collect();
        assert_eq!(
            ways,
            [
                ("ozan kaya I'm", "late"),
                ("ozan kaya", "I'm late"),
                ("ozan", "kaya I'm late")
            ]
        );
        // Or there is no text yet.
        let message = parse("text ozan kaya").unwrap();
        assert_eq!(message.ways[0], ("ozan kaya".into(), "".into()));
        assert_eq!(message.ways[1], ("ozan".into(), "kaya".into()));
        assert!(!message.is_certain);
        assert!(parse("text ozan on instagram").unwrap().is_certain);
    }

    #[test]
    fn some_words_only_mean_a_message_where_the_chats_are() {
        for (request, wanted) in [
            ("text ozan", "ozan | "),
            ("send Kerem a message", "Kerem | "),
            ("send a message to Kerem on instagram", "Kerem |  | instagram"),
            ("write to Kerem", "Kerem | "),
            ("write hi to Kerem Aydin", "Kerem Aydin | hi"),
            ("say see you at 8 to ozan", "ozan | see you at 8"),
            ("reply to ozan with ok, fine", "ozan | ok, fine"),
            ("reply ok to ozan on instagram", "ozan | ok | instagram"),
            ("open ozan's chat and say hi there", "ozan | hi there"),
            (
                "go to the chat with ozan and write good morning",
                "ozan | good morning",
            ),
        ] {
            assert_eq!(read(request).as_deref(), Some(wanted), "{request}");
            assert!(parse(request).unwrap().is_vague, "{request}");
        }
        for request in ["text ozan \"hey\"", "text ozan hey", "tell ozan that I'm late"] {
            assert!(!parse(request).unwrap().is_vague, "{request}");
        }
    }

    #[test]
    fn a_message_can_come_after_something_to_do() {
        for (request, wanted) in [
            (
                "open instagram and text ozan \"hey\"",
                Some(("open instagram", "text ozan \"hey\"")),
            ),
            (
                "open messages, then tell ozan that I'm late",
                Some(("open messages", "tell ozan that I'm late")),
            ),
            (
                "open instagram and text ozan",
                Some(("open instagram", "text ozan")),
            ),
            (
                "go to my messages on instagram and text ozan hey",
                Some(("go to my messages on instagram", "text ozan hey")),
            ),
            (
                "open instagram and open ozan's chat",
                Some(("open instagram", "open ozan's chat")),
            ),
            ("open notes and text ozan", None),
            ("open notes and write hello", None),
            ("open notes and text size bigger", None),
            ("write \"a and text ozan \"", None),
        ] {
            assert_eq!(after(request), wanted, "{request}");
        }
    }

    #[test]
    fn everything_else_is_not_a_message() {
        for request in [
            "send it to Kerem",
            "write it to Kerem",
            "message menu",
            "text button",
            "open instagram and open ozan's chat",
            "send invoice 12 to Ben",
            "tell the kitchen no onions",
            "tell me how much it is",
            "tell me \"hey\"",
            "text size bigger",
            "text",
            "open the chat",
            "open my chat",
            "text: Dear Sam",
            "message: \"hey\"",
            "text color red",
            "write \"hello\" in the note",
            "write the title \"Hello\"",
            "write that the lamp arrived broken",
            "message It arrived in pieces, subject Lamp",
            "type \"hey\"",
            "search for \"text ozan\"",
            "text ozan \"\"",
            "text ozan \"a\" and lea \"b\"",
            "text ozan \"hey\" and close the window",
            "open instagram",
            "",
        ] {
            assert_eq!(read(request), None, "{request}");
        }
    }

    fn item(name: &str, kind: &str, frame: (f64, f64, f64, f64)) -> Item {
        let (x, y, width, height) = frame;
        Item {
            name: name.into(),
            kind: kind.into(),
            frame: Rect { x, y, width, height },
            ..Item::default()
        }
    }
    /// The chats on the left, and the open one on the right.
    fn chats(rows: &[&str], open: &[(&str, &str, f64)]) -> View {
        let row =
            |(i, name): (usize, &&str)| item(name, "button", (0.0, 100.0 + 60.0 * i as f64, 300.0, 60.0));
        let mut items: Vec<Item> = rows.iter().enumerate().map(row).collect();
        items.extend(
            open.iter()
                .map(|(name, kind, y)| item(name, kind, (320.0, *y, 500.0, 30.0))),
        );
        View {
            items,
            ..View::default()
        }
    }
    const ROWS: &[&str] = &[
        "user-profile-picture ozan You: see you · 2h",
        "user-profile-picture Lambalar Kralı You: ozan is late again · 5h",
        "Kerem Aydin hi",
        "Kerem Yildiz ok",
    ];
    fn found(view: &View, who: &str) -> Vec<String> {
        people(view, who)
            .iter()
            .map(|i| view.items[*i].name.clone())
            .collect()
    }

    #[test]
    fn finds_the_person_and_not_someone_who_talks_about_them() {
        let view = chats(ROWS, &[]);
        assert_eq!(found(&view, "ozan"), [ROWS[0]]);
        assert_eq!(found(&view, "OZAN"), [ROWS[0]]);
        assert_eq!(found(&view, "lambalar krali"), [ROWS[1]]);
        assert_eq!(found(&view, "lamba"), [ROWS[1]]);
        assert_eq!(found(&view, "kerem"), [ROWS[2], ROWS[3]]);
        assert_eq!(found(&view, "kerem yıldız"), [ROWS[3]]);
        assert_eq!(found(&view, "see you"), Vec::<String>::new());
        assert_eq!(found(&view, "late"), Vec::<String>::new());
        // With exactly this name it is clear.
        let view = chats(&["Ozan", "Ozan Demir", "Ozan"], &[]);
        assert_eq!(found(&view, "ozan"), ["Ozan", "Ozan"]);
    }

    #[test]
    fn a_search_also_finds_people_by_their_user_name() {
        let rows = &[
            "User avatar Burak Tan buraktan7",
            "User avatar Lea lea.m",
            "Kerem Aydin did you ever hear anything from buraktan7",
        ];
        let search = |text: &'static str| [("Search", text)].map(|(name, text)| format!("{name}: {text}"));
        let with = |text: &'static str| {
            let mut view = chats(rows, &[]);
            view.items
                .push(item(&search(text)[0], "field", (0.0, 50.0, 300.0, 30.0)));
            view
        };
        assert_eq!(found(&with("buraktan7"), "buraktan7"), [rows[0]]);
        assert_eq!(found(&with("lea.m"), "lea.m"), [rows[1]]);
        // In the usual list the last word can be anything.
        assert_eq!(found(&with("lamps"), "buraktan7"), Vec::<String>::new());
        assert_eq!(found(&chats(rows, &[]), "buraktan7"), Vec::<String>::new());
        let open = |kind| {
            let top = [
                ("Burak Tan buraktan7", kind, 10.0),
                ("Message, empty", "field", 700.0),
            ];
            open_chat(&chats(&[], &top), 1, "buraktan7")
        };
        assert_eq!(open("link").as_deref(), Some("Burak Tan buraktan7"));
        assert_eq!(open("text"), None, "someone may have written that");
    }

    #[test]
    fn him_is_whoever_the_open_chat_is_with() {
        for (request, text) in [
            ("text him, \"hi\"", "hi"),
            ("text him \"hi\"", "hi"),
            ("text him hi", "hi"),
            ("tell her I'm late", "I'm late"),
            ("tell them that I'm late", "I'm late"),
            ("write \"merhaba\" to him", "merhaba"),
            ("write hi to her", "hi"),
            ("send him \"hi\"", "hi"),
            ("send her a message saying hi", "hi"),
            ("reply \"ok\"", "ok"),
            ("reply with ok", "ok"),
            ("say hi", "hi"),
            ("send \"see you\"", "see you"),
            ("send the message \"see you\"", "see you"),
            ("text him", ""),
        ] {
            let message = parse(request).unwrap_or_else(|| panic!("{request}"));
            assert_eq!(
                message.ways,
                [(OPEN_CHAT.to_owned(), text.to_owned())],
                "{request}"
            );
        }
        for request in [
            "reply",
            "reply all",
            "say",
            "write \"hi\"",
            "tell me more",
            "text it",
        ] {
            assert_eq!(parse(request), None, "{request}");
        }
    }

    #[test]
    fn knows_when_to_send_what_is_there() {
        for request in [
            "send it",
            "send",
            "Send the message",
            "send the message written",
            "send message",
            "please send it now",
            "ok now send it",
            "press send",
            "hit the send button",
            "send my message",
            "send what I wrote",
            "send it to him",
            "sned it",
            "send teh mesage",
            "yes send it",
        ] {
            assert!(is_to_send(request), "{request}");
        }
        for request in [
            "send a message",
            "send Kerem a message",
            "send the file",
            "send \"hi\"",
            "send feedback",
            "don't send it",
            "send it to Kerem",
            "it",
            "message",
            "",
            "open the message",
            "press it",
        ] {
            assert!(!is_to_send(request), "{request}");
        }
    }

    #[test]
    fn whatsapp_begins_its_names_with_something_you_cannot_see() {
        let rows = &["\u{200e}Ismail, \u{200e}Message from Ismail, ok, 7:47\u{202f}PM"];
        let open = [
            ("\u{200e}Lea Brandt", "heading", 10.0),
            ("\u{200e}Compose message: merhaba", "field", 700.0),
        ];
        let view = chats(rows, &open);
        assert_eq!(found(&view, "ismail"), [rows[0]]);
        assert_eq!(nearly(&view, "ismial"), ["ismail"]);
        let field = message_field(&view).unwrap();
        assert_eq!(matcher::value(&view.items[field]), "merhaba");
        assert!(open_chat(&view, field, "lea").is_some());
    }

    #[test]
    fn a_letter_is_no_chat() {
        let field = |name: &str| item(name, "field", (0.0, 50.0, 300.0, 30.0));
        let with = |name: &str| View {
            items: vec![field(name), field("Message body, empty")],
            ..View::default()
        };
        assert!(is_letter(&with("Subject: Lunch")) && is_letter(&with("Konu, empty")));
        assert!(!is_letter(&with("Search, empty")));
    }

    #[test]
    fn some_links_hide_the_name_of_the_chat() {
        assert!(hides_name("Open the details pane of the chat"));
        assert!(hides_name("Open the profile page of burak_e"));
        assert!(!hides_name("Open the chat") && !hides_name("burak"));
    }

    #[test]
    fn a_slip_in_a_verb_or_a_website_is_no_problem() {
        let same = |typo: &str, right: &str| {
            assert!(parse(right).is_some(), "{right}");
            assert_eq!(parse(typo), parse(right), "{typo}");
        };
        same("mesage ozan \"hey\"", "message ozan \"hey\"");
        same("txt ozan hey", "text ozan hey");
        same("tetx ozan hey", "text ozan hey");
        same("sned ozan \"hey\"", "send ozan \"hey\"");
        same("text ozan \"hey\" on instagrm", "text ozan \"hey\" on instagram");
        for other in [
            "test ozan",
            "replay the video",
            "messages from ozan",
            "sent ozan \"hey\"",
            "tall ozan hey",
        ] {
            assert_eq!(parse(other), None, "{other}");
        }
    }

    #[test]
    fn finds_who_was_meant_with_a_slip_in_the_name() {
        let rows = [
            ROWS,
            &[
                "Search",
                "Reels",
                "user-profile-picture lambaalr krali You: hey · 2h",
            ],
        ]
        .concat();
        let view = chats(&rows, &[]);
        for (said, meant) in [
            ("ozna", vec!["ozan"]),
            ("ozn", vec!["ozan"]),
            ("lambalar krali", vec!["lambaalr krali"]),
            ("kerem aydn", vec!["kerem aydin"]),
            ("karem", vec!["kerem"]),
            ("reel", vec![]),
            ("serch", vec![]),
            ("burak", vec![]),
            ("kerem yilmaz", vec![]),
        ] {
            assert_eq!(nearly(&view, said), meant, "{said}");
        }
        let two = chats(&["Burt hi", "User avatar Burak hey", "burak 2h", "Boris ok"], &[]);
        assert_eq!(nearly(&two, "burk"), ["burak", "burt"]);
        // The name above the open chat counts as well, but what was written there does not.
        let open = [
            ("burak", "link", 10.0),
            ("ozan hey", "text", 300.0),
            ("Message, empty", "field", 700.0),
        ];
        assert_eq!(nearly(&chats(&[], &open), "burk"), ["burak"]);
        assert_eq!(nearly(&chats(&[], &open), "ozna"), Vec::<String>::new());
    }

    #[test]
    fn a_group_that_they_are_in_is_not_them() {
        let groups = &["🎈🎸 burak_e, lea.m", "User avatar 🎉 burak.e, kerem"];
        for who in ["burak", "burak_e"] {
            assert_eq!(found(&chats(groups, &[]), who), Vec::<String>::new(), "{who}");
        }
        let all = &[groups[0], "burak 9 matched messages"];
        assert_eq!(found(&chats(all, &[]), "burak"), [all[1]]);
        let open = [
            ("🎉 burak_e, lea.m", "link", 10.0),
            ("Message, empty", "field", 700.0),
        ];
        assert_eq!(open_chat(&chats(&[], &open), 1, "burak"), None);
        // Other apps have a comma between the name and what was written.
        for row in [
            "Burak, hey, 10:30",
            "burak, hey",
            "🔥 Burak, hey",
            "Burak Tan, hey",
        ] {
            assert_eq!(found(&chats(&[row], &[]), "burak"), [row]);
        }
    }

    #[test]
    fn what_was_found_inside_messages_is_not_a_second_person() {
        let (them, hits) = ("User avatar Burak burak_e", "burak 9 matched messages");
        let other = "Burak Kaya burakk";
        assert_eq!(found(&chats(&[them, hits], &[]), "burak"), [them]);
        assert_eq!(found(&chats(&[them, other, hits], &[]), "burak"), [them, other]);
        assert_eq!(
            found(&chats(&[hits], &[]), "burak"),
            [hits],
            "it still leads to the chat"
        );
        let longer = "Burakhan Kaya";
        assert!(!found(&chats(&[longer, hits], &[]), "burak").contains(&longer.to_owned()));
        let chat = "Burak I have 9 messages";
        assert_eq!(found(&chats(&[them, chat], &[]), "burak"), [them, chat]);
    }

    #[test]
    fn what_was_written_in_the_open_chat_is_no_person() {
        let open = [
            ("Çağla", "link", 10.0),
            ("ozan", "text", 200.0),
            ("Message, empty", "field", 700.0),
        ];
        let view = chats(&ROWS[1..2], &open);
        assert_eq!(found(&view, "ozan"), Vec::<String>::new());
        let field = message_field(&view).unwrap();
        assert_eq!(view.items[field].name, "Message, empty");
        assert_eq!(open_chat(&view, field, "ozan"), None);
        assert_eq!(open_chat(&view, field, "cagla").as_deref(), Some("Çağla"));
    }

    #[test]
    fn the_link_to_their_profile_says_who_it_is() {
        for (label, wanted) in [
            ("Open the profile page of burak_tanar", Some("burak_tanar")),
            (
                "burak_tanar adlı kişinin profil sayfasını aç",
                Some("burak_tanar adlı kişinin profil sayfasını aç"),
            ),
            ("Open the profile page of lea.m", None),
            ("Open the page of lea", None),
        ] {
            let open = [(label, "link", 10.0), ("Message..., empty", "field", 700.0)];
            let view = chats(&[], &open);
            assert_eq!(open_chat(&view, 1, "burak").as_deref(), wanted, "{label}");
        }
    }

    #[test]
    fn a_field_can_say_who_it_is_for() {
        let view = chats(&[], &[("Message Ozan Kaya, empty", "field", 700.0)]);
        assert_eq!(open_chat(&view, 0, "ozan").as_deref(), Some("Ozan Kaya"));
        assert_eq!(open_chat(&view, 0, "lea"), None);
        let mut view = chats(&[], &[("empty", "field", 700.0)]);
        view.window = "Ozan Kaya".into();
        assert_eq!(open_chat(&view, 0, "ozan").as_deref(), Some("Ozan Kaya"));
    }

    #[test]
    fn tells_the_message_from_the_search() {
        for (name, is_message, is_search) in [
            ("Message, empty", true, false),
            ("Bir mesaj yazın, empty", true, false),
            ("Write a reply…: hello", true, false),
            ("Aratın veya yeni sohbet başlatın, empty", false, true),
            ("Search messages, empty", false, true),
            ("Invite by email, empty", false, false),
        ] {
            let view = chats(&[], &[(name, "field", 700.0)]);
            assert_eq!(message_field(&view).is_some(), is_message, "{name}");
            assert_eq!(search_field(&view).is_some(), is_search, "{name}");
        }
    }

    #[test]
    fn finds_the_button_beside_the_message() {
        let view = |buttons: &[(&str, f64, f64)]| {
            let mut view = chats(&["Send"], &[("Message: hey", "field", 700.0)]);
            let button = |(name, x, y): &(&str, f64, f64)| item(name, "button", (*x, *y, 40.0, 30.0));
            view.items.extend(buttons.iter().map(button));
            view
        };
        let name = |view: &View| send_button(view, &view.items[1]).map(|i| view.items[i].name.clone());
        assert_eq!(
            name(&view(&[("Voice", 700.0, 700.0), ("Send", 830.0, 702.0)])).as_deref(),
            Some("Send")
        );
        assert_eq!(
            name(&view(&[("Gönder", 830.0, 695.0)])).as_deref(),
            Some("Gönder")
        );
        // Those send something else, or not now, or are somewhere else.
        assert_eq!(
            name(&view(&[
                ("Send later", 830.0, 700.0),
                ("Send a gift", 860.0, 700.0)
            ])),
            None
        );
        assert_eq!(name(&view(&[("Send", 830.0, 200.0)])), None);
        assert_eq!(name(&view(&[])), None);
    }

    #[test]
    fn its_own_name_can_be_a_person_too() {
        let ways = |request: &str| parse(request).map(|message| message.ways);
        let hi = |who: &str| Some(vec![(who.to_owned(), "hi".to_owned())]);
        assert_eq!(ways("text Veronica \"hi\""), hi("Veronica"));
        assert_eq!(ways("Veronica, text Mia \"hi\""), hi("Mia"));
        assert_eq!(ways("hey Veronica text Veronica \"hi\""), hi("Veronica"));
    }
}
