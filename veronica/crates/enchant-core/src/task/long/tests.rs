use super::words::whom;
use super::*;
use crate::models::planner::{Best, Part};

const TODAY: Day = Day {
    year: 2027,
    month: 1,
    day: 4,
};

/// An app with two parts: files with a page for each, and a form for letters.
#[derive(Default)]
struct App {
    files: Vec<(&'static str, &'static str)>,
    page: String,
    to: String,
    text: String,
    happened: Vec<String>,
    /// How the part with the files is called.
    files_are: &'static str,
    /// On the page of a file there are "Take back" and "Extend by a week". The first makes a form of it.
    is_lent: bool,
    /// What only the page of this one says.
    inside: Option<(&'static str, &'static str)>,
    /// A page has a date that you can change, and "Call off".
    has_dates: bool,
    /// A page has a checkbox in its form, and "Cancel booking" asks "Are you sure?" (`Some(true)` while it asks).
    asks_first: Option<bool>,
    /// What its first field says.
    guest: &'static str,
    /// The checkbox there.
    is_paid: bool,
    /// The letters are orders, with a room and what is wanted.
    has_orders: bool,
    /// Told to stop after this many clicks.
    stop: Option<usize>,
    /// Only so many files are in the list at once.
    shows: Option<usize>,
    /// Deleting this one does nothing.
    stays: &'static str,
}
fn thing(id: usize, kind: &str, name: &str) -> Thing {
    Thing {
        id,
        kind: kind.into(),
        name: name.into(),
        ..Thing::default()
    }
}
impl App {
    fn new(files: &[(&'static str, &'static str)]) -> Self {
        Self {
            files: files.to_vec(),
            page: "Files".into(),
            files_are: "Files",
            ..Self::default()
        }
    }
}
impl World for App {
    fn see(&mut self) -> Result<Sight, Outcome> {
        let mut things = vec![thing(1, "link", self.files_are), thing(2, "link", "Letters")];
        let mut rows = vec![Row::around(
            &format!("[1] {} [2] Letters", self.files_are),
            &[1, 2],
        )];
        rows.push(Row::text(&self.page));
        if let Some((_, text)) = self.inside.filter(|(page, _)| *page == self.page) {
            rows.push(Row::text(text));
        }
        match self.page.as_str() {
            "Files" => {
                for (i, (name, about)) in self.files.iter().take(self.shows.unwrap_or(99)).enumerate() {
                    things.push(thing(i + 3, "link", name));
                    rows.push(Row::new(&format!("[{}] {name} | {about}", i + 3), &[i + 3]));
                }
            }
            "Letters" => {
                let names = if self.has_orders {
                    ["Room", "What"]
                } else {
                    ["To", "Text"]
                };
                for (id, name, value) in [(3, names[0], &self.to), (4, names[1], &self.text)] {
                    things.push(Thing {
                        value: value.clone(),
                        ..thing(id, "field", name)
                    });
                    rows.push(Row::new(&format!("[{id}] field {name}: \"{value}\""), &[id]));
                }
                let send = if self.has_orders { "Add order" } else { "Send" };
                things.push(thing(5, "button", send));
                rows.push(Row::new(&format!("[5] button {send}"), &[5]));
            }
            _ if self.asks_first == Some(true) => {
                things.extend([
                    thing(7, "button", "Keep it"),
                    thing(8, "button", "Yes, cancel it"),
                ]);
                rows.insert(1, Row::text("Cancel this booking?"));
                rows.push(Row::new(
                    "[7] button Keep it | [8] button Yes, cancel it",
                    &[7, 8],
                ));
            }
            _ if self.asks_first.is_some() => {
                things.extend([
                    Thing {
                        value: self.guest.into(),
                        ..thing(3, "field", "Guest")
                    },
                    Thing {
                        on: self.is_paid,
                        ..thing(4, "checkbox", "Paid")
                    },
                    thing(5, "field", "Wishes"),
                    thing(6, "button", "Save"),
                    thing(7, "button", "Cancel booking"),
                ]);
                rows.push(Row::new("[3] field Guest: \"\"", &[3]));
                rows.push(Row::new("[4] checkbox Paid", &[4]));
                rows.push(Row::new("[5] field Wishes: \"\"", &[5]));
                rows.push(Row::new("[6] button Save | [7] button Cancel booking", &[6, 7]));
            }
            _ if self.is_lent => {
                things.extend([
                    thing(3, "button", "Take back"),
                    thing(4, "button", "Extend by a week"),
                ]);
                rows.push(Row::new(
                    "[3] button Take back | [4] button Extend by a week",
                    &[3, 4],
                ));
            }
            _ if self.has_dates => {
                things.push(Thing {
                    value: "2027-01-05".into(),
                    format: "date".into(),
                    ..thing(3, "field", "Date")
                });
                things.extend([thing(4, "button", "Save"), thing(5, "button", "Call off lesson")]);
                rows.push(Row::new("[3] field Date: \"2027-01-05\"", &[3]));
                rows.push(Row::new("[4] button Save | [5] button Call off lesson", &[4, 5]));
            }
            _ => {
                things.extend([thing(3, "button", "Delete"), thing(4, "button", "Star")]);
                rows.push(Row::new("[3] button Delete [4] button Star", &[3, 4]));
            }
        }
        Ok(Sight::new(rows, things))
    }
    fn press(&mut self, id: usize) -> Result<(), Outcome> {
        if self.stop == Some(0) {
            return Err(Outcome::Stopped);
        }
        self.stop = self.stop.map(|n| n - 1);
        let is_file = !["Files", "Letters"].contains(&self.page.as_str());
        match (id, self.asks_first) {
            (1 | 2, _) | (_, None) => {}
            (4, Some(false)) if is_file => {
                self.is_paid = !self.is_paid;
                return Ok(());
            }
            (7, Some(false)) if is_file => {
                self.asks_first = Some(true);
                return Ok(());
            }
            (_, Some(asks)) if is_file => {
                let did = if asks { "chose" } else { "saved" };
                self.happened
                    .push(format!("{did} {id} on {}, paid {}", self.page, self.is_paid));
                self.asks_first = Some(false);
                self.page = "Files".into();
                return Ok(());
            }
            _ => {}
        }
        match id {
            3 | 4 if is_file && self.is_lent => {
                self.happened.push(format!("{id} on {}", self.page));
                (self.is_lent, self.has_dates) = (id == 4, id == 3);
            }
            4 | 5 if is_file && self.has_dates => self.happened.push(format!("{id} on {}", self.page)),
            1 => self.page = "Files".into(),
            2 => self.page = "Letters".into(),
            3 if is_file => {
                self.happened.push(format!("deleted {}", self.page));
                self.files
                    .retain(|(name, _)| *name != self.page || *name == self.stays);
                self.page = "Files".into();
            }
            4 if is_file => self.happened.push(format!("starred {}", self.page)),
            5 if self.page == "Letters" => {
                self.happened.push(format!("sent {}: {}", self.to, self.text));
            }
            _ => self.page = self.files[id - 3].0.into(),
        }
        Ok(())
    }
    fn write(&mut self, id: usize, text: &str) -> Result<(), Outcome> {
        if self.page != "Letters" {
            self.happened.push(format!("wrote {text}"));
            return Ok(());
        }
        *(if id == 3 { &mut self.to } else { &mut self.text }) = text.into();
        Ok(())
    }
}

/// Says what it was told to say if the question has these words, and otherwise no.
#[derive(Default)]
struct Model(Vec<(&'static str, &'static str)>);
impl Helper for Model {
    fn say(&mut self, lesson: Lesson, prompt: &str, _: &str) -> Result<String, Outcome> {
        let known = self.0.iter().find(|(asked, _)| prompt.contains(asked));
        Ok(known
            .map_or(if lesson == Lesson::Form { "keep" } else { "no" }, |(_, says)| {
                says
            })
            .into())
    }
    fn likely(&mut self, _: Lesson, prompt: &str) -> Result<f64, Outcome> {
        Ok(
            if self
                .0
                .iter()
                .any(|(asked, says)| prompt.contains(asked) && *says == "yes")
            {
                0.99
            } else {
                0.01
            },
        )
    }
    fn read(&mut self, question: &str, page: &str, _: Day) -> Result<Option<String>, Outcome> {
        Ok(self
            .0
            .iter()
            .find(|(asked, _)| format!("{question} {page}").contains(asked))
            .map(|(_, says)| (*says).into()))
    }
    fn things(&mut self, _: &str, _: &str) -> Result<Vec<String>, Outcome> {
        Ok(vec![])
    }
}
struct Both<'a, W: World = App, H: Helper = Model>(&'a mut W, H);
impl<W: World, H: Helper> World for Both<'_, W, H> {
    fn see(&mut self) -> Result<Sight, Outcome> {
        self.0.see()
    }
    fn press(&mut self, id: usize) -> Result<(), Outcome> {
        self.0.press(id)
    }
    fn write(&mut self, id: usize, text: &str) -> Result<(), Outcome> {
        self.0.write(id, text)
    }
    fn sure(&mut self, doing: &str, why: &str) -> Result<(), Outcome> {
        self.0.sure(doing, why)
    }
}
impl<W: World, H: Helper> Helper for Both<'_, W, H> {
    fn say(&mut self, lesson: Lesson, prompt: &str, grammar: &str) -> Result<String, Outcome> {
        self.1.say(lesson, prompt, grammar)
    }
    fn likely(&mut self, lesson: Lesson, prompt: &str) -> Result<f64, Outcome> {
        self.1.likely(lesson, prompt)
    }
    fn read(&mut self, question: &str, page: &str, today: Day) -> Result<Option<String>, Outcome> {
        self.1.read(question, page, today)
    }
    fn things(&mut self, asked: &str, page: &str) -> Result<Vec<String>, Outcome> {
        self.1.things(asked, page)
    }
}
fn each(things: &str) -> Part {
    Part::Each {
        things: things.into(),
        only_one: false,
    }
}
fn act(what: &str) -> Part {
    Part::Do(what.into())
}
fn go(app: &mut App, model: Vec<(&'static str, &'static str)>, plan: &[Part]) -> Result<Outcome, Outcome> {
    // Only what you said is done, so the request has the same verbs.
    let verbs: Vec<&str> = plan
        .iter()
        .filter_map(|part| part.text().split(' ').next())
        .collect();
    carry_out(
        &format!("Do it, {}", verbs.join(" ")),
        plan,
        &mut Both(app, Model(model)),
        TODAY,
    )
}
fn say(
    app: &mut App,
    request: &str,
    model: Vec<(&'static str, &'static str)>,
    plan: &[Part],
) -> Result<Outcome, Outcome> {
    carry_out(request, plan, &mut Both(app, Model(model)), TODAY)
}

#[test]
fn does_nothing_to_a_list_if_the_plan_lost_some_of_your_words() {
    let mut app = App::new(&[("Rome", "photo"), ("Oslo", "photo")]);
    let plan = [each("photo files"), act("delete it")];
    let mut run = |request| {
        let outcome = carry_out(request, &plan, &mut Both(&mut app, Model::default()), TODAY);
        (outcome, app.happened.len())
    };
    let (outcome, happened) = run("Delete the photo files of Oslo");
    assert!(matches!(outcome, Err(Outcome::Stuck(why)) if why.contains("oslo")));
    assert_eq!(happened, 0);
}

#[test]
fn does_it_for_every_one_that_fits_and_no_other() {
    let mut app = App::new(&[("a.zip", "300 MB"), ("b.txt", "2 KB"), ("c.mov", "1.2 GB")]);
    let plan = [each("files larger than 100 MB"), act("delete it")];
    let again = vec![
        ("with it: a.zip", "delete a.zip"),
        ("with it: c.mov", "delete c.mov"),
    ];
    let outcome = go(&mut app, again, &plan);
    assert_eq!(app.happened, ["deleted a.zip", "deleted c.mov"]);
    assert_eq!(
        outcome,
        Ok(Outcome::Done("delete a.zip, then delete c.mov".into()))
    );
}

#[test]
fn leaves_out_what_you_except() {
    let mut app = App::new(&[("Rome", "photo"), ("Oslo", "photo"), ("Bills", "letter")]);
    let plan = [each("photo files except Oslo"), act("delete it")];
    go(&mut app, vec![("with it: Rome", "delete Rome")], &plan).unwrap();
    assert_eq!(app.happened, ["deleted Rome"]);
}

#[test]
fn never_deletes_for_a_request_that_is_about_something_else() {
    let mut app = App::new(&[("Rome", "photo")]);
    // The model wants every button.
    let outcome = go(
        &mut app,
        vec![("Do: print Rome", "click 3")],
        &[act("print Rome")],
    );
    assert_eq!(app.happened, [""; 0]);
    assert!(matches!(outcome, Err(Outcome::Stuck(why)) if why.contains("print Rome")));
}

#[test]
fn writes_what_it_read_to_the_one_you_named() {
    let mut app = App::new(&[("Notes", "door code 4711")]);
    let plan = [
        Part::Find("What is the door code?".into()),
        act("tell Lea the door code"),
    ];
    let model = vec![
        ("What is the door code?\nSay", ""),
        (
            "Say it again with the facts: tell Lea",
            "tell Lea: The door code is 4711",
        ),
        ("into \"To\"", "Marco"),
        ("into \"Text\"", "The door code is 4711"),
        ("What is the door code?", "The door code is 4711"),
        ("Form: To, Text", "yes"),
        ("click", "click 2"),
        ("Do: tell Lea", "click 2"),
    ];
    let outcome = go(&mut app, model, &plan);
    assert_eq!(app.happened, ["sent Lea: The door code is 4711"]);
    let did = "tell Lea: The door code is 4711";
    assert_eq!(outcome, Ok(Outcome::Done(did.into())));
}

#[test]
fn says_so_if_there_is_nothing_like_that() {
    let mut app = App::new(&[("Rome", "photo")]);
    let outcome = go(&mut app, vec![], &[each("songs by Abba"), act("delete it")]);
    assert_eq!(outcome, Err(Outcome::Stuck("I found no songs by Abba.".into())));
    assert_eq!(app.happened, [""; 0]);
}

#[test]
fn a_stop_ends_it_in_the_middle() {
    let mut app = App::new(&[("Rome", "photo"), ("Oslo", "photo"), ("Kyiv", "photo")]);
    app.stop = Some(4);
    let again = vec![
        ("with it: Rome", "delete Rome"),
        ("with it: Oslo", "delete Oslo"),
        ("with it: Kyiv", "delete Kyiv"),
    ];
    let outcome = go(&mut app, again, &[each("photo files"), act("delete it")]);
    assert_eq!(outcome, Err(Outcome::Stopped));
    assert!(app.happened.len() < 3, "{:?}", app.happened);
}

#[test]
fn a_number_after_the_name_of_a_part_does_not_matter() {
    let mut app = App::new(&[("Rome", "photo"), ("Oslo", "letter")]);
    app.files_are = "Files (2)";
    let again = vec![("with it: Rome", "delete Rome"), ("with it: Oslo", "delete Oslo")];
    // Without a word from the model, all things in there are meant.
    go(&mut app, again, &[each("things in the files"), act("delete it")]).unwrap();
    assert_eq!(app.happened, ["deleted Rome", "deleted Oslo"]);
}

#[test]
fn every_lesson_shows_questions_with_the_right_kind_of_answer() {
    for lesson in Lesson::ALL {
        assert!(!lesson.rules().is_empty(), "{lesson:?}");
        assert!(lesson.examples().count() > 3, "{lesson:?}");
        for (question, answer) in lesson.examples() {
            let is_right = match lesson {
                Lesson::Fits => question.starts_with("They want: ") && ["yes", "no"].contains(&answer),
                Lesson::Press | Lesson::Belongs => {
                    question.starts_with("Do: ") && ["yes", "no"].contains(&answer)
                }
                Lesson::Go | Lesson::Part => question.starts_with("Looking for: "),
                Lesson::Again => question.starts_with("Facts:\n"),
                Lesson::Step | Lesson::Form => question.starts_with("Do: "),
            };
            assert!(is_right, "{lesson:?}: {question} -> {answer}");
        }
    }
}

#[test]
fn half_a_name_that_you_say_is_enough_if_only_one_has_it() {
    let files = [
        ("Marta Silva", "guest"),
        ("Tim Novak", "guest"),
        ("Jonas Weber", "guest"),
    ];
    // The model would open the first one.
    let first = || vec![("Do: delete", "click 3")];
    let mut app = App::new(&files);
    go(&mut app, first(), &[act("delete the file of Tim")]).unwrap();
    assert_eq!(app.happened, ["deleted Tim Novak"]);

    let two = [
        ("Marta Silva", "guest"),
        ("Tim Novak", "guest"),
        ("Tim Weber", "guest"),
    ];
    let mut app = App::new(&two);
    let _ = go(&mut app, first(), &[act("delete the file of Tim")]);
    assert!(
        !app.happened.contains(&"deleted Tim Novak".into()),
        "there are two of them"
    );
}

#[test]
fn tells_what_it_did_and_not_what_it_looked_up_for_that() {
    let find = Part::Find("Which file is about Rome?".into());
    let read = || {
        vec![
            ("Say it again", "delete Oslo"),
            ("Which file", "The file Oslo is about Rome."),
        ]
    };
    let mut app = App::new(&[("Oslo", "about Rome"), ("Kyiv", "photo")]);
    let outcome = go(&mut app, read(), &[find.clone(), act("delete it")]);
    assert_eq!(outcome, Ok(Outcome::Done("delete Oslo".into())));
    let mut app = App::new(&[("Oslo", "about Rome"), ("Kyiv", "photo")]);
    let outcome = go(&mut app, read(), &[find]);
    assert_eq!(
        outcome,
        Ok(Outcome::Answer("The file Oslo is about Rome.".into()))
    );
    // You also asked something, after what was to do.
    let mut app = App::new(&[("Oslo", "about Rome"), ("Kyiv", "photo")]);
    let more = Part::Find("Which file is left?".into());
    let read = vec![("Which file is left", "Only Kyiv.")];
    let outcome = go(&mut app, read, &[act("delete Oslo"), more]);
    assert_eq!(
        outcome,
        Ok(Outcome::Answer("I did this: delete Oslo. Only Kyiv.".into()))
    );
}

#[test]
fn calls_nothing_off_for_a_request_that_is_about_something_else() {
    let mut app = App::new(&[("Ben", "Hall")]);
    app.has_dates = true;
    let model = vec![("Press: Call off", "yes"), ("Do: lend Ben a book", "click 5")];
    let outcome = go(&mut app, model, &[act("lend Ben a book")]);
    assert_eq!(app.happened, [""; 0]);
    assert!(matches!(outcome, Err(Outcome::Stuck(_))), "{outcome:?}");
}

#[test]
fn a_letter_is_written_where_letters_are_and_not_into_any_form() {
    let mut app = App::new(&[("Ben", "Hall")]);
    app.has_dates = true;
    let model = vec![
        ("Form: Date", "2027-01-30"),
        ("Screen: Letters", "yes"),
        ("into \"To\"", "Ben"),
        ("Form: To, Text", "keep"),
        ("Do: write to Ben", "click 2"),
    ];
    let what = "write to Ben that the concert is on 30 January";
    let outcome = go(&mut app, model, &[act(what)]);
    assert_eq!(app.happened, ["sent Ben: The concert is on 30 January"]);
    assert_eq!(outcome, Ok(Outcome::Done(what.into())));
}

#[test]
fn an_answer_from_a_page_about_something_else_is_only_the_last_resort() {
    let find = [Part::Find("What does the piano tuning cost?".into())];
    let model = || vec![("Looking for", "1"), ("piano tuning", "It is 95 EUR")];
    let answer = Ok(Outcome::Answer("It is 95 EUR".into()));
    // Letters says nothing about it, so it goes on.
    let mut app = App::new(&[("Hall", "seats"), ("Tuning", "the piano, 95 EUR")]);
    (app.page, app.text) = ("Letters".into(), "95 EUR".into());
    assert_eq!(go(&mut app, model(), &find), answer);
    assert_ne!(app.page, "Letters");
    let mut app = App::new(&[("Hall", "95 EUR")]);
    assert_eq!(go(&mut app, model(), &find), answer);
    // One of your words is enough: a page may say the rest in another way.
    let mut app = App::new(&[("Hall", "seats"), ("Tuning", "95 EUR")]);
    (app.page, app.text) = ("Letters".into(), "service for the piano, 95 EUR".into());
    assert_eq!(go(&mut app, model(), &find), answer);
    assert_eq!(app.page, "Letters");
}

#[test]
fn all_of_something_is_each_of_them() {
    let find = |text: &str| Part::Find(text.into());
    let plan = [find("Which fees are overdue?"), act("pay them")];
    let all = [each("overdue fees"), act("settle it")];
    assert_eq!(in_your_words("Settle all overdue fees", &plan), all);
    assert_eq!(in_your_words("Settle all overdue fees.", &all), all);
    // More than one thing to do stays as it was planned.
    let both = "Settle all overdue fees and tell Lea";
    assert_eq!(in_your_words(both, &plan), plan);
    let owed = [each("fees that are overdue")];
    assert_eq!(in_your_words("Which fees are overdue?", &plan[..1]), owed);
}

#[test]
fn a_detail_after_a_comma_belongs_to_what_you_said_before() {
    let request = "Enrol Farah as a beginner, her email is farah@naji.example";
    let plan = [
        act("enrol Farah as a beginner"),
        act("add her email farah@naji.example"),
    ];
    assert_eq!(in_your_words(request, &plan), [act(request)]);
    let two = "Star the mail from Lea, archive the one from Sam";
    let plan = [act("star the mail from Lea"), act("archive the one from Sam")];
    assert_eq!(in_your_words(two, &plan), plan);
}

#[test]
fn what_someone_asks_for_is_in_the_messages() {
    let parts = |names: &[&str]| {
        let things: Vec<Thing> = names
            .iter()
            .enumerate()
            .map(|(i, name)| thing(i + 1, "link", name))
            .collect();
        let ids: Vec<usize> = (1..=names.len()).collect();
        Sight::new(vec![Row::around(&names.join(" "), &ids)], things)
    };
    let school = parts(&["Fees", "Sheet music", "Post"]);
    let place = |sight: &Sight, what: &str| finding::letters(sight, what).map(|part| part.name.clone());
    assert_eq!(
        place(&school, "Which piece does Ben ask for?"),
        Some("Post".into())
    );
    assert_eq!(
        place(&school, "the time she wants in her letter"),
        Some("Post".into())
    );
    assert_eq!(place(&school, "Which piece is easy?"), None);
    assert_eq!(place(&parts(&["Fees", "Rooms"]), "What does Ben ask for?"), None);
}

#[test]
fn the_time_someone_asks_for_is_not_when_they_asked() {
    let find = |text: &str| Part::Find(text.into());
    let request = "Move Clara's lesson to the time she asks for in her letter";
    let planned = [
        find("When does Clara ask for the lesson time in her letter?"),
        act("move her lesson to that time"),
    ];
    let better = [
        find("Which time does Clara ask for in her letter?"),
        // It also says whose lesson.
        act("move Clara's lesson to that time"),
    ];
    assert_eq!(in_your_words(request, &planned), better);
    let other = "When does Clara ask for her lesson?";
    assert_eq!(in_your_words(other, &[find(other)]), [find(other)]);
}

#[test]
fn looks_at_every_part_before_it_gives_up() {
    let mut app = App::new(&[("Hall", "seats"), ("Tuning", "piano service")]);
    (app.page, app.text) = ("Letters".into(), "80 EUR".into());
    let find = [Part::Find("What does the piano tuning cost?".into())];
    let outcome = go(&mut app, vec![("piano tuning", "It is 80 EUR")], &find);
    assert_ne!(app.page, "Letters", "{outcome:?}");
}

#[test]
fn their_number_is_where_the_last_answer_was() {
    let mut app = App::new(&[("Tuning", "the piano, 95 EUR, 555 71")]);
    let find = |text: &str| Part::Find(text.into());
    let plan = [
        find("What does the piano tuning cost?"),
        find("What is their number?"),
    ];
    let model = vec![
        ("Say it again", "What is their number?"),
        ("Looking for: What is their", "2"),
        ("piano tuning", "It is 95 EUR"),
        ("their number", "555 71"),
    ];
    let outcome = go(&mut app, model, &plan);
    assert_eq!(outcome, Ok(Outcome::Answer("It is 95 EUR 555 71".into())));
    assert_ne!(app.page, "Letters");
}

#[test]
fn an_answer_may_name_this_year_but_no_other_number() {
    let find = [Part::Find("Which day does the concert begin?".into())];
    for (says, is_right) in [("On 8 January 2027", true), ("On 9 January 2027", false)] {
        let mut app = App::new(&[("Concert", "8 January")]);
        let outcome = go(&mut app, vec![("concert", says)], &find);
        assert_eq!(
            outcome == Ok(Outcome::Answer(says.into())),
            is_right,
            "{says}: {outcome:?}"
        );
    }
}

#[test]
fn a_search_box_is_no_form() {
    let things = vec![thing(1, "field", "Search students"), thing(2, "button", "Enrol")];
    assert!(Sight::new(vec![], things).forms().is_empty());
    let things = vec![thing(1, "field", "Research topic"), thing(2, "button", "Save")];
    assert_eq!(Sight::new(vec![], things).forms().len(), 1);
}

#[test]
fn the_first_answer_stands_if_no_other_part_fits_better() {
    // The list says "nuts", and nowhere "allergy".
    let mut app = App::new(&[("Marta", "nuts"), ("Ben", "piano")]);
    let find = [Part::Find("Which allergies are in the group?".into())];
    let model = vec![("Looking for", "2"), ("allergies", "Marta: nuts")];
    let outcome = go(&mut app, model, &find);
    assert_eq!(outcome, Ok(Outcome::Answer("Marta: nuts".into())));
    assert_eq!(app.page, "Files", "it does not look further");
}

#[test]
fn for_every_one_means_each_of_them() {
    let plan = [
        Part::Find("all unpaid invoices from December".into()),
        act("send a reminder for each"),
    ];
    let request = "Send a reminder for every unpaid invoice from December";
    let all = [
        each("unpaid invoices from December"),
        act("send a reminder for it"),
    ];
    let one = [
        each("unpaid invoice from December"),
        act("send a reminder for it"),
    ];
    assert!([&all[..], &one[..]].contains(&&in_your_words(request, &plan)[..]));
}

#[test]
fn a_number_you_said_is_never_lost() {
    let one = Part::Each {
        things: "part that is out of stock".into(),
        only_one: true,
    };
    let request = "Order 5 of the part that is out of stock";
    let planned = [one.clone(), act("order it"), act("order it"), act("order it")];
    assert_eq!(in_your_words(request, &planned), [one, act("order 5 of it")]);
    // Otherwise it says so, and does nothing.
    let mut app = App::new(&[("Rome", "photo")]);
    let mut both = Both(&mut app, Model(vec![("Do: star", "click 4")]));
    let outcome = carry_out("Star Rome 3 times", &[act("star Rome")], &mut both, TODAY);
    assert!(matches!(outcome, Err(Outcome::Stuck(why)) if why.contains('3')));
    assert_eq!(app.happened, [""; 0]);
}

#[test]
fn something_new_never_goes_into_the_form_of_something_that_is_there() {
    let field = |name: &str, value: &str| Thing {
        value: value.into(),
        ..thing(1, "field", name)
    };
    let form = |fields: Vec<Thing>| super::sight::Form {
        boxes: vec![],
        fields,
        button: thing(9, "button", "Save job"),
    };
    let there = form(vec![field("Work", "new brakes"), field("Remarks", "")]);
    let empty = form(vec![field("Work", ""), field("Remarks", "")]);
    for (request, is_new) in [
        ("create a job for Hanna: winter tyres", true),
        ("add a new job for Hanna", true),
        ("add a remark to Luca's job", false),
        ("change the job of Hanna", false),
    ] {
        assert_eq!(doing::is_taken(request, &there), is_new, "{request}");
        assert!(!doing::is_taken(request, &empty), "{request}");
    }
}

#[test]
fn asks_the_model_about_a_line_with_the_name_you_said() {
    let files = [
        ("Skoda", "Greta, finished"),
        ("Toyota", "Greta, in progress"),
        ("Volvo", "Milo"),
    ];
    let mut app = App::new(&files);
    let plan = [each("files that Greta is working on"), act("star it")];
    let model = vec![
        ("Line: Toyota", "yes"),
        ("Say it again", "star Toyota"),
        ("Do: star Toyota", "click 4"),
    ];
    let outcome = go(&mut app, model, &plan);
    assert_eq!(app.happened, ["starred Toyota"], "{outcome:?}");
}

#[test]
fn a_letter_finds_its_way_without_the_model() {
    let mut app = App::new(&[("Ben", "Hall")]);
    let model = vec![("Screen: Letters", "yes"), ("into \"To\"", "Ben")];
    let what = "write to Ben that the concert is on 30 January";
    let outcome = go(&mut app, model, &[act(what)]);
    assert_eq!(
        app.happened,
        ["sent Ben: The concert is on 30 January"],
        "{outcome:?}"
    );
}

#[test]
fn a_cell_is_read_with_the_heading_of_its_column() {
    let rows = vec![
        Row::text("Stock"),
        Row::text("Part | In stock | Price"),
        Row::new("[3] Wiper blade | 0 | 12.00 EUR", &[3]),
        Row::new("[4] New part", &[4]),
    ];
    let sight = Sight::new(rows.clone(), vec![]);
    assert_eq!(
        sight.with_heads(&sight.rows[2]),
        "Part: Wiper blade | In stock: 0 | Price: 12.00 EUR"
    );
    assert!(sight.with_heads(&sight.rows[3]).ends_with(": New part"));
}

#[test]
fn the_row_with_the_name_is_the_one_you_mean() {
    let mut app = App::new(&[("Volvo", "Hanna Berg"), ("Fiat", "Luca Conti")]);
    let what = "star the file of Luca";
    let outcome = go(
        &mut app,
        vec![("Press: Star", "yes"), ("Do: star", "click 3")],
        &[act(what)],
    );
    assert_eq!(app.happened, ["starred Fiat"], "{outcome:?}");
}

#[test]
fn changes_nothing_on_the_page_of_someone_else() {
    let mut app = App::new(&[("Volvo", "Hanna Berg")]);
    app.has_dates = true;
    let model = vec![("Form: Date", "2027-01-30"), ("Do: move", "click 3")];
    let outcome = go(&mut app, model, &[act("move the date of Luca to 30 January")]);
    assert_eq!(app.happened, [""; 0], "{outcome:?}");
}

#[test]
fn a_letter_from_someone_is_not_their_file() {
    let mut app = App::new(&[("Next lesson", "Clara Moreau"), ("Other", "Ben")]);
    app.files_are = "Post";
    let outcome = go(
        &mut app,
        vec![("Do: star", "click 2")],
        &[act("star the lesson of Clara")],
    );
    assert_eq!(
        (app.page.as_str(), app.happened.len()),
        ("Letters", 0),
        "{outcome:?}"
    );
}

#[test]
fn looks_into_each_before_it_judges_the_lines() {
    // "Vegan" is only on the page, which the model would not know from the line.
    let mut app = App::new(&[("Soup", "35 minutes"), ("Pasta", "25 minutes")]);
    let model = vec![
        ("Line: Soup", "yes"),
        ("Say it again", "star Pasta"),
        ("Do: star Pasta", "click 4"),
    ];
    app.inside = Some(("Pasta", "vegan"));
    let outcome = go(&mut app, model, &[each("vegan files"), act("star it")]);
    assert_eq!(app.happened, ["starred Pasta"], "{outcome:?}");
}

#[test]
fn what_you_name_is_looked_for_in_every_part() {
    let mut app = App::new(&[("Reading night", "Hall"), ("Other", "Attic")]);
    app.page = "Letters".into();
    // The model would go nowhere.
    let outcome = go(
        &mut app,
        vec![("Do: star", "click 4")],
        &[act("star the reading night")],
    );
    assert_eq!(app.happened, ["starred Reading night"], "{outcome:?}");
}

#[test]
fn which_ones_are_asks_for_all_of_them() {
    let request = "Which cooking files are on the shelf?";
    let plan = [Part::Find(request.into())];
    let all = [each("cooking files that are on the shelf")];
    assert_eq!(in_your_words(request, &plan), all);
    let one = "Which file is the largest?";
    assert_eq!(
        in_your_words(one, &[Part::Find(one.into())]),
        [Part::Pick(Best::Largest, "file".into())],
        "that is one, which is found by comparing"
    );
    let files = [
        ("Soup", "cooking, on the shelf"),
        ("Birds", "nature, on the shelf"),
        ("Bread", "cooking, on the shelf"),
    ];
    let mut app = App::new(&files);
    let outcome = go(&mut app, vec![], &all);
    assert_eq!(outcome, Ok(Outcome::Answer("Soup, Bread".into())));
}

#[test]
fn a_plan_may_not_invent_what_to_look_for() {
    let find = |text: &str| Part::Find(text.into());
    let request = "Extend the book that Jon still needs";
    let invented = [
        find("How many pages does Jon still need?"),
        act("extend the book by that number of pages"),
    ];
    let better = [find("Which book is it that Jon still needs?"), act("extend it")];
    assert_eq!(in_your_words(request, &invented), better);
    let good = [find("Which book does Jon still need?"), act("extend it")];
    assert_eq!(in_your_words(request, &good), good);
}

#[test]
fn what_it_is_after_a_comma_is_a_detail_too() {
    let request = "Add the book Quiet Harbours by Ana Lund, it is a novel for shelf A4";
    let plan = [
        act("add the book Quiet Harbours by Ana Lund"),
        act("make it a novel for shelf A4"),
    ];
    assert_eq!(in_your_words(request, &plan), [act(request)]);
    let short = [act("add the book Quiet Harbours by Ana Lund to the shelf A4")];
    assert_eq!(in_your_words(request, &short), [act(request)]);
}

#[test]
fn a_button_that_begins_with_your_verb_is_the_one() {
    let mut app = App::new(&[("Small Planets", "lent to Jon")]);
    app.is_lent = true;
    // The model would take the other one.
    let model = vec![("Press:", "yes"), ("Do: extend", "click 3")];
    let outcome = go(&mut app, model, &[act("extend the loan of Small Planets")]);
    assert_eq!(app.happened, ["4 on Small Planets"], "{outcome:?}");
}

#[test]
fn a_button_that_is_gone_after_the_click_has_worked() {
    let mut app = App::new(&[("Small Planets", "lent to Jon")]);
    app.is_lent = true;
    // There is a form now, to lend it again. Nobody asked for that.
    let outcome = go(&mut app, vec![], &[act("take back Small Planets")]);
    assert_eq!(app.happened, ["3 on Small Planets"]);
    assert_eq!(outcome, Ok(Outcome::Done("take back Small Planets".into())));
}

#[test]
fn who_it_is_for_is_not_what_it_is_about() {
    let mut app = App::new(&[("Sofia Reyes", "Hall"), ("Other", "Attic")]);
    app.page = "Letters".into();
    let _ = go(
        &mut app,
        vec![("Do: star", "click 99")],
        &[act("star the harbour book for Sofia Reyes")],
    );
    assert!(app.happened.is_empty(), "{:?}", app.happened);
}

#[test]
fn nothing_is_owed_if_it_says_zero() {
    let mut app = App::new(&[("Mira", "child, owes 0.00 EUR"), ("Jon", "adult, owes 3.50 EUR")]);
    // The model says yes to every line.
    let outcome = go(
        &mut app,
        vec![("owe", "yes")],
        &[each("files that owe something")],
    );
    assert_eq!(outcome, Ok(Outcome::Answer("Jon".into())));
}

#[test]
fn the_names_of_all_that_are_like_that_are_all_of_them() {
    let all = [each("members that owe something")];
    for request in [
        "Which members owe something?",
        "What are the names of the members who owe something?",
    ] {
        assert_eq!(
            in_your_words(request, &[Part::Find(request.into())]),
            all,
            "{request}"
        );
    }
}

#[test]
fn a_plan_may_not_invent_something_serious() {
    let files = [("Rome", "unpaid"), ("Oslo", "unpaid")];
    let request = "Star every file that is unpaid";
    for invented in ["delete it", "pay it", "send it"] {
        let mut app = App::new(&files);
        let plan = [each("files that are unpaid"), act(invented)];
        let outcome = say(&mut app, request, vec![("Line:", "yes")], &plan);
        assert!(
            matches!(outcome, Err(Outcome::Stuck(_))),
            "{invented}: {outcome:?}"
        );
        assert!(app.happened.is_empty(), "{invented}: {:?}", app.happened);
    }
    let mut app = App::new(&files);
    let plan = [each("files that are unpaid"), act("star it")];
    let outcome = say(
        &mut app,
        request,
        vec![
            ("with it: Rome", "star Rome"),
            ("with it: Oslo", "star Oslo"),
            ("Line:", "yes"),
        ],
        &plan,
    );
    assert_eq!(app.happened.len(), 2, "{outcome:?}");
}

#[test]
fn the_facts_do_not_change_what_is_done() {
    let mut model = Model(vec![("star it", "delete Rome")]);
    let said = say_again(&mut model, "star it", &["with it: Rome".to_owned()]);
    assert_eq!(said, Ok("star it".into()));
}

#[test]
fn does_the_same_for_all_names_that_it_was_given() {
    let mut app = App::new(&[("Rome", "large"), ("Oslo", "small"), ("Bath", "small")]);
    let names = ["Rome", "Bath"].map(String::from);
    let outcome = for_each(&names, "star {}", &mut Both(&mut app, Model(vec![])), TODAY);
    assert_eq!(app.happened, ["starred Rome", "starred Bath"], "{outcome:?}");
}

#[test]
fn gathers_the_same_from_each_of_them() {
    let mut app = App::new(&[
        ("Rome", "large, Ada"),
        ("Oslo", "small, Ben"),
        ("Bath", "large, Cem"),
    ]);
    let model = Model(vec![
        ("What is the name of the owner? Rome", "Ada"),
        ("What is the name of the owner? Bath", "Cem"),
    ]);
    let found = gather(
        "large files",
        "the name of the owner",
        &mut Both(&mut app, model),
        TODAY,
    );
    assert_eq!(found, Ok(vec!["Ada".to_owned(), "Cem".to_owned()]));
    assert!(app.happened.is_empty());
}

#[test]
fn a_letter_keeps_the_day() {
    let mut app = App::new(&[("Rome", "large")]);
    app.page = "Letters".into();
    let model = vec![
        ("What goes into \"Text\"", "Spring concert"),
        ("What goes into \"To\"", "Ada"),
        ("Form:", "yes"),
    ];
    let outcome = go(
        &mut app,
        model,
        &[act("write to Ada about the spring concert on 20 March")],
    );
    assert_eq!(
        app.happened,
        ["sent Ada: The spring concert on 20 March"],
        "{outcome:?}"
    );
}

#[test]
fn a_step_still_knows_whose_it_is() {
    let find = Part::Find("Which day does Pia ask for?".into());
    let request = "Pia wants her car earlier, change the due date to the day she asks for";
    let plan = [find.clone(), act("change the due date to that day")];
    assert_eq!(
        in_your_words(request, &plan),
        [find, act("change the due date of Pia to that day")]
    );
}

#[test]
fn more_than_one_of_something_still_has_its_name() {
    let mut app = App::new(&[("Oil filter", "14"), ("Side door", "1")]);
    app.page = "Letters".into();
    let outcome = go(&mut app, vec![], &[act("star 4 oil filters")]);
    assert_eq!(app.happened, ["starred Oil filter"], "{outcome:?}");
}

#[test]
fn finds_the_thing_of_someone() {
    let mut app = App::new(&[
        ("Fiat Panda", "Luca Conti | due 7 January"),
        ("VW Golf", "Pia Sommer | due 5 January"),
    ]);
    app.has_dates = true;
    app.page = "Letters".into();
    let model = vec![("What goes into \"Date\"", "2027-01-04"), ("Form:", "yes")];
    let outcome = go(&mut app, model, &[act("change the due date of Pia to 4 January")]);
    assert_eq!(
        app.happened,
        ["wrote 2027-01-04", "4 on VW Golf"],
        "{} {outcome:?}",
        app.page
    );
}

#[test]
fn a_checkbox_in_a_form_is_saved_with_it() {
    let mut app = App::new(&[("Rome", "1 person"), ("Oslo", "2 people")]);
    app.asks_first = Some(false);
    let outcome = go(&mut app, vec![], &[act("mark Oslo as paid")]);
    assert_eq!(app.happened, ["saved 6 on Oslo, paid true"], "{outcome:?}");
}

#[test]
fn says_yes_when_an_app_asks_whether_you_are_sure() {
    let mut app = App::new(&[("Rome", "1 person"), ("Oslo", "2 people")]);
    app.asks_first = Some(false);
    let outcome = go(&mut app, vec![], &[act("cancel the booking of Oslo")]);
    assert_eq!(app.happened, ["chose 8 on Oslo, paid false"], "{outcome:?}");
}

#[test]
fn a_thing_that_has_a_name_is_not_a_question() {
    let plan = [
        Part::Find("Helen Brandt's booking".into()),
        Part::Do("cancel it".into()),
    ];
    let request = "Cancel the booking of Helen Brandt";
    assert_eq!(
        in_your_words(request, &plan),
        [act("cancel the booking of Helen Brandt")]
    );
    let plan = [
        Part::Find("When does June leave?".into()),
        Part::Do("extend it".into()),
    ];
    assert_eq!(in_your_words("Extend it to the day June leaves", &plan), plan);
}

#[test]
fn what_a_field_says_is_read_without_its_quotes() {
    let mut app = App::new(&[]);
    app.page = "Oslo".into();
    app.inside = Some(("Oslo", "list State: \"dirty\""));
    let outcome = go(
        &mut app,
        vec![("State: dirty", "It is dirty.")],
        &[Part::Find("Is Oslo clean?".into())],
    );
    assert_eq!(outcome, Ok(Outcome::Answer("It is dirty.".into())));
}

#[test]
fn an_order_for_a_room_is_not_made_on_the_page_of_the_room() {
    let mut app = App::new(&[("Room 301", "suite"), ("Room 302", "single")]);
    app.has_orders = true;
    let model = vec![
        ("What goes into \"Room\"", "Room 301"),
        ("What goes into \"What\"", "a pot of coffee"),
    ];
    let outcome = go(&mut app, model, &[act("order a pot of coffee for room 301")]);
    assert_eq!(app.happened, ["sent Room 301: a pot of coffee"], "{outcome:?}");
}

#[test]
fn a_form_that_opens_is_not_a_question() {
    let mut app = App::new(&[]);
    let before = app.see().unwrap();
    let with = |things: Vec<Thing>| Sight::new(vec![Row::text("Books")], things);
    let (field, add, back) = (
        thing(7, "field", "Title"),
        thing(8, "button", "Add book"),
        thing(9, "button", "Back"),
    );
    let form = with(vec![field, add.clone(), back.clone()]);
    assert_eq!(doing::says_yes("add the book Rome", &before, &form), None);
    assert_eq!(
        doing::says_yes("add the book Rome", &before, &with(vec![add, back])),
        Some(8)
    );
}

#[test]
fn one_day_goes_into_one_field() {
    let date = |id: usize, name: &str| Thing {
        format: "date".into(),
        ..thing(id, "field", name)
    };
    let fields = [date(1, "Arrival"), date(2, "Departure")];
    let takes = |what: &str| {
        fields
            .each_ref()
            .map(|field| doing::takes_day(what, &fields, field))
    };
    assert_eq!(takes("extend June's booking to 11 January"), [false, true]);
    assert_eq!(takes("change the arrival of June to 11 January"), [true, false]);
    assert_eq!(
        takes("create a booking from 6 January to 9 January"),
        [true, true]
    );
    assert!(doing::takes_day(
        "move it to 11 January",
        &fields[..1],
        &fields[0]
    ));
}

#[test]
fn a_remark_goes_into_the_only_empty_field() {
    let mut app = App::new(&[("Rome", "1 person"), ("Oslo", "2 people")]);
    app.asks_first = Some(false);
    app.is_paid = true;
    app.guest = "Oslo";
    let outcome = go(
        &mut app,
        vec![],
        &[act("add to the booking of Oslo that he is allergic to nuts")],
    );
    assert_eq!(
        app.happened,
        ["wrote He is allergic to nuts", "saved 6 on Oslo, paid true"],
        "{outcome:?}"
    );
}

#[test]
fn from_one_day_to_another_is_read_without_a_model() {
    let days = |what: &str| doing::from_to(what, TODAY);
    let both = Some(["2027-01-06".to_owned(), "2027-01-09".to_owned()]);
    assert_eq!(
        days("create a booking: Lena, room 102, from 6 January to 9 January"),
        both
    );
    assert_eq!(days("book it from 6 to 9 January"), both);
    assert_eq!(days("book it from January 6 until January 9"), both);
    assert_eq!(days("move it from room 6 to room 9"), None);
}

fn guests() -> App {
    let mut app = App::new(&[
        ("Helen", "Arrival: 3 Jan | Departure: 7 Jan"),
        ("Igor", "Arrival: 2 Jan | Departure: 5 Jan"),
        ("June", "Arrival: 8 Jan | Departure: 10 Jan"),
        ("Karim", "Arrival: 12 Jan | Departure: 15 Jan"),
    ]);
    app.page = "Letters".into();
    app
}

#[test]
fn days_are_compared_without_a_model() {
    let ask = |question: &str| go(&mut guests(), vec![], &[Part::Find(question.into())]);
    let says = |names: &str| Ok(Outcome::Answer(names.into()));
    assert_eq!(ask("Who arrives after 7 January?"), says("June, Karim"));
    assert_eq!(ask("Who leaves before 8 January?"), says("Helen, Igor"));
    assert_eq!(ask("Which files arrive on 12 January?"), says("Karim"));
    assert_eq!(ask("Who departs this week?"), says("Helen, Igor, June"));
    assert!(ask("Who arrives after 20 January?").is_err());
}

#[test]
fn goes_through_all_with_such_a_day() {
    let mut app = guests();
    let plan = [each("files that arrive after 7 January"), act("star it")];
    let outcome = go(&mut app, vec![("Say it again", "star it")], &plan);
    assert_eq!(app.happened.len(), 2, "{outcome:?}");
}

#[test]
fn a_page_without_the_name_does_not_answer_a_question_about_someone() {
    let model = || {
        vec![
            ("Room 102 | dirty", "Room 102 is dirty."),
            ("does not close", "The window does not close."),
        ]
    };
    let question = || [Part::Find("What is wrong in Helen's room?".into())];
    let mut app = App::new(&[("Room 102", "dirty"), ("Room 201", "clean")]);
    assert!(go(&mut app, model(), &question()).is_err());
    let mut app = App::new(&[("Room 102", "dirty"), ("Window", "from Helen")]);
    app.inside = Some(("Window", "The window does not close. Helen"));
    let answer = Outcome::Answer("The window does not close.".into());
    assert_eq!(go(&mut app, model(), &question()), Ok(answer));
}

#[test]
fn not_paid_is_not_paid() {
    let all = [
        ("Nora", "Fee paid"),
        ("Tom", "Fee not paid"),
        ("Omar", "Fee not paid"),
    ];
    let which = |things: &str| go(&mut App::new(&all), vec![], &[each(things)]);
    let says = |names: &str| Ok(Outcome::Answer(names.into()));
    assert_eq!(which("files that have not paid"), says("Tom, Omar"));
    assert_eq!(which("files that have paid"), says("Nora"));
}

#[test]
fn what_a_question_asks_is_one_word_away() {
    let mut app = App::new(&[]);
    let before = app.see().unwrap();
    let with = |names: [&str; 2]| {
        let things = names
            .iter()
            .enumerate()
            .map(|(i, name)| thing(7 + i, "button", name));
        Sight::new(vec![Row::text("Remove Ida?")], things.collect())
    };
    assert_eq!(
        doing::says_yes("remove Ida", &before, &with(["Remove", "Close"])),
        Some(7)
    );
    assert_eq!(
        doing::says_yes("cancel the booking", &before, &with(["Cancel", "Cancel booking"])),
        Some(8)
    );
    assert_eq!(
        doing::says_yes("remove Ida", &before, &with(["Save", "Close"])),
        None
    );
}

#[test]
fn a_list_beside_a_name_is_for_it() {
    let list = |id: usize, name: &str| Thing {
        value: "open".into(),
        options: vec!["open".into(), "closed".into()],
        ..thing(id, "list", name)
    };
    let rows = vec![
        Row::text("Courts"),
        Row::new("Court 1 | [1] list State of Court 1: \"open\"", &[1]),
        Row::new("Court 2 | [2] list State of Court 2: \"open\"", &[2]),
    ];
    let sight = Sight::new(
        rows,
        vec![list(1, "State of Court 1"), list(2, "State of Court 2")],
    );
    let choice = |what: &str| doing::choice_in_row(what, &sight);
    assert_eq!(choice("close Court 2"), Some((2, "closed".to_owned())));
    assert_eq!(choice("set Court 1 to closed"), Some((1, "closed".to_owned())));
    assert_eq!(choice("close Court 3"), None);
    assert_eq!(choice("clean Court 2"), None);
}

#[test]
fn some_more_or_less_is_so_many_clicks() {
    let things = vec![
        thing(1, "button", "One less: Rackets"),
        thing(2, "button", "One more: Rackets"),
        thing(3, "button", "−"),
        thing(4, "button", "+"),
    ];
    let rows = vec![
        Row::text("Equipment"),
        Row::new(
            "Rackets | 8 left | [1] button One less: Rackets | [2] button One more: Rackets",
            &[1, 2],
        ),
        Row::new("Ball boxes | 14 left | [3] button − | [4] button +", &[3, 4]),
    ];
    let sight = Sight::new(rows, things);
    let clicks = |what: &str| doing::more_or_less(what, &sight);
    assert_eq!(clicks("take 3 rackets out of the equipment"), Some((1, 3)));
    assert_eq!(clicks("add two ball boxes to the equipment"), Some((4, 2)));
    assert_eq!(clicks("add 2 nets to the equipment"), None);
    assert_eq!(clicks("take 300 rackets out of the equipment"), None);
    assert_eq!(clicks("take the rackets out of the equipment"), None);
}

#[test]
fn a_number_that_the_plan_lost_is_still_in_your_words() {
    let plan = [act("take rackets out of the equipment")];
    let request = "Take 3 rackets out of the equipment";
    assert_eq!(
        in_your_words(request, &plan),
        [act("take 3 rackets out of the equipment")]
    );
    // What the model really planned.
    let plan = [
        each("rackets in the equipment"),
        act("take it out"),
        Part::End,
        act("take it out"),
        act("take it out"),
    ];
    assert_eq!(
        in_your_words(request, &plan),
        [act("take 3 rackets out of the equipment")]
    );
}

#[test]
fn some_of_them_is_not_done_with_one_click() {
    let mut app = App::new(&[("Rome", "8 left")]);
    let outcome = go(
        &mut app,
        vec![("Do: remove", "click 3")],
        &[act("remove 3 rome from the list")],
    );
    assert_eq!(app.happened, [""; 0], "{outcome:?}");
    assert!(outcome.is_err());
}

#[test]
fn a_line_that_cannot_be_opened_can_have_the_name_too() {
    let mut app = App::new(&[("Helen", "adult"), ("Igor", "child")]);
    app.inside = Some(("Letters", "The Salt Road, for Helen, open"));
    let model = vec![("The Salt Road, for Helen", "The Salt Road")];
    let question = [Part::Find("Which file does Helen wish for?".into())];
    assert_eq!(
        go(&mut app, model, &question),
        Ok(Outcome::Answer("The Salt Road".into()))
    );
}

fn deletes(names: &[&'static str]) -> Vec<(&'static str, &'static str)> {
    let all = [
        ("with it: Rome", "delete Rome"),
        ("with it: Oslo", "delete Oslo"),
        ("with it: Kyiv", "delete Kyiv"),
    ];
    all.into_iter()
        .filter(|(asked, _)| names.iter().any(|name| asked.ends_with(name)))
        .collect()
}

#[test]
fn looks_once_more_whether_all_are_gone() {
    // The list shows only two at once.
    let mut app = App::new(&[
        ("Rome", "photo"),
        ("Oslo", "photo"),
        ("Kyiv", "photo"),
        ("Bern", "letter"),
    ]);
    app.shows = Some(2);
    let plan = [each("photo files"), act("delete it")];
    let outcome = go(&mut app, deletes(&["Rome", "Oslo", "Kyiv"]), &plan);
    assert_eq!(
        app.happened,
        ["deleted Rome", "deleted Oslo", "deleted Kyiv"],
        "{outcome:?}"
    );
    assert!(outcome.is_ok());
}

#[test]
fn what_is_still_there_is_not_done() {
    let mut app = App::new(&[("Rome", "photo"), ("Oslo", "photo")]);
    app.stays = "Oslo";
    let plan = [each("photo files"), act("delete it")];
    let outcome = go(&mut app, deletes(&["Rome", "Oslo"]), &plan);
    assert!(
        matches!(&outcome, Err(Outcome::Stuck(why)) if why.contains("still there: Oslo") && why.contains("delete Rome")),
        "{outcome:?}"
    );
    assert_eq!(app.happened.len(), 2);
}

#[test]
fn a_last_look_is_only_for_what_goes_away() {
    let mut app = App::new(&[("Rome", "photo"), ("Oslo", "photo"), ("Kyiv", "photo")]);
    app.shows = Some(2);
    let plan = [each("photo files"), act("star it")];
    go(&mut app, vec![("Say it again", "star it")], &plan).unwrap();
    assert_eq!(app.happened.len(), 2);
}

#[test]
fn what_it_decided_against_stays() {
    let mut app = App::new(&[("Rome", "photo"), ("Oslo", "photo")]);
    let mut both = Both(&mut app, Model::default());
    let mut long = Long::new(&mut both, TODAY);
    long.at = Some("Files".into());
    let list = long.list().unwrap();
    assert_eq!(long.new_in(&list, "photo files", SURE).unwrap().len(), 0);
}

#[test]
fn does_not_say_done_if_there_are_ever_more() {
    let names: Vec<&'static str> = (0..14)
        .map(|n| &*format!("{}ome", (b'a' + n) as char).leak())
        .collect();
    let files: Vec<(&'static str, &'static str)> = names.iter().map(|name| (*name, "photo")).collect();
    let mut app = App::new(&files);
    app.shows = Some(1);
    let again = names.iter().map(|name| {
        let (asked, says) = (format!("with it: {name}"), format!("delete {name}"));
        (&*asked.leak(), &*says.leak())
    });
    let outcome = go(
        &mut app,
        again.collect(),
        &[each("photo files"), act("delete it")],
    );
    assert!(
        matches!(&outcome, Err(Outcome::Stuck(why)) if why.contains("There are more")),
        "{outcome:?}"
    );
}

#[test]
fn the_first_two_are_not_two_more_afterwards() {
    let more = |what: &str| {
        let mut app = App::new(&[("Rome", "photo"), ("Oslo", "photo"), ("Kyiv", "photo")]);
        app.shows = Some(2);
        let mut both = Both(&mut app, Model(vec![("photo", "yes")]));
        let mut long = Long::new(&mut both, TODAY);
        long.at = Some("Files".into());
        let list = long.list().unwrap();
        // Rome is gone, and Kyiv moves up.
        long.app.press(3).unwrap();
        long.app.press(3).unwrap();
        long.new_in(&list, what, SURE).unwrap().len()
    };
    assert_eq!(more("photo files"), 1);
    assert_eq!(more("first two photo files"), 0);
}

/// Something on a page of a `Site`.
#[derive(Clone)]
enum Bit {
    Says(&'static str),
    /// A link, what stands beside it, and the page it opens.
    To(&'static str, &'static str, &'static str),
    /// A button, and the page it opens, if it does not do anything.
    Press(&'static str, Option<&'static str>),
    /// A text, and a button in the same line.
    Beside(&'static str, &'static str),
    Field(&'static str, &'static str),
    Time(&'static str, &'static str),
    Date(&'static str, &'static str),
    List(&'static str, &'static str, &'static [&'static str]),
}
/// An app made of pages. The first ones are its parts.
struct Site {
    /// What it asked before it did something, and whether you say yes.
    asked: Vec<String>,
    says_no: bool,
    parts: usize,
    pages: Vec<(&'static str, Vec<Bit>)>,
    at: usize,
    happened: Vec<String>,
}
fn site(parts: usize, pages: Vec<(&'static str, Vec<Bit>)>) -> Site {
    Site {
        asked: vec![],
        says_no: false,
        parts,
        pages,
        at: 0,
        happened: vec![],
    }
}
impl World for Site {
    fn sure(&mut self, doing: &str, why: &str) -> Result<(), Outcome> {
        self.asked.push(format!("{doing}: {why}"));
        if self.says_no {
            Err(Outcome::Declined(doing.into()))
        } else {
            Ok(())
        }
    }
    fn see(&mut self) -> Result<Sight, Outcome> {
        let mut things: Vec<Thing> = vec![];
        for (i, (name, _)) in self.pages[..self.parts].iter().enumerate() {
            things.push(thing(i, "link", name));
        }
        let ids: Vec<usize> = (0..self.parts).collect();
        let mut rows = vec![Row::around("Parts", &ids)];
        let (title, bits) = &self.pages[self.at];
        rows.push(Row::text(title));
        for (i, bit) in bits.iter().enumerate() {
            let id = 100 + i;
            let (text, new) = match bit {
                Bit::Says(text) => {
                    rows.push(Row::text(text));
                    continue;
                }
                Bit::To(name, beside, _) => (format!("[{id}] {name} | {beside}"), thing(id, "link", name)),
                Bit::Press(name, _) => (format!("[{id}] button {name}"), thing(id, "button", name)),
                Bit::Beside(text, name) => (
                    format!("{text} | [{id}] button {name}"),
                    thing(id, "button", name),
                ),
                Bit::Field(name, value) => (
                    format!("[{id}] field {name}: \"{value}\""),
                    Thing {
                        value: (*value).into(),
                        ..thing(id, "field", name)
                    },
                ),
                Bit::Time(name, value) => (
                    format!("[{id}] field {name}: \"{value}\""),
                    Thing {
                        value: (*value).into(),
                        format: "time".into(),
                        ..thing(id, "field", name)
                    },
                ),
                Bit::Date(name, value) => (
                    format!("[{id}] field {name}: \"{value}\""),
                    Thing {
                        value: (*value).into(),
                        format: "date".into(),
                        ..thing(id, "field", name)
                    },
                ),
                Bit::List(name, value, options) => (
                    format!("[{id}] list {name}: \"{value}\""),
                    Thing {
                        value: (*value).into(),
                        options: options.iter().map(|option| (*option).into()).collect(),
                        ..thing(id, "list", name)
                    },
                ),
            };
            rows.push(Row::new(&text, &[id]));
            things.push(new);
        }
        Ok(Sight::new(rows, things))
    }
    fn press(&mut self, id: usize) -> Result<(), Outcome> {
        let to = if id < self.parts {
            Some(self.pages[id].0)
        } else {
            match self.pages[self.at].1[id - 100].clone() {
                Bit::To(_, _, to) => Some(to),
                Bit::Press(_, Some(to)) => Some(to),
                Bit::Beside(text, name) => {
                    self.happened.push(format!("{text}: {name}"));
                    None
                }
                Bit::Press(name, None) => {
                    self.happened.push(format!("{name} on {}", self.pages[self.at].0));
                    // What was sent is gone from the form.
                    for bit in &mut self.pages[self.at].1 {
                        if let (Bit::Field(_, value), true) = (bit, name.starts_with("Send")) {
                            *value = "";
                        }
                    }
                    None
                }
                _ => None,
            }
        };
        if let Some(to) = to {
            self.at = self
                .pages
                .iter()
                .position(|(name, _)| *name == to)
                .expect("there is this page");
        }
        Ok(())
    }
    fn write(&mut self, id: usize, text: &str) -> Result<(), Outcome> {
        let bit = &mut self.pages[self.at].1[id - 100];
        let (Bit::Field(name, value)
        | Bit::Time(name, value)
        | Bit::Date(name, value)
        | Bit::List(name, value, _)) = bit
        else {
            panic!("nothing can be written there")
        };
        self.happened.push(format!("{name}: {text}"));
        *value = text.to_owned().leak();
        Ok(())
    }
}
/// What happened, and what it says about it.
fn done_on(
    mut site: Site,
    says: &[(&'static str, &'static str)],
    request: &str,
    plan: &[Part],
) -> (Vec<String>, String) {
    let mut both = Both(&mut site, Model(says.to_vec()));
    let end = carry_out(request, plan, &mut both, TODAY).unwrap_or_else(|end| end);
    (site.happened, format!("{end:?}"))
}
fn only(what: &str) -> Vec<Part> {
    vec![Part::Do(what.into())]
}

#[test]
fn a_way_back_that_has_your_word_in_it_is_no_result() {
    let court = vec![
        Bit::Says("Free all day"),
        Bit::Press("All courts", Some("Courts")),
    ];
    let app = site(
        1,
        vec![
            ("Courts", vec![Bit::To("Court 2", "free", "Court 2")]),
            ("Court 2", court),
        ],
    );
    let what = "close court 2";
    let (happened, end) = done_on(app, &[("", "click 101")], what, &only(what));
    assert!(happened.is_empty());
    assert!(end.starts_with("Stuck"), "{end}");
}

#[test]
fn the_page_that_a_line_opened_is_about_it_whatever_its_title() {
    let lines = vec![
        Bit::To("2 tents", "Ada Holm, 5 January", "Tents for Ada Holm"),
        Bit::To("9 chairs", "Ben Ott, 6 January", "Chairs for Ben Ott"),
    ];
    let page = || {
        vec![
            Bit::Press("Cancel rental", None),
            Bit::Press("All rentals", Some("Rentals")),
        ]
    };
    let pages = || {
        vec![
            ("Rentals", lines.clone()),
            ("Tents for Ada Holm", page()),
            ("Chairs for Ben Ott", page()),
        ]
    };
    let what = "cancel the rental of 9 chairs";
    let (happened, end) = done_on(site(1, pages()), &[], what, &only(what));
    assert_eq!(happened, ["Cancel rental on Chairs for Ben Ott"], "{end}");
}

#[test]
fn whose_thing_it_is_tells_which_line_you_mean() {
    let page = || vec![Bit::Press("Mark as returned", None)];
    let app = site(
        2,
        vec![
            (
                "Rentals",
                vec![
                    Bit::To("2 camping tents", "Ada Holm, open", "Camping tents for Ada Holm"),
                    Bit::To("1 camping stove", "Ada Holm, open", "Camping stove for Ada Holm"),
                    Bit::To("4 camping tents", "Ben Ott, open", "Camping tents for Ben Ott"),
                ],
            ),
            (
                "Things",
                vec![Bit::To("Camping tents", "12 left", "Camping tents")],
            ),
            ("Camping tents for Ada Holm", page()),
            ("Camping stove for Ada Holm", page()),
            ("Camping tents for Ben Ott", page()),
            ("Camping tents", vec![Bit::Says("12 left")]),
        ],
    );
    let what = "mark Ben's camping tents as returned";
    let (happened, end) = done_on(app, &[], what, &only(what));
    assert_eq!(
        happened,
        ["Mark as returned on Camping tents for Ben Ott"],
        "{end}"
    );
}

#[test]
fn reports_and_bookings_begin_with_their_own_button() {
    let form = vec![
        Bit::List("Where", "Hall", &["Hall", "Kitchen"]),
        Bit::Field("What happened", ""),
        Bit::Press("Save report", None),
    ];
    let app = site(
        2,
        vec![
            (
                "Rooms",
                vec![
                    Bit::To("Hall", "large", "Hall"),
                    Bit::To("Kitchen", "small", "Kitchen"),
                ],
            ),
            ("Damages", vec![Bit::Press("Report a damage", Some("New report"))]),
            ("Hall", vec![]),
            ("Kitchen", vec![]),
            ("New report", form),
        ],
    );
    let what = "report a broken window in the kitchen";
    let (happened, end) = done_on(app, &[("\"What happened\"", "Broken window")], what, &only(what));
    assert_eq!(
        happened,
        [
            "Where: Kitchen",
            "What happened: Broken window",
            "Save report on New report"
        ],
        "{end}"
    );
}

#[test]
fn a_number_goes_into_one_field_and_a_choice_that_nobody_named_stays() {
    let form = vec![
        Bit::Field("How many", "4"),
        Bit::Field("Remark", ""),
        Bit::List("Speed", "normal", &["normal", "express"]),
        Bit::Press("Save rental", None),
    ];
    let app = site(
        1,
        vec![
            ("Rentals", vec![Bit::To("Tents", "Ada Holm", "Tents")]),
            ("Tents", form),
        ],
    );
    let what = "change the rental of tents to 6 tents";
    let says = [
        ("\"How many\"?", "6"),
        ("\"Remark\"?", "6"),
        ("\"Speed\"?", "express"),
        ("Form:", "yes"),
    ];
    let (happened, end) = done_on(app, &says, what, &only(what));
    assert_eq!(happened, ["How many: 6", "Save rental on Tents"], "{end}");
}

#[test]
fn one_new_thing_with_its_details_is_its_own_plan() {
    let form = || {
        vec![
            Bit::List("Customer", "Ben Ott", &["Ben Ott", "Ada Holm"]),
            Bit::Field("How many", "1"),
            Bit::Press("Create rental", None),
        ]
    };
    let app = || {
        let begin = Bit::Press("New rental", Some("A new rental"));
        site(1, vec![("Rentals", vec![begin]), ("A new rental", form())])
    };
    // The model lost the number.
    let says = [("\"How many\"?", "3")];
    let plan = only("create a rental for Ada Holm");
    let (happened, end) = done_on(app(), &says, "Create a rental for Ada Holm: 3 tents", &plan);
    let all = [
        "Customer: Ada Holm",
        "How many: 3",
        "Create rental on A new rental",
    ];
    assert_eq!(happened, all, "{end}");
    // Two things are no plan of one step.
    let two = "Create a rental for Ada Holm: 3 tents, and tell Ben about it";
    let (happened, end) = done_on(app(), &says, two, &plan);
    assert!(happened.is_empty() && end.contains("not sure"), "{end}");
}

#[test]
fn a_reminder_for_someone_is_a_message_and_one_for_you_is_not() {
    assert_eq!(
        whom("remind Ada Holm that the tents are due").as_deref(),
        Some("ada holm")
    );
    assert!(super::words::may_press(
        "Send mail",
        "remind Ada Holm that the tents are due"
    ));
    assert_eq!(whom("remind me to call Ada"), None);
    assert_eq!(whom("remind me that the tents are due"), None);
}

#[test]
fn what_someone_suggests_is_in_their_letter_and_not_in_the_list() {
    let mut app = site(
        2,
        vec![
            ("Rentals", vec![Bit::To("Tents", "Ada Holm, 7 January", "Tents")]),
            ("Mail", vec![Bit::To("Another day", "Ada Holm", "Another day")]),
            ("Tents", vec![Bit::Says("7 January")]),
            (
                "Another day",
                vec![Bit::Says("Is 11 January fine for the rental? Ada Holm")],
            ),
        ],
    );
    let mut both = Both(&mut app, Reads);
    let mut long = Long::new(&mut both, TODAY);
    let day = long
        .find("Which day for the rental does Ada Holm suggest?", false)
        .unwrap();
    assert_eq!(day.as_deref(), Some("11 January"));
}
/// Finds the first day on the page.
struct Reads;
impl Helper for Reads {
    fn say(&mut self, _: Lesson, _: &str, _: &str) -> Result<String, Outcome> {
        Ok("no".into())
    }
    fn likely(&mut self, _: Lesson, _: &str) -> Result<f64, Outcome> {
        Ok(0.0)
    }
    fn read(&mut self, _: &str, page: &str, _: Day) -> Result<Option<String>, Outcome> {
        Ok(["11 January", "7 January"]
            .into_iter()
            .find(|day| page.contains(day))
            .map(Into::into))
    }
    fn things(&mut self, _: &str, _: &str) -> Result<Vec<String>, Outcome> {
        Ok(vec![])
    }
}

fn rentals() -> Site {
    let page = |text| vec![Bit::Says(text)];
    let letter = vec![
        Bit::Field("To", ""),
        Bit::Field("Text", ""),
        Bit::Press("Send letter", None),
    ];
    site(
        4,
        vec![
            (
                "Rentals",
                vec![
                    Bit::To(
                        "2 tents",
                        "Ada Holm, 5 January, open, not paid",
                        "Tents for Ada Holm",
                    ),
                    Bit::To("9 chairs", "Ben Ott, 6 January, open, paid", "Chairs for Ben Ott"),
                    Bit::To(
                        "1 stove",
                        "Cem Arslan, 7 January, open, not paid",
                        "Stove for Cem Arslan",
                    ),
                ],
            ),
            (
                "Things",
                vec![
                    Bit::To("Tents", "camping, 20 EUR, 3 left", "Tents"),
                    Bit::To("Stove", "camping, 5 EUR, sold out", "Stove"),
                    Bit::To("Lantern", "camping, 8 EUR, 2 left", "Lantern"),
                    Bit::To("Chairs", "garden, 2 EUR, 60 left", "Chairs"),
                ],
            ),
            (
                "People",
                vec![
                    Bit::To("Ada Holm", "Oak Lane 4", "Ada Holm"),
                    Bit::To("Ben Ott", "Mill Street 9", "Ben Ott"),
                    Bit::To("Cem Arslan", "Market Square 1", "Cem Arslan"),
                ],
            ),
            ("Letters", vec![Bit::Press("New letter", Some("A new letter"))]),
            ("Tents for Ada Holm", page("not paid")),
            ("Chairs for Ben Ott", page("paid")),
            ("Stove for Cem Arslan", page("not paid")),
            ("Tents", page("20 EUR")),
            ("Stove", page("5 EUR")),
            ("Lantern", page("8 EUR")),
            ("Chairs", page("2 EUR")),
            ("Ada Holm", page("Oak Lane 4")),
            ("Ben Ott", page("Mill Street 9")),
            ("Cem Arslan", page("Market Square 1")),
            ("A new letter", letter),
        ],
    )
}

#[test]
fn a_letter_about_something_goes_to_the_one_it_belongs_to() {
    let plan = [
        each("rental that is not paid yet"),
        act("write to it that it is due"),
        Part::End,
    ];
    let says = [
        ("with it: Ada Holm", "write to Ada Holm that it is due"),
        ("with it: Cem Arslan", "write to Cem Arslan that it is due"),
        ("with it: 2 tents", "write to 2 tents that it is due"),
        ("with it: 1 stove", "write to 1 stove that it is due"),
    ];
    let request = "Write to everyone whose rental is not paid yet that it is due";
    let (happened, end) = done_on(rentals(), &says, request, &plan);
    let to: Vec<&String> = happened.iter().filter(|did| did.starts_with("To: ")).collect();
    assert_eq!(to, ["To: Ada Holm", "To: Cem Arslan"], "{end}");
}

#[test]
fn what_is_not_in_the_list_you_named_is_not_looked_for_elsewhere() {
    let mut app = rentals();
    let mut both = Both(
        &mut app,
        Model(vec![("Line: Tents", "yes"), ("Looking for", "1")]),
    );
    let found = Long::new(&mut both, TODAY).each("rentals that are broken", SURE, None, false);
    assert_eq!(found.unwrap(), []);
}

#[test]
fn what_is_not_sold_out_is_all_that_does_not_say_so() {
    let mut app = rentals();
    let mut both = Both(&mut app, Model(vec![]));
    let mut long = Long::new(&mut both, TODAY);
    long.go_to("things").unwrap();
    let one = long
        .pick(Best::Cheapest, "camping things that are not sold out")
        .unwrap();
    assert_eq!(one.map(|(name, _)| name).as_deref(), Some("Lantern"));
}

#[test]
fn the_plan_keeps_what_you_said() {
    let find = |what: &str| Part::Find(what.into());
    // The model forgot what "it" is.
    assert_eq!(
        in_your_words(
            "Move Ada's rental to the day she asks for",
            &[
                find("When does Ada ask for her rental?"),
                act("move it to that day")
            ]
        ),
        [
            find("Which day does Ada ask for?"),
            act("move Ada's rental to that day")
        ]
    );
    // The one who wrote it is not the one.
    assert_eq!(
        in_your_words(
            "Give the rental on Friday to the one who can do it, Ben wrote me who that is",
            &[find("Who can do the rental on Friday?"), act("give it to Ben")]
        ),
        [
            find("Who can do the rental on Friday, as Ben wrote?"),
            act("give the rental on Friday to that person")
        ]
    );
    // One thing after the other.
    assert_eq!(
        in_your_words(
            "What is the address of the customer who rented the chairs?",
            &[find(
                "Which address does the customer who rented the chairs have?"
            )]
        ),
        [
            find("Which customer rented the chairs?"),
            find("What is the address of that customer?")
        ]
    );
    assert_eq!(
        in_your_words(
            "What is the cheapest lamp that is not sold out, and how many are left?",
            &[
                find("Cheapest lamp that is not sold out?"),
                find("How many are left of that lamp?")
            ]
        ),
        [
            Part::Pick(Best::Cheapest, "lamp that is not sold out".into()),
            find("How many are left of that lamp?")
        ]
    );
    assert_eq!(
        in_your_words(
            "Create a rental for Ada Holm: 3 tents for 15 January",
            &[each("Ada Holm's tents"), act("rent it"), act("rent it")]
        ),
        [act("create a rental for Ada Holm: 3 tents for 15 January")]
    );
}

#[test]
fn a_question_about_all_of_them_is_answered_for_each() {
    let mut app = rentals();
    let plan = [
        Part::Find("Which things are for camping?".into()),
        Part::Find("What do they cost?".into()),
    ];
    let mut both = Both(&mut app, Prices);
    let end = carry_out(
        "Which things are for camping, and what do they cost?",
        &plan,
        &mut both,
        TODAY,
    );
    let says = "Tents: 20 EUR, Stove: 5 EUR, Lantern: 8 EUR";
    assert_eq!(end, Ok(Outcome::Answer(says.into())));
}
/// Finds the price on a page.
struct Prices;
impl Helper for Prices {
    fn say(&mut self, _: Lesson, _: &str, _: &str) -> Result<String, Outcome> {
        Ok("no".into())
    }
    fn likely(&mut self, _: Lesson, _: &str) -> Result<f64, Outcome> {
        Ok(0.0)
    }
    fn read(&mut self, _: &str, page: &str, _: Day) -> Result<Option<String>, Outcome> {
        let price = page.split(", ").find(|part| part.ends_with(" EUR"));
        Ok(price.map(Into::into))
    }
    fn things(&mut self, _: &str, _: &str) -> Result<Vec<String>, Outcome> {
        Ok(vec![])
    }
}

#[test]
fn the_time_you_say_is_the_time_it_writes() {
    let form = vec![Bit::Time("At", "17:00"), Bit::Press("Save rental", None)];
    let app = site(
        1,
        vec![
            ("Rentals", vec![Bit::To("Tents", "Ada Holm", "Tents")]),
            ("Tents", form),
        ],
    );
    let what = "move the rental of tents to 18:00";
    let (happened, end) = done_on(app, &[("\"At\"?", "18:30"), ("Form:", "yes")], what, &only(what));
    assert_eq!(happened, ["At: 18:00", "Save rental on Tents"], "{end}");
}

#[test]
fn something_new_is_not_the_line_that_sounds_like_it() {
    let app = site(
        1,
        vec![
            (
                "Rentals",
                vec![
                    Bit::Press("New rental", Some("A new rental")),
                    Bit::To("Tents", "large, shelf 4", "Tents"),
                    Bit::To("Stove", "small, shelf 2", "Stove"),
                ],
            ),
            (
                "Tents",
                vec![Bit::Field("Name", "Tents"), Bit::Press("Save", None)],
            ),
            ("Stove", vec![]),
            (
                "A new rental",
                vec![Bit::Field("Name", ""), Bit::Press("Add it", None)],
            ),
        ],
    );
    let what = "add the rental Lantern on shelf 4";
    let says = [
        ("\"Name\"?", "Lantern"),
        ("Press: New rental", "yes"),
        ("Do: add", "click 100"),
    ];
    let (happened, end) = done_on(app, &says, what, &only(what));
    assert_eq!(happened, ["Name: Lantern", "Add it on A new rental"], "{end}");
}

#[test]
fn what_the_page_says_counts_with_its_not() {
    let mut app = site(
        1,
        vec![
            (
                "People",
                vec![
                    Bit::To("Ada Holm", "Oak Lane", "Ada Holm"),
                    Bit::To("Ben Ott", "Mill Street", "Ben Ott"),
                ],
            ),
            ("Ada Holm", vec![Bit::Says("Answered yes")]),
            ("Ben Ott", vec![Bit::Says("Not answered")]),
        ],
    );
    let mut both = Both(&mut app, Model(vec![]));
    let found = Long::new(&mut both, TODAY).each("people who have not answered yet", SURE, None, false);
    let names: Vec<String> = found.unwrap().into_iter().map(|one| one.name).collect();
    assert_eq!(names, ["Ben Ott"]);
}

#[test]
fn a_place_in_the_words_is_not_the_list_of_the_things() {
    let mut app = site(
        2,
        vec![
            (
                "Rooms",
                vec![
                    Bit::To("Blue room", "large", "Blue room"),
                    Bit::To("Cellar", "dark", "Cellar"),
                ],
            ),
            (
                "Lessons",
                vec![
                    Bit::To("Violin", "blue room, 5 January", "Violin"),
                    Bit::To("Piano", "cellar, 6 January", "Piano"),
                ],
            ),
            ("Blue room", vec![]),
            ("Cellar", vec![]),
            ("Violin", vec![]),
            ("Piano", vec![]),
        ],
    );
    let model = Model(vec![("Line: [100] Violin", "yes"), ("Looking for", "1")]);
    let mut both = Both(&mut app, model);
    let found = Long::new(&mut both, TODAY).each("lessons in the blue room", SURE, None, false);
    let names: Vec<String> = found.unwrap().into_iter().map(|one| one.name).collect();
    assert_eq!(names, ["Violin"]);
}

#[test]
fn a_remark_goes_where_the_last_step_was() {
    let form = vec![
        Bit::Field("Day", "monday"),
        Bit::Field("Remark", ""),
        Bit::Press("Save rental", None),
    ];
    let lines = vec![
        Bit::To("2 tents", "Ada Holm", "Tents for Ada Holm"),
        Bit::To("9 chairs", "Ben Ott", "Chairs for Ben Ott"),
    ];
    let app = site(
        1,
        vec![
            ("Rentals", lines),
            ("Tents for Ada Holm", form),
            ("Chairs for Ben Ott", vec![]),
        ],
    );
    let plan = [
        act("set the day of Ada's rental to friday"),
        act("add a remark that it is a present"),
    ];
    let says = [
        ("Facts", "add a remark that Ada is a present"),
        ("\"Day\"? Now it is \"monday\"", "friday"),
    ];
    let request = "Set the day of Ada's rental to friday and add a remark that it is a present";
    let (happened, end) = done_on(app, &says, request, &plan);
    let save = "Save rental on Tents for Ada Holm";
    assert_eq!(
        happened,
        ["Day: friday", save, "Remark: It is a present", save],
        "{end}"
    );
}

#[test]
fn the_best_one_is_part_of_the_answer() {
    let mut app = rentals();
    let plan = [
        Part::Pick(Best::Cheapest, "things that are not sold out".into()),
        Part::Find("How many are left of it?".into()),
    ];
    let mut both = Both(
        &mut app,
        Model(vec![
            ("Say it again", "How many are left of Chairs?"),
            ("How many", "60 left"),
        ]),
    );
    let end = carry_out(
        "What is the cheapest thing that is not sold out, and how many are left?",
        &plan,
        &mut both,
        TODAY,
    );
    assert_eq!(end, Ok(Outcome::Answer("Chairs (2 EUR) 60 left".into())));
}

#[test]
fn who_did_something_is_in_the_line_that_says_both() {
    let mut app = rentals();
    app.pages[0]
        .1
        .push(Bit::To("3 lanterns", "Ben Ott, 9 January", "Chairs for Ben Ott"));
    let mut both = Both(&mut app, Model(vec![]));
    let mut long = Long::new(&mut both, TODAY);
    let who = |long: &mut Long, question: &str| long.who_did(question).unwrap();
    assert_eq!(who(&mut long, "Which customer rented the chairs?"), None);
    assert_eq!(
        who(&mut long, "Which people rented the chairs?").as_deref(),
        Some("Ben Ott")
    );
    app.pages[2].0 = "Customers";
    let mut both = Both(&mut app, Model(vec![]));
    let mut long = Long::new(&mut both, TODAY);
    assert_eq!(
        who(&mut long, "Which customer rented the chairs?").as_deref(),
        Some("Ben Ott")
    );
    assert_eq!(who(&mut long, "Which customer rented a boat?"), None);
}

#[test]
fn nothing_left_is_out_of_stock() {
    let mut app = site(
        1,
        vec![(
            "Stock",
            vec![
                Bit::To("Brake pads", "4 | 10 EUR", "Stock"),
                Bit::To("Oil filter", "0 | 20 EUR", "Stock"),
            ],
        )],
    );
    let mut both = Both(&mut app, Model(vec![]));
    let found = Long::new(&mut both, TODAY).each("part that is out of stock", SURE, None, true);
    let names: Vec<String> = found.unwrap().into_iter().map(|one| one.name).collect();
    assert_eq!(names, ["Oil filter"]);
}

#[test]
fn who_made_it_is_the_one_after_by() {
    let app = site(
        1,
        vec![
            ("Songs", vec![Bit::Press("Add a song", Some("New song"))]),
            (
                "New song",
                vec![
                    Bit::Field("Title", ""),
                    Bit::Field("Composer", ""),
                    Bit::Press("Add song", None),
                ],
            ),
        ],
    );
    let what = "add a song: Low Tide by Ada Holm, it is slow";
    let (happened, end) = done_on(app, &[("\"Title\"?", "Low Tide")], what, &only(what));
    assert_eq!(
        happened,
        ["Title: Low Tide", "Composer: Ada Holm", "Add song on New song"],
        "{end}"
    );
}

#[test]
fn nothing_is_cancelled_on_a_page_that_says_nothing_of_it() {
    let app = || {
        let page = |who| {
            let shop = Bit::List("Shop", "north", &["north", "south"]);
            vec![
                Bit::Says(who),
                shop,
                Bit::Press("Save rental", None),
                Bit::Press("Cancel rental", None),
            ]
        };
        let lines = vec![
            Bit::To("Tents", "5 January", "Tents"),
            Bit::To("Chairs", "6 January", "Chairs"),
        ];
        site(
            1,
            vec![
                ("Rentals", lines),
                ("Tents", page("for Ada Holm")),
                ("Chairs", page("for Ben Ott")),
            ],
        )
    };
    let says = [("Do: cancel", "click 100")];
    let what = "cancel Cem's Big Shop Delivery rental";
    let (happened, end) = done_on(app(), &says, what, &only(what));
    assert!(
        happened.is_empty() && end.starts_with("Stuck"),
        "{happened:?} {end}"
    );
    // It is on this page.
    let what = "cancel the rental of Ada";
    let (happened, end) = done_on(app(), &says, what, &only(what));
    assert_eq!(happened, ["Cancel rental on Tents"], "{end}");
}

#[test]
fn a_day_you_name_is_not_left_to_the_model() {
    let form = vec![Bit::Date("Day", ""), Bit::Press("Create rental", None)];
    let begin = Bit::Press("New rental", Some("A new rental"));
    let app = site(1, vec![("Rentals", vec![begin]), ("A new rental", form)]);
    let what = "create a rental on 11 January";
    let (happened, end) = done_on(app, &[("\"Day\"?", "1927-01-11")], what, &only(what));
    assert_eq!(
        happened,
        ["Day: 2027-01-11", "Create rental on A new rental"],
        "{end}"
    );
}

#[test]
fn to_save_an_order_is_not_to_order() {
    use super::words::may_press;
    assert!(may_press("Save order", "add the remark that it is a present"));
    assert!(may_press("Update booking", "move it to 5 January"));
    assert!(!may_press("Order now", "add the remark that it is a present"));
    assert!(!may_press("Save and pay", "add the remark that it is a present"));
    assert!(!may_press(
        "Save card and order",
        "add the remark that it is a present"
    ));
}

#[test]
fn a_plan_for_all_is_for_all() {
    let find = |what: &str| Part::Find(what.into());
    let one = |things: &str| Part::Each {
        things: things.into(),
        only_one: true,
    };
    assert_eq!(
        in_your_words(
            "Order 20 of every lamp that is sold out",
            &[one("lamps that are sold out"), act("order it"), act("order it")]
        ),
        [each("lamps that are sold out"), act("order 20 of it")]
    );
    assert_eq!(
        in_your_words(
            "Give all rentals of Ada to Ben",
            &[each("rentals of Ada to Ben"), act("give it to Ben")]
        ),
        [each("rentals of Ada"), act("give it to Ben")]
    );
    assert_eq!(
        in_your_words(
            "Write down Ada's new phone number, Ben sent it to me",
            &[
                find("What is Ada's new phone number, from Ben?"),
                act("write down that number")
            ]
        ),
        [
            find("What is Ada's new phone number, from Ben?"),
            act("change Ada's phone number to that")
        ]
    );
}

#[test]
fn their_number_is_that_of_the_one_it_found() {
    let mut app = rentals();
    let plan = [
        Part::Find("Who rented the tents?".into()),
        Part::Find("What is their address?".into()),
    ];
    let model = Model(vec![
        ("What is Ada Holm's address? Ada Holm", "Oak Lane 4"),
        ("Who rented", "Ada Holm"),
        ("Say it again", "What is the address of Ben Ott?"),
    ]);
    let end = carry_out(
        "Who rented the tents, and what is their address?",
        &plan,
        &mut Both(&mut app, model),
        TODAY,
    );
    assert_eq!(end, Ok(Outcome::Answer("Ada Holm Oak Lane 4".into())));
}

#[test]
fn a_letter_can_say_what_nothing_else_does() {
    let mut app = rentals();
    app.pages[3].1.push(Bit::To("New prices", "Mill", "New prices"));
    app.pages[3].1.push(Bit::To("Delivery", "Shop", "Delivery"));
    app.pages
        .push(("New prices", vec![Bit::Says("Everything costs more now.")]));
    app.pages
        .push(("Delivery", vec![Bit::Says("The gas lamps arrive on 9 January.")]));
    let model = Model(vec![("arrive on 9 January", "9 January"), ("Looking for", "0")]);
    let mut both = Both(&mut app, model);
    let mut long = Long::new(&mut both, TODAY);
    let day = long.find("When do the lamps with gas arrive?", false).unwrap();
    assert_eq!(day.as_deref(), Some("9 January"));
}

#[test]
fn the_kind_of_a_thing_is_not_its_name() {
    let mut app = site(
        1,
        vec![
            ("Bills", vec![Bit::To("904", "Ada Holm, 210 EUR", "904")]),
            ("904", vec![Bit::Says("Ada Holm, 210 EUR, open")]),
        ],
    );
    let mut both = Both(&mut app, Model(vec![("open", "no, it is open")]));
    let mut long = Long::new(&mut both, TODAY);
    let paid = long.find("Is that bill, Bill 904, paid?", false).unwrap();
    assert_eq!(paid.as_deref(), Some("no, it is open"));
}

#[test]
fn a_letter_never_goes_to_them() {
    for what in [
        "tell them that it is due",
        "write to it that it is due",
        "remind everyone that it is due",
    ] {
        let (happened, end) = done_on(rentals(), &[], what, &only(what));
        assert!(
            happened.is_empty() && end.starts_with("Stuck"),
            "{happened:?} {end}"
        );
    }
}

/// Tables in which the link is a number, and what it is stands beside it.
fn jobs() -> Site {
    let page = |says, day| {
        vec![
            Bit::Says(says),
            Bit::Date("Do it on", day),
            Bit::List("Helper", "none", &["none", "Lea", "Tim"]),
            Bit::Field("Remark", ""),
            Bit::Press("Save changes", None),
            Bit::Press("Set as done", None),
            Bit::Press("Give up", None),
        ]
    };
    site(
        5,
        vec![
            (
                "Jobs",
                vec![
                    Bit::To("J-1", "Fence | Ada Holm | 5 January 2027 | waiting", "J-1"),
                    Bit::To("J-2", "Roof | Ben Ott | 6 January 2027 | waiting", "J-2"),
                    Bit::To("J-3", "Fence | Cem Arslan | 7 January 2027 | done", "J-3"),
                    Bit::To("J-4", "Garden door | Ada Holm | 8 January 2027 | waiting", "J-4"),
                ],
            ),
            (
                "Helpers",
                vec![Bit::To("Lea", "Truck 1", "Lea"), Bit::To("Tim", "Truck 2", "Tim")],
            ),
            (
                "Trucks",
                vec![
                    Bit::To("Truck 1", "ready", "Truck 1"),
                    Bit::To("Truck 2", "ready", "Truck 2"),
                ],
            ),
            (
                "People",
                vec![
                    Bit::To("Ada Holm", "Oak Lane 4", "Ada Holm"),
                    Bit::To("Ben Ott", "Mill Street 9", "Ben Ott"),
                    Bit::To("Cem Arslan", "Market Square 1", "Cem Arslan"),
                ],
            ),
            ("Messages", vec![Bit::To("The roof", "Ben Ott", "The roof")]),
            ("J-1", page("Fence for Ada Holm, waiting", "2027-01-05")),
            ("J-2", page("Roof for Ben Ott, waiting", "2027-01-06")),
            ("J-3", page("Fence for Cem Arslan, done", "2027-01-07")),
            ("J-4", page("Garden door for Ada Holm, waiting", "2027-01-08")),
            ("Lea", vec![Bit::Says("Drives truck 1")]),
            ("Tim", vec![Bit::Says("Drives truck 2")]),
            (
                "Truck 1",
                vec![
                    Bit::List("State", "ready", &["ready", "in the workshop"]),
                    Bit::Press("Save truck", None),
                ],
            ),
            (
                "Truck 2",
                vec![
                    Bit::List("State", "ready", &["ready", "in the workshop"]),
                    Bit::Press("Save truck", None),
                ],
            ),
            ("Ada Holm", vec![Bit::Says("Oak Lane 4")]),
            ("Ben Ott", vec![Bit::Says("Mill Street 9")]),
            ("Cem Arslan", vec![Bit::Says("Market Square 1")]),
            (
                "The roof",
                vec![Bit::Says("Please do the roof on 11 January. Ben Ott")],
            ),
        ],
    )
}

#[test]
fn the_line_you_mean_is_the_one_that_says_most_of_it() {
    let mut app = jobs();
    let mut both = Both(&mut app, Model(vec![]));
    let mut long = Long::new(&mut both, TODAY);
    let mut found = |what: &str| long.locate(what).unwrap();
    let is = |name: &str| Some(name.to_owned());
    assert_eq!(
        found("put a remark on the garden door that it is heavy"),
        is("J-4")
    );
    assert_eq!(found("set the roof to 9 January"), is("J-2"));
    assert_eq!(found("mark the fence of Cem as done"), is("J-3"));
    assert_eq!(found("mark Ada's fence as done"), is("J-1"));
    // What no line says is something about it.
    assert_eq!(
        found("change the last working day of Tim to 9 January"),
        is("Tim")
    );
    // The fence is there, but it is not his.
    assert_eq!(found("mark the fence of Ben as done"), None);
    // There are two of these.
    assert_eq!(found("mark the fence as done"), None);
    // There is none like that, though the roof is there.
    assert_eq!(found("give up Lena's roof"), None);
    assert_eq!(found("move truck 3 to the yard"), None);
    // What has the whole name comes first.
    assert_eq!(found("bring truck 2 to the workshop"), is("Truck 2"));
    assert_eq!(
        found("change the address of Ada Holm to Hill Road 2"),
        is("Ada Holm")
    );
}

#[test]
fn a_remark_goes_to_the_thing_in_the_next_cell() {
    let what = "put a remark on the garden door that it is heavy";
    let (happened, end) = done_on(
        jobs(),
        &[
            ("What goes into \"Remark\"", "It is heavy"),
            ("What goes into \"Helper\"", "keep"),
            ("Do: put", "click 101"),
        ],
        what,
        &only(what),
    );
    assert_eq!(happened, ["Remark: It is heavy", "Save changes on J-4"], "{end}");
}

#[test]
fn a_page_called_by_its_number_is_not_someone_else() {
    let what = "give J-2 to Lea";
    let (happened, end) = done_on(jobs(), &[], what, &only(what));
    assert_eq!(happened, ["Helper: Lea", "Save changes on J-2"], "{end}");
}

#[test]
fn a_day_that_is_there_already_needs_no_other_button() {
    let what = "do the roof on 6 January";
    let (happened, end) = done_on(
        jobs(),
        &[("Do: do", "click 105"), ("Press:", "yes")],
        what,
        &only(what),
    );
    assert!(
        happened.is_empty() && end.starts_with("Done"),
        "{happened:?} {end}"
    );
}

#[test]
fn to_send_a_thing_somewhere_is_no_letter() {
    assert_eq!(whom("send truck 1 to the workshop"), None);
    assert_eq!(whom("send the wine back"), None);
    assert_eq!(whom("send a message to the team").as_deref(), Some("team"));
    assert_eq!(whom("send the report to Lea").as_deref(), Some("lea"));
    let what = "send truck 1 to the workshop";
    let (happened, end) = done_on(jobs(), &[], what, &only(what));
    assert_eq!(
        happened,
        ["State: in the workshop", "Save truck on Truck 1"],
        "{end}"
    );
}

#[test]
fn what_someone_asks_for_is_read_in_their_message() {
    let mut app = jobs();
    let mut both = Both(&mut app, Reads);
    let mut long = Long::new(&mut both, TODAY);
    let day = long
        .find("Which day does Ben ask for the roof in his message?", false)
        .unwrap();
    assert_eq!(day.as_deref(), Some("11 January"));
}

#[test]
fn who_drives_it_is_in_the_list_of_the_drivers() {
    let mut app = jobs();
    app.pages[1].0 = "Drivers";
    let mut both = Both(
        &mut app,
        Model(vec![("Tim | Truck 2", "Tim"), ("Truck 2", "Truck 2 is ready")]),
    );
    let who = Long::new(&mut both, TODAY)
        .find("Who drives Truck 2?", false)
        .unwrap();
    assert!(who.is_some_and(|who| who.starts_with("Tim")));
}

#[test]
fn a_letter_for_all_with_such_a_day_goes_to_the_people() {
    let mut app = jobs();
    app.pages[4]
        .1
        .push(Bit::Press("New message", Some("A new message")));
    let form = vec![
        Bit::Field("To", ""),
        Bit::Field("Message", ""),
        Bit::Press("Send", None),
    ];
    app.pages.push(("A new message", form));
    let plan = [
        each("person whose job is on 5 January"),
        act("tell them that we will be there before noon"),
    ];
    let says = [(
        "with it: Ada Holm",
        "tell Ada Holm that we will be there before noon",
    )];
    let request = "Tell everyone whose job is on 5 January that we will be there before noon";
    let (happened, end) = done_on(app, &says, request, &plan);
    assert_eq!(
        happened.first().map(String::as_str),
        Some("To: Ada Holm"),
        "{happened:?} {end}"
    );
}

#[test]
fn another_time_on_the_same_day_is_not_done_yet() {
    let what = "do the roof at 9:00 on 6 January";
    let (happened, end) = done_on(jobs(), &[], what, &only(what));
    assert!(
        happened.is_empty() && end.starts_with("Stuck"),
        "{happened:?} {end}"
    );
}

#[test]
fn a_button_with_your_verb_counts_even_if_a_to_comes_later() {
    let mut app = App::new(&[("Small Planets", "lent to Jon")]);
    app.is_lent = true;
    let model = vec![("Press:", "yes"), ("Do: extend", "click 3")];
    let what = "extend the loan of Small Planets, lent to Jon until 2 January";
    let outcome = go(&mut app, model, &[act(what)]);
    assert_eq!(app.happened, ["4 on Small Planets"], "{outcome:?}");
}

#[test]
fn a_table_says_which_have_none() {
    let mut app = jobs();
    let says = [
        "Fence | no helper",
        "Roof | Lea",
        "Fence | no helper",
        "Garden door | Tim",
    ];
    app.pages[0].1 = ["J-1", "J-2", "J-3", "J-4"]
        .iter()
        .zip(says)
        .map(|(name, says)| Bit::To(name, says, name))
        .collect();
    let mut both = Both(&mut app, Model(vec![]));
    let all = Long::new(&mut both, TODAY)
        .each("jobs that has no helper yet", 0.5, None, false)
        .unwrap();
    let names: Vec<&str> = all.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["J-1", "J-3"]);
}

#[test]
fn the_name_for_them_is_put_in_by_code() {
    let mut app = jobs();
    app.pages[4]
        .1
        .push(Bit::Press("New message", Some("A new message")));
    let form = vec![
        Bit::Field("To", ""),
        Bit::Field("Message", ""),
        Bit::Press("Send", None),
    ];
    app.pages.push(("A new message", form));
    let request = "Tell everyone whose job is on 5 January that we will be there before noon";
    let plan = [
        each("person whose job is on 5 January"),
        act("tell them that we will be there before noon"),
    ];
    // What the model makes of it.
    let says = [(
        "with it: Ada Holm",
        "tell them that we will be at Ada Holm before noon",
    )];
    let (happened, end) = done_on(app, &says, request, &plan);
    assert_eq!(
        happened.first().map(String::as_str),
        Some("To: Ada Holm"),
        "{happened:?} {end}"
    );
}

#[test]
fn to_be_reminded_of_something_is_something_new() {
    let mut app = jobs();
    let about_roof = |long: &mut Long, what: &str| {
        let _ = long.act(what, None);
        long.app.see().unwrap().title().to_owned()
    };
    let mut both = Both(&mut app, Model(vec![]));
    let mut long = Long::new(&mut both, TODAY);
    assert_ne!(
        about_roof(&mut long, "remind me about the roof on 12 January at 07:30"),
        "J-2"
    );
}

#[test]
fn a_name_alone_is_not_enough_if_the_rest_is_elsewhere() {
    let mut app = jobs();
    app.parts = 1;
    let mut both = Both(&mut app, Model(vec![]));
    let mut long = Long::new(&mut both, TODAY);
    // Ben has a roof. The fences are of others.
    assert_eq!(long.locate("mark the fence of Ben as done").unwrap(), None);
    assert_eq!(
        long.locate("mark the roof of Ben as done").unwrap().as_deref(),
        Some("J-2")
    );
}

#[test]
fn the_head_of_a_column_tells_which_list_is_meant() {
    let mut app = jobs();
    app.pages[0].1.insert(
        0,
        Bit::Says("Number | What it is | Who it is for | Due date | State"),
    );
    let mut both = Both(&mut app, Model(vec![]));
    let mut long = Long::new(&mut both, TODAY);
    // Ben is in the list of the people too.
    let found = long.locate("change the due date of Ben to 9 January").unwrap();
    assert_eq!(found.as_deref(), Some("J-2"));
    let found = long.locate("change the due date for Ben to 9 January").unwrap();
    assert_eq!(found.as_deref(), Some("J-2"));
}

#[test]
fn to_plan_something_makes_something_new() {
    for what in [
        "plan a visit on 12 January",
        "schedule a job for Lea",
        "arrange another meeting",
    ] {
        assert!(doing::is_new(what), "{what}");
    }
    let mut app = jobs();
    app.pages[0].1.insert(0, Bit::Press("New job", Some("A new job")));
    let form = vec![
        Bit::Field("What", ""),
        Bit::Date("Do it on", ""),
        Bit::Press("Plan job", None),
    ];
    app.pages.push(("A new job", form));
    let what = "plan a roof job on 6 January";
    let says = [("What goes into \"What\"", "Roof")];
    let (happened, end) = done_on(app, &says, what, &only(what));
    assert_eq!(
        happened,
        ["What: Roof", "Do it on: 2027-01-06", "Plan job on A new job"],
        "{end}"
    );
}

#[test]
fn all_people_in_a_line_get_the_letter() {
    let mut app = jobs();
    app.pages[0].1 = vec![
        Bit::To("5 January 2027", "Fence | Ada Holm, Ben Ott", "J-1"),
        Bit::To("6 January 2027", "Roof | Cem Arslan", "J-2"),
    ];
    let mut both = Both(&mut app, Model(vec![]));
    let mut long = Long::new(&mut both, TODAY);
    long.at = Some("Jobs".into());
    let found = |text: &str| finding::Found {
        name: "5 January 2027".into(),
        text: text.into(),
    };
    let names = |all: Vec<finding::Found>| all.into_iter().map(|one| one.name).collect::<Vec<_>>();
    let all = long
        .people_of(vec![found("5 January 2027 | Fence | Ada Holm, Ben Ott")])
        .unwrap();
    assert_eq!(names(all), ["Ada Holm", "Ben Ott"]);
}

#[test]
fn a_day_gets_no_letter() {
    let mut app = jobs();
    app.pages[4]
        .1
        .push(Bit::Press("New message", Some("A new message")));
    let form = vec![
        Bit::Field("To", ""),
        Bit::Field("Message", ""),
        Bit::Press("Send", None),
    ];
    app.pages.push(("A new message", form));
    let what = "tell 8 January 2027 that the truck is cold";
    let (happened, end) = done_on(app, &[], what, &only(what));
    assert!(
        happened.is_empty() && end.starts_with("Stuck"),
        "{happened:?} {end}"
    );
}

#[test]
fn what_you_named_is_not_lost_on_the_way() {
    let request = "Do the garden door of Ada on Friday at the time Ben asks for";
    let find = Part::Find("When does Ben ask for the garden door?".into());
    let plan = [find.clone(), act("do the job on Friday at that time")];
    let better = act("do the garden door of Ada on Friday at that time");
    assert_eq!(in_your_words(request, &plan)[1], better);
    // It says all of it already.
    let plan = [find, act("do the garden door of Ada on Friday at that time")];
    assert_eq!(in_your_words(request, &plan)[1], better);
}

#[test]
fn a_day_of_the_week_is_the_day_in_the_list() {
    let mut app = jobs();
    let mut both = Both(&mut app, Model(vec![]));
    let mut long = Long::new(&mut both, TODAY);
    // It is Monday the fourth.
    assert_eq!(
        long.locate("start the job on Thursday").unwrap().as_deref(),
        Some("J-3")
    );
}

#[test]
fn what_someone_needs_now_is_in_their_message() {
    let plan = [
        Part::Find("What number of seats does Ben need now?".into()),
        act("change the number of seats for Ben to that number"),
    ];
    let request = "Change the number of seats for Ben to what he needs now";
    let asks = Part::Find("What number of seats does Ben need now, as Ben wrote?".into());
    assert_eq!(in_your_words(request, &plan)[0], asks);
}

#[test]
fn what_is_no_question_is_said_in_one_step() {
    let request = "Mark Ada's fence for the garden as done";
    let plan = [
        Part::Find("Fence for the garden, by Ada".into()),
        act("mark it as done"),
    ];
    assert_eq!(
        in_your_words(request, &plan),
        [act("mark Ada's fence for the garden as done")]
    );
}

#[test]
fn a_name_in_the_link_counts_more_than_one_beside_it() {
    let mut app = jobs();
    // Lea has a page of her own, and is in the lines of two jobs.
    app.pages[0].1 = vec![
        Bit::To("J-1", "Fence | Lea Grau", "J-1"),
        Bit::To("J-2", "Roof | Lea Grau", "J-2"),
        Bit::To("J-3", "Lea Grau", "J-3"),
    ];
    app.pages[1].1 = vec![
        Bit::To("Lea Grau", "Truck 1", "Lea"),
        Bit::To("Tim", "Truck 2", "Tim"),
    ];
    app.parts = 2;
    let mut both = Both(&mut app, Model(vec![]));
    let found = Long::new(&mut both, TODAY)
        .locate("change Lea's phone number to 0170 220 88")
        .unwrap();
    assert_eq!(found.as_deref(), Some("Lea Grau"));
}

#[test]
fn a_day_in_an_answer_is_written_for_people() {
    let mut app = jobs();
    app.pages[0].1 = vec![Bit::Says("The next job is on 2027-01-22 at 19:30.")];
    let model = vec![("When", "It is on 2027-01-22 at 19:30.")];
    let plan = [Part::Find("When is the next job?".into())];
    let mut both = Both(&mut app, Model(model));
    let end = carry_out("When is the next job?", &plan, &mut both, TODAY);
    assert_eq!(
        end,
        Ok(Outcome::Answer("It is on 22 January 2027 at 19:30.".into()))
    );
}

#[test]
fn what_has_to_be_compared_or_read_is_still_looked_up() {
    let asks = [
        (
            "Reserve the largest room for 14 January",
            "largest room",
            "reserve it for 14 January",
        ),
        (
            "Add Mia to the people with the number from her mail",
            "Mia's number in her mail",
            "add Mia with that number",
        ),
    ];
    for (request, find, what) in asks {
        let plan = [Part::Find(find.into()), act(what)];
        assert_ne!(
            in_your_words(request, &plan),
            only(&first_small(request)),
            "{request}"
        );
    }
}

#[test]
fn only_people_get_letters() {
    let mut app = jobs();
    app.pages[0].1 = vec![Bit::To(
        "6 January 2027",
        "Garden Door | Ada Holm, Ben Ott",
        "J-1",
    )];
    // A list of things whose names are written like those of people.
    app.pages[2] = ("Works", vec![Bit::To("Garden Door", "oak", "Truck 1")]);
    for page in &mut app.pages {
        if ["Ada Holm", "Ben Ott"].contains(&page.0) {
            page.1.push(Bit::Press("New message", Some("Messages")));
        }
    }
    // Nobody is called with this button.
    for page in app.pages.iter_mut().filter(|page| page.0 == "Truck 1") {
        page.1.push(Bit::Press("Call off work", None));
    }
    let mut both = Both(&mut app, Model(vec![]));
    let mut long = Long::new(&mut both, TODAY);
    long.at = Some("Jobs".into());
    let line = finding::Found {
        name: "6 January 2027".into(),
        text: "6 January 2027 | Garden Door | Ada Holm, Ben Ott".into(),
    };
    let all = long.people_of(vec![line]).unwrap();
    let names: Vec<&str> = all.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["Ada Holm", "Ben Ott"]);
}

#[test]
fn to_mark_it_as_done_is_the_button_that_sets_it_as_done() {
    let what = "mark the roof as done";
    // The model would not press it.
    let (happened, end) = done_on(jobs(), &[], what, &only(what));
    assert_eq!(happened, ["Set as done on J-2"], "{end}");
    let what = "mark the roof as paid";
    let (happened, end) = done_on(jobs(), &[], what, &only(what));
    assert!(happened.is_empty(), "{happened:?} {end}");
}

/// Two shows with a rehearsal each. The plan forgot which of them you mean.
fn rehearsals(says_no: bool) -> Site {
    let page = || vec![Bit::Press("Start rehearsal", None)];
    let lines = vec![Bit::To("Wednesday", "Glass Bird, 10:00", "Glass Bird")];
    let pages = vec![("Rehearsals", lines), ("Glass Bird", page())];
    Site {
        says_no,
        ..site(1, pages)
    }
}

#[test]
fn it_asks_before_it_changes_something_without_the_name_you_said() {
    let request = "Start the rehearsal of Winter Tale on Wednesday";
    let run = |says_no| {
        let mut app = rehearsals(says_no);
        let mut both = Both(&mut app, Model(vec![]));
        let what = only("start the rehearsal on Wednesday");
        let end = carry_out(request, &what, &mut both, TODAY).unwrap_or_else(|end| end);
        (app.asked, app.happened, format!("{end:?}"))
    };
    let (asked, happened, end) = run(true);
    assert!(
        asked[0].ends_with("I do not see \"Winter Tale\" there."),
        "{asked:?} {end}"
    );
    assert!(happened.is_empty() && end.starts_with("Declined"), "{end}");
    let (asked, happened, _) = run(false);
    assert_eq!((asked.len(), happened.len()), (1, 1));
}

#[test]
fn it_does_not_ask_about_what_a_new_form_had_in_it() {
    let form = vec![
        Bit::Field("Animal", ""),
        Bit::Date("Day", "2027-01-05"),
        Bit::Press("Book visit", None),
    ];
    let pages = vec![
        ("Visits", vec![Bit::Press("New visit", Some("New visit"))]),
        ("New visit", form),
    ];
    let mut app = site(1, pages);
    let what = "book a visit for Luna on 11 January";
    let mut both = Both(&mut app, Model(vec![("", "Luna")]));
    let end = carry_out(what, &only(what), &mut both, TODAY);
    assert!(
        app.happened.contains(&"Day: 2027-01-11".into()),
        "{:?} {end:?}",
        app.happened
    );
    assert!(app.asked.is_empty(), "{:?}", app.asked);
}

#[test]
fn it_does_not_ask_before_it_opens_the_form_for_a_new_one() {
    let pages = vec![
        (
            "Students",
            vec![Bit::Press("Enrol a student", Some("New student"))],
        ),
        (
            "New student",
            vec![Bit::Field("Name", ""), Bit::Press("Enrol", None)],
        ),
    ];
    let mut app = site(1, pages);
    let what = "enrol Farah Naji as a student";
    let mut both = Both(
        &mut app,
        Model(vec![
            ("Press:", "yes"),
            ("Done:", "click 100"),
            ("", "Farah Naji"),
        ]),
    );
    let end = carry_out(what, &only(what), &mut both, TODAY);
    assert!(
        app.happened.contains(&"Enrol on New student".into()),
        "{:?} {end:?}",
        app.happened
    );
    assert!(app.asked.is_empty(), "{:?}", app.asked);
}

#[test]
fn a_time_that_you_did_not_ask_about_is_not_looked_up() {
    let short =
        |request: &str, find: &str, what: &str| in_your_words(request, &[Part::Find(find.into()), act(what)]);
    assert_eq!(
        short(
            "Pia is away, give her desk on 9 January to Ben",
            "When is Pia's desk on 9 January?",
            "give it to Ben"
        ),
        [act("give Pia's desk on 9 January to Ben")]
    );
    assert_eq!(
        short(
            "Extend the rental of the tent until 3 March",
            "When is the rental of the tent currently?",
            "extend it until 3 March"
        ),
        [act("extend the rental of the tent until 3 March")]
    );
    let request = "Set up a talk for the garden club on 14 January at 16:00";
    assert_eq!(
        short(
            request,
            "When is the garden club talk on 14 January at 16:00?",
            &first_small(request)
        ),
        [act(&first_small(request))]
    );
    // These need the answer.
    for (request, find, what) in [
        (
            "Move the lunch to the day of the talk",
            "When is the talk?",
            "move the lunch to that day",
        ),
        (
            "Move it to the time Ada asks for",
            "When is the talk that Ada asks for?",
            "move it to 11:00",
        ),
        (
            "Remind me one hour before the talk",
            "When is the talk?",
            "remind me about it",
        ),
    ] {
        let plan = [Part::Find(find.into()), act(what)];
        let kept = in_your_words(request, &plan);
        assert!(
            matches!(kept[..], [Part::Find(_), Part::Do(_)]),
            "{request}: {kept:?}"
        );
    }
}

#[test]
fn everyone_who_is_more_than_one() {
    let what = "tell them that the lift is broken";
    let plan = [Part::Find("Who has a desk on 9 January?".into()), act(what)];
    let request = "Tell everyone who has a desk on 9 January that the lift is broken";
    assert_eq!(
        in_your_words(request, &plan),
        [each("person who has a desk on 9 January"), act(what)]
    );
    let request = "Tell the one who has a desk on 9 January that the lift is broken";
    assert_eq!(in_your_words(request, &plan), plan);
}

#[test]
fn a_link_with_lines_under_it_is_a_card() {
    let link = |id: usize, name: &str| {
        (
            Row::new(&format!("[{id}] {name}"), &[id]),
            Some(thing(id, "link", name)),
        )
    };
    let says = |text: &str| (Row::text(text), None);
    let page = |lines: Vec<(Row, Option<Thing>)>| {
        let (rows, things): (Vec<_>, Vec<_>) = lines.into_iter().unzip();
        let sight = Sight::new(rows, things.into_iter().flatten().collect());
        sight.rows.into_iter().map(|row| row.text).collect::<Vec<_>>()
    };
    let desks = vec![
        says("Desks"),
        link(1, "Window desk"),
        says("9 January, 11:00"),
        says("Ada Holm"),
        link(2, "Corner desk"),
        says("9 January, 15:00"),
        says("Ben Ott"),
        says("Two desks are free."),
    ];
    let cards = [
        "Desks",
        "Window desk | 9 January, 11:00 | Ada Holm",
        "Corner desk | 9 January, 15:00 | Ben Ott",
        "Two desks are free.",
    ];
    assert_eq!(page(desks), cards);
    // One link with words under it is no list.
    let one = vec![
        says("Desk 4"),
        link(1, "Plan of the house"),
        says("By the window"),
    ];
    assert_eq!(page(one), ["Desk 4", "Plan of the house", "By the window"]);
    // Links without anything under them stay lines.
    let plain = vec![
        says("Desks"),
        link(1, "Window desk"),
        link(2, "Corner desk"),
        says("All free"),
    ];
    assert_eq!(page(plain), ["Desks", "Window desk", "Corner desk", "All free"]);
}

#[test]
fn a_form_that_is_still_there_was_not_taken() {
    // The app wants a name for the talk, and does nothing without one.
    let form = || {
        vec![
            Bit::Field("Speaker", ""),
            Bit::Date("Day", ""),
            Bit::Press("Add talk", Some("New talk")),
        ]
    };
    let pages = vec![
        ("Talks", vec![Bit::Press("New talk", Some("New talk"))]),
        ("New talk", form()),
    ];
    let what = "add a talk on 14 January";
    let (happened, end) = done_on(site(1, pages), &[("", "keep")], what, &only(what));
    assert_eq!(happened, ["Day: 2027-01-14"]);
    assert!(end.starts_with("Stuck"), "{end}");
}

#[test]
fn the_kind_of_thing_that_you_name_is_the_list_to_look_in() {
    let pages = vec![
        (
            "Works",
            vec![Bit::To("Old Bridge", "1887, on loan", "Old Bridge")],
        ),
        (
            "Loans",
            vec![
                Bit::To("City Gallery", "Old Bridge, until 31 January 2027", "Loan 1"),
                Bit::To("Coast Museum", "Winter Road, until 15 February 2027", "Loan 2"),
            ],
        ),
        ("Old Bridge", vec![]),
        ("Loan 1", vec![]),
        ("Loan 2", vec![]),
    ];
    let mut app = site(2, pages);
    let mut both = Both(&mut app, Model(vec![]));
    let mut long = Long::new(&mut both, TODAY);
    let found = long
        .locate("extend the loan of Old Bridge until 28 February")
        .unwrap();
    assert_eq!(found.as_deref(), Some("City Gallery"));
    let found = long.locate("change the year of Old Bridge to 1888").unwrap();
    assert_eq!(found.as_deref(), Some("Old Bridge"));
}

#[test]
fn of_two_names_the_one_it_goes_to_is_chosen() {
    let desk = vec![
        Bit::List("Used by", "Ada Holm", &["Ada Holm", "Ben Ott", "Lea Grau"]),
        Bit::Press("Save desk", None),
    ];
    let pages = vec![
        (
            "Desks",
            vec![Bit::To("Window desk", "Ada Holm, 9 January 2027", "Window desk")],
        ),
        ("Window desk", desk),
    ];
    let what = "give Ada's desk on 9 January to Ben";
    let (happened, end) = done_on(site(1, pages), &[("", "keep")], what, &only(what));
    assert_eq!(
        happened,
        ["Used by: Ben Ott", "Save desk on Window desk"],
        "{end}"
    );
}

#[test]
fn a_form_that_was_not_taken_gets_whom_it_is_for() {
    let form = vec![
        Bit::Field("Group", ""),
        Bit::Date("Day", ""),
        Bit::Field("Seats", ""),
        Bit::Press("Add talk", Some("New talk")),
    ];
    let pages = vec![
        ("Talks", vec![Bit::Press("New talk", Some("New talk"))]),
        ("New talk", form),
    ];
    let what = "add a talk for the garden club on 14 January";
    let (happened, end) = done_on(site(1, pages), &[("", "keep")], what, &only(what));
    // This app never takes it, so it is not done either.
    assert_eq!(happened, ["Day: 2027-01-14", "Group: Garden club"], "{end}");
    assert!(end.starts_with("Stuck"), "{end}");
}

fn tours_with_groups() -> Site {
    site(
        3,
        vec![
            ("Guides", vec![Bit::To("Jonas Beck", "German, English", "Jonas")]),
            (
                "Tours",
                vec![
                    Bit::To(
                        "School class 4b",
                        "7 January 2027, 10:00 | Rosa Lind, 24 people",
                        "class",
                    ),
                    Bit::To(
                        "Lions Club",
                        "9 January 2027, 11:00 | Jonas Beck, 15 people",
                        "lions",
                    ),
                ],
            ),
            ("Inbox", vec![Bit::To("More of us", "Lions Club", "mail")]),
            ("Jonas", vec![Bit::Says("Jonas Beck")]),
            (
                "class",
                vec![Bit::Field("People", "24"), Bit::Press("Save tour", None)],
            ),
            (
                "lions",
                vec![Bit::Field("People", "15"), Bit::Press("Save tour", None)],
            ),
            (
                "mail",
                vec![Bit::Says("We are three more people now, so 18 in all.")],
            ),
        ],
    )
}

#[test]
fn a_group_is_found_in_the_list_that_has_what_changes() {
    for what in [
        "change the number of people for the Lions Club to 18",
        "change the number of people for Lions Club to 18",
        "change the people of the Lions Club to 18",
    ] {
        let mut app = tours_with_groups();
        let mut both = Both(&mut app, Model(vec![]));
        let mut long = Long::new(&mut both, TODAY);
        assert_eq!(
            long.locate(what).unwrap().as_deref(),
            Some("Lions Club"),
            "{what}"
        );
    }
}

#[test]
fn a_thing_for_someone_is_still_not_that_someone() {
    for what in [
        "order the book for the Lions Club",
        "change the class for the Lions Club to 5a",
    ] {
        let mut app = tours_with_groups();
        let mut both = Both(&mut app, Model(vec![]));
        assert_eq!(Long::new(&mut both, TODAY).locate(what).unwrap(), None, "{what}");
    }
}

#[test]
fn a_button_to_another_part_of_the_app_is_only_a_way() {
    let mut app = site(
        2,
        vec![
            ("Students", vec![Bit::Says("Nobody")]),
            (
                "Timetable",
                vec![Bit::To("Ada Lindqvist", "Monday, 10:00", "lesson")],
            ),
            ("lesson", vec![Bit::Press("Timetable", Some("Timetable"))]),
        ],
    );
    app.at = 2;
    // The model takes the only button there is.
    let mut both = Both(
        &mut app,
        Model(vec![("Press: Timetable", "yes"), ("Screen:", "click 100")]),
    );
    let mut long = Long::new(&mut both, TODAY);
    let end = long.next_click("lend Ada a piece", &mut None, &mut doing::Way::default());
    assert_eq!(end.unwrap(), None, "nothing was lent");
    assert!(app.asked.is_empty(), "and it needs no question: {:?}", app.asked);
}

const STATES: &[&str] = &["planned", "confirmed", "finished"];

/// Tours, each with a page that has a list for its state.
fn tours(with_button: bool) -> Site {
    let page = |state: &'static str| {
        let mut page = vec![
            Bit::List("Guide", "Edith", &["Edith", "Marco"]),
            Bit::List("State", state, STATES),
            Bit::Press("Save tour", None),
        ];
        if with_button {
            page.push(Bit::Press("Confirm tour", None));
        }
        page
    };
    site(
        2,
        vec![
            (
                "Tours",
                vec![
                    Bit::To("Old Town", "planned", "Old Town"),
                    Bit::To("Harbour Lights", "planned", "Harbour Lights"),
                ],
            ),
            ("Guides", vec![Bit::Says("Edith and Marco")]),
            ("Old Town", page("planned")),
            ("Harbour Lights", page("planned")),
        ],
    )
}

#[test]
fn a_verb_can_be_a_choice_in_a_list() {
    let confirm = |what: &'static str, app| done_on(app, &[], what, &only(what)).0;
    assert_eq!(
        confirm("confirm Harbour Lights", tours(false)),
        ["State: confirmed", "Save tour on Harbour Lights"]
    );
    assert_eq!(
        confirm("confirm Harbour Lights", tours(true)),
        ["Confirm tour on Harbour Lights"],
        "a button that says it comes first"
    );
    // "Plan" is how it is already, and nobody has "shown" as a choice.
    assert!(confirm("plan Harbour Lights", tours(false)).is_empty());
    assert!(confirm("show Harbour Lights", tours(false)).is_empty());
}

/// Requests with buttons in each line, and maybe one for all of them.
fn requests(for_all: bool) -> Site {
    let mut page = vec![
        Bit::Beside("Mia, Oslo | wants a map", "Approve the request of Mia, Oslo"),
        Bit::Beside("Jon, Rome | wants a lamp", "Approve the request of Jon, Rome"),
        Bit::Beside("Eva, Oslo | wants a tent", "Approve the request of Eva, Oslo"),
    ];
    if for_all {
        page.push(Bit::Press("Approve all", None));
    }
    site(2, vec![("Requests", page), ("People", vec![Bit::Says("Nobody")])])
}

#[test]
fn all_of_them_is_not_only_the_first() {
    let all = |request: &'static str, for_all| done_on(requests(for_all), &[], request, &only(request));
    let (happened, end) = all("approve all requests from Oslo", false);
    assert_eq!(
        happened,
        [
            "Mia, Oslo | wants a map: Approve the request of Mia, Oslo",
            "Eva, Oslo | wants a tent: Approve the request of Eva, Oslo"
        ],
        "{end}"
    );
    let (happened, end) = all("approve all requests", false);
    assert_eq!(happened.len(), 3, "{end}");
    let (happened, end) = all("approve all requests", true);
    assert_eq!(happened, ["Approve all on Requests"], "{end}");
    // The button would approve the others too.
    let (happened, end) = all("approve all requests from Oslo", true);
    assert_eq!(happened.len(), 2, "{end}");
}

#[test]
fn a_step_still_knows_which_one_you_mean() {
    let find = |what: &str| Part::Find(what.into());
    let step = |request, first, what| in_your_words(request, &[find(first), act(what)]).pop();
    assert_eq!(
        step(
            "Add a remark to the tour through the harbour with the new phone number of the guide",
            "What is the new phone number of the guide?",
            "add a remark to the tour with that number"
        ),
        Some(act(
            "add a remark to the tour through the harbour with that number"
        ))
    );
    assert_eq!(
        step(
            "Put a note on the order from Lisbon that says when the ship leaves",
            "When does the ship leave?",
            "put a note on the order with that time"
        ),
        Some(act("put a note on the order from Lisbon with that time"))
    );
    // It says so already, or in another way.
    let says = "add a remark to the tour through the harbour with that number";
    let request = "Add a remark to the tour through the harbour with the number of the guide";
    assert_eq!(
        step(request, "What is the number of the guide?", says),
        Some(act(says))
    );
    // That is what the plan has found.
    let first = "Which order is from Lisbon?";
    let request = "Cancel the order from Lisbon if it is late";
    assert_eq!(
        step(request, first, "cancel the order"),
        Some(act("cancel the order"))
    );
}

/// A question in a letter, and the answer on another page.
fn asks(question: &'static str) -> Site {
    let letter = vec![
        Bit::Field("To", ""),
        Bit::Field("Text", ""),
        Bit::Press("Send letter", None),
    ];
    site(
        2,
        vec![
            (
                "Tours",
                vec![Bit::To("Olga Brun", "Old Town", "Tour of Olga Brun")],
            ),
            (
                "Letters",
                vec![
                    Bit::Press("New letter", Some("A new letter")),
                    Bit::To("Olga Brun", "Hello...", "Letter of Olga Brun"),
                ],
            ),
            (
                "Tour of Olga Brun",
                vec![Bit::Says("Olga Brun meets at the fountain")],
            ),
            (
                "Letter of Olga Brun",
                vec![Bit::Says("From Olga Brun"), Bit::Says(question)],
            ),
            ("A new letter", letter),
        ],
    )
}

#[test]
fn a_question_is_answered_and_not_sent_back() {
    let answer = |question, says: &[(&'static str, &'static str)]| {
        let plan = [Part::Find("What is Olga's question?".into()), act("answer it")];
        done_on(asks(question), says, "Answer Olga's question", &plan)
    };
    let knows = [("meets at the fountain", "at the fountain")];
    let (happened, end) = answer("Hello! Where do we meet?", &knows);
    assert_eq!(
        happened,
        [
            "To: Olga Brun",
            "Text: At the fountain",
            "Send letter on A new letter"
        ],
        "{end}"
    );
    // Nobody but you knows this.
    let (happened, end) = answer("Hello! Do you like my new hat?", &[]);
    assert!(happened.is_empty(), "{happened:?}");
    assert!(end.contains("Do you like my new hat?"), "{end}");
    let (happened, end) = answer("Thank you for the tour.", &knows);
    assert!(happened.is_empty(), "{happened:?}");
    assert!(end.contains("no question"), "{end}");
}

#[test]
fn the_best_one_with_enough_room_is_the_answer() {
    let boats = || {
        site(
            2,
            vec![
                (
                    "Tents",
                    vec![
                        Bit::To("Dune", "for 4 people, 20 EUR", "Dune"),
                        Bit::To("Fjord", "for 6 people, 55 EUR", "Fjord"),
                        Bit::To("Ridge", "for 9 people, 40 EUR", "Ridge"),
                    ],
                ),
                ("People", vec![Bit::Says("Nobody")]),
                ("Dune", vec![Bit::Says("20 EUR")]),
                ("Fjord", vec![Bit::Says("55 EUR")]),
                ("Ridge", vec![Bit::Says("40 EUR")]),
            ],
        )
    };
    for things in ["tent for 6 people", "tents for six people"] {
        let plan = [Part::Pick(Best::Cheapest, things.into())];
        let (_, end) = done_on(boats(), &[], "What is the cheapest tent for 6 people?", &plan);
        assert_eq!(end, "Answer(\"Ridge (40 EUR)\")", "{things}");
    }
    let plan = [Part::Pick(Best::Cheapest, "tents for 12 people".into())];
    let (_, end) = done_on(boats(), &[], "What is the cheapest tent for 12 people?", &plan);
    assert!(end.starts_with("Stuck"), "{end}");
}

#[test]
fn not_everything_with_all_is_one_after_the_other() {
    let is_for_all = |step| all_of(step).map(|(verb, things)| format!("{verb}: {things}"));
    for step in [
        "mark all as read",
        "mark all messages as read",
        "move all tents to Oslo",
        "show all boats",
        "list all the boats",
        "tell all guides: we are late",
    ] {
        assert_eq!(is_for_all(step), None, "{step}");
    }
    assert_eq!(
        is_for_all("turn off all the lamps"),
        Some("turn off: lamps".into())
    );
    assert_eq!(
        is_for_all("Approve all requests."),
        Some("approve: requests".into())
    );
}

#[test]
fn a_verb_with_another_day_is_more_than_a_choice() {
    let tour = |what: &'static str| {
        let page = vec![
            Bit::Date("Day", "2027-01-08"),
            Bit::List("State", "planned", STATES),
            Bit::Press("Save tour", None),
        ];
        let app = site(
            2,
            vec![
                (
                    "Tours",
                    vec![Bit::To("Old Town", "8 January, planned", "Old Town")],
                ),
                ("Guides", vec![Bit::Says("Nobody")]),
                ("Old Town", page),
            ],
        );
        done_on(app, &[], what, &only(what)).0
    };
    assert_eq!(
        tour("confirm Old Town on 8 January"),
        ["State: confirmed", "Save tour on Old Town"]
    );
    let other = tour("confirm Old Town for 9 January");
    assert_ne!(other, ["State: confirmed", "Save tour on Old Town"]);
}

/// Three requests, and two are called the same.
fn same_names() -> Site {
    site(
        2,
        vec![
            (
                "Requests",
                vec![
                    Bit::Beside("Firewood | Mia Holm | new", "Approve"),
                    Bit::Beside("Late arrival | Jon Berg | new", "Approve"),
                    Bit::Beside("Firewood | Eva Lund | new", "Approve"),
                ],
            ),
            ("People", vec![Bit::Says("Nobody")]),
        ],
    )
}

#[test]
fn two_lines_with_the_same_name_are_two() {
    let run = |request: &'static str| done_on(same_names(), &[], request, &only(request));
    let (happened, end) = run("approve all requests for firewood");
    assert_eq!(
        happened,
        [
            "Firewood | Mia Holm | new: Approve",
            "Firewood | Eva Lund | new: Approve"
        ],
        "{end}"
    );
    for request in [
        "approve the request for firewood from Eva Lund",
        "approve Eva's request for firewood",
        "approve all requests from Eva Lund",
    ] {
        let (happened, end) = run(request);
        assert_eq!(
            happened,
            ["Firewood | Eva Lund | new: Approve"],
            "{request}: {end}"
        );
    }
    // Which one is not said.
    let (happened, end) = run("approve the request for firewood");
    assert!(happened.is_empty(), "{happened:?} {end}");
}

#[test]
fn a_remark_that_says_which_has_to_be_looked_up() {
    let find = |what: &str| Part::Find(what.into());
    for (request, question, step) in [
        (
            "Put a remark on the stay of Mia that says which tent has the hole",
            "Which tent has the hole?",
            "put a remark on the stay of Mia: {that} has the hole",
        ),
        (
            "Add a note to Mia's stay that says when the shop opens",
            "When does the shop open?",
            "add a note to Mia's stay: the shop opens: {that}",
        ),
        (
            "Leave a comment on the tour saying who has the key.",
            "Who has the key?",
            "leave a comment on the tour: {that} has the key",
        ),
    ] {
        let first: String = request.trim_end_matches('.').into();
        let plan = in_your_words(request, &[act(&first_small(&first))]);
        assert_eq!(plan, [find(question), act(step)]);
    }
    let says = "add a note to the stay that says bring a lamp";
    assert_eq!(in_your_words(says, &[act(says)]), [act(says)]);
}

#[test]
fn the_best_one_can_be_named_at_the_end() {
    for request in [
        "Which tent for 5 people is the cheapest?",
        "What tent for 5 people is cheapest?",
    ] {
        assert_eq!(
            in_your_words(request, &[Part::Find(request.into())]),
            [Part::Pick(Best::Cheapest, "tent for 5 people".into())]
        );
    }
}

#[test]
fn the_same_name_in_another_list_is_another_page() {
    let people = site(
        2,
        vec![
            (
                "Bookings",
                vec![Bit::To("Olga Brun", "Old Town, open", "Booking of Olga")],
            ),
            ("Guests", vec![Bit::To("Olga Brun", "", "Olga Brun")]),
            ("Booking of Olga", vec![Bit::Says("Olga Brun, not paid")]),
            ("Olga Brun", vec![Bit::Says("0151 200 44")]),
        ],
    );
    let what = "What is Olga Brun's phone number?";
    let (_, end) = done_on(
        people,
        &[("0151 200 44", "0151 200 44")],
        what,
        &[Part::Find(what.into())],
    );
    assert!(end.contains("0151 200 44"), "{end}");
}

#[test]
fn an_answer_does_not_only_repeat_the_question() {
    for (question, answer, is_one) in [
        ("Which guest has the Island pitch?", "Island", true),
        ("Who has the Island pitch?", "The Island pitch.", true),
        ("Which guest has the Island pitch?", "Jonas Lund", false),
        (
            "Which guest has the Island pitch?",
            "Jonas Lund has the Island pitch.",
            false,
        ),
        ("Which is larger, Oak or Island?", "Island", false),
        ("Is the pitch free?", "free", false),
        ("Who has pitch 4?", "4", true),
    ] {
        assert_eq!(
            finding::only_repeats(question, answer),
            is_one,
            "{question} {answer}"
        );
    }
}

/// Stays with a remark, a tent that can be chosen, and jobs that say which tent is broken.
fn stays() -> Site {
    let stay = |remark| {
        vec![
            Bit::List("Tent", "Dune", &["Dune", "Fjord"]),
            Bit::Field("Remark", remark),
            Bit::Press("Save stay", None),
        ]
    };
    site(
        3,
        vec![
            (
                "Stays",
                vec![
                    Bit::Says("Guest | Tent | Arrives"),
                    Bit::To("Mia Holm", "Dune | Saturday 9 January", "Stay of Mia"),
                    Bit::To("Eva Lund", "Fjord | Monday 11 January", "Stay of Eva"),
                ],
            ),
            (
                "Jobs",
                vec![Bit::To("repair the hole in the tent", "Fjord", "Hole")],
            ),
            (
                "Guests",
                vec![
                    Bit::To("Mia Holm", "", "Mia Holm"),
                    Bit::To("Eva Lund", "", "Eva Lund"),
                ],
            ),
            ("Stay of Mia", stay("")),
            ("Stay of Eva", stay("two dogs")),
            ("Hole", vec![Bit::Says("The hole is in Fjord")]),
            ("Mia Holm", vec![Bit::Says("0151 200 1")]),
            ("Eva Lund", vec![Bit::Says("0151 200 2")]),
        ],
    )
}

#[test]
fn a_remark_changes_nothing_else() {
    let request = "Put a remark on the stay of Mia Holm that says which tent has the hole";
    for answer in ["Fjord", "Fjord has the hole."] {
        let (happened, end) = done_on(
            stays(),
            &[("repair the hole", answer), ("The hole is in", answer)],
            request,
            &only(&first_small(request)),
        );
        assert_eq!(
            happened,
            ["Remark: Fjord has the hole", "Save stay on Stay of Mia"],
            "{end}"
        );
    }
}

#[test]
fn who_has_it_is_found_by_the_heads_too() {
    let what = "Which guest has the Fjord tent?";
    let mut app = stays();
    let mut both = Both(&mut app, Model::default());
    let end = carry_out(what, &[Part::Find(what.into())], &mut both, TODAY);
    assert_eq!(end, Ok(Outcome::Answer("Eva Lund".into())));
}

#[test]
fn on_saturday_is_a_day_too() {
    let all = |things| {
        // It begins in another part.
        let mut app = stays();
        app.at = 2;
        done_on(app, &[], "Who arrives?", &[each(things)]).1
    };
    assert_eq!(all("people who arrive on Saturday"), "Answer(\"Mia Holm\")");
    assert_eq!(all("people who arrive on Monday"), "Answer(\"Eva Lund\")");
}

#[test]
fn what_someone_asks_for_is_not_what_they_have() {
    let app = site(
        3,
        vec![
            (
                "Tents",
                vec![
                    Bit::To("Dune", "4 people", "Dune"),
                    Bit::To("Fjord", "6 people", "Fjord"),
                ],
            ),
            ("Stays", vec![Bit::To("Mia Holm", "Dune, asked", "Stay of Mia")]),
            ("Messages", vec![Bit::To("Mia Holm", "Hello...", "Letter of Mia")]),
            ("Dune", vec![Bit::Says("4 people")]),
            ("Fjord", vec![Bit::Says("6 people")]),
            ("Stay of Mia", vec![Bit::Says("Mia Holm has the Dune")]),
            (
                "Letter of Mia",
                vec![Bit::Says("From Mia Holm: may we have the Fjord?")],
            ),
        ],
    );
    let what = "Which tent does Mia ask for?";
    let says = [
        ("may we have the", "Fjord"),
        ("Dune, asked", "Dune"),
        ("has the Dune", "Dune"),
    ];
    let (_, end) = done_on(app, &says, what, &[Part::Find(what.into())]);
    assert!(end.contains("Fjord") && !end.contains("Dune"), "{end}");
}

#[test]
fn their_own_page_may_say_the_name_twice() {
    let app = site(
        1,
        vec![
            (
                "People",
                vec![
                    Bit::To("Mia Holm", "violin", "Mia Holm"),
                    Bit::To("Eva Lund", "violin", "Eva Lund"),
                ],
            ),
            (
                "Mia Holm",
                vec![
                    Bit::Says("Mia Holm plays the violin"),
                    Bit::Press("Write a letter", Some("Letter to Mia Holm")),
                ],
            ),
            (
                "Eva Lund",
                vec![
                    Bit::Says("Eva Lund plays the violin"),
                    Bit::Press("Write a letter", Some("Letter to Eva Lund")),
                ],
            ),
            (
                "Letter to Mia Holm",
                vec![Bit::Field("Text", ""), Bit::Press("Send", None)],
            ),
            (
                "Letter to Eva Lund",
                vec![Bit::Field("Text", ""), Bit::Press("Send", None)],
            ),
        ],
    );
    let request = "Write to all violin people that the concert is on 30 January";
    let plan = [
        each("violin people"),
        act("write to them that the concert is on 30 January"),
    ];
    let says = [("Field: Text", "The concert is on 30 January")];
    let (happened, end) = done_on(app, &says, request, &plan);
    let sent = happened.iter().filter(|did| did.starts_with("Send")).count();
    assert_eq!(sent, 2, "{happened:?} {end}");
}

#[test]
fn to_let_someone_do_it_is_no_message() {
    for (what, who) in [
        ("let Sven know that we are late", Some("sven")),
        ("let Sven Berg know we are late", Some("sven berg")),
        ("let Sven drive the order", None),
        ("let the lamp burn", None),
    ] {
        let whom = whom(what);
        assert_eq!(whom.is_some(), who.is_some(), "{what}: {whom:?}");
        assert!(
            who.is_none_or(|who| whom.as_ref().is_some_and(|whom| whom.starts_with(who))),
            "{whom:?}"
        );
    }
}
