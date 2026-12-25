//! What Veronica says out loud. The bubble shows the same with more in it, but nobody wants to listen to that.

use super::agent::{Outcome, Prompt};
use regex::Regex;
use std::sync::LazyLock;

/// Said when it stops listening.
pub const GOODBYE: &str = "Okay. I'm here if you need me.";

/// This belongs to every message, and the bubble shows it.
const AT_ONCE: &str = "They will see it at once, and it cannot be taken back.";

/// How it went. `None` if you see it anyway.
pub fn result(outcome: &Outcome) -> Option<String> {
    Some(match outcome {
        Outcome::Done(did) => return done(did),
        Outcome::Answer(text) => sentence(&readable(text)),
        Outcome::Written(what) => {
            let written =
                Regex::new("(?s)^I wrote \"(.*)\" to ([^\"]*?)(?: \\(I heard .*\\))?\\. Say \"send it\"\\.$");
            let parts = written.ok().and_then(|written| {
                let parts = written.captures(what)?;
                Some((parts[1].to_owned(), sayable(&parts[2])))
            });
            match parts {
                Some((text, who)) => sentence(&format!("I wrote to {who}: {text}")),
                None => sentence(&readable(what)),
            }
        }
        Outcome::Stopped | Outcome::NotMeant => return None,
        Outcome::Declined(_) => "Okay, I did not do it.".into(),
        Outcome::NotFound(what) => sentence(&readable(&format!("I could not find this: {what}"))),
        Outcome::Failed(why) | Outcome::Stuck(why) => sentence(&readable(why)),
    })
}

/// A question before it does something. `can_say_yes` if your voice is enough for this one.
pub fn question(prompt: &Prompt, can_say_yes: bool) -> String {
    let action = readable(&prompt.action);
    let reason = readable(prompt.reason.trim().trim_end_matches(AT_ONCE));
    let click = if can_say_yes {
        ""
    } else {
        " Please click to allow it."
    };
    let all = format!("Should I {action}? {reason}{click}");
    all.replace("  ", " ").trim().to_owned()
}

/// Only the last step counts, because the others led to it.
fn done(did: &str) -> Option<String> {
    let last = did.rsplit(", then ").next().unwrap_or(did);
    let moves = ["scroll ", "go to the bottom", "go to the top", "go up", "go down"];
    if moves.iter().any(|start| last.starts_with(start)) {
        return None;
    }
    if let Some(end) = last.strip_prefix("stay at the ") {
        let end = end.split(' ').next().unwrap_or(end);
        return Some(format!("This is the {end} already."));
    }
    if let Some(what) = last.strip_prefix("open ") {
        let what = what.split(" (I heard").next().unwrap_or(what);
        return Some(format!("I opened {}.", sayable(what)));
    }
    let who = last
        .strip_prefix("send ")
        .and_then(|rest| rest.rsplit_once("\" to "))
        .map(|(_, who)| who.rsplit_once(" in ").map_or(who, |(who, _)| who));
    Some(who.map_or("Done.".into(), |who| format!("Sent to {}.", sayable(who))))
}

/// "lea.brandt" the way you would say it, and a website without the www. Names of websites keep their dot.
fn sayable(name: &str) -> String {
    let name = name.replace('"', "");
    if let Some(site) = name.strip_prefix("www.") {
        return site.to_owned();
    }
    let handle = name.split(' ').next_back().unwrap_or(&name);
    let is_handle = name.starts_with("the chat with ") && handle.contains(['.', '_']) || !name.contains(' ');
    if is_handle && !name.contains('/') && !name.ends_with(".com") {
        name.replace(['.', '_'], " ")
    } else {
        name
    }
}

/// Without what is only there for the eye.
fn readable(text: &str) -> String {
    static LINK: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"https?://\S+").expect("a pattern that is written here"));
    let text = LINK.replace_all(text, "the link");
    let lines = text.lines().map(|line| {
        let line = line.trim().trim_start_matches(['-', '*', '•', '#']).trim();
        line.replace(['*', '`', '"', '“', '”', '„'], "")
    });
    let lines: Vec<String> = lines.filter(|line| !line.is_empty()).collect();
    match &lines[..] {
        [one] => one.clone(),
        many => many
            .iter()
            .map(|line| sentence(line))
            .collect::<Vec<_>>()
            .join(" "),
    }
}

/// With a capital letter and an end.
fn sentence(text: &str) -> String {
    let text = text.trim();
    let mut letters = text.chars();
    let first = letters.next().map(|c| c.to_uppercase().to_string());
    let end = if text.is_empty() || text.ends_with(['.', '!', '?', ':', '…']) {
        ""
    } else {
        "."
    };
    first.unwrap_or_default() + letters.as_str() + end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_how_it_went() {
        let said = |outcome: Outcome| result(&outcome).unwrap_or_default();
        for (did, says) in [
            ("click \"OK\" in Notes", "Done."),
            (
                "open the chat with lea.brandt",
                "I opened the chat with lea brandt.",
            ),
            ("open www.instagram.com", "I opened instagram.com."),
            ("open Safari", "I opened Safari."),
            (
                "click \"Search\" in Safari, then open the chat with ozan",
                "I opened the chat with ozan.",
            ),
            ("open Notes, then click \"New\" in Notes", "Done."),
            ("send \"hey\" to ozan in Chats", "Sent to ozan."),
            (
                "send \"to be or not to be\" to Sena Kaya in Chats",
                "Sent to Sena Kaya.",
            ),
            (
                "open the chat with ozan (I heard \"ozna\")",
                "I opened the chat with ozan.",
            ),
            // You see it move.
            ("go to the bottom in Safari", ""),
            ("scroll down a little in Safari", ""),
            ("scroll slowly until you say stop in Safari", ""),
            ("stay at the bottom", "This is the bottom already."),
            ("stay at the top", "This is the top already."),
        ] {
            assert_eq!(said(Outcome::Done(did.into())), says, "{did}");
        }
        assert_eq!(said(Outcome::Answer("two days.".into())), "Two days.");
        assert_eq!(said(Outcome::Stopped), "");
        assert_eq!(
            said(Outcome::Declined("send it".into())),
            "Okay, I did not do it."
        );
        assert_eq!(
            said(Outcome::NotFound("the blue button".into())),
            "I could not find this: the blue button."
        );
        assert_eq!(
            said(Outcome::Failed("notes was closed".into())),
            "Notes was closed."
        );
        assert_eq!(
            said(Outcome::Written(
                "I wrote \"Hello there\" to lea.brandt. Say \"send it\".".into()
            )),
            "I wrote to lea brandt: Hello there."
        );
    }

    #[test]
    fn reads_only_what_makes_sense_to_hear() {
        let said = |text: &str| result(&Outcome::Answer(text.into())).unwrap();
        assert_eq!(said("It is **free** from 50 €."), "It is free from 50 €.");
        assert_eq!(said("- Ozan\n- Lea"), "Ozan. Lea.");
        assert_eq!(
            said("See https://shop.example/a/b?c=1 for more"),
            "See the link for more."
        );
        assert_eq!(said("Is it?"), "Is it?");
    }

    #[test]
    fn asks_before_it_does_something() {
        let mut prompt = Prompt {
            action: "send \"hey\" to ozan in Chats".into(),
            reason: "You wrote \"ozna\". They will see it at once, and it cannot be taken back.".into(),
            can_allow_for_task: false,
            can_say_yes: true,
        };
        assert_eq!(
            question(&prompt, true),
            "Should I send hey to ozan in Chats? You wrote ozna."
        );
        prompt.reason = String::new();
        assert_eq!(
            question(&prompt, false),
            "Should I send hey to ozan in Chats? Please click to allow it."
        );
    }
}
