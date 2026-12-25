//! Listens to you. The microphone and the recognition are in a program of their own, `veronica-ears`. It is only on while
//! the pill is open and you do not type, while Veronica does what you said, and if you want it to come when called.

use super::inbox::{self, Press};
use super::keys;
use dispatch2::DispatchQueue;
use enchant_core::hearing::versions::{Version, Word, settle};
use enchant_core::hearing::{Heard, Moment, Order, Request, again, order, since_read, tidy};
use enchant_core::models::listener::{self, Listener};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSAlertFirstButtonReturn, NSApplication, NSEvent, NSEventModifierFlags, NSEventType};
use objc2_foundation::{NSArray, NSPoint, NSString, NSUserDefaults, ns_string};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::thread;
use std::time::{Duration, Instant};

thread_local! {
    /// The number of the listening that counts now. Whatever was said before is no longer meant.
    static TURN: Cell<u64> = const { Cell::new(0) };
    /// The question on the screen: since when, and whether a spoken yes is enough.
    static ASKED: Cell<Option<(Instant, bool)>> = const { Cell::new(None) };
    /// That question is in a window of its own.
    static IN_WINDOW: Cell<bool> = const { Cell::new(false) };
    /// What this Mac plays itself is filtered out. Without that, a video could say yes.
    static FILTERED: Cell<bool> = const { Cell::new(false) };
    /// What it is reading out, and when that must be over.
    static TALKS: Cell<Option<(u64, Instant)>> = const { Cell::new(None) };
    /// What it read out last.
    static SAYING: RefCell<String> = const { RefCell::new(String::new()) };
    /// What helps to tell which language was right.
    static HINTS: RefCell<Hints> = RefCell::new(Hints { names: vec![], last: "en".into() });
}

struct Hints {
    /// What is on the screen.
    names: Vec<String>,
    /// The language you spoke before.
    last: String,
}

/// macOS lets an app listen in no more than this many at once.
const MOST_LANGUAGES: usize = 5;

/// A language that macOS can understand.
#[derive(Debug, Clone, PartialEq)]
pub struct Language {
    /// For example "tr-TR".
    pub id: String,
    /// In English.
    pub name: String,
    /// You use it on this Mac, or have a keyboard for it.
    pub yours: bool,
    /// Otherwise it has to be downloaded first.
    pub installed: bool,
}

/// Two letters mostly, like "tr".
fn short(id: &str) -> &str {
    id.split('-').next().unwrap_or(id)
}

/// What you can turn on and off in the menu. The position is the tag of the menu item.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Choice {
    InBar,
    ByName,
    Stay,
    Aloud,
}
pub const CHOICES: [(Choice, &str); 4] = [
    (Choice::InBar, "Listen when the pill opens"),
    (Choice::ByName, "Listen for \"Hey Veronica\""),
    (Choice::Stay, "Keep listening until \"stop listening\""),
    (Choice::Aloud, "Answer out loud when spoken to"),
];

impl Choice {
    fn key(self) -> &'static NSString {
        match self {
            Self::InBar => ns_string!("ListenInBar"),
            Self::ByName => ns_string!("ListenForName"),
            Self::Stay => ns_string!("KeepListening"),
            Self::Aloud => ns_string!("AnswerOutLoud"),
        }
    }
    /// What you chose the last time. The microphone is only always on if you asked for that.
    fn saved(self) -> bool {
        let all = NSUserDefaults::standardUserDefaults();
        if all.objectForKey(self.key()).is_some() {
            all.boolForKey(self.key())
        } else {
            self != Self::ByName
        }
    }
}

pub struct Ears {
    program: Child,
    turns: u64,
    /// Those that are on.
    choices: Vec<Choice>,
    pub languages: Vec<Language>,
    /// The ids of those it should listen in.
    chosen: Vec<String>,
    is_test: bool,
    listener: Arc<Listener>,
    /// How many sentences it heard again.
    again: u64,
    /// How many things it read out.
    said: u64,
}

/// If the better model takes longer than this, what macOS heard has to do.
const AGAIN: Duration = Duration::from_millis(2500);

impl Ears {
    /// Starts the program next to this one. With `list` it hears the sound files named there, for tests.
    pub fn start(list: Option<&str>) -> Option<Self> {
        let own = std::env::current_exe().ok()?;
        let mut command = Command::new(own.with_file_name("veronica-ears"));
        if let Some(list) = list {
            command.args([Path::new("--from"), Path::new(list)]);
        }
        let mut program = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let lines = BufReader::new(program.stdout.take()?).lines();
        thread::spawn(move || {
            for line in lines.map_while(Result::ok) {
                let said = serde_json::from_str(&line).unwrap_or(Value::Null);
                DispatchQueue::main().exec_async(move || arrives(&said));
            }
            // It should never end before Veronica does. Then nobody hears a yes either, so questions need a click.
            DispatchQueue::main().exec_async(|| {
                FILTERED.set(false);
                arrives(&json!({"problem": "ended"}));
            });
        });
        let is_test = list.is_some();
        // So that your words look right from the first one on.
        let before = NSUserDefaults::standardUserDefaults().stringForKey(ns_string!("SpokenLanguage"));
        if let Some(before) = before.filter(|_| !is_test) {
            HINTS.with_borrow_mut(|hints| hints.last = before.to_string());
        }
        Some(Self {
            program,
            turns: 0,
            choices: CHOICES
                .map(|(choice, _)| choice)
                .into_iter()
                .filter(|choice| is_test || choice.saved())
                .collect(),
            languages: vec![],
            chosen: vec![],
            is_test,
            listener: Arc::new(Listener::new(listener::PORT)),
            again: 0,
            said: 0,
        })
    }

    pub fn switch(&mut self, choice: Choice) {
        let on = !self.is(choice);
        self.choices.retain(|one| *one != choice);
        if on {
            self.choices.push(choice);
        }
        if !self.is_test {
            NSUserDefaults::standardUserDefaults().setBool_forKey(on, choice.key());
        }
    }

    /// Is this one on?
    pub fn is(&self, choice: Choice) -> bool {
        self.choices.contains(&choice)
    }

    /// Reads this out, if you want that. Until it is done, only "stop" and its name count.
    pub fn say(&mut self, text: &str) {
        if self.is(Choice::Aloud) {
            self.said += 1;
            // If it never says that it is done, nothing waits for that forever.
            let longest = Duration::from_secs(12) + Duration::from_millis(120) * text.chars().count() as u32;
            TALKS.set(Some((self.said, Instant::now() + longest)));
            SAYING.with_borrow_mut(|saying| text.clone_into(saying));
            println!("        says: {text}");
            self.send(&json!({"say": text, "as": self.said}));
        }
    }

    /// Ends what it says.
    pub fn hush(&mut self) {
        if TALKS.take().is_some() {
            self.said += 1;
            self.send(&json!({"say": "", "as": self.said}));
        }
    }

    pub fn talks(&self) -> bool {
        TALKS.get().is_some_and(|(_, longest)| Instant::now() < longest)
    }

    /// These are the languages there are. It listens in those you chose, or else in all of yours that are there.
    pub fn meet(&mut self, languages: Vec<Language>) {
        let saved = if self.is_test { None } else { saved_languages() };
        self.chosen = chosen(&languages, saved, self.is_test);
        self.languages = languages;
        self.use_chosen();
    }

    pub fn speaks(&self, language: &Language) -> bool {
        self.chosen.contains(&language.id)
    }

    /// The short names of the languages it listens in.
    pub fn spoken(&self) -> Vec<String> {
        self.chosen.iter().map(|id| short(id).to_owned()).collect()
    }

    /// Then another one has to go first.
    pub fn is_full(&self) -> bool {
        self.chosen.len() >= MOST_LANGUAGES
    }

    /// Turns a language on or off.
    pub fn choose(&mut self, id: &str) {
        if self.chosen.iter().any(|on| on == id) {
            self.chosen.retain(|on| on != id);
        } else {
            self.chosen.push(id.to_owned());
        }
        if !self.is_test {
            let ids: Vec<_> = self.chosen.iter().map(|id| NSString::from_str(id)).collect();
            // SAFETY: a list of texts can be saved.
            unsafe {
                NSUserDefaults::standardUserDefaults()
                    .setObject_forKey(Some(&NSArray::from_retained_slice(&ids)), languages_key())
            };
        }
        self.use_chosen();
    }

    /// Downloads a language. Only after you said yes to that.
    pub fn fetch(&mut self, id: &str) {
        self.send(&json!({"fetch": id}));
    }

    fn use_chosen(&mut self) {
        let chosen = self.chosen.clone();
        self.send(&json!({"languages": chosen}));
    }

    /// The next sentence is probably in the same language.
    pub fn go_on_in(&self, language: &str) {
        HINTS.with_borrow_mut(|hints| language.clone_into(&mut hints.last));
        if !self.is_test {
            // SAFETY: a text can be saved.
            unsafe {
                NSUserDefaults::standardUserDefaults()
                    .setObject_forKey(Some(&NSString::from_str(language)), ns_string!("SpokenLanguage"))
            };
        }
    }

    pub fn is_on(&self) -> bool {
        TURN.get() != 0
    }

    /// Without the filter, a video that plays could say it.
    pub fn can_take_a_yes(&self) -> bool {
        self.is_on() && FILTERED.get()
    }

    /// Turns the microphone on or off, if it is not already.
    pub fn listen(&mut self, on: bool) {
        if on != (TURN.get() != 0) {
            self.afresh(on);
        }
    }

    fn afresh(&mut self, on: bool) {
        self.turns += u64::from(on);
        TURN.set(if on { self.turns } else { 0 });
        self.send(&json!({"listen": TURN.get()}));
    }

    /// Names you may say, because they are on the screen.
    pub fn learn(&mut self, names: &[String]) {
        self.send(&json!({"names": names}));
        HINTS.with_borrow_mut(|hints| names.clone_into(&mut hints.names));
    }

    /// The better model sleeps most of the time. You are about to speak.
    pub fn rouse(&self) {
        let listener = self.listener.clone();
        thread::spawn(move || listener.rouse());
    }

    /// Has the better model hear a sentence again. `first` is what macOS made of it. The answer comes as `Press::Understood`
    /// with this number.
    pub fn hear_again(&mut self, first: Option<Request>, sound: String) -> u64 {
        self.again += 1;
        let (number, listener) = (self.again, self.listener.clone());
        let (names, last) = HINTS.with_borrow(|hints| (hints.names.clone(), hints.last.clone()));
        // Those you use most come first, because it does not try all of them.
        let mut languages: Vec<String> = first.iter().map(|first| first.language.clone()).collect();
        languages.push(last);
        languages.extend(self.spoken());
        let mut known = vec![];
        languages.retain(|one| {
            !known.contains(one) && self.spoken().contains(one) && {
                known.push(one.clone());
                true
            }
        });
        thread::spawn(move || {
            let (tell, answer) = channel();
            let told = names.clone();
            thread::spawn(move || tell.send(listener.hear(&sound, &languages, &told)));
            let listened = answer.recv_timeout(AGAIN).unwrap_or_default();
            let best = again::settle(first.clone(), &listened, &names);
            let model: Vec<Value> = listened
                .iter()
                .map(|one| json!([one.language, one.text, one.sure]))
                .collect();
            let heard = json!({"macos": first.map(|first| first.text), "model": model});
            println!("        {heard}");
            DispatchQueue::main().exec_async(move || {
                inbox::put(Press::Understood(number, best, heard));
                if let Some(main) = MainThreadMarker::new() {
                    wake(main);
                }
            });
        });
        number
    }

    /// While `ask` shows a question, a yes or a no answers it. Only what is said from now on counts.
    pub fn during<T>(&mut self, can_say_yes: bool, ask: impl FnOnce() -> T) -> T {
        if TURN.get() == 0 {
            return ask();
        }
        self.await_answer(can_say_yes);
        IN_WINDOW.set(true);
        let answer = ask();
        IN_WINDOW.set(false);
        self.has_answer();
        answer
    }

    /// From now on a yes or a no is for the question on the screen.
    pub fn await_answer(&mut self, can_say_yes: bool) {
        ASKED.set(Some((Instant::now(), can_say_yes)));
        self.afresh(true);
    }

    pub fn has_answer(&mut self) {
        ASKED.set(None);
        self.afresh(true);
    }

    fn send(&mut self, what: &Value) {
        if let Some(input) = self.program.stdin.as_mut() {
            // If it has ended, there is only typing.
            let _ = writeln!(input, "{what}");
        }
    }
}

fn languages_key() -> &'static NSString {
    ns_string!("Languages")
}

/// What you chose the last time.
fn saved_languages() -> Option<Vec<String>> {
    let saved = NSUserDefaults::standardUserDefaults().stringArrayForKey(languages_key())?;
    Some(saved.iter().map(|id| id.to_string()).collect())
}

fn chosen(languages: &[Language], saved: Option<Vec<String>>, all: bool) -> Vec<String> {
    let is_on = |language: &&Language| match &saved {
        // One that is still being downloaded stays chosen.
        Some(saved) => saved.contains(&language.id),
        None => language.installed && (language.yours || all),
    };
    let ids = languages.iter().filter(is_on).map(|language| language.id.clone());
    ids.take(MOST_LANGUAGES).collect()
}

impl Drop for Ears {
    fn drop(&mut self) {
        let _ = self.program.kill();
        let _ = self.program.wait();
    }
}

/// On the main thread, also while a question is open.
fn arrives(said: &Value) {
    let Some(main) = MainThreadMarker::new() else {
        return;
    };
    let understood = HINTS.with_borrow(|hints| understand(said, TURN.get(), hints));
    let Some(press) = understood else {
        return;
    };
    if let Press::Listens { filtered } = press {
        FILTERED.set(filtered);
    }
    if press == Press::Said {
        // An older one ended because of a newer one.
        if TALKS.get().map(|(number, _)| number) != said["said"].as_u64() {
            return;
        }
        TALKS.set(None);
        // The time for a yes begins once you have heard the question.
        ASKED.set(
            ASKED
                .get()
                .map(|(shown, can_say_yes)| (since_read(shown), can_say_yes)),
        );
    }
    match (&press, ASKED.get()) {
        (Press::Heard(heard, _), Some((since, can_say_yes))) => {
            let moment = Moment::Asked {
                can_say_yes: can_say_yes && FILTERED.get(),
                since: since.elapsed(),
            };
            let order = order(moment, heard);
            if let Some(order) = &order {
                println!("        {order:?}, because you said \"{}\"", heard.text());
            }
            answer(order, main);
        }
        _ => inbox::put(press),
    }
    wake(main);
}

fn answer(order: Option<Order>, main: MainThreadMarker) {
    let app = NSApplication::sharedApplication(main);
    let is_there = app.modalWindow().is_some();
    match order {
        Some(Order::Stop) => keys::stop(),
        Some(order @ (Order::Yes | Order::No)) => {
            let yes = order == Order::Yes;
            match button(yes, is_there, IN_WINDOW.get()) {
                Some(button) => app.stopModalWithCode(button),
                None => inbox::put(Press::Answered(yes)),
            }
        }
        _ => {}
    }
}

/// The button that a spoken yes or no presses, if the question is in a window: don't allow, or allow once. `None` if it
/// stands next to the pointer.
fn button(yes: bool, is_there: bool, is_the_question: bool) -> Option<isize> {
    (is_there && is_the_question).then_some(NSAlertFirstButtonReturn + isize::from(yes))
}

/// What the program said, if it is about this turn.
fn understand(said: &Value, turn: u64, hints: &Hints) -> Option<Press> {
    if let Some(why) = said["problem"].as_str() {
        return Some(Press::Deaf(why.into()));
    }
    if let Some(all) = said["languages"].as_array() {
        return Some(Press::Languages(all.iter().filter_map(language).collect()));
    }
    if let Some(id) = said["not_fetched"].as_str() {
        return Some(Press::NotFetched(id.into()));
    }
    if said["said"].is_u64() {
        return Some(Press::Said);
    }
    let is_now = |key: &str| turn != 0 && said[key].as_u64() == Some(turn);
    if is_now("on") {
        let filtered = said["filtered"].as_bool().unwrap_or(false);
        return Some(Press::Listens { filtered });
    }
    is_now("turn").then_some(())?;
    let versions = said["heard"].as_array()?.iter().filter_map(version).collect();
    let heard = Heard {
        versions: settle(versions, &hints.names, &hints.last),
        last: hints.last.clone(),
        ended: said["ended"].as_bool()?,
        cut: said["cut"].as_bool().unwrap_or(true),
        over: said["over"]
            .as_bool()
            .filter(|over| *over)
            .map(|_| SAYING.with_borrow(String::clone)),
    };
    Some(Press::Heard(heard, said["sound"].as_str().map(str::to_owned)))
}

fn language(said: &Value) -> Option<Language> {
    Some(Language {
        id: said["id"].as_str()?.into(),
        name: said["name"].as_str()?.into(),
        yours: said["yours"].as_bool()?,
        installed: said["installed"].as_bool()?,
    })
}

fn version(said: &Value) -> Option<Version> {
    let word = |word: &Value| {
        Some(Word {
            text: word[0].as_str()?.into(),
            sure: word[1].as_f64()?,
            from: word[2].as_f64()?,
            to: word[3].as_f64()?,
        })
    };
    Some(Version {
        language: short(said["language"].as_str()?).into(),
        text: tidy(said["text"].as_str()?),
        words: said["words"].as_array()?.iter().filter_map(word).collect(),
    })
}

/// The main thread waits for events. This one means nothing, but ends the waiting.
fn wake(main: MainThreadMarker) {
    let nothing =
        NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
            NSEventType::ApplicationDefined,
            NSPoint::new(0.0, 0.0),
            NSEventModifierFlags::empty(),
            0.0,
            0,
            None,
            0,
            0,
            0,
        );
    if let Some(event) = nothing {
        NSApplication::sharedApplication(main).postEvent_atStart(&event, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTHING: Hints = Hints {
        names: vec![],
        last: String::new(),
    };

    #[test]
    fn a_spoken_answer_only_presses_the_buttons_of_its_own_question() {
        assert_eq!(button(false, true, true), Some(NSAlertFirstButtonReturn));
        assert_eq!(button(true, true, true), Some(NSAlertFirstButtonReturn + 1));
        assert_eq!(button(true, false, false), None);
        // The first button there can be "Download".
        assert_eq!(button(false, true, false), None);
    }

    #[test]
    fn only_hears_what_is_said_now() {
        let yes = json!([{"language": "en-US", "text": "Yes", "words": [["Yes", 0.9, 0.5, 1]]}]);
        let said = json!({"turn": 3, "heard": yes, "ended": true, "cut": false});
        let heard = Heard {
            versions: vec![Version {
                language: "en".into(),
                text: "Yes".into(),
                words: vec![Word {
                    text: "Yes".into(),
                    sure: 0.9,
                    from: 0.5,
                    to: 1.0,
                }],
            }],
            last: String::new(),
            ended: true,
            cut: false,
            over: None,
        };
        assert_eq!(understand(&said, 3, &NOTHING), Some(Press::Heard(heard, None)));
        let with_sound = json!({"turn": 3, "heard": [], "ended": true, "sound": "UklGRg=="});
        let Some(Press::Heard(nothing, Some(sound))) = understand(&with_sound, 3, &NOTHING) else {
            panic!("the other model may understand it");
        };
        assert_eq!((nothing.versions.len(), &*sound), (0, "UklGRg=="));
        assert_eq!(
            understand(&said, 4, &NOTHING),
            None,
            "that was before the question"
        );
        let off = json!({"turn": 0, "heard": yes, "ended": true});
        assert_eq!(understand(&off, 0, &NOTHING), None, "it is off");
        assert_eq!(understand(&json!({"turn": 3, "heard": yes}), 3, &NOTHING), None);
        let unsure = understand(&json!({"turn": 3, "heard": yes, "ended": true}), 3, &NOTHING);
        assert!(
            matches!(unsure, Some(Press::Heard(Heard { cut: true, .. }, None))),
            "it may be a rest"
        );
        assert_eq!(understand(&Value::Null, 3, &NOTHING), None);
    }

    #[test]
    fn puts_the_right_language_first() {
        let said = json!({"turn": 1, "ended": true, "heard": [
            {"language": "en-US", "text": "Text Dora", "words": [["Text", 0.9, 0, 1], ["Dora", 0.3, 1, 2]]},
            {"language": "tr-TR", "text": "Tek Burak", "words": [["Tek", 0.2, 0, 1], ["Burak", 0.6, 1, 2]]},
        ]});
        let hints = Hints {
            names: vec!["Burak".into()],
            last: "en".into(),
        };
        let Some(Press::Heard(heard, _)) = understand(&said, 1, &hints) else {
            panic!("it heard nothing");
        };
        assert_eq!((heard.text(), heard.versions.len()), ("Text Burak", 2));
    }

    #[test]
    fn trusts_no_filter_it_was_not_told_about() {
        let understand = |said: Value, turn| understand(&said, turn, &NOTHING);
        let filtered = |filtered| Some(Press::Listens { filtered });
        assert_eq!(understand(json!({"on": 3, "filtered": true}), 3), filtered(true));
        assert_eq!(understand(json!({"on": 3}), 3), filtered(false));
        assert_eq!(understand(json!({"on": 2, "filtered": true}), 3), None);
        let deaf = Some(Press::Deaf("microphone".into()));
        assert_eq!(understand(json!({"problem": "microphone"}), 0), deaf);
    }

    #[test]
    fn listens_in_your_languages_at_first() {
        let said = json!({"languages": [
            {"id": "en-US", "name": "English", "yours": true, "installed": true},
            {"id": "tr-TR", "name": "Turkish", "yours": true, "installed": false},
            {"id": "de-DE", "name": "German", "yours": false, "installed": true},
            {"id": "broken"},
        ]});
        let Some(Press::Languages(all)) = understand(&said, 0, &NOTHING) else {
            panic!("no languages");
        };
        assert_eq!(
            all.iter().map(|one| short(&one.id)).collect::<Vec<_>>(),
            ["en", "tr", "de"]
        );
        assert_eq!(
            chosen(&all, None, false),
            ["en-US"],
            "Turkish would have to be downloaded"
        );
        assert_eq!(
            chosen(&all, None, true),
            ["en-US", "de-DE"],
            "a test takes all there are"
        );
        let saved = |ids: &[&str]| Some(ids.iter().map(|id| (*id).to_owned()).collect());
        assert_eq!(chosen(&all, saved(&["de-DE", "xx-XX"]), false), ["de-DE"]);
        assert_eq!(
            chosen(&all, saved(&[]), false),
            [""; 0],
            "you turned all of them off"
        );
    }
}
