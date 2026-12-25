//! Several languages listen side by side, and each makes something of what you said. This decides which one is right.
//! No model takes part in it.

use super::tongues::is_like_an_order;
use crate::models::fold;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Word {
    pub text: String,
    /// How sure it is, from 0 to 1.
    pub sure: f64,
    /// When it was said, in seconds.
    pub from: f64,
    pub to: f64,
}

/// What one language made of a sentence.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Version {
    /// Two letters, like "en".
    pub language: String,
    pub text: String,
    /// Only what is certain. While you speak this can be empty.
    pub words: Vec<Word>,
}

/// People mostly go on in the same language. This much of a head start is enough for "Stop", which many languages know.
const SAME_LANGUAGE: f64 = 0.1;
/// Accents make English unsure, and then another language makes something up. But that rarely begins like an order.
const LIKE_AN_ORDER: f64 = 0.3;
/// A word that it is this sure about stays, even if another language hears a name there. "Little" is no "Ali".
const CERTAIN: f64 = 0.6;
/// Names have up to this many words.
const LONGEST_NAME: usize = 3;

impl Version {
    /// How sure it is of all of it.
    pub fn sure(&self) -> f64 {
        let all: f64 = self.words.iter().map(|word| word.sure).sum();
        all / self.words.len().max(1) as f64
    }

    /// How long it understood something, in seconds.
    fn long(&self) -> f64 {
        self.words.iter().map(|word| word.to - word.from).sum()
    }

    fn say_again(&mut self) {
        let words: Vec<&str> = self.words.iter().map(|word| word.text.as_str()).collect();
        self.text = words.join(" ");
    }
}

/// The versions, the best one first, each with the names from the screen that another one caught. `last` is the language
/// that you spoke before.
pub fn settle(mut versions: Vec<Version>, names: &[String], last: &str) -> Vec<Version> {
    for version in versions.iter_mut().filter(|version| version.language == "tr") {
        cut_endings(version, names);
    }
    let longest = versions
        .iter()
        .map(Version::long)
        .fold(f64::MIN_POSITIVE, f64::max);
    let rank = |version: &Version| {
        let bonus = |is: bool, much: f64| if is { much } else { 0.0 };
        // One that only understood a part of it is worth less, however sure it is of that.
        version.sure() * (1.0 + version.long() / longest) / 2.0
            + bonus(version.language == last, SAME_LANGUAGE)
            + bonus(is_like_an_order(&version.language, &version.text), LIKE_AN_ORDER)
    };
    versions.sort_by(|a, b| rank(b).total_cmp(&rank(a)));
    // Only now, because a name says nothing about the language around it.
    let heard = names_heard(&versions, names);
    for version in &mut versions {
        put_names(version, &heard, names);
    }
    versions
}

/// The same without what was said before this moment, for example "Hey Veronica". What is empty then is left out.
pub fn after(versions: &[Version], moment: f64, last: &str) -> Vec<Version> {
    let mut versions = versions.to_vec();
    for version in &mut versions {
        version.words.retain(|word| (word.from + word.to) / 2.0 > moment);
        version.say_again();
    }
    versions.retain(|version| !version.words.is_empty());
    settle(versions, &[], last)
}

/// In Turkish, names get endings, and may even change: Burak, but "Burağa". This writes them as "Burak'a".
fn cut_endings(version: &mut Version, names: &[String]) {
    const ENDINGS: &[&str] = &[
        "a", "e", "ya", "ye", "i", "u", "yi", "yu", "in", "un", "nin", "nun", "da", "de", "ta", "te", "dan",
        "den", "tan", "ten", "la", "le", "yla", "yle",
    ];
    /// What you write down of a name, and its ending as you said it.
    fn cut(name: &str, said: &str) -> Option<String> {
        let (plain, all) = (fold(name).concat(), fold(said).concat());
        let softer = plain.strip_suffix('k').map(|start| format!("{start}g"));
        let rest = all
            .strip_prefix(&plain)
            .or_else(|| all.strip_prefix(softer.as_deref()?))?;
        if !ENDINGS.contains(&rest) {
            return None;
        }
        let letters = said.trim_end_matches(|c: char| !c.is_alphanumeric()).chars();
        let ending: String = letters.rev().take(rest.chars().count()).collect();
        Some(format!("{name}'{}", ending.chars().rev().collect::<String>()))
    }
    let mut at = 0;
    while at < version.words.len() {
        let is_name = |many: &usize| {
            let part = version.words.get(at..at + many)?;
            let said: Vec<&str> = part.iter().map(|word| word.text.as_str()).collect();
            let mut found = names
                .iter()
                .filter(|name| name.split_whitespace().count() == *many);
            Some((
                *many,
                one(&found.find_map(|name| cut(name, &said.join(" ")))?, part),
            ))
        };
        if let Some((many, name)) = (1..=LONGEST_NAME).rev().find_map(|many| is_name(&many)) {
            version.words.splice(at..at + many, [name]);
        }
        at += 1;
    }
    version.say_again();
}

/// Names from the screen in any version, the surest first.
fn names_heard(versions: &[Version], names: &[String]) -> Vec<Word> {
    let mut heard: Vec<Word> = vec![];
    for version in versions {
        heard.extend(names_in(&version.words, names).into_iter().map(|(_, name)| name));
    }
    heard.sort_by(|a, b| b.sure.total_cmp(&a.sure));
    heard
}

/// The names in these words, with their places there.
fn names_in(words: &[Word], names: &[String]) -> Vec<(std::ops::Range<usize>, Word)> {
    let mut found = vec![];
    let mut at = 0;
    while at < words.len() {
        let is_name = |many: &usize| {
            let part = words.get(at..at + many)?;
            let said = part
                .iter()
                .flat_map(|word| fold(without_ending(&word.text)))
                .collect::<Vec<_>>();
            let name = names.iter().find(|name| !said.is_empty() && fold(name) == said)?;
            Some((at..at + many, one(name, part)))
        };
        let longest = (1..=LONGEST_NAME).rev().find_map(|many| is_name(&many));
        at = longest.as_ref().map_or(at + 1, |(place, _)| place.end);
        found.extend(longest);
    }
    found
}

/// "Burak'a" is Burak.
fn without_ending(word: &str) -> &str {
    word.split(['\'', '’']).next().unwrap_or(word)
}

fn one(name: &str, part: &[Word]) -> Word {
    Word {
        text: name.to_owned(),
        sure: part.iter().map(|word| word.sure).sum::<f64>() / part.len().max(1) as f64,
        from: part.first().map_or(0.0, |word| word.from),
        to: part.last().map_or(0.0, |word| word.to),
    }
}

/// Puts names where this version is not sure what it heard, or heard nothing.
fn put_names(version: &mut Version, heard: &[Word], names: &[String]) {
    let overlap = |a: &Word, b: &Word| (a.to.min(b.to) - a.from.max(b.from)).max(0.0);
    let mut is_new = false;
    for name in heard {
        let own = names_in(&version.words, names);
        if own.iter().any(|(_, mine)| overlap(mine, name) > 0.0) {
            continue;
        }
        // The words that are mostly said at the same time.
        let is_there =
            |word: &Word| overlap(word, name) > 0.5 * (word.to - word.from).min(name.to - name.from);
        if version
            .words
            .iter()
            .any(|word| is_there(word) && word.sure >= CERTAIN)
        {
            continue;
        }
        version.words.retain(|word| !is_there(word));
        let middle = |word: &Word| word.from + word.to;
        let place = version
            .words
            .iter()
            .take_while(|word| middle(word) < middle(name))
            .count();
        version.words.insert(place, name.clone());
        is_new = true;
    }
    if is_new {
        version.say_again();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Open|67|0.5-0.9 the|78|0.9-1": each word with how sure it is, in percent, and when it was said.
    fn version(language: &str, words: &str) -> Version {
        let words = words.split(' ').filter(|word| !word.is_empty()).map(|word| {
            let mut parts = word.split('|');
            let text = parts.next().unwrap().replace('_', " ");
            let sure = parts.next().unwrap().parse::<f64>().unwrap() / 100.0;
            let (from, to) = parts.next().unwrap().split_once('-').unwrap();
            Word {
                text,
                sure,
                from: from.parse().unwrap(),
                to: to.parse().unwrap(),
            }
        });
        let mut version = Version {
            language: language.into(),
            words: words.collect(),
            ..Version::default()
        };
        version.say_again();
        version
    }
    fn best(versions: &[Version], names: &[&str], last: &str) -> (String, String) {
        let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
        let best = settle(versions.to_vec(), &names, last).remove(0);
        (best.language, best.text)
    }
    fn is(language: &str, text: &str) -> (String, String) {
        (language.into(), text.into())
    }

    #[test]
    fn the_surest_language_wins() {
        let versions = [
            version("en", "Where|46|0-1 is|45|1-2 the|37|2-3 banana|70|3-4"),
            version("es", "Cierra|98|0-1 esta|98|1-2 ventana|92|2-4"),
            version("tr", "Zehra|15|0-1"),
        ];
        assert_eq!(best(&versions, &[], "en"), is("es", "Cierra esta ventana"));
        assert_eq!(settle(vec![], &[], "en"), []);
    }

    #[test]
    fn you_mostly_go_on_in_the_same_language() {
        let versions = [version("es", "No|99|0-1"), version("en", "No|95|0-1")];
        assert_eq!(best(&versions, &[], "en"), is("en", "No"));
        assert_eq!(best(&versions, &[], "es"), is("es", "No"));
        let versions = [version("it", "Sto|82|0-1"), version("en", "Stop|75|0-1")];
        assert_eq!(
            best(&versions, &[], "it"),
            is("en", "Stop"),
            "but that is an order"
        );
    }

    #[test]
    fn an_accent_is_still_english() {
        let versions = [
            version("es", "Gusto|90|0-1 de|85|1-1.2 Boston|92|1.2-2"),
            version("en", "Go|60|0-0.5 to|65|0.5-0.8 the|70|0.8-1 bottom|68|1-2"),
        ];
        assert_eq!(best(&versions, &[], "en"), is("en", "Go to the bottom"));
        let versions = [
            version("es", "Texto|75|0-0.6"),
            version("en", "Text|60|0-0.6 Burak|50|0.6-1.4 hello|50|1.4-2"),
        ];
        assert_eq!(
            best(&versions, &[], "es"),
            is("en", "Text Burak hello"),
            "that was only the first word"
        );
    }

    #[test]
    fn a_turkish_name_can_have_an_ending() {
        let names = ["Burak", "Şule", "Sena Kaya", "Ali"];
        for (said, text) in [
            ("Burağa|80|0-1 geç|90|1-2 yaz|90|2-3", "Burak'a geç yaz"),
            ("Burak'a|80|0-1 geç|90|1-2", "Burak'a geç"),
            ("Şuleye|80|0-1 yaz|90|1-2", "Şule'ye yaz"),
            ("Sena|80|0-1 Kayaya|80|1-2 yaz|90|2-3", "Sena Kaya'ya yaz"),
            // Something else: "to the ship", "family".
            ("aliminyum|90|0-1 yaz|90|1-2", "aliminyum yaz"),
        ] {
            assert_eq!(best(&[version("tr", said)], &names, "tr"), is("tr", text));
        }
        assert_eq!(
            best(&[version("en", "Alia|90|0-1")], &names, "en"),
            is("en", "Alia")
        );
    }

    #[test]
    fn leaves_out_what_came_before() {
        let versions = [
            version("en", "Hey|90|0-0.5 Veronica|80|0.5-1 Biazza|10|1-3"),
            version(
                "tr",
                "Hüseyin|40|0-0.7 can|30|0.7-1.1 aşağı|95|1.1-2 kaydır|90|2-3",
            ),
            version("es", "Hey|90|0-1"),
        ];
        let rest = after(&versions, 1.0, "en");
        let texts: Vec<&str> = rest.iter().map(|version| version.text.as_str()).collect();
        assert_eq!(texts, ["aşağı kaydır", "Biazza"]);
    }

    #[test]
    fn a_name_does_not_make_a_language_better() {
        // "Klick auf Speichern", and there is a button with that name.
        let versions = [
            version("en", "Click|61|0-0.4 off|62|0.4-0.7"),
            version("de", "Klick|78|0-0.4 auf|75|0.4-0.6 speichern|66|0.6-1.3"),
        ];
        assert_eq!(
            best(&versions, &["Speichern"], "en"),
            is("de", "Klick auf speichern")
        );
    }

    #[test]
    fn takes_a_name_from_another_language() {
        let english = version("en", "Open|67|0.5-0.9 the|78|0.9-1 chat|67|1-1.6");
        let turkish = version("tr", "Open|41|0.5-0.9 the|30|0.9-1 Chee|5|1-1.2 Burak|43|1.8-2");
        let versions = [english, turkish];
        assert_eq!(
            best(&versions, &["Ozan", "Burak"], "en"),
            is("en", "Open the chat Burak")
        );
        assert_eq!(
            best(&versions, &["Ozan"], "en"),
            is("en", "Open the chat"),
            "nobody knows that name"
        );
    }

    #[test]
    fn a_name_takes_the_place_of_what_was_misheard() {
        let versions = [
            version("en", "Text|80|0-1 to|40|1-1.4 us|30|1.4-2 hello|90|2-3"),
            version("tr", "Tekst|30|0-1 Sena|50|1-1.5 Kaya|50|1.5-2 helo|20|2-3"),
        ];
        assert_eq!(
            best(&versions, &["Sena Kaya"], "en"),
            is("en", "Text Sena Kaya hello")
        );
    }

    #[test]
    fn what_is_certain_is_no_name() {
        let versions = [
            version("en", "Scroll|97|0-1 down|95|1-2 a|90|2-2.2 little|96|2.2-3"),
            version("tr", "Sıkıl|10|0-1 Ali|50|2-3"),
        ];
        assert_eq!(best(&versions, &["Ali"], "en"), is("en", "Scroll down a little"));
        let versions = [
            version("en", "Text|80|0-1 Dora|40|1-2 hello|90|2-3"),
            version("tr", "Burak|90|1-2"),
        ];
        assert_eq!(
            best(&versions, &["Dora", "Burak"], "en"),
            is("en", "Text Dora hello"),
            "it heard a name itself"
        );
    }
}
