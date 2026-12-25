//! `veronica shape <website>`: prints how an open page of this website is built, without what it says. Everything
//! that is not a common word of buttons and menus is blanked out, so names and messages stay with you.

use crate::body::controls;

/// Words that say what something is for, and nothing about anyone.
const KEPT: &[&str] = &[
    "a",
    "account",
    "accounts",
    "active",
    "add",
    "ago",
    "all",
    "and",
    "audio",
    "avatar",
    "back",
    "button",
    "call",
    "cancel",
    "chat",
    "chats",
    "choose",
    "clear",
    "clip",
    "close",
    "comment",
    "conversation",
    "create",
    "delete",
    "details",
    "direct",
    "emoji",
    "empty",
    "explore",
    "field",
    "file",
    "find",
    "follow",
    "followers",
    "following",
    "for",
    "gallery",
    "general",
    "gif",
    "heart",
    "hidden",
    "home",
    "icon",
    "image",
    "inbox",
    "info",
    "information",
    "input",
    "instagram",
    "like",
    "link",
    "list",
    "log",
    "menu",
    "message",
    "messages",
    "messaging",
    "meta",
    "mesaj",
    "mesajlar",
    "more",
    "navigation",
    "new",
    "next",
    "no",
    "note",
    "notes",
    "notification",
    "notifications",
    "of",
    "open",
    "options",
    "or",
    "photo",
    "picture",
    "post",
    "posts",
    "previous",
    "primary",
    "profile",
    "reels",
    "reply",
    "request",
    "requests",
    "results",
    "save",
    "search",
    "see",
    "seen",
    "select",
    "send",
    "sent",
    "settings",
    "share",
    "sticker",
    "stories",
    "story",
    "suggested",
    "switch",
    "tab",
    "the",
    "threads",
    "to",
    "typing",
    "unread",
    "user",
    "video",
    "view",
    "voice",
    "with",
    "write",
    "you",
    "your",
];

pub fn shape(website: &str) -> Result<(), String> {
    controls::allowed()?;
    controls::shape(website, &mut |depth, thing| {
        let words: Vec<String> = thing.words.iter().map(|text| blanked(text)).collect();
        let frame = thing.frame;
        println!(
            "{}{} {:?} at {:.0},{:.0} {:.0}x{:.0} {}{}",
            "  ".repeat(depth),
            thing.role,
            words,
            frame.x,
            frame.y,
            frame.width,
            frame.height,
            blanked_address(&thing.address),
            thing.marks
        );
    })
}

/// Letters and numbers become "x" and "0", unless the whole word is a common one.
fn blanked(text: &str) -> String {
    let blank = |c: char| match c {
        c if c.is_numeric() => '0',
        c if c.is_alphabetic() => 'x',
        c if c.is_whitespace() || c.is_ascii_punctuation() => c,
        _ => '~',
    };
    let mut out = String::new();
    let mut word = String::new();
    for c in text.chars().chain([' ']) {
        if c.is_alphanumeric() {
            word.push(c);
            continue;
        }
        if KEPT.contains(&word.to_lowercase().as_str()) {
            out += &word;
        } else {
            out.extend(word.chars().map(blank));
        }
        word.clear();
        out.push(blank(c));
    }
    out.pop();
    out
}

/// "/direct/t/#" for "https://www.instagram.com/direct/t/1234?x=y".
fn blanked_address(address: &str) -> String {
    let path = address.split_once("://").map_or(address, |(_, rest)| rest);
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let Some((_, path)) = path.split_once('/') else {
        return String::new();
    };
    let part = |part: &str| match part {
        "" => String::new(),
        "t" => "t".into(),
        known if KEPT.contains(&known) => known.into(),
        _ => "#".into(),
    };
    format!("/{}", path.split('/').map(part).collect::<Vec<_>>().join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_what_things_are_for_and_nothing_about_anyone() {
        assert_eq!(blanked("Message Ozan Kaya, 12:40"), "Message xxxx xxxx, 00:00");
        assert_eq!(
            blanked("Direct messaging - 3 new notifications link"),
            "Direct messaging - 0 new notifications link"
        );
        assert_eq!(blanked("ağlıyorum 😂"), "xxxxxxxxx ~");
        assert_eq!(blanked("Searching"), "xxxxxxxxx");
        assert_eq!(
            blanked_address("https://www.instagram.com/direct/t/1789/?x=ozan"),
            "/direct/t/#/"
        );
        assert_eq!(blanked_address("https://www.instagram.com/ozan.kaya/"), "/#/");
        assert_eq!(blanked_address(""), "");
    }
}
