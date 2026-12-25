//! "Stop", "yes", "no" and "never mind" in every language that macOS can hear. These are fixed words and no job for a model:
//! one of them took "Dur" for "Close", and another "Para" for "Search".

use crate::models::fold;

struct Tongue {
    /// Two or three letters, as macOS calls it.
    code: &'static str,
    stop: &'static [&'static str],
    yes: &'static [&'static str],
    /// A sentence that begins with one of these is never a yes.
    no: &'static [&'static str],
    never_mind: &'static [&'static str],
}

macro_rules! tongues {
    ($($code:literal: $stop:tt $yes:tt $no:tt $never:tt)*) => {
        &[$(Tongue { code: $code, stop: &$stop, yes: &$yes, no: &$no, never_mind: &$never }),*]
    };
}

/// English is not here, because it has rules of its own.
#[rustfmt::skip]
const TONGUES: &[Tongue] = tongues! {
    "ar": ["توقف", "قف", "أوقف", "إلغاء"] ["نعم", "أجل", "موافق", "حسنا"] ["لا"] ["انس الأمر", "لا شيء"]
    "ca": ["atura", "atura't", "para", "prou", "cancel·la"] ["sí", "d'acord", "endavant", "envia"] ["no"] ["deixa-ho", "res"]
    "cs": ["stop", "zastav", "přestaň", "zruš to"] ["ano", "jo", "dobře", "pošli to"] ["ne", "neposílej"] ["nech to být", "nic"]
    "da": ["stop", "stands", "hold op", "annuller"] ["ja", "okay", "send den"] ["nej", "ikke"] ["glem det", "ingenting"]
    "de": ["stopp", "stop", "halt", "anhalten", "aufhören", "hör auf", "abbrechen"] ["ja", "jawohl", "okay", "gerne", "mach das", "senden", "ja senden"] ["nein", "nee", "nicht"] ["vergiss es", "egal", "nichts"]
    "el": ["σταμάτα", "στοπ", "άκυρο", "ακύρωση"] ["ναι", "εντάξει", "στείλε το"] ["όχι", "μη", "μην"] ["ξέχασέ το", "τίποτα"]
    "es": ["para", "parar", "detente", "alto", "stop", "basta", "cancela", "cancelar"] ["sí", "vale", "claro", "de acuerdo", "adelante", "envíalo", "sí envíalo"] ["no"] ["olvídalo", "nada", "da igual"]
    "fi": ["seis", "stop", "lopeta", "pysähdy", "peruuta"] ["kyllä", "joo", "okei", "lähetä"] ["ei", "älä"] ["unohda se", "ei mitään"]
    "fr": ["arrête", "arrêtez", "stop", "stoppe", "annule"] ["oui", "ouais", "ok", "d'accord", "vas-y", "envoie", "oui envoie"] ["non", "pas"] ["laisse tomber", "oublie", "rien"]
    "he": ["עצור", "תעצור", "די", "בטל"] ["כן", "בסדר", "שלח"] ["לא", "אל"] ["לא משנה", "עזוב"]
    "hi": ["रुको", "रुक जाओ", "रुक", "स्टॉप"] ["हाँ", "हां", "ठीक है", "भेज दो"] ["नहीं", "मत"] ["रहने दो", "कुछ नहीं"]
    "hr": ["stop", "stani", "prestani", "odustani"] ["da", "može", "u redu", "pošalji"] ["ne", "nemoj"] ["zaboravi", "ništa"]
    "hu": ["állj", "stop", "hagyd abba", "mégse"] ["igen", "jó", "rendben", "küldd el"] ["nem", "ne"] ["mindegy", "semmi"]
    "id": ["berhenti", "stop", "batal", "batalkan"] ["ya", "iya", "oke", "kirim"] ["tidak", "jangan", "nggak"] ["lupakan", "tidak jadi"]
    "it": ["fermati", "ferma", "basta", "stop", "alt", "annulla"] ["sì", "va bene", "certo", "ok", "d'accordo", "invia", "sì invia"] ["no", "non"] ["lascia stare", "lascia perdere", "niente"]
    "ja": ["止めて", "とめて", "ストップ", "やめて", "止まれ", "停止", "キャンセル"] ["はい", "うん", "いいよ", "お願いします", "オッケー", "送って"] ["いいえ", "だめ", "ダメ", "いや", "送らないで"] ["何でもない", "気にしないで"]
    "ko": ["멈춰", "멈춰 줘", "정지", "스톱", "그만", "취소"] ["네", "예", "응", "그래", "좋아", "보내", "보내 줘"] ["아니", "아니요", "아니오", "안 돼", "보내지 마"] ["됐어", "신경 쓰지 마"]
    "ms": ["berhenti", "henti", "stop", "batal"] ["ya", "baiklah", "okey", "hantar"] ["tidak", "jangan", "tak"] ["lupakan"]
    "nb": ["stopp", "stans", "slutt", "avbryt"] ["ja", "greit", "ok", "send den"] ["nei", "ikke"] ["glem det", "ingenting"]
    "nl": ["stop", "ho", "hou op", "stoppen", "annuleer", "annuleren"] ["ja", "oké", "prima", "goed", "doe maar", "verstuur", "ja verstuur"] ["nee", "niet"] ["laat maar", "niets"]
    "pl": ["stop", "stój", "zatrzymaj", "przestań", "anuluj"] ["tak", "dobrze", "okej", "wyślij", "tak wyślij"] ["nie"] ["nieważne", "nic"]
    "pt": ["pare", "para", "parar", "stop", "chega", "cancela", "cancelar"] ["sim", "claro", "pode", "está bem", "tá bom", "envia", "envie", "sim envie"] ["não"] ["esquece", "deixa pra lá", "nada"]
    "ro": ["stop", "oprește", "oprește-te", "stai", "anulează"] ["da", "bine", "sigur", "trimite"] ["nu"] ["las-o", "nimic"]
    "ru": ["стоп", "стой", "остановись", "хватит", "прекрати", "отмена"] ["да", "хорошо", "ладно", "отправь", "отправляй", "да отправляй"] ["нет", "не"] ["неважно", "забудь", "ничего"]
    "sk": ["stop", "zastav", "prestaň", "zruš to"] ["áno", "dobre", "pošli to"] ["nie", "neposielaj"] ["nechaj tak", "nič"]
    "sv": ["stopp", "stop", "sluta", "stanna", "avbryt"] ["ja", "okej", "visst", "skicka", "ja skicka"] ["nej", "inte"] ["glöm det", "inget"]
    "th": ["หยุด", "พอ", "ยกเลิก"] ["ใช่", "ตกลง", "โอเค", "ส่งเลย"] ["ไม่", "อย่า", "ไม่เอา"] ["ไม่เป็นไร", "ช่างมัน"]
    "tr": ["dur", "durdur", "stop", "yeter", "bırak", "iptal", "iptal et"] ["evet", "tamam", "olur", "tabii", "gönder", "onayla", "evet gönder", "tamam gönder"] ["hayır", "yok", "olmaz", "gönderme", "istemiyorum"] ["vazgeç", "boş ver", "kapat"]
    "uk": ["стоп", "стій", "зупинись", "досить", "скасуй"] ["так", "добре", "гаразд", "надішли"] ["ні", "не"] ["неважливо", "забудь", "нічого"]
    "vi": ["dừng", "dừng lại", "thôi", "hủy"] ["vâng", "có", "đồng ý", "được", "gửi đi"] ["không", "đừng"] ["bỏ qua", "không có gì"]
    "yue": ["停", "停低", "停止", "取消"] ["係", "好", "得", "可以"] ["唔好", "唔係", "唔使", "不"] ["算啦", "冇嘢"]
    "zh": ["停", "停止", "停下", "停下来", "住手", "取消"] ["是", "是的", "好", "好的", "可以", "行", "发送", "发吧"] ["不", "不要", "不行", "不用", "不是", "别发"] ["算了", "没事"]
};

/// How people tell a computer what to do, or ask it something. Only to tell languages apart, so this needs no more than the usual
/// words.
#[rustfmt::skip]
const ORDERS: &[(&str, &str)] = &[
    ("cs", "otevři zavři klikni jdi najdi hledej napiš ukaž zapni vypni přidej smaž zpět kolik jak co kde kdy"),
    ("da", "åbn luk klik gå find søg skriv vis tænd sluk tilføj slet rul afspil hvor hvad hvornår hvem"),
    ("de", "öffne schließ schließe klick klicke scroll scrolle geh gehe such suche schreib schreibe zeig zeige spiel spiele \
            mach mache schalte leg lösch lösche drück tippe sag antworte wie was wo wer wann"),
    ("en", "add answer check choose click close fill find go hey hide how make message mute open pause play press quit read \
            reply scroll search select send set show stop switch take tell text turn type what when where who write"),
    ("es", "abre cierra haz ve busca escribe muestra pon activa desactiva desplázate baja sube vuelve borra pulsa toca envía \
            manda dile añade responde cuánto cómo qué dónde cuándo quién"),
    ("fi", "avaa sulje klikkaa mene etsi kirjoita näytä laita lisää poista vieritä toista paljonko miten mitä missä milloin"),
    ("fr", "ouvre ferme clique va cherche recherche écris montre mets active désactive défile descends monte retourne supprime \
            appuie envoie dis ajoute réponds combien comment que où quand qui"),
    ("hr", "otvori zatvori klikni idi nađi traži napiši pokaži uključi isključi dodaj obriši pošalji koliko kako što gdje"),
    ("hu", "nyisd zárd kattints menj keress keresd írj írd mutasd kapcsold add töröld görgess küldj mennyi hogyan mi hol mikor"),
    ("id", "buka tutup klik pergi cari tulis tampilkan nyalakan matikan tambahkan hapus gulir putar kirim berapa bagaimana apa"),
    ("it", "apri chiudi clicca vai cerca scrivi mostra metti attiva disattiva scorri torna cancella premi tocca manda di' \
            aggiungi rispondi quanto come cosa dove quando chi"),
    ("nb", "åpne lukk klikk gå finn søk skriv vis slå legg slett rull spill send hvor hva når hvem"),
    ("nl", "open sluit klik ga zoek schrijf toon laat zet speel voeg verwijder scrol stuur zeg antwoord hoe hoeveel wat waar"),
    ("pl", "otwórz zamknij kliknij idź znajdź szukaj napisz pokaż włącz wyłącz dodaj usuń przewiń wyślij ile jak co gdzie kiedy"),
    ("pt", "abre abra feche fecha clica clique vai vá procura procure pesquise escreve escreva mostra mostre liga ligue desliga \
            desligue role desce sobe volta apaga apague manda envia adiciona quanto como o que onde quando"),
    ("ro", "deschide închide apasă mergi caută scrie arată pornește oprește adaugă șterge derulează trimite cât cum ce unde când"),
    ("ru", "открой закрой нажми иди найди ищи напиши покажи включи выключи добавь удали прокрути отправь сколько как что где когда"),
    ("sv", "öppna stäng klicka gå hitta sök skriv visa sätt slå lägg ta scrolla spela skicka hur vad var när vem"),
    ("tr", "aç kapat tıkla git kaydır yaz göster oluştur sil ara gönder bas ekle bul çal oynat başlat seç söyle dön indir nedir \
            gir bak oku kaç nerede nasıl ne sürer sürüyor"),
    ("uk", "відкрий закрий натисни йди знайди шукай напиши покажи увімкни вимкни додай видали прокрути надішли скільки як що де"),
];

/// Does this begin the way people tell a computer what to do, or ask it something? In Turkish that is at the end.
pub fn is_like_an_order(language: &str, text: &str) -> bool {
    let words = fold(text);
    let word = if language == "tr" {
        words.last()
    } else {
        words.first()
    };
    let orders = ORDERS.iter().find(|(code, _)| *code == language);
    let has = |(orders, word): (&(&str, &str), &String)| fold(orders.1).contains(word);
    orders.zip(word).is_some_and(has)
}

/// The same for any language but English, which has a longer list.
pub fn is_an_order_somewhere(text: &str) -> bool {
    let words = fold(text);
    let ends = [words.first(), words.last()];
    ORDERS
        .iter()
        .filter(|(code, _)| *code != "en")
        .any(|(code, orders)| {
            let word = ends[usize::from(*code == "tr")];
            word.is_some_and(|word| word.chars().count() > 2 && fold(orders).contains(word))
        })
}

fn find(language: &str) -> Option<&'static Tongue> {
    TONGUES.iter().find(|tongue| tongue.code == language)
}

/// The same words, however they are written. Some languages have no spaces.
fn is_one(said: &[String], phrases: &[&str]) -> bool {
    phrases
        .iter()
        .any(|phrase| fold(phrase).concat() == said.concat())
}

/// What you said without its name, since "Veronica, dur" is as good as "dur".
fn said(text: &str) -> Vec<String> {
    let mut words = fold(text);
    words.retain(|word| !super::is_its_name(word));
    words
}

/// It is only "stop", maybe with a no before it, or said more than once. As a part of a sentence it can be anything: "para"
/// is also Spanish for "for".
pub fn stops(language: &str, text: &str) -> bool {
    let (words, Some(tongue)) = (said(text), find(language)) else {
        return false;
    };
    let is = |phrases: &[&str], word: &String| is_one(std::slice::from_ref(word), phrases);
    let each = words
        .iter()
        .all(|word| is(tongue.stop, word) || is(tongue.no, word));
    !words.is_empty()
        && (is_one(&words, tongue.stop) || each && words.iter().any(|word| is(tongue.stop, word)))
}

pub fn yes(language: &str, text: &str) -> bool {
    find(language).is_some_and(|tongue| is_one(&said(text), tongue.yes))
}

/// A yes that speaks of sending. "Tamam" can be about anything, "gönder" is about the text.
pub fn sends(language: &str, text: &str) -> bool {
    const SEND: &[&str] = &[
        "envi",
        "enví",
        "envoi",
        "invi",
        "send",
        "skick",
        "pošl",
        "pošal",
        "στείλ",
        "lähet",
        "küld",
        "kirim",
        "hantar",
        "verstuur",
        "wyśl",
        "trimit",
        "отправ",
        "надішл",
        "gönder",
        "gửi",
        "ส่ง",
        "שלח",
        "भेज",
        "送っ",
        "보내",
        "发",
    ];
    let words = said(text);
    let is_send = |word: &String| SEND.iter().any(|send| word.starts_with(&fold(send).concat()));
    yes(language, text) && words.iter().any(is_send)
}

pub fn no(language: &str, text: &str) -> bool {
    let words = said(text);
    let Some((tongue, first)) = find(language).zip(words.first()) else {
        return false;
    };
    is_one(std::slice::from_ref(first), tongue.no)
        || is_one(&words, tongue.no)
        // "Ja, aber nicht jetzt", "gönderme"
        || words.iter().skip(1).any(|word| is_one(std::slice::from_ref(word), tongue.no))
}

pub fn never_mind(language: &str, text: &str) -> bool {
    stops(language, text) || find(language).is_some_and(|tongue| is_one(&said(text), tongue.never_mind))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_in_any_language() {
        for (language, text) in [
            ("tr", "Dur"),
            ("tr", "Dur dur!"),
            ("tr", "Hayır, dur."),
            ("tr", "İptal et"),
            ("tr", "Veronica, dur"),
            ("de", "Stopp"),
            ("de", "Hör auf!"),
            ("es", "Para"),
            ("fr", "Arrête"),
            ("it", "Fermati"),
            ("ru", "Стой"),
            ("ja", "止めて"),
            ("zh", "停下来"),
            ("ko", "멈춰 줘"),
            ("ar", "توقف"),
            ("hi", "रुको"),
        ] {
            assert!(stops(language, text), "{language}: {text}");
        }
        for (language, text) in [
            ("es", "Escribe para Ozan"),
            ("tr", "Durum ne"),
            ("de", "Dur"),
            ("tr", ""),
            ("tr", "hayır"),
            ("en", "stop"),
            ("xx", "stop"),
        ] {
            assert!(!stops(language, text), "{language}: {text}");
        }
    }

    #[test]
    fn a_yes_has_to_be_all_of_it() {
        for (language, text) in [
            ("tr", "Evet."),
            ("tr", "Evet, gönder"),
            ("de", "Ja"),
            ("es", "Sí"),
            ("fr", "D’accord"),
            ("it", "Va bene"),
            ("ja", "はい"),
            ("ru", "Да"),
        ] {
            assert!(yes(language, text) && !no(language, text), "{language}: {text}");
        }
        for (language, text) in [
            ("tr", "Evet ama sonra"),
            ("de", "Ja nein"),
            ("en", "Ja"),
            ("fr", "Sí"),
            ("de", ""),
        ] {
            assert!(!yes(language, text), "{language}: {text}");
        }
    }

    #[test]
    fn a_no_anywhere_is_a_no() {
        for (language, text) in [
            ("tr", "Hayır"),
            ("tr", "Hayır gönderme"),
            ("de", "Bitte nicht"),
            ("es", "No, gracias"),
            ("fr", "Non merci"),
            ("ja", "いいえ"),
            ("zh", "不要"),
        ] {
            assert!(no(language, text), "{language}: {text}");
        }
        assert!(!no("de", "Ja"));
        assert!(!no("en", "no"), "English has its own rules");
    }

    #[test]
    fn knows_orders() {
        for (language, text) in [
            ("en", "Go to the bottom"),
            ("de", "Klick auf Speichern"),
            ("tr", "Instagram'ı aç"),
            ("es", "Añade la lámpara"),
            ("fr", "Défile un peu"),
            ("ru", "Открой Safari"),
        ] {
            assert!(is_like_an_order(language, text), "{language}: {text}");
        }
        for (language, text) in [
            ("en", "Gusto de Boston"),
            ("de", "Go home"),
            ("tr", "Aç mısın"),
            ("ja", "開いて"),
            ("en", ""),
        ] {
            assert!(!is_like_an_order(language, text), "{language}: {text}");
        }
    }

    #[test]
    fn never_minds() {
        assert!(never_mind("tr", "Boş ver") && never_mind("tr", "Vazgeç") && never_mind("de", "vergiss es"));
        assert!(!never_mind("tr", "Safari'yi kapat"));
    }

    #[test]
    fn no_word_means_yes_and_no() {
        for tongue in TONGUES {
            for word in tongue.yes {
                assert!(yes(tongue.code, word), "{}: {word}", tongue.code);
                assert!(
                    !no(tongue.code, word) && !stops(tongue.code, word),
                    "{}: {word}",
                    tongue.code
                );
            }
            assert!(
                tongue.no.iter().all(|word| no(tongue.code, word)),
                "{}",
                tongue.code
            );
            assert!(
                tongue.stop.iter().all(|word| stops(tongue.code, word)),
                "{}",
                tongue.code
            );
        }
    }
}
