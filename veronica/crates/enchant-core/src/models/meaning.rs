//! Requests in other languages. The commands get turned into English, because all of Veronica's rules are in English. What you
//! want to tell somebody never does: the model can only point at which of your own words those are.

use super::picker::Ask;
use super::{fold, messages, system};
use crate::hearing::tongues::is_like_an_order;
use std::sync::LazyLock;

/// What is the same in every question.
pub static LESSON: LazyLock<String> = LazyLock::new(|| system(include_str!("meaning.txt").trim()));

/// What you said, as an English request. `literal` is a word-for-word translation, if there is one.
pub fn in_english<A: Ask>(
    said: &str,
    language: &str,
    literal: Option<&str>,
    ask: &mut A,
) -> Result<String, A::Error> {
    if let Some(name) = chat_that_says(said).filter(|_| language == "tr") {
        return Ok(format!("Open the chat with {name}"));
    }
    // It never mixes up on and off, but it says "slide down", and it translates messages as well.
    let literal = literal.map(str::trim).filter(|text| !text.is_empty());
    if let Some(place) = literal.and_then(|text| goes_into(text, said, language)) {
        return Ok(format!("Open {place}"));
    }
    if let Some(text) = literal.filter(|text| is_like_an_order("en", text) && !has_your_words(text)) {
        return Ok(text.trim_end_matches(['.', '!']).to_owned());
    }
    let prompt = prompt(said, literal);
    let pieces = pieces(said);
    let (answer, _) = ask.answer(&prompt, &grammar(&pieces, true))?;
    let command = answer.strip_prefix("Command: ").map(str::trim);
    if let Some(command) = command.filter(|command| pieces.is_empty() || !has_your_words(command)) {
        return Ok(command.trim_end_matches(['.', '!']).to_owned());
    }
    // What was translated must not go out.
    let answer = match command {
        Some(_) => ask.answer(&prompt, &grammar(&pieces, false))?.0,
        None => answer,
    };
    let own = message(&answer, said, language).or_else(|| typing(&answer, said, language));
    Ok(own.unwrap_or_else(|| said.to_owned()))
}

/// Does this English request have words in it that you want to send, type or look for?
fn has_your_words(request: &str) -> bool {
    const TELLING: &[&str] = &[
        "answer", "ask", "dm", "enter", "google", "message", "reply", "say", "search", "send", "tell",
        "text", "type", "wish", "write",
    ];
    let first = super::words(request).into_iter().next();
    first.is_some_and(|word| TELLING.contains(&word.as_str())) || messages::parse(request).is_some()
}

/// The name in "Burak yazan sohbete gir", the chat that says Burak. Translated it becomes a chat where Burak wrote something.
fn chat_that_says(said: &str) -> Option<&str> {
    const SAYS: &[&str] = &[" yazan ", " adlı ", " isimli "];
    const CHATS: &[&str] = &["chat", "dm", "konusma", "mesaj", "sohbet"];
    const OPEN: &[&str] = &["ac", "bak", "bas", "git", "gir", "tikla"];
    const BEFORE: &[&str] = &["o", "orada", "su", "surada", "ustunde", "uzerinde"];
    // "The one who wrote last" is nobody's name.
    const NOBODY: &[&str] = &["bana", "en", "ilk", "son"];
    let (name, rest) = SAYS.iter().find_map(|says| said.split_once(says))?;
    let rest = fold(rest);
    let is_chat = CHATS
        .iter()
        .any(|chat| rest.first().is_some_and(|word| word.starts_with(chat)));
    if !is_chat || !OPEN.contains(&rest.last()?.as_str()) {
        return None;
    }
    let mut name = name.trim();
    while let Some((_, more)) = name
        .split_once(' ')
        .filter(|(first, _)| BEFORE.contains(&&*fold(first).concat()))
    {
        name = more.trim();
    }
    let words = fold(name);
    let is_name = (1..=3).contains(&words.len()) && !words.iter().any(|word| NOBODY.contains(&word.as_str()));
    is_name.then_some(name)
}

/// "Enter Burak's messages" is a way to say "open" in most languages, and nothing to type.
fn goes_into(literal: &str, said: &str, language: &str) -> Option<String> {
    const PLACES: &[&str] = &[
        "account",
        "app",
        "channel",
        "chat",
        "chats",
        "conversation",
        "conversations",
        "dm",
        "dm's",
        "dms",
        "folder",
        "group",
        "home",
        "inbox",
        "menu",
        "messages",
        "page",
        "profile",
        "section",
        "settings",
        "site",
        "tab",
        "website",
    ];
    const WAYS: &[&str] = &[
        "access",
        "enter into",
        "enter",
        "get into",
        "go into",
        "go to",
        "look at",
        "open",
    ];
    let literal = literal.trim_end_matches(['.', '!']);
    let after = |way: &str| {
        let (first, rest) = literal.split_at_checked(way.len())?;
        (first.eq_ignore_ascii_case(way) && rest.starts_with(' ')).then(|| rest.trim())
    };
    // "Gir" is also the word for logging in, but then people say "giriş yap".
    let is_only_gir = language == "tr" && fold(said).last().is_some_and(|word| word == "gir");
    if let Some(rest) = after("log in to").or(after("log into")).filter(|_| is_only_gir) {
        return Some(rest.into());
    }
    let place = WAYS.iter().find_map(|way| after(way))?;
    let words: Vec<String> = place.split(' ').map(str::to_lowercase).collect();
    let with = words
        .iter()
        .position(|word| word == "with")
        .unwrap_or(words.len());
    if !PLACES.contains(&words[..with].last()?.as_str()) {
        return None;
    }
    // "Barış" is a name, and "peace" is nobody.
    let request = format!("open {place}");
    let known = fold(said);
    let is_yours = |name: &str| {
        fold(name)
            .iter()
            .all(|word| known.iter().any(|said| said.starts_with(word.as_str())))
    };
    let names = messages::parse(&request).map_or(vec![], |message| message.ways);
    names.iter().all(|(name, _)| is_yours(name)).then(|| place.into())
}

fn prompt(said: &str, literal: Option<&str>) -> String {
    let said = said.replace('\n', " ");
    let literal = literal.map_or(String::new(), |text| format!("\n({})", text.replace('\n', " ")));
    format!(
        "{}<|im_start|>user\n{said}{literal}<|im_end|>\n<|im_start|>assistant\n",
        *LESSON
    )
}

/// The answer is a command, or it points at pieces of what was said.
fn grammar(pieces: &[&str], may_be_command: bool) -> String {
    let command = r#""Command: " [A-Za-z0-9] [^\n]{0,80}"#;
    if pieces.is_empty() {
        return format!("root ::= {command}");
    }
    let quoted = |piece: &&str| format!("\"{}\"", piece.replace('\\', "\\\\").replace('"', "\\\""));
    let all: Vec<String> = pieces.iter().map(quoted).collect();
    let message = r#"("To: " piece "\nMessage: " | "Type: " | "Search: ") piece "\nIn: " ("-" | piece)"#;
    let root = if may_be_command {
        format!("{command} | {message}")
    } else {
        message.into()
    };
    format!("root ::= {root}\npiece ::= {}", all.join(" | "))
}

/// Every piece of it, from one word to another. Where people write without spaces, from one letter to another.
fn pieces(said: &str) -> Vec<&str> {
    /// More would take the model too long to read.
    const MOST_WORDS: usize = 40;
    let words: Vec<(usize, usize)> = parts(said).into_iter().take(MOST_WORDS).collect();
    let mut all: Vec<&str> = vec![];
    for (i, (from, _)) in words.iter().enumerate() {
        for (_, to) in &words[i..] {
            if !all.contains(&&said[*from..*to]) {
                all.push(&said[*from..*to]);
            }
        }
    }
    all
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    None,
    /// Latin letters and numbers.
    Latin,
    Other,
    /// Written without spaces, so each letter stands for itself.
    Dense,
}

fn kind(c: char) -> Kind {
    match c {
        '\u{0e00}'..='\u{0e7f}' | '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' => Kind::Dense,
        _ if c.is_whitespace() || c.is_ascii_punctuation() && c != '-' => Kind::None,
        '’' | '“' | '”' | '«' | '»' | '„' | '¿' | '¡' | '、' | '。' | '，' | '！' | '？' | '…' => {
            Kind::None
        }
        _ if (c as u32) < 0x250 => Kind::Latin,
        _ => Kind::Other,
    }
}

/// Where its words begin and end. "Burak에게" are two, and so are "Burak'a".
fn parts(said: &str) -> Vec<(usize, usize)> {
    let mut parts: Vec<(usize, usize)> = vec![];
    let mut before = Kind::None;
    for (at, c) in said.char_indices() {
        let (now, end) = (kind(c), at + c.len_utf8());
        match parts.last_mut() {
            _ if now == Kind::None => {}
            Some(part) if now == before && now != Kind::Dense => part.1 = end,
            _ => parts.push((at, end)),
        }
        before = now;
    }
    parts
}

/// As Veronica understands it: Write "geç kalacağım" to Burak on Instagram
fn message(answer: &str, said: &str, language: &str) -> Option<String> {
    let mut lines = answer.lines();
    let to = lines.next()?.strip_prefix("To: ")?.trim();
    let mut text = lines.next()?.strip_prefix("Message: ")?.trim();
    let place = lines
        .next()
        .and_then(|line| line.strip_prefix("In: "))
        .unwrap_or("-")
        .trim();
    // Only the word for "write" is no message. Then it is what comes before that.
    if without_telling(&format!(" {text}"), language).is_empty() {
        text = said;
    }
    let mut before = None;
    // The name is not a part of it, and neither is what comes before that.
    if let Some(at) = text.find(to) {
        // "Instagram'da Burak'a"
        before = text[..at]
            .trim()
            .split_once(['\'', '’'])
            .filter(|(_, ending)| !ending.contains(' '));
        let after = &text[at + to.len()..];
        // "Burak'a"
        let ending = after.starts_with(['\'', '’']);
        let after = if ending {
            after.split_once(' ').map_or("", |(_, rest)| rest)
        } else {
            after
        };
        text = after.trim();
    }
    let text = without_telling(text, language).replace('"', "'");
    if text.is_empty() || to.is_empty() {
        return None;
    }
    let place = match (place, before) {
        ("-", Some((place, _))) => format!(" on {place}"),
        ("-", None) => String::new(),
        (place, _) if place == to => String::new(),
        (place, _) => format!(" on {place}"),
    };
    Some(format!("Write \"{text}\" to {to}{place}"))
}

/// The same for something that you want to type or look for: Search for "roten Schuhen"
fn typing(answer: &str, said: &str, language: &str) -> Option<String> {
    let mut lines = answer.lines();
    let first = lines.next()?;
    let (verb, text) = match first.strip_prefix("Type: ") {
        Some(text) => ("Type", text),
        None => ("Search for", first.strip_prefix("Search: ")?),
    };
    let text = without_telling(text.trim(), language);
    // All of it is what you said, and not what you want to have typed.
    if text == said.trim() {
        return None;
    }
    let place = lines
        .next()
        .and_then(|line| line.strip_prefix("In: "))
        .unwrap_or("-")
        .trim();
    let place = if place == "-" {
        String::new()
    } else {
        format!(" in {place}")
    };
    Some(format!("{verb} \"{}\"{place}", text.replace('"', "'")))
}

/// Without the words that only say that this is a message: "... diye yaz", "que ...".
fn without_telling<'a>(text: &'a str, language: &str) -> &'a str {
    let (before, after): (&[&str], &[&str]) = match language {
        "tr" => (
            &[],
            &[
                " diye mesaj at",
                " diye mesaj gönder",
                " diye yaz",
                " diye gönder",
                " diye söyle",
                " yaz",
                " gönder",
                " söyle",
            ],
        ),
        "es" | "fr" | "pt" | "ca" => (&["que "], &[]),
        "it" => (&["che "], &[]),
        "de" => (&["dass "], &[]),
        "nl" => (&["dat "], &[]),
        "sv" | "nb" | "da" => (&["att ", "at "], &[]),
        "ru" => (&["что "], &[]),
        "pl" => (&["że "], &[]),
        "ja" => (
            &[],
            &["と送って", "と書いて", "と伝えて", "と言って", "って送って"],
        ),
        "ko" => (
            &[],
            &[
                "이라고 써 줘",
                "라고 써 줘",
                "이라고 보내 줘",
                "라고 보내 줘",
                "고 보내 줘",
                "이라고 전해 줘",
                "라고 전해 줘",
            ],
        ),
        _ => (&[], &[]),
    };
    let text = before
        .iter()
        .find_map(|word| text.strip_prefix(word))
        .unwrap_or(text);
    after
        .iter()
        .find_map(|word| text.strip_suffix(word))
        .unwrap_or(text)
        .trim()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// A model with these answers. Keeps what it was asked.
    #[derive(Default)]
    struct Says {
        answers: VecDeque<&'static str>,
        asked: Vec<(String, String)>,
    }
    impl Ask for Says {
        type Error = ();
        fn answer(&mut self, prompt: &str, grammar: &str) -> Result<(String, f64), ()> {
            self.asked.push((prompt.into(), grammar.into()));
            Ok((self.answers.pop_front().ok_or(())?.into(), 1.0))
        }
        fn sure(&mut self, _: &str) -> Result<f64, ()> {
            Err(())
        }
    }
    fn hears(language: &str, said: &str, literal: Option<&str>, answers: &[&'static str]) -> (String, Says) {
        let mut says = Says {
            answers: answers.iter().copied().collect(),
            asked: vec![],
        };
        (in_english(said, language, literal, &mut says).unwrap(), says)
    }

    #[test]
    fn a_literal_translation_that_is_an_order_is_enough() {
        for (literal, english) in [
            ("Turn off dark mode.", "Turn off dark mode"),
            ("Scroll up", "Scroll up"),
            ("How long does delivery take?", "How long does delivery take?"),
        ] {
            let (request, says) = hears("tr", "…", Some(literal), &[]);
            assert_eq!((request.as_str(), says.asked.len()), (english, 0));
        }
    }

    #[test]
    fn the_model_helps_with_the_rest() {
        let (request, says) = hears(
            "tr",
            "Biraz aşağı kaydır",
            Some("Slide down a little"),
            &["Command: Scroll down a little."],
        );
        assert_eq!(request, "Scroll down a little");
        assert!(
            says.asked[0]
                .0
                .ends_with("Biraz aşağı kaydır\n(Slide down a little)<|im_end|>\n<|im_start|>assistant\n")
        );
        let (request, says) = hears("el", "Άνοιξε το Safari", None, &["Command: Open Safari"]);
        assert_eq!(request, "Open Safari");
        assert!(
            says.asked[0]
                .0
                .ends_with("Άνοιξε το Safari<|im_end|>\n<|im_start|>assistant\n")
        );
    }

    #[test]
    fn messages_stay_in_your_words() {
        let message = "To: Burak\nMessage: geç kalacağım yaz\nIn: -";
        let (request, _) = hears(
            "tr",
            "Burak'a geç kalacağım yaz",
            Some("Write to Burak that I will be late"),
            &[message],
        );
        assert_eq!(request, "Write \"geç kalacağım\" to Burak");
        let (request, _) = hears(
            "es",
            "Dile a Ozan que ya voy",
            None,
            &["To: Ozan\nMessage: que ya voy\nIn: -"],
        );
        assert_eq!(request, "Write \"ya voy\" to Ozan");
        // "Yaz" only means "write".
        let wrong = "To: Burak\nMessage: yaz\nIn: -";
        let (request, _) = hears("tr", "Burak'a geç kalacağım yaz", None, &[wrong]);
        assert_eq!(request, "Write \"geç kalacağım\" to Burak");
        let (request, _) = hears(
            "tr",
            "Instagram'da Burak'a naber yaz",
            None,
            &["To: Burak\nMessage: Instagram'da Burak'a naber yaz\nIn: -"],
        );
        assert_eq!(request, "Write \"naber\" to Burak on Instagram");
        let parsed = messages::parse(&request).unwrap();
        assert_eq!(
            (parsed.ways, parsed.place),
            (vec![("Burak".into(), "naber".into())], Some("Instagram".into()))
        );
    }

    #[test]
    fn what_you_type_or_search_stays_in_your_words() {
        let (request, says) = hears("es", "Escribe hola", Some("Type hello"), &["Type: hola\nIn: -"]);
        assert_eq!((request.as_str(), says.asked.len()), ("Type \"hola\"", 1));
        let (request, _) = hears(
            "de",
            "Such nach roten Schuhen",
            Some("Search for red shoes"),
            &["Search: roten Schuhen\nIn: -"],
        );
        assert_eq!(request, "Search for \"roten Schuhen\"");
        let typed = "Type: Marta\nIn: isim alanı";
        let (request, _) = hears(
            "tr",
            "İsim alanı kısmına Marta yaz",
            Some("Type Marta in the name field"),
            &[typed],
        );
        assert_eq!(request, "Type \"Marta\" in isim alanı");
        // A translated text must not be typed either.
        let answers = ["Command: Search for red shoes", "Search: roten Schuhen\nIn: -"];
        let (request, _) = hears("de", "Such nach roten Schuhen", None, &answers);
        assert_eq!(request, "Search for \"roten Schuhen\"");
    }

    #[test]
    fn a_translated_message_is_asked_for_again() {
        let answers = [
            "Command: Tell Burak that I'm late",
            "To: Burak\nMessage: ich komme später\nIn: -",
        ];
        let (request, says) = hears("de", "Sag Burak ich komme später", None, &answers);
        assert_eq!(request, "Write \"ich komme später\" to Burak");
        assert!(says.asked[0].1.contains("Command"));
        assert!(
            !says.asked[1].1.contains("Command"),
            "this time it can only point at words"
        );
    }

    #[test]
    fn it_can_only_point_at_your_words() {
        assert_eq!(
            pieces("Burak'a selam yaz"),
            [
                "Burak",
                "Burak'a",
                "Burak'a selam",
                "Burak'a selam yaz",
                "a",
                "a selam",
                "a selam yaz",
                "selam",
                "selam yaz",
                "yaz",
            ]
        );
        assert!(pieces("Burakに今行く").contains(&"今行く"));
        assert!(pieces("Burak에게 안녕").contains(&"Burak"));
        let grammar = grammar(&pieces("a \"b\\"), true);
        assert!(!grammar.contains("\"\""), "{grammar}");
        assert_eq!(pieces("?!"), Vec::<&str>::new());
        let long = "wort ".repeat(500);
        assert!(pieces(&long).len() < 1000);
    }

    #[test]
    fn going_into_something_is_not_typing_it() {
        for (language, said, literal, english) in [
            (
                "tr",
                "Burak'ın mesajlarına gir",
                "Enter Burak's messages",
                "Open Burak's messages",
            ),
            (
                "tr",
                "Instagram DM'lerime gir",
                "Enter my Instagram DMs",
                "Open my Instagram DMs",
            ),
            ("tr", "DM'lere gir", "Enter into DM's", "Open DM's"),
            ("tr", "Ayarlara gir", "Enter the settings.", "Open the settings"),
            (
                "tr",
                "Burak'ın mesajlarına bak",
                "Look at Burak's messages",
                "Open Burak's messages",
            ),
            (
                "tr",
                "Burak'la olan sohbeti aç",
                "Open the conversation with Burak",
                "Open the conversation with Burak",
            ),
            ("tr", "Instagram'a gir", "Log in to Instagram", "Open Instagram"),
            ("tr", "Profilime gir", "Log in to my profile", "Open my profile"),
            (
                "de",
                "Geh in Buraks Nachrichten",
                "Go to Burak's messages",
                "Open Burak's messages",
            ),
            (
                "es",
                "Entra en los mensajes de Burak",
                "Enter Burak's messages",
                "Open Burak's messages",
            ),
        ] {
            let (request, says) = hears(language, said, Some(literal), &[]);
            assert_eq!((request.as_str(), says.asked.len()), (english, 0), "{said}");
        }
    }

    #[test]
    fn the_chat_that_says_a_name_is_the_chat_with_them() {
        // However it was translated. "Yazan" also means "who writes" and "written".
        for (said, name) in [
            ("Burak yazan chat'e gir", "Burak"),
            ("Burak yazan chat 'e gir", "Burak"),
            ("Hana Demir yazan sohbete gir", "Hana Demir"),
            ("şu Barış yazan sohbeti aç", "Barış"),
            ("Üstünde Burak yazan mesaja tıkla", "Burak"),
            ("Barış adlı sohbete gir", "Barış"),
        ] {
            for literal in [
                None,
                Some("Type Peace"),
                Some("Open the chat with the written message"),
            ] {
                let (request, says) = hears("tr", said, literal, &[]);
                assert_eq!(
                    (request, says.asked.len()),
                    (format!("Open the chat with {name}"), 0),
                    "{said}"
                );
            }
        }
        // Something to write or read, no name, and no Turkish.
        for (language, said) in [
            ("tr", "Burak'a adres yazan sohbeti gönder"),
            ("tr", "Burak yazan sohbeti oku"),
            ("tr", "En son yazan sohbete gir"),
            ("tr", "yazan sohbete gir"),
            ("tr", "Dün gece bana uzun uzun yazan sohbete gir"),
            ("de", "Burak yazan chat'e gir"),
        ] {
            assert_eq!(
                hears(language, said, None, &["Command: scroll down"]).0,
                "scroll down",
                "{said}"
            );
        }
    }

    #[test]
    fn only_a_place_can_be_gone_into() {
        // A name that was translated, or that has more to it, is a question for the model.
        for (said, literal) in [
            ("Barış'ın mesajlarına gir", "Enter the messages of peace"),
            ("Barış'ın mesajlarına gir", "Enter Peace's messages"),
            ("Şifremi gir", "Enter my password"),
            ("Hesabıma giriş yap", "Log in to my account"),
        ] {
            let (request, says) = hears("tr", said, Some(literal), &["Command: Open it"]);
            assert_eq!((request.as_str(), says.asked.len()), ("Open it", 1), "{said}");
        }
    }

    #[test]
    fn the_word_for_typing_is_not_typed() {
        let typed = |said, answer| hears("tr", said, None, &[answer]).0;
        assert_eq!(
            typed("merhaba yaz", "Type: merhaba yaz\nIn: -"),
            "Type \"merhaba\""
        );
        // The whole order is never what you want to have typed.
        let all = "Type: Burak'ın mesajlarına gir\nIn: -";
        assert_eq!(typed("Burak'ın mesajlarına gir", all), "Burak'ın mesajlarına gir");
    }
}
