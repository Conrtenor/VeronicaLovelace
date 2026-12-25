use super::*;
use crate::action::Way;
use crate::models::beyond::Whole;
use crate::models::planner;
use crate::safety::policy::Mode;
use crate::task::long::{Helper, Lesson};

/// Everything a test needs to script, and everything it can check afterwards.
pub(super) struct World {
    request: &'static str,
    /// Stop was pressed while the request still waited for its turn.
    stop_early: bool,
    control: Control,
    policy: Mutex<Policy>,
    pub(super) mind: FakeMind,
    body: FakeBody,
    approver: FakeApprover,
    pub(super) log: tempfile::TempDir,
}
pub(super) struct FakeMind {
    pub(super) steps: Vec<Step>,
    /// What it was asked to pick, and in which window.
    pub(super) asked: Vec<(String, String)>,
    /// How many things were on each of those lists.
    saw: Vec<usize>,
    /// The windows it was told about in advance, and everything in them.
    ahead: Vec<String>,
    ahead_of: Vec<View>,
    pub(super) picked_from: Vec<View>,
    /// What it calls icons, by what they look like. Others it has not seen yet.
    names: HashMap<u64, String>,
    /// The icons it was shown.
    shown: Vec<u64>,
    stop_at_icon: bool,
    /// The last one is repeated.
    picks: VecDeque<Result<Pick, ModelError>>,
    /// Where it finds a place for several details, for each time it is asked.
    forms: VecDeque<Form>,
    /// What it was asked to find places for, and how many things there were.
    filled: Vec<(String, usize)>,
    /// What it says a button for the request is called.
    usual: &'static str,
    words_asked: Vec<String>,
    /// What it answers if this is in the text. Otherwise the page does not say it.
    pub(super) knows_from: Vec<(&'static str, &'static str)>,
    /// The questions it got, with the page.
    read: Vec<String>,
    stop_while_reading: bool,
    /// The first look at a picture finds nothing like it.
    pub(super) nowhere: bool,
    place: Place,
    sure: f64,
    stop_during_pick: bool,
    pub sure_of_pick: f64,
    maybe: Option<usize>,
    pub(super) guess: Option<usize>,
    calls: usize,
    way: Option<Way>,
    scrolled: bool,
    /// The plan it makes, and what it says to questions with these words.
    pub(super) plan: Vec<planner::Part>,
    pub(super) says: Vec<(&'static str, &'static str)>,
    pub(super) planned: usize,
}
/// Says no to everything else.
struct Says<'a>(&'a [(&'static str, &'static str)]);
impl Says<'_> {
    fn to(&self, question: &str) -> Option<String> {
        let known = self.0.iter().find(|(asked, _)| question.contains(asked));
        known.map(|(_, says)| (*says).into())
    }
}
impl Helper for Says<'_> {
    fn say(&mut self, lesson: Lesson, question: &str, _: &str) -> Result<String, Outcome> {
        let other = if lesson == Lesson::Form { "keep" } else { "no" };
        Ok(self.to(question).unwrap_or(other.into()))
    }
    fn likely(&mut self, _: Lesson, question: &str) -> Result<f64, Outcome> {
        Ok(if self.to(question).is_some_and(|says| says == "yes") {
            0.99
        } else {
            0.01
        })
    }
    fn read(&mut self, question: &str, _: &str, _: Day) -> Result<Option<String>, Outcome> {
        Ok(self.to(question))
    }
    fn things(&mut self, _: &str, _: &str) -> Result<Vec<String>, Outcome> {
        Ok(vec![])
    }
}
struct FakeBody {
    view: View,
    /// Each action leads to the next of these windows, after the screen was read this often.
    next: VecDeque<(usize, &'static str)>,
    coming: Option<(usize, &'static str)>,
    /// What the next window has in addition.
    brings: Vec<Item>,
    secure: bool,
    /// For each time it is asked what is at the spot: has that changed?
    changed: VecDeque<bool>,
    /// Every look shows something else.
    restless: bool,
    /// A clock on the screen moves on with every look, and so does the title of another tab.
    clock: bool,
    /// The app only tells what is in it after this many looks.
    waking: usize,
    /// Stop is pressed while it wakes up.
    stop_waking: Option<Control>,
    stop_after_act: bool,
    broken: bool,
    /// What each icon in the view looks like.
    looks: Vec<u64>,
    looked: usize,
    /// What is out of sight.
    below: Vec<Item>,
    /// The commands of its only menu, if it has one.
    commands: Commands,
    /// What there is in its only list, if that opens, and whether it is open.
    list: Vec<&'static str>,
    /// Buttons say that they open something.
    opens: bool,
    /// What it shows once a key was pressed.
    for_keys: Vec<&'static str>,
    /// The same for lists that have other things in them.
    lists: HashMap<usize, Vec<&'static str>>,
    /// The pages of its calendar, and which one it shows.
    months: Vec<&'static str>,
    month: usize,
    /// The calendar is a part of the page.
    on_page: bool,
    /// Only this window has what the next one brings.
    brings_in: Option<&'static str>,
    open: bool,
    /// It loses this many choices before it takes one.
    loses: usize,
    /// After this many looks, what is greyed out comes on.
    late: usize,
    reads: usize,
    pictures: usize,
    close_ups: Vec<Rect>,
    pointed: Vec<Point>,
    offers: Vec<&'static str>,
    /// How often it had pointed somewhere when it began to wait for a list to close.
    waited: Vec<usize>,
    told: Vec<String>,
    menu_reads: usize,
    acts: Vec<Action>,
}
struct FakeApprover {
    answer: Answer,
    /// The first answers, if they are not all the same.
    then: VecDeque<Answer>,
    stop_first: bool,
    asked: Vec<Prompt>,
}

impl Mind for FakeMind {
    fn read_ahead(&mut self, view: &View) {
        self.ahead.push(view.window.clone());
        self.ahead_of.push(view.clone());
    }
    fn split(
        &mut self,
        _: &str,
        is_app: &dyn Fn(&str) -> bool,
        _: &Control,
        _: u64,
    ) -> Result<Vec<Step>, ModelError> {
        assert!(is_app("Safari") && !is_app("Letters"));
        Ok(self.steps.clone())
    }
    fn pick(&mut self, view: &View, what: &str, control: &Control, _: u64) -> Result<Choice, ModelError> {
        self.calls += 1;
        self.asked.push((what.into(), view.window.clone()));
        self.saw.push(view.items.len());
        self.picked_from.push(view.clone());
        if self.stop_during_pick {
            control.stop();
        }
        let pick = match self.picks.len() {
            1 => self.picks[0].clone(),
            _ => self.picks.pop_front().expect("a test needs at least one pick"),
        };
        pick.map(|pick| {
            let said = match &pick {
                Pick::Type(_, text) => format!("\"Title\" field #4 = \"{text}\""),
                _ => "\"New Note\" button #1".into(),
            };
            Choice {
                pick,
                said,
                sure: self.sure_of_pick,
                maybe: self.maybe,
                guess: self.guess,
            }
        })
    }
    fn fill(&mut self, view: &View, request: &str, _: &Control, _: u64) -> Result<Form, ModelError> {
        self.filled.push((request.into(), view.items.len()));
        Ok(self.forms.pop_front().unwrap_or_default())
    }
    fn usual_name(&mut self, request: &str, _: &Control, _: u64) -> Result<String, ModelError> {
        self.words_asked.push(request.into());
        Ok(self.usual.into())
    }
    fn leads_to(&mut self, view: &View, asks: &str, c: &Control, e: u64) -> Result<Option<Pick>, ModelError> {
        self.pick(view, asks, c, e).map(|choice| Some(choice.pick))
    }
    fn answer_from(&mut self, _: Who, prompt: &str, control: &Control, _: u64) -> Result<Said, ModelError> {
        self.read.push(prompt.into());
        if self.stop_while_reading {
            control.stop();
            return Err(ModelError::Interrupted);
        }
        let found = self.knows_from.iter().find(|(text, _)| prompt.contains(text));
        Ok(Said {
            lines: vec![1],
            answer: found.map_or("Not on this page.", |(_, answer)| answer).into(),
        })
    }
    fn knows(&self, look: u64) -> Option<String> {
        self.names.get(&look).cloned()
    }
    fn way(&mut self) -> &mut Option<Way> {
        &mut self.way
    }
    fn scrolled(&mut self) -> &mut bool {
        &mut self.scrolled
    }
    fn plan(&mut self, _: &str, _: &Control, _: u64) -> Result<Vec<planner::Part>, ModelError> {
        self.planned += 1;
        Ok(self.plan.clone())
    }
    fn helper<'a>(&'a mut self, _: &'a Control, _: u64) -> Option<Box<dyn Helper + 'a>> {
        Some(Box::new(Says(&self.says)))
    }
    fn remember(&mut self, look: u64, name: String) {
        self.names.insert(look, name);
    }
    fn learn(&mut self, png: &[u8], look: u64, control: &Control, _: u64) -> Result<(), ModelError> {
        assert_eq!(png, look.to_le_bytes(), "the picture shows this icon");
        self.shown.push(look);
        if self.stop_at_icon {
            control.stop();
            return Err(ModelError::Interrupted);
        }
        self.names.insert(look, format!("shape {look}: do {look}"));
        Ok(())
    }
    fn point(&mut self, _: &[u8], _: &str, _: &Control, _: u64) -> Result<Place, ModelError> {
        Ok((!self.nowhere).then_some((0.25, 0.75)))
    }
    fn find(&mut self, _: &[u8], _: &str, _: &Control, _: u64) -> Result<Option<Seen>, ModelError> {
        Ok(self.place.map(|place| Seen {
            place,
            sure: self.sure,
        }))
    }
}
impl Body for FakeBody {
    fn tell(&mut self, doing: &str) {
        self.told.push(doing.into());
    }
    fn page(&mut self) -> Result<Page, String> {
        let title = Item {
            name: format!("This is {}", self.view.window),
            kind: "text".into(),
            frame: rect(300.0, 500.0, 200.0, 20.0),
            ..Item::default()
        };
        let items = [&[title][..], &self.view.items].concat();
        Ok(Page::new("Notes", &self.view.window, &items))
    }
    fn shows(&mut self, place: &Rect) -> bool {
        place.y < 600.0
    }
    fn has_app(&self, name: &str) -> bool {
        name == "Safari"
    }
    fn view(&mut self) -> Result<View, String> {
        self.reads += 1;
        if self.waking > 0 {
            self.waking -= 1;
            if let Some(control) = &self.stop_waking {
                control.stop();
            }
            return Ok(View {
                waking: true,
                ..View::default()
            });
        }
        if self.restless {
            self.view.window = format!("Page {}", self.reads);
        }
        if self.clock {
            self.view.items.truncate(4);
            let mail = ["Mail", "You have mail"][self.reads % 2];
            for (kind, name) in [("text", format!("{} s left", self.reads)), ("tab", mail.into())] {
                self.view.items.push(Item {
                    id: self.view.items.len(),
                    name,
                    kind: kind.into(),
                    frame: rect(0.0, 700.0, 50.0, 20.0),
                    ..Item::default()
                });
            }
        }
        match &mut self.coming {
            Some((0, window)) => {
                self.view.window = (*window).into();
                if self.brings_in.is_none_or(|only| only == *window) {
                    self.view.items.append(&mut self.brings);
                }
                self.coming = None;
            }
            Some((reads, _)) => *reads -= 1,
            None => {}
        }
        let mut view = self.view.clone();
        if self.on_page {
            view.items.extend(self.days());
        }
        Ok(view)
    }
    fn picture(&mut self, part: Option<Rect>) -> Result<(Vec<u8>, Rect), String> {
        match part {
            Some(part) => self.close_ups.push(part),
            None => self.pictures += 1,
        }
        let whole = rect(100.0, 100.0, 1000.0, 800.0);
        Ok((
            vec![1],
            if part.is_none() {
                whole
            } else {
                rect(100.0, 100.0, 200.0, 400.0)
            },
        ))
    }
    fn looks(&mut self, view: &View) -> Result<Vec<Option<u64>>, String> {
        self.looked += 1;
        if self.looks.is_empty() {
            return Err("the window is gone".into());
        }
        assert_eq!(view.icons.len(), self.looks.len());
        let look = |look: &u64| (*look != BLANK).then_some(*look);
        Ok(self.looks.iter().map(look).collect())
    }
    fn known(&mut self, which: usize) -> Option<String> {
        (self.looks[which] == PLUS).then(|| "plus: add".into())
    }
    fn icon(&mut self, which: usize) -> Result<Vec<u8>, String> {
        Ok(self.looks[which].to_le_bytes().into())
    }
    fn point(&mut self, at: Point) {
        self.pointed.push(at);
    }
    fn commands(&mut self, menu: Option<&Item>) -> Commands {
        assert!(menu.is_none_or(|menu| menu.kind == "menu"));
        self.menu_reads += 1;
        if self.late > 0 {
            self.late -= 1;
            if self.late == 0 {
                self.commands.on.append(&mut self.commands.off);
            }
        }
        Commands {
            settled: self.late == 0,
            ..self.commands.clone()
        }
    }
    fn choices(&mut self, list: &Item) -> Vec<Item> {
        assert!((list.kind == "popup" || self.opens) && !self.acts.is_empty());
        let list = self.lists.get(&list.id).unwrap_or(&self.list);
        self.open = !list.is_empty();
        let choice = |(i, name): (usize, &&str)| Item {
            id: 100 + i,
            name: (*name).into(),
            kind: "option".into(),
            frame: rect(500.0, 20.0 * i as f64, 80.0, 20.0),
            ..Item::default()
        };
        list.iter().enumerate().map(choice).collect()
    }
    fn offers(&mut self, field: &Item, _: &str) -> Vec<Item> {
        assert_eq!(field.kind, "field");
        let offer = |name: &&str| Item {
            name: (*name).into(),
            kind: "text".into(),
            ..Item::default()
        };
        self.offers.iter().map(offer).collect()
    }
    fn opens(&mut self, button: &Item) -> bool {
        self.opens && button.kind == "button"
    }
    fn choices_by_key(&mut self, list: &Item) -> Vec<Item> {
        self.list = take(&mut self.for_keys);
        self.choices(list)
    }
    fn today(&self) -> Day {
        Day::after_1970(20_809) // December 22, 2026
    }
    fn calendar(&mut self, _: &Item, before: &[Item]) -> Vec<Item> {
        let now = self.days();
        self.open |= !now.is_empty();
        if now == before { vec![] } else { now }
    }
    fn took(&mut self, _: &Item, _: &Item) -> bool {
        self.waited.push(self.pointed.len());
        self.open = false;
        let lost = self.loses > 0;
        self.loses -= usize::from(lost);
        !lost
    }
    fn close(&mut self, _: &Item) {
        assert!(self.open);
        self.open = false;
    }
    fn whole(&mut self) -> Option<Whole> {
        let mut view = self.view.clone();
        view.window = "Further down".into();
        view.items.extend(self.below.iter().cloned());
        Some(Whole {
            view,
            shown: rect(0.0, 0.0, 1000.0, 2900.0),
        })
    }
    fn target(&mut self, _: &Action, expected: Option<&Item>) -> Option<Target> {
        let icon = expected.is_some_and(|item| item.kind == "icon");
        let name = expected.map(|item| item.name.clone());
        let target = Target {
            app_id: Some(self.view.app_id.clone()),
            app_name: Some(self.view.app_name.clone()),
            role: expected.map(|item| item.kind.clone()),
            looks: name.clone().filter(|name| icon && !name.is_empty()),
            label: name.filter(|_| !icon),
            secure: self.secure,
            ..Target::default()
        };
        (!self.changed.pop_front().unwrap_or(false)).then_some(target)
    }
    fn act(&mut self, action: &Action, control: &Control, _: u64) -> Result<(), String> {
        self.acts.push(action.clone());
        if let (Action::Click { at, .. }, true) = (action, at_next(action))
            && !self.months.is_empty()
        {
            assert_eq!(at.y, 45.0);
            self.month = (self.month + 1).min(self.months.len() - 1);
        }
        if let Some(next) = self.next.pop_front() {
            self.coming = Some(next);
        }
        if self.stop_after_act {
            control.stop();
        }
        if self.broken {
            Err("The app did not answer.".into())
        } else {
            Ok(())
        }
    }
}
impl FakeBody {
    /// The page of the calendar that it shows.
    fn days(&self) -> Vec<Item> {
        let Some(month) = self.months.get(self.month) else {
            return vec![];
        };
        let mut names = vec![(*month).to_owned(), "Previous".into(), "Next".into()];
        names.extend((1..=31).map(|day| day.to_string()));
        let item = |(i, name): (usize, &String)| Item {
            id: 200 + i,
            name: name.clone(),
            kind: "button".into(),
            frame: rect(1000.0, 20.0 * i as f64, 10.0, 10.0),
            ..Item::default()
        };
        names.iter().enumerate().map(item).collect()
    }
}
/// Is this the button that turns the calendar?
fn at_next(action: &Action) -> bool {
    *action == click_at(1005.0, 45.0, 1)
}
impl Approver for FakeApprover {
    fn ask(&mut self, prompt: &Prompt, control: &Control, _: u64) -> Answer {
        self.asked.push(prompt.clone());
        if self.stop_first {
            control.stop();
        }
        if let Some(then) = self.then.pop_front() {
            return then;
        }
        self.answer
    }
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect { x, y, width, height }
}
fn click_at(x: f64, y: f64, count: u8) -> Action {
    Action::Click {
        at: Point { x, y },
        button: Button::Left,
        count,
    }
}

/// Things in the test window, and their middles: 0 at (50, 15), 1 at (50, 115) and so on.
const NEW_NOTE: usize = 0;
const SEND: usize = 1;
const FOLDER: usize = 2;
const FIELD: usize = 3;

impl World {
    pub(super) fn new(picks: &[Pick]) -> Self {
        let item = |i: usize, name: &str, kind: &str| Item {
            id: i,
            name: name.into(),
            kind: kind.into(),
            frame: rect(0.0, 100.0 * i as f64, 100.0, 30.0),
            ..Item::default()
        };
        Self {
            request: "Make a note",
            stop_early: false,
            control: Control::new(),
            policy: Mutex::new(Policy::new(Mode::Auto)),
            mind: FakeMind {
                steps: vec![Step::Do("Make a note".into())],
                asked: vec![],
                saw: vec![],
                ahead: vec![],
                ahead_of: vec![],
                picked_from: vec![],
                names: HashMap::new(),
                shown: vec![],
                stop_at_icon: false,
                picks: picks.iter().cloned().map(Ok).collect(),
                forms: VecDeque::new(),
                filled: vec![],
                usual: "something else",
                words_asked: vec![],
                knows_from: vec![],
                read: vec![],
                stop_while_reading: false,
                nowhere: false,
                place: None,
                sure: 0.9,
                stop_during_pick: false,
                sure_of_pick: 1.0,
                maybe: None,
                guess: None,
                calls: 0,
                way: None,
                scrolled: false,
                plan: vec![],
                says: vec![],
                planned: 0,
            },
            body: FakeBody {
                view: View {
                    app_id: "com.apple.Notes".into(),
                    app_name: "Notes".into(),
                    window: "All notes".into(),
                    items: vec![
                        item(0, "New Note", "button"),
                        item(1, "Send", "button"),
                        item(2, "Letters", "folder"),
                        item(3, "Title, empty", "field"),
                    ],
                    icons: vec![],
                    waking: false,
                    ..View::default()
                },
                next: VecDeque::new(),
                coming: None,
                brings: vec![],
                secure: false,
                changed: VecDeque::new(),
                restless: false,
                clock: false,
                waking: 0,
                stop_waking: None,
                stop_after_act: false,
                broken: false,
                looks: vec![],
                looked: 0,
                below: vec![],
                commands: Commands::default(),
                list: vec![],
                open: false,
                opens: false,
                for_keys: vec![],
                lists: HashMap::new(),
                months: vec![],
                month: 0,
                on_page: false,
                brings_in: None,
                loses: 0,
                late: 0,
                reads: 0,
                pictures: 0,
                close_ups: vec![],
                pointed: vec![],
                offers: vec![],
                waited: vec![],
                told: vec![],
                menu_reads: 0,
                acts: vec![],
            },
            approver: FakeApprover {
                answer: Answer::Once,
                then: VecDeque::new(),
                stop_first: false,
                asked: vec![],
            },
            log: tempfile::tempdir().unwrap(),
        }
    }
    fn run(&mut self) -> Outcome {
        let mut journal = Journal::open(&self.log.path().join("log")).unwrap();
        let epoch = self.control.start();
        if self.stop_early {
            self.control.stop();
        }
        let got = run_task(
            self.request,
            &mut self.mind,
            &mut self.body,
            &mut self.approver,
            &self.policy,
            &self.control,
            epoch,
            &mut journal,
        );
        assert!(
            !self.control.running(),
            "a finished task must not leave the assistant running"
        );
        got
    }
    /// The bar opens.
    fn look_ahead(&mut self) {
        self.names_to_listen_for();
    }
    fn names_to_listen_for(&mut self) -> Vec<String> {
        let (epoch, mut known) = (self.control.start(), vec![]);
        let names = &mut |names| known = names;
        look_ahead(&mut self.mind, &mut self.body, &self.control, epoch, names).unwrap();
        known
    }
    fn log(&self) -> String {
        std::fs::read_to_string(self.log.path().join("log")).unwrap()
    }
}
fn done(what: &str) -> Outcome {
    Outcome::Done(what.into())
}

#[test]
fn clicks_the_middle_of_what_was_picked() {
    let mut w = World::new(&[Pick::Click(NEW_NOTE)]);
    assert_eq!(w.run(), done("click \"New Note\" in Notes"));
    assert_eq!(w.body.acts, [click_at(50.0, 15.0, 1)]);
    assert_eq!(
        w.body.pointed,
        [Point { x: 50.0, y: 15.0 }],
        "the pointer shows it first"
    );
    assert_eq!((w.body.pictures, w.approver.asked.len()), (0, 0));
}

#[test]
fn waits_until_an_app_tells_what_is_in_it() {
    let mut w = World::new(&[Pick::Click(NEW_NOTE)]);
    w.body.waking = 5;
    assert_eq!(w.run(), done("click \"New Note\" in Notes"));
    assert_eq!(w.mind.asked.len(), 1);

    let mut w = World::new(&[]);
    w.body.waking = 5;
    w.look_ahead();
    assert_eq!((&*w.mind.ahead[0], w.body.reads), ("All notes", 6));
}

#[test]
fn stops_while_an_app_wakes_up() {
    let mut w = World::new(&[]);
    w.body.waking = 1000;
    w.body.stop_waking = Some(w.control.clone());
    assert_eq!((w.run(), w.body.reads), (Outcome::Stopped, 1));
    w.look_ahead();
    assert_eq!((w.mind.ahead.len(), w.body.reads), (0, 2));
}

#[test]
fn opens_with_a_double_click() {
    let mut w = World::new(&[Pick::Open(FOLDER)]);
    assert_eq!(w.run(), done("double-click \"Letters\" in Notes"));
    assert_eq!(w.body.acts, [click_at(50.0, 215.0, 2)]);
}

#[test]
fn clicks_a_field_before_typing_into_it() {
    let mut w = World::new(&[Pick::Type(FIELD, "Milk".into())]);
    assert_eq!(w.run(), done("type \"Milk\" in Notes"));
    assert_eq!(
        w.body.acts,
        [click_at(50.0, 315.0, 1), Action::Type("Milk".into())]
    );
}

/// An icon with nothing drawn on it.
const BLANK: u64 = 99;
/// This one comes with the system.
const PLUS: u64 = 98;

/// Buttons without a name that look like this. The first one is the thing number 4.
fn with_icons(looks: &[u64], picks: &[Pick]) -> World {
    let mut w = World::new(picks);
    w.body.looks = looks.to_vec();
    w.body.view.icons = (0..looks.len())
        .map(|i| Item {
            id: 4 + i,
            name: String::new(),
            kind: "icon".into(),
            frame: rect(20.0 * i as f64, 500.0, 20.0, 20.0),
            ..Item::default()
        })
        .collect();
    w
}

#[test]
fn icons_are_picked_by_what_they_look_like() {
    let mut w = with_icons(&[7, 8], &[Pick::Click(5)]);
    assert_eq!(w.run(), done("click \"shape 8: do 8\" in Notes"));
    assert_eq!(w.body.acts, [click_at(30.0, 510.0, 1)]);
    let list: Vec<_> = w.mind.picked_from[0].items.iter().map(|i| &*i.name).collect();
    // They come last, so that what it has read of the list so far still counts.
    assert_eq!(list[3..], ["Title, empty", "shape 7: do 7", "shape 8: do 8"]);
    assert_eq!((w.mind.shown, w.body.pictures), (vec![7, 8], 0));
}

#[test]
fn asks_before_it_uses_an_icon() {
    let mut w = with_icons(&[7], &[Pick::Click(4)]);
    w.approver.answer = Answer::No;
    assert_eq!(
        w.run(),
        Outcome::Declined("click \"shape 7: do 7\" in Notes".into())
    );
    assert!(w.body.acts.is_empty());
    assert!(
        w.approver.asked[0].reason.contains("no name"),
        "{:?}",
        w.approver.asked
    );
}

#[test]
fn shows_the_model_every_icon_once() {
    let looks: Vec<u64> = (0..35).chain([3, 3]).collect();
    let mut w = with_icons(&looks, &[Pick::Click(4)]);
    w.run();
    assert_eq!(w.mind.shown, looks[..35]);
    w.run();
    assert_eq!(w.mind.shown, looks[..35], "it remembers them");
    // Without the name of the right one it would pick a wrong one, so it waits for all of them.
    assert_eq!(w.mind.picked_from[0].items.len(), 4 + 37);
}

#[test]
fn says_in_the_log_why_icons_have_no_names() {
    let mut w = with_icons(&[7], &[Pick::Click(NEW_NOTE)]);
    w.body.looks.clear();
    assert_eq!(
        w.run(),
        done("click \"New Note\" in Notes"),
        "the rest still works"
    );
    assert!(w.log().contains("the window is gone"), "{}", w.log());
    let mut w = with_icons(&[7], &[Pick::Click(4)]);
    w.run();
    assert!(!w.log().contains("why"), "nothing went wrong");
}

#[test]
fn an_empty_box_is_not_an_icon() {
    let mut w = with_icons(&[7, BLANK, 8], &[Pick::Click(5)]);
    assert_eq!(w.run(), done("click \"shape 8: do 8\" in Notes"));
    assert_eq!(w.mind.shown, [7, 8]);
    assert_eq!(w.mind.picked_from[0].items.len(), 6);
}

#[test]
fn does_not_look_at_icons_without_need() {
    let mut w = with_icons(&[7], &[Pick::Click(NEW_NOTE)]);
    w.mind.steps = vec![todo("Press New Note")];
    w.run();
    assert_eq!(
        (w.body.looked, w.mind.picked_from[0].items.len()),
        (0, 4),
        "it has that name"
    );
    let mut w = World::new(&[Pick::Click(NEW_NOTE)]);
    w.run();
    assert_eq!(w.body.looked, 0, "there are none");
}

#[test]
fn needs_no_model_for_the_icons_of_the_system() {
    let mut w = with_icons(&[7, PLUS], &[Pick::Click(5)]);
    assert_eq!(w.run(), done("click \"plus: add\" in Notes"));
    assert_eq!(w.mind.shown, [7], "only the other one");
    assert_eq!(w.approver.asked.len(), 1, "it still asks first");
}

#[test]
fn learns_the_icons_while_you_type() {
    let mut w = with_icons(&[7], &[Pick::Click(4)]);
    w.look_ahead();
    assert_eq!((w.mind.shown.len(), w.mind.calls, w.body.acts.len()), (1, 0, 0));
    assert_eq!(w.mind.ahead, ["All notes", "All notes"]);
    w.run();
    assert_eq!(w.mind.shown.len(), 1);
    assert_eq!(w.mind.ahead_of.last(), w.mind.picked_from.first());
}

#[test]
fn stops_while_it_reads_icons() {
    let mut w = with_icons(&(0..20).collect::<Vec<_>>(), &[Pick::Click(4)]);
    w.mind.stop_at_icon = true;
    assert_eq!(w.run(), Outcome::Stopped);
    assert_eq!((w.mind.shown.len(), w.mind.calls), (1, 0));
    let mut w = with_icons(&(0..20).collect::<Vec<_>>(), &[]);
    w.mind.stop_at_icon = true;
    w.look_ahead();
    assert_eq!((w.mind.shown.len(), w.mind.ahead.len()), (1, 1));
}

#[test]
fn asks_once_more_with_only_the_icons() {
    let mut w = with_icons(&[7, 8], &[Pick::Look, Pick::Click(1)]);
    assert_eq!(w.run(), done("click \"shape 8: do 8\" in Notes"));
    assert_eq!((w.approver.asked.len(), w.body.pictures), (1, 0));
    let list: Vec<_> = w.mind.picked_from[1].items.iter().map(|i| &*i.name).collect();
    assert_eq!(list, ["shape 7: do 7", "shape 8: do 8"]);

    // It has to be surer than usual, because it said no to them before.
    let mut w = with_icons(&[7, 8], &[Pick::Look, Pick::Click(1)]);
    w.mind.sure_of_pick = 0.75;
    w.mind.place = None;
    assert_eq!(w.run(), Outcome::NotFound("Make a note".into()));
    assert_eq!(
        (w.mind.calls, w.body.pictures),
        (2, 1),
        "then it looks at the picture"
    );

    let mut w = World::new(&[Pick::Look]);
    w.run();
    assert_eq!(w.mind.calls, 1, "there are no icons");
}

#[test]
fn an_icon_can_be_found_by_what_it_is_usually_called() {
    let mut w = with_icons(&[7, 8], &[Pick::Look]);
    w.body.commands.on = vec![Item {
        name: "View › Zoom In".into(),
        kind: "menu item".into(),
        ..Item::default()
    }];
    w.mind.usual = "do 8";
    assert_eq!(w.run(), done("click \"shape 8: do 8\" in Notes"));
    assert_eq!(w.mind.words_asked, ["Make a note"]);
    assert_eq!(w.approver.asked.len(), 1, "it is a guess, so it asks first");
    assert_eq!(windows(&w), ["All notes"], "faster than looking in all menus");
    assert_eq!(w.body.pictures, 0);
}

#[test]
fn without_icons_it_does_not_ask_what_a_button_is_called() {
    let mut w = World::new(&[Pick::Look]);
    w.run();
    assert!(w.mind.words_asked.is_empty());
}

#[test]
fn photographs_the_icons_once_for_each_step() {
    let mut w = with_icons(&[7, 8], &[Pick::Look]);
    assert!(matches!(w.run(), Outcome::NotFound(_)));
    assert_eq!(w.body.looked, 1);
}

#[test]
fn a_picture_cannot_choose_an_icon_that_the_list_refused() {
    let mut w = with_icons(&[7], &[Pick::Look]);
    w.mind.place = Some((0.25, 0.75));
    w.mind.sure = 0.95;
    w.body.view.icons[0].frame = rect(140.0, 390.0, 20.0, 20.0);
    assert!(matches!(w.run(), Outcome::NotFound(_)));
    assert_eq!((w.approver.asked.len(), w.body.acts.len()), (0, 0));
}

#[test]
fn a_picture_can_find_an_icon_that_got_no_name() {
    let mut w = with_icons(&[7], &[Pick::Look]);
    w.body.looks.clear();
    // At this place in the close-up is the icon.
    w.mind.place = Some((0.25, 0.75));
    w.mind.sure = 0.4;
    w.body.view.icons[0].frame = rect(140.0, 390.0, 20.0, 20.0);
    w.run();
    assert_eq!(w.body.acts, [click_at(150.0, 400.0, 1)]);
    assert_eq!(w.approver.asked.len(), 1);
}

/// An app with a menu called View, as the thing number 4.
fn with_menu(request: &'static str, picks: &[Pick]) -> World {
    let mut w = World::new(picks);
    w.request = request;
    w.mind.steps = vec![todo(request)];
    let item = |name: &str, kind: &str| Item {
        name: name.into(),
        kind: kind.into(),
        frame: rect(40.0, 0.0, 20.0, 10.0),
        ..Item::default()
    };
    w.body.view.items.push(item("View", "menu"));
    w.body.commands.on = ["View › Zoom In", "View › Zoom Out", "View › Show Tab Bar"]
        .map(|name| item(name, "menu item"))
        .into();
    w
}
const MENU: usize = 4;

#[test]
fn uses_a_command_in_a_menu_instead_of_only_opening_it() {
    let mut w = with_menu("Make it bigger", &[Pick::Click(MENU), Pick::Click(0)]);
    assert_eq!(w.run(), done("click \"View › Zoom In\" in Notes"));
    assert_eq!(windows(&w), ["All notes", "View menu"]);
    // You see the pointer at the menu it comes from.
    assert_eq!(w.body.acts, [click_at(50.0, 5.0, 1)]);
}

#[test]
fn a_command_with_your_words_needs_no_second_question() {
    let mut w = with_menu("Zoom out", &[Pick::Click(MENU)]);
    assert_eq!(w.run(), done("click \"View › Zoom Out\" in Notes"));
    assert_eq!(w.mind.asked.len(), 0);

    // Something on the screen with that name comes first.
    let mut w = with_menu("Send", &[Pick::Click(SEND)]);
    w.body.commands.on[0].name = "View › Send".into();
    w.approver.answer = Answer::No;
    w.run();
    assert_eq!((w.approver.asked.len(), w.body.acts.len()), (1, 0));

    // Reading all menus takes a while, so for long requests the model comes first.
    let mut w = with_menu("Choose show the whole tab bar", &[Pick::Look]);
    w.body.commands.on[2].name = "View › Show the Whole Tab Bar".into();
    assert_eq!(w.run(), done("click \"View › Show the Whole Tab Bar\" in Notes"));
    assert_eq!((w.mind.asked.len(), w.body.pictures), (1, 0));
}

#[test]
fn the_picture_must_be_surer_about_things_the_list_knows() {
    // On "New Note", which the list had refused.
    let known = |sure| {
        let mut w = World::new(&[Pick::Look]);
        w.body.view.items[NEW_NOTE].frame = rect(150.0, 150.0, 100.0, 100.0);
        w.mind.place = Some((0.5, 0.25));
        w.mind.sure = sure;
        w.run()
    };
    assert!(matches!(known(0.5), Outcome::NotFound(_)));
    assert_eq!(known(0.65), done("click \"New Note\" in Notes"));
    // Nobody knows what this is, and it asks before it clicks there.
    let mut w = World::new(&[Pick::Look]);
    w.mind.place = Some((0.5, 0.25));
    w.mind.sure = 0.35;
    assert!(matches!(w.run(), Outcome::Done(_)));
}

#[test]
fn gives_up_soon_if_nothing_reacts() {
    let mut w = World::new(&[Pick::Type(FIELD, "12".into())]);
    w.body.changed = vec![true; 9].into();
    assert!(matches!(w.run(), Outcome::Stuck(_)));
    assert_eq!(w.mind.asked.len(), 2);
}

#[test]
fn waits_for_a_command_that_is_greyed_out() {
    // Apps are a little late with this, for example with Redo right after an undo.
    let mut w = with_menu("Zoom out", &[]);
    w.body.commands.off = vec![w.body.commands.on.remove(1)];
    w.body.late = 4;
    assert_eq!(w.run(), done("click \"View › Zoom Out\" in Notes"));
}

#[test]
fn says_so_if_a_command_stays_greyed_out() {
    let mut w = with_menu("Zoom out", &[Pick::Look]);
    w.body.commands.off = vec![w.body.commands.on.remove(1)];
    assert_eq!(
        w.run(),
        Outcome::Failed("\"View › Zoom Out\" is greyed out.".into())
    );
    assert_eq!(
        (w.body.acts.len(), w.body.pictures, w.mind.asked.len()),
        (0, 0, 1),
        "it only looks at what is on the screen"
    );

    // Its whole name counts, so this one looks further.
    let mut w = with_menu("Zoom", &[Pick::Look]);
    w.body.commands.off = vec![w.body.commands.on.remove(1)];
    w.body.commands.on.clear();
    assert_eq!(w.run(), Outcome::NotFound("Zoom".into()));
    assert_eq!(w.body.pictures, 1);
}

#[test]
fn uses_the_screen_if_a_command_stays_greyed_out() {
    // Browsers have "Edit › Delete", and it says nothing about what is on a page.
    let mut w = with_menu("Zoom out", &[Pick::Click(NEW_NOTE)]);
    w.body.commands.off = vec![w.body.commands.on.remove(1)];
    assert_eq!(w.run(), done("click \"New Note\" in Notes"));
    assert_eq!(w.body.menu_reads, 1);
}

/// Some buttons out of sight, and the menu, which some apps list there as well.
fn below() -> Vec<Item> {
    let thing = |i: usize| Item {
        id: 90 + i,
        name: format!("Imprint {i}"),
        kind: if i == MENU { "menu" } else { "button" }.into(),
        frame: rect(0.0, 3000.0 + 50.0 * i as f64, 100.0, 30.0),
        ..Item::default()
    };
    (0..=MENU).map(thing).collect()
}

#[test]
fn menus_are_the_same_on_every_page() {
    let mut w = with_menu(
        "Make it bigger",
        &[
            Pick::Click(MENU),
            Pick::Look,
            Pick::Look,
            Pick::Click(MENU),
            Pick::Look,
        ],
    );
    w.body.below = below();
    assert_eq!(w.run(), Outcome::NotFound("Make it bigger".into()));
    // Once for that menu, once for all, and once for what is out of sight.
    assert_eq!(windows(&w), ["All notes", "View menu", "menus", "Further down"]);
}

/// Going to the window that is in front already does nothing. It chose that for "answer Ben" in a
/// window called "Mail from Ben".
#[test]
fn this_window_is_not_a_command_to_choose() {
    let this = Item {
        name: "View › All notes".into(),
        kind: "menu item".into(),
        ..Item::default()
    };
    let offered = |picks: &[Pick]| {
        let mut w = with_menu("Make everything bigger", picks);
        w.body.commands.on.insert(0, this.clone());
        w.run();
        let menus = w.mind.picked_from.last().unwrap().clone();
        assert!(menus.window.contains("menu"), "{}", menus.window);
        menus.items.contains(&this)
    };
    assert!(!offered(&[Pick::Look, Pick::Click(0)]), "in all menus");
    assert!(!offered(&[Pick::Click(MENU), Pick::Click(0)]), "in one menu");
}

#[test]
fn looks_in_all_menus_if_nothing_on_the_screen_fits() {
    let mut w = with_menu("Make everything bigger", &[Pick::Look, Pick::Click(0)]);
    w.body.below = below();
    assert_eq!(w.run(), done("click \"View › Zoom In\" in Notes"));
    assert_eq!(windows(&w), ["All notes", "menus"]);
    assert_eq!(w.body.pictures, 0);
    // Reading all menus takes an app over 100 ms: once before the list, and once after it.
    assert_eq!(w.body.menu_reads, 2);

    // Not there either, so on it goes: further down, and then the picture.
    let mut w = with_menu("Make everything bigger", &[Pick::Look]);
    w.body.below = below();
    assert!(matches!(w.run(), Outcome::NotFound(_)));
    assert_eq!(windows(&w), ["All notes", "menus", "Further down"]);
    assert_eq!(w.body.pictures, 1);

    // An app without menus.
    let mut w = with_menu("Make everything bigger", &[Pick::Look]);
    w.body.commands.on.clear();
    w.run();
    assert_eq!(windows(&w), ["All notes"]);
}

#[test]
fn reads_the_screen_and_the_menus_before_you_ask() {
    let mut w = with_menu("Make everything bigger", &[Pick::Look, Pick::Click(0)]);
    w.look_ahead();
    assert_eq!(w.mind.ahead, ["All notes", "menus"]);
    assert!(w.body.acts.is_empty() && w.mind.calls == 0);
    // What it asks later begins with exactly what it has read.
    w.run();
    assert_eq!(w.mind.ahead_of, w.mind.picked_from);

    let mut w = World::new(&[]);
    w.look_ahead();
    assert_eq!(w.mind.ahead, ["All notes"], "an app without menus");
}

#[test]
fn leaves_services_and_such_out_of_that() {
    let mut w = with_menu("Make everything bigger", &[Pick::Look]);
    let names = [
        "Apple › Sleep",
        "Apple › Recent Items › Budget",
        "Notes › Services › Look Up",
        "File › Share › Mail",
    ];
    w.body.commands.on = names
        .map(|name| Item {
            name: name.into(),
            ..w.body.commands.on[0].clone()
        })
        .into();
    // The first two menus of an app are the Apple menu and its own.
    let menu = w.body.view.items.pop().unwrap();
    for name in ["Apple", "Notes", "File"] {
        w.body.view.items.push(Item {
            name: name.into(),
            ..menu.clone()
        });
    }
    w.run();
    assert_eq!(w.mind.saw.last(), Some(&2));
}

#[test]
fn leaves_submenus_out_if_there_are_too_many_commands() {
    let mut w = with_menu("Make everything bigger", &[Pick::Look]);
    let command = w.body.commands.on[0].clone();
    let deep = |i| Item {
        name: format!("Menu {} › More › {} {i}", i % 20, "a".repeat(30)),
        ..command.clone()
    };
    w.body.commands.on.extend((0..400).map(deep));
    w.run();
    assert_eq!(w.mind.saw.last(), Some(&3));
}

#[test]
fn leaves_long_menus_out_of_that() {
    // Those are lists of pages you visited and so on. They would take a long time to read.
    let mut w = with_menu("Make everything bigger", &[Pick::Look]);
    let page = |i| Item {
        name: format!("History › Page {i}"),
        ..w.body.commands.on[0].clone()
    };
    let pages: Vec<Item> = (0..=LONG_MENU).map(page).collect();
    w.body.commands.on.splice(1..1, pages);
    w.run();
    assert_eq!(w.mind.saw.last(), Some(&3));
}

/// A list of tasks, with a field for a new one.
fn with_add(request: &'static str, button: &str) -> World {
    let mut w = World::new(&[Pick::Type(FIELD, "book the train".into())]);
    w.request = request;
    w.mind.steps = vec![todo(request)];
    w.body.view.items.push(Item {
        id: 4,
        name: button.into(),
        kind: "button".into(),
        frame: rect(0.0, 400.0, 100.0, 30.0),
        ..Item::default()
    });
    w
}

#[test]
fn adding_something_ends_with_the_add_button() {
    let mut w = with_add("Add a task to book the train", "Add");
    assert_eq!(
        w.run(),
        done("type \"book the train\" in Notes, then click \"Add\" in Notes")
    );
    assert_eq!(w.body.acts.last(), Some(&click_at(50.0, 415.0, 1)));
    // Not if you only asked for the text, or if the button does something else.
    for (request, button) in [
        ("Write book the train", "Add"),
        ("Add a task to book the train", "Clear"),
    ] {
        let mut w = with_add(request, button);
        assert_eq!(w.run(), done("type \"book the train\" in Notes"));
    }
    // What is hard to undo asks first, as always.
    let mut w = with_add("Send book the train", "Send");
    w.approver.answer = Answer::No;
    assert_eq!(w.run(), Outcome::Declined("click \"Send\" in Notes".into()));
}

/// An app with a list for the language, as the thing number 4. It is in English now.
fn with_list(request: &'static str, picks: &[Pick]) -> World {
    let mut w = World::new(picks);
    w.request = request;
    w.mind.steps = vec![todo(request)];
    w.body.view.items.push(Item {
        id: LIST,
        name: "Language: English".into(),
        kind: "popup".into(),
        frame: rect(0.0, 400.0, 100.0, 30.0),
        ..Item::default()
    });
    w.body.list = vec!["English", "French", "German"];
    w
}
const LIST: usize = 4;
/// Opens the list, and chooses the third thing in it.
const OPEN: Action = Action::Click {
    at: Point { x: 50.0, y: 415.0 },
    button: Button::Left,
    count: 1,
};
const GERMAN: Action = Action::Click {
    at: Point { x: 540.0, y: 50.0 },
    button: Button::Left,
    count: 1,
};

#[test]
fn chooses_in_a_list_instead_of_only_opening_it() {
    let mut w = with_list(
        "Set the language to Deutsch",
        &[Pick::Click(LIST), Pick::Click(2)],
    );
    assert_eq!(w.run(), done("choose \"German\" in \"Language\""));
    assert_eq!(w.body.acts, [OPEN, GERMAN]);
    // The second question has only the choices, under the name of the list.
    assert_eq!(windows(&w), ["All notes", "Language"]);
    assert_eq!(w.mind.saw, [5, 3]);
    assert_eq!((w.body.pictures, w.approver.asked.len()), (0, 0));
}

/// Something to choose or to type in the thing at this place.
fn detail(w: &World, i: usize, text: &str) -> Detail {
    Detail {
        item: w.body.view.items[i].clone(),
        text: (!text.is_empty()).then(|| text.into()),
    }
}
const TITLE: usize = 3;
/// "Trip" is for the title, and "Deutsch" for the list, which has no such word.
fn with_details() -> World {
    let mut w = with_list("Set the title to Trip in German", &[Pick::Click(2)]);
    let details = vec![detail(&w, TITLE, "Trip"), detail(&w, LIST, "Deutsch")];
    w.mind.forms.push_back(Form {
        details,
        left: vec![],
    });
    w
}

#[test]
fn fills_in_several_details_after_one_question() {
    let mut w = with_details();
    let both = "type \"Trip\" in Notes, then choose \"German\" in \"Language\"";
    assert_eq!(w.run(), done(both));
    assert_eq!(
        w.body.acts,
        [
            click_at(50.0, 315.0, 1),
            Action::Type("Trip".into()),
            OPEN,
            GERMAN
        ]
    );
    assert_eq!(w.mind.filled, [("Set the title to Trip in German".into(), 5)]);
    // The list only hears what is for it.
    assert_eq!(w.mind.asked, [("Deutsch".into(), "Language".into())]);
}

#[test]
fn takes_what_a_field_offers_for_the_words_it_typed() {
    let typed = |offers: &[&'static str], text: &str| {
        let mut w = World::new(&[Pick::Type(TITLE, text.into())]);
        w.body.offers = offers.to_vec();
        let outcome = w.run();
        (outcome, w.body.acts.len())
    };
    let trip = "type \"Rome\" in Notes";
    let took = |name: &str| done(&format!("{trip}, then choose \"{name}\" in \"Title\""));
    assert_eq!(typed(&["Romeo", "Rome"], "Rome"), (took("Rome"), 3));
    // The first one that begins with it, because the page puts the likely ones first.
    assert_eq!(
        typed(&["All in Rome", "Rome, Italy", "Rome, USA"], "Rome"),
        (took("Rome, Italy"), 3)
    );
    // Nothing fits, so the words stay as they are.
    assert_eq!(typed(&["Oslo"], "Rome"), (done(trip), 2));
    assert_eq!(typed(&[], "Rome"), (done(trip), 2));
    // This would need a yes, and nobody asked for it.
    assert_eq!(typed(&["Delete Rome", "Rome – delete"], "Rome").1, 2);
}

/// Notes about these, one below the other. Each has a button "Pin" and one "Delete".
fn with_rows(request: &'static str, picks: &[Pick]) -> World {
    let mut w = World::new(picks);
    w.request = request;
    w.mind.steps = vec![Step::Do(request.into())];
    for title in ["Garden", "Books to read", "Gift ideas"] {
        for (kind, name) in [("heading", title), ("button", "Pin"), ("button", "Delete")] {
            let i = w.body.view.items.len();
            w.body.view.items.push(Item {
                id: i,
                name: name.into(),
                kind: kind.into(),
                frame: rect(0.0, 100.0 * i as f64, 100.0, 30.0),
                ..Item::default()
            });
        }
    }
    w
}

#[test]
fn a_button_in_the_row_you_named_needs_no_question() {
    let mut w = with_rows("Pin the one about books", &[Pick::Look]);
    assert_eq!(w.run(), done("click \"Pin\" in Notes"));
    assert_eq!(w.body.acts, [click_at(50.0, 815.0, 1)]);
    assert_eq!(w.mind.calls, 0);
    assert_eq!(w.body.menu_reads, 0, "it is no command in a menu");
}

#[test]
fn only_the_row_you_named_is_asked_about() {
    let mut w = with_rows("keep the garden at the top", &[Pick::Click(1)]);
    assert_eq!(w.run(), done("click \"Pin\" in Notes"));
    assert_eq!(w.body.acts, [click_at(50.0, 515.0, 1)]);
    assert_eq!(w.mind.saw, [3]);
    // The title only tells which row it is. If it is all that fits, the rest of the screen counts, too.
    let mut w = with_rows("show me the gift ideas", &[Pick::Click(0), Pick::Click(NEW_NOTE)]);
    assert_eq!(w.run(), done("click \"New Note\" in Notes"));
    assert_eq!(w.mind.saw, [3, 13]);
}

#[test]
fn what_is_dangerous_in_a_row_needs_a_yes() {
    let mut w = with_rows("Delete the gift ideas", &[Pick::Look]);
    w.approver.answer = Answer::No;
    assert_eq!(w.run(), Outcome::Declined("click \"Delete\" in Notes".into()));
    assert!(w.body.acts.is_empty());
}

#[test]
fn a_request_about_more_than_one_row_is_for_the_whole_screen() {
    let mut w = with_rows("Garden party on May 5 at 7 for Ben", &[Pick::Click(NEW_NOTE)]);
    w.run();
    assert_eq!(w.mind.saw[0], 13);
}

#[test]
fn what_was_added_to_a_row_does_not_open_the_whole_list() {
    // "Garden" only told which row it is, so nothing is left to do.
    let mut w = with_rows("Pin Garden and nothing else", &[Pick::Look]);
    w.body.next = [(0, "Pinned")].into();
    assert_eq!(w.run(), done("click \"Pin\" in Notes"));
    assert!(w.mind.filled.is_empty());
}

#[test]
fn after_a_change_it_stays_in_the_same_row() {
    let mut w = with_rows("a title for work, and then pin it for me", &[Pick::Look]);
    w.body.view.items[0].kind = "checkbox".into();
    let (first, third) = (w.body.view.items[5].clone(), w.body.view.items[11].clone());
    let detail = |item: Item| Detail { item, text: None };
    w.mind.forms = [Form {
        details: vec![detail(w.body.view.items[3].clone()), detail(third.clone())],
        left: vec![],
    }]
    .into();
    // The first click draws all rows again, a little lower. So the button is not where it was.
    w.body.changed = [false, true].into();
    for item in &mut w.body.view.items[4..] {
        item.frame.y += 10.0;
    }
    w.run();
    let last = w.body.acts.last().cloned();
    assert_eq!(last, Some(click_at(50.0, third.frame.y + 25.0, 1)));
    assert_ne!(first.frame, third.frame);
}

#[test]
fn a_slider_is_set_and_not_clicked() {
    let mut w = World::new(&[Pick::Type(4, "200".into())]);
    w.body.view.items.push(Item {
        id: 4,
        name: "Price: 350".into(),
        kind: "field".into(),
        frame: rect(0.0, 400.0, 100.0, 30.0),
        dial: true,
        ..Item::default()
    });
    assert_eq!(w.run(), done("set \"Price\" to 200 in Notes"));
    let at = Point { x: 50.0, y: 415.0 };
    assert_eq!(
        w.body.acts,
        [Action::Set {
            at,
            value: "200".into()
        }]
    );
}

#[test]
fn a_counter_for_people_is_set_too() {
    let mut w = World::new(&[]);
    w.request = "Make it for three";
    w.mind.steps = vec![Step::Do(w.request.into())];
    w.body.view.items.push(Item {
        id: 4,
        name: "Adults: 1".into(),
        kind: "field".into(),
        frame: rect(0.0, 400.0, 100.0, 30.0),
        dial: true,
        ..Item::default()
    });
    assert_eq!(w.run(), done("set \"Adults\" to 3 in Notes"));
}

/// Two products in a basket, each with its own counter.
fn with_basket(request: &'static str) -> World {
    let mut w = World::new(&[]);
    w.request = request;
    w.mind.steps = vec![Step::Do("Type it into the search field".into())];
    w.body.view.items.clear();
    for (i, name) in ["Green tea", "Forest honey"].into_iter().enumerate() {
        let y = 100.0 + 90.0 * i as f64;
        let things = [
            ("heading", name, 0.0),
            ("button", "Remove", 100.0),
            ("field", "quantity: 1", 200.0),
        ];
        for (kind, name, x) in things {
            w.body.view.items.push(Item {
                id: w.body.view.items.len(),
                name: name.into(),
                kind: kind.into(),
                frame: rect(x, y, 80.0, 30.0),
                dial: kind == "field",
                ..Item::default()
            });
        }
    }
    w
}

#[test]
fn amounts_need_no_model_at_all() {
    let set = |y: f64, value: &str| Action::Set {
        at: Point { x: 240.0, y },
        value: value.into(),
    };
    let mut w = with_basket("three of the green tea");
    assert_eq!(w.run(), done("set \"quantity\" to 3 in Notes"));
    assert_eq!(w.body.acts, [set(115.0, "3")]);
    let mut w = with_basket("two green tea and one more honey");
    assert!(matches!(w.run(), Outcome::Done(_)));
    assert_eq!(w.body.acts, [set(115.0, "2"), set(205.0, "2")]);
    assert_eq!(w.mind.saw, [0; 0], "it asked");
}

#[test]
fn a_button_for_a_day_opens_a_calendar() {
    let with = |name: &str, request: &'static str| {
        let mut w = with_calendar(request, &["January 2027"]);
        let button = w.body.view.items.last_mut().unwrap();
        button.kind = "button".into();
        button.name = name.into();
        w
    };
    let mut w = with("Pick a delivery day", "Deliver it on January 15");
    assert_eq!(
        w.run(),
        done("choose \"January 15, 2027\" in \"Pick a delivery day\"")
    );
    // It may show the day that is chosen now.
    let mut w = with("January 3, 2027", "Deliver it on January 15");
    assert_eq!(
        w.run(),
        done("choose \"January 15, 2027\" in \"January 3, 2027\"")
    );
    assert_eq!(w.mind.saw, [0; 0], "only one thing can be for a day");
    // The rest of it is for something else.
    let mut w = with("Pick a delivery day", "Bring it on January 15 with the grid");
    w.mind.forms.push_back(Form {
        details: vec![Detail {
            item: w.body.view.items[0].clone(),
            text: None,
        }],
        left: vec![],
    });
    let first = w.body.view.items[0].name.clone();
    let both =
        format!("choose \"January 15, 2027\" in \"Pick a delivery day\", then click \"{first}\" in Notes");
    assert_eq!(w.run(), Outcome::Done(both));
    // Without a day it is a button like any other.
    let mut w = with("Pick a delivery day", "Pick a day for me");
    assert_eq!(w.run(), done("click \"Pick a delivery day\" in Notes"));
}

/// A field that opens this calendar, one month after the other.
fn with_calendar(request: &'static str, months: &[&'static str]) -> World {
    let mut w = World::new(&[Pick::Click(4)]);
    w.request = request;
    w.mind.steps = vec![Step::Do(request.into())];
    w.body.view.items.push(Item {
        id: 4,
        name: "Check in, empty".into(),
        kind: "popup".into(),
        frame: rect(0.0, 400.0, 100.0, 30.0),
        ..Item::default()
    });
    w.body.months = months.to_vec();
    w
}

#[test]
fn finds_a_day_in_a_calendar() {
    let mut w = with_calendar("Check in on January 15", &["December 2026", "January 2027"]);
    assert_eq!(w.run(), done("choose \"January 15, 2027\" in \"Check in\""));
    // It opens the calendar, turns the page and takes the day.
    let day = click_at(1000.0 + 5.0, 17.0 * 20.0 + 5.0, 1);
    assert_eq!(
        w.body.acts,
        [click_at(50.0, 415.0, 1), click_at(1005.0, 45.0, 1), day]
    );
    assert_eq!(w.mind.calls, 1);
    // In May it gets there after five pages.
    let months = [
        "December 2026",
        "January 2027",
        "February 2027",
        "March 2027",
        "April 2027",
        "May 2027",
    ];
    let mut w = with_calendar("Check in on May 2", &months);
    assert_eq!(w.run(), done("choose \"May 2, 2027\" in \"Check in\""));
    assert_eq!(w.body.acts.len(), 7);
}

#[test]
fn a_calendar_that_does_not_turn_is_closed_again() {
    let mut w = with_calendar("Check in on May 15", &["January 2027"]);
    w.mind.nowhere = true;
    assert!(matches!(w.run(), Outcome::Failed(_) | Outcome::Stuck(_)));
    assert!(!w.body.open);
    assert_eq!(w.body.acts.len(), 2, "it tried once");
}

#[test]
fn stops_in_a_calendar() {
    let mut w = with_calendar("Check in on May 2", &["December 2026", "January 2027"]);
    w.body.stop_after_act = true;
    assert_eq!(w.run(), Outcome::Stopped);
    assert_eq!(w.body.acts.len(), 1);
}

/// A form with these fields. What they show while they are empty comes last.
fn with_fields(request: &'static str, fields: &[(&str, &str, &str)]) -> World {
    let mut w = World::new(&[]);
    w.request = request;
    w.mind.steps = vec![Step::Do(request.into())];
    let field = |(i, (kind, name, hint)): (usize, &(&str, &str, &str))| Item {
        id: i,
        name: (*name).into(),
        kind: (*kind).into(),
        hint: (*hint).into(),
        parts: *hint == "YYYY-MM-DD",
        frame: rect(0.0, 100.0 * i as f64, 100.0, 30.0),
        ..Item::default()
    };
    w.body.view.items = fields.iter().enumerate().map(field).collect();
    w
}
const EVENT: [(&str, &str, &str); 4] = [
    ("field", "Title, empty", ""),
    ("field", "Date, empty", "MM/DD/YYYY"),
    ("field", "Starts, empty", "HH:MM"),
    ("field", "Ends, empty", "HH:MM"),
];
fn typed(w: &World) -> Vec<String> {
    let text = |action: &Action| match action {
        Action::Type(text) => Some(text.clone()),
        Action::Set { value, .. } => Some(format!("set {value}")),
        _ => None,
    };
    w.body.acts.iter().filter_map(text).collect()
}

#[test]
fn days_and_times_need_no_model() {
    let dates = [
        ("field", "Pick-up date, empty", "YYYY-MM-DD"),
        ("field", "Return date, empty", "YYYY-MM-DD"),
    ];
    let mut w = with_fields("from January 8 to January 12", &dates);
    let both = "set \"Pick-up date\" to 2027-01-08 in Notes, then set \"Return date\" to 2027-01-12 in Notes";
    assert_eq!(w.run(), done(both));
    assert_eq!(typed(&w), ["set 2027-01-08", "set 2027-01-12"]);
    assert_eq!((w.mind.calls, w.mind.filled.len()), (0, 0));
    let mut w = with_fields("on January 14 from 9 to 10:30", &EVENT);
    assert!(matches!(w.run(), Outcome::Done(_)));
    assert_eq!(typed(&w), ["01/14/2027", "09:00", "10:30"]);
    assert_eq!((w.mind.calls, w.mind.filled.len()), (0, 0));
}

#[test]
fn only_the_rest_is_for_the_model() {
    let title = |w: &World, text: &str| Detail {
        item: w.body.view.items[0].clone(),
        text: Some(text.into()),
    };
    let named = [&[("field", "Name, empty", "")], &EVENT[1..]].concat();
    let mut w = with_fields("Dentist on January 14 at noon", &named);
    let form = Form {
        details: vec![title(&w, "Dentist")],
        left: vec![],
    };
    w.mind.forms.push_back(form.clone());
    assert!(matches!(w.run(), Outcome::Done(_)));
    assert_eq!(typed(&w), ["Dentist", "01/14/2027", "12:00"]);
    assert_eq!(w.mind.filled, [("Dentist".to_owned(), 1)]);
    // For a title it is not needed.
    let mut w = with_fields("Dentist on January 14 at noon", &EVENT);
    assert!(matches!(w.run(), Outcome::Done(_)));
    assert_eq!(typed(&w), ["Dentist", "01/14/2027", "12:00"]);
    assert_eq!(w.mind.filled, []);
    // What there is no place for is told, and the rest is done. "Can I" is nothing.
    let mut w = with_fields("Dentist on January 14 for two", &named);
    w.mind.forms.push_back(Form {
        left: vec!["can I".into(), "for two".into()],
        ..form.clone()
    });
    let Outcome::Stuck(why) = w.run() else {
        panic!("it is not done")
    };
    assert!(
        why.starts_with("I found no place for \"for two\". The rest is done: "),
        "{why}"
    );
    // A button is for when all the others are done.
    let with_button = [EVENT.as_slice(), &[("button", "Save", "")]].concat();
    let mut w = with_fields("save it for January 14", &with_button);
    w.mind.forms.push_back(Form {
        details: vec![Detail {
            item: w.body.view.items[4].clone(),
            text: None,
        }],
        left: vec![],
    });
    assert!(matches!(w.run(), Outcome::Done(_)));
    assert_eq!(w.body.acts.last(), Some(&click_at(50.0, 415.0, 1)));
    assert_eq!(typed(&w), ["01/14/2027"]);
    // If the model finds no place for any of the rest, it was about something else.
    let mut w = with_fields("Answer the letter of January 14", &named);
    w.mind.picks = [Ok(Pick::Click(0))].into();
    w.mind.forms.push_back(Form {
        details: vec![],
        left: vec!["the letter".into()],
    });
    w.run();
    assert_eq!(typed(&w), [""; 0]);
    // Text is text, whatever is in it.
    let mut w = with_fields("Write \"See you on January 14\" into the title", &EVENT);
    w.mind.picks = [Ok(Pick::Type(0, "See you on January 14".into()))].into();
    w.run();
    assert_eq!(typed(&w), ["See you on January 14"]);
}

#[test]
fn what_the_model_wants_to_type_becomes_a_day() {
    let two = [
        ("field", "Birthday, empty", "MM/DD/YYYY"),
        ("field", "Wedding, empty", "MM/DD/YYYY"),
    ];
    let mut w = with_fields("We marry on February 2", &two);
    w.mind.picks = [Ok(Pick::Type(1, "February 2".into()))].into();
    assert_eq!(w.run(), done("type \"02/02/2027\" in Notes"));
    // Nothing else fits into the browser's own fields.
    let own = [
        ("field", "Birthday, empty", "YYYY-MM-DD"),
        ("field", "Wedding, empty", "YYYY-MM-DD"),
    ];
    let mut w = with_fields("We marry on February 2", &own);
    w.mind.picks = [Ok(Pick::Type(1, "soon".into())), Ok(Pick::Look)].into();
    w.mind.nowhere = true;
    assert!(matches!(w.run(), Outcome::NotFound(_)));
    assert_eq!(typed(&w), [""; 0]);
}

/// The calendar is always open, and this button is on the page as well.
fn with_open_calendar(request: &'static str, months: &[&'static str]) -> World {
    let mut w = with_fields(request, &[("button", "Send", "")]);
    w.body.months = months.to_vec();
    w.body.on_page = true;
    w
}

#[test]
fn turns_the_calendar_that_is_on_the_page() {
    let mut w = with_open_calendar("January 14 at 10", &["December 2026", "January 2027"]);
    // The times only come once a day is chosen.
    w.body.next = [(0, "All notes"), (2, "Times")].into();
    w.body.brings = vec![Item {
        id: 500,
        name: "10:00 AM".into(),
        kind: "button".into(),
        frame: rect(700.0, 0.0, 80.0, 30.0),
        ..Item::default()
    }];
    w.body.brings_in = Some("Times");
    assert_eq!(
        w.run(),
        done("choose \"January 14, 2027\", then click \"10:00 AM\" in Notes")
    );
    let day = click_at(1005.0, 16.0 * 20.0 + 5.0, 1);
    assert_eq!(
        w.body.acts,
        [click_at(1005.0, 45.0, 1), day, click_at(740.0, 15.0, 1)]
    );
    assert_eq!((w.mind.calls, w.mind.filled.len()), (0, 0));
    // No time comes.
    let mut w = with_open_calendar("January 14 at 10", &["January 2027"]);
    let why = "I found no place for \"10\". The rest is done: choose \"January 14, 2027\".";
    assert_eq!(w.run(), Outcome::Stuck(why.into()));
    // That day never comes.
    let mut w = with_open_calendar("March 14", &["December 2026", "January 2027"]);
    assert_eq!(
        w.run(),
        Outcome::Stuck("I found no place for \"March 14\".".into())
    );
    assert_eq!(w.body.acts.len(), 2, "it tried once more");
}

#[test]
fn what_loads_again_after_the_day_is_waited_for() {
    let mut w = with_fields(
        "family swim tomorrow",
        &[("checkbox", "Today, on", ""), ("checkbox", "Wed 23, off", "")],
    );
    let session = Item {
        id: 500,
        name: "12:30 Family swim".into(),
        kind: "button".into(),
        frame: rect(700.0, 0.0, 80.0, 30.0),
        ..Item::default()
    };
    w.mind.forms.push_back(Form {
        details: vec![Detail {
            item: session.clone(),
            text: None,
        }],
        left: vec![],
    });
    w.body.next = [(16, "Times")].into();
    w.body.brings = vec![session];
    assert_eq!(
        w.run(),
        done("click \"Wed 23, off\" in Notes, then click \"12:30 Family swim\" in Notes")
    );
}

#[test]
fn what_comes_with_the_day_can_have_the_name_you_said() {
    let start = |request| {
        let mut w = with_open_calendar(request, &["January 2027"]);
        w.body.next = [(2, "Times")].into();
        let session = |(i, name): (usize, &str)| Item {
            id: 500 + i,
            name: name.into(),
            kind: "button".into(),
            frame: rect(700.0, 40.0 * i as f64, 80.0, 30.0),
            ..Item::default()
        };
        let sessions = ["10:00 Lanes", "10:00 Aqua fit"].into_iter().enumerate();
        w.body.brings = sessions.map(session).collect();
        w.mind.forms.push_back(Form::default());
        w
    };
    let mut w = start("aqua fit on January 14 at 10");
    assert_eq!(
        w.run(),
        done("choose \"January 14, 2027\", then click \"10:00 Aqua fit\" in Notes")
    );
    // "Cancel" is never only about what is free on that day.
    let mut w = start("cancel aqua fit on January 14 at 10");
    w.mind.picks = [Ok(Pick::Look)].into();
    w.mind.nowhere = true;
    w.run();
    assert_eq!(w.body.acts, []);
}

#[test]
fn stops_in_the_calendar_on_the_page() {
    let mut w = with_open_calendar("January 14 at 10", &["December 2026", "January 2027"]);
    w.body.stop_after_act = true;
    assert_eq!(w.run(), Outcome::Stopped);
    assert_eq!(w.body.acts.len(), 1);
}

#[test]
fn shows_you_the_month_you_ask_for() {
    let months = ["December 2026", "January 2027", "February 2027"];
    let mut w = with_open_calendar("show me February", &months);
    assert_eq!(w.run(), done("show February 2027"));
    assert_eq!((w.body.acts.len(), w.mind.calls), (2, 0), "and it chooses no day");
    let mut w = with_open_calendar("show me December", &months);
    assert_eq!(w.run(), done("show December 2026"));
    assert!(w.body.acts.is_empty());
}

#[test]
fn a_day_that_is_chosen_already_stays() {
    let tabs = [
        ("tab", "Today, on", ""),
        ("tab", "Wed 23, off", ""),
        ("button", "20:15", ""),
    ];
    let mut w = with_fields("tonight at 20:15", &tabs);
    assert_eq!(w.run(), done("click \"20:15\" in Notes"));
    let mut w = with_fields("show me what is on today", &tabs);
    assert_eq!(w.run(), done("leave \"Today\" as it is"));
    assert!(w.body.acts.is_empty());
}

#[test]
fn a_question_about_another_day_is_answered_there() {
    let tabs = [("tab", "Today, on", ""), ("tab", "Wed 23, off", "")];
    for (question, answer, clicks) in [
        ("What is on today?", "Heidi.", 0),
        ("What is on tomorrow?", "Alien.", 1),
    ] {
        let mut w = with_fields(question, &tabs);
        w.body.next = VecDeque::from([(1, "Films on Wednesday")]);
        w.mind.knows_from = vec![("Films on Wednesday", "Alien."), ("This is", "Heidi.")];
        assert_eq!(w.run(), Outcome::Answer(answer.into()));
        assert_eq!(w.body.acts.len(), clicks, "{question}");
    }
}

#[test]
fn chooses_a_time_in_a_list() {
    let list = [("popup", "Time: 9 am to 12 pm", ""), ("button", "Send", "")];
    let mut w = with_fields("after 5 pm", &list);
    w.body.list = vec!["9 am to 12 pm", "12 pm to 5 pm", "5 pm to 9 pm"];
    assert_eq!(w.run(), done("choose \"5 pm to 9 pm\" in \"Time\""));
    assert_eq!(w.mind.calls, 0);
}

#[test]
fn amounts_beside_a_day_need_no_model() {
    let page = [("field", "Date, empty", "YYYY-MM-DD"), ("field", "Adults: 1", "")];
    let mut w = with_fields("three adults on January 9", &page);
    w.body.view.items[1].dial = true;
    assert!(matches!(w.run(), Outcome::Done(_)));
    assert_eq!(typed(&w), ["set 3", "set 2027-01-09"]);
    assert_eq!((w.mind.calls, w.mind.filled.len()), (0, 0));
}

#[test]
fn clicks_no_other_day_than_yours() {
    // Two fields could be for the day, so the model is asked.
    let mut w = with_open_calendar("on January 14", &["January 2027"]);
    for name in ["Birthday, empty", "Wedding, empty"] {
        w.body.view.items.push(Item {
            name: name.into(),
            hint: "MM/DD/YYYY".into(),
            kind: "field".into(),
            ..Item::default()
        });
    }
    assert_eq!(
        w.run(),
        done("choose \"January 14, 2027\""),
        "the calendar is for all"
    );
    let mut w = with_open_calendar("on January 14 or January 15", &["January 2027"]);
    w.body.view.items.clear();
    w.mind.picks = [Ok(Pick::Click(2 + 13)), Ok(Pick::Look)].into();
    w.mind.nowhere = true;
    w.run();
    assert_ne!(w.body.acts.first(), Some(&click_at(1005.0, 15.0 * 20.0 + 5.0, 1)));
}

/// The page has the lists "Language" and "Size".
fn with_two_lists(request: &'static str, picks: &[Pick]) -> World {
    let mut w = with_list(request, picks);
    w.body.view.items.push(Item {
        id: 5,
        name: "Size: Small".into(),
        kind: "popup".into(),
        frame: rect(0.0, 500.0, 100.0, 30.0),
        ..Item::default()
    });
    w.body.lists = [(5, vec!["Small", "Large", "Very large"])].into();
    w
}

#[test]
fn looks_into_closed_lists_before_it_gives_up() {
    let mut w = with_two_lists("Make it large", &[Pick::Look]);
    w.mind.nowhere = true;
    assert_eq!(w.run(), done("choose \"Large\" in \"Size\""));
    // It opened both lists, but only asked once, before that.
    assert_eq!((w.body.acts.len(), w.mind.asked.len()), (3, 1));
    assert!(!w.body.open);
    assert_eq!(w.body.pictures, 0);
}

#[test]
fn a_list_that_stays_closed_gets_a_key() {
    let mut w = with_list("Set the language to German", &[Pick::Click(LIST)]);
    w.body.for_keys = take(&mut w.body.list);
    assert_eq!(w.run(), done("choose \"German\" in \"Language\""));
    assert_eq!(w.body.acts, [OPEN, GERMAN]);
    // If that does not open it either, the others may have it.
    let mut w = with_two_lists("Make it large", &[Pick::Look]);
    w.mind.nowhere = true;
    w.body.list.clear();
    assert_eq!(w.run(), done("choose \"Large\" in \"Size\""));
}

#[test]
fn looks_into_the_list_you_named_first() {
    let mut w = with_two_lists("I need a large size", &[Pick::Look]);
    w.mind.nowhere = true;
    w.run();
    let size = middle(&w.body.view.items[5]);
    assert!(matches!(w.body.acts[0], Action::Click { at, .. } if at == size));
}

#[test]
fn if_it_is_not_in_the_first_list_it_looks_in_the_others() {
    // The model took the wrong list, and there it finds nothing.
    let mut w = with_two_lists(
        "As big as it gets",
        &[Pick::Click(LIST), Pick::Look, Pick::Click(2)],
    );
    assert_eq!(w.run(), done("choose \"Very large\" in \"Size\""));
    assert_eq!(w.mind.saw, [6, 3, 3], "not once more what is in the first");
    let mut w = with_two_lists("Fly away", &[Pick::Click(LIST), Pick::Look, Pick::Look]);
    let nothing = "There is nothing like that in \"Language\".";
    assert_eq!(w.run(), Outcome::Failed(nothing.into()));
}

#[test]
fn chooses_in_what_a_button_opens() {
    let with_button = |request: &'static str, picks: &[Pick]| {
        let mut w = with_list(request, picks);
        w.body.view.items[LIST].kind = "button".into();
        w.body.view.items[LIST].name = "Sort reviews".into();
        w.body.list = vec!["Best first", "Worst first"];
        w.body.opens = true;
        w
    };
    let mut w = with_button(
        "Sort the reviews by the worst",
        &[Pick::Click(LIST), Pick::Click(1)],
    );
    assert_eq!(w.run(), done("choose \"Worst first\" in \"Sort reviews\""));
    // What opened stays open if nothing in it fits, because it may be more than a list.
    let mut w = with_button("Sort the reviews for me", &[Pick::Click(LIST), Pick::Look]);
    assert_eq!(w.run(), done("click \"Sort reviews\" in Notes"));
    assert!(w.body.open);
    // You only asked for the button.
    let mut w = with_button("Sort reviews", &[Pick::Click(LIST)]);
    assert_eq!(w.run(), done("click \"Sort reviews\" in Notes"));
    // Most buttons open nothing.
    let mut w = with_button("Sort the reviews by the worst", &[Pick::Click(LIST)]);
    w.body.opens = false;
    assert_eq!(w.run(), done("click \"Sort reviews\" in Notes"));
}

#[test]
fn asks_once_about_the_choices_of_all_closed_lists() {
    let mut w = with_two_lists("As big as it gets", &[Pick::Look, Pick::Click(5)]);
    w.mind.nowhere = true;
    assert_eq!(w.run(), done("choose \"Very large\" in \"Size\""));
    assert_eq!(w.mind.saw, [6, 6], "what is on the screen, then the choices");
    // Nothing fits, so it chooses nothing.
    let mut w = with_two_lists("Fly away", &[Pick::Look, Pick::Look]);
    w.mind.nowhere = true;
    assert!(matches!(w.run(), Outcome::NotFound(_)));
    assert_eq!((w.body.acts.len(), w.body.open), (2, false));
}

#[test]
fn opens_only_lists_that_show_what_is_chosen() {
    let mut w = with_two_lists("Fly away", &[Pick::Look]);
    w.mind.nowhere = true;
    w.body.view.items[LIST].name = "More".into();
    w.body.view.items[5].around = true;
    assert!(matches!(w.run(), Outcome::NotFound(_)));
    assert!(w.body.acts.is_empty());
    // And none that would need a yes.
    let mut w = with_two_lists("Fly away", &[Pick::Look]);
    w.mind.nowhere = true;
    w.policy = Mutex::new(Policy::new(Mode::Ask));
    assert!(matches!(w.run(), Outcome::NotFound(_)));
    assert!(w.body.acts.is_empty() && w.approver.asked.is_empty());
}

#[test]
fn looks_into_closed_lists_before_it_types_something_you_did_not_ask_to_type() {
    let run = |request: &'static str, sure: f64| {
        let mut w = with_two_lists(request, &[Pick::Type(TITLE, "large".into())]);
        w.mind.sure_of_pick = sure;
        w.run()
    };
    let typed = done("type \"large\" in Notes");
    assert_eq!(run("Make it large", 0.6), done("choose \"Large\" in \"Size\""));
    assert_eq!(run("Make it large", 0.9), typed);
    assert_eq!(run("Write large", 0.6), typed);
    // No list has it.
    assert_eq!(run("Make it huge", 0.6), typed);
}

#[test]
fn make_it_for_eight_is_about_the_people() {
    let mut w = with_two_lists("Make it for eight", &[]);
    w.body.view.items[LIST].name = "Guests: 2".into();
    w.body.list = vec!["2", "4", "8"];
    assert_eq!(w.run(), done("choose \"8\" in \"Guests\""));
    assert!(w.mind.asked.is_empty());
}

#[test]
fn flies_to_the_next_thing_while_a_list_closes() {
    let mut w = with_details();
    w.mind.forms[0].details.reverse();
    assert!(matches!(w.run(), Outcome::Done(_)));
    // The list, the choice, and already the title.
    assert_eq!(w.body.waited, [3]);
    assert_eq!(w.body.pointed[2], middle(&w.body.view.items[TITLE]));
    // If nothing comes after it, it stays there.
    let mut w = with_details();
    assert!(matches!(w.run(), Outcome::Done(_)));
    assert_eq!((w.body.waited, w.body.pointed.len()), (vec![3], 3));
}

#[test]
fn with_one_detail_it_works_as_always() {
    let mut w = with_details();
    w.mind.forms[0].details.pop();
    w.mind.picks = [Ok(Pick::Click(NEW_NOTE))].into();
    assert_eq!(w.run(), done("click \"New Note\" in Notes"));
    assert_eq!(w.mind.asked[0].0, "Set the title to Trip in German");
    // If something has your words as its name, that is what you mean.
    let mut w = with_details();
    w.mind.steps = vec![todo("Type Trip in German into the title")];
    w.mind.picks = [Ok(Pick::Click(NEW_NOTE))].into();
    w.run();
    assert!(w.mind.filled.is_empty());
}

#[test]
fn a_choice_with_just_your_words_needs_no_question() {
    let mut w = with_details();
    w.mind.picks.clear();
    w.mind.forms[0].details[1].text = Some("german".into());
    assert_eq!(
        w.run(),
        done("type \"Trip\" in Notes, then choose \"German\" in \"Language\"")
    );
    assert!(w.mind.asked.is_empty());
}

#[test]
fn a_detail_that_is_not_in_that_list_may_be_for_another() {
    let mut w = with_details();
    w.body.view.items.push(Item {
        id: 5,
        name: "Size: Small".into(),
        kind: "popup".into(),
        frame: rect(0.0, 500.0, 100.0, 30.0),
        ..Item::default()
    });
    let size = detail(&w, 5, "Deutsch");
    w.mind.forms.push_back(Form {
        details: vec![size],
        left: vec![],
    });
    w.mind.picks = [Ok(Pick::Look), Ok(Pick::Click(2))].into();
    let both = "type \"Trip\" in Notes, then choose \"German\" in \"Size\"";
    assert_eq!(w.run(), done(both));
    // The second time, that list and the title are no longer there to choose from.
    let request = "Set the title to Trip in German".to_owned();
    assert_eq!(w.mind.filled, [(request.clone(), 6), (request, 4)]);
    assert!(!w.body.open);
}

#[test]
fn says_which_detail_has_no_place_and_goes_no_further() {
    let mut w = with_details();
    w.mind.picks = [Ok(Pick::Look)].into();
    w.mind.steps.push(todo("Send it"));
    let why = "I found no place for \"Deutsch\". The rest is done: type \"Trip\" in Notes.";
    assert_eq!(w.run(), Outcome::Stuck(why.into()));

    let mut w = with_details();
    w.mind.forms[0].left = vec!["7".into(), "Ada".into()];
    w.mind.steps.push(todo("Send it"));
    let Outcome::Stuck(why) = w.run() else {
        panic!("it said nothing");
    };
    assert!(
        why.starts_with("I found no place for \"7\" and \"Ada\". The rest is done: "),
        "{why}"
    );
    assert_eq!(w.body.acts.len(), 4);
}

#[test]
fn presses_no_button_while_something_has_no_place() {
    let mut w = with_details();
    let send = detail(&w, 1, "");
    w.mind.forms[0].details.push(send.clone());
    w.mind.forms[0].left = vec!["at 7".into()];
    let Outcome::Stuck(why) = w.run() else {
        panic!("it said nothing");
    };
    assert!(
        why.starts_with("I found no place for \"at 7\", so I did not click \"Send\". The rest is done"),
        "{why}"
    );
    assert_eq!((w.body.acts.len(), w.approver.asked.len()), (4, 0));
    // Without that it is the last thing it does, and it asks as always.
    let mut w = with_details();
    w.mind.forms[0].details.push(send);
    assert!(matches!(w.run(), Outcome::Done(_)));
    assert_eq!((w.body.acts.len(), w.approver.asked.len()), (5, 1));
}

#[test]
fn a_word_that_is_in_no_list_matters_only_if_it_is_not_what_this_is_about() {
    let mut w = with_details();
    w.body.view.window = "Trip in Deutsch".into();
    w.mind.picks = [Ok(Pick::Look)].into();
    assert_eq!(w.run(), done("type \"Trip\" in Notes"));
}

#[test]
fn what_a_click_opened_gets_the_rest_of_the_request() {
    let request = "New note called Trip in German";
    let mut w = with_list(request, &[Pick::Click(NEW_NOTE), Pick::Click(2)]);
    let details = vec![detail(&w, TITLE, "Trip"), detail(&w, LIST, "Deutsch")];
    // On the first screen there is only the button.
    let form = w.body.view.items.split_off(1);
    w.body.brings = form;
    w.mind.forms.push_back(Form {
        details,
        left: vec![],
    });
    w.body.next = [(1, "New")].into();
    let all =
        "click \"New Note\" in Notes, then type \"Trip\" in Notes, then choose \"German\" in \"Language\"";
    assert_eq!(w.run(), done(all));
    // If the request is all about the button, it does not look for more.
    let mut w = with_list("New note", &[Pick::Click(NEW_NOTE)]);
    assert_eq!(w.run(), done("click \"New Note\" in Notes"));
    assert!(w.mind.filled.is_empty());
    // And if nothing new appears, that was all.
    let mut w = with_list(request, &[Pick::Click(NEW_NOTE)]);
    assert_eq!(w.run(), done("click \"New Note\" in Notes"));
}

#[test]
fn what_a_click_opened_is_finished_with_the_button_that_says_the_same() {
    let run = |button: &str, left: &[&str]| {
        let things = [
            ("button", "Add a book"),
            ("field", "Title, empty"),
            ("field", "Author, empty"),
            ("button", "Cancel"),
            ("button", button),
        ];
        let mut w = with_page("Add the book Quiet Harbours by Ana", &things, &[Pick::Click(0)]);
        let details = vec![detail(&w, 1, "Quiet Harbours")];
        w.body.brings = w.body.view.items.split_off(1);
        let left = left.iter().map(|part| (*part).to_owned()).collect();
        // The model forgot the button.
        w.mind.forms.push_back(Form { details, left });
        w.body.next = [(1, "New")].into();
        w.run()
    };
    let filled = "click \"Add a book\" in Notes, then type \"Quiet Harbours\" in Notes";
    assert_eq!(
        run("Add book", &[]),
        done(&format!("{filled}, then click \"Add book\" in Notes"))
    );
    // Another button is not what you asked for.
    assert_eq!(run("Add author", &[]), done(filled));
    // With something missing it is not finished.
    let Outcome::Stuck(why) = run("Add book", &["Ana"]) else {
        panic!("it added half a book");
    };
    assert!(why.contains("so I did not click \"Add book\""), "{why}");
}

/// Only these things, one below the other. "dial" is a counter.
fn with_page(request: &'static str, things: &[(&str, &str)], picks: &[Pick]) -> World {
    let mut w = World::new(picks);
    w.request = request;
    w.mind.steps = vec![todo(request)];
    w.body.view.items = things.iter().enumerate().map(thing).collect();
    w
}
fn thing((i, (kind, name)): (usize, &(&str, &str))) -> Item {
    Item {
        id: i,
        name: (*name).into(),
        kind: if *kind == "dial" { "field" } else { *kind }.into(),
        dial: *kind == "dial",
        frame: rect(0.0, 100.0 * i as f64, 100.0, 30.0),
        ..Item::default()
    }
}
fn at(i: usize) -> Action {
    click_at(50.0, 100.0 * i as f64 + 15.0, 1)
}

#[test]
fn what_is_left_goes_into_what_a_tab_opened() {
    let tabs = [
        ("option", "Details, on"),
        ("option", "Reviews, off"),
        ("text", "Light"),
    ];
    let sort = thing((3, &("popup", "Sort by: Newest")));
    let mut w = with_page(
        "sort the reviews by worst rating",
        &tabs,
        &[Pick::Click(1), Pick::Click(1)],
    );
    w.body.list = vec!["Newest", "Worst rating"];
    w.body.brings = vec![sort.clone()];
    w.body.next = [(1, "Reviews")].into();
    let one = Form {
        details: vec![detail(&w, 1, "")],
        left: vec!["by worst rating".into()],
    };
    let text = Some("worst rating".into());
    let then = Form {
        details: vec![Detail {
            item: sort.clone(),
            text,
        }],
        left: vec![],
    };
    w.mind.forms = [one.clone(), then].into();
    let all = "click \"Reviews, off\" in Notes, then choose \"Worst rating\" in \"Sort by\"";
    assert_eq!(w.run(), done(all));
    // It only asks about what is new there.
    assert_eq!(w.mind.filled[1].1, 1);

    // If nothing was left, it is done with the tab.
    let mut w = with_page("show the reviews", &tabs, &[Pick::Click(1)]);
    w.body.brings = vec![sort];
    w.body.next = [(1, "Reviews")].into();
    w.mind.forms = [Form { left: vec![], ..one }].into();
    assert_eq!(w.run(), done("click \"Reviews, off\" in Notes"));
}

#[test]
fn how_many_is_set_before_the_button_is_clicked() {
    let shoes = [
        ("option", "Red, off"),
        ("button", "Decrease quantity"),
        ("dial", "quantity: 1"),
        ("button", "Increase quantity"),
        ("button", "Add to basket"),
    ];
    let mut w = with_page("add two pairs to the basket", &shoes, &[Pick::Click(4)]);
    w.mind.forms = [Form {
        details: vec![detail(&w, 4, "")],
        left: vec!["add two pairs".into()],
    }]
    .into();
    assert_eq!(
        w.run(),
        done("set \"quantity\" to 2 in Notes, then click \"Add to basket\" in Notes")
    );
    assert_eq!(w.body.acts[1..], [at(4)]);
}

#[test]
fn one_size_smaller_needs_no_question() {
    let sizes = [
        ("text", "Size"),
        ("option", "41, off"),
        ("option", "42, on"),
        ("option", "43, off"),
    ];
    let mut w = with_page("one size smaller please", &sizes, &[Pick::Look]);
    assert_eq!(w.run(), done("click \"41, off\" in Notes"));
    assert_eq!(w.mind.calls, 0);
    let mut w = with_page("two sizes smaller please", &sizes, &[Pick::Look]);
    assert_eq!(w.run(), Outcome::Failed("There is no such size here.".into()));
    assert!(w.body.acts.is_empty());
}

#[test]
fn a_little_more_says_which_way() {
    let page = [
        ("text", "Text size"),
        ("dial", "Text size: 14"),
        ("button", "Save"),
    ];
    let mut w = with_page("make the text a bit bigger", &page, &[Pick::Look]);
    assert_eq!(w.run(), done("turn \"Text size\" up in Notes"));
    let value = "+10%".into();
    let at = Point { x: 50.0, y: 115.0 };
    assert_eq!(w.body.acts, [Action::Set { at, value }]);
}

#[test]
fn finding_something_types_it_and_sends_it() {
    let orders = [
        ("heading", "Orders"),
        ("field", "Search customers, empty"),
        ("text", "Maria Lopez"),
    ];
    let mut w = with_page("find the orders of Maria", &orders, &[Pick::Click(2)]);
    assert_eq!(
        w.run(),
        done("type \"Maria\" in Notes, then press return in Notes")
    );
    assert_eq!(
        w.body.acts,
        [
            at(1),
            Action::Type("Maria".into()),
            Action::Keypress(vec!["return".into()])
        ]
    );
    assert_eq!(w.mind.calls, 0);
}

#[test]
fn several_rows_each_get_a_click() {
    let mut things = vec![];
    for (name, tick) in [
        ("Maria", "Select 1, off"),
        ("Tom", "Select 2, on"),
        ("Lea", "Select 3, off"),
    ] {
        things.extend([("checkbox", tick), ("text", name), ("button", "Archive")]);
    }
    let in_rows = |request: &'static str| {
        let mut w = with_page(request, &things, &[Pick::Look]);
        for (i, item) in w.body.view.items.iter_mut().enumerate() {
            item.frame = rect(100.0 * (i % 3) as f64, 100.0 * (i / 3) as f64, 100.0, 30.0);
        }
        w
    };
    let at = |column: f64, row: f64| click_at(100.0 * column + 50.0, 100.0 * row + 15.0, 1);
    let mut w = in_rows("select Maria, Tom and Lea");
    assert_eq!(
        w.run(),
        done("click \"Select 1, off\" in Notes, then click \"Select 3, off\" in Notes")
    );
    assert_eq!(
        (w.body.acts.clone(), w.mind.calls),
        (vec![at(0.0, 0.0), at(0.0, 2.0)], 0)
    );
    let mut w = in_rows("archive Maria and Lea");
    w.run();
    assert_eq!(w.body.acts, [at(2.0, 0.0), at(2.0, 2.0)]);
}

#[test]
fn what_a_row_can_do_may_be_in_its_menu() {
    let rows = [
        ("text", "Maria"),
        ("popup", "More actions"),
        ("text", "Lea"),
        ("popup", "More actions"),
    ];
    let mut w = with_page(
        "mark the one from Lea as shipped",
        &rows,
        &[Pick::Look, Pick::Click(1)],
    );
    w.body.list = vec!["View details", "Mark as shipped", "Print"];
    assert_eq!(w.run(), done("choose \"Mark as shipped\" in \"More actions\""));
    assert_eq!(w.body.acts[0], at(3));
    // If it is not in there, the menu closes and the rest of the screen counts.
    let mut w = with_page(
        "give Lea a call",
        &rows,
        &[Pick::Look, Pick::Look, Pick::Click(0)],
    );
    w.body.list = vec!["View details", "Print"];
    assert_eq!(w.run(), done("click \"Maria\" in Notes"));
    assert!(!w.body.open);
}

#[test]
fn an_answer_goes_to_the_question_and_not_into_a_text() {
    let help = [
        ("field", "Order number, empty"),
        ("field", "Message, empty"),
        ("text", "How urgent is it?"),
        ("option", "Low, off"),
        ("option", "High, off"),
    ];
    let mut w = with_page("order number 48213, it is urgent", &help, &[Pick::Click(2)]);
    w.mind.forms = [Form {
        details: vec![detail(&w, 0, "48213"), detail(&w, 1, "it is urgent")],
        left: vec![],
    }]
    .into();
    w.run();
    assert_eq!(w.body.acts, [at(0), Action::Type("48213".into()), at(4)]);
    assert_eq!(w.mind.asked[0].0, "it is urgent");
    assert_eq!(w.mind.saw, [3], "only the question and its answers");
    // If that is all, nothing else is asked.
    let mut w = with_page("it is not urgent at all", &help, &[Pick::Click(1)]);
    assert_eq!(w.run(), done("click \"Low, off\" in Notes"));
    assert_eq!((w.mind.saw.clone(), w.mind.filled.len()), (vec![3], 0));
}

#[test]
fn opening_the_one_you_named_opens_no_menu() {
    let cards = [
        ("heading", "Greece"),
        ("popup", "More"),
        ("heading", "Garden"),
        ("popup", "More"),
        ("field", "Search, empty"),
        ("option", "Mine, on"),
    ];
    let mut w = with_page(
        "open the pictures from Greece",
        &cards,
        &[Pick::Look, Pick::Click(0)],
    );
    w.body.list = vec!["Rename", "Share"];
    // The other question found a place to type it, but you named what is there.
    w.mind.forms = [Form {
        details: vec![detail(&w, 4, "Greece")],
        left: vec![],
    }]
    .into();
    assert_eq!(w.run(), done("click \"Greece\" in Notes"));
    assert_eq!(w.body.acts, [at(0)]);
}

#[test]
fn a_text_is_no_better_than_something_to_click() {
    let page = [
        ("text", "Delivery"),
        ("option", "Fast, off"),
        ("option", "Slow, on"),
        ("text", "Hello"),
    ];
    let mut w = with_page("bring it as soon as you can", &page, &[Pick::Click(3)]);
    let form = Form {
        details: vec![detail(&w, 1, "")],
        left: vec![],
    };
    w.mind.forms = [form].into();
    assert_eq!(w.run(), done("click \"Fast, off\" in Notes"));
}

#[test]
fn the_only_place_it_found_is_better_than_none() {
    let page = [
        ("heading", "Recipes"),
        ("dial", "Cooking time: 120"),
        ("checkbox", "Vegan, off"),
    ];
    let mut w = with_page(
        "nobody here can wait for longer, 45 will do",
        &page,
        &[Pick::Look],
    );
    w.mind.forms = [Form {
        details: vec![detail(&w, 1, "45")],
        left: vec![],
    }]
    .into();
    assert_eq!(w.run(), done("set \"Cooking time\" to 45 in Notes"));
    assert_eq!((w.mind.calls, w.body.pictures, w.body.menu_reads), (1, 0, 0));
}

#[test]
fn what_is_in_a_list_decides_if_it_is_not_sure() {
    let page = [("text", "Lucy"), ("popup", "Role: Viewer"), ("button", "Save")];
    let mut w = with_page("make Lucy an editor", &page, &[Pick::Look, Pick::Click(1)]);
    w.mind.maybe = Some(1);
    w.body.list = vec!["Admin", "Can edit", "Viewer"];
    assert_eq!(w.run(), done("choose \"Can edit\" in \"Role\""));
    assert_eq!(w.body.acts.len(), 2, "it opens the list only once");
    // If it is not in there, it goes on.
    let mut w = with_page(
        "Lucy is the boss of all this",
        &page,
        &[Pick::Look, Pick::Look, Pick::Click(2)],
    );
    w.mind.maybe = Some(1);
    w.body.list = vec!["Editor", "Viewer"];
    w.run();
    assert_eq!(w.body.acts, [at(1)], "it does not open the same list again");
    assert!(!w.body.open);
}

#[test]
fn a_phone_number_goes_where_you_want_to_be_called() {
    let help = [
        ("field", "Message, empty"),
        ("option", "Email, on"),
        ("option", "Phone, off"),
        ("button", "Send"),
    ];
    let field = thing((4, &("field", "Phone number, empty")));
    let mut w = with_page("call me back on 0555 123 45 67", &help, &[Pick::Look]);
    w.body.brings = vec![field.clone()];
    w.body.next = [(1, "By phone")].into();
    let text = Some("0555 123 45 67".into());
    w.mind.forms = [
        Form {
            details: vec![],
            left: vec!["0555".into()],
        },
        Form {
            details: vec![Detail { item: field, text }],
            left: vec![],
        },
    ]
    .into();
    assert_eq!(
        w.run(),
        done("click \"Phone, off\" in Notes, then type \"0555 123 45 67\" in Notes")
    );
    assert_eq!(w.mind.calls, 0);
}

#[test]
fn a_detail_that_moved_is_found_again() {
    let mut w = with_details();
    w.body.changed = [true].into();
    w.run();
    assert_eq!(w.body.acts.len(), 4);
    // Something that is always gone when it gets there ends it.
    let mut w = with_details();
    w.body.changed = [true; 20].into();
    assert_eq!(w.run(), Outcome::Stuck("The screen kept changing.".into()));
    assert!(w.body.acts.is_empty());
}

#[test]
fn a_choice_that_got_lost_is_made_again() {
    let mut w = with_list(
        "Set the language to Deutsch",
        &[Pick::Click(LIST), Pick::Click(2)],
    );
    w.body.loses = 1;
    assert_eq!(w.run(), done("choose \"German\" in \"Language\""));
    assert_eq!(w.body.acts, [OPEN, GERMAN, OPEN, GERMAN]);
    assert_eq!(w.mind.asked.len(), 2, "it knows what to choose");

    // If the list never takes it, it says so.
    let mut w = with_list(
        "Set the language to Deutsch",
        &[Pick::Click(LIST), Pick::Click(2)],
    );
    w.body.loses = 99;
    assert_eq!(
        w.run(),
        Outcome::Stuck("\"Language\" did not take \"German\".".into())
    );
}

#[test]
fn a_list_without_that_choice_is_closed_again() {
    let mut w = with_list("Set the language to Dutch", &[Pick::Click(LIST), Pick::Look]);
    let nothing = "There is nothing like that in \"Language\".";
    assert_eq!(w.run(), Outcome::Failed(nothing.into()));
    assert_eq!((w.body.acts.as_slice(), w.body.open), ([OPEN].as_slice(), false));
}

#[test]
fn a_list_stays_open_if_that_is_all_you_asked_for() {
    let mut w = with_list("Open the language list", &[Pick::Click(LIST)]);
    assert_eq!(w.run(), done("click \"Language: English\" in Notes"));
    assert_eq!(w.mind.asked.len(), 1);
    let mut w = with_list("Show me all languages", &[Pick::Click(LIST), Pick::Look]);
    assert_eq!(w.run(), done("click \"Language: English\" in Notes"));
    assert!(w.body.open);
    // Or if nobody can tell what is in it.
    let mut w = with_list("Set the language to German", &[Pick::Click(LIST)]);
    w.body.list.clear();
    assert_eq!(w.run(), done("click \"Language: English\" in Notes"));
}

/// Reading 70 fonts takes the model half a second.
#[test]
fn of_a_long_list_only_what_you_named_is_read() {
    let long = |request| {
        let mut w = with_list(request, &[Pick::Click(LIST), Pick::Click(0)]);
        w.body.list = vec!["Dutch"; 40];
        w.body.list[2] = "German";
        w.body.list[30] = "Swiss German";
        (w.run(), w.mind.saw)
    };
    let (got, saw) = long("Set the language to German, not to the Swiss one");
    assert_eq!(
        (got, saw),
        (done("choose \"German\" in \"Language\""), vec![5, 2])
    );
    // It may have another name, so then it needs all of them.
    assert_eq!(long("Set the language to Deutsch").1, [5, 40]);
}

#[test]
fn a_serious_choice_asks_first_and_the_list_is_closed_meanwhile() {
    let with_delete = |answer| {
        let mut w = with_list("Delete it", &[Pick::Click(LIST), Pick::Click(2)]);
        w.body.view.items[LIST].name = "More".into();
        w.body.list[2] = "Delete";
        w.approver.answer = answer;
        let got = w.run();
        (got, w)
    };
    let (got, w) = with_delete(Answer::No);
    assert_eq!(got, Outcome::Declined("click \"Delete\" in Notes".into()));
    assert_eq!((w.body.acts.as_slice(), w.body.open), ([OPEN].as_slice(), false));
    // One yes is enough.
    let (got, w) = with_delete(Answer::Once);
    assert_eq!(got, done("choose \"Delete\" in \"More\""));
    assert_eq!(w.body.acts, [OPEN, OPEN, GERMAN]);
    assert_eq!(w.approver.asked.len(), 1);
}

#[test]
fn nothing_is_chosen_after_a_stop() {
    let mut w = with_list("Set the language to German", &[Pick::Click(LIST), Pick::Click(2)]);
    w.body.stop_after_act = true;
    assert_eq!(w.run(), Outcome::Stopped);
    assert_eq!(w.body.acts, [OPEN]);
}

#[test]
fn a_menu_that_does_not_help_stays_closed() {
    let mut w = with_menu("Go to the home page", &[Pick::Click(MENU), Pick::Look]);
    assert_eq!(w.run(), Outcome::NotFound("Go to the home page".into()));
    assert_eq!((w.body.acts.len(), w.body.pictures), (0, 1));
}

#[test]
fn a_menu_opens_if_you_ask_for_it() {
    let mut w = with_menu("Open the view menu", &[Pick::Click(MENU)]);
    assert_eq!(w.run(), done("click \"View\" in Notes"));
    // Or if it cannot be read while it is closed.
    let mut w = with_menu("Make it bigger", &[Pick::Click(MENU)]);
    w.body.commands.on.clear();
    assert_eq!(w.run(), done("click \"View\" in Notes"));
}

#[test]
fn serious_commands_in_menus_ask_first() {
    let mut w = with_menu("Empty trash", &[Pick::Look]);
    w.body.commands.on[0].name = "File › Empty Trash…".into();
    w.approver.answer = Answer::No;
    assert_eq!(
        w.run(),
        Outcome::Declined("click \"File › Empty Trash…\" in Notes".into())
    );
    assert_eq!(w.body.acts.len(), 0);
}

#[test]
fn looks_at_a_picture_twice() {
    let mut w = World::new(&[Pick::Look]);
    w.run();
    assert_eq!(w.body.pictures, 1);
    // Around the spot it pointed to: a quarter from the left, three quarters down.
    assert_eq!(w.body.close_ups, [rect(126.0, 540.0, 448.0, 320.0)]);
}

#[test]
fn uses_a_picture_when_the_list_is_not_enough() {
    let mut w = World::new(&[Pick::Look]);
    w.mind.place = Some((0.5, 0.25));
    // The spot has no name here, so it asks first.
    assert_eq!(w.run(), done("click an unlabelled spot in Notes"));
    assert_eq!(w.body.acts, [click_at(200.0, 200.0, 1)]);
    assert_eq!(w.approver.asked.len(), 1);
}

#[test]
fn a_picture_spot_on_a_known_thing_uses_its_middle_and_kind() {
    let mut w = World::new(&[Pick::Look]);
    w.body.view.items[FOLDER].frame = rect(190.0, 190.0, 40.0, 40.0);
    w.mind.place = Some((0.5, 0.25));
    assert_eq!(w.run(), done("double-click \"Letters\" in Notes"));
    assert_eq!(w.body.acts, [click_at(210.0, 210.0, 2)]);
}

#[test]
fn does_nothing_if_it_sees_it_nowhere() {
    let mut w = World::new(&[Pick::Look]);
    assert_eq!(w.run(), Outcome::NotFound("Make a note".into()));
    assert_eq!((w.body.acts.len(), w.body.pointed.len()), (0, 0));
}

#[test]
fn needs_no_close_up_if_the_first_look_finds_nothing() {
    let mut w = World::new(&[Pick::Look]);
    w.mind.nowhere = true;
    assert_eq!(w.run(), Outcome::NotFound("Make a note".into()));
    assert_eq!((w.body.pictures, w.body.close_ups.len()), (1, 0));
    assert!(w.log().contains("looked"), "{}", w.log());
}

#[test]
fn knows_the_names_that_you_may_say() {
    let names = World::new(&[]).names_to_listen_for();
    assert!(names.contains(&"New Note".to_owned()), "{names:?}");
}

#[test]
fn asks_before_a_serious_click() {
    let mut w = World::new(&[Pick::Click(SEND)]);
    assert_eq!(w.run(), done("click \"Send\" in Notes"));
    assert_eq!(w.approver.asked.len(), 1);
    assert_eq!(w.approver.asked[0].action, "click \"Send\" in Notes");
    assert!(!w.approver.asked[0].can_allow_for_task);
    assert!(
        !w.approver.asked[0].can_say_yes,
        "a voice in the room must not do this"
    );
    assert_eq!(w.body.acts.len(), 1);
}

#[test]
fn no_means_nothing_happens() {
    let mut w = World::new(&[Pick::Click(SEND)]);
    w.approver.answer = Answer::No;
    assert_eq!(w.run(), Outcome::Declined("click \"Send\" in Notes".into()));
    assert!(w.body.acts.is_empty());
}

#[test]
fn yes_for_this_task_ends_with_the_task() {
    let mut w = World::new(&[Pick::Click(NEW_NOTE)]);
    *w.policy.lock().unwrap() = Policy::new(Mode::Ask);
    w.approver.answer = Answer::ForTask;
    w.run();
    w.run();
    assert_eq!((w.approver.asked.len(), w.body.acts.len()), (2, 2));
    assert!(w.approver.asked[0].can_allow_for_task && w.approver.asked[0].can_say_yes);
}

#[test]
fn stop_while_thinking() {
    let mut w = World::new(&[Pick::Click(NEW_NOTE)]);
    w.mind.stop_during_pick = true;
    assert_eq!(w.run(), Outcome::Stopped);
    assert!(w.body.acts.is_empty());
}

#[test]
fn stop_while_asking() {
    for answer in [Answer::Once, Answer::ForTask, Answer::No] {
        let mut w = World::new(&[Pick::Click(SEND)]);
        w.approver.stop_first = true;
        w.approver.answer = answer;
        assert_eq!(w.run(), Outcome::Stopped);
        assert!(w.body.acts.is_empty());
    }
}

#[test]
fn stop_between_the_click_and_the_typing() {
    let mut w = World::new(&[Pick::Type(FIELD, "Milk".into())]);
    w.body.stop_after_act = true;
    assert_eq!(w.run(), Outcome::Stopped);
    assert_eq!(w.body.acts.len(), 1);
}

#[test]
fn looks_again_if_the_spot_changed() {
    let mut w = World::new(&[Pick::Click(SEND), Pick::Click(NEW_NOTE)]);
    w.body.changed = [true].into();
    assert_eq!(w.run(), done("click \"New Note\" in Notes"));
    assert_eq!((w.mind.calls, w.body.acts.len()), (2, 1));
}

#[test]
fn looks_again_if_it_changed_during_a_question() {
    let mut w = World::new(&[Pick::Click(SEND), Pick::Click(NEW_NOTE)]);
    w.body.changed = [false, true].into();
    assert_eq!(w.run(), done("click \"New Note\" in Notes"));
    assert_eq!(w.approver.asked.len(), 1);
    assert_eq!(w.body.acts, [click_at(50.0, 15.0, 1)]);
}

#[test]
fn a_clock_is_no_reason_to_ask_again() {
    let mut w = World::new(&[Pick::Look]);
    w.body.clock = true;
    w.run();
    assert_eq!((windows(&w), w.body.pictures), (vec!["All notes"], 1));
    // What it saw last goes on to the picture.
    let mut w = World::new(&[Pick::Look, Pick::Click(NEW_NOTE)]);
    w.body.clock = true;
    w.body.coming = Some((1, "Another page"));
    assert_eq!(w.run(), done("click \"New Note\" in Notes"));
    assert_eq!(windows(&w), ["All notes", "Another page"], "but this is one");
}

#[test]
fn gives_up_if_the_screen_keeps_changing() {
    let mut w = World::new(&[Pick::Click(NEW_NOTE)]);
    w.body.restless = true;
    w.body.changed = [true; 9].into();
    assert_eq!(w.run(), Outcome::Stuck("The screen kept changing.".into()));
    assert_eq!((w.mind.calls, w.body.acts.len()), (5, 0));
}

#[test]
fn says_what_went_wrong() {
    let mut w = World::new(&[]);
    w.mind.picks = [Err(ModelError::Unreachable)].into();
    assert_eq!(w.run(), Outcome::Failed("The local model is not running.".into()));

    let mut w = World::new(&[Pick::Click(NEW_NOTE)]);
    w.body.broken = true;
    assert_eq!(w.run(), Outcome::Failed("The app did not answer.".into()));
}

fn todo(what: &str) -> Step {
    Step::Do(what.into())
}
fn press_return() -> Action {
    Action::Keypress(vec!["return".into()])
}

#[test]
fn does_several_steps_in_order() {
    let mut w = World::new(&[Pick::Click(NEW_NOTE), Pick::Open(FOLDER)]);
    w.mind.steps = vec![todo("Make a note"), todo("Open Letters")];
    assert_eq!(
        w.run(),
        done("click \"New Note\" in Notes, then double-click \"Letters\" in Notes")
    );
    assert_eq!(w.body.acts, [click_at(50.0, 15.0, 1), click_at(50.0, 215.0, 2)]);
    assert_eq!(
        w.mind.asked.iter().map(|a| &a.0).collect::<Vec<_>>(),
        ["Make a note", "Open Letters"]
    );
}

#[test]
fn the_next_step_waits_for_the_screen_to_answer() {
    let mut w = World::new(&[Pick::Click(NEW_NOTE)]);
    w.mind.steps = vec![todo("Make a note"), todo("Make another")];
    w.body.next = [(4, "Editing")].into();
    w.run();
    assert_eq!(w.mind.asked[1], ("Make another".into(), "Editing".into()));
}

#[test]
fn the_model_reads_a_new_screen_while_it_settles() {
    let mut w = World::new(&[Pick::Click(NEW_NOTE)]);
    w.mind.steps = vec![todo("Make a note"), todo("Make another")];
    w.body.next = [(1, "Editing")].into();
    w.run();
    assert_eq!(w.mind.ahead, ["Editing"]);
}

#[test]
fn one_step_reads_the_screen_once() {
    let mut w = World::new(&[Pick::Click(NEW_NOTE)]);
    w.run();
    assert_eq!(w.body.reads, 1);
}

/// The windows in which it was asked to pick something.
fn windows(w: &World) -> Vec<&str> {
    w.mind.asked.iter().map(|a| a.1.as_str()).collect()
}

#[test]
fn waits_for_the_results_of_a_search() {
    let mut w = World::new(&[Pick::Type(FIELD, "lamps".into()), Pick::Click(FOLDER)]);
    w.mind.steps = vec![todo("Search for lamps"), Step::Submit, todo("Click Letters")];
    // Longer than it waits after a click.
    w.body.next = [(0, "All notes"), (0, "All notes"), (12, "Results")].into();
    assert!(matches!(w.run(), Outcome::Done(_)));
    assert_eq!(windows(&w), ["All notes", "Results"]);
}

#[test]
fn a_page_that_is_still_loading_gets_another_look() {
    let mut w = World::new(&[Pick::Click(NEW_NOTE), Pick::Look, Pick::Click(FOLDER)]);
    w.mind.steps = vec![todo("Make a note"), todo("Click Letters")];
    // Longer than it normally waits for an answer.
    w.body.next = [(12, "Loaded")].into();
    assert_eq!(
        w.run(),
        done("click \"New Note\" in Notes, then click \"Letters\" in Notes")
    );
    let windows: Vec<_> = w.mind.asked.iter().map(|a| a.1.as_str()).collect();
    assert_eq!(windows, ["All notes", "All notes", "Loaded"]);
    assert_eq!(
        w.body.pictures, 0,
        "a picture is slower than waiting for the page"
    );
}

#[test]
fn a_step_that_cannot_be_done_ends_it() {
    let mut w = World::new(&[Pick::Click(NEW_NOTE), Pick::Look, Pick::Click(FOLDER)]);
    w.mind.steps = vec![todo("Make a note"), todo("Fly away"), todo("Open Letters")];
    assert_eq!(w.run(), Outcome::NotFound("Fly away".into()));
    assert_eq!((w.body.acts.len(), w.mind.calls), (1, 2));
}

#[test]
fn return_after_a_search_only_if_something_was_typed() {
    let mut w = World::new(&[Pick::Type(FIELD, "lamps".into())]);
    w.mind.steps = vec![todo("Search for lamps"), Step::Submit];
    w.run();
    assert_eq!(w.body.acts[1..], [Action::Type("lamps".into()), press_return()]);

    let mut w = World::new(&[Pick::Click(NEW_NOTE)]);
    w.mind.steps = vec![todo("Search for lamps"), Step::Submit];
    assert_eq!(w.run(), done("click \"New Note\" in Notes"));
    assert_eq!(w.body.acts.len(), 1);
}

#[test]
fn apps_and_keys_need_no_model() {
    let mut w = World::new(&[]);
    w.mind.steps = vec![Step::App("Safari".into()), Step::Press("escape".into())];
    assert_eq!(w.run(), done("open Safari, then press escape in Notes"));
    assert_eq!(
        w.body.acts,
        [
            Action::OpenApp("Safari".into()),
            Action::Keypress(vec!["escape".into()])
        ]
    );
    assert_eq!((w.mind.calls, w.approver.asked.len()), (0, 0));
}

#[test]
fn a_key_that_may_send_something_asks_first() {
    let mut w = World::new(&[]);
    w.body.view.app_id = "com.apple.mail".into();
    w.mind.steps = vec![Step::Press("return".into())];
    w.approver.answer = Answer::No;
    assert!(matches!(w.run(), Outcome::Declined(_)));
    assert!(w.body.acts.is_empty());
}

#[test]
fn stop_between_steps() {
    let mut w = World::new(&[Pick::Click(NEW_NOTE)]);
    w.mind.steps = vec![todo("Make a note"), Step::App("Safari".into())];
    w.body.stop_after_act = true;
    assert_eq!(w.run(), Outcome::Stopped);
    assert_eq!(w.body.acts.len(), 1);
}

#[test]
fn reads_the_list_again_before_it_uses_a_picture() {
    let mut w = World::new(&[Pick::Look, Pick::Click(NEW_NOTE)]);
    w.body.coming = Some((1, "Loaded"));
    assert_eq!(w.run(), done("click \"New Note\" in Notes"));
    assert_eq!((w.body.pictures, w.mind.asked[1].1.as_str()), (0, "Loaded"));
}

#[test]
fn a_field_found_in_a_picture_still_gets_its_text() {
    // The second answer is about this one field, so it is the first thing on that list.
    let mut w = World::new(&[Pick::Look, Pick::Type(0, "lamps".into())]);
    w.body.view.items[FIELD].frame = rect(190.0, 190.0, 40.0, 40.0);
    w.mind.place = Some((0.5, 0.25));
    assert_eq!(w.run(), done("type \"lamps\" in Notes"));
    assert_eq!(
        w.body.acts,
        [click_at(210.0, 210.0, 1), Action::Type("lamps".into())]
    );
}

#[test]
fn a_search_that_only_opened_the_field_goes_on() {
    let mut w = World::new(&[Pick::Click(NEW_NOTE), Pick::Type(FIELD, "lamps".into())]);
    w.mind.steps = vec![todo("Search for lamps"), Step::Submit];
    w.run();
    assert_eq!(
        w.body.acts,
        [
            click_at(50.0, 15.0, 1),
            click_at(50.0, 315.0, 1),
            Action::Type("lamps".into()),
            press_return()
        ]
    );
}

#[test]
fn what_is_right_already_is_left_alone() {
    let mut w = World::new(&[Pick::Already(NEW_NOTE), Pick::Click(NEW_NOTE)]);
    w.mind.steps = vec![todo("Turn it on"), todo("Go on")];
    assert_eq!(
        w.run(),
        done("leave \"New Note\" as it is, then click \"New Note\" in Notes")
    );
    // Nothing was done, so there is no reaction to wait for.
    assert_eq!(w.body.reads, 2);
    assert_eq!(w.body.acts.len(), 1);
}

#[test]
fn stop_counts_before_it_has_begun() {
    let mut w = World::new(&[Pick::Click(NEW_NOTE)]);
    w.stop_early = true;
    assert_eq!(w.run(), Outcome::Stopped);
    assert_eq!((w.body.reads, w.mind.calls), (0, 0));
}

#[test]
fn tells_what_it_does() {
    let mut w = World::new(&[Pick::Click(NEW_NOTE)]);
    w.run();
    assert_eq!(w.body.told, ["click \"New Note\" in Notes"]);
}

/// A question, and a link or something else that may lead to the answer.
fn asking(question: &'static str, (name, kind): (&str, &str)) -> World {
    let mut w = World::new(&[Pick::Click(NEW_NOTE)]);
    w.request = question;
    w.body.view.items[NEW_NOTE].name = name.into();
    w.body.view.items[NEW_NOTE].kind = kind.into();
    w
}

#[test]
fn a_question_is_answered_without_touching_anything() {
    let mut w = asking("when are you open?", ("Opening hours", "link"));
    w.mind.knows_from = vec![("This is All notes", "All day.")];
    assert_eq!(w.run(), Outcome::Answer("All day.".into()));
    assert!(
        w.body.acts.is_empty() && w.mind.calls == 0,
        "nothing was clicked or picked"
    );
    assert_eq!(w.mind.read.len(), 1);
    assert!(w.mind.read[0].ends_with("The question: when are you open?"));
    assert_eq!(
        w.body.pointed,
        [Point { x: 312.0, y: 510.0 }],
        "it shows where that is"
    );
    assert!(w.log().contains("All day."));
}

#[test]
fn opens_what_has_the_answer() {
    let mut w = asking("when are you open?", ("Opening hours", "link"));
    w.body.next = VecDeque::from([(1, "Hours")]);
    w.mind.knows_from = vec![("This is Hours", "All day.")];
    assert_eq!(w.run(), Outcome::Answer("All day.".into()));
    assert_eq!(w.body.acts.len(), 1);
    assert_eq!(w.mind.read.len(), 2);
}

#[test]
fn says_what_it_opened_if_the_answer_is_not_there_either() {
    let mut w = asking("when are you open?", ("Opening hours", "tab"));
    w.body.next = VecDeque::from([(1, "Hours")]);
    let said = "I found no answer to that, but I opened \"Opening hours\" for you.";
    assert_eq!(w.run(), Outcome::Answer(said.into()));
}

#[test]
fn a_question_opens_nothing_that_you_would_be_asked_about() {
    let nothing = Outcome::Stuck("I found no answer to that on this page.".into());
    let mut w = asking("when are you open?", ("Send", "link"));
    assert_eq!(w.run(), nothing);
    assert!(w.body.acts.is_empty() && w.approver.asked.is_empty());
    // Whoever wants to be asked first is not bothered either.
    let mut w = asking("when are you open?", ("Opening hours", "link"));
    w.policy = Mutex::new(Policy::new(Mode::Ask));
    assert_eq!(w.run(), nothing);
    assert!(w.body.acts.is_empty() && w.approver.asked.is_empty());
}

#[test]
fn does_something_and_then_answers() {
    let mut w = asking("Make a note and tell me how long it is", ("New Note", "button"));
    w.body.next = VecDeque::from([(1, "Note 1")]);
    w.mind.knows_from = vec![("This is Note 1", "Two pages.")];
    assert_eq!(w.run(), Outcome::Answer("Two pages.".into()));
    assert_eq!(w.body.acts.len(), 1);
    assert_eq!(w.mind.read.len(), 1, "it reads what is there afterwards");
}

#[test]
fn stop_also_stops_the_reader() {
    let mut w = asking("when are you open?", ("Opening hours", "link"));
    w.mind.stop_while_reading = true;
    assert_eq!(w.run(), Outcome::Stopped);
    assert!(w.body.acts.is_empty());
}

#[test]
fn nothing_to_do() {
    let mut w = World::new(&[]);
    w.mind.steps = vec![];
    assert_eq!(w.run(), Outcome::NotFound("Make a note".into()));
}

#[test]
fn password_fields_end_the_task_and_stay_out_of_the_log() {
    let mut w = World::new(&[Pick::Type(FIELD, "hunter2".into())]);
    w.request = "Type hunter2 into the second box";
    w.mind.steps = vec![todo(w.request)];
    w.body.secure = true;
    assert!(matches!(w.run(), Outcome::Failed(_)));
    assert!(!w.body.acts.contains(&Action::Type("hunter2".into())));
    assert!(w.log().contains("refused") && w.log().contains("outcome"));
    assert!(!w.log().contains("hunter2"), "{}", w.log());
}

#[test]
fn words_about_a_password_are_never_written_down() {
    let mut w = World::new(&[Pick::Type(FIELD, "hunter2".into())]);
    w.request = "Write my password hunter2 in the note";
    assert_eq!(w.run(), done("type \"hunter2\" in Notes"));
    assert!(w.log().contains("acted") && w.log().contains("act_ms"));
    assert!(!w.log().contains("hunter2"), "{}", w.log());
}

#[test]
fn the_log_tells_the_whole_story() {
    let mut w = World::new(&[Pick::Click(SEND)]);
    w.run();
    let log = w.log();
    for part in [
        "Make a note",
        "click \\\"Send\\\" in Notes",
        "Once",
        "Done",
        "pick_ms",
    ] {
        assert!(log.contains(part), "{part} is missing from {log}");
    }
}

#[test]
fn describes_actions() {
    let p = Point { x: 1.0, y: 1.0 };
    let click = Action::Click {
        at: p,
        button: Button::Left,
        count: 1,
    };
    let on = |app: &str, label: Option<&str>| Target {
        app_name: Some(app.into()),
        label: label.map(Into::into),
        ..Target::default()
    };
    assert_eq!(
        describe(&click, &on("Mail", Some("Send"))),
        "click \"Send\" in Mail"
    );
    assert_eq!(
        describe(&click, &on("Safari", None)),
        "click an unlabelled spot in Safari"
    );
    assert_eq!(describe(&click, &Target::default()), "click an unlabelled spot");
    assert_eq!(
        describe(&Action::Type("hello".into()), &on("Notes", None)),
        "type \"hello\" in Notes"
    );
    assert_eq!(
        describe(
            &Action::Keypress(vec!["cmd".into(), "s".into()]),
            &on("Notes", None)
        ),
        "press cmd+s in Notes"
    );
    assert_eq!(
        describe(&Action::Bash("ls -la".into()), &Target::default()),
        "run: ls -la"
    );
    let secret = Target {
        secure: true,
        ..on("Safari", None)
    };
    assert_eq!(
        describe(&Action::Type("hunter2".into()), &secret),
        "type in a password field in Safari"
    );
}

#[test]
fn a_way_out_of_a_question_cancels_nothing_else() {
    // "Cancel" only closes this question. No tour is in sight.
    let asks = |request, words: &str| {
        let mut w = World::new(&[Pick::Click(0)]);
        w.request = request;
        w.mind.steps = vec![Step::Do(request.into())];
        w.body.view.items[0].name = "Cancel".into();
        w.body.view.items[1].name = words.into();
        w.run()
    };
    let end = asks("Cancel the tour that Bernd booked", "Select your language");
    assert!(matches!(end, Outcome::NotFound(_)), "{end:?}");
    let end = asks("Cancel the tour that Bernd booked", "Tour for Bernd");
    assert_eq!(end, done("click \"Cancel\" in Notes"));
    let end = asks("Cancel it", "Select your language");
    assert_eq!(end, done("click \"Cancel\" in Notes"));
}

#[test]
fn what_is_no_order_opens_nothing_to_look_inside() {
    let run = |request: &'static str| {
        let mut w = with_two_lists(request, &[Pick::Look]);
        w.mind.nowhere = true;
        let outcome = w.run();
        (outcome, w.body.acts.len())
    };
    let (outcome, acts) = run("Hey Annika");
    let why = "I did not understand \"Hey Annika\". Please say it in other words.";
    assert_eq!((outcome, acts), (Outcome::Failed(why.into()), 0));
    assert!(run("fly away").1 > 0);
}

#[test]
fn asks_whether_you_meant_what_is_close() {
    let run = |answer, name: &str| {
        let mut w = World::new(&[Pick::Look]);
        w.mind.nowhere = true;
        w.mind.guess = Some(NEW_NOTE);
        w.body.view.items[NEW_NOTE].name = name.into();
        w.request = "Govind Lambaalr Grill chat";
        w.mind.steps = vec![Step::Do(w.request.into())];
        w.approver.answer = answer;
        let outcome = w.run();
        (outcome, w.body.acts.len(), w.approver.asked.len())
    };
    let chat = "lambalar krali hi";
    let (yes, no) = (run(Answer::Once, chat), run(Answer::No, chat));
    let other = run(Answer::Once, "See translation");
    assert_eq!((other.1, other.2), (0, 0), "{other:?}");
    assert!(matches!(yes.0, Outcome::Done(_)), "{yes:?}");
    assert_eq!((yes.1, yes.2), (1, 1));
    assert!(matches!(no.0, Outcome::Declined(_)), "{no:?}");
    assert_eq!((no.1, no.2), (0, 1));
}
