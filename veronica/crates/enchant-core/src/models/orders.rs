//! Is this something to do at all? What the microphone hears wrong often is not: "Hey Annika" for "Hey Veronica". Then
//! nothing may be opened just to look inside.

use super::{fold, typos};
use crate::hearing::tongues;

/// What people tell a computer to do.
#[rustfmt::skip]
const VERBS: &str = "accept activate add adjust allow answer apply approve archive arrange ask assign attach back block \
    book borrow bring browse buy calculate call cancel change check choose clear click close collapse collect compare \
    complete compose confirm connect continue convert copy correct count create cut deactivate decline decrease delete \
    deselect dial disable disconnect discard dismiss display do double download drag drop duplicate edit eject empty \
    enable end enlarge enrol enroll enter erase exit expand export extend fast fill filter find finish fix flag fly follow \
    forward get give go going hide highlight hit import include increase insert install invite join jump keep launch lay \
    leave lend let like list listen load lock log look lower make mark maximise maximize merge message minimise minimize \
    move mute name navigate open opening order organise organize pair paste pause pay pick pin place play plan plus post \
    press print pull push put quit raise read rearrange receive record redo reduce refresh refund reject reload remind \
    remove rename rent reopen repeat replace reply report request reserve reset resize restart restore resume return \
    revert rewind rotate run save say scan schedule scroll search see select send set share show shuffle shut sign silence \
    skip slow snooze sort speed split star start stay stop subscribe swap swipe switch take tap tell text throw tick \
    toggle transfer translate try turn type unarchive uncheck undo unfollow unlike unlock unmute unpin unstar unsubscribe \
    untick update upload use view visit volume wake want watch write zoom";
/// These say something about what to do, or ask for something.
#[rustfmt::skip]
const OTHER: &str = "a all am an any are as big bigger can dark every extra half high in large larger less light long low \
    maximum medium minimum more most no not nothing on one only short small smaller some tall two very with without could did does how i i'd i'm is it let's lets my need please should the there this to what \
    when where which who whose why will would yes";
/// Those that are nothing else, so they count anywhere: "in the settings, open Wi-Fi".
const ANYWHERE: &str = "add archive cancel choose click close delete find go mark open press remove rename scroll search \
    select send set show start switch tick turn type untick write";

/// What people tell a computer to do begins with one of these.
pub fn is_verb(word: &str) -> bool {
    VERBS.split_whitespace().any(|verb| verb == word)
}

/// Whoever is in doubt says yes here: then it is done in the usual way.
pub fn is_order(text: &str) -> bool {
    let clean = |word: &str| {
        word.trim_matches(|c: char| !c.is_alphanumeric())
            .replace('’', "'")
            .to_lowercase()
    };
    let words: Vec<String> = text.split_whitespace().map(clean).collect();
    let is_one = |word: &String, all: &str| all.split_whitespace().any(|one| one == word);
    let Some(first) = words.iter().find(|word| !word.is_empty()) else {
        return false;
    };
    // Digits, a colon and such are details for a form.
    text.contains(|c: char| c.is_ascii_digit() || ":\"“„=".contains(c))
        || is_verb(first)
        || is_one(first, OTHER)
        || words.iter().any(|word| is_one(word, ANYWHERE))
        || tongues::is_an_order_somewhere(text)
}

/// Is a word of this in what you said, maybe with a slip? Short words are in everything.
pub fn is_close(said: &str, name: &str) -> bool {
    const LONG: usize = 4;
    let words = |text: &str| -> Vec<String> {
        let all = fold(text).into_iter();
        all.filter(|word| word.chars().count() >= LONG).collect()
    };
    let name = words(name);
    words(said)
        .iter()
        .any(|said| name.iter().any(|word| typos::slips(said, word).is_some()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guess_has_to_be_close_to_what_was_heard() {
        for (said, name) in [
            (
                "Govind Lambaalr Grill chat",
                "lambaalr krali You: Yeah 2 minutes ago",
            ),
            ("Lambalar", "Lambaalr Krali"),
            ("instagrm", "Instagram"),
        ] {
            assert!(is_close(said, name), "{said}: {name}");
        }
        for (said, name) in [
            ("Hey Annika", "See translation"),
            ("Govind and you", "You"),
            ("Columbus", "Close window"),
        ] {
            assert!(!is_close(said, name), "{said}: {name}");
        }
    }

    #[test]
    fn tells_orders_from_what_was_heard_wrong() {
        for order in [
            "Open Safari",
            "please open my messages",
            "Minimize the Claude window",
            "can you mute it",
            "In the settings, turn on Wi-Fi",
            "I want a red lamp",
            "Size: medium",
            "Safari'yi kapat",
            "öffne die Einstellungen",
            "abre los mensajes",
        ] {
            assert!(is_order(order), "{order}");
        }
        for other in [
            "Hey Annika",
            "Govind Lambaalr Grill chat",
            "Columbus",
            "Hello there",
            "",
        ] {
            assert!(!is_order(other), "{other}");
        }
    }
}
