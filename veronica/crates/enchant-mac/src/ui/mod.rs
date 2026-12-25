//! What you see of Veronica, and how you stop it.

mod bar;
mod bubble;
mod ears;
pub mod form;
pub mod glass;
mod inbox;
mod keys;
mod menu;
pub mod motion;
pub mod pointer;
pub mod sprites;

use bar::Bar;
use ears::{Choice, Ears};
use enchant_core::hearing::listening::meant;
use enchant_core::hearing::{Moment, Order, Request, TIME_FOR_YES, begins_an_order, order};
use enchant_core::safety::control::Control;
use enchant_core::safety::policy::Policy;
use enchant_core::task::agent::{Answer, Approver, Outcome, Prompt};
use enchant_core::task::aloud;
use inbox::{Buttons, Press};
use motion::Spot;
use objc2::MainThreadMarker;
use objc2_app_kit::*;
use objc2_foundation::{NSString, ns_string};
use pointer::{Pointer, events};
use serde_json::Value;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// How long the pointer stays after the work is done.
const LINGER: Duration = Duration::from_millis(700);
/// While you type or read, nothing moves. While nothing is shown, only a key press can change that.
const TYPING: Duration = Duration::from_millis(50);
const ASLEEP: Duration = Duration::from_secs(3600);
/// How long it waits for more after you called it by its name.
const PATIENCE: Duration = Duration::from_secs(8);

enum Message {
    /// Answers with the moment it lands.
    Fly(Spot, Sender<Instant>),
    Ask(Prompt, Sender<Answer>),
    /// What it does right now.
    Tell(String),
    /// These are on the screen, so you may say them.
    Names(Vec<String>),
    /// The task with this number, and how it went.
    Finished(u64, Outcome),
}

/// What the main thread wants done.
pub enum Job {
    /// The bar opened, so a request is likely to come. A good time to read the screen.
    Look {
        /// Its number from `Control::start`.
        epoch: u64,
    },
    Do {
        /// Without a language if you typed it.
        request: Request,
        /// The languages you speak.
        among: Vec<String>,
        /// What macOS and the model heard, if you said it.
        heard: Option<Value>,
        /// You did not say its name, so it may be for somebody else in the room.
        overheard: bool,
        /// You said it, and can go on by voice.
        by_voice: bool,
        /// Its number from `Control::start`.
        epoch: u64,
        /// When you pressed Return.
        asked: Instant,
    },
}

/// How the working thread reaches the screen.
pub struct Ui(Sender<Message>);

impl Ui {
    /// Sends the pointer somewhere. Tells when it will land.
    pub fn fly(&self, to: Spot) -> Receiver<Instant> {
        let (tell, landing) = channel();
        let _ = self.0.send(Message::Fly(to, tell));
        landing
    }

    /// Returns whether anyone is still there to hear it.
    pub fn tell(&self, doing: &str) -> bool {
        self.0.send(Message::Tell(doing.into())).is_ok()
    }

    pub fn names(&self, names: Vec<String>) {
        let _ = self.0.send(Message::Names(names));
    }

    pub fn finished(&self, epoch: u64, outcome: Outcome) {
        let _ = self.0.send(Message::Finished(epoch, outcome));
    }

    /// A second way to reach it, for asking questions.
    pub fn also(&self) -> Self {
        Self(self.0.clone())
    }
}

impl Approver for Ui {
    fn ask(&mut self, prompt: &Prompt, control: &Control, epoch: u64) -> Answer {
        let (tell, answer) = channel();
        let _ = self.0.send(Message::Ask(prompt.clone(), tell));
        while control.allows(epoch) {
            match answer.recv_timeout(Duration::from_millis(20)) {
                Ok(answer) => return answer,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        Answer::No
    }
}

/// Does `work` on its own thread. This one keeps the pointer moving and listens for
/// Control+Escape, so neither ever waits for the work. Must be called on the main thread.
pub fn run<T: Send>(control: &Control, work: impl FnOnce(Ui) -> T + Send) -> Result<T, String> {
    let main = MainThreadMarker::new().ok_or("the pointer needs the main thread")?;
    let mut pointer = Pointer::new(main)?;
    keys::stops(control, main)?;
    let (ui, messages) = channel();
    thread::scope(|scope| {
        let worker = scope.spawn(move || work(Ui(ui)));
        let mut finished = false;
        while !finished || pointer.shown() {
            pointer.beat();
            for message in messages.try_iter() {
                match message {
                    Message::Fly(to, tell) => {
                        let _ = tell.send(pointer.fly(to));
                    }
                    Message::Ask(prompt, tell) => {
                        pointer.settle();
                        let _ = tell.send(ask(&prompt, "", main));
                    }
                    Message::Tell(_) | Message::Names(_) | Message::Finished(..) => {}
                }
            }
            if !finished && worker.is_finished() {
                finished = true;
                pointer.leave(LINGER);
            }
        }
        worker
            .join()
            .map_err(|_| "Veronica made a mistake and had to end the task.".into())
    })
}

/// Stays until you quit it: an icon in the menu bar, and a bar to type in. `work` gets a job for
/// everything you ask, on its own thread, and ends when there are no more. Must be called on the
/// main thread. One for tests has another shortcut, and hears sound files instead of you, if `sounds` lists them.
pub fn live(
    control: &Control,
    policy: &Mutex<Policy>,
    is_test: bool,
    sounds: Option<&str>,
    work: impl FnOnce(Ui, Receiver<Job>) + Send,
) -> Result<(), String> {
    let main = MainThreadMarker::new().ok_or("the bar needs the main thread")?;
    let policy = || policy.lock().unwrap_or_else(PoisonError::into_inner);
    let mut pointer = Pointer::new(main)?;
    keys::stops(control, main)?;
    let shortcut = keys::opens(is_test, main)?;
    let buttons = Buttons::new(main);
    let mut bar = Bar::new(main);
    // One for tests must not use your microphone.
    let mut ears = if is_test && sounds.is_none() {
        None
    } else {
        Ears::start(sounds)
    };
    let icon = menu::Icon::new(&buttons, shortcut, ears.is_some(), pointer.arrows(), main);
    icon.show(policy().mode());
    if let Some(ears) = &ears {
        icon.show_listening(ears);
    }
    menu::editing(&pointer.app, main);
    println!("{} opens the bar.", shortcut.name);

    thread::scope(|scope| {
        // Made in here, so that they are gone before it waits for the work to end.
        let ((ui, messages), (jobs, waiting)) = (channel(), channel());
        let worker = scope.spawn(move || work(Ui(ui), waiting));
        // The task that the pointer is showing.
        let mut current = 0;
        // You used the keyboard, so it does not listen until the bar opens again.
        let mut typed = false;
        // It listens until you tell it to stop. The other one is whether it already did before the bar opened.
        let (mut stays, mut stayed) = (false, false);
        // It looks at the screen, because you began to say something.
        let mut looks = false;
        // When you called it by its name, or said something after that.
        let mut called: Option<Instant> = None;
        // What you said last.
        let mut spoken: Option<Request> = None;
        // You did not say its name, so it may be for somebody else.
        let mut overheard = false;
        // Whether you said what it is doing now.
        let mut by_voice = false;
        // The sentence that a better model hears again, and whether it is certainly meant for Veronica.
        let mut again: Option<(u64, bool)> = None;
        // Whether you said what it is doing now, also if it cannot take a yes.
        let mut aloud = false;
        // What each of the two heard, for the log.
        let mut heard_as: Option<Value> = None;
        // The question next to the pointer, and since when.
        let mut asking: Option<(Sender<Answer>, Instant)> = None;
        // The language that is being downloaded.
        let mut fetching: Option<String> = None;
        // Why it cannot listen.
        let mut deaf: Option<String> = None;
        while !worker.is_finished() {
            pointer.fit(main);
            pointer.lives_at(icon.tip(main));
            pointer.draw();
            bar.stays = stays;
            bar.talks = ears.as_ref().is_some_and(Ears::talks);
            bar.beat();
            typed |= bar.typed();
            // Whoever types from the start does not want to be listened to.
            stays &= !typed || stayed;
            if bar.attends() && is_left_alone(called, again.is_some()) {
                called = None;
                inbox::put(Press::Rest);
            }
            if asking.as_ref().is_some_and(|(_, at)| at.elapsed() > TIME_FOR_YES) && !bar.talks {
                inbox::put(Press::Answered(false));
            }
            // Whether what you say is for it, also without its name.
            let mut listens = false;
            if let Some(ears) = &mut ears {
                let is_there = bar.attends() || bar.working() || bar.written().is_some();
                let with_bar = (ears.is(Choice::InBar) || called.is_some()) && !typed && is_there;
                listens = with_bar || stays && !typed;
                ears.listen(listens || ears.is(Choice::ByName));
            }
            // It stays out as long as there is something to do or to read.
            if !bar.working() && !bar.tells() {
                pointer.leave(LINGER);
            }
            icon.look(pointer.shown(), listens && deaf.is_none(), main);
            let wait = if bar.working() || pointer.moves() {
                pointer.until_next()
            } else if bar.waits() || pointer.shown() || icon.moves() {
                TYPING
            } else {
                ASLEEP
            };
            events(&pointer.app, wait, &|event| bar.takes(event), &|| {
                !inbox::is_empty()
            });

            while let Some(press) = inbox::take() {
                match press.meaning(bar.has_new_text()) {
                    Press::Open | Press::Enter if bar.working() => {}
                    Press::Open | Press::Enter if bar.typing() => inbox::put(Press::Close),
                    Press::Open | Press::Enter => {
                        // Return and stop both end this look.
                        let epoch = control.start();
                        let _ = jobs.send(Job::Look { epoch });
                        bar.open();
                        (typed, called, again) = (false, None, None);
                        stayed = stays;
                        if let Some(ears) = &mut ears {
                            ears.hush();
                            ears.rouse();
                            stays |= deaf.is_none() && ears.is(Choice::InBar) && ears.is(Choice::Stay);
                        }
                        if let Some(why) = &deaf {
                            bar.hint(why);
                        } else if ears
                            .as_ref()
                            .is_some_and(|ears| ears.is(Choice::InBar) && ears.is_on())
                        {
                            bar.hint(bar::SPEAK);
                        }
                    }
                    Press::Listens { .. } => {
                        deaf = None;
                        if called.is_some() || ears.as_ref().is_some_and(|ears| ears.is(Choice::InBar)) {
                            bar.hint(bar::SPEAK);
                        }
                    }
                    Press::Deaf(why) => {
                        let why = how_to_hear(&why);
                        bar.hint(why);
                        if why != NOT_NOW {
                            // It will not get better by waiting.
                            stays = false;
                            if bar.listening() {
                                bar.close();
                            }
                        }
                        deaf = Some(why.into());
                    }
                    Press::Listen(choice) => {
                        if let Some(ears) = &mut ears {
                            ears.switch(choice);
                            if !ears.is(Choice::Aloud) {
                                ears.hush();
                            }
                            if !ears.is(Choice::Stay) {
                                stays = false;
                                if bar.listening() {
                                    bar.close();
                                }
                            }
                            icon.show_listening(ears);
                        }
                    }
                    Press::Languages(all) => {
                        if let Some(ears) = &mut ears {
                            let is_there = |id: &String| all.iter().any(|one| one.id == *id && one.installed);
                            fetching = fetching.filter(|id| !is_there(id));
                            ears.meet(all);
                            icon.show_languages(ears, fetching.as_deref(), &buttons, main);
                        }
                    }
                    Press::Speak(place) => {
                        let Some(ears) = &mut ears else { continue };
                        let Some(language) = ears.languages.get(place).cloned() else {
                            continue;
                        };
                        let is_on = ears.speaks(&language);
                        if !is_on && ears.is_full() {
                            tell(TOO_MANY.0, TOO_MANY.1, main);
                            continue;
                        }
                        if !language.installed {
                            if fetching.is_some() || !may_fetch(&language.name, main) {
                                continue;
                            }
                            fetching = Some(language.id.clone());
                        }
                        // One that you chose before, but that is gone, is only downloaded again.
                        if language.installed || !is_on {
                            ears.choose(&language.id);
                        }
                        if fetching.as_ref() == Some(&language.id) {
                            ears.fetch(&language.id);
                        }
                        icon.show_languages(ears, fetching.as_deref(), &buttons, main);
                    }
                    Press::NotFetched(id) => {
                        fetching = None;
                        if let Some(ears) = &mut ears {
                            let name = ears.languages.iter().find(|one| one.id == id);
                            let name = name.map_or(id.clone(), |one| one.name.clone());
                            tell(
                                &format!("{name} could not be downloaded"),
                                "Please try it again later.",
                                main,
                            );
                            icon.show_languages(ears, None, &buttons, main);
                        }
                    }
                    Press::Heard(heard, sound) => {
                        if listens {
                            icon.hears();
                        }
                        // You are still speaking.
                        called = called.map(|_| Instant::now());
                        let moment = if bar.working() {
                            Moment::Working
                        } else if bar.attends() {
                            Moment::Bar
                        } else if let Some(since) = bar.written() {
                            Moment::Written {
                                can_say_yes: ears.as_ref().is_some_and(Ears::can_take_a_yes),
                                since,
                                stays,
                            }
                        } else if stays {
                            Moment::Listening
                        } else {
                            Moment::Waiting
                        };
                        let by_name = ears.as_ref().is_some_and(|ears| ears.is(Choice::ByName));
                        let is_meant = match moment {
                            Moment::Waiting => by_name,
                            Moment::Bar => !typed,
                            // "Stop" always counts.
                            _ => true,
                        };
                        let order = order(moment, &heard).filter(|_| is_meant);
                        // The words on the screen help to hear the rest right.
                        if !looks && begins_an_order(moment, &heard) {
                            looks = true;
                            let epoch = control.start();
                            let _ = jobs.send(Job::Look { epoch });
                            if let Some(ears) = &ears {
                                ears.rouse();
                            }
                        }
                        if let (Moment::Waiting, Some(Order::Show(_) | Order::Do(_))) = (moment, &order) {
                            let epoch = control.start();
                            let _ = jobs.send(Job::Look { epoch });
                            bar.call();
                            (typed, called) = (false, Some(Instant::now()));
                            if let Some(ears) = &mut ears {
                                ears.hush();
                                ears.rouse();
                                stays = ears.is(Choice::Stay);
                                stayed = stays;
                            }
                        }
                        let is_heard = match (&order, moment) {
                            // This has rules of its own, and nobody else can say it.
                            (Some(Order::Do(request)), Moment::Written { .. }) => request.text != "send it",
                            (Some(Order::Do(_) | Order::Maybe(_)), _) => true,
                            // Nothing that makes sense. The other one may do better.
                            (None, Moment::Bar) => is_meant && heard.ended && heard.over.is_none(),
                            (None, Moment::Listening) => heard.ended && heard.over.is_none() && !heard.cut,
                            _ => false,
                        };
                        if let (true, Some(sound), Some(ears)) = (is_heard, sound, &mut ears) {
                            let is_certain = matches!(order, Some(Order::Do(_))) || moment == Moment::Bar;
                            let first = match order {
                                Some(Order::Do(request) | Order::Maybe(request)) => Some(request),
                                _ => None,
                            };
                            if let Some(first) = &first {
                                bar.hear(&first.text);
                            }
                            again = Some((ears.hear_again(first, sound), is_certain));
                            continue;
                        }
                        match order {
                            Some(Order::Show(text)) => bar.hear(&text),
                            Some(Order::Do(request)) => {
                                bar.hear(&request.text);
                                if let Some(ears) = &ears {
                                    ears.go_on_in(&request.language);
                                }
                                spoken = Some(request);
                                inbox::put(Press::Submit);
                            }
                            Some(Order::Close) => inbox::put(Press::Rest),
                            Some(Order::Sleep) => inbox::put(Press::Sleep),
                            Some(Order::Hush) => {
                                if let Some(ears) = &mut ears {
                                    ears.hush();
                                }
                            }
                            Some(Order::Stop) => keys::stop(),
                            None if heard.ended && heard.over.is_none() => {
                                not_for_it(control, &mut looks, &bar)
                            }
                            // It was its own voice, which goes on.
                            None if heard.ended && std::mem::take(&mut looks) => control.stop(),
                            // Without its sound nobody can tell.
                            Some(Order::Yes | Order::No | Order::Maybe(_)) | None => {}
                        }
                    }
                    Press::Understood(number, request, both) => {
                        // You may have stopped it, or gone on typing.
                        let Some((_, is_certain)) = again.take_if(|(waits, _)| *waits == number) else {
                            continue;
                        };
                        if typed || bar.working() {
                            continue;
                        }
                        match request.and_then(|request| meant(request, is_certain)) {
                            Some(Order::Do(request)) => {
                                bar.hear(&request.text);
                                if let Some(ears) = &ears {
                                    ears.go_on_in(&request.language);
                                }
                                spoken = Some(request);
                                overheard = !is_certain;
                                heard_as = Some(both);
                                inbox::put(Press::Submit);
                            }
                            Some(Order::Sleep) => inbox::put(Press::Sleep),
                            Some(Order::Close) => inbox::put(Press::Rest),
                            // You were talking to somebody else.
                            _ => not_for_it(control, &mut looks, &bar),
                        }
                    }
                    Press::Said => {
                        bar.said();
                        if let Some((_, since)) = &mut asking {
                            *since = Instant::now();
                        }
                    }
                    Press::Answered(yes) => {
                        if let Some((tell, _)) = asking.take() {
                            if let Some(ears) = &mut ears {
                                ears.has_answer();
                            }
                            bar.work();
                            let _ = tell.send(if yes { Answer::Once } else { Answer::No });
                        }
                    }
                    Press::Submit => {
                        // From here on you are waiting, also while the bar gives the keyboard back.
                        let asked = Instant::now();
                        let said = if !bar.typing() && spoken.is_some() {
                            bar.work();
                            spoken.as_ref().map(|request| request.text.clone())
                        } else {
                            bar.submit()
                        };
                        if let Some(text) = said {
                            let epoch = control.start();
                            current = epoch;
                            let language = spoken.take().filter(|said| said.text == text);
                            by_voice = language.is_some() && ears.as_ref().is_some_and(Ears::can_take_a_yes);
                            aloud = language.is_some();
                            overheard &= aloud;
                            if !overheard {
                                pointer.wake();
                            }
                            (looks, called) = (false, None);
                            // While it works you can say "stop", also if you typed.
                            typed &= !stays;
                            if let Some(ears) = &mut ears {
                                ears.hush();
                            }
                            let _ = jobs.send(Job::Do {
                                request: language.unwrap_or(Request {
                                    text,
                                    language: String::new(),
                                }),
                                among: ears.as_ref().map(Ears::spoken).unwrap_or_default(),
                                heard: heard_as.take(),
                                overheard: std::mem::take(&mut overheard),
                                by_voice,
                                epoch,
                                asked,
                            });
                        }
                    }
                    Press::Rest | Press::Close if bar.working() => {}
                    press @ (Press::Rest | Press::Close) => {
                        again = None;
                        // Nobody needs the look any more.
                        if bar.attends() || looks {
                            control.stop();
                        }
                        (looks, called) = (false, None);
                        if let Some(ears) = &mut ears {
                            ears.hush();
                        }
                        stays &= press == Press::Rest;
                        typed &= !stays;
                        bar.stays = stays;
                        bar.rest();
                    }
                    Press::Sleep => {
                        if bar.working() {
                            current = 0;
                            icon.tell(menu::RESTS, main);
                            pointer.leave(Duration::ZERO);
                        }
                        control.stop();
                        asking = None;
                        (stays, looks, again, called) = (false, false, None, None);
                        bar.close();
                        if let Some(ears) = &mut ears {
                            ears.hush();
                            ears.say(aloud::GOODBYE);
                        }
                    }
                    Press::Stop => {
                        again = None;
                        control.stop();
                        if let (Some(_), Some(ears)) = (asking.take(), &mut ears) {
                            ears.has_answer();
                        }
                        if let Some(ears) = &mut ears {
                            ears.hush();
                        }
                        if bar.attends() || bar.written().is_some() || bar.listening() {
                            (stays, looks) = (false, false);
                            bar.close();
                        } else if bar.working() {
                            // The work itself needs a moment to notice. You do not have to wait.
                            current = 0;
                            icon.tell(menu::RESTS, main);
                            bar.finish(&Outcome::Stopped, pointer.spot());
                            pointer.leave(Duration::ZERO);
                        }
                    }
                    Press::Mode(mode) => {
                        policy().set_mode(mode);
                        icon.show(mode);
                    }
                    Press::Quit => {
                        control.stop();
                        // Without these two ends, the work ends too.
                        return Ok(());
                    }
                }
            }
            for message in messages.try_iter() {
                match message {
                    Message::Fly(to, tell) => {
                        let _ = tell.send(pointer.fly(to));
                    }
                    // You stopped that task, so nobody needs to know.
                    Message::Ask(_, tell) if current == 0 => {
                        let _ = tell.send(Answer::No);
                    }
                    Message::Ask(prompt, tell)
                        if by_voice
                            && prompt.can_say_yes
                            && ears.as_ref().is_some_and(Ears::can_take_a_yes) =>
                    {
                        bar.ask(&question(&prompt), pointer.spot());
                        if let Some(ears) = &mut ears {
                            ears.await_answer(true);
                            ears.say(&aloud::question(&prompt, true));
                        }
                        asking = Some((tell, Instant::now()));
                    }
                    Message::Ask(prompt, tell) => {
                        let hint = match &ears {
                            Some(ears) if ears.can_take_a_yes() && prompt.can_say_yes => {
                                "You can say yes or no."
                            }
                            Some(ears) if ears.is_on() => "Saying yes is not enough for this. Please click.",
                            _ => "",
                        };
                        pointer.settle();
                        let show = || ask(&prompt, hint, main);
                        if let Some(ears) = ears.as_mut().filter(|_| aloud) {
                            let is_enough = ears.can_take_a_yes() && prompt.can_say_yes;
                            ears.say(&aloud::question(&prompt, is_enough));
                        }
                        let _ = tell.send(match &mut ears {
                            Some(ears) => ears.during(prompt.can_say_yes, show),
                            None => show(),
                        });
                        if let Some(ears) = &mut ears {
                            ears.hush();
                        }
                    }
                    Message::Tell(doing) => icon.tell(&doing, main),
                    Message::Names(names) => {
                        if let Some(ears) = &mut ears {
                            ears.learn(&names);
                        }
                    }
                    Message::Finished(epoch, _) if epoch != current => {}
                    Message::Finished(_, Outcome::NotMeant) => {
                        icon.tell(menu::RESTS, main);
                        control.stop();
                        bar.rest();
                        pointer.leave(Duration::ZERO);
                    }
                    Message::Finished(_, outcome) => {
                        icon.tell(menu::RESTS, main);
                        bar.finish(&outcome, pointer.spot());
                        let says = aloud::result(&outcome).filter(|_| aloud);
                        if let (Some(says), Some(ears)) = (says, &mut ears) {
                            ears.say(&says);
                        }
                    }
                }
            }
        }
        Err("Veronica made a mistake and had to end.".into())
    })
}

/// You were talking to somebody else. What it shows of that goes away again, but not an answer that you may be reading.
fn not_for_it(control: &Control, looks: &mut bool, bar: &Bar) {
    if std::mem::take(looks) {
        control.stop();
    }
    if bar.listening() {
        inbox::put(Press::Rest);
    }
}

/// You called it, and nothing came of that. From then on what is said in the room is not for it any more.
/// `called` is when it heard you last, and `hears_again` whether it still finds out what you said.
fn is_left_alone(called: Option<Instant>, hears_again: bool) -> bool {
    called.is_some_and(|at| at.elapsed() > PATIENCE) && !hears_again
}

const NOT_NOW: &str = "Type. The microphone does not work.";

/// What to do so that it can listen.
fn how_to_hear(why: &str) -> &'static str {
    match why {
        "microphone" => "Type, or allow the microphone first.",
        "language" => "Type, or choose a language first.",
        _ => NOT_NOW,
    }
}

/// The question next to the pointer, for someone who speaks.
fn question(prompt: &Prompt) -> String {
    let mut action = prompt.action.chars();
    let first = action
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default();
    let all = format!("{first}{}? {}", action.as_str(), prompt.reason);
    format!("{} Say yes or no.", all.trim())
}

/// Floats above everything, but leaves the keyboard to the app you are in, so typing on cannot
/// answer it by accident. Even then, Return and Escape would mean no.
fn ask(prompt: &Prompt, by_voice: &str, main: MainThreadMarker) -> Answer {
    let alert = NSAlert::new(main);
    alert.setMessageText(&NSString::from_str(&format!(
        "Veronica wants to {}",
        prompt.action
    )));
    alert.setInformativeText(&NSString::from_str(
        format!("{}\n{by_voice}", prompt.reason).trim(),
    ));
    alert.addButtonWithTitle(ns_string!("Don't Allow"));
    let mut yes = vec![(ns_string!("Allow Once"), Answer::Once)];
    if prompt.can_allow_for_task {
        yes.push((ns_string!("Allow for This Task"), Answer::ForTask));
    }
    for (title, _) in &yes {
        alert.addButtonWithTitle(title).setKeyEquivalent(ns_string!(""));
    }
    // A click on it must not take you out of the app you are in either.
    if let Ok(panel) = alert.window().downcast::<NSPanel>() {
        panel.setStyleMask(panel.styleMask() | NSWindowStyleMask::NonactivatingPanel);
    }
    let said = alert.runModal() - NSAlertFirstButtonReturn;
    let chosen = usize::try_from(said - 1).ok().and_then(|i| yes.get(i));
    chosen.map_or(Answer::No, |(_, answer)| *answer)
}

const TOO_MANY: (&str, &str) = (
    "Veronica can listen in five languages at once",
    "Turn off another one first.",
);

/// Nothing is ever downloaded without this question.
fn may_fetch(language: &str, main: MainThreadMarker) -> bool {
    let alert = says(
        &format!("Download {language}?"),
        "macOS gets it from Apple. It needs about 600 MB, and mostly takes a minute or two. After that, what you say \
         stays on this Mac.",
        main,
    );
    alert.addButtonWithTitle(ns_string!("Download"));
    alert.addButtonWithTitle(ns_string!("Cancel"));
    alert.runModal() == NSAlertFirstButtonReturn
}

fn tell(what: &str, more: &str, main: MainThreadMarker) {
    says(what, more, main).runModal();
}

/// In front of everything, since you just used Veronica's menu.
fn says(what: &str, more: &str, main: MainThreadMarker) -> objc2::rc::Retained<NSAlert> {
    NSApplication::sharedApplication(main).activate();
    let alert = NSAlert::new(main);
    alert.setMessageText(&NSString::from_str(what));
    alert.setInformativeText(&NSString::from_str(more));
    alert
}

/// Tells the person why Veronica cannot start.
pub fn notice(why: &str) {
    if let Some(main) = MainThreadMarker::new() {
        let app = NSApplication::sharedApplication(main);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        tell("Veronica could not start", why, main);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_that_came_to_nothing_ends() {
        let long_ago = Instant::now().checked_sub(PATIENCE + Duration::from_secs(1));
        assert!(
            is_left_alone(long_ago, false),
            "also after words that were only noise"
        );
        assert!(!is_left_alone(long_ago, true), "it still hears them again");
        assert!(!is_left_alone(Some(Instant::now()), false));
        assert!(!is_left_alone(None, false), "you opened it yourself");
    }

    #[test]
    fn the_question_next_to_the_pointer_says_what_and_why() {
        let prompt = |reason: &str| Prompt {
            action: "send \"hey\" to ozan in Chats".into(),
            reason: reason.into(),
            can_allow_for_task: false,
            can_say_yes: true,
        };
        assert_eq!(
            question(&prompt("")),
            "Send \"hey\" to ozan in Chats? Say yes or no."
        );
        assert_eq!(
            question(&prompt("You wrote \"osan\".")),
            "Send \"hey\" to ozan in Chats? You wrote \"osan\". Say yes or no."
        );
    }
}
