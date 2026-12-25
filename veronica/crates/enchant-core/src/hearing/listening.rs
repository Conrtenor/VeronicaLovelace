//! Once you have called Veronica it goes on listening until you tell it not to. Then nobody says its name any more, so this
//! tells what is meant for it from what you say to others.

use super::tongues::is_like_an_order;
use super::{Order, Request, is_its_name, never_mind};
use crate::models::{fold, orders};

/// "Stop listening" and the like, in every language that macOS can hear.
#[rustfmt::skip]
const ENOUGH: &[(&str, &[&str])] = &[
    ("ar", &["توقف عن الاستماع"]),
    ("ca", &["deixa d'escoltar"]),
    ("cs", &["přestaň poslouchat"]),
    ("da", &["stop med at lytte"]),
    ("de", &["hör auf zuzuhören", "nicht mehr zuhören", "tschüss"]),
    ("el", &["σταμάτα να ακούς"]),
    ("en", &[
        "stop listening", "stop listening to me", "quit listening", "close", "close yourself", "close listening",
        "close your listening", "close the bar", "close the microphone", "close your microphone", "turn off the microphone",
        "turn off your microphone", "turn the microphone off", "turn your microphone off", "go to sleep", "sleep", "goodbye",
        "good bye", "bye", "bye bye", "good night", "that's all", "that is all", "that will be all", "that'll be all", "go away",
    ]),
    ("es", &["deja de escuchar", "adiós"]),
    ("fi", &["lopeta kuuntelu", "lopeta kuunteleminen"]),
    ("fr", &["arrête d'écouter", "au revoir"]),
    ("he", &["תפסיקי להקשיב", "תפסיק להקשיב"]),
    ("hi", &["सुनना बंद करो"]),
    ("hr", &["prestani slušati"]),
    ("hu", &["ne figyelj tovább", "hagyd abba a hallgatást"]),
    ("id", &["berhenti mendengarkan"]),
    ("it", &["smetti di ascoltare", "arrivederci"]),
    ("ja", &["聞くのをやめて"]),
    ("ko", &["그만 들어", "듣지 마"]),
    ("ms", &["berhenti mendengar"]),
    ("nb", &["slutt å lytte"]),
    ("nl", &["stop met luisteren", "tot ziens"]),
    ("pl", &["przestań słuchać", "do widzenia"]),
    ("pt", &["para de ouvir", "pare de ouvir", "tchau"]),
    ("ro", &["nu mai asculta"]),
    ("ru", &["перестань слушать", "хватит слушать"]),
    ("sk", &["prestaň počúvať"]),
    ("sv", &["sluta lyssna"]),
    ("th", &["หยุดฟัง"]),
    ("tr", &[
        "dinlemeyi bırak", "dinlemeyi kapat", "dinlemeyi durdur", "dinlemeyi kes", "artık dinleme", "beni dinleme", "dinleme",
        "kapat", "kapan", "kendini kapat", "mikrofonu kapat", "mikrofonunu kapat", "uyu", "uyuyabilirsin", "görüşürüz",
        "hoşça kal", "güle güle", "bu kadar", "iyi geceler",
    ]),
    ("uk", &["перестань слухати"]),
    ("vi", &["ngừng nghe"]),
    ("yue", &["唔好再聽"]),
    ("zh", &["停止聆听", "别听了"]),
];

/// What people say around an order.
#[rustfmt::skip]
const POLITE: &[&str] = &[
    "alright", "also", "and", "canim", "hadi", "hey", "just", "lutfen", "now", "ok", "okay", "peki", "please", "simdi", "so",
    "tamam", "tesekkurler", "thank you", "thanks", "then", "well", "yeah", "yes", "you can", "you may",
];
/// "Could you open it" is an order as well.
const ASKING: &[&str] = &[
    "can you",
    "could you",
    "i need you to",
    "i want to",
    "i want you to",
    "i would like to",
    "i would like you to",
    "i'd like to",
    "i'd like you to",
    "let's",
    "will you",
    "would you",
];
/// Questions begin with these.
#[rustfmt::skip]
const QUESTIONS: &[&str] = &[
    "are", "can", "could", "did", "do", "does", "has", "have", "how", "how's", "is", "should", "was", "were", "what", "what's",
    "when", "where", "where's", "which", "who", "who's", "whose", "why", "will",
];
/// Not only verbs tell it what to do.
const MORE: &[&str] = &[
    "again", "back", "bigger", "down", "faster", "forward", "more", "next", "previous", "slower", "smaller",
    "up",
];
/// "A little slower" is an order too, if there is nothing else in it.
const HOW_MUCH: &[&str] = &[
    "a", "bit", "even", "little", "lot", "much", "once", "one", "the", "time", "two",
];
const TURKISH_MORE: &[&str] = &[
    "asagi", "daha", "geri", "ileri", "onceki", "sonraki", "tekrar", "yukari",
];

/// Verbs with which people begin when they talk about something else.
const TALK: &[&str] = &[
    "end",
    "fast",
    "fine",
    "like",
    "order",
    "play it cool",
    "plan",
    "say",
    "try",
    "want",
];

/// Turkish verbs come last. The ones that `tongues` knows count as well.
#[rustfmt::skip]
const TURKISH: &[&str] = &[
    "al", "at", "ayarla", "azalt", "artir", "arttir", "basla", "begen", "birak", "bitir", "buyut", "cevapla", "cik", "degistir",
    "devam", "dinle", "dinlet", "doldur", "durdur", "duzenle", "et", "gec", "getir", "goruntule", "hatirlat", "isaretle", "izle",
    "kaldir", "kaydet", "kapa", "kis", "kopyala", "kucult", "onayla", "paylas", "reddet", "sirala", "sor", "tasi", "takip",
    "temizle", "ver", "yanitla", "yap", "yapistir", "yenile", "yukle", "yukselt",
];
const TURKISH_QUESTIONS: &[&str] = &[
    "hangi", "hangisi", "kac", "kim", "kimin", "mi", "mu", "nasil", "ne", "neden", "neler", "nerede",
    "nereye", "nedir", "niye",
];
/// "Açar mısın", "açabilir misin", "açsana"
const TURKISH_ENDINGS: &[&str] = &[
    "", "abilir", "ar", "ebilir", "er", "in", "ir", "r", "sana", "sene", "un", "ur", "yabilir", "yebilir",
];

/// Without politeness and its name on both sides, in small letters.
fn bare(text: &str) -> String {
    let words = fold(text);
    let mut words: Vec<&str> = words.iter().map(String::as_str).collect();
    words.retain(|word| !is_its_name(word));
    let mut text = words.join(" ");
    loop {
        let first = POLITE
            .iter()
            .find_map(|word| text.strip_prefix(word)?.strip_prefix(' '));
        let last = || {
            POLITE
                .iter()
                .find_map(|word| text.strip_suffix(word)?.strip_suffix(' '))
        };
        let Some(rest) = first.or_else(last) else {
            return text;
        };
        text = rest.to_owned();
    }
}

/// Does this end the listening?
pub fn enough(language: &str, text: &str) -> bool {
    let said = bare(text);
    let phrases = ENOUGH.iter().find(|(code, _)| *code == language);
    let is_said = |phrase: &&str| fold(phrase).concat() == said.replace(' ', "");
    !said.is_empty() && phrases.is_some_and(|(_, phrases)| phrases.iter().any(is_said))
}

/// Is this said to a computer? Nobody else in the room gets orders like these all the time. Whoever begins with its name is
/// always right.
pub fn is_for_it(request: &Request) -> bool {
    let said = bare(&request.text);
    match request.language.as_str() {
        "en" => {
            let asked = ASKING
                .iter()
                .find_map(|asking| said.strip_prefix(asking)?.strip_prefix(' '));
            let said = asked.map_or(said.clone(), bare);
            let first = said.split(' ').next().unwrap_or_default();
            let is_one = |all: &[&str]| all.contains(&first);
            let is_more = said
                .split(' ')
                .all(|word| MORE.contains(&word) || HOW_MUCH.contains(&word))
                && said.split(' ').any(|word| MORE.contains(&word));
            is_more
                || is_one(MORE)
                || is_one(QUESTIONS) && said.contains(' ')
                || orders::is_verb(first) && !is_one(TALK)
        }
        "tr" => {
            let words: Vec<&str> = said.split(' ').collect();
            let is_polite = |word: &&&str| !["misin", "musun", "misiniz", "musunuz"].contains(*word);
            let last = words.iter().rfind(is_polite).copied().unwrap_or_default();
            let is_verb = TURKISH_ENDINGS.iter().any(|end| {
                let verb = last.strip_suffix(end).unwrap_or_default();
                TURKISH.contains(&verb) || is_like_an_order("tr", verb)
            });
            let is_more = words.len() < 4 && words.iter().any(|word| TURKISH_MORE.contains(word));
            is_verb || is_more || words.len() > 1 && words.iter().any(|word| TURKISH_QUESTIONS.contains(word))
        }
        // It does not know enough words of the others. Better once too often than not at all.
        "ja" | "ko" | "th" | "yue" | "zh" => said.chars().count() > 3,
        _ => said.contains(' '),
    }
}

/// What to do with a sentence, after both models have heard it. `is_certain` if you said its name or have just opened the bar.
pub fn meant(request: Request, is_certain: bool) -> Option<Order> {
    if enough(&request.language, &request.text) {
        Some(Order::Sleep)
    } else if never_mind(&request.language, &request.text) {
        Some(Order::Close)
    } else {
        (is_certain || is_for_it(&request)).then_some(Order::Do(request))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is(language: &str, text: &str) -> bool {
        is_for_it(&Request {
            text: text.into(),
            language: language.into(),
        })
    }

    #[test]
    fn knows_when_you_have_had_enough() {
        for (language, text) in [
            ("en", "Stop listening."),
            ("en", "Okay Veronica, stop listening please"),
            ("en", "You can stop listening now"),
            ("en", "Thank you, that's all"),
            ("en", "Close"),
            ("en", "Goodbye, Veronica!"),
            ("tr", "Dinlemeyi bırak"),
            ("tr", "Tamam Veronica, dinlemeyi kapat"),
            ("tr", "Artık dinleme"),
            ("tr", "Görüşürüz"),
            ("de", "Hör auf zuzuhören"),
            ("ja", "聞くのをやめて"),
        ] {
            assert!(enough(language, text), "{language}: {text}");
        }
        for (language, text) in [
            ("en", "Close the window"),
            ("en", "Stop"),
            ("en", "Stop the music"),
            ("en", "Text Ozan goodbye"),
            ("en", "Okay"),
            ("en", "Please"),
            ("en", ""),
            ("tr", "Pencereyi kapat"),
            ("tr", "Dur"),
            ("tr", "Bu kadar uzun olanı aç"),
            ("de", "Tschüss sagen"),
        ] {
            assert!(!enough(language, text), "{language}: {text}");
        }
    }

    #[test]
    fn tells_orders_from_other_talk() {
        for (language, text) in [
            ("en", "Open Safari"),
            ("en", "Now go back"),
            ("en", "Okay, and then click on the first one"),
            ("en", "Can you scroll down a little?"),
            ("en", "Could you please read the last message"),
            ("en", "I want you to open the settings"),
            ("en", "What does it cost?"),
            ("en", "How long does delivery take"),
            ("en", "Is there a cheaper one?"),
            ("en", "What's the weather tomorrow"),
            ("en", "Text Ozan I will be late"),
            ("en", "Next page"),
            ("en", "More"),
            ("en", "A little more"),
            ("en", "A bit slower please"),
            ("en", "One more time"),
            ("en", "The next one"),
            ("tr", "Biraz daha"),
            ("tr", "Bir daha"),
            ("tr", "Daha yavaş"),
            ("tr", "Geri"),
            ("tr", "Sonraki sayfa"),
            ("tr", "Safari'yi aç"),
            ("tr", "Bu kaç lira"),
            ("tr", "Biraz aşağı kaydır lütfen"),
            ("tr", "Son mesajı okur musun"),
            ("tr", "Ayarları açabilir misin?"),
            ("tr", "Ozan'a mesaj at"),
            ("tr", "Indirimi iptal et"),
            ("tr", "Kargo ne zaman gelir"),
            ("de", "Lies die letzte Nachricht"),
            ("ja", "サファリを開いて"),
        ] {
            assert!(is(language, text), "{language}: {text}");
        }
        for (language, text) in [
            ("en", "Yeah I told him the same thing yesterday"),
            ("en", "Dinner is almost ready"),
            ("en", "Okay"),
            ("en", "I think we should leave at eight"),
            ("en", "No way"),
            ("en", "He is back"),
            ("en", "A little more salt would be nice in this"),
            ("tr", "Bir daha oraya asla gitmem"),
            ("en", "He was so funny"),
            ("en", "Thank you"),
            ("tr", "Ben dün oraya gittim"),
            ("tr", "Yemek hazır"),
            ("tr", "Tamam canım"),
            ("tr", "Çok güzel olmuş"),
            ("de", "Danke"),
        ] {
            assert!(!is(language, text), "{language}: {text}");
        }
    }

    #[test]
    fn decides_once_both_have_heard_it() {
        let meant = |text: &str, is_certain| {
            let request = Request {
                text: text.into(),
                language: "en".into(),
            };
            meant(request, is_certain)
        };
        assert!(matches!(meant("open Safari", false), Some(Order::Do(_))));
        assert_eq!(meant("dinner is ready", false), None);
        assert!(matches!(meant("dinner is ready", true), Some(Order::Do(_))));
        assert_eq!(meant("stop listening", false), Some(Order::Sleep));
        assert_eq!(meant("never mind", true), Some(Order::Close));
        assert!(matches!(meant("stop the music", false), Some(Order::Do(_))));
    }
}
