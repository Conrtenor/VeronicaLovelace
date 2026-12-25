use super::tests::World;
use super::*;
use crate::models::planner::Part as Plan;
use crate::safety::policy::Mode;
use crate::task::long::Sight;

/// An app with files, a page for each of them, and a form for letters.
struct Office {
    files: Vec<(&'static str, &'static str)>,
    page: String,
    to: String,
    text: String,
    /// What it says on the page of this file.
    inside: Vec<(&'static str, &'static str)>,
    /// The field with the cursor.
    cursor: Option<usize>,
    happened: Vec<String>,
    /// Stop is pressed with the click on this, once something happened.
    stop: Option<&'static str>,
    clicks: usize,
    /// The list on the page of a file. Its choices are there while it is open.
    folder: &'static str,
    is_open: bool,
    /// What is written in another app, once that is in front.
    note: Option<String>,
    /// What is there when it is opened.
    draft: &'static str,
    /// The apps that were opened.
    opened: Vec<String>,
}
fn item(id: usize, kind: &str, name: &str, x: f64, y: f64) -> Item {
    Item {
        id,
        kind: kind.into(),
        name: name.into(),
        frame: Rect {
            x,
            y,
            width: 90.0,
            height: 20.0,
        },
        ..Item::default()
    }
}
impl Office {
    fn new(files: &[(&'static str, &'static str)]) -> Self {
        Self {
            files: files.to_vec(),
            page: "Files".into(),
            to: String::new(),
            text: String::new(),
            inside: vec![],
            cursor: None,
            happened: vec![],
            stop: None,
            clicks: 0,
            folder: "",
            is_open: false,
            note: None,
            draft: "",
            opened: vec![],
        }
    }
    fn items(&self) -> Vec<Item> {
        if let Some(note) = &self.note {
            let name = if note.is_empty() {
                "empty".to_owned()
            } else {
                note.clone()
            };
            return vec![item(0, "field", &name, 0.0, 40.0)];
        }
        let part = |id, name| Item {
            aside: true,
            ..item(id, "link", name, 100.0 * id as f64, 0.0)
        };
        let mut all = vec![
            part(0, "Files"),
            part(1, "Letters"),
            item(2, "heading", &self.page, 0.0, 40.0),
        ];
        let written = |name: &str, text: &str| match text {
            "" => format!("{name}, empty"),
            _ => format!("{name}: {text}"),
        };
        match self.page.as_str() {
            "Files" => {
                for (i, (name, about)) in self.files.iter().enumerate() {
                    let y = 80.0 + 30.0 * i as f64;
                    all.push(item(3 + 2 * i, "link", name, 0.0, y));
                    all.push(item(4 + 2 * i, "text", about, 100.0, y));
                }
            }
            "Letters" => {
                all.push(item(3, "field", &written("To", &self.to), 0.0, 80.0));
                all.push(item(4, "field", &written("Text", &self.text), 0.0, 110.0));
                all.push(item(5, "button", "Send", 0.0, 140.0));
            }
            _ => {
                all.push(item(3, "button", "Delete", 0.0, 80.0));
                all.push(item(4, "button", "Star", 100.0, 80.0));
                if !self.folder.is_empty() {
                    all.push(item(6, "popup", &written("Folder", self.folder), 0.0, 160.0));
                    all.push(item(7, "button", "Move", 100.0, 160.0));
                }
                let inside = self.inside.iter().filter(|(name, _)| *name == self.page);
                all.extend(inside.map(|(_, text)| item(5, "text", text, 0.0, 120.0)));
            }
        }
        all
    }
    fn click(&mut self, item: &Item) {
        self.cursor = (item.kind == "field").then_some(item.id);
        self.is_open = item.kind == "popup";
        match item.name.as_str() {
            "Move" => self.happened.push(format!("{} is in {}", self.page, self.folder)),
            "Delete" => {
                self.happened.push(format!("deleted {}", self.page));
                self.files.retain(|(name, _)| *name != self.page);
                self.page = "Files".into();
            }
            "Star" => self.happened.push(format!("starred {}", self.page)),
            "Send" => self.happened.push(format!("sent {}: {}", self.to, self.text)),
            name if item.kind == "link" => self.page = name.into(),
            _ => {}
        }
    }
}
impl Body for Office {
    fn has_app(&self, name: &str) -> bool {
        ["Safari", "Office", "TextEdit"].contains(&name)
    }
    /// Only the last look tells how to get at a thing, so the numbers of this one are not for clicks.
    fn whole(&mut self) -> Option<Whole> {
        let mut view = self.view().ok()?;
        view.items.iter_mut().for_each(|item| item.id += 1000);
        let shown = Rect {
            x: 0.0,
            y: 0.0,
            width: 2000.0,
            height: 2000.0,
        };
        Some(Whole { view, shown })
    }
    fn view(&mut self) -> Result<View, String> {
        Ok(View {
            app_id: "org.example.office".into(),
            app_name: if self.note.is_some() { "TextEdit" } else { "Office" }.into(),
            window: if self.note.is_some() { "Note" } else { "Office" }.into(),
            items: self.items(),
            ..View::default()
        })
    }
    fn picture(&mut self, _: Option<Rect>) -> Result<(Vec<u8>, Rect), String> {
        Ok((
            vec![1],
            Rect {
                x: 0.0,
                y: 0.0,
                width: 500.0,
                height: 500.0,
            },
        ))
    }
    fn looks(&mut self, _: &View) -> Result<Vec<Option<u64>>, String> {
        Ok(vec![])
    }
    fn icon(&mut self, _: usize) -> Result<Vec<u8>, String> {
        Err("no icons".into())
    }
    fn point(&mut self, _: Point) {}
    fn commands(&mut self, _: Option<&Item>) -> Commands {
        Commands {
            settled: true,
            ..Commands::default()
        }
    }
    fn choices(&mut self, _: &Item) -> Vec<Item> {
        assert!(self.is_open);
        ["Home", "Trips"]
            .iter()
            .enumerate()
            .map(|(i, name)| item(50 + i, "option", name, 500.0, 30.0 * i as f64))
            .collect()
    }
    fn today(&self) -> Day {
        Day::after_1970(20_809)
    }
    fn page(&mut self) -> Result<Page, String> {
        Ok(Page::new("Office", "Office", &self.items()))
    }
    fn took(&mut self, _: &Item, _: &Item) -> bool {
        true
    }
    fn close(&mut self, _: &Item) {
        self.is_open = false;
    }
    fn target(&mut self, _: &Action, expected: Option<&Item>) -> Option<Target> {
        let is_there = |item: &Item| {
            self.is_open && item.kind == "option" || self.items().iter().any(|now| now.id == item.id)
        };
        let is_there = expected.is_none_or(is_there);
        is_there.then(|| Target {
            app_id: Some("org.example.office".into()),
            app_name: Some("Office".into()),
            role: expected.map(|item| item.kind.clone()),
            label: expected.map(|item| item.name.clone()),
            ..Target::default()
        })
    }
    fn act(&mut self, action: &Action, control: &Control, _: u64) -> Result<(), String> {
        match action {
            Action::Click { at, .. } => {
                self.clicks += 1;
                if take(&mut self.is_open) {
                    self.folder = if at.y > 30.0 { "Trips" } else { "Home" };
                    return Ok(());
                }
                let all = self.items();
                let hit = all.iter().find(|item| item.frame.middle() == (at.x, at.y));
                let hit = hit.expect("something is there");
                assert!(control.running(), "nothing is clicked after a stop");
                if !self.happened.is_empty() && self.stop == Some(&*hit.name) {
                    control.stop();
                }
                self.click(hit);
            }
            Action::OpenApp(name) => {
                self.opened.push(name.clone());
                self.note = (name == "TextEdit").then(|| self.draft.to_owned());
            }
            Action::Type(text) if self.note.is_some() => {
                assert!(control.running(), "nothing is written after a stop");
                self.happened.push(format!("wrote {text}"));
                self.note = Some(text.clone());
            }
            Action::Type(text) => match self.cursor {
                Some(3) => self.to.clone_from(text),
                Some(4) => self.text.clone_from(text),
                _ => return Err("no cursor".into()),
            },
            _ => {}
        }
        Ok(())
    }
}

struct You {
    says: Answer,
    asked: Vec<Prompt>,
}
impl Approver for You {
    fn ask(&mut self, prompt: &Prompt, _: &Control, _: u64) -> Answer {
        self.asked.push(prompt.clone());
        self.says
    }
}

struct Run {
    outcome: Outcome,
    office: Office,
    asked: Vec<Prompt>,
    planned: usize,
}

/// The model picks this on the first page.
fn run_picked(request: &str, plan: &[Plan], pick: Pick, office: Office) -> Run {
    let mut world = World::new(&[pick]);
    world.mind.steps = vec![Step::Do(request.into())];
    world.mind.plan = plan.to_vec();
    run_world(request, world, office)
}

fn run_across(
    request: &str,
    plan: Vec<Plan>,
    says: Vec<(&'static str, &'static str)>,
    office: Office,
) -> Run {
    // The reader only sees the first.
    run_read_with(request, vec![("large", "Rome")], plan, says, office)
}

/// The page is read, and this is what the reader finds in it.
fn run_read(request: &str, knows: Vec<(&'static str, &'static str)>, office: Office) -> Run {
    run_read_with(request, knows, vec![], vec![], office)
}

fn run_read_with(
    request: &str,
    knows: Vec<(&'static str, &'static str)>,
    plan: Vec<Plan>,
    says: Vec<(&'static str, &'static str)>,
    office: Office,
) -> Run {
    let mut world = World::new(&[Pick::Look]);
    (world.mind.plan, world.mind.says) = (plan, says);
    world.mind.steps = vec![Step::Do(request.into())];
    world.mind.nowhere = true;
    world.mind.knows_from = knows;
    run_world(request, world, office)
}

fn run_world(request: &str, mut world: World, mut office: Office) -> Run {
    let mut you = You {
        says: Answer::Once,
        asked: vec![],
    };
    let control = Control::new();
    let epoch = control.start();
    let policy = Mutex::new(Policy::new(Mode::Auto));
    let mut journal = Journal::open(&world.log.path().join("log")).unwrap();
    let outcome = run_task(
        request,
        &mut world.mind,
        &mut office,
        &mut you,
        &policy,
        &control,
        epoch,
        &mut journal,
    );
    Run {
        outcome,
        office,
        asked: you.asked,
        planned: world.mind.planned,
    }
}

/// The names of the files are put into the steps by the model.
fn run_with(
    request: &str,
    plan: &[Plan],
    says: &[(&'static str, &'static str)],
    office: Office,
    answer: Answer,
    mode: Mode,
) -> Run {
    run_steps(
        request,
        vec![Step::Do(request.into())],
        plan,
        says,
        office,
        answer,
        mode,
    )
}
fn run_steps(
    request: &str,
    steps: Vec<Step>,
    plan: &[Plan],
    says: &[(&'static str, &'static str)],
    mut office: Office,
    answer: Answer,
    mode: Mode,
) -> Run {
    let mut world = World::new(&[Pick::Look]);
    world.mind.plan = plan.to_vec();
    world.mind.says = says.to_vec();
    world.mind.steps = steps;
    world.mind.nowhere = true;
    let mut you = You {
        says: answer,
        asked: vec![],
    };
    let control = Control::new();
    let epoch = control.start();
    let policy = Mutex::new(Policy::new(mode));
    let mut journal = Journal::open(&world.log.path().join("log")).unwrap();
    let outcome = run_task(
        request,
        &mut world.mind,
        &mut office,
        &mut you,
        &policy,
        &control,
        epoch,
        &mut journal,
    );
    Run {
        outcome,
        office,
        asked: you.asked,
        planned: world.mind.planned,
    }
}
fn each(things: &str) -> Plan {
    Plan::Each {
        things: things.into(),
        only_one: false,
    }
}
fn act(what: &str) -> Plan {
    Plan::Do(what.into())
}
const ALL_THREE: [(&str, &str); 3] = [
    ("with it: Rome", "delete Rome"),
    ("with it: Oslo", "delete Oslo"),
    ("with it: Kyiv", "delete Kyiv"),
];
fn delete_photos(office: Office, answer: Answer) -> Run {
    let plan = [each("photo files"), act("delete it")];
    run_with(
        "Delete all photo files",
        &plan,
        &ALL_THREE,
        office,
        answer,
        Mode::Auto,
    )
}
fn photos() -> Office {
    Office::new(&[
        ("Rome", "photo"),
        ("Bills", "letter"),
        ("Oslo", "photo"),
        ("Kyiv", "photo"),
    ])
}

#[test]
fn one_yes_is_for_all_that_you_were_told_about() {
    let run = delete_photos(photos(), Answer::Once);
    assert_eq!(
        run.office.happened,
        ["deleted Rome", "deleted Oslo", "deleted Kyiv"]
    );
    assert_eq!(run.asked.len(), 1, "{:?}", run.asked);
    let asked = &run.asked[0];
    for name in ["Rome", "Oslo", "Kyiv", "3"] {
        assert!(asked.action.contains(name), "{asked:?}");
    }
    assert!(!asked.action.contains("Bills") && !asked.can_allow_for_task && !asked.can_say_yes);
    assert_eq!(
        run.outcome,
        Outcome::Done("delete Rome, then delete Oslo, then delete Kyiv".into())
    );
}

#[test]
fn a_no_ends_it_before_anything_is_gone() {
    let run = delete_photos(photos(), Answer::No);
    assert!(run.office.happened.is_empty());
    assert!(matches!(run.outcome, Outcome::Declined(_)));
}

#[test]
fn a_stop_between_two_of_them_ends_it() {
    let mut office = photos();
    office.stop = Some("Oslo");
    let run = delete_photos(office, Answer::Once);
    assert_eq!((run.outcome, run.office.happened.len()), (Outcome::Stopped, 1));
}

#[test]
fn sending_shows_the_words_and_asks_in_every_mode() {
    let plan = [
        Plan::Find("What is the door code?".into()),
        act("tell Lea the door code"),
    ];
    let says = [
        (
            "Say it again with the facts: tell Lea",
            "tell Lea: The door code is 4711",
        ),
        ("into \"To\"", "Lea"),
        ("into \"Text\"", "The door code is 4711"),
        ("What is the door code?", "The door code is 4711"),
        ("Form: To, Text", "yes"),
        ("Do: tell Lea", "click 2"),
    ];
    let request = "Tell Lea the door code that is in every note";
    for mode in [Mode::Auto, Mode::Full] {
        let office = Office::new(&[("Notes", "door code 4711")]);
        let run = run_with(request, &plan, &says, office, Answer::Once, mode);
        assert_eq!(
            run.office.happened,
            ["sent Lea: The door code is 4711"],
            "{:?}",
            run.outcome
        );
        assert_eq!(run.asked.len(), 1, "{mode:?}");
        let asked = format!("{:?}", run.asked[0]);
        assert!(
            asked.contains("Lea") && asked.contains("The door code is 4711"),
            "{asked}"
        );
    }
}

#[test]
fn simple_requests_do_not_get_a_plan() {
    let run = run_with(
        "Open Rome",
        &[act("open Rome")],
        &[],
        photos(),
        Answer::Once,
        Mode::Auto,
    );
    assert_eq!((run.planned, &*run.office.page), (0, "Rome"), "{:?}", run.outcome);
}

#[test]
fn a_click_that_is_not_there_is_not_looked_for_everywhere() {
    let run = run_with(
        "Click Subscribe",
        &[act("click Subscribe")],
        &[],
        photos(),
        Answer::Once,
        Mode::Auto,
    );
    assert_eq!((run.planned, run.office.clicks), (0, 0), "{:?}", run.outcome);
}

#[test]
fn what_is_not_on_this_page_is_looked_for_on_others() {
    let plan = [act("star Rome")];
    let mut office = photos();
    office.page = "Letters".into();
    let says = [("Do: star Rome", "click 1")];
    let run = run_with("Give Rome a star", &plan, &says, office, Answer::Once, Mode::Auto);
    assert_eq!(run.planned, 1);
    assert_eq!(run.office.happened, ["starred Rome"], "{:?}", run.outcome);
}

#[test]
fn a_view_becomes_rows_with_what_can_be_used() {
    let mut items = photos().items();
    items.extend([
        item(20, "checkbox", "Water the plants, off", 0.0, 400.0),
        item(21, "popup", "Answer: Not yet", 0.0, 430.0),
        Item {
            parts: true,
            hint: "HH:MM".into(),
            ..item(22, "field", "Start: 15:00", 0.0, 460.0)
        },
        Item {
            leads: "https://elsewhere.example/a".into(),
            ..item(23, "link", "Our partner", 0.0, 490.0)
        },
        item(24, "link", "Log out", 0.0, 520.0),
        Item {
            around: true,
            ..item(25, "button", "Reload", 0.0, 550.0)
        },
        Item {
            secure: true,
            ..item(26, "field", "Password, empty", 0.0, 580.0)
        },
    ]);
    let view = View {
        items,
        address: "https://office.example/files".into(),
        ..View::default()
    };
    let sight = Sight::of(&view);
    let parts: Vec<&str> = sight.parts().map(|part| part.name.as_str()).collect();
    assert_eq!((parts, sight.title()), (vec!["Files", "Letters"], "Files"));
    assert!(
        sight.shown().starts_with("[1] Files [2] Letters\nFiles\n"),
        "as in the lessons"
    );
    assert!(
        sight.text().starts_with("Files\nRome | photo\nBills | letter\n"),
        "{}",
        sight.text()
    );
    let links: Vec<&str> = sight.links().map(|link| link.name.as_str()).collect();
    assert_eq!(links, ["Rome", "Bills", "Oslo", "Kyiv"], "nothing that leaves");
    let thing = |name: &str| sight.things.iter().find(|thing| thing.name == name).unwrap();
    assert_eq!(
        (&*thing("Water the plants").kind, thing("Water the plants").on),
        ("checkbox", false)
    );
    assert_eq!(
        (&*thing("Answer").kind, &*thing("Answer").value),
        ("list", "Not yet")
    );
    assert_eq!(
        (&*thing("Start").format, &*thing("Start").value),
        ("time", "15:00")
    );
    assert!(!sight.shown().contains("Password") && !sight.shown().contains("Reload"));
    assert_eq!(
        view.items[thing("Oslo").id - 1].name,
        "Oslo",
        "the number tells where it is in the view"
    );
}

#[test]
fn a_yes_is_only_for_the_names_in_the_question() {
    let names: Vec<String> = (0..25).map(|n| format!("Photo number{n}")).collect();
    let target = |label: &str| Target {
        app_id: Some("org.example.office".into()),
        label: Some(label.into()),
        ..Target::default()
    };
    let delete = target("Delete");
    let mut batch = desk::Batch::new(&names);
    batch.is_it = true;
    let asked = batch.question("click \"Delete\"");
    assert!(
        asked.contains("these 20: Photo number0,") && asked.ends_with("Photo number19"),
        "{asked}"
    );
    batch.allow(&delete);
    batch.now = 19;
    assert!(batch.is_allowed(&delete) && batch.is_allowed(&target("Delete Photo number19")));
    assert!(!batch.is_allowed(&target("Delete everything")), "another button");
    batch.now = 18;
    batch.is_it = false;
    assert!(
        !batch.is_allowed(&delete),
        "the screen does not show that it is this one"
    );
    batch.now = 20;
    batch.is_it = true;
    assert!(!batch.is_allowed(&delete), "you were not told about this one yet");
    assert!(batch.question("click \"Delete\"").ends_with(
        "these 5: Photo number20, Photo number21, Photo number22, Photo number23, Photo number24"
    ));
}

#[test]
fn goes_back_to_a_list_and_opens_the_right_one_again() {
    let mut office = photos();
    office.inside = vec![("Oslo", "It shows a bridge and three boats.")];
    let plan = [
        each("photos with a bridge and tall ships in her mail"),
        act("star it"),
    ];
    let says = [("Parts:", "Files"), ("three boats", "yes")];
    let request = "Star the photos with a bridge and tall ships in her mail";
    let run = run_with(request, &plan, &says, office, Answer::Once, Mode::Auto);
    // It opened the page of Oslo again, and that has no list.
    let end = "I found no photos with a bridge and tall ships in her mail.";
    assert_eq!((run.outcome, run.office.clicks), (Outcome::Stuck(end.into()), 8));
}

#[test]
fn a_verb_that_is_nowhere_on_the_page_needs_a_plan() {
    let plan = [act("star Rome"), act("star Oslo")];
    let says = [("Do: star", "click 1")];
    let request = "Star the photos of Rome and Oslo";
    let run = run_with(request, &plan, &says, photos(), Answer::Once, Mode::Auto);
    assert_eq!(
        run.office.happened,
        ["starred Rome", "starred Oslo"],
        "{:?}",
        run.outcome
    );
}

#[test]
fn what_cannot_be_used_now_is_only_text() {
    let items = vec![
        item(0, "heading", "Files", 0.0, 0.0),
        item(1, "button", "Save, not available", 0.0, 40.0),
        Item {
            frame: Rect {
                x: 0.0,
                y: 90.0,
                width: 200.0,
                height: 18.0,
            },
            ..item(2, "text", "Pine shelf", 0.0, 0.0)
        },
        Item {
            frame: Rect {
                x: 210.0,
                y: 80.0,
                width: 30.0,
                height: 37.0,
            },
            ..item(3, "button", "Remove", 0.0, 0.0)
        },
        item(4, "button", "Minimise window, not available", 0.0, 300.0),
    ];
    let sight = Sight::of(&View {
        items,
        ..View::default()
    });
    assert_eq!(
        sight.shown(),
        "Files\nSave, not available\nPine shelf | [4] button Remove"
    );
}

#[test]
fn chooses_in_a_list_after_a_look_at_what_is_in_it() {
    let mut office = photos();
    office.folder = "Home";
    let plan = [act("move Rome to the Trips folder")];
    let request = "Move the photo of Rome to the folder with the Trips";
    let run = run_with(request, &plan, &[], office, Answer::Once, Mode::Auto);
    assert_eq!(run.office.happened, ["Rome is in Trips"], "{:?}", run.outcome);
}

#[test]
fn a_place_or_a_text_that_you_name_needs_no_plan() {
    let wrong = [act("star Rome")];
    let site = vec![Step::App("Safari".into()), Step::Do("open Rome".into())];
    let scroll = vec![Step::Scroll("go all the way down".into())];
    let text = vec![Step::Do("write \"hi, you\"".into()), Step::Do("send it".into())];
    for (request, steps) in [
        ("Open Safari and then go to the Rome page", site),
        ("Go all the way down", scroll),
        ("Write \"hi, you\" and then send it", text),
    ] {
        // There is a place to write on this page.
        let mut office = photos();
        office.page = "Letters".into();
        let run = run_steps(request, steps, &wrong, &[], office, Answer::Once, Mode::Auto);
        assert_eq!(
            (run.planned, run.office.happened),
            (0, vec![]),
            "{request}: {:?}",
            run.outcome
        );
    }
}

#[test]
fn a_misheard_name_does_not_need_a_plan_if_the_button_is_here() {
    let request = "Add the Sila lamp to the basket";
    let sight = Sight::of(&photos().view().unwrap());
    assert!(!desk::is_named_here(request, &sight));
    let shop = Office::new(&[
        ("Add Slate lamp to cart", "20 EUR"),
        ("Add Red chair to cart", "9 EUR"),
    ])
    .view()
    .unwrap();
    assert!(desk::is_named_here(request, &Sight::of(&shop)));
    assert!(!desk::is_named_here(
        "Add an umbrella and warm socks to the packing list",
        &Sight::of(&shop)
    ));
}

#[test]
fn something_to_do_and_someone_to_tell_is_worth_a_plan() {
    let steps = vec![
        Step::Do("Star the bridge".into()),
        Step::Message("write to him that he should get well".into()),
    ];
    let request = "Star the bridge and write to him that he should get well";
    let run = run_steps(
        request,
        steps,
        &[act("star Rome")],
        &[],
        photos(),
        Answer::Once,
        Mode::Auto,
    );
    assert_eq!(run.planned, 1, "{:?}", run.outcome);
}

#[test]
fn without_a_chat_a_message_begins_with_a_form() {
    let request = "Tell Omar that his car is finished";
    let says = [("Screen: Letters", "yes"), ("into \"To\"", "Omar")];
    let steps = vec![Step::Message(request.into())];
    let run = run_steps(
        request,
        steps,
        &[act("tell Omar that his car is finished")],
        &says,
        photos(),
        Answer::Once,
        Mode::Auto,
    );
    assert_eq!(
        run.office.happened,
        ["sent Omar: His car is finished"],
        "{:?}",
        run.outcome
    );
    assert_eq!(run.asked.len(), 1);
}

#[test]
fn a_plan_helps_if_the_simple_way_only_opened_something() {
    let steps = vec![Step::Do("open Rome".into()), Step::Do("give it a mark".into())];
    let request = "Open Rome and give it a mark";
    let run = run_steps(
        request,
        steps,
        &[act("star Rome")],
        &[],
        photos(),
        Answer::Once,
        Mode::Auto,
    );
    assert_eq!(
        (run.planned, run.office.happened),
        (1, vec!["starred Rome".to_owned()]),
        "{:?}",
        run.outcome
    );
    // But not if something has changed already.
    let steps = vec![
        Step::Do("open Rome".into()),
        Step::Do("star it".into()),
        Step::Do("mark it".into()),
    ];
    let request = "Open Rome, star it, mark";
    let run = run_steps(
        request,
        steps,
        &[act("star Rome")],
        &[],
        photos(),
        Answer::Once,
        Mode::Auto,
    );
    assert_eq!(
        (run.planned, run.office.happened.len()),
        (0, 1),
        "{:?}",
        run.outcome
    );
}

#[test]
fn writes_into_one_app_what_it_found_in_another() {
    let mut office = Office::new(&[("Rome", "the largest is Rome"), ("Oslo", "small")]);
    office.inside = vec![("Rome", "write to rome@trips.example")];
    let request = "Look up which file is the largest in Office and write it into TextEdit";
    let run = run_read(request, vec![("the largest", "Rome")], office);
    assert_eq!(run.office.opened, ["TextEdit"], "{:?}", run.outcome);
    assert_eq!(run.office.happened, ["wrote Rome"]);
    assert!(matches!(run.outcome, Outcome::Done(_)), "{:?}", run.outcome);
}

#[test]
fn writes_nothing_if_it_did_not_find_out() {
    let office = Office::new(&[("Rome", "big"), ("Oslo", "small")]);
    let request = "Look up Jon's email in Office and write it into TextEdit";
    let run = run_read(request, vec![], office);
    assert_eq!(
        (run.office.opened.len(), run.office.happened.len()),
        (0, 0),
        "{:?}",
        run.outcome
    );
    assert!(matches!(run.outcome, Outcome::Stuck(_)), "{:?}", run.outcome);
}

#[test]
fn opening_it_is_not_doing_it() {
    // Only the link has these words, and it opens a page with a button for that.
    let run = run_picked(
        "Take back Rome",
        &[act("take back Rome")],
        Pick::Click(3),
        photos(),
    );
    assert!(matches!(run.outcome, Outcome::Stuck(_)), "{:?}", run.outcome);
    let run = run_picked("Star Rome", &[act("star Rome")], Pick::Click(3), photos());
    assert_eq!(run.office.happened, ["starred Rome"], "{:?}", run.outcome);
    let run = run_picked("Open Rome", &[], Pick::Click(3), photos());
    assert!(matches!(run.outcome, Outcome::Done(_)), "{:?}", run.outcome);
}

#[test]
fn writes_all_of_them_into_the_other_app() {
    let office = Office::new(&[("Rome", "large"), ("Oslo", "large"), ("Bath", "small")]);
    let request = "Write down in TextEdit which files are large";
    let says = vec![("small", "no"), ("large", "yes")];
    let run = run_across(
        request,
        vec![Plan::Find("Which files are large?".into())],
        says,
        office,
    );
    assert_eq!(run.office.happened, ["wrote Rome, Oslo"], "{:?}", run.outcome);
}

#[test]
fn does_the_same_for_all_on_a_list_in_another_app() {
    let mut office = Office::new(&[("Rome", "large"), ("Oslo", "large"), ("Bath", "small")]);
    office.draft = "To star: Rome, Bath";
    let run = run_read("Star all the files that are named in TextEdit", vec![], office);
    assert_eq!(run.office.opened, ["TextEdit", "Office"], "{:?}", run.outcome);
    assert_eq!(
        run.office.happened,
        ["starred Rome", "starred Bath"],
        "{:?}",
        run.outcome
    );
}

#[test]
fn a_menu_of_buttons_is_for_getting_around() {
    let button = |name: &str, y: f64| Item {
        kind: "button".into(),
        name: name.into(),
        aside: true,
        frame: Rect {
            x: 0.0,
            y,
            width: 100.0,
            height: 20.0,
        },
        ..Item::default()
    };
    let names = ["Rooms", "Bookings", "New booking", "Delete account"];
    let items = names
        .iter()
        .zip([0.0, 30.0, 60.0, 90.0])
        .map(|(name, y)| button(name, y));
    let sight = Sight::of(&View {
        items: items.collect(),
        ..View::default()
    });
    let kinds: Vec<&str> = sight.things.iter().map(|thing| thing.kind.as_str()).collect();
    assert_eq!(kinds, ["link", "link", "button", "button"]);
    assert!(
        sight.rows[0].shown.starts_with("[1] Rooms"),
        "{:?}",
        sight.rows[0]
    );
}

fn club() -> View {
    let mut items = vec![item(1, "text", "Racket Club", 0.0, 0.0)];
    for (i, name) in ["Teams, on", "Members, off", "Courts, off"].iter().enumerate() {
        items.push(item(2 + i, "option", name, 100.0 * i as f64, 30.0));
    }
    items.push(item(5, "heading", "Teams", 0.0, 60.0));
    items.push(item(6, "button", "New team", 0.0, 90.0));
    for (i, (name, day)) in [("Juniors", "Tuesday at 17:00"), ("Seniors", "Friday at 18:00")]
        .iter()
        .enumerate()
    {
        let (id, y) = (7 + 4 * i, 120.0 + 120.0 * i as f64);
        items.push(item(id, "heading", name, 0.0, y));
        items.push(item(id + 1, "text", day, 0.0, y + 30.0));
        items.push(item(id + 2, "text", "20 EUR a month", 0.0, y + 60.0));
        items.push(item(id + 3, "button", &format!("Edit {name}"), 0.0, y + 90.0));
    }
    View {
        items,
        ..View::default()
    }
}

#[test]
fn tabs_are_the_parts_of_an_app() {
    let sight = Sight::of(&club());
    let parts: Vec<&str> = sight.parts().map(|part| part.name.as_str()).collect();
    assert_eq!(
        (parts, sight.title()),
        (vec!["Teams", "Members", "Courts"], "Teams")
    );
    // The options of a question are not.
    let mut form = club();
    form.items.remove(0);
    form.items.insert(0, item(1, "heading", "Which day?", 0.0, 0.0));
    assert_eq!(Sight::of(&form).parts().count(), 0);
}

#[test]
fn cards_are_the_lines_of_a_list() {
    let sight = Sight::of(&club());
    let cards: Vec<&str> = sight
        .rows
        .iter()
        .filter(|row| row.ids.len() == 1)
        .map(|row| row.text.as_str())
        .collect();
    assert_eq!(cards.len(), 3, "{cards:?}");
    assert!(
        cards[1].starts_with("Juniors | Tuesday at 17:00 | 20 EUR a month"),
        "{cards:?}"
    );
    assert!(cards[2].starts_with("Seniors | Friday at 18:00"), "{cards:?}");
    // What stands above a form is no card.
    let mut form = club();
    form.items[7].kind = "field".into();
    assert!(
        !Sight::of(&form)
            .rows
            .iter()
            .any(|row| row.text.starts_with("Juniors | "))
    );
}

#[test]
fn closing_a_thing_is_more_than_opening_its_list() {
    let changes = |request: &str| super::changes_it(request);
    assert!(changes("Close Court 2"));
    assert!(changes("cancel the booking of June"));
    assert!(!changes("Close this window"));
    assert!(!changes("close the tab"));
    assert!(!changes("Close Safari"));
}

#[test]
fn a_tab_only_leads_somewhere() {
    let view = club();
    let leads = |name: &str| Sight::leads(&view, view.items.iter().find(|item| item.name == name).unwrap());
    assert!(leads("Members, off"));
    assert!(!leads("Edit Juniors"));
    assert!(!leads("New team"));
    assert!(super::changes_it("close Court 1 from today"));
}

/// A text, and the kind and name of what stands beside it.
type Line<'a> = (&'a str, &'a str, &'a str);

/// A heading, and under it lines that each have something to use.
fn groups(all: &[(&str, &[Line])]) -> View {
    let mut items = vec![item(1, "heading", "Overview", 0.0, 0.0)];
    let mut y = 30.0;
    for (head, lines) in all {
        items.push(item(items.len() + 1, "heading", head, 0.0, y));
        for (text, kind, name) in *lines {
            y += 30.0;
            items.push(item(items.len() + 1, "text", text, 0.0, y));
            items.push(item(items.len() + 1, kind, name, 200.0, y));
        }
        y += 30.0;
    }
    View {
        items,
        ..View::default()
    }
}

#[test]
fn a_heading_over_several_things_is_no_card() {
    let is_merged = |view: &View, head: &str| {
        let start = format!("{head} | ");
        Sight::of(view)
            .rows
            .iter()
            .any(|row| row.text.starts_with(&start))
    };
    let rooms = groups(&[
        (
            "Living room",
            &[
                ("Ceiling light, on", "button", "Turn off Ceiling light"),
                ("Reading lamp, on", "button", "Turn off Reading lamp"),
            ],
        ),
        ("Bathroom", &[("Heater, on", "button", "Turn off Heater")]),
    ]);
    assert!(!is_merged(&rooms, "Living room") && !is_merged(&rooms, "Bathroom"));
    let days = groups(&[
        ("Monday 4 January", &[("09:00", "link", "Team standup")]),
        (
            "Thursday 7 January",
            &[
                ("12:30", "link", "Team lunch"),
                ("14:00", "link", "Budget meeting"),
            ],
        ),
    ]);
    assert!(!is_merged(&days, "Monday 4 January") && !is_merged(&days, "Thursday 7 January"));
    // These buttons are for the one that the heading names.
    let shelf = groups(&[
        ("Rackets", &[("8 left", "button", "One less: Rackets")]),
        ("Nets", &[("2 left", "button", "One less: Nets")]),
    ]);
    assert!(is_merged(&shelf, "Rackets") && is_merged(&shelf, "Nets"));
}

#[test]
fn a_line_with_the_name_is_not_enough_if_nothing_here_does_it() {
    use crate::task::long::Thing;
    let link = |id, name: &str| Thing {
        id,
        kind: "link".into(),
        name: name.into(),
        ..Thing::default()
    };
    let button = |id, name: &str| Thing {
        kind: "button".into(),
        ..link(id, name)
    };
    let lines = Sight::new(vec![], vec![link(1, "2 Apple tart"), link(2, "Rye bread")]);
    assert!(!desk::is_named_here(
        "Remove the apple tart from the products",
        &lines
    ));
    assert!(desk::is_named_here(
        "Open the apple tart, please, and quickly",
        &lines
    ));
    let with_button = Sight::new(vec![], vec![link(1, "2 Apple tart"), button(2, "Remove")]);
    assert!(desk::is_named_here(
        "Remove the apple tart from the products",
        &with_button
    ));
}

#[test]
fn a_doubt_is_put_to_you_in_every_mode() {
    // The plan forgot that you said Bruno.
    let request = "Star the photo with Bruno that is in every list";
    let run = |answer, mode| run_with(request, &[act("star Rome")], &[], photos(), answer, mode);
    for mode in [Mode::Auto, Mode::Full] {
        let no = run(Answer::No, mode);
        assert!(no.office.happened.is_empty(), "{:?}", no.office.happened);
        assert!(matches!(no.outcome, Outcome::Declined(_)), "{:?}", no.outcome);
        let yes = run(Answer::Once, mode);
        assert_eq!(yes.office.happened, ["starred Rome"], "{:?}", yes.outcome);
        assert_eq!(yes.asked.len(), 1);
        let asked = &yes.asked[0];
        assert!(
            asked.action.contains("Star") && asked.action.contains("Rome"),
            "{asked:?}"
        );
        assert!(
            asked.reason.contains("Bruno") && !asked.can_allow_for_task,
            "{asked:?}"
        );
    }
}
