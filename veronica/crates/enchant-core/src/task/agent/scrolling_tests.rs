use super::tests::World;
use super::writing_tests::thing;
use super::*;
use crate::action::Way;
use crate::models::beyond::Whole;
use crate::safety::policy::Mode;

/// How much of the page you can see.
const HIGH: f64 = 800.0;
const WIDE: f64 = 1000.0;

/// A page that is longer than its window, and may have a list beside it that scrolls on its own.
#[derive(Default)]
struct Tall {
    /// Where they are if nothing is scrolled.
    items: Vec<Item>,
    /// How far down the page is, and the list, which is all that begins left of this.
    page: f64,
    list: f64,
    list_ends: f64,
    /// These come when you get to the end, each after so many looks.
    loads: VecDeque<Vec<Item>>,
    slow: usize,
    waits: usize,
    /// It only knows what you can see, and what is this close to that.
    is_blind: bool,
    near: f64,
    /// The page is there after so many looks.
    arrives: usize,
    moved: (f64, f64),
    acts: Vec<Action>,
    clicked: Vec<String>,
    /// Stop is pressed after so many acts.
    stops: Option<usize>,
}

impl Tall {
    fn new(items: Vec<Item>) -> Self {
        Self {
            items,
            ..Self::default()
        }
    }
    fn is_in_list(&self, item: &Item) -> bool {
        item.frame.x < self.list_ends
    }
    fn end(&self, in_list: bool) -> f64 {
        let part = self.items.iter().filter(|item| self.is_in_list(item) == in_list);
        let bottom = part
            .map(|item| item.frame.y + item.frame.height)
            .fold(0.0, f64::max);
        (bottom - HIGH).max(0.0)
    }
    /// Everything, where it is now.
    fn all(&self) -> Vec<Item> {
        let mut items = self.items.clone();
        for (id, item) in items.iter_mut().enumerate() {
            let is_in_list = self.is_in_list(item);
            item.id = id;
            item.frame.y -= if is_in_list { self.list } else { self.page };
        }
        items
    }
    fn load(&mut self) {
        if self.page < self.end(false) || self.loads.is_empty() {
            return;
        }
        if self.waits > 0 {
            self.waits -= 1;
            return;
        }
        self.items.extend(self.loads.pop_front().unwrap());
        self.waits = self.slow;
    }
    fn is_shown(item: &Item) -> bool {
        (0.0..HIGH).contains(&item.frame.middle().1)
    }
    fn view_of(items: Vec<Item>) -> View {
        View {
            app_name: "Browser".into(),
            window: "Page".into(),
            items,
            ..View::default()
        }
    }
}

impl Body for Tall {
    fn has_app(&self, name: &str) -> bool {
        name == "Safari"
    }
    fn view(&mut self) -> Result<View, String> {
        self.arrives = self.arrives.saturating_sub(1);
        self.load();
        let mut items = self.all();
        items.retain(Self::is_shown);
        if self.arrives > 0 {
            items.clear();
        }
        Ok(Self::view_of(items))
    }
    fn whole(&mut self) -> Option<Whole> {
        self.load();
        let mut items = self.all();
        if self.is_blind {
            let near = -self.near..HIGH + self.near;
            items.retain(|item| near.contains(&item.frame.middle().1));
        }
        if self.arrives > 0 {
            items.clear();
        }
        Some(Whole {
            view: Self::view_of(items),
            shown: Rect {
                x: 0.0,
                y: 0.0,
                width: WIDE,
                height: HIGH,
            },
        })
    }
    fn moved(&mut self) -> (f64, f64) {
        self.moved
    }
    fn target(&mut self, _: &Action, expected: Option<&Item>) -> Option<Target> {
        if let Some(item) = expected {
            let now = &self.all()[item.id];
            assert_eq!(
                (&now.name, now.frame),
                (&item.name, item.frame),
                "it is still there"
            );
        }
        Some(Target {
            app_name: Some("Browser".into()),
            role: expected.map(|item| item.kind.clone()),
            label: expected.map(|item| item.name.clone()),
            ..Target::default()
        })
    }
    fn act(&mut self, action: &Action, control: &Control, _: u64) -> Result<(), String> {
        self.acts.push(action.clone());
        if self.stops.is_some_and(|after| self.acts.len() >= after) {
            control.stop();
        }
        let is_there = self.arrives == 0;
        match action {
            Action::Scroll { at, dy, .. } => {
                let in_list = at.x < self.list_ends;
                let end = self.end(in_list);
                let place = if in_list { &mut self.list } else { &mut self.page };
                let next = if is_there {
                    (*place + dy).clamp(0.0, end)
                } else {
                    *place
                };
                self.moved = (0.0, next - replace(place, next));
            }
            Action::Show { id } => {
                let item = self.items[*id].clone();
                let in_list = self.is_in_list(&item);
                let next = (item.frame.middle().1 - HIGH / 2.0).clamp(0.0, self.end(in_list));
                let place = if in_list { &mut self.list } else { &mut self.page };
                self.moved = (0.0, next - replace(place, next));
            }
            Action::Click { at, .. } => {
                let all = self.all();
                let hit = all.iter().rfind(|item| item.covers((at.x, at.y)));
                self.clicked.push(hit.expect("something is there").name.clone());
            }
            other => return Err(format!("{other:?}")),
        }
        Ok(())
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
    fn took(&mut self, _: &Item, _: &Item) -> bool {
        true
    }
    fn close(&mut self, _: &Item) {}
}

struct Person {
    says: Answer,
    asked: Vec<String>,
}
impl Approver for Person {
    fn ask(&mut self, prompt: &Prompt, _: &Control, _: u64) -> Answer {
        self.asked.push(prompt.action.clone());
        self.says
    }
}

struct Run {
    outcome: Outcome,
    page: Tall,
    asked: Vec<String>,
    /// What the model had to choose from, each time.
    picked_from: Vec<Vec<String>>,
}

/// Does these one after the other. "Do" before a text means that it is for something on the screen.
fn run_with(orders: &[&str], page: Tall, picks: &[Pick], mode: Mode, says: Answer) -> Run {
    run_sure(1.0, orders, page, picks, mode, says)
}
/// The same with a model that is so sure of what it picks.
fn run_sure(sure: f64, orders: &[&str], page: Tall, picks: &[Pick], mode: Mode, says: Answer) -> Run {
    let mut world = World::new(picks);
    world.mind.sure_of_pick = sure;
    world.mind.steps = orders
        .iter()
        .map(|order| match order.strip_prefix("Do ") {
            Some(what) => Step::Do(what.into()),
            None => Step::Scroll((*order).into()),
        })
        .collect();
    world.mind.nowhere = true;
    let mut page = page;
    let mut person = Person { says, asked: vec![] };
    let control = Control::new();
    let epoch = control.start();
    let mut journal = Journal::open(&world.log.path().join("log")).unwrap();
    let outcome = run_task(
        "do it",
        &mut world.mind,
        &mut page,
        &mut person,
        &Mutex::new(Policy::new(mode)),
        &control,
        epoch,
        &mut journal,
    );
    let names = |view: &View| view.items.iter().map(|item| item.name.clone()).collect();
    Run {
        outcome,
        page,
        asked: person.asked,
        picked_from: world.mind.picked_from.iter().map(names).collect(),
    }
}
fn run(order: &str, page: Tall) -> Run {
    run_with(&[order], page, &[Pick::Look], Mode::Auto, Answer::Once)
}
fn done(what: &str) -> Outcome {
    Outcome::Done(what.into())
}
/// How far each scroll wanted to go, and how long it wanted to take.
fn scrolls(run: &Run) -> Vec<(f64, f64)> {
    let far = |act: &Action| match act {
        Action::Scroll { dy, seconds, .. } => Some((*dy, *seconds)),
        _ => None,
    };
    run.page.acts.iter().filter_map(far).collect()
}

fn text(name: &str, y: f64) -> Item {
    thing(name.into(), "text", (320.0, y, 600.0, 20.0))
}
fn button(name: &str, y: f64) -> Item {
    thing(name.into(), "button", (320.0, y, 160.0, 30.0))
}
/// Sixteen lamps with the same button each, and what comes after them.
fn shop() -> Tall {
    let names = [
        "Red", "Blue", "Green", "Brass", "Oak", "Glass", "Paper", "Steel", "Stone", "Wool", "Clay", "Cork",
        "Linen", "Marble", "Copper", "Bamboo",
    ];
    let mut items = vec![];
    for (i, name) in names.iter().enumerate() {
        let y = 40.0 + 200.0 * i as f64;
        items.push(thing(format!("{name} lamp"), "heading", (320.0, y, 200.0, 24.0)));
        items.push(button("Add to cart", y + 40.0));
    }
    items.push(thing("Reviews".into(), "heading", (320.0, 3400.0, 200.0, 24.0)));
    items.push(text("Lovely light, and it came quickly", 3440.0));
    items.push(button("Contact us", 4000.0));
    Tall::new(items)
}
/// Thirty people on the left, and a chat that is open at its end.
fn chat() -> Tall {
    let mut items = vec![];
    for i in 0..30 {
        let name = if i == 25 {
            "Jale Ek · see you".into()
        } else {
            format!("Person {i} · hi")
        };
        items.push(thing(name, "button", (0.0, 60.0 * i as f64, 300.0, 60.0)));
    }
    for i in 0..50 {
        let name = if i == 7 {
            "The birthday cake was great".into()
        } else {
            format!("Message {i}")
        };
        items.push(text(&name, 60.0 * i as f64));
    }
    let mut page = Tall {
        list_ends: 310.0,
        ..Tall::new(items)
    };
    page.page = page.end(false);
    page
}
fn posts(from: usize, to: usize) -> Vec<Item> {
    let name = |i: usize| {
        if i == 45 {
            "A walk in Izmir".into()
        } else {
            format!("Post {i}")
        }
    };
    (from..to).map(|i| text(&name(i), 300.0 * i as f64)).collect()
}
/// More posts come each time you get to the end.
fn feed() -> Tall {
    Tall {
        loads: (1..8).map(|n| posts(8 * n, 8 * n + 8)).collect(),
        slow: 3,
        ..Tall::new(posts(0, 8))
    }
}

#[test]
fn scrolls_as_far_as_you_say() {
    let run_down = run("scroll down", shop());
    assert_eq!(run_down.outcome, done("scroll down in Browser"));
    assert!(
        (600.0..HIGH).contains(&run_down.page.page),
        "a little of the old page stays"
    );
    let little = run("scroll down a little", shop());
    assert_eq!(little.outcome, done("scroll down a little in Browser"));
    assert_eq!(little.page.page, HIGH * 0.25);
    let two = run("scroll down two pages", shop());
    assert_eq!(two.page.page, 2.0 * run_down.page.page);
    let up = run_with(
        &["scroll down 3 pages", "scroll up"],
        shop(),
        &[],
        Mode::Auto,
        Answer::Once,
    );
    assert_eq!(up.page.page, two.page.page);
    assert_eq!(
        up.outcome,
        done("scroll down 3 pages in Browser, then scroll up in Browser")
    );
}

#[test]
fn slowly_takes_longer() {
    let seconds = |order: &str| scrolls(&run(order, shop()))[0].1;
    let (usual, slow, slowest) = (
        seconds("scroll down"),
        seconds("scroll down slowly"),
        seconds("scroll down very slowly"),
    );
    assert!(
        usual < 0.6 && slow > 3.0 && slowest > slow,
        "{usual} {slow} {slowest}"
    );
    assert!(seconds("scroll down fast") < usual);
    assert!(seconds("scroll down slowly 2 pages") > 1.9 * slow);
}

#[test]
fn goes_to_the_end_and_back() {
    let end = shop().end(false);
    let down = run("scroll to the bottom", shop());
    assert_eq!(
        (down.page.page, down.outcome),
        (end, done("scroll to the bottom in Browser"))
    );
    let up = run(
        "scroll to the top",
        Tall {
            page: 900.0,
            ..shop()
        },
    );
    assert_eq!(up.page.page, 0.0);
    // It is there already, and what comes next can be done.
    let page = Tall { page: end, ..shop() };
    // There are the reviews, one text and that button.
    let orders = ["scroll down", "Do click Contact us"];
    let next = run_with(&orders, page, &[Pick::Click(2)], Mode::Auto, Answer::Once);
    assert_eq!(
        next.outcome,
        done("stay at the bottom, then click \"Contact us\" in Browser")
    );
}

#[test]
fn says_if_there_is_nothing_to_scroll() {
    let short = Tall::new(vec![button("Save", 100.0)]);
    let run = run("scroll down", short);
    assert_eq!(
        run.outcome,
        Outcome::Failed("There is nothing to scroll here.".into())
    );
}

#[test]
fn a_page_that_is_still_loading_is_scrolled_later() {
    let page = Tall {
        arrives: 14,
        ..shop()
    };
    let later = run_with(
        &["scroll down", "scroll down"],
        page,
        &[],
        Mode::Auto,
        Answer::Once,
    );
    assert!(
        matches!(later.outcome, Outcome::Failed(_)),
        "the first one has nothing to wait for"
    );
    let mut page = shop();
    page.items.insert(0, button("Go", 10.0));
    let go = [Pick::Click(0)];
    let run = run_with(
        &["Do click Go", "scroll down"],
        page,
        &go,
        Mode::Auto,
        Answer::Once,
    );
    assert_eq!(
        run.outcome,
        done("click \"Go\" in Browser, then scroll down in Browser")
    );
}

#[test]
fn keeps_scrolling_until_there_is_no_more() {
    let run = run("keep scrolling", feed());
    assert_eq!(run.page.page, run.page.end(false));
    assert_eq!(run.page.items.len(), 64, "it waits for more to load");
    assert!(scrolls(&run)[0].1 > 10.0, "at a pace to read along");
}

#[test]
fn stops_when_you_say_so() {
    let run = run(
        "keep scrolling",
        Tall {
            stops: Some(2),
            ..feed()
        },
    );
    assert_eq!((run.outcome, run.page.acts.len()), (Outcome::Stopped, 2));
    let run = super::scrolling_tests::run(
        "scroll until you see a unicorn",
        Tall {
            stops: Some(2),
            ..feed()
        },
    );
    assert_eq!((run.outcome, run.page.acts.len()), (Outcome::Stopped, 2));
}

#[test]
fn scrolls_until_something_shows() {
    for order in [
        "scroll until you see the reviews",
        "scroll to the reviews",
        "scroll down till reviews show up",
    ] {
        let run = run(order, shop());
        assert_eq!(run.outcome, done("scroll to \"Reviews\" in Browser"), "{order}");
        assert_eq!(run.page.page, 3412.0 - 400.0);
        assert_eq!(run.page.acts.len(), 1, "it knows where that is");
    }
    let slowly = run("scroll slowly until you see the reviews", shop());
    assert_eq!(slowly.outcome, done("scroll to \"Reviews\" in Browser"));
    assert_eq!(scrolls(&slowly).len(), 1, "one long glide");
    assert!(scrolls(&slowly)[0].1 > 8.0);
}

#[test]
fn what_you_can_see_already_needs_no_scrolling() {
    let run = run("scroll until you see the red lamp", shop());
    assert_eq!(run.outcome, done("see \"Red lamp\" in Browser"));
    assert_eq!(run.page.acts, []);
}

#[test]
fn scrolls_until_it_was_loaded() {
    let run = run("scroll till you see a walk in izmir", feed());
    assert_eq!(run.outcome, done("scroll to \"A walk in Izmir\" in Browser"));
    assert_eq!(run.page.items.len(), 48, "and no further");
}

#[test]
fn finds_it_if_only_what_you_see_is_known() {
    let page = Tall {
        is_blind: true,
        ..shop()
    };
    let run = run("scroll until you see the clay lamp", page);
    let Outcome::Done(did) = &run.outcome else {
        panic!("{:?}", run.outcome)
    };
    assert!(did.contains("\"Clay lamp\""), "{did}");
    let is_shown = |name: &str| {
        run.page
            .all()
            .iter()
            .any(|item| item.name == name && Tall::is_shown(item))
    };
    assert!(is_shown("Clay lamp"));
}

#[test]
fn says_what_it_did_not_see() {
    let run = run("scroll down until you see a unicorn", shop());
    let why = "I scrolled down to the end and did not see \"a unicorn\".";
    assert_eq!(run.outcome, Outcome::NotFound(why.into()));
    // It is further up, and you said down.
    let run = super::scrolling_tests::run("scroll down until you see the birthday cake", chat());
    assert!(matches!(run.outcome, Outcome::NotFound(_)), "{:?}", run.outcome);
}

#[test]
fn the_list_and_the_chat_scroll_on_their_own() {
    let run = run("scroll up", chat());
    assert_eq!(run.page.list, 0.0);
    assert!(run.page.page < chat().page);
    for order in ["scroll the list down", "scroll down on the left"] {
        let run = super::scrolling_tests::run(order, chat());
        assert!(run.page.list > 0.0, "{order}");
        assert_eq!(run.page.page, chat().page, "{order}");
    }
    let cake = super::scrolling_tests::run("scroll up until you see the birthday cake", chat());
    assert_eq!(
        cake.outcome,
        done("scroll to \"The birthday cake was great\" in Browser")
    );
    // No way was said, and the chat can only go up.
    let any = super::scrolling_tests::run("scroll slowly in the chat", chat());
    assert!(any.page.page < chat().page);
}

#[test]
fn scrolls_where_something_is() {
    let at = |order: &str| {
        let run = run(order, chat());
        (run.page.list > 0.0, run.page.page < chat().page)
    };
    assert_eq!(
        at("scroll down at person 3"),
        (false, false),
        "nobody says it like that"
    );
    assert_eq!(at("scroll down in the person 3"), (true, false));
    assert_eq!(at("scroll up in the message 45"), (false, true));
    assert_eq!(
        at("scroll up in the nowhere"),
        (false, true),
        "then it is about the largest part"
    );
}

#[test]
fn more_goes_on_the_same_way() {
    let orders = ["scroll down 3 pages", "scroll up a little", "scroll a bit more"];
    let run = run_with(&orders, shop(), &[], Mode::Auto, Answer::Once);
    let far: Vec<f64> = scrolls(&run).iter().map(|(dy, _)| *dy).collect();
    assert_eq!(far[1..], [-200.0, -200.0]);
}

#[test]
fn asks_once_for_one_order() {
    let run = run_with(&["keep scrolling"], feed(), &[], Mode::Ask, Answer::Once);
    assert!(matches!(run.outcome, Outcome::Done(_)));
    assert_eq!(run.asked, ["scroll down in Browser"]);
    let no = run_with(&["scroll down"], shop(), &[], Mode::Ask, Answer::No);
    assert_eq!(
        (no.outcome, no.page.page),
        (Outcome::Declined("scroll down in Browser".into()), 0.0)
    );
}

#[test]
fn something_out_of_sight_is_brought_up_and_used() {
    let run = run_with(
        &["Do click contact us"],
        shop(),
        &[Pick::Look],
        Mode::Auto,
        Answer::Once,
    );
    assert_eq!(run.page.clicked, ["Contact us"]);
    assert_eq!(run.outcome, done("click \"Contact us\" in Browser"));
    // All of these buttons are called "Add to cart", so what is beside them tells which one it is.
    let run = run_with(
        &["Do add the oak lamp to the cart"],
        shop(),
        &[Pick::Look],
        Mode::Auto,
        Answer::Once,
    );
    assert_eq!(run.page.clicked, ["Add to cart"]);
    let Some(Action::Click { at, .. }) = run.page.acts.last() else {
        panic!("{:?}", run.page.acts)
    };
    let all = run.page.all();
    let oak = all.iter().find(|item| item.name == "Oak lamp").unwrap();
    assert!(
        (oak.frame.y..oak.frame.y + 90.0).contains(&at.y),
        "{at:?} is not at {:?}",
        oak.frame
    );
}

#[test]
fn only_one_has_all_your_words() {
    // This model would not choose anything, and it does not have to.
    let run = run_with(
        &["Do open the chat with jale ek"],
        chat(),
        &[Pick::Look],
        Mode::Auto,
        Answer::Once,
    );
    assert_eq!(run.page.clicked, ["Jale Ek · see you"]);
    assert!(run.picked_from.is_empty());
    let page = Tall::new(vec![button("Garden party", 100.0), button("Ben's list", 200.0)]);
    let run = run_with(
        &["Do open the list of ben"],
        page,
        &[Pick::Look],
        Mode::Auto,
        Answer::Once,
    );
    assert_eq!(run.page.clicked, ["Ben's list"], "also if you can see it");
}

#[test]
fn looks_further_up_as_well() {
    // Such a list only knows a little more than you can see, and it is at its end.
    let mut page = Tall {
        is_blind: true,
        near: 320.0,
        ..Tall::new(posts(0, 14))
    };
    page.items[3] = button("Ferry times", 900.0);
    page.page = page.end(false);
    let run = run_with(
        &["Do open the ferry times"],
        page,
        &[Pick::Look],
        Mode::Auto,
        Answer::Once,
    );
    assert_eq!(run.page.clicked, ["Ferry times"], "{:?}", run.outcome);
}

#[test]
fn does_not_try_everywhere_if_it_is_at_the_end() {
    let mut page = shop();
    page.page = page.end(false);
    let run = run("scroll to the bottom", page);
    assert_eq!(run.outcome, done("stay at the bottom"));
    assert_eq!(run.page.acts.len(), 1, "something could still load there");
}

#[test]
fn a_model_that_is_not_sure_does_not_choose_for_you() {
    let two = |sure: f64, order: &str| {
        let page = Tall::new(vec![
            button("Jale Ek", 100.0),
            button("Jale Berg", 200.0),
            button("Ben", 300.0),
        ]);
        run_sure(sure, &[order], page, &[Pick::Click(0)], Mode::Auto, Answer::Once)
    };
    let run = two(0.6, "Do open jale");
    let why = "I found more than one: \"Jale Ek\" and \"Jale Berg\". Say more of the name.";
    assert_eq!((run.outcome, run.page.acts), (Outcome::Stuck(why.into()), vec![]));
    assert_eq!(
        two(0.95, "Do open jale").page.clicked,
        ["Jale Ek"],
        "it knows why"
    );
    assert_eq!(
        two(0.6, "Do open the upper one").page.clicked,
        ["Jale Ek"],
        "your words fit no name"
    );
}

#[test]
fn asks_back_if_several_have_all_your_words() {
    let two = |y: f64| {
        let mut page = chat();
        for (i, name) in ["Jale Arslan · ok", "Jale Demir · hi"].iter().enumerate() {
            page.items.push(thing(
                (*name).into(),
                "button",
                (0.0, y + 60.0 * i as f64, 300.0, 60.0),
            ));
        }
        run_with(&["Do open jale"], page, &[Pick::Look], Mode::Auto, Answer::Once)
    };
    let run = two(1900.0);
    let Outcome::Stuck(why) = &run.outcome else {
        panic!("{:?}", run.outcome)
    };
    assert_eq!(
        why,
        "I found more than one: \"Jale Ek · see you\", \"Jale Arslan · ok\" and \"Jale Demir · hi\". Say more \
         of the name."
    );
    assert_eq!(run.page.acts, []);
}

#[test]
fn does_not_leave_what_you_can_see() {
    let run = run_with(
        &["Do open the red lamp"],
        shop(),
        &[Pick::Click(0)],
        Mode::Auto,
        Answer::Once,
    );
    assert_eq!(
        (run.page.clicked, run.page.page),
        (vec!["Red lamp".to_owned()], 0.0)
    );
}

#[test]
fn the_model_chooses_from_what_is_out_of_sight() {
    // None of your words are on the page.
    let mut page = shop();
    page.items.push(button("Newsletter", 4400.0));
    let request = ["Do stop the weekly mails"];
    let asked = run_with(&request, shop(), &[Pick::Look], Mode::Auto, Answer::Once);
    assert!(matches!(asked.outcome, Outcome::NotFound(_)));
    assert_eq!(asked.page.page, 0.0, "it comes back");
    assert!(asked.picked_from.len() > 1, "it asked about what is out of sight");
    let lists = run_with(&request, page, &[Pick::Look], Mode::Auto, Answer::Once).picked_from;
    let (which, list) = lists
        .iter()
        .enumerate()
        .find(|(_, list)| list.contains(&"Newsletter".into()))
        .expect("it is on one of the lists");
    let mut picks = vec![Pick::Look; which];
    picks.push(Pick::Click(
        list.iter().position(|name| name == "Newsletter").unwrap(),
    ));
    let mut page = shop();
    page.items.push(button("Newsletter", 4400.0));
    let found = run_with(&request, page, &picks, Mode::Auto, Answer::Once);
    assert_eq!(found.page.clicked, ["Newsletter"]);
    assert!(found.page.page > 3000.0);
}

#[test]
fn looks_at_what_loads_only_further_down() {
    let lists = run_with(
        &["Do buy a boat"],
        feed(),
        &[Pick::Look],
        Mode::Auto,
        Answer::Once,
    );
    // Plain texts are nothing to click.
    assert_eq!(lists.page.page, 0.0);
    let mut page = feed();
    page.loads[1].push(button("Boats", 7000.0));
    let run = run_with(&["Do buy a ship"], page, &[Pick::Look], Mode::Auto, Answer::Once);
    assert!(
        run.picked_from.iter().any(|list| list.contains(&"Boats".into())),
        "{:?}",
        run.picked_from
    );
}

#[test]
fn does_not_scroll_around_if_every_action_needs_your_yes() {
    let run = run_with(&["Do fly away"], shop(), &[Pick::Look], Mode::Ask, Answer::Once);
    assert!(matches!(run.outcome, Outcome::NotFound(_)));
    assert_eq!((run.page.acts.len(), run.asked.len()), (0, 0));
}

#[test]
fn counts_on_below_the_edge_of_the_window() {
    let rows = (0..12).map(|i| {
        thing(
            format!("Letter {i}"),
            "button",
            (320.0, 100.0 * i as f64, 600.0, 100.0),
        )
    });
    let page = Tall::new(rows.collect());
    let run = run_with(
        &["Do open the tenth one"],
        page,
        &[Pick::Look],
        Mode::Auto,
        Answer::Once,
    );
    assert_eq!(run.page.clicked, ["Letter 9"]);
    assert!(run.picked_from.is_empty(), "no model is needed to count");
}

#[test]
fn ways_have_an_opposite() {
    assert_eq!(Way::Up.back(), Way::Down);
    assert_eq!(Way::Left.back(), Way::Right);
}

#[test]
fn more_of_nothing_is_not_guessed() {
    let mut world = World::new(&[const { Pick::Look }; 5]);
    let mut say = |request: &str| {
        let mut person = Person {
            says: Answer::Once,
            asked: vec![],
        };
        let control = Control::new();
        let epoch = control.start();
        let mut journal = Journal::open(&world.log.path().join("log")).unwrap();
        let mut page = shop();
        world.mind.steps = vec![Step::Scroll("scroll down".into())];
        let policy = Mutex::new(Policy::new(Mode::Auto));
        let outcome = run_task(
            request,
            &mut world.mind,
            &mut page,
            &mut person,
            &policy,
            &control,
            epoch,
            &mut journal,
        );
        (outcome, page.acts.len())
    };
    let (outcome, acts) = say("a little more");
    assert_eq!((outcome, acts), (Outcome::Failed("More of what?".into()), 0));
    assert_eq!(say("scroll down").1, 1);
    assert_eq!(say("a little more").1, 1);
    assert_eq!(say("a little more").1, 1);
    let _ = say("open the cart");
    assert_eq!(say("a little more").1, 0, "that was something else");
}
