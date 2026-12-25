use super::tests::World;
use super::*;
use crate::models::beyond::Whole;
use crate::safety::policy::Mode;
use std::cell::Cell;
use std::rc::Rc;

/// A small app for messages.
#[derive(Default)]
pub(super) struct Chats {
    pub rows: Vec<&'static str>,
    /// Only a search finds them.
    pub hidden: Vec<&'static str>,
    /// These are further down in the list.
    pub below: Vec<&'static str>,
    pub has_search: bool,
    /// The chat that is open.
    pub open: Option<&'static str>,
    /// A click on a row opens this one, whatever the row says.
    pub opens: Option<&'static str>,
    /// The chat opens after this many looks.
    pub slow: usize,
    pub coming: Option<(usize, &'static str)>,
    /// There is a button once something is written. Otherwise only Return sends.
    pub has_button: bool,
    /// What is above the open chat, if it is more than the name.
    pub above: Vec<(&'static str, &'static str)>,
    /// The button comes while the person reads the question.
    pub button_later: bool,
    /// The Mac changes what was typed, a moment later.
    pub corrects: Option<(&'static str, &'static str)>,
    /// The text stays where it is.
    pub is_offline: bool,
    pub in_search: bool,
    pub searched: String,
    pub draft: String,
    /// These are there once the app or the website was opened.
    pub after_opening: Vec<&'static str>,
    /// And what was there before is gone.
    pub replaces: bool,
    /// But only after this many looks.
    pub loading: usize,
    /// The title of the window.
    pub window: &'static str,
    /// More things on the screen.
    pub more: Vec<(&'static str, &'static str, bool)>,
    /// Was the person asked? Then this chat comes up.
    pub asked: Rc<Cell<bool>>,
    pub then_open: Option<&'static str>,
    /// Or everything goes this much lower.
    pub then_lower: f64,
    pub sent: Vec<(&'static str, String)>,
    pub acts: Vec<Action>,
    /// Links on the page, and where they lead.
    pub links: Vec<(&'static str, &'static str)>,
    pub address: String,
    pub went: bool,
    /// These links do nothing if they are pressed.
    pub is_dead: bool,
    /// Rows and buttons only listen to the mouse.
    pub needs_mouse: bool,
    pub by_mouse: usize,
    pub is_mouse: bool,
    pub apps: Vec<&'static str>,
    /// These are open now.
    pub open_apps: Vec<&'static str>,
    /// It is the page in this browser.
    pub browser: &'static str,
    /// A row about messages leads to these first.
    pub matches: Vec<&'static str>,
    /// The search goes there once the cursor is in it.
    pub search_moves: f64,
    /// For so many looks the page says that it is still loading.
    pub arriving: Cell<usize>,
    /// Until then there are no links.
    pub late_links: bool,
    /// Something on the page always moves, like a video.
    pub is_lively: bool,
    pub moves: Cell<usize>,
}

pub(super) fn thing(name: String, kind: &str, frame: (f64, f64, f64, f64)) -> Item {
    let (x, y, width, height) = frame;
    Item {
        name,
        kind: kind.into(),
        frame: Rect { x, y, width, height },
        ..Item::default()
    }
}
fn field(label: &str, value: &str, frame: (f64, f64, f64, f64)) -> Item {
    let name = if value.is_empty() {
        format!("{label}, empty")
    } else {
        format!("{label}: {value}")
    };
    thing(name, "field", frame)
}

impl Chats {
    fn found(&self) -> Vec<&'static str> {
        let all = self.rows.iter().chain(&self.hidden);
        let fits = |name: &&&str| name.to_lowercase().contains(&self.searched.to_lowercase());
        if self.searched.is_empty() {
            self.rows.clone()
        } else {
            all.filter(fits).copied().collect()
        }
    }
    fn items(&self) -> Vec<Item> {
        let row = |(i, name): (usize, &&str)| {
            thing(
                (*name).into(),
                "button",
                (0.0, 100.0 + 60.0 * i as f64, 300.0, 60.0),
            )
        };
        let mut items: Vec<Item> = self.found().iter().enumerate().map(row).collect();
        if self.has_search {
            let x = if self.in_search { self.search_moves } else { 0.0 };
            items.push(field("Search", &self.searched, (x, 50.0, 300.0, 30.0)));
        }
        if let Some(open) = self.open {
            for (i, (name, kind)) in self.above.iter().enumerate() {
                let x = 320.0 + 40.0 * i as f64;
                items.push(thing((*name).into(), kind, (x, 5.0, 30.0, 30.0)));
            }
            if self.above.is_empty() {
                items.push(thing(open.into(), "link", (320.0, 10.0, 500.0, 30.0)));
            }
            let y = if self.asked.get() {
                700.0 + self.then_lower
            } else {
                700.0
            };
            items.push(field("Message", &self.draft, (320.0, y, 500.0, 30.0)));
            let has_button = self.has_button || self.button_later && self.asked.get();
            if has_button && !self.draft.is_empty() {
                items.push(thing("Send".into(), "button", (830.0, y, 40.0, 30.0)));
            }
        }
        if self.is_lively {
            self.moves.set(self.moves.get() + 1);
            // It stands still from time to time.
            let name = format!("{} likes", self.moves.get() / 4);
            items.push(thing(name, "text", (600.0, 900.0, 90.0, 30.0)));
        }
        let is_late = self.late_links && self.arriving.get() > 0;
        for (i, (name, leads)) in self.links.iter().enumerate().filter(|_| !is_late) {
            let mut item = thing((*name).into(), "link", (600.0, 40.0 * i as f64, 90.0, 30.0));
            item.leads = (*leads).into();
            items.push(item);
        }
        for (i, (name, kind, around)) in self.more.iter().enumerate() {
            let mut item = thing((*name).into(), kind, (900.0, 40.0 * i as f64, 90.0, 30.0));
            // A link that is always there leads to another part of the app.
            (item.around, item.aside) = (*around && *kind != "link", *around && *kind == "link");
            items.push(item);
        }
        items
    }
    fn send(&mut self) {
        if !self.is_offline && !self.draft.is_empty() {
            self.sent.push((self.open.unwrap(), take(&mut self.draft)));
        }
    }
}

impl Body for Chats {
    fn has_app(&self, name: &str) -> bool {
        name == "Safari" || self.apps.contains(&name)
    }
    fn is_open(&self, app: &str) -> bool {
        self.open_apps.contains(&app)
    }
    fn view(&mut self) -> Result<View, String> {
        if self.asked.get()
            && let Some(other) = self.then_open.take()
        {
            self.open = Some(other);
        }
        let opens = |act: &Action| matches!(act, Action::OpenSite(_) | Action::OpenApp(_));
        let went = !self.address.is_empty() && self.went;
        if went || self.acts.iter().any(opens) {
            match self.loading {
                0 if self.replaces && !self.after_opening.is_empty() => {
                    self.rows = take(&mut self.after_opening);
                }
                0 => self.rows.extend(take(&mut self.after_opening)),
                _ => self.loading -= 1,
            }
        }
        if let Some((typed, corrected)) = self.corrects {
            self.draft = self.draft.replace(typed, corrected);
        }
        match &mut self.coming {
            Some((0, name)) => {
                self.open = Some(name);
                self.draft.clear();
                self.coming = None;
            }
            Some((looks, _)) => *looks -= 1,
            None => {}
        }
        Ok(View {
            app_id: if self.browser.is_empty() {
                ""
            } else {
                "com.apple.Safari"
            }
            .into(),
            app_name: if !self.browser.is_empty() {
                self.browser
            } else if self.window == "Chats" {
                "Chats"
            } else {
                "Browser"
            }
            .into(),
            window: self.window.into(),
            address: self.address.clone(),
            loading: self.arriving.replace(self.arriving.get().saturating_sub(1)) > 0,
            items: self.items(),
            ..View::default()
        })
    }
    fn target(&mut self, action: &Action, expected: Option<&Item>) -> Option<Target> {
        let items = self.items();
        let item = match (action, expected) {
            (Action::Keypress(_), _) => {
                let label = if self.in_search { "Search" } else { "Message" };
                items
                    .iter()
                    .find(|item| item.kind == "field" && item.name.starts_with(label))
            }
            (Action::Show { .. }, Some(item)) => Some(item),
            (_, Some(item)) => items
                .iter()
                .find(|now| now.frame == item.frame && now.name == item.name),
            (Action::OpenSite(_) | Action::OpenApp(_) | Action::Leave { .. }, None) => {
                return Some(Target::default());
            }
            _ => None,
        }?;
        Some(Target {
            app_name: Some("Chats".into()),
            role: Some(item.kind.clone()),
            label: Some(item.name.clone()),
            ..Target::default()
        })
    }
    fn by_mouse(&mut self) {
        self.by_mouse += 1;
        self.is_mouse = true;
    }
    fn act(&mut self, action: &Action, _: &Control, _: u64) -> Result<(), String> {
        self.acts.push(action.clone());
        let is_heard = take(&mut self.is_mouse) || !self.needs_mouse;
        match action {
            Action::Click { at, .. } => {
                let items = self.items();
                let hit = items
                    .iter()
                    .find(|item| item.frame.middle() == (at.x, at.y))
                    .ok_or("nothing there")?;
                if hit.kind == "field" {
                    self.in_search = hit.name.starts_with("Search");
                } else if hit.name == "Send" {
                    self.send();
                } else if hit.kind == "link" && !hit.leads.is_empty() {
                    if !self.is_dead && is_heard {
                        (self.address, self.went) = (hit.leads.clone(), true);
                    }
                } else if let Some(row) = self.found().into_iter().find(|row| *row == hit.name)
                    && is_heard
                {
                    if row.ends_with("matched messages") && !self.matches.is_empty() {
                        self.rows = take(&mut self.matches);
                        (self.has_search, self.in_search) = (false, false);
                        self.searched.clear();
                        return Ok(());
                    }
                    let name = row.split(" · ").next().unwrap();
                    self.coming = Some((self.slow, self.opens.unwrap_or(name)));
                }
            }
            // The list goes down to its end.
            Action::Show { .. } => self.rows = take(&mut self.below),
            Action::Type(text) if self.in_search => self.searched = text.clone(),
            Action::Type(text) => self.draft += text,
            Action::Keypress(keys) if keys[0] == "return" && !self.in_search => self.send(),
            Action::OpenSite(address) => self.address = address.clone(),
            Action::OpenApp(_) | Action::Leave { .. } => {}
            other => return Err(format!("{other:?}")),
        }
        Ok(())
    }
    fn whole(&mut self) -> Option<Whole> {
        let mut items = self.items();
        for (i, name) in self.below.iter().enumerate() {
            let frame = (0.0, 3000.0 + 60.0 * i as f64, 300.0, 60.0);
            items.push(thing((*name).into(), "button", frame));
        }
        for (id, item) in items.iter_mut().enumerate() {
            item.id = id;
        }
        let view = View {
            items,
            ..self.view().ok()?
        };
        let shown = Rect {
            x: 0.0,
            y: 0.0,
            width: 1200.0,
            height: 2000.0,
        };
        Some(Whole { view, shown })
    }
    fn moved(&mut self) -> (f64, f64) {
        (0.0, 2900.0)
    }
    fn commands(&mut self, _: Option<&Item>) -> Commands {
        Commands::default()
    }
    fn choices(&mut self, _: &Item) -> Vec<Item> {
        vec![]
    }
    fn today(&self) -> Day {
        Day::after_1970(20_809)
    }
    fn page(&mut self) -> Result<Page, String> {
        Err("not needed".into())
    }
    fn picture(&mut self, _: Option<Rect>) -> Result<(Vec<u8>, Rect), String> {
        Ok((vec![1], Rect::default()))
    }
    fn looks(&mut self, _: &View) -> Result<Vec<Option<u64>>, String> {
        Ok(vec![])
    }
    fn icon(&mut self, _: usize) -> Result<Vec<u8>, String> {
        Err("not needed".into())
    }
    fn point(&mut self, _: Point) {}
    fn took(&mut self, _: &Item, _: &Item) -> bool {
        true
    }
    fn close(&mut self, _: &Item) {}
}

/// Says this to every question, and lets the app know that one was asked.
pub(super) struct Person {
    says: Answer,
    stops: bool,
    asked: Vec<Prompt>,
    knows: Rc<Cell<bool>>,
    /// What waits for a "send it", if you speak.
    waits: Option<Option<Draft>>,
}
impl Approver for Person {
    fn waiting(&mut self) -> Option<&mut Option<Draft>> {
        self.waits.as_mut()
    }
    fn ask(&mut self, prompt: &Prompt, control: &Control, _: u64) -> Answer {
        self.asked.push(prompt.clone());
        self.knows.set(true);
        if self.stops {
            control.stop();
        }
        self.says
    }
}

pub(super) struct Run {
    pub outcome: Outcome,
    pub chats: Chats,
    asked: Vec<Prompt>,
    /// What the model was asked to find.
    pub picked: usize,
    /// How often it made a plan for more than this page.
    planned: usize,
    waits: Option<Option<Draft>>,
}
pub(super) fn run_with(steps: &[Step], chats: Chats, says: Answer, mode: Mode, stops: bool) -> Run {
    run_picking(Pick::Look, steps, chats, says, mode, stops)
}
/// The model always chooses this.
pub(super) fn run_picking(
    pick: Pick,
    steps: &[Step],
    chats: Chats,
    says: Answer,
    mode: Mode,
    stops: bool,
) -> Run {
    run_waiting(None, pick, steps, chats, says, mode, stops)
}
fn run_waiting(
    waits: Option<Option<Draft>>,
    pick: Pick,
    steps: &[Step],
    chats: Chats,
    says: Answer,
    mode: Mode,
    stops: bool,
) -> Run {
    let request = match steps {
        [Step::Message(said)] => said,
        _ => "do it",
    };
    let mut world = World::new(&[pick]);
    world.mind.steps = steps.to_vec();
    world.mind.nowhere = true;
    let mut chats = chats;
    let mut person = Person {
        says,
        stops,
        asked: vec![],
        knows: chats.asked.clone(),
        waits,
    };
    let control = Control::new();
    if matches!(person.waits, Some(Some(_))) {
        // That was another task.
        control.start();
    }
    let epoch = control.start();
    let policy = Mutex::new(Policy::new(mode));
    let mut journal = Journal::open(&world.log.path().join("log")).unwrap();
    let outcome = run_task(
        request,
        &mut world.mind,
        &mut chats,
        &mut person,
        &policy,
        &control,
        epoch,
        &mut journal,
    );
    Run {
        outcome,
        chats,
        asked: person.asked,
        picked: world.mind.asked.len(),
        planned: world.mind.planned,
        waits: person.waits,
    }
}
/// You say this, and `waits` is what was written before. Every question gets a no.
fn say(waits: Option<Draft>, steps: &[Step], chats: Chats) -> Run {
    run_waiting(
        Some(waits),
        Pick::Look,
        steps,
        chats,
        Answer::No,
        Mode::Auto,
        false,
    )
}
fn message(said: &str) -> Step {
    Step::Message(said.into())
}
fn run(request: &str, chats: Chats) -> Run {
    run_with(
        &[Step::Message(request.into())],
        chats,
        Answer::Once,
        Mode::Auto,
        false,
    )
}
pub(super) fn app() -> Chats {
    Chats {
        rows: vec!["ozan · see you", "Kerem Aydin · hi", "Kerem Yildiz · ok"],
        has_search: true,
        has_button: true,
        slow: 2,
        window: "Chats",
        ..Chats::default()
    }
}
fn sent(run: &Run) -> Vec<(&str, &str)> {
    run.chats
        .sent
        .iter()
        .map(|(who, text)| (*who, &text[..]))
        .collect()
}
fn why(run: &Run) -> &str {
    match &run.outcome {
        Outcome::Stuck(why) => why,
        other => panic!("{other:?}"),
    }
}

#[test]
fn writes_to_someone_and_asks_before_it_is_sent() {
    let run = run("text ozan \"hey\"", app());
    assert_eq!(run.outcome, Outcome::Done("send \"hey\" to ozan in Chats".into()));
    assert_eq!(sent(&run), [("ozan", "hey")]);
    let [asked] = &run.asked[..] else {
        panic!("{:?}", run.asked)
    };
    assert_eq!(asked.action, "send \"hey\" to ozan in Chats");
    assert!(!asked.can_allow_for_task);
    assert!(asked.can_say_yes);
    assert_eq!(run.picked, 0, "no model decides who gets it");
}

#[test]
fn nothing_is_sent_without_a_yes_in_any_mode() {
    let message = [Step::Message("text ozan \"hey\"".into())];
    for mode in [Mode::Auto, Mode::Full] {
        let run = run_with(&message, app(), Answer::No, mode, false);
        assert!(matches!(run.outcome, Outcome::Declined(_)), "{:?}", run.outcome);
        assert_eq!((sent(&run), run.asked.len()), (vec![], 1));
        assert_eq!(run.chats.draft, "hey", "it is still there to look at");
    }
    let run = run_with(&message, app(), Answer::Once, Mode::Auto, true);
    assert_eq!(run.outcome, Outcome::Stopped);
    assert_eq!(sent(&run), []);
}

#[test]
fn return_sends_it_if_there_is_no_button() {
    let run = run(
        "text ozan \"hey\"",
        Chats {
            has_button: false,
            ..app()
        },
    );
    assert_eq!(sent(&run), [("ozan", "hey")]);
    assert_eq!(run.asked.len(), 1);
}

#[test]
fn the_open_chat_needs_no_click() {
    let chats = Chats {
        open: Some("Ozan Kaya"),
        rows: vec!["Ozan Demir · ok", "Ozan Kaya · hi"],
        ..app()
    };
    let run = run("tell ozan that I'm late", chats);
    assert_eq!(sent(&run), [("Ozan Kaya", "I'm late")]);
}

#[test]
fn asks_back_if_there_are_two() {
    let rows = vec![
        "user-profile-picture Kerem Aydin · hi",
        "user-profile-picture Kerem Yildiz · ok",
    ];
    let with_pictures = run("text kerem \"hey\"", Chats { rows, ..app() });
    let plain = "I found more than one: \"Kerem Aydin · hi\" and \"Kerem Yildiz · ok\". Say the whole name, or open the right chat first.";
    assert_eq!(why(&with_pictures), plain);
    let run = run("text kerem \"hey\"", app());
    assert_eq!(
        why(&run),
        "I found more than one: \"Kerem Aydin · hi\" and \"Kerem Yildiz · ok\". Say the whole name, or open the right chat first."
    );
    assert_eq!(run.chats.acts, []);
}

#[test]
fn looks_further_down_the_list_first() {
    let chats = Chats {
        rows: vec!["Tomas · hi", "Ada · ok"],
        below: vec!["Tom Baker · see you", "Kerem Aydin · hi"],
        ..app()
    };
    let run = run("text tom baker \"hey\"", chats);
    assert_eq!(sent(&run), [("Tom Baker", "hey")]);
    assert_eq!(run.chats.searched, "", "nothing had to be typed for that");
}

#[test]
fn looks_for_someone_who_is_not_on_the_list() {
    let run = run(
        "text tom baker \"hey\"",
        Chats {
            hidden: vec!["Tom Baker"],
            ..app()
        },
    );
    assert_eq!(sent(&run), [("Tom Baker", "hey")]);
    let nobody = self::run("text sam \"hey\"", app());
    assert!(
        why(&nobody).starts_with("I found no chat with \"sam\""),
        "{}",
        why(&nobody)
    );
    assert_eq!((nobody.chats.draft.as_str(), nobody.asked.len()), ("", 0));
}

#[test]
fn says_so_if_it_cannot_tell_whose_chat_this_is() {
    let run = run(
        "text ozan \"hey\"",
        Chats {
            opens: Some("ukaya_99"),
            ..app()
        },
    );
    let [asked] = &run.asked[..] else {
        panic!("{:?}", run.asked)
    };
    assert_eq!(asked.action, "send \"hey\" to ukaya_99 in Chats");
    assert!(
        !asked.can_say_yes
            && asked
                .reason
                .contains("could not check that this chat is with ozan"),
        "{}",
        asked.reason
    );
}

#[test]
fn a_chat_that_does_not_open_gets_nothing() {
    let run = run(
        "text ozan \"hey\"",
        Chats {
            open: Some("Lea"),
            slow: 100_000,
            ..app()
        },
    );
    assert_eq!(why(&run), "The chat with ozan did not open.");
    assert_eq!((run.chats.draft.as_str(), run.asked.len()), ("", 0));
}

#[test]
fn leaves_alone_what_you_began_to_write() {
    let chats = Chats {
        open: Some("Ozan"),
        draft: "I wanted to".into(),
        ..app()
    };
    let run = run("text ozan \"hey\"", chats);
    assert_eq!(
        why(&run),
        "You have already begun to write in this chat, so I left it as it is."
    );
    assert_eq!(run.chats.draft, "I wanted to");
    assert_eq!(sent(&run), []);
}

#[test]
fn a_yes_is_only_for_this_chat() {
    let run = run(
        "text ozan \"hey\"",
        Chats {
            then_open: Some("Lea"),
            ..app()
        },
    );
    assert_eq!(
        why(&run),
        "The chat changed while I asked you, so I sent nothing."
    );
    assert_eq!(sent(&run), []);
}

#[test]
fn tells_if_it_was_not_sent() {
    let run = run(
        "text ozan \"hey\"",
        Chats {
            is_offline: true,
            ..app()
        },
    );
    assert_eq!(
        why(&run),
        "I pressed send, but the message is still there. Please check it."
    );
}

#[test]
fn goes_where_the_chats_are() {
    let chats = Chats {
        rows: vec![],
        has_search: false,
        after_opening: vec!["ozan · see you"],
        ..app()
    };
    let run = run("text ozan \"hey\" on instagram", chats);
    assert_eq!(
        run.chats.acts[0],
        Action::OpenSite("https://www.instagram.com/direct/inbox/".into())
    );
    assert_eq!(sent(&run), [("ozan", "hey")]);
}

#[test]
fn what_may_be_something_else_is_tried_as_that() {
    let run = run("message Broken lamp", app());
    assert_eq!(run.outcome, Outcome::NotFound("message Broken lamp".into()));
    assert!(run.picked > 0);
    assert_eq!(run.chats.acts, []);
}

#[test]
fn opens_a_website_only_if_it_is_not_there_yet() {
    let site = [Step::Site("instagram".into())];
    let open = |more: Vec<(&'static str, &'static str, bool)>| {
        let run = run_with(&site, Chats { more, ..app() }, Answer::No, Mode::Auto, false);
        assert_eq!(run.asked, []);
        (run.outcome, run.chats.acts)
    };
    let address = Action::OpenSite("https://www.instagram.com/".into());
    let opened = || Outcome::Done("open www.instagram.com".into());
    assert_eq!(open(vec![]), (opened(), vec![address.clone()]));
    // In a text it is only a word.
    assert_eq!(
        open(vec![("Instagram", "text", false)]),
        (opened(), vec![address])
    );
    let click = |y: f64| click((945.0, y), 1);
    let (outcome, acts) = open(vec![
        ("Mail", "tab", true),
        ("(2) Instagram • Chats, off", "tab", true),
    ]);
    assert_eq!(acts, [click(55.0)], "{outcome:?}");
    let (_, acts) = open(vec![("Instagram", "link", false)]);
    assert_eq!(acts, [click(15.0)]);
    let (outcome, acts) = open(vec![("Instagram, on", "tab", true)]);
    assert_eq!(
        (outcome, acts),
        (Outcome::Done("leave \"Instagram\" open".into()), vec![])
    );
}

#[test]
fn a_name_is_only_searched_where_chats_are() {
    let elsewhere = |window| {
        let hidden = vec!["Tom Baker"];
        run(
            "text tom baker \"hey\"",
            Chats {
                window,
                hidden,
                ..app()
            },
        )
    };
    let shop = elsewhere("Lamps");
    assert!(why(&shop).starts_with("I found no chat with"), "{}", why(&shop));
    assert_eq!(shop.chats.acts, [], "nobody else has to know that name");
    for window in ["(2) WhatsApp", "Inbox", "Sohbetler", "Direct messages"] {
        assert_eq!(sent(&elsewhere(window)), [("Tom Baker", "hey")], "{window}");
    }
}

#[test]
fn goes_from_elsewhere_on_the_website_to_the_chats() {
    let at = |window| {
        let after_opening = vec!["ozan · see you"];
        run(
            "text ozan \"hey\"",
            Chats {
                window,
                rows: vec![],
                has_search: false,
                after_opening,
                ..app()
            },
        )
    };
    let run = at("Home • Instagram");
    assert_eq!(
        run.chats.acts[0],
        Action::OpenSite("https://www.instagram.com/direct/inbox/".into())
    );
    assert_eq!(sent(&run), [("ozan", "hey")]);
    // One letter can mean anything.
    assert_eq!(at("Notes on Mac OS X").chats.acts, []);
}

#[test]
fn what_comes_after_a_website_waits_for_it() {
    let steps = [Step::Site("instagram".into()), Step::Do("click ozan".into())];
    let mut world = World::new(&[Pick::Click(1)]);
    world.mind.steps = steps.to_vec();
    let mut chats = Chats {
        rows: vec!["Lamps"],
        after_opening: vec!["ozan"],
        loading: 4,
        ..app()
    };
    let mut person = Person {
        says: Answer::No,
        stops: false,
        asked: vec![],
        knows: Rc::default(),
        waits: None,
    };
    let control = Control::new();
    let epoch = control.start();
    let policy = Mutex::new(Policy::new(Mode::Auto));
    let mut journal = Journal::open(&world.log.path().join("log")).unwrap();
    let request = "open instagram and click ozan";
    run_task(
        request,
        &mut world.mind,
        &mut chats,
        &mut person,
        &policy,
        &control,
        epoch,
        &mut journal,
    );
    assert_eq!(
        chats.acts[1..],
        [click((150.0, 190.0), 1)],
        "not Lamps, which was there before"
    );
}

#[test]
fn the_mac_may_tidy_up_the_text_but_not_change_the_words() {
    let with = |corrects| {
        run(
            "text ozan \"hey, i'm late...\"",
            Chats {
                corrects: Some(corrects),
                ..app()
            },
        )
    };
    let tidied = with(("hey, i'm late...", "Hey, i’m late…"));
    assert_eq!(sent(&tidied), [("ozan", "Hey, i’m late…")]);
    let other = with(("late", "lake"));
    assert_eq!(
        why(&other),
        "The text did not get into the chat, so I sent nothing."
    );
    assert_eq!((other.asked.len(), sent(&other)), (0, vec![]));
}

#[test]
fn a_message_waits_for_what_was_opened_before() {
    let message = "text ozan \"hey\"";
    let steps = [Step::App("Safari".into()), Step::Message(message.into())];
    let chats = || Chats {
        rows: vec!["Lamps"],
        after_opening: vec!["ozan"],
        loading: 4,
        has_search: false,
        ..app()
    };
    let run = run_with(&steps, chats(), Answer::Once, Mode::Auto, false);
    assert_eq!(sent(&run), [("ozan", "hey")], "{:?}", run.outcome);
    // Otherwise it does not.
    assert!(why(&self::run(message, chats())).starts_with("I found no chat"));
}

#[test]
fn a_chat_may_move_while_you_read_the_question() {
    for has_button in [true, false] {
        let run = run(
            "text ozan \"hey\"",
            Chats {
                then_lower: 40.0,
                has_button,
                ..app()
            },
        );
        assert_eq!(sent(&run), [("ozan", "hey")], "{:?}", run.outcome);
    }
}

#[test]
fn exactly_this_name_comes_before_the_open_chat() {
    let chats = Chats {
        open: Some("Ozan Demir"),
        rows: vec!["Ozan Demir", "Ozan"],
        ..app()
    };
    let run = run("text ozan \"hey\"", chats);
    assert_eq!(sent(&run), [("Ozan", "hey")], "{:?}", run.outcome);
}

#[test]
fn a_name_on_the_home_page_is_no_chat() {
    // In the feed, a click on it would open their pictures.
    let chats = |window| {
        let (rows, after_opening) = (vec!["ozan"], vec!["Lea", "ozan · see you"]);
        Chats {
            window,
            rows,
            after_opening,
            replaces: true,
            loading: 4,
            has_search: false,
            ..app()
        }
    };
    let inbox = Action::OpenSite("https://www.instagram.com/direct/inbox/".into());
    for request in ["text ozan \"hey\"", "text ozan \"hey\" on instagram"] {
        let run = run(request, chats("Home • Instagram"));
        assert_eq!(
            run.chats.acts[..2],
            [inbox.clone(), click((150.0, 190.0), 1)],
            "{request}"
        );
        assert_eq!(sent(&run), [("ozan", "hey")]);
    }
    // There the first page is already the one with the chats, and a second one would close it.
    let run = run("text ozan \"hey\" on whatsapp", chats("WhatsApp"));
    assert_eq!(run.chats.acts[0], click((150.0, 130.0), 1));
}

#[test]
fn a_name_alone_opens_the_chat() {
    let open = |request: &str| run(request, app());
    assert_eq!(
        open("text ozan").outcome,
        Outcome::Done("open the chat with ozan".into())
    );
    let on = |request: &str, more: Chats| {
        let run = run(
            request,
            Chats {
                address: "https://www.instagram.com/direct/inbox/".into(),
                window: "Inbox",
                ..more
            },
        );
        assert_eq!((sent(&run), run.asked.len()), (vec![], 0), "nothing is written");
        assert_eq!(run.chats.draft, "");
        (run.outcome, run.chats.open)
    };
    let opened = |who: &str| Outcome::Done(format!("open the chat with {who}"));
    assert_eq!(on("text ozan", app()), (opened("ozan"), Some("ozan")));
    assert_eq!(
        on("text ozan on instagram", app()),
        (opened("ozan"), Some("ozan"))
    );
    // Two words can be one name.
    assert_eq!(
        on("text kerem yildiz", app()),
        (opened("Kerem Yildiz"), Some("Kerem Yildiz"))
    );
    let hidden = || Chats {
        hidden: vec!["Tom Baker", "Tom Ford"],
        ..app()
    };
    assert_eq!(
        on("text tom baker", hidden()),
        (opened("Tom Baker"), Some("Tom Baker"))
    );
    // What you began to write stays there, and it is no problem.
    let begun = Chats {
        open: Some("Lea"),
        ..app()
    };
    assert_eq!(on("text ozan", begun).1, Some("ozan"));
}

#[test]
fn a_chat_that_may_be_someone_elses_is_not_called_theirs() {
    let run = run(
        "text ozan",
        Chats {
            address: "https://www.instagram.com/direct/inbox/".into(),
            opens: Some("Lea"),
            ..app()
        },
    );
    assert_eq!(
        why(&run),
        "A chat opened, but I could not check that it is with ozan. Please look at it."
    );
    assert_eq!(run.chats.draft, "");
}

#[test]
fn a_slip_in_the_name_finds_the_right_one() {
    let on = |request: &str, more: Chats| {
        run(
            request,
            Chats {
                rows: vec!["burak · hey", "Kerem Aydin · hi", "lambaalr krali · ok"],
                address: "https://www.instagram.com/direct/inbox/".into(),
                // A stranger with just that name is not who you mean.
                hidden: vec!["burk"],
                ..more
            },
        )
    };
    let opened = |who: &str| Outcome::Done(format!("open the chat with {who}"));
    let burk = on("message burk", app());
    assert_eq!(
        (&burk.outcome, &burk.chats.searched[..]),
        (&opened("burak (you wrote \"burk\")"), "")
    );
    assert_eq!(
        on("message lambalar krali", app()).outcome,
        opened("lambaalr krali (you wrote \"lambalar krali\")")
    );
    let run = on("text burk \"hey\"", app());
    assert_eq!(sent(&run), [("burak", "hey")]);
    assert_eq!(run.asked[0].action, "send \"hey\" to burak in Chats");
    assert!(
        run.asked[0].reason.contains("You wrote \"burk\""),
        "{}",
        run.asked[0].reason
    );
    // If it can be two people, it asks back.
    let both = Chats {
        rows: vec!["burak · hey", "Burt · hi"],
        ..app()
    };
    let both = run_with(
        &[Step::Message("text burk \"hey\"".into())],
        both,
        Answer::Once,
        Mode::Auto,
        false,
    );
    assert_eq!(
        why(&both),
        "There is no \"burk\" here. Did you mean \"burak\" or \"burt\"?"
    );
    assert_eq!(both.chats.draft, "");
}

#[test]
fn writes_to_whoever_the_open_chat_is_with() {
    let open = || Chats {
        open: Some("Lea"),
        ..app()
    };
    let run = run("text him, \"hi\"", open());
    assert_eq!(sent(&run), [("Lea", "hi")]);
    assert_eq!(run.asked[0].action, "send \"hi\" to Lea in Chats");
    let text = |request: &str, chats: Chats| super::writing_tests::run(request, chats);
    assert_eq!(
        why(&text("text him \"hi\"", app())),
        "No chat is open, so I don't know who you mean. Say the name."
    );
    assert_eq!(
        why(&text("text him", open())),
        "What should I write? Say, for example: text him \"hey\"."
    );
}

#[test]
fn the_question_always_says_who_it_is_for() {
    let asked = |above: &[(&'static str, &'static str)]| {
        let chats = Chats {
            open: Some("Lea"),
            above: above.to_vec(),
            ..app()
        };
        run("text her \"hi\"", chats).asked[0].action.clone()
    };
    let picture = ("user-profile-picture", "link");
    let to = |name: &str| format!("send \"hi\" to {name} in Chats");
    assert_eq!(asked(&[picture, ("Lea Brandt", "link")]), to("Lea Brandt"));
    // The name says more than the user name or a button.
    let link = ("Open the profile page of lea.m", "link");
    assert_eq!(
        asked(&[picture, link, ("Lea Brandt", "heading")]),
        to("Lea Brandt")
    );
    assert_eq!(asked(&[picture, link]), to("lea.m"));
    let group = ("Open the details pane of the chat", "link");
    assert_eq!(
        asked(&[group, ("Audio call", "button"), ("Lamps", "heading")]),
        to("Lamps")
    );
    assert_eq!(asked(&[picture]), to("the open chat"));
}

#[test]
fn writes_into_the_open_chat_without_a_model() {
    let written = |request: &str, chats: Chats| {
        let run = run_with(&[Step::Do(request.into())], chats, Answer::No, Mode::Auto, false);
        assert_eq!((sent(&run), run.asked.len()), (vec![], 0), "{request}");
        (run.chats.draft.clone(), run.picked)
    };
    let open = || Chats {
        open: Some("Lea"),
        ..app()
    };
    for request in ["write \"merhaba\"", "write in \"merhaba\"", "write merhaba"] {
        assert_eq!(written(request, open()), ("merhaba".into(), 0), "{request}");
    }
    // That says where it goes, and the model has to find it.
    assert_eq!(written("write merhaba in the search", open()).0, "");
    assert_eq!(written("write \"merhaba\"", app()).0, "");
}

#[test]
fn sends_what_is_written_already() {
    let with = |draft: &str, answer| {
        let chats = Chats {
            open: Some("Lea"),
            draft: draft.into(),
            ..app()
        };
        run_with(
            &[Step::Message("send the message".into())],
            chats,
            answer,
            Mode::Full,
            false,
        )
    };
    let yes = with("merhaba", Answer::Once);
    assert_eq!(sent(&yes), [("Lea", "merhaba")]);
    assert_eq!(yes.asked[0].action, "send \"merhaba\" to Lea in Chats");
    assert_eq!(yes.picked, 0, "no model guesses here");
    let no = with("merhaba", Answer::No);
    assert_eq!((sent(&no), &no.chats.draft[..]), (vec![], "merhaba"));
    assert_eq!(
        why(&with("", Answer::Once)),
        "Nothing is written in this chat yet. Say, for example: text him \"hey\"."
    );
}

#[test]
fn a_form_with_a_button_of_its_own_is_no_chat() {
    let chats = Chats {
        open: Some("Contact us"),
        draft: "The lamp is broken".into(),
        has_button: false,
        more: vec![("Send", "button", false)],
        ..app()
    };
    let run = run_with(
        &[Step::Message("send it".into())],
        chats,
        Answer::Once,
        Mode::Auto,
        false,
    );
    // Return is no way to send a form, but the button is, and you said yes to that.
    let return_key = |act: &Action| matches!(act, Action::Keypress(_));
    assert!(!run.chats.acts.iter().any(return_key));
    let asked: Vec<&str> = run.asked.iter().map(|asked| asked.action.as_str()).collect();
    assert_eq!(asked, ["click \"Send\" in Chats"]);
}

#[test]
fn the_button_may_come_or_go_while_you_read_the_question() {
    let chats = Chats {
        has_button: false,
        button_later: true,
        ..app()
    };
    let run = run("text ozan \"hey\"", chats);
    assert_eq!(sent(&run), [("ozan", "hey")]);
}

#[test]
fn finds_someone_who_is_only_in_messages() {
    let on = |matches: Vec<&'static str>| {
        let chats = Chats {
            opens: matches[0].starts_with("marta").then_some("berk"),
            address: "https://www.instagram.com/direct/inbox/".into(),
            has_search: true,
            hidden: vec!["🎉 berk_y, lea.m", "berk 9 matched messages"],
            matches,
            ..app()
        };
        run("text berk", chats)
    };
    let found = on(vec!["lea.m · berk said hi", "berk_y · see you", "berk_y · ok"]);
    assert_eq!(found.outcome, Outcome::Done("open the chat with berk_y".into()));
    assert_eq!(found.chats.open, Some("berk_y"));
    // All of these are from the chat with Berk, whoever wrote them.
    let other = on(vec!["marta.k · see you", "marta.k · ok"]);
    assert_eq!(other.outcome, Outcome::Done("open the chat with berk".into()));
}

#[test]
fn a_text_without_quotes_works_where_the_chats_are() {
    let at = |address: &str| {
        run(
            "text tom good morning",
            Chats {
                address: address.into(),
                window: "Home",
                hidden: vec!["Tom Baker"],
                ..app()
            },
        )
    };
    let run = at("https://www.instagram.com/direct/inbox/");
    assert_eq!(sent(&run), [("Tom Baker", "good morning")], "{:?}", run.outcome);
    // On other pages it can mean anything.
    let run = at("https://example.com/");
    assert_eq!(run.outcome, Outcome::NotFound("text tom good morning".into()));
    assert_eq!(run.chats.acts, []);
}

#[test]
fn a_row_that_does_nothing_gets_a_click_of_the_mouse() {
    let deaf = Chats {
        needs_mouse: true,
        ..app()
    };
    let run_ = run("text ozan \"hey\"", deaf);
    assert_eq!((sent(&run_), run_.chats.by_mouse), (vec![("ozan", "hey")], 1));
    // One that opens slowly is not clicked again, and neither is one that opened something else.
    let slow = Chats { slow: 3, ..app() };
    assert_eq!(run("text ozan \"hey\"", slow).chats.by_mouse, 0);
    let other = Chats {
        opens: Some("kerem"),
        ..app()
    };
    assert_eq!(run("text ozan \"hey\"", other).chats.by_mouse, 0);
}

#[test]
fn a_vague_message_needs_a_place_with_chats() {
    let letter = Chats {
        window: "Letter",
        ..app()
    };
    let run_ = run("write hi to ozan", letter);
    assert_eq!(run_.outcome, Outcome::NotFound("write hi to ozan".into()));
    assert_eq!(run_.chats.acts, []);
    assert_eq!(sent(&run("write hi to ozan", app())), [("ozan", "hi")]);
}

#[test]
fn a_search_may_move_when_the_cursor_gets_there() {
    let run = run(
        "text tom baker \"hey\"",
        Chats {
            hidden: vec!["Tom Baker"],
            search_moves: 30.0,
            ..app()
        },
    );
    assert_eq!(sent(&run), [("Tom Baker", "hey")], "{:?}", run.outcome);
}

#[test]
fn takes_the_link_to_the_chats_if_there_is_one() {
    let chats = |is_dead| Chats {
        window: "Instagram",
        address: "https://www.instagram.com/".into(),
        links: vec![
            ("Reels", "https://www.instagram.com/reels/"),
            ("Nachrichten", "https://www.instagram.com/direct/inbox/"),
        ],
        rows: vec![],
        after_opening: vec!["ozan · see you"],
        has_search: false,
        is_dead,
        ..app()
    };
    let quick = run("text ozan \"hey\"", chats(false));
    assert_eq!(
        quick.chats.acts[0],
        click((645.0, 55.0), 1),
        "no new page has to load"
    );
    assert_eq!(sent(&quick), [("ozan", "hey")], "{:?}", quick.outcome);
    let other_way = run("text ozan \"hey\"", chats(true));
    let inbox = Action::OpenSite("https://www.instagram.com/direct/inbox/".into());
    assert_eq!(other_way.chats.acts[1], inbox);
    assert_eq!(sent(&other_way), [("ozan", "hey")], "{:?}", other_way.outcome);
}

#[test]
fn a_text_you_said_waits_for_send_it() {
    for steps in [
        &[message("text ozan \"hey\"")][..],
        &[Step::App("Chats".into()), message("text ozan \"hey\"")],
    ] {
        let first = say(None, steps, app());
        assert_eq!(
            first.outcome,
            Outcome::Written("I wrote \"hey\" to ozan. Say \"send it\".".into())
        );
        assert_eq!((sent(&first), first.asked.len()), (vec![], 0), "nothing pops up");
        assert_eq!(first.chats.draft, "hey");
        // Those two words are the yes.
        let then = say(first.waits.unwrap(), &[message("send it")], first.chats);
        assert_eq!(
            then.outcome,
            Outcome::Done("send \"hey\" to ozan in Chats".into())
        );
        assert_eq!((sent(&then), then.asked.len()), (vec![("ozan", "hey")], 0));
        assert_eq!(then.waits, Some(None), "it was good for once");
    }
}

#[test]
fn what_you_dictate_into_the_open_chat_waits_too() {
    let open = Chats {
        open: Some("Lea"),
        ..app()
    };
    let first = say(None, &[Step::Do("write merhaba".into())], open);
    assert_eq!(
        first.outcome,
        Outcome::Written("I wrote \"merhaba\" to Lea. Say \"send it\".".into())
    );
    let then = say(first.waits.unwrap(), &[message("send it")], first.chats);
    assert_eq!((sent(&then), then.asked.len()), (vec![("Lea", "merhaba")], 0));
}

#[test]
fn send_it_is_only_a_yes_for_what_was_written() {
    let written = || {
        let run = say(None, &[message("text ozan \"hey\"")], app());
        (run.waits.unwrap().unwrap(), run.chats)
    };
    let send = |waits, chats| say(waits, &[message("send it")], chats);
    // Something else is written there now, or another chat is open.
    let (draft, mut chats) = written();
    chats.draft = "I quit".into();
    let other_text = send(Some(draft), chats);
    let (draft, mut chats) = written();
    chats.open = Some("Kerem Aydin");
    let other_chat = send(Some(draft), chats);
    // That was a while ago, or it was never written by Veronica.
    let (mut draft, chats) = written();
    draft.at = draft.at.before(TO_SEND + Duration::from_secs(1));
    let late = send(Some(draft), chats);
    let (_, chats) = written();
    let yours = send(None, chats);
    for run in [other_text, other_chat, late, yours] {
        assert_eq!((sent(&run), run.asked.len()), (vec![], 1), "{:?}", run.outcome);
        assert!(matches!(run.outcome, Outcome::Declined(_)), "{:?}", run.outcome);
    }
}

#[test]
fn it_only_stops_for_send_it_if_nothing_comes_after() {
    // The next step would leave the chat, so this has to be asked now.
    let steps = [message("text ozan \"hey\""), Step::App("Notes".into())];
    let run = say(None, &steps, app());
    assert_eq!((sent(&run), run.asked.len()), (vec![], 1));
    // You have not seen the text yet when you say this.
    let steps = [Step::Do("write \"hey\"".into()), message("send it")];
    let open = Chats {
        open: Some("Lea"),
        ..app()
    };
    let run = say(None, &steps, open);
    assert_eq!((sent(&run), run.asked.len()), (vec![], 1));
}

#[test]
fn a_chat_it_is_not_sure_of_never_waits_for_send_it() {
    let wrong = Chats {
        opens: Some("ozzy_99"),
        ..app()
    };
    let run = say(None, &[message("text ozan \"hey\"")], wrong);
    assert_eq!((sent(&run), run.asked.len()), (vec![], 1), "{:?}", run.outcome);
    assert!(!run.asked[0].can_say_yes);
}

#[test]
fn if_you_type_it_asks_as_before() {
    let run = run("text ozan \"hey\"", app());
    assert_eq!((sent(&run), run.asked.len()), (vec![("ozan", "hey")], 1));
}

#[test]
fn it_presses_nothing_else_if_there_is_no_such_person() {
    let unknown = || Chats {
        address: "https://www.instagram.com/direct/inbox/".into(),
        more: vec![("Home", "link", true), ("Reels", "link", true)],
        ..app()
    };
    let steps = [message("text Lee Brand hello there")];
    let run = run_with(&steps, unknown(), Answer::Once, Mode::Full, false);
    assert!(
        why(&run).starts_with("I found no chat with \"Lee"),
        "{:?}",
        run.outcome
    );
    assert_eq!(run.planned, 0);
}
