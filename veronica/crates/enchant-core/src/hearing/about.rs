//! In a room, people tell each other to close the door. Without its name, an order counts only if it is about something
//! that is on this Mac.

use crate::models::sorter::{self, Part};
use crate::models::{fold, orders, scrolling, sites, splitter};

/// What there is to have orders for.
#[derive(Default)]
pub struct Mac<'a> {
    /// Everything on the screen and in the menus, as it is written there.
    pub shown: Vec<String>,
    /// The last thing it did was to scroll.
    pub scrolled: bool,
    pub is_app: Option<&'a dyn Fn(&str) -> bool>,
}

/// These say nothing about what it is about.
#[rustfmt::skip]
const EMPTY: &[&str] = &[
    "a", "about", "after", "again", "all", "an", "and", "any", "are", "as", "at", "away", "be", "been", "before", "but", "by",
    "can", "could", "did", "do", "does", "down", "each", "every", "few", "for", "from", "get", "had", "has", "have", "he",
    "her", "here", "him", "his", "how", "i", "if", "in", "inside", "into", "is", "it", "its", "just", "let", "long", "many", "me",
    "more", "much", "my", "no", "not", "now", "of", "off", "on", "one", "or", "out", "over", "please", "s", "say", "says", "she",
    "should", "so", "some", "that", "the", "their", "them", "then", "there", "these", "they", "this", "those", "to", "too", "up",
    "us", "was", "were", "what", "when", "where", "which", "who", "whose", "why", "will", "with", "would", "yes",
];
/// Things that a computer has. A room has windows too, but closing one here is quickly undone.
#[rustfmt::skip]
const THINGS: &[&str] = &[
    "account", "app", "application", "bluetooth", "bookmark", "brightness", "browser", "button", "caption", "cart", "channel",
    "chat", "clipboard", "comment", "conversation", "cursor", "desktop", "display", "dm", "dock", "document", "download",
    "email", "favorite", "feed", "file", "finder", "folder", "follower", "font", "history", "homepage", "icon", "inbox",
    "invoice", "keyboard", "library", "link", "mail", "menu", "order", "purchase", "subscription", "wishlist",
    "message", "mode", "mouse", "notification", "page", "password", "photo", "picture", "playlist", "post", "profile", "reel",
    "result", "screen", "screenshot", "setting", "sidebar", "site", "song", "sound", "story", "subtitle", "tab", "text",
    "trash", "video", "volume", "webpage", "website", "wallpaper", "wifi", "window",
];
/// Nobody asks a person for these.
#[rustfmt::skip]
const DOING: &[&str] = &[
    "click", "copy", "dm", "download", "google", "maximise", "maximize", "minimise", "minimize", "paste", "quit", "redo",
    "refresh", "reload", "scroll", "select", "type", "undo", "unmute", "upload", "write", "zoom",
];
const TEXTING: &[&str] = &["dm", "message", "reply", "text"];
/// All of an order can be one of these.
const ALONE: &[&str] = &[
    "back",
    "forward",
    "go back",
    "go forward",
    "next",
    "previous",
    "send",
    "send it",
    "send that",
    "send this",
];
/// "The second one" is on the screen if you want to do this with it.
const CHOOSING: &[&str] = &["choose", "open", "pick", "play", "press"];
const WHICH: &[&str] = &["first", "second", "third", "fourth", "fifth", "last", "next"];
/// Then it is about people.
const PEOPLE: &[&str] = &["our", "ours", "we", "you", "your", "yours"];
const ASKING: &[&str] = &["can you ", "could you ", "will you ", "would you "];

/// `request` is in English, and `said` is what you said.
pub fn is_about(request: &str, said: &str, language: &str, mac: &Mac) -> bool {
    let words = fold(request);
    let whole = words.join(" ");
    let whole = ASKING
        .iter()
        .find_map(|ask| whole.strip_prefix(ask))
        .unwrap_or(&whole);
    let whole = whole.trim_start_matches("please ").trim_end_matches(" please");
    let words: Vec<&str> = whole.split(' ').collect();
    let (first, second) = (words[0], words.get(1).copied().unwrap_or_default());
    let is_app = |name: &str| mac.is_app.is_some_and(|is_app| is_app(name));
    if scrolling::goes_on(request).is_some() {
        return mac.scrolled;
    }
    if scrolling::parse(request).is_some() || ALONE.contains(&whole) {
        return true;
    }
    if language != "en" && first == "type" && has_its_verb(request, said, language) {
        return false;
    }
    let is_to_us = |word: &str| ["me", "us"].contains(&word);
    if TEXTING.contains(&first) && !second.is_empty() {
        return !is_to_us(second);
    }
    if words.iter().any(|word| PEOPLE.contains(word)) {
        return false;
    }
    if DOING.contains(&first) {
        return !words.ends_with(&["down"]);
    }
    if first == "search" {
        return !(["my", "the"].contains(&second) && words.contains(&"for"));
    }
    if let Some((place, _)) = splitter::elsewhere(request)
        && (sites::address(&place).is_some() || is_app(&place))
    {
        return true;
    }
    if words
        .iter()
        .any(|word| request.contains('.') && sites::address(word).is_some())
        || request
            .split_whitespace()
            .any(|word| word.contains('.') && sites::address(word).is_some())
    {
        return true;
    }
    if CHOOSING.contains(&first) && words.iter().any(|word| WHICH.contains(word)) {
        return true;
    }
    // "Follow her", if there is such a button.
    let shown: Vec<Vec<String>> = mac.shown.iter().map(|name| fold(name)).collect();
    if first != "let"
        && !words.iter().any(|word| is_to_us(word))
        && shown.iter().any(|name| name[..] == [first])
    {
        return true;
    }
    let is_verb = orders::is_verb(first);
    let content: Vec<&str> = words[usize::from(is_verb)..]
        .iter()
        .copied()
        .filter(|word| !EMPTY.contains(word))
        .collect();
    let worth = |word: &&str| {
        let one = singular(word);
        if THINGS.contains(&one) || sites::address(word).is_some() || first != "let" && is_app(word) {
            2
        } else {
            let is_here = |name: &String| singular(name) == one || orders::is_close(word, name);
            usize::from(first != "let" && shown.iter().flatten().any(is_here))
        }
    };
    // The rest of it is what to tell them.
    if ["ask", "tell"].contains(&first) {
        return worth(&second) > 0;
    }
    let known: usize = content.iter().map(worth).sum();
    // An answer does no harm.
    let is_question = matches!(sorter::sort(request)[..], [Part::Ask(_)]);
    known > 0 && known * 2 + usize::from(is_question) > content.len()
}

/// "Bring me a tea" became "type a tea, bring": then it did not know that verb.
fn has_its_verb(request: &str, said: &str, language: &str) -> bool {
    let (request, said) = (fold(request), fold(said));
    let verb = match language {
        "tr" | "ja" | "ko" => said.last(),
        _ => said.first(),
    };
    verb.is_some_and(|verb| request.contains(verb))
}

fn singular(word: &str) -> &str {
    word.strip_suffix('s').filter(|one| one.len() > 1).unwrap_or(word)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &[&str] = &[
        "Home",
        "Search",
        "Explore",
        "Reels",
        "Direct messaging - 2 new notifications link",
        "Notifications",
        "Lea Brandt",
        "Follow",
        "Message",
        "Slate lamp",
        "Add Slate lamp to cart",
        "35 euros",
        "New Window",
        "Close Window",
        "Bigger",
        "Enter Full Screen",
        "Downloads",
        "Hide Others",
        "Delivery and returns",
    ];
    fn is(request: &str) -> bool {
        with(request, request, "en", false)
    }
    fn with(request: &str, said: &str, language: &str, scrolled: bool) -> bool {
        let is_app = |name: &str| ["calculator", "notes", "home"].contains(&name.to_lowercase().as_str());
        let shown = PAGE.iter().map(|name| (*name).to_owned()).collect();
        let mac = Mac {
            shown,
            scrolled,
            is_app: Some(&is_app),
        };
        is_about(request, said, language, &mac)
    }

    #[test]
    fn orders_for_the_mac_count() {
        let mut missed = vec![];
        for request in [
            "Open my DMs",
            "Go into my messages",
            "Open the chat with Lea Brandt",
            "Go into the chat that says Burak",
            "Open Lea Brandt",
            "Press follow",
            "Follow her",
            "Go to explore",
            "Go home",
            "Add the slate lamp to the cart",
            "How much is the slate lamp?",
            "How long does the delivery take?",
            "Make it bigger",
            "Close the window",
            "Open a new tab",
            "Go back",
            "Next",
            "Scroll down",
            "Scroll until you see a unicorn",
            "Open Instagram",
            "Open Calculator",
            "Quit Calculator",
            "Search for red shoes",
            "Google how to tie a tie",
            "Type good morning",
            "Text Ozan I am on my way",
            "Message Lea see you there",
            "Reply yes",
            "Open the second one",
            "Click the first one",
            "Turn the volume up",
            "Take a screenshot",
            "Copy it",
            "Undo",
            "Summarize this page",
            "What does this page say?",
            "Could you open the settings",
            "Hide the others",
            "Go to apple.com",
            "Play the first video",
            "Open the downlods",
            "Tell Lea good luck",
            "Read the comments",
            "Show me the notifications",
            "Turn on dark mode",
            "Send it",
            "Show my orders",
            "Open my subscriptions",
            "Show me my wishlist",
            "Open the history",
            "Open the email from the bank about taxes",
            "Minimize it",
            "Like the last post",
        ] {
            missed.extend((!is(request)).then_some(request));
        }
        assert!(missed.is_empty(), "{missed:#?}");
        assert!(with("a little more", "Biraz daha", "tr", true));
        assert!(with("Type \"hello\"", "Merhaba yaz", "tr", false));
        assert!(with("Type \"hallo\"", "Schreib hallo", "de", false));
    }

    #[test]
    fn what_people_tell_each_other_does_not() {
        let mut missed = vec![];
        for request in [
            "Can you close the door?",
            "Pass me the salt please",
            "Take the dog out before dinner",
            "Turn the lights off when you leave",
            "Look at that, it is snowing",
            "Bring me a tea",
            "Open the fridge",
            "Tell your sister dinner is ready",
            "Text me when you get there",
            "Call me later",
            "Give it to me",
            "Wait",
            "Stop it",
            "Come here",
            "Leave it on the table",
            "How was school today?",
            "Where are my keys?",
            "What is for dinner?",
            "Is it raining?",
            "Let's go home",
            "Listen to me",
            "Put your shoes on",
            "Turn it off",
            "Keep the change",
            "Make some coffee",
            "Eat the second one",
            "A little more",
            "Get out of here",
            "Hide the presents before the kids come",
            "Find a seat",
            "Follow me",
            "Open your eyes",
            "Show me",
            "Look at this",
            "Search the car for my keys",
            "Write that down",
            "Send it to your mother",
            "Add some salt",
        ] {
            missed.extend(is(request).then_some(request));
        }
        assert!(missed.is_empty(), "{missed:#?}");
        // The translator did not know that verb.
        assert!(!with("Type \"bir çay getir\"", "Bana bir çay getir", "tr", false));
        assert!(!with("Close the door", "Kapıyı kapat", "tr", false));
    }
}
