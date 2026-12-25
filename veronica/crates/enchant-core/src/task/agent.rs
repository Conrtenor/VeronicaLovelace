//! One request from start to finish: see, pick, check permission, act.

use crate::action::{Action, Button, Leaving, Point, Way};
use crate::hearing::about::{Mac, is_about};
use crate::hearing::{tidy, worth_knowing};
use crate::models::amounts;
use crate::models::answerer::Who;
use crate::models::beyond::{self, Whole};
use crate::models::calendar::{self, Day};
use crate::models::form::{self, Detail, Form};
use crate::models::leaving;
use crate::models::looker::{Place, Seen, close_up};
use crate::models::matcher::{self, SUBMENU};
use crate::models::messages;
use crate::models::moments::{self, Missing, Place as Spot, When};
use crate::models::page::Page;
use crate::models::picker::{self, Choice, Pick};
use crate::models::places;
use crate::models::planner;
use crate::models::reader::Said;
use crate::models::rows;
use crate::models::server::ModelError;
use crate::models::sorter::{self, Part};
use crate::models::splitter::{self, Step};
use crate::models::wording;
use crate::models::{order, orders};
use crate::safety::control::Control;
use crate::safety::policy::{Policy, Target, Verdict};
use crate::task::clock::{Instant, sleep};
use crate::task::journal::{Journal, may_hold_password, without_words};
use crate::task::long::{self, Helper};
use crate::view::{Commands, Item, Rect, View};
use going::Leaves;
use regex::Regex;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use std::mem::{replace, take};
use std::sync::LazyLock;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

mod across;
mod desk;
#[cfg(test)]
mod desk_tests;
mod going;
#[cfg(test)]
mod going_tests;
mod questions;
mod scrolling;
#[cfg(test)]
mod scrolling_tests;
#[cfg(test)]
mod tests;
mod writing;
#[cfg(test)]
mod writing_tests;

/// The assistant's eyes and hands. There is one version per operating system.
pub trait Body {
    /// Is there an app with this name on the computer?
    fn has_app(&self, name: &str) -> bool;
    /// Is this app running?
    fn is_open(&self, _app: &str) -> bool {
        false
    }
    /// The names of all apps that are open.
    fn open_apps(&self) -> Vec<String> {
        vec![]
    }
    /// Everything with a name in the front app.
    fn view(&mut self) -> Result<View, String>;
    /// The window of the last view as a small PNG, or one part of it as a sharp one, and where that is
    /// on the screen.
    fn picture(&mut self, part: Option<Rect>) -> Result<(Vec<u8>, Rect), String>;
    /// What each of the icons in this view looks like now. The same picture has the same number,
    /// and an empty one has none.
    fn looks(&mut self, view: &View) -> Result<Vec<Option<u64>>, String>;
    /// The icon at this position as a PNG. Only after `looks`.
    fn icon(&mut self, which: usize) -> Result<Vec<u8>, String>;
    /// What this icon is, if it is one that comes with the system. Only after `looks`.
    fn known(&mut self, _which: usize) -> Option<String> {
        None
    }
    /// Sends the pointer there, so the person sees what comes next. Does not wait for it.
    fn point(&mut self, at: Point);
    /// Shows the person what it does right now.
    fn tell(&mut self, _doing: &str) {}
    /// The commands in a closed menu, or in all of them. Their place is that of the menu.
    fn commands(&mut self, menu: Option<&Item>) -> Commands;
    /// What there is to choose from in this list, which was just opened. Waits for it, and gives
    /// nothing if there is no such list.
    fn choices(&mut self, list: &Item) -> Vec<Item>;
    /// Does this button say itself that it opens something, like a menu on a page?
    fn opens(&mut self, _button: &Item) -> bool {
        false
    }
    /// The same if a click did not open it. Some lists only open for the mouse or a key.
    fn choices_by_key(&mut self, _list: &Item) -> Vec<Item> {
        vec![]
    }
    /// What this field offers for the words that were just typed into it, if it only takes such things.
    fn offers(&mut self, _field: &Item, _text: &str) -> Vec<Item> {
        vec![]
    }
    /// All that this list opened, if it may be a calendar. Waits until that is something else than `before`,
    /// and gives nothing if it stays the same.
    fn calendar(&mut self, _list: &Item, _before: &[Item]) -> Vec<Item> {
        vec![]
    }
    fn today(&self) -> Day;
    /// The time of day, as people write it.
    fn clock(&self) -> String {
        String::new()
    }
    /// Everything that is written in the front window, also further down.
    fn page(&mut self) -> Result<Page, String>;
    /// Can you see these words, at this place? What is further down is there, but out of sight.
    fn shows(&mut self, _place: &Rect) -> bool {
        false
    }
    /// Waits until this list shows what was chosen in it. `false` if it did not take the choice.
    fn took(&mut self, list: &Item, choice: &Item) -> bool;
    /// Closes this list, and nothing in it is chosen.
    fn close(&mut self, list: &Item);
    /// Everything in the window, also what is out of sight. `None` if it cannot tell.
    fn whole(&mut self) -> Option<Whole> {
        None
    }
    /// How far the page went to the right and down with the last `Scroll` or `Show`, in points.
    fn moved(&mut self) -> (f64, f64) {
        (0.0, 0.0)
    }
    /// What this action would land on right now. `None` if that is no longer `expected`.
    fn target(&mut self, action: &Action, expected: Option<&Item>) -> Option<Target>;
    /// Does it.
    fn act(&mut self, action: &Action, control: &Control, epoch: u64) -> Result<(), String>;
    /// The next click is one of the mouse, also on what can be pressed without it. Some pages only listen to that.
    fn by_mouse(&mut self) {}
}

/// Decides what to do. The real one is a model.
pub trait Mind {
    /// Tells it that a question about this screen is likely to come. Returns at once.
    fn read_ahead(&mut self, _: &View) {}
    /// Splits a request into steps.
    fn split(
        &mut self,
        request: &str,
        is_app: &dyn Fn(&str) -> bool,
        control: &Control,
        epoch: u64,
    ) -> Result<Vec<Step>, ModelError>;
    fn pick(
        &mut self,
        view: &View,
        request: &str,
        control: &Control,
        epoch: u64,
    ) -> Result<Choice, ModelError>;
    /// Finds a place for every detail of a request that may have several.
    fn fill(&mut self, view: &View, request: &str, control: &Control, epoch: u64)
    -> Result<Form, ModelError>;
    /// What a button for this is usually called.
    fn usual_name(&mut self, request: &str, control: &Control, epoch: u64) -> Result<String, ModelError>;
    /// What to open if a page does not answer this question.
    fn leads_to(
        &mut self,
        view: &View,
        question: &str,
        control: &Control,
        epoch: u64,
    ) -> Result<Option<Pick>, ModelError>;
    /// Answers a question from a text, and says which lines it has that from.
    fn answer_from(
        &mut self,
        who: Who,
        prompt: &str,
        control: &Control,
        epoch: u64,
    ) -> Result<Said, ModelError>;
    /// Makes a plan for something that takes several pages.
    fn plan(
        &mut self,
        request: &str,
        control: &Control,
        epoch: u64,
    ) -> Result<Vec<planner::Part>, ModelError>;
    /// Who answers the small questions while a plan is carried out. `None` if nobody can.
    fn helper<'a>(&'a mut self, control: &'a Control, epoch: u64) -> Option<Box<dyn Helper + 'a>>;
    /// That is over now, and simple things come again.
    fn planned(&mut self) {}
    /// Which way it scrolled last, for "scroll more".
    fn way(&mut self) -> &mut Option<Way>;
    /// Whether the last request was to scroll, and nothing else. Then "a little more" is about that.
    fn scrolled(&mut self) -> &mut bool;
    /// What it said about an icon that looks like this. `None` if it has not seen one.
    fn knows(&self, look: u64) -> Option<String>;
    /// An icon that looks like this has this name.
    fn remember(&mut self, look: u64, name: String);
    /// Says what this icon is, and remembers that. It looks like this number.
    fn learn(&mut self, png: &[u8], look: u64, control: &Control, epoch: u64) -> Result<(), ModelError>;
    /// Points to about where it must be in a small picture of the whole window.
    fn point(
        &mut self,
        png: &[u8],
        request: &str,
        control: &Control,
        epoch: u64,
    ) -> Result<Place, ModelError>;
    /// Finds it exactly in a close-up, or tells that it is not there.
    fn find(
        &mut self,
        png: &[u8],
        request: &str,
        control: &Control,
        epoch: u64,
    ) -> Result<Option<Seen>, ModelError>;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Prompt {
    /// For example: click "Send" in Mail
    pub action: String,
    pub reason: String,
    /// Offer "For this task" only when this is true.
    pub can_allow_for_task: bool,
    /// A spoken yes is enough. Otherwise it needs a click.
    pub can_say_yes: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Answer {
    Once,
    ForTask,
    No,
}

/// A text that stands in a chat and waits for you to say "send it".
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub text: String,
    /// The name you said, or nothing for the open chat.
    who: String,
    /// The name of the chat, and the app it is in.
    chat: String,
    app: String,
    /// The task that wrote it. You see it once that is over.
    task: u64,
    at: Instant,
}

/// After this, "send it" gets a question again.
const TO_SEND: Duration = Duration::from_secs(120);

pub trait Approver {
    /// Asks the person. Must return soon after the task is stopped.
    fn ask(&mut self, prompt: &Prompt, control: &Control, epoch: u64) -> Answer;
    /// Where a text can wait until you say "send it". `None` if you typed this request.
    fn waiting(&mut self) -> Option<&mut Option<Draft>> {
        None
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// What was done, for example: click "Search" in Finder
    Done(String),
    /// You asked something, and this is the answer.
    Answer(String),
    /// Nothing on the screen fits this part of the request. The person has to help.
    NotFound(String),
    Failed(String),
    Stopped,
    /// The person said no to this.
    Declined(String),
    /// A text is written, and "send it" sends it.
    Written(String),
    Stuck(String),
    /// You talked to somebody else.
    NotMeant,
}

/// How often it looks again because the screen changed under it.
const MAX_LOOKS: usize = 5;
/// How often it tries the same thing on the same screen.
const MAX_TRIES: usize = 2;
/// Requests with this many words may be the name of a command in a menu. Those come first.
const SHORT: usize = 5;
/// How sure the picture must be about something that the list knows, but did not choose. When it
/// was wrong about such things it was 6 to 34% sure, and when it was right mostly over 60%.
const SURE_AGAINST_LIST: f64 = 0.6;
/// How sure it must be about one of several things that all have your words in their names. When it only took
/// the first one, it was 58 to 79% sure.
const SURE_AMONG_LIKE: f64 = 0.8;
/// For an icon, after nothing on the whole list was right. In 42 such requests this gave 4 right
/// ones and 1 wrong one, and the picture 2 right ones and 8 wrong ones.
const SURE_OF_ICON: f64 = 0.8;
/// Menus with more commands than this are left out when it looks in all of them.
const LONG_MENU: usize = 80;
/// Of lists longer than this, the model only gets what has one of your words in its name.
const LONG_LIST: usize = 30;
/// With more letters than this in all commands, submenus are left out. The model has no room for them.
const MANY_COMMANDS: usize = 12_000;
/// Time between two looks while it waits for the screen to stand still.
const PAUSE: Duration = Duration::from_millis(if cfg!(test) { 2 } else { 40 });
/// How long an app gets to answer a step before we take it that nothing will change.
const REACTION: Duration = Duration::from_millis(if cfg!(test) { 15 } else { 600 });
/// How long it waits for more to load if it cannot find what it needs.
const LOADING: Duration = Duration::from_millis(if cfg!(test) { 60 } else { 1200 });
/// The same if it was a click on the page that is open already. Mostly that changes nothing.
const SAME_PAGE: Duration = Duration::from_millis(if cfg!(test) { 10 } else { 400 });
/// How long a website may take until it is there.
const ARRIVING: Duration = Duration::from_millis(if cfg!(test) { 200 } else { 9000 });
/// After scrolling, the new part is there at once.
const SCROLLING: Duration = Duration::from_millis(if cfg!(test) { 15 } else { 200 });
/// How often it goes further down for something that you did not see.
const MAX_PAGES: usize = 5;
/// How many closed lists it looks into before it gives up.
const MAX_LISTS: usize = 6;
/// How many pages of a calendar it turns. That is two years.
const MAX_MONTHS: usize = 24;
/// Less than this, and it first looks for a better place than a field.
const SURE_TO_TYPE: f64 = 0.85;
/// Some screens never stand still. After this it works with what it sees.
const RESTLESS: Duration = Duration::from_millis(1500);

/// Carries out one request. `epoch` is its number from `Control::start`, given to it the moment the
/// person asked, so that a stop also counts before this begins. This is the only place that calls `Body::act`, so nothing happens
/// without a permission check.
#[allow(clippy::too_many_arguments)]
pub fn run_task(
    request: &str,
    mind: &mut dyn Mind,
    body: &mut dyn Body,
    approver: &mut dyn Approver,
    policy: &Mutex<Policy>,
    control: &Control,
    epoch: u64,
    journal: &mut Journal,
) -> Outcome {
    let mut request = tidy(request);
    let mut is_unclear = false;
    if let Some(whole) = crate::models::scrolling::goes_on(&request) {
        if std::mem::take(mind.scrolled()) {
            request = whole;
        } else {
            // One word can be the name of a button.
            is_unclear = request.contains(' ');
        }
    }
    *mind.scrolled() = false;
    let is_scroll = crate::models::scrolling::parse(&request).is_some();
    let request = &request;
    let mut task = Task {
        mind,
        body,
        approver,
        policy,
        control,
        epoch,
        journal,
        secret: may_hold_password(request),
        with_names: None,
        next: None,
        ahead: None,
        in_lists: vec![],
        single: None,
        maybe: None,
        guess: None,
        is_order: orders::is_order(request),
        looked_in: None,
        sure: 0.0,
        today: None,
        seen: None,
        step: String::new(),
        is_last: false,
        is_elsewhere: false,
        may_scroll: None,
        batch: None,
        has_begun: false,
        has_changed: false,
        has_no_chat: false,
        early: None,
    };
    task.log("started", Value::Null);
    let outcome = task.still_running().and_then(|()| match is_unclear {
        true => Err(Outcome::Failed("More of what?".into())),
        false => task.run(request),
    });
    let outcome = outcome.unwrap_or_else(|end| end);
    *task.mind.scrolled() = is_scroll && matches!(outcome, Outcome::Done(_));
    // Only now is it known whether there was a password in it.
    task.log("request", json!(request));
    task.log("outcome", json!(format!("{outcome:?}")));
    if control.allows(epoch) {
        control.stop();
    }
    lock(policy).end_task();
    outcome
}

/// Everything in the front app, once that tells what is in it. `None` if `epoch` was stopped first.
fn awake(body: &mut dyn Body, control: &Control, epoch: u64) -> Result<Option<View>, String> {
    loop {
        let view = body.view()?;
        if !view.waking {
            return Ok(Some(view));
        }
        if !control.allows(epoch) {
            return Ok(None);
        }
        sleep(PAUSE);
    }
}

/// You did not say its name. Is this about something on this Mac, or do you talk to somebody in the room? `request` is in
/// English, and `said` in this `language`.
pub fn is_for_this_mac(
    request: &str,
    said: &str,
    language: &str,
    mind: &mut dyn Mind,
    body: &mut dyn Body,
) -> bool {
    let mut shown = body.open_apps();
    if let Ok(view) = body.view() {
        shown.extend([view.app_name.clone(), view.window.clone()]);
        shown.extend(view.items.iter().map(|item| item.name.clone()));
        let commands = body.commands(None);
        let all = commands.on.into_iter().chain(commands.off);
        shown.extend(all.map(|command| matcher::last_part(&command.name).to_owned()));
    }
    if let Some(whole) = body.whole() {
        shown.extend(whole.names().into_iter().map(|(_, name)| name));
    }
    if let [Part::Ask(_)] = sorter::sort(request)[..]
        && let Ok(page) = body.page()
    {
        shown.push(page.text());
    }
    let is_app = |name: &str| body.has_app(name);
    let mac = Mac {
        shown,
        scrolled: *mind.scrolled(),
        is_app: Some(&is_app),
    };
    is_about(request, said, language, &mac)
}

/// Reads the front app, its menus and its icons before anyone asks for something, so that the answer
/// comes faster. Does nothing with them. `names` gets those that you may say. Ends early once `epoch` may
/// not run any more.
pub fn look_ahead(
    mind: &mut dyn Mind,
    body: &mut dyn Body,
    control: &Control,
    epoch: u64,
    names: &mut dyn FnMut(Vec<String>),
) -> Result<(), String> {
    let Some(view) = awake(body, control, epoch)? else {
        return Ok(());
    };
    // First the apps that you may want to switch to or close, then what is on the screen.
    let apps = body.open_apps();
    let known = ["DMs"].into_iter().chain(apps.iter().map(String::as_str));
    let known = known.chain(view.items.iter().map(|item| item.name.as_str()));
    names(worth_knowing(known));
    mind.read_ahead(&view);
    if let Some(menus) = all_menus(&view, body.commands(None).on) {
        mind.read_ahead(&menus);
    }
    if !view.icons.is_empty() {
        let (view, _) = with_icons(&view, mind, body, control, epoch);
        if control.allows(epoch) {
            mind.read_ahead(&view);
        }
    }
    Ok(())
}

/// The view with its icons at the end of the list, under the names the model gives them. Those it
/// has no name for stay where they are.
fn with_icons(
    view: &View,
    mind: &mut dyn Mind,
    body: &mut dyn Body,
    control: &Control,
    epoch: u64,
) -> (View, Option<String>) {
    let mut all = view.clone();
    let looks = match body.looks(view) {
        Ok(looks) => looks,
        Err(why) => return (all, Some(why)),
    };
    let mut why = None;
    for (i, look) in looks.iter().enumerate() {
        let Some(look) = look.filter(|look| mind.knows(*look).is_none()) else {
            continue;
        };
        if let Some(name) = body.known(i) {
            mind.remember(look, name);
            continue;
        }
        let learned = body.icon(i).and_then(|png| {
            mind.learn(&png, look, control, epoch)
                .map_err(|why| format!("{why:?}"))
        });
        // Without names the rest of the list still works.
        why = learned.err();
        if why.is_some() {
            break;
        }
    }
    for (mut icon, look) in std::mem::take(&mut all.icons).into_iter().zip(looks) {
        icon.name = look.and_then(|look| mind.knows(look)).unwrap_or_default();
        if icon.name.is_empty() {
            all.icons.push(icon);
        } else {
            all.items.push(icon);
        }
    }
    (all, why)
}

/// The Window menu lists all windows, also the one in front. Going there does nothing.
fn is_this_window(command: &Item, view: &View) -> bool {
    matcher::last_part(&command.name) == view.window
}

/// The commands in all menus as one list, as far as they are worth reading.
fn all_menus(view: &View, mut items: Vec<Item>) -> Option<View> {
    let menu = |item: &Item| item.name.split(SUBMENU).next().map(str::to_owned);
    // In the Apple menu and the app's own menu, those are recent files, services and so on.
    let menus = view.items.iter().filter(|item| item.kind == "menu");
    let first: Vec<_> = menus.take(2).map(|menu| Some(menu.name.clone())).collect();
    items.retain(|item| item.name.matches(SUBMENU).count() < 2 || !first.contains(&menu(item)));
    items.retain(|item| !is_this_window(item, view));
    let mut sizes: HashMap<Option<String>, usize> = HashMap::new();
    for item in &items {
        *sizes.entry(menu(item)).or_default() += 1;
    }
    items.retain(|item| sizes[&menu(item)] <= LONG_MENU);
    if items.iter().map(|item| item.name.len()).sum::<usize>() > MANY_COMMANDS {
        items.retain(|item| item.name.matches(SUBMENU).count() < 2);
    }
    (!items.is_empty()).then(|| View {
        window: "menus".into(),
        items,
        ..view.clone()
    })
}

/// What to do, and the thing it is for, if that is known by name.
type Plan = (Vec<Action>, Option<Item>);

fn click((x, y): (f64, f64), count: u8) -> Action {
    Action::Click {
        at: Point { x, y },
        button: Button::Left,
        count,
    }
}

/// Does it want a menu itself, and not something in it?
fn asks_for_menu(view: &View, request: &str) -> bool {
    request.to_lowercase().contains("menu") || matcher::named(view, request).is_some()
}

/// Is it only about seeing what there is?
fn asks_to_see(request: &str) -> bool {
    let first = request.split_whitespace().next().unwrap_or_default();
    ["show", "open", "click", "press", "tap", "see"]
        .iter()
        .any(|verb| first.eq_ignore_ascii_case(verb))
}

/// The row you named, if that is all the request is about.
fn the_row(view: &View, what: &str) -> Option<View> {
    rows::named(view, what).filter(|row| !form::is_about_more(row, what))
}

/// Is this in the view, whatever it is set to there?
fn has(view: &View, item: &Item) -> bool {
    let is_it = |other: &Item| other.kind == item.kind && matcher::label(other) == matcher::label(item);
    view.items.iter().any(is_it)
}

fn has_the_same(now: &View, before: &View) -> bool {
    now.items.iter().all(|item| has(before, item))
}

/// Where words begin.
fn beginning(place: &Rect) -> Point {
    Point {
        x: place.x + place.width.min(24.0) / 2.0,
        y: place.y + place.height.min(24.0) / 2.0,
    }
}

fn middle(item: &Item) -> Point {
    let (x, y) = item.frame.middle();
    Point { x, y }
}

fn use_item(item: &Item, count: u8, text: Option<String>) -> Plan {
    if let (true, Some(value)) = (item.dial || item.parts, &text) {
        let (at, value) = (middle(item), value.clone());
        return (vec![Action::Set { at, value }], Some(item.clone()));
    }
    let mut actions = vec![click(item.frame.middle(), count)];
    actions.extend(text.map(Action::Type));
    (actions, Some(item.clone()))
}

/// What there is in closed menus for a request.
enum Named {
    /// This one has your words as its name.
    Command(Plan),
    /// So does this one, but it cannot be used now.
    Greyed(String),
    /// None has, but these are there.
    Other(Vec<Item>),
}

/// How to choose in a list.
enum By {
    /// What fits best.
    Meaning,
    /// Only something with just your words.
    Words,
    Name(String),
}

/// What came of choosing in a list.
enum Chose {
    This(String),
    /// It is open now, and that is all.
    Opened(String),
    /// There is nothing like that in this list. It is closed again.
    Nothing,
    /// The screen changed first.
    Moved,
}

/// What a step came down to.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Did {
    /// It was right already.
    Nothing,
    Act,
    Type,
    /// It typed what to search for.
    Search,
}

/// How far it got with a form.
#[derive(Default)]
struct Filled {
    done: Vec<String>,
    /// What there is no place for.
    left: Vec<String>,
    /// The last button, if something was missing.
    not_clicked: String,
    /// Something that was chosen before.
    is_already: String,
}

impl Filled {
    fn outcome(self) -> Result<Option<String>, Outcome> {
        let done = self.done.join(", then ");
        if self.left.is_empty() {
            let is_all = !done.is_empty() || self.is_already.is_empty();
            return Ok(Some(if is_all {
                done
            } else {
                format!("leave \"{}\" as it is", self.is_already)
            }));
        }
        let left: Vec<String> = self.left.iter().map(|word| format!("\"{word}\"")).collect();
        let mut why = format!("I found no place for {}{}.", left.join(" and "), self.not_clicked);
        if !done.is_empty() {
            why += &format!(" The rest is done: {done}.");
        }
        Err(Outcome::Stuck(why))
    }
}

struct Task<'a> {
    mind: &'a mut dyn Mind,
    body: &'a mut dyn Body,
    approver: &'a mut dyn Approver,
    policy: &'a Mutex<Policy>,
    control: &'a Control,
    epoch: u64,
    journal: &'a mut Journal,
    /// A password may be involved, so no words go to the log.
    secret: bool,
    /// The last view that got names for its icons, before and after. Photographing them takes 0.1 s.
    with_names: Option<(View, View)>,
    /// Where it goes after this. The pointer already sets off while a list closes.
    next: Option<Point>,
    /// Where the pointer went ahead of time.
    ahead: Option<Point>,
    /// What was in the closed lists that it looked into: the list, and one thing in it.
    in_lists: Vec<(Item, Item)>,
    /// If the question about all places found only one: that one, and what was left.
    single: Option<Form>,
    /// A list that the last pick was not sure enough of.
    maybe: Option<Item>,
    /// What it would have clicked, if it had been a little more sure.
    guess: Option<Item>,
    /// Is this something to do at all? If not, it opens nothing just to look inside.
    is_order: bool,
    /// That list, once it was opened and did not have it.
    looked_in: Option<usize>,
    /// How sure the last pick was.
    sure: f64,
    /// Today, if you named a day. Then a button for a day opens a calendar.
    today: Option<Day>,
    /// The screen before the last thing it did.
    seen: Option<View>,
    /// Nothing comes after this step.
    is_last: bool,
    /// You said where it is, and that is not this page.
    is_elsewhere: bool,
    /// The app in which scrolling was allowed for this step.
    may_scroll: Option<Option<String>>,
    /// The same is done to several things now.
    batch: Option<desk::Batch>,
    /// The steps of the request, if they were needed before the work began.
    early: Option<Vec<Step>>,
    /// There is no chat with the one you want to write to.
    has_no_chat: bool,
    /// It did more than open links.
    has_changed: bool,
    /// At least one step is done, and it changed something.
    has_begun: bool,
    /// All that this step is about. "From the 12th to the 16th of January" tells the month only once.
    step: String,
}

/// Something that is more than opening a page.
static CHANGES_IT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(please )?(take back|give back|lend|cancel|call off|order|delete|remove|mark|extend|change|move|set|rename|star|add|pay|refund|finish|archive|book|assign|approve|reject)\b",
    )
    .expect("a pattern that is written here")
});

/// "Close Court 2", but not a window or an app.
static CLOSES_IT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(please )?(close|lock|open up|unlock|reopen) (the )?[\w-]+ \d+\b")
        .expect("a pattern that is written here")
});

/// Is this done only when something has changed, and not when something is open?
fn changes_it(request: &str) -> bool {
    CHANGES_IT.is_match(request) || CLOSES_IT.is_match(request)
}

/// "Cancel" ends a question. That is not what you mean with "cancel the tour", if no tour is in sight.
fn only_backs_out(chosen: &Item, what: &str, view: &View) -> bool {
    let is_bare = matcher::label(chosen).trim().eq_ignore_ascii_case("cancel");
    let mut words = long::words::telling(what);
    words.retain(|word| word != "cancel");
    let shown: HashSet<String> = view
        .items
        .iter()
        .flat_map(|item| planner::stems(&item.name))
        .collect();
    let there = words.iter().filter(|word| shown.contains(*word)).count();
    is_bare && there * 2 < words.len()
}

/// "Close Safari" is not about the window or the menus of another app. Those always have something to close, so for
/// a model it always looks like a good answer.
fn ends_another(chosen: &Item, what: &str, view: &View) -> bool {
    const ITSELF: &[&str] = &[
        "active",
        "all",
        "app",
        "application",
        "current",
        "document",
        "everything",
        "file",
        "front",
        "image",
        "it",
        "my",
        "of",
        "one",
        "page",
        "picture",
        "project",
        "tab",
        "that",
        "the",
        "these",
        "this",
        "window",
        "windows",
    ];
    const OF_THE_WINDOW: &[&str] = &["Close window", "Minimise window"];
    let name = matcher::label(chosen);
    if chosen.kind != "menu item" && !OF_THE_WINDOW.contains(&name) {
        return false;
    }
    let Some(object) = leaving::object(what) else {
        return false;
    };
    let here = format!("{} {} {}", view.app_name, view.window, chosen.name).to_lowercase();
    let here: Vec<&str> = here.split(|c: char| !c.is_alphanumeric()).collect();
    let is_new = |word: &str| word.len() > 1 && !ITSELF.contains(&word) && !here.contains(&word);
    let words = |word: &str| word.split(|c: char| !c.is_alphanumeric()).any(is_new);
    object.iter().any(|word| words(word))
}

/// "Cancel order" can be the name of a link.
fn done_is_named(done: &Outcome, request: &str) -> bool {
    let verb = CHANGES_IT.captures(request).and_then(|verb| verb.get(2));
    let verb = match verb {
        Some(verb) => verb.as_str().to_lowercase(),
        None if CLOSES_IT.is_match(request) => "close".into(),
        None => String::new(),
    };
    matches!(done, Outcome::Done(did) if did.to_lowercase().contains(&verb))
}

impl Task<'_> {
    /// `Err` ends the task early. Both sides are outcomes, so `?` reads as "stop here if".
    fn run(&mut self, request: &str) -> Result<Outcome, Outcome> {
        if let Some(outcome) = self.go_across(request)? {
            return Ok(outcome);
        }
        if let Some(outcome) = self.do_with_plan(request)? {
            return Ok(outcome);
        }
        // What you want to tell someone can be a question.
        let is_message = messages::is_surely_one(request);
        let parts = if is_message { vec![] } else { sorter::sort(request) };
        let (request, question) = match &parts[..] {
            [Part::Ask(question)] => return self.tell_about(question),
            [Part::Do(first), Part::Ask(question)] => (&first.clone()[..], Some(question.clone())),
            _ => (request, None),
        };
        let done = match self.work(request) {
            Err(Outcome::NotFound(_)) if !self.is_order => return self.did_you_mean(request),
            Err(Outcome::NotFound(what)) if !self.has_begun && !is_message => {
                let found = self.look_further(request)?;
                return found.ok_or(Outcome::NotFound(what));
            }
            // Not every app has chats. In some, a message begins with a form.
            Err(why @ Outcome::Stuck(_)) if is_message && self.has_no_chat && !self.has_begun => {
                match self.look_further(request) {
                    Ok(None) | Err(Outcome::Stuck(_) | Outcome::NotFound(_)) => return Err(why),
                    Ok(Some(done)) => return Ok(done),
                    Err(other) => return Err(other),
                }
            }
            done => done?,
        };
        // Opening the thing is not yet doing something with it.
        if changes_it(request) && !self.has_changed && !done_is_named(&done, request) {
            let opened = Outcome::Stuck(format!("I only opened it. I did not find out how to: {request}."));
            return self.look_further(request)?.ok_or(opened);
        }
        match question {
            None => Ok(done),
            Some(question) => {
                // What was opened may still be loading.
                let before = self.seen.take().unwrap_or_default();
                self.settle(&before, LOADING, View::eq)?;
                self.tell_about(&question)
            }
        }
    }

    /// This was no order, so it was probably heard wrong. If something here is close to it, that may be it.
    fn did_you_mean(&mut self, request: &str) -> Result<Outcome, Outcome> {
        let view = self.view()?;
        let guess = self.guess.take();
        let Some(item) =
            guess.filter(|item| orders::is_close(request, &item.name) && !ends_another(item, request, &view))
        else {
            return Err(Outcome::Failed(format!(
                "I did not understand \"{request}\". Please say it in other words."
            )));
        };
        let label = matcher::label(&item);
        let what = format!("open \"{}\"", writing::short(label));
        let prompt = Prompt {
            action: what.clone(),
            reason: format!("Did you mean this? I heard \"{request}\"."),
            can_allow_for_task: false,
            can_say_yes: true,
        };
        let answer = self.approver.ask(&prompt, self.control, self.epoch);
        self.still_running()?;
        self.log("asked", json!({"action": what, "answer": format!("{answer:?}")}));
        if answer == Answer::No {
            return Err(Outcome::Declined(what));
        }
        let did = self.carry_out(&use_item(&item, 1, None))?;
        did.map(Outcome::Done)
            .ok_or_else(|| Outcome::Stuck("The screen changed.".into()))
    }

    fn split(&mut self, request: &str) -> Result<Vec<Step>, Outcome> {
        let body = &*self.body;
        let is_app = |name: &str| body.has_app(name);
        let steps = self.mind.split(request, &is_app, self.control, self.epoch);
        self.still_running()?;
        steps.map_err(failed)
    }

    /// Carries out everything that is to do.
    fn work(&mut self, request: &str) -> Result<Outcome, Outcome> {
        let today = self.body.today();
        self.today = calendar::said(request, request, today).map(|_| today);
        // If all of it is about amounts, it is one step.
        let is_message = messages::is_surely_one(request);
        let is_clear =
            !is_message && amounts::has_amount(request) && amounts::amounts(&self.view()?, request).is_some();
        let begun = Instant::now();
        let steps = if is_clear {
            vec![Step::Do(request.into())]
        } else if splitter::elsewhere(request).is_some()
            && matcher::with_name(&self.view()?.items, request).is_some()
        {
            // "Follow us on Facebook" can be the name of a link.
            vec![Step::Do(request.into())]
        } else {
            match self.early.take() {
                Some(steps) => steps,
                None => self.split(request)?,
            }
        };
        self.log(
            "split",
            json!({"steps": steps.len(), "split_ms": begun.elapsed().as_millis() as u64}),
        );

        let mut done: Vec<String> = vec![];
        // The screen before the last step, and whether that step typed something.
        let (mut before, mut typed) = (None, false);
        // How long that step may take to show something new.
        let mut patience = REACTION;
        let mut steps = VecDeque::from(steps);
        while let Some(step) = steps.pop_front() {
            self.is_last = steps.is_empty();
            self.has_begun = !done.is_empty() && self.has_changed;
            let after_typing = std::mem::take(&mut typed);
            let key = |name: &str| Action::Keypress(vec![name.to_owned()]);
            let submits = step == Step::Submit;
            let action = match step {
                Step::Do(what) => {
                    let first = done.is_empty();
                    let view = self.screen(before.take(), replace(&mut patience, REACTION))?;
                    if let Some(text) = messages::to_write(&what)
                        && let Some(did) = self.draft(&text, &view)?
                    {
                        done.push(did);
                        (before, typed) = (Some(view), true);
                        continue;
                    }
                    let (did, seen, how) = self.do_on_screen(&what, view, first)?;
                    self.is_elsewhere = false;
                    typed = matches!(how, Did::Type | Did::Search);
                    done.push(did);
                    if how == Did::Search && steps.front() != Some(&Step::Submit) {
                        steps.push_front(Step::Submit);
                    }
                    if !typed
                        && steps.front() == Some(&Step::Submit)
                        && let Some(did) = self.finish_search(&what, seen.clone())?
                    {
                        done.push(did);
                        typed = true;
                    }
                    // After doing nothing there is no reaction to wait for.
                    before = (how != Did::Nothing).then_some(seen);
                    continue;
                }
                Step::Submit if !after_typing => continue,
                Step::Submit => {
                    before = None;
                    key("return")
                }
                Step::App(name) => Action::OpenApp(name),
                Step::Leave { app, how, said } => match self.leaves(&app, how, &said)? {
                    Leaves::App => Action::Leave { app, how },
                    Leaves::Else(others) => {
                        others.into_iter().rev().for_each(|step| steps.push_front(step));
                        continue;
                    }
                },
                Step::Site(name) => {
                    let (did, seen) = self.open_site(&name, true)?;
                    done.push(did);
                    // The page that is there now goes away first.
                    (before, patience) = (seen, LOADING);
                    continue;
                }
                Step::Go(place) => {
                    if let Some((did, seen)) = self.go_to(&place)? {
                        done.push(did);
                        (before, patience) = (seen, LOADING);
                    }
                    continue;
                }
                Step::Spot {
                    name,
                    app,
                    place,
                    said,
                } => {
                    let view = self.screen(before.take(), replace(&mut patience, REACTION))?;
                    match self.go_to_spot(name, app, place.as_deref(), &said, view)? {
                        Some((did, seen)) => {
                            done.push(did);
                            (before, patience) = (Some(seen), LOADING);
                        }
                        None => {
                            self.is_elsewhere = place.is_some();
                            steps.push_front(Step::Do(said));
                        }
                    }
                    continue;
                }
                Step::Message(said) => {
                    let view = self.screen(before.take(), replace(&mut patience, REACTION))?;
                    match self.write_to(&said, view, !done.is_empty())? {
                        Some(did) => done.push(did),
                        None => steps.push_front(Step::Do(said)),
                    }
                    continue;
                }
                Step::Press(name) => key(&name),
                Step::Scroll(said) => {
                    let view = self.screen(before.take(), replace(&mut patience, REACTION))?;
                    done.push(self.scroll(&said, &view, !done.is_empty())?);
                    (before, patience) = (Some(view), SCROLLING);
                    continue;
                }
            };
            if !matches!(action, Action::OpenApp(_) | Action::Leave { .. }) {
                before = Some(self.screen(before.take(), replace(&mut patience, REACTION))?);
            }
            if submits {
                // The results have to come from somewhere.
                patience = LOADING;
            }
            let did = self.carry_out(&(vec![action], None))?;
            done.push(did.ok_or_else(|| Outcome::Stuck("The screen changed.".into()))?);
        }
        if done.is_empty() {
            return Err(Outcome::NotFound(request.into()));
        }
        self.seen = before;
        Ok(Outcome::Done(done.join(", then ")))
    }

    fn view(&mut self) -> Result<View, Outcome> {
        let view = awake(self.body, self.control, self.epoch).map_err(Outcome::Failed)?;
        let mut view = view.ok_or(Outcome::Stopped)?;
        if self.today.is_some() {
            calendar::mark_buttons(&mut view.items);
        }
        Ok(view)
    }

    /// The screen now. If something was just done, it first waits for the app to answer that.
    fn screen(&mut self, before: Option<View>, patience: Duration) -> Result<View, Outcome> {
        match before {
            None => self.view(),
            Some(before) => Ok(self.settle(&before, patience, View::eq)?.0),
        }
    }

    /// Waits until the screen is different from `before` and stands still. If nothing changes
    /// for `patience`, nothing will. Also returns whether it changed.
    fn settle(
        &mut self,
        before: &View,
        patience: Duration,
        same: fn(&View, &View) -> bool,
    ) -> Result<(View, bool), Outcome> {
        let begun = Instant::now();
        let mut last = self.view()?;
        let mut told = false;
        loop {
            if !told && !same(&last, before) {
                self.mind.read_ahead(&last);
                told = true;
            }
            sleep(PAUSE);
            self.still_running()?;
            let now = self.view()?;
            let (still, changed) = (same(&now, &last), !same(&now, before));
            last = now;
            let waited = begun.elapsed();
            if last.loading && waited < ARRIVING {
                continue;
            }
            if (still && changed) || waited > patience && !changed || waited > patience + RESTLESS {
                return Ok((last, changed));
            }
        }
    }

    /// One step on something the screen shows. Returns what was done, and the screen before it.
    fn do_on_screen(
        &mut self,
        what: &str,
        mut view: View,
        first: bool,
    ) -> Result<(String, View, Did), Outcome> {
        let mut in_row = None;
        self.step = what.into();
        self.single = None;
        self.looked_in = None;
        if let Some((did, how)) = self.do_what_is_clear(what, &view)? {
            return Ok((did, view, how));
        }
        if let Some((now, thing)) = self.bring_up(what, &view)? {
            view = now;
            if let Some(thing) = thing
                && let Some(did) = self.carry_out(&use_item(&thing, 1, None))?
            {
                return Ok((did, view, Did::Act));
            }
        }
        if let Some(row) = the_row(&view, what) {
            if let Some(title) = rows::title_to_open(&view, &row, what)
                && let Some(did) = self.carry_out(&use_item(&title, 1, None))?
            {
                return Ok((did, view, Did::Act));
            }
            if let Some(did) = self.fill_in(what, &row, 2, None)? {
                return Ok((did, view, Did::Act));
            }
            in_row = self.decide_in_row(&row, what)?;
            if in_row.is_none()
                && let Some(did) = self.only_place(what, &view)?
            {
                return Ok((did, view, Did::Act));
            }
            if in_row.is_none()
                && !asks_to_see(what)
                && let Some(i) = rows::menu(&row)
            {
                match self.choose(&row.items[i], &view, what, By::Meaning)? {
                    Chose::This(did) => return Ok((did, view, Did::Act)),
                    Chose::Nothing => {}
                    Chose::Opened(_) | Chose::Moved => view = self.view()?,
                }
            }
        }
        if in_row.is_none()
            && let Some(did) = self.fill_in(what, &view, 2, None)?
        {
            return Ok((did, view, Did::Act));
        }
        // Pages often appear bit by bit, and what the last step opened may still be loading.
        // Waiting for that is faster than looking at a picture.
        let mut patience = if first { Duration::ZERO } else { LOADING };
        let mut tries = 0;
        let short = what.split_whitespace().count() <= SHORT;
        for look in 0..MAX_LOOKS {
            self.still_running()?;
            if look > 0
                && let Some(row) = the_row(&view, what)
            {
                in_row = self.decide_in_row(&row, what)?;
            }
            // What is on a button can change with every click: play becomes pause.
            self.with_names = None;
            let mut greyed = None;
            let mut command = in_row.take();
            if command.is_none() && short && matcher::with_name(&view.items, what).is_none() {
                match self.command_named(None, what)? {
                    Named::Command(plan) => command = Some(plan),
                    Named::Greyed(name) => greyed = Some(name),
                    Named::Other(_) => {}
                }
            }
            let decided = match command {
                None => self.decide_by_list(&view, what, false)?,
                plan => plan,
            };
            if self.sure < SURE_AMONG_LIKE
                && let Some((_, Some(chosen))) = &decided
                && !self.is_elsewhere
            {
                let all = beyond::with_all_words(&view, what);
                if all.len() > 1 && all.iter().any(|i| view.items[*i].name == chosen.name) {
                    return Err(scrolling::which_one(&view, &all));
                }
            }
            if let Some((_, Some(chosen))) = &decided
                && only_backs_out(chosen, what, &view)
            {
                return Err(Outcome::NotFound(what.into()));
            }
            let plan = match decided {
                Some(plan) => plan,
                None => {
                    if let Some(did) = self.only_place(what, &view)? {
                        return Ok((did, view, Did::Act));
                    }
                    let begun = Instant::now();
                    let (now, changed) = self.settle(&view, patience, View::says_the_same)?;
                    patience = patience.saturating_sub(begun.elapsed());
                    view = now;
                    if changed {
                        continue;
                    }
                    if let Some(name) = greyed {
                        return Err(greyed_out(&name));
                    }
                    let is_order = self.is_order;
                    let all = match self.is_elsewhere {
                        true => vec![],
                        false => beyond::with_all_words(&view, what),
                    };
                    if let [i] = all[..] {
                        use_item(&view.items[i], 1, None)
                    } else if !all.is_empty() {
                        return Err(scrolling::which_one(&view, &all));
                    } else if let Some(plan) = self.decide_by_usual_name(&view, what)? {
                        plan
                    } else if let Some(plan) = self.decide_in_all_menus(&view, what)? {
                        plan
                    } else if !is_order {
                        // Whoever only heard something wrong does not go looking for it.
                        return Err(Outcome::NotFound(what.into()));
                    } else if let Some((plan, page)) = self.look_out_of_sight(&view, what)? {
                        view = page;
                        plan
                    } else if let Some(did) = self.look_in_lists(&view, what, false, self.looked_in)? {
                        return Ok((did, view, Did::Act));
                    } else {
                        self.decide_by_picture(&view, what)?
                    }
                }
            };
            if plan
                .1
                .as_ref()
                .is_some_and(|item| ends_another(item, what, &view))
            {
                return Err(Outcome::NotFound(what.into()));
            }
            // A text that you did not name is nothing to click, if the other question found something that is.
            let is_text = |item: &Item| {
                ["heading", "text"].contains(&item.kind.as_str()) && !picker::names(what, &item.name)
            };
            if plan.1.as_ref().is_some_and(is_text)
                && let Some(form) = self.single.take().filter(|form| form.left.is_empty())
                && let Some(did) = self.fill_in_all(what, &view, form)?
            {
                return Ok((did, view, Did::Act));
            }
            // Did it only see no better place for your words?
            let types = matches!(plan.0.last(), Some(Action::Type(_)));
            if types
                && self.sure < SURE_TO_TYPE
                && !splitter::asks_for_text(what)
                && let Some(did) = self.look_in_lists(&view, what, true, None)?
            {
                return Ok((did, view, Did::Act));
            }
            if let (true, Some(item)) = (plan.0.is_empty(), &plan.1) {
                return Ok((format!("leave \"{}\" as it is", item.name), view, Did::Nothing));
            }
            let did = match &plan.1 {
                Some(list)
                    if matcher::named(&view, what).is_none()
                        && (list.kind == "popup" || list.kind == "button" && self.body.opens(list)) =>
                {
                    match self.choose(list, &view, what, By::Meaning)? {
                        Chose::This(did) => return Ok((did, view, Did::Act)),
                        Chose::Opened(did) => Some(did),
                        Chose::Moved => None,
                        Chose::Nothing => {
                            if let Some(did) = self.look_in_lists(&view, what, false, Some(list.id))? {
                                return Ok((did, view, Did::Act));
                            }
                            let list = matcher::label(list);
                            let why = format!("There is nothing like that in \"{list}\".");
                            return Err(Outcome::Failed(why));
                        }
                    }
                }
                _ => self.carry_out(&plan)?,
            };
            if let Some(did) = did {
                let typed = matches!(plan.0.last(), Some(Action::Type(_)));
                if let (true, Some(field)) = (typed, &plan.1)
                    && let Some(more) = self.press_same_verb(&view, field, what)?
                {
                    return Ok((format!("{did}, then {more}"), view, Did::Act));
                }
                if let (false, Some(item)) = (typed, &plan.1)
                    && let Some((more, view)) = self.fill_in_what_opened(what, item, &view)?
                {
                    return Ok((format!("{did}, then {more}"), view, Did::Act));
                }
                return Ok((did, view, if typed { Did::Type } else { Did::Act }));
            }
            let now = self.view()?;
            tries = if now == view { tries + 1 } else { 0 };
            if tries == MAX_TRIES {
                return Err(Outcome::Stuck("It did not react.".into()));
            }
            view = now;
        }
        Err(Outcome::Stuck("The screen kept changing.".into()))
    }

    /// What the screen and your words make clear without a question to the model, or with one about a
    /// small part of it.
    fn do_what_is_clear(&mut self, what: &str, view: &View) -> Result<Option<(String, Did)>, Outcome> {
        let detail = |i: usize, text: Option<String>| Detail {
            item: view.items[i].clone(),
            text,
        };
        let form = |details: Vec<Detail>| Form {
            details,
            left: vec![],
        };
        if let Some(amounts) = amounts::amounts(view, what) {
            let details = amounts.into_iter().map(|(i, number)| detail(i, Some(number)));
            if let Some(did) = self.fill_in_all(what, view, form(details.collect()))? {
                return Ok(Some((did, Did::Act)));
            }
        }
        if let Some(size) = amounts::next_size(view, what) {
            let i = size.ok_or(Outcome::Failed("There is no such size here.".into()))?;
            let did = self.fill_in_all(what, view, form(vec![detail(i, None)]))?;
            return Ok(did.map(|did| (did, Did::Act)));
        }
        if let Some(did) = self.fill_in_moments(what, view)? {
            return Ok(Some((did, Did::Act)));
        }
        if let (limits, true) = amounts::limits(view, what) {
            let details = limits.into_iter().map(|(i, number)| detail(i, Some(number)));
            let did = self.fill_in_all(what, view, form(details.collect()))?;
            return Ok(did.map(|did| (did, Did::Act)));
        }
        if matcher::named(view, what).is_some() {
            return Ok(None);
        }
        if let Some(i) = order::nth(view, what) {
            let one = &view.items[i];
            // Choosing twice could take it back, but opening the same page twice is no problem.
            let did = match one.leads.is_empty() {
                true => self.carry_out(&use_item(one, 1, None))?,
                false => self.go_through(one, view)?,
            };
            return Ok(did.map(|did| (did, Did::Act)));
        }
        if let Some((i, text)) = places::search(view, what) {
            let did = self.fill_in_all(what, view, form(vec![detail(i, Some(text))]))?;
            return Ok(did.map(|did| (did, Did::Search)));
        }
        if let Some((i, text)) = places::message(view, what) {
            let did = self.fill_in_all(what, view, form(vec![detail(i, Some(text))]))?;
            return Ok(did.map(|did| (did, Did::Type)));
        }
        if let Some(parts) = rows::several(view, what) {
            return self.do_in_rows(what, &parts).map(Some);
        }
        if let Some(answer) = self.answer(view, what)? {
            let did = match answer.name.ends_with(", on") {
                true => {
                    return Ok(Some((
                        format!("leave \"{}\" as it is", answer.name),
                        Did::Nothing,
                    )));
                }
                false => self.fill_in_all(
                    what,
                    view,
                    form(vec![Detail {
                        item: answer,
                        text: None,
                    }]),
                )?,
            };
            return Ok(did.map(|did| (did, Did::Act)));
        }
        Ok(None)
    }

    /// Nothing seemed right enough. But the other question found the only place for all of it, or there is
    /// a list that seemed likely, and what is in there decides.
    fn only_place(&mut self, what: &str, view: &View) -> Result<Option<String>, Outcome> {
        let single = self.single.take().filter(|form| form.left.is_empty());
        let maybe = self.maybe.take().filter(|_| !asks_to_see(what));
        if let Some(form) = single
            && let Some(did) = self.fill_in_one(&form.details[0], view)?
        {
            return Ok(Some(did));
        }
        let Some(list) = maybe else {
            return Ok(None);
        };
        self.looked_in = Some(list.id);
        Ok(match self.choose(&list, view, what, By::Meaning)? {
            Chose::This(did) => Some(did),
            _ => None,
        })
    }

    /// "It is urgent" is an answer to "How urgent is it?". Says which of the options there is meant.
    fn answer(&mut self, view: &View, part: &str) -> Result<Option<Item>, Outcome> {
        let Some(question) = places::about_options(view, part) else {
            return Ok(None);
        };
        Ok(match self.pick(&question, part)? {
            Pick::Click(i) | Pick::Already(i) if question.items[i].kind == "option" => {
                Some(question.items[i].clone())
            }
            _ => None,
        })
    }

    /// The same in several rows. After each click they may be somewhere else.
    fn do_in_rows(&mut self, what: &str, parts: &[String]) -> Result<(String, Did), Outcome> {
        let mut done = vec![];
        for part in parts {
            let view = self.view()?;
            let gone = || Outcome::Stuck("The screen changed.".into());
            let row = rows::named(&view, part).ok_or_else(gone)?;
            if let Some(i) = rows::thing_for(&row, part).ok_or_else(gone)? {
                let details = vec![Detail {
                    item: row.items[i].clone(),
                    text: None,
                }];
                let form = Form {
                    details,
                    left: vec![],
                };
                done.extend(self.fill_in_all(what, &view, form)?);
            }
        }
        Ok(match done.is_empty() {
            true => ("leave them as they are".into(), Did::Nothing),
            false => (done.join(", then "), Did::Act),
        })
    }

    /// What to do in the row you named. Its title only tells which one it is.
    fn decide_in_row(&mut self, row: &View, what: &str) -> Result<Option<Plan>, Outcome> {
        if let Some(i) = rows::button_for(row, what) {
            return Ok(Some(use_item(&row.items[i], 1, None)));
        }
        let plan = self.decide_by_list(row, what, false)?;
        Ok(plan.filter(|(_, item)| item.as_ref().is_some_and(|item| item.kind != "heading")))
    }

    fn pick(&mut self, view: &View, request: &str) -> Result<Pick, Outcome> {
        Ok(self.pick_surely(view, request)?.0)
    }

    /// The same, and how sure it is.
    fn pick_surely(&mut self, view: &View, request: &str) -> Result<(Pick, f64), Outcome> {
        let begun = Instant::now();
        let pick = self.mind.pick(view, request, self.control, self.epoch);
        self.still_running()?;
        let Choice {
            pick,
            said,
            sure,
            maybe,
            guess,
        } = pick.map_err(failed)?;
        if self.guess.is_none() {
            self.guess = guess.map(|i| view.items[i].clone());
        }
        self.maybe = maybe.map(|i| view.items[i].clone());
        self.sure = sure;
        // Not the text to type. It may turn out to be for a password field.
        let thing = said.split(" = \"").next();
        let pick_ms = begun.elapsed().as_millis() as u64;
        self.log(
            "picked",
            json!({"thing": thing, "sure": sure, "pick_ms": pick_ms}),
        );
        Ok((pick, sure))
    }

    /// What to do, and the thing from the view it is meant for, if it is one of those. `None` if
    /// the list does not say.
    fn decide_by_list(
        &mut self,
        view: &View,
        request: &str,
        out_of_sight: bool,
    ) -> Result<Option<Plan>, Outcome> {
        let button = || Some((matcher::button_for_verb(view, request)?, None));
        if let Some((i, text)) = form::for_people(view, request).or_else(button) {
            return Ok(Some(use_item(&view.items[i], 1, text)));
        }
        let named;
        let view = if view.icons.is_empty() || matcher::named(view, request).is_some() {
            view
        } else {
            named = self.with_icons(view)?;
            &named
        };
        Ok(match self.pick(view, request)? {
            Pick::Click(i) if view.items[i].kind == "menu" && !asks_for_menu(view, request) => {
                if out_of_sight {
                    return Ok(None); // Menus are the same on every page.
                }
                return self.decide_in_menu(view, &view.items[i], request);
            }
            Pick::Click(i) if moments::is_other_day(view, i, &self.step, self.body.today()) => None,
            Pick::Click(i) => Some(use_item(&view.items[i], 1, None)),
            Pick::Open(i) => Some(use_item(&view.items[i], 2, None)),
            Pick::Type(i, text) => {
                let text = moments::written(&view.items[i], &text, &self.step, self.body.today());
                text.map(|text| use_item(&view.items[i], 1, Some(text)))
            }
            Pick::Already(i) => Some((vec![], Some(view.items[i].clone()))),
            Pick::Look => None,
        })
    }

    /// You said "Add a task", and right after the field for it is a button "Add". Then that is part of
    /// it. Return would do in some apps, but in others it only starts a new line.
    fn press_same_verb(&mut self, view: &View, field: &Item, what: &str) -> Result<Option<String>, Outcome> {
        if matcher::verb_button_after(view, field, what).is_none() {
            return Ok(None);
        }
        // Typing may have changed what is on the screen.
        let now = self.view()?;
        let Some(field) = now
            .items
            .iter()
            .find(|item| item.kind == field.kind && item.frame == field.frame)
        else {
            return Ok(None);
        };
        match matcher::verb_button_after(&now, field, what) {
            Some(button) => self.carry_out(&use_item(button, 1, None)),
            None => Ok(None),
        }
    }

    /// "Make it for six people at 7": finds a place for every detail with one question, and fills them
    /// in. `None` if there are not at least this many. Then it is one thing, like any other. `last` is the button that
    /// finishes it, in case the model says none.
    fn fill_in(
        &mut self,
        what: &str,
        view: &View,
        least: usize,
        last: Option<Item>,
    ) -> Result<Option<String>, Outcome> {
        if !form::has_several(view, what) || matcher::named(view, what).is_some() {
            return Ok(None);
        }
        let mut form = self.places_for(what, view)?;
        if !form.details.is_empty() && !form.details.iter().any(|detail| form::is_button(&detail.item)) {
            form.details.extend(last.map(|item| Detail { item, text: None }));
        }
        for (i, number) in amounts::limits(view, what).0 {
            form.left.retain(|part| !part.contains(&number));
            form.details.retain(|detail| detail.item.id != view.items[i].id);
            form.details.push(Detail {
                item: view.items[i].clone(),
                text: Some(number),
            });
        }
        // How many you want comes before a click on "Add to basket".
        let is_new = |i: &usize| {
            form.details
                .iter()
                .all(|detail| detail.item.id != view.items[*i].id)
        };
        let counter = amounts::quantity(view, what, &form.left).filter(|(i, _)| is_new(i));
        if let Some((i, number)) = counter {
            form.left.retain(|part| !amounts::has_amount(part));
            form.details.insert(
                0,
                Detail {
                    item: view.items[i].clone(),
                    text: Some(number),
                },
            );
            if form.left.is_empty() {
                return self.fill_in_all(what, view, form);
            }
        }
        // The field for your phone number may only come after a click on "By phone".
        if !form.details.iter().any(|detail| form::is_button(&detail.item))
            && let Some(i) = places::contact(view, what)
        {
            let way = view.items[i].clone();
            form.details.retain(|detail| detail.item.id != way.id);
            form.left
                .retain(|part| !amounts::has_amount(part) && !part.contains('@'));
            form.details.push(Detail {
                item: way.clone(),
                text: None,
            });
            let did = self.fill_in_all(what, view, form)?.unwrap_or_default();
            let more = self.fill_in_what_appeared(what, view)?;
            return Ok(Some(
                more.map_or(did.clone(), |(more, _)| format!("{did}, then {more}")),
            ));
        }
        if form.details.len() < least {
            self.single = Some(form).filter(|form| form.details.len() == 1);
            return Ok(None);
        }
        self.fill_in_all(what, view, form)
    }

    /// Days and times are clear words, so each of them goes where it belongs without a question. The model is
    /// only asked about the rest of what you said, if there is any.
    fn fill_in_moments(&mut self, what: &str, view: &View) -> Result<Option<String>, Outcome> {
        let today = self.body.today();
        let said = moments::said(what, today).for_this(view);
        if said.all.is_empty() {
            let is_open = calendar::is_calendar(&view.items);
            let month = moments::month(what, today).filter(|_| is_open);
            return month.map_or(Ok(None), |month| self.turn_to(month, false, view));
        }
        if splitter::asks_for_text(what) {
            return Ok(None);
        }
        let Some(mut rest) = moments::plan(view, &said, today) else {
            return Ok(None);
        };
        let mut form = Form::default();
        let mut others = rest.others.clone();
        let mut words = said.rest.clone();
        let mut title = None;
        // "Two adults on January 9"
        if rest.is_more(&words)
            && let Some(amounts) = amounts::amounts(&others, &words)
        {
            form.details.extend(amounts.into_iter().map(|(i, number)| Detail {
                item: others.items[i].clone(),
                text: Some(number),
            }));
            words.clear();
        }
        if rest.is_more(&words)
            && let Some((i, name, left)) = form::title(&others, &words)
        {
            let item = others.items.remove(i);
            title = Some(Detail {
                item,
                text: Some(name),
            });
            words = left;
        }
        let mut later = false;
        if rest.is_more(&words) {
            form = self.places_for(&words, &others)?;
            later = form.details.is_empty() && title.is_none();
            if later && !rest.may_come_later(&words) {
                return Ok(None); // It is about something else.
            }
            form.left.retain(|part| !later && rest.is_more(part));
        }
        form.details.splice(0..0, title);
        let is_last = |detail: &Detail| form::is_button(&detail.item);
        let (last, first): (Vec<_>, Vec<_>) = form.details.into_iter().partition(is_last);
        let mut filled = Filled {
            left: form.left,
            ..Filled::default()
        };
        self.fill_in_each(&words, view, first, &mut filled)?;

        let (days, times): (Vec<_>, Vec<_>) =
            (0..said.all.len()).partition(|i| matches!(said.all[*i].when, When::Day(_)));
        let had_calendar = calendar::is_calendar(&view.items);
        let mut now = view.clone();
        let mut is_new = filled.done.is_empty();
        let mut clicked = false;
        for i in [days, times].concat() {
            if !is_new {
                now = if clicked {
                    self.settle(&now, REACTION, View::eq)?.0
                } else {
                    self.view()?
                };
                if !had_calendar {
                    now = moments::without_calendar(now);
                }
            }
            let mut spot = moments::place(&now, &said, i, today);
            // What is free on that day may still have to load.
            let begun = Instant::now();
            while clicked && spot == Err(Missing::Nowhere) && begun.elapsed() < LOADING {
                sleep(PAUSE);
                self.still_running()?;
                now = self.view()?;
                spot = moments::place(&now, &said, i, today);
            }
            let when = said.all[i].when;
            is_new = false;
            clicked = false;
            let did = match spot {
                Ok(Spot::Is(i)) => {
                    is_new = true;
                    filled.is_already = matcher::label(&now.items[i]).into();
                    continue;
                }
                Ok(Spot::Fill(i, text)) => {
                    let item = now.items[i].clone();
                    let text = Some(text);
                    self.fill_in_one(&Detail { item, text }, &now)?
                }
                Ok(Spot::Click(i)) => {
                    clicked = true;
                    rest.knows(&now, i);
                    let item = now.items[i].clone();
                    self.fill_in_one(&Detail { item, text: None }, &now)?
                }
                Ok(Spot::Calendar) => {
                    clicked = true;
                    match when {
                        When::Day(day) => self.turn_to(day, true, &now)?,
                        _ => None,
                    }
                }
                // Today goes without saying.
                Err(_) if when == When::Day(today) => {
                    is_new = true;
                    continue;
                }
                Err(_) => None,
            };
            match did {
                Some(did) => filled.done.push(did),
                None => filled.left.push(said.all[i].said.clone()),
            }
        }
        self.fill_in_each(&words, view, last, &mut filled)?;
        if later && rest.is_more(&words) {
            filled.left.push(words);
        }
        filled.outcome()
    }

    /// Turns the pages of the calendar on the page until this day is there. Then it chooses it, if you want that.
    fn turn_to(&mut self, day: Day, choose: bool, view: &View) -> Result<Option<String>, Outcome> {
        let mut now = view.clone();
        for _ in 0..MAX_MONTHS {
            let Some(step) = calendar::next_step(&now.items, day) else {
                return Ok(None);
            };
            let (calendar::Step::Take(i) | calendar::Step::Turn(i)) = step;
            let is_there = matches!(step, calendar::Step::Take(_));
            if is_there && !choose {
                return Ok(Some(format!("show {}", day.month_and_year())));
            }
            let clicked = self.carry_out(&use_item(&now.items[i], 1, None))?;
            if is_there && clicked.is_some() {
                return Ok(Some(format!("choose \"{day}\"")));
            }
            let (next, changed) = self.settle(&now, REACTION, View::eq)?;
            if !changed && clicked.is_some() {
                return Ok(None); // It does not turn any further.
            }
            now = next;
        }
        Ok(None)
    }

    fn fill_in_all(&mut self, what: &str, view: &View, form: Form) -> Result<Option<String>, Outcome> {
        let mut filled = Filled {
            left: form.left,
            ..Filled::default()
        };
        self.fill_in_each(what, view, form.details, &mut filled)?;
        filled.outcome()
    }

    fn fill_in_each(
        &mut self,
        what: &str,
        view: &View,
        details: Vec<Detail>,
        filled: &mut Filled,
    ) -> Result<(), Outcome> {
        // What it may still be for, if it is in none of the lists that were tried.
        let mut rest = view.clone();
        let mut details = VecDeque::from(details);
        while let Some(detail) = details.pop_front() {
            rest.items.retain(|item| *item != detail.item);
            // Whatever it does, it would do it without what is missing. This is the last one.
            if !filled.left.is_empty() && form::is_button(&detail.item) {
                filled.not_clicked = format!(", so I did not click \"{}\"", detail.item.name);
                continue;
            }
            self.next = details.front().map(|next| middle(&next.item));
            if let Some(did) = self.fill_in_one(&detail, view)? {
                filled.done.push(did);
                continue;
            }
            // "Medium" was not in the list of kinds, so it may be a size.
            let is_same = |other: &Detail| other.item.kind == "popup" && other.text == detail.text;
            let again = self.places_for(what, &rest)?.details;
            match again.into_iter().find(is_same) {
                Some(other) => details.push_front(other),
                None => {
                    let text = detail.text.filter(|text| !form::goes_without_saying(view, text));
                    filled.left.extend(text);
                }
            }
        }
        Ok(())
    }

    /// "New event on Friday at 7" is not done with a click on "New event". The rest of it is for what
    /// that opened. Also returns the screen before the last of it.
    fn fill_in_what_opened(
        &mut self,
        what: &str,
        clicked: &Item,
        before: &View,
    ) -> Result<Option<(String, View)>, Outcome> {
        let is_it = |form: &Form| !form.left.is_empty() && form.details[0].item.id == clicked.id;
        if ["checkbox", "option", "tab"].contains(&clicked.kind.as_str())
            && self.single.as_ref().is_some_and(is_it)
        {
            return self.fill_in_what_appeared(what, before);
        }
        if !["button", "link", "icon", "menu item"].contains(&clicked.kind.as_str())
            || !form::has_more(
                what,
                &format!("{} {}", matcher::label(clicked), rows::beside(before, clicked)),
            )
        {
            return Ok(None);
        }
        let (mut now, changed) = self.settle(before, REACTION, View::eq)?;
        if !changed {
            return Ok(None);
        }
        // Not once more.
        let same = |item: &Item| item.kind == clicked.kind && item.name == clicked.name;
        now.items.retain(|item| !same(item));
        let last = form::finishes(&now, clicked);
        let did = self.fill_in(what, &now, 1, last)?;
        Ok(did.map(|did| (did, now)))
    }

    /// The same for what was not there before a click on a tab or an option.
    fn fill_in_what_appeared(
        &mut self,
        what: &str,
        before: &View,
    ) -> Result<Option<(String, View)>, Outcome> {
        let (mut now, changed) = self.settle(before, REACTION, has_the_same)?;
        if !changed {
            return Ok(None);
        }
        now.items.retain(|item| !has(before, item));
        let form = self.places_for(what, &now)?;
        if form.details.is_empty() {
            return Ok(None);
        }
        // What was said about the tab itself is not lost.
        let did = self.fill_in_all(what, &now, Form { left: vec![], ..form })?;
        Ok(did.map(|did| (did, now)))
    }

    fn places_for(&mut self, what: &str, view: &View) -> Result<Form, Outcome> {
        let begun = Instant::now();
        let form = self.mind.fill(view, what, self.control, self.epoch);
        self.still_running()?;
        let mut form = form.map_err(failed)?;
        // A field for a day or a time wants it written its way.
        let today = self.body.today();
        for detail in std::mem::take(&mut form.details) {
            let is_field = detail.item.kind == "field" && !detail.item.dial;
            let Some(text) = detail.text.as_deref().filter(|_| is_field) else {
                form.details.push(detail);
                continue;
            };
            if let Some(item) = self.answer(view, text)? {
                if item.name.ends_with(", off") {
                    form.details.push(Detail { item, text: None });
                }
                continue;
            }
            match moments::written(&detail.item, text, &self.step, today) {
                Some(text) => form.details.push(Detail {
                    text: Some(text),
                    ..detail
                }),
                None => form.left.extend(detail.text),
            }
        }
        // Not the text to type. It may turn out to be for a password field.
        let things: Vec<&str> = form.details.iter().map(|it| it.item.name.as_str()).collect();
        self.log(
            "filled",
            json!({"things": things, "left": form.left.len(), "fill_ms": begun.elapsed().as_millis() as u64}),
        );
        Ok(form)
    }

    /// Fills in one detail. `None` if it is for a list that does not have it.
    fn fill_in_one(&mut self, detail: &Detail, view: &View) -> Result<Option<String>, Outcome> {
        let mut item = detail.item.clone();
        for _ in 0..=MAX_TRIES {
            let did = match (&detail.text, item.kind.as_str()) {
                (Some(text), "popup") => self.choose(&item, view, text, By::Meaning)?,
                (text, _) => match self.carry_out(&use_item(&item, 1, text.clone()))? {
                    Some(did) => Chose::This(did),
                    None => Chose::Moved,
                },
            };
            match did {
                Chose::This(did) | Chose::Opened(did) => return Ok(Some(did)),
                Chose::Nothing => return Ok(None),
                Chose::Moved => {}
            }
            // What came before may have made room for something else, or it loads again.
            let is_it = |other: &&Item| {
                other.kind == item.kind && matcher::label(other) == matcher::label(&detail.item)
            };
            let begun = Instant::now();
            let mut now = self.view()?;
            while !now.items.iter().any(|item| is_it(&item)) && begun.elapsed() < LOADING {
                sleep(PAUSE);
                self.still_running()?;
                now = self.view()?;
            }
            // The rows of a table all have the same things in them. The closest is the right one.
            let (x, y) = item.frame.middle();
            let far = |other: &&Item| {
                let (there_x, there_y) = other.frame.middle();
                (there_x - x).hypot(there_y - y)
            };
            let there = now.items.iter().filter(is_it);
            if let Some(there) = there.min_by(|a, b| far(a).total_cmp(&far(b))) {
                item = there.clone();
            }
        }
        Err(Outcome::Stuck("The screen kept changing.".into()))
    }

    /// Opens a list and chooses what you want in there.
    fn choose(&mut self, list: &Item, view: &View, what: &str, by: By) -> Result<Chose, Outcome> {
        let plan = &use_item(list, 1, None);
        let label = matcher::label(list);
        let only_words = matches!(by, By::Words);
        // What it will be, once that is clear and allowed.
        let mut choice = match by {
            By::Name(name) => Some(name),
            _ => None,
        };
        let mut allowed = false;
        let day = calendar::said(what, &self.step, self.body.today());
        for _ in 0..=MAX_TRIES {
            let Some(opened) = self.carry_out(plan)? else {
                return Ok(Chose::Moved);
            };
            if let Some(day) = day.filter(|_| choice.is_none() && !only_words) {
                let shown = self.body.calendar(list, &[]);
                self.still_running()?;
                if calendar::is_calendar(&shown) {
                    return self.choose_day(list, shown, day);
                }
            }
            let mut choices = self.body.choices(list);
            self.still_running()?;
            if choices.is_empty() {
                choices = self.body.choices_by_key(list);
                self.still_running()?;
            }
            if choices.is_empty() {
                // It was no list.
                return Ok(if only_words {
                    Chose::Nothing
                } else {
                    Chose::Opened(opened)
                });
            }
            let item = match &choice {
                Some(name) => choices.into_iter().find(|item| item.name == *name),
                None if only_words => {
                    let which = form::choice(&choices, label, what);
                    let found = which.map(|i| choices[i].clone());
                    self.in_lists
                        .extend(choices.into_iter().map(|item| (list.clone(), item)));
                    found
                }
                None => self.pick_in_list(label, choices, view, what)?,
            };
            let Some(item) = item else {
                // A button may open more than a list.
                if (asks_to_see(what) || list.kind == "button") && !only_words {
                    return Ok(Chose::Opened(opened));
                }
                self.body.close(list);
                return Ok(Chose::Nothing);
            };
            let action = click(item.frame.middle(), 1);
            let Some(target) = self.body.target(&action, Some(&item)) else {
                self.body.close(list);
                return Ok(Chose::Moved);
            };
            if !allowed && lock(self.policy).check(&action, &target) != Verdict::Allow {
                // Your click on the answer would close the list, so it opens again after that.
                self.body.close(list);
                self.permit(&action, &target)?;
                allowed = true;
                choice = Some(item.name);
                continue;
            }
            self.still_running()?;
            if let Action::Click { at, .. } = &action {
                self.body.point(*at);
            }
            self.perform(&action, &describe(&action, &target))?;
            self.ahead = self.next;
            if let Some(next) = self.next {
                self.body.point(next);
            }
            let took = self.body.took(list, &item);
            self.still_running()?;
            if took {
                let did = format!("choose \"{}\" in \"{label}\"", item.name);
                return Ok(Chose::This(did));
            }
            choice = Some(item.name);
        }
        let item = choice.unwrap_or_default();
        Err(Outcome::Stuck(format!("\"{label}\" did not take \"{item}\".")))
    }

    /// Turns the pages of an open calendar until this day is there, and takes it.
    fn choose_day(&mut self, list: &Item, mut shown: Vec<Item>, day: Day) -> Result<Chose, Outcome> {
        let label = matcher::label(list);
        for _ in 0..MAX_MONTHS {
            let Some(step) = calendar::next_step(&shown, day) else {
                break;
            };
            let (calendar::Step::Take(i) | calendar::Step::Turn(i)) = step;
            let clicked = self.carry_out(&use_item(&shown[i], 1, None))?;
            if let (calendar::Step::Take(_), Some(_)) = (step, &clicked) {
                let took = self.body.took(list, &shown[i]);
                self.still_running()?;
                return if took {
                    Ok(Chose::This(format!("choose \"{day}\" in \"{label}\"")))
                } else {
                    Err(Outcome::Stuck(format!("\"{label}\" did not take \"{day}\".")))
                };
            }
            // If the day was not there any more, it looks again.
            let before = clicked.map_or(vec![], |_| take(&mut shown));
            shown = self.body.calendar(list, &before);
            self.still_running()?;
        }
        self.body.close(list);
        Ok(Chose::Nothing)
    }

    /// Nothing on the screen fits, but what you want may be in a list that is closed. This opens them one
    /// after the other. The model is only asked if none has just your words, and once for all of them.
    fn look_in_lists(
        &mut self,
        view: &View,
        what: &str,
        only_words: bool,
        tried: Option<usize>,
    ) -> Result<Option<String>, Outcome> {
        self.in_lists.clear();
        if !self.is_order {
            return Ok(None);
        }
        let shows_choice =
            |item: &&Item| item.kind == "popup" && !item.around && matcher::label(item) != item.name;
        let mut lists: Vec<&Item> = view.items.iter().filter(shows_choice).collect();
        lists.retain(|list| tried != Some(list.id) && !rows::is_of_others(view, list, what));
        lists.sort_by_key(|list| !picker::names(what, matcher::label(list)));
        for list in lists.into_iter().take(MAX_LISTS) {
            let open = click(list.frame.middle(), 1);
            let target = self.body.target(&open, Some(list));
            let verdict = target.map(|target| lock(self.policy).check(&open, &target));
            // It would be a nuisance if you had to approve this.
            if verdict != Some(Verdict::Allow) {
                continue;
            }
            match self.choose(list, view, what, By::Words)? {
                Chose::This(did) => return Ok(Some(did)),
                Chose::Nothing => {}
                Chose::Opened(_) | Chose::Moved => return Ok(None),
            }
        }
        if only_words || self.in_lists.is_empty() {
            return Ok(None);
        }
        let choices = take(&mut self.in_lists);
        let named = |(list, item): &(Item, Item)| Item {
            name: format!("{}: {}", matcher::label(list), item.name),
            ..item.clone()
        };
        let inside = View {
            items: choices.iter().map(named).collect(),
            icons: vec![],
            ..view.clone()
        };
        let Pick::Click(i) = self.pick(&inside, what)? else {
            return Ok(None);
        };
        let (list, item) = &choices[i];
        Ok(
            match self.choose(list, view, what, By::Name(item.name.clone()))? {
                Chose::This(did) => Some(did),
                _ => None,
            },
        )
    }

    /// The choice you want in this open list.
    fn pick_in_list(
        &mut self,
        label: &str,
        mut choices: Vec<Item>,
        view: &View,
        what: &str,
    ) -> Result<Option<Item>, Outcome> {
        if choices.len() > LONG_LIST {
            let named = |item: &Item| picker::names(what, &item.name);
            if choices.iter().any(named) {
                choices.retain(named);
            }
        }
        let named = moments::choice(&choices, what, self.body.today())
            .or_else(|| form::choice(&choices, label, what))
            .or_else(|| form::named_choice(&choices, what));
        if let Some(i) = named {
            return Ok(Some(choices.swap_remove(i)));
        }
        let inside = View {
            window: label.into(),
            items: choices,
            icons: vec![],
            ..view.clone()
        };
        Ok(match self.pick(&inside, what)? {
            Pick::Click(i) => inside.items.into_iter().nth(i),
            _ => None,
        })
    }

    /// Picks a command in a closed menu. Only opening it would not be what you asked for.
    fn decide_in_menu(&mut self, view: &View, menu: &Item, request: &str) -> Result<Option<Plan>, Outcome> {
        let mut commands = match self.command_named(Some(menu), request)? {
            Named::Command(plan) => return Ok(Some(plan)),
            Named::Greyed(name) => return Err(greyed_out(&name)),
            Named::Other(commands) => commands,
        };
        commands.retain(|command| !is_this_window(command, view));
        if commands.is_empty() {
            return Ok(Some(use_item(menu, 1, None)));
        }
        let inside = View {
            window: format!("{} menu", menu.name),
            items: commands,
            ..view.clone()
        };
        Ok(match self.pick(&inside, request)? {
            Pick::Click(i) => Some(use_item(&inside.items[i], 1, None)),
            _ => None,
        })
    }

    /// Picks a command in any menu, for when nothing on the screen fits.
    fn decide_in_all_menus(&mut self, view: &View, request: &str) -> Result<Option<Plan>, Outcome> {
        let commands = match self.command_named(None, request)? {
            Named::Command(plan) => return Ok(Some(plan)),
            Named::Greyed(name) => return Err(greyed_out(&name)),
            Named::Other(commands) => commands,
        };
        let Some(menus) = all_menus(view, commands) else {
            return Ok(None);
        };
        Ok(match self.pick(&menus, request)? {
            Pick::Click(i) => Some(use_item(&menus.items[i], 1, None)),
            _ => None,
        })
    }

    /// Looks for a command in this menu, or in any of them, that has your words as its name.
    fn command_named(&mut self, menu: Option<&Item>, request: &str) -> Result<Named, Outcome> {
        let begun = Instant::now();
        loop {
            let commands = self.body.commands(menu);
            if let Some(i) = matcher::command(&commands.on, request) {
                let command = &commands.on[i];
                self.log(
                    "picked",
                    json!({"thing": command.name, "sure": 1.0, "pick_ms": begun.elapsed().as_millis() as u64}),
                );
                return Ok(Named::Command(use_item(command, 1, None)));
            }
            let Some(command) = matcher::with_name(&commands.off, request) else {
                return Ok(Named::Other(commands.on));
            };
            if commands.settled {
                return Ok(Named::Greyed(command.name.clone()));
            }
            sleep(PAUSE);
            self.still_running()?;
        }
    }

    /// The view with names for its icons, as far as the model has any.
    fn with_icons(&mut self, view: &View) -> Result<View, Outcome> {
        if view.icons.is_empty() {
            return Ok(view.clone());
        }
        if let Some((_, named)) = self.with_names.as_ref().filter(|(of, _)| of == view) {
            return Ok(named.clone());
        }
        let begun = Instant::now();
        let (named, why) = with_icons(view, self.mind, self.body, self.control, self.epoch);
        self.still_running()?;
        let mut detail = json!({"icons": view.icons.len(), "unknown": named.icons.len(), "icons_ms": begun.elapsed().as_millis() as u64});
        match why {
            Some(why) => detail["why"] = why.into(),
            None => self.with_names = Some((view.clone(), named.clone())),
        }
        self.log("icons", detail);
        Ok(named)
    }

    /// Looks for an icon by what a button for this is usually called.
    ///
    /// Of 159 requests in new words this found 14 more. It comes before the menus because it is faster.
    fn decide_by_usual_name(&mut self, view: &View, request: &str) -> Result<Option<Plan>, Outcome> {
        let view = &self.with_icons(view)?;
        if !view.items.iter().any(|item| item.kind == "icon") {
            return Ok(None);
        }
        let begun = Instant::now();
        let name = self.mind.usual_name(request, self.control, self.epoch);
        self.still_running()?;
        let name = name.map_err(failed)?;
        let icon = wording::icon_for(&name, view).map(|i| &view.items[i]);
        self.log(
            "called",
            json!({"name": name, "thing": icon.map(|icon| &icon.name), "call_ms": begun.elapsed().as_millis() as u64}),
        );
        Ok(icon.map(|icon| use_item(icon, 1, None)))
    }

    /// Asks once more, with nothing but the icons on the list.
    fn decide_by_icons(&mut self, view: &View, request: &str) -> Result<Option<Plan>, Outcome> {
        let mut only_icons = view.clone();
        only_icons.items.retain(|item| item.kind == "icon");
        if only_icons.items.is_empty() {
            return Ok(None);
        }
        Ok(match self.pick_surely(&only_icons, request)? {
            (Pick::Click(i), sure) if sure >= SURE_OF_ICON => Some(use_item(&only_icons.items[i], 1, None)),
            _ => None,
        })
    }

    fn decide_by_picture(&mut self, view: &View, request: &str) -> Result<Plan, Outcome> {
        let view = &self.with_icons(view)?;
        if let Some(plan) = self.decide_by_icons(view, request)? {
            return Ok(plan);
        }
        let Seen { place: spot, sure } = self.look(request)?;
        let Some(item) = view.at(spot) else {
            return Ok((vec![click(spot, 1)], None));
        };
        // It cannot tell small icons apart. It is only sure that there is one like that somewhere.
        if sure < SURE_AGAINST_LIST || item.kind == "icon" {
            return Err(Outcome::NotFound(request.into()));
        }
        if item.kind != "field" {
            let opens = ["file", "folder"].contains(&item.kind.as_str());
            return Ok(use_item(item, if opens { 2 } else { 1 }, None));
        }
        // A picture only tells where. Ask again about this one field to learn what to type.
        let only_this = View {
            items: vec![item.clone()],
            ..view.clone()
        };
        let text = match self.pick(&only_this, request)? {
            Pick::Type(_, text) => Some(text),
            _ => None,
        };
        Ok(use_item(item, 1, text))
    }

    /// Some searches begin by opening the field. This types into it, if there is one now.
    fn finish_search(&mut self, what: &str, before: View) -> Result<Option<String>, Outcome> {
        let view = self.screen(Some(before), REACTION)?;
        let Pick::Type(i, text) = self.pick(&view, what)? else {
            return Ok(None);
        };
        self.carry_out(&use_item(&view.items[i], 1, Some(text)))
    }

    /// Finds it in a picture of the window, and then exactly in a close-up. Returns the place on
    /// the screen, and how sure that is.
    fn look(&mut self, request: &str) -> Result<Seen, Outcome> {
        let begun = Instant::now();
        let seen = self.look_twice(request)?;
        self.log(
            "looked",
            json!({"sure": seen.as_ref().map(|seen| seen.sure), "look_ms": begun.elapsed().as_millis() as u64}),
        );
        seen.ok_or_else(|| Outcome::NotFound(request.into()))
    }

    /// Mostly the first look is enough to see that it is not there.
    fn look_twice(&mut self, request: &str) -> Result<Option<Seen>, Outcome> {
        let (png, window) = self.body.picture(None).map_err(Outcome::Failed)?;
        let rough = self.mind.point(&png, request, self.control, self.epoch);
        self.still_running()?;
        let Some(rough) = rough.map_err(failed)? else {
            return Ok(None);
        };
        let part = Some(close_up(&window, window.spot(rough)));
        let (png, part) = self.body.picture(part).map_err(Outcome::Failed)?;
        let seen = self.mind.find(&png, request, self.control, self.epoch);
        self.still_running()?;
        let seen = seen.map_err(failed)?;
        Ok(seen.map(|seen| Seen {
            place: part.spot(seen.place),
            ..seen
        }))
    }

    /// Returns what the last action was, or `None` if the screen changed first.
    fn carry_out(&mut self, (actions, item): &Plan) -> Result<Option<String>, Outcome> {
        if let Some(Action::Click { at, .. }) = actions.first()
            && self.ahead.take() != Some(*at)
        {
            self.body.point(*at);
        }
        let mut last = None;
        for action in actions {
            self.still_running()?;
            let Some(what) = self.get_permission(action, item.as_ref())? else {
                return Ok(None);
            };
            self.still_running()?;
            let had_changed = self.has_changed;
            let is_link = match &item {
                Some(item) if item.kind == "link" => true,
                // Looking takes a moment, so only for what can be a part of an app.
                Some(item) if ["option", "tab"].contains(&item.kind.as_str()) || item.aside => {
                    long::sight::Sight::leads(&self.view()?, item)
                }
                _ => false,
            };
            self.perform(action, &what)?;
            if is_link && matches!(action, Action::Click { .. }) {
                self.has_changed = had_changed;
            }
            last = Some(what);
        }
        if let (Some(did), Some(Action::Type(text)), Some(field)) = (&mut last, actions.last(), item)
            && let Some(more) = self.take_offer(field, text)?
        {
            *did += &format!(", then {more}");
        }
        Ok(last)
    }

    /// Some fields forget your words unless you also click what they offer for them.
    fn take_offer(&mut self, field: &Item, text: &str) -> Result<Option<String>, Outcome> {
        let offers = self.body.offers(field, text);
        self.still_running()?;
        let label = matcher::label(field);
        // "Rome, Italy" for "Rome", but not "Romeo". The page puts the likely ones first.
        let begins = |item: &Item| {
            let name = item.name.to_lowercase();
            let rest = name.strip_prefix(&text.trim().to_lowercase());
            rest.is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
        };
        let which = form::choice(&offers, label, text).or_else(|| offers.iter().position(begins));
        let Some(item) = which.map(|i| &offers[i]) else {
            return Ok(None);
        };
        let action = click(item.frame.middle(), 1);
        let Some(target) = self.body.target(&action, Some(item)) else {
            return Ok(None);
        };
        if lock(self.policy).check(&action, &target) != Verdict::Allow {
            return Ok(None);
        }
        self.body.point(middle(item));
        self.perform(&action, &describe(&action, &target))?;
        self.body.took(field, item);
        self.still_running()?;
        Ok(Some(format!("choose \"{}\" in \"{label}\"", item.name)))
    }

    /// Does what is allowed already.
    fn perform(&mut self, action: &Action, what: &str) -> Result<(), Outcome> {
        let begun = Instant::now();
        self.body.tell(what);
        let acted = self.body.act(action, self.control, self.epoch);
        self.still_running()?;
        acted.map_err(Outcome::Failed)?;
        self.has_changed |= !matches!(action, Action::Scroll { .. } | Action::Move { .. });
        self.log(
            "acted",
            json!({"action": what, "act_ms": begun.elapsed().as_millis() as u64}),
        );
        Ok(())
    }

    /// Returns what is about to happen, or `None` if the thing at the spot changed.
    fn get_permission(&mut self, action: &Action, item: Option<&Item>) -> Result<Option<String>, Outcome> {
        let Some(target) = self.body.target(action, item) else {
            return Ok(None);
        };
        let what = describe(action, &target);
        if !self.permit(action, &target)? {
            return Ok(Some(what));
        }
        // An answer takes time, and the yes was for exactly this.
        let same = self.body.target(action, item).as_ref() == Some(&target);
        Ok(same.then_some(what))
    }

    /// Goes on if this is allowed. Returns whether it had to ask you.
    fn permit(&mut self, action: &Action, target: &Target) -> Result<bool, Outcome> {
        let what = describe(action, target);
        self.secret |= target.secure;
        let verdict = lock(self.policy).check(action, target);
        match verdict {
            Verdict::Allow => Ok(false),
            Verdict::Refuse(why) => {
                self.log("refused", json!({"action": what, "reason": why}));
                Err(Outcome::Failed(why))
            }
            Verdict::Ask { reason, serious } => {
                if serious && self.batch.as_mut().is_some_and(|batch| batch.is_allowed(target)) {
                    return Ok(false);
                }
                let batch = self.batch.as_ref().filter(|_| serious);
                let what = batch.map_or(what.clone(), |batch| batch.question(&what));
                let prompt = Prompt {
                    action: what.clone(),
                    reason,
                    can_allow_for_task: !serious,
                    can_say_yes: !serious,
                };
                let answer = self.approver.ask(&prompt, self.control, self.epoch);
                self.still_running()?;
                self.log("asked", json!({"action": what, "answer": format!("{answer:?}")}));
                match answer {
                    Answer::No => return Err(Outcome::Declined(what)),
                    Answer::ForTask => lock(self.policy).allow_for_task(action, target),
                    Answer::Once => {}
                }
                if let Some(batch) = self.batch.as_mut().filter(|_| serious) {
                    batch.allow(target);
                }
                Ok(true)
            }
        }
    }

    fn still_running(&self) -> Result<(), Outcome> {
        if self.control.allows(self.epoch) {
            Ok(())
        } else {
            Err(Outcome::Stopped)
        }
    }

    fn log(&mut self, kind: &str, detail: Value) {
        let detail = if self.secret {
            without_words(detail)
        } else {
            detail
        };
        self.journal.write(self.epoch, kind, detail);
    }
}

fn greyed_out(command: &str) -> Outcome {
    Outcome::Failed(format!("\"{command}\" is greyed out."))
}

impl From<ModelError> for Outcome {
    fn from(why: ModelError) -> Self {
        match why {
            ModelError::Interrupted => Outcome::Stopped,
            ModelError::Unreachable => Outcome::Failed("The local model is not running.".into()),
            ModelError::Unclear => Outcome::Failed("The model did not answer the check.".into()),
            ModelError::Failed(why) => Outcome::Failed(why),
        }
    }
}

fn failed(why: ModelError) -> Outcome {
    why.into()
}

fn lock(policy: &Mutex<Policy>) -> MutexGuard<'_, Policy> {
    policy.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Says what an action does, for questions and the log.
pub fn describe(action: &Action, target: &Target) -> String {
    let app = target
        .app_name
        .as_ref()
        .map_or(String::new(), |app| format!(" in {app}"));
    let spot = target
        .label
        .as_ref()
        .or(target.looks.as_ref())
        .map_or("an unlabelled spot".to_owned(), |l| format!("\"{l}\""));
    match action {
        Action::Type(_) if target.secure => format!("type in a password field{app}"),
        Action::Keypress(_) if target.secure => format!("press keys in a password field{app}"),
        Action::Click {
            button: Button::Right,
            ..
        } => format!("right-click {spot}{app}"),
        Action::Click { count: 2.., .. } => format!("double-click {spot}{app}"),
        Action::Click { .. } => format!("click {spot}{app}"),
        Action::Move { .. } => format!("point at {spot}{app}"),
        Action::Drag { .. } => format!("drag {spot}{app}"),
        Action::Type(text) => format!("type \"{text}\"{app}"),
        Action::Set { value, .. } => {
            let name = target.label.as_deref().unwrap_or("it");
            let name = name.split_once(": ").map_or(name, |(name, _)| name);
            let name = name.strip_suffix(", empty").unwrap_or(name);
            match value.chars().next() {
                Some('+') => format!("turn \"{name}\" up{app}"),
                Some('-') if value.ends_with('%') => format!("turn \"{name}\" down{app}"),
                _ => format!("set \"{name}\" to {value}{app}"),
            }
        }
        Action::OpenApp(name) => format!("open {name}"),
        Action::Leave { app, how } => {
            let app = target.app_name.as_ref().unwrap_or(app);
            match how {
                Leaving::Quit => format!("quit {app}"),
                Leaving::Close => format!("close the window of {app}"),
                Leaving::Hide => format!("hide {app}"),
                Leaving::Minimise => format!("minimise {app}"),
            }
        }
        Action::OpenSite(address) => {
            let address = address.trim_start_matches("https://").trim_end_matches('/');
            format!("open {address}")
        }
        Action::Keypress(keys) => format!("press {}{app}", keys.join("+")),
        Action::Scroll { dx, dy, .. } => {
            let way = match (*dx, *dy) {
                (..0.0, _) => "to the left",
                (0.0, ..0.0) => "up",
                (0.0, _) => "down",
                _ => "to the right",
            };
            format!("scroll {way}{app}")
        }
        Action::Show { .. } => format!("scroll to {spot}{app}"),
        Action::Wait(seconds) => format!("wait {seconds} seconds"),
        Action::Screenshot => "look at the screen".into(),
        Action::Terminate { .. } => "finish".into(),
        Action::Bash(command) => format!("run: {command}"),
    }
}
