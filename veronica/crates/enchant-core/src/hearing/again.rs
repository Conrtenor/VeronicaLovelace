//! What macOS hears is quick, but it gets many words wrong in a real room. A better model hears each request again once you
//! have paused. This decides which of the two is right. Stop, yes, no and "send it" stay with macOS alone, because those have
//! rules of their own.

use super::tongues::is_like_an_order;
use super::{GREETINGS, NAMES, Request, bare, called, sends, tidy, words};
use crate::models::{fold, typos::distance};

/// What the better model wrote down in one language.
#[derive(Debug, Clone, PartialEq)]
pub struct Listened {
    /// Two letters, like "en".
    pub language: String,
    pub text: String,
    /// From 0 to 1.
    pub sure: f64,
}

/// If it is less sure than this, macOS is right more often.
const SURE: f64 = 0.9;

/// The request, after both have heard it. `first` is what macOS made of it, and `names` are those that the model was told.
pub fn settle(first: Option<Request>, listened: &[Listened], names: &[String]) -> Option<Request> {
    let good = listened
        .iter()
        .filter(|one| one.sure >= SURE && !recites(&one.text, names));
    // It writes the same words down in each language, so macOS knows better which one it was.
    let best = good.max_by(|a, b| {
        let same = |one: &Listened| first.as_ref().is_some_and(|first| first.language == one.language);
        same(a).cmp(&same(b)).then(a.sure.total_cmp(&b.sure))
    });
    let Some(best) = best else {
        return first;
    };
    let text = tidy(bare(without_name(&best.text)));
    // Where macOS heard nothing there may only have been a noise, and then the model makes something up.
    if text.is_empty() || first.is_none() && !is_like_an_order(&best.language, &text) {
        return first;
    }
    // Nothing goes out because one of them misheard you.
    let sent = first
        .as_ref()
        .is_some_and(|first| sends(&first.language, &first.text));
    if sends(&best.language, &text) && !sent {
        return first;
    }
    Some(Request {
        text,
        language: best.language.clone(),
    })
}

/// If it understands nothing, it sometimes reads out the names that it was told.
fn recites(text: &str, names: &[String]) -> bool {
    let parts: Vec<Vec<String>> = text
        .split(',')
        .map(fold)
        .filter(|part| !part.is_empty())
        .collect();
    let is_name = |part: &Vec<String>| names.iter().any(|name| fold(name) == *part);
    parts.len() > 2 && parts.iter().all(is_name)
}

/// Without "Hey Veronica", also if that became "Hey, Melonica".
fn without_name(text: &str) -> &str {
    if let Some(rest) = called(text, true) {
        return rest;
    }
    let words = words(text);
    match &words[..] {
        [(_, hey), (_, name), rest @ ..] if GREETINGS.contains(&hey.as_str()) && sounds_like_it(name) => {
            rest.first().map_or("", |(at, _)| &text[*at..])
        }
        _ => text,
    }
}

fn sounds_like_it(word: &str) -> bool {
    let word: Vec<char> = word.chars().collect();
    let near = |name: &&str| distance(&word, &name.chars().collect::<Vec<char>>()) <= 2;
    NAMES.iter().any(near)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(language: &str, text: &str, sure: f64) -> Listened {
        Listened {
            language: language.into(),
            text: text.into(),
            sure,
        }
    }
    fn request(language: &str, text: &str) -> Request {
        Request {
            text: text.into(),
            language: language.into(),
        }
    }
    fn names() -> Vec<String> {
        ["Burak", "Ozan", "Instagram", "Search"]
            .map(str::to_owned)
            .to_vec()
    }
    /// What it does if macOS heard `first`.
    fn hears(first: &str, listened: &[Listened]) -> String {
        let first = (!first.is_empty()).then(|| request("en", first));
        settle(first, listened, &names())
            .map_or(String::new(), |best| format!("{} {}", best.language, best.text))
    }

    #[test]
    fn the_better_model_wins_if_it_is_sure() {
        let both = [
            one("en", "Text the guy who is looking for a shirt.", 0.97),
            one("tr", "Tekst de gay hu is", 0.4),
        ];
        assert_eq!(
            hears("Tense looking for a shirt", &both),
            "en Text the guy who is looking for a shirt"
        );
        let turkish = [
            one("en", "Burak massage are in a gear", 0.5),
            one("tr", "Burak'ın mesajlarına gir.", 0.98),
        ];
        assert_eq!(hears("Barack massage", &turkish), "tr Burak'ın mesajlarına gir");
    }

    #[test]
    fn macos_knows_better_which_language_it_was() {
        let all = [
            one("en", "Text Lea Brand. Good morning.", 0.95),
            one("tr", "Text Lea Brand. Good morning.", 0.94),
            one("de", "Text Lea Brandt. Good morning.", 0.96),
        ];
        assert_eq!(
            hears("Text Lea good morning", &all),
            "en Text Lea Brand. Good morning"
        );
        // Not if it makes no sense in that language.
        let turkish = [one("en", "In a gear", 0.7), one("tr", "İçine gir.", 0.92)];
        assert_eq!(hears("Itching a gear", &turkish), "tr İçine gir");
    }

    #[test]
    fn if_it_is_not_sure_macos_is_right() {
        assert_eq!(
            hears("Stop the music", &[one("en", "Store the mosaic.", 0.79)]),
            "en Stop the music"
        );
        assert_eq!(
            hears("Open Safari", &[]),
            "en Open Safari",
            "the model is not there"
        );
        assert_eq!(hears("Open Safari", &[one("en", " ", 1.0)]), "en Open Safari");
    }

    #[test]
    fn names_that_it_only_reads_out_were_not_said() {
        let recited = one("tr", "Burak, Ozan, Instagram, Search", 0.99);
        assert_eq!(
            hears("Text Burak see you", std::slice::from_ref(&recited)),
            "en Text Burak see you"
        );
        let other = one("en", "Text Burak see you tomorrow", 0.93);
        assert_eq!(
            hears("Text Burak see you", &[recited, other]),
            "en Text Burak see you tomorrow"
        );
        // One or two names can be all you said.
        assert_eq!(
            hears("Barack", &[one("en", "Burak, Ozan.", 0.99)]),
            "en Burak, Ozan"
        );
    }

    #[test]
    fn leaves_out_its_name() {
        for (heard, meant) in [
            ("Hey Veronica, open Spotify.", "en open Spotify"),
            ("Hey, Melonica, open Spotify.", "en open Spotify"),
            ("Veronica, scroll down", "en scroll down"),
            ("Text Veronica hello", "en Text Veronica hello"),
            ("Hey Annika, open Spotify", "en Hey Annika, open Spotify"),
        ] {
            assert_eq!(
                hears("open the Spotify", &[one("en", heard, 0.95)]),
                meant,
                "{heard}"
            );
        }
        // Then there is nothing new in it.
        assert_eq!(
            hears("open Spotify", &[one("en", "Hey Veronica.", 0.95)]),
            "en open Spotify"
        );
    }

    #[test]
    fn a_noise_is_no_request() {
        assert_eq!(hears("", &[one("en", "Safari.", 0.99)]), "");
        assert_eq!(hears("", &[one("en", "Thank you.", 0.99)]), "");
        assert_eq!(
            hears("", &[one("en", "Go into Burak's messages.", 0.95)]),
            "en Go into Burak's messages"
        );
        assert_eq!(
            hears("", &[one("tr", "Biraz aşağı kaydır.", 0.95)]),
            "tr Biraz aşağı kaydır"
        );
        assert_eq!(hears("", &[one("en", "Go into Burak's messages.", 0.6)]), "");
    }

    #[test]
    fn it_can_stop_a_send_it_but_never_make_one() {
        assert_eq!(hears("Sandals", &[one("en", "Send it.", 0.99)]), "en Sandals");
        assert_eq!(
            hears("Gone there", &[one("tr", "Gönder.", 0.99)]),
            "en Gone there"
        );
        assert_eq!(hears("", &[one("en", "Send it", 0.99)]), "");
        assert_eq!(hears("Send it", &[one("en", "Send it.", 0.99)]), "en Send it");
        assert_eq!(
            hears("Send it", &[one("en", "Do not send it.", 0.95)]),
            "en Do not send it"
        );
    }
}
