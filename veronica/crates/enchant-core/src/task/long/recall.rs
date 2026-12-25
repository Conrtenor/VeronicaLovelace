//! Remembers the parts of an app that were just seen. While a task looks for something it goes through the same lists again
//! and again, and every click costs a quarter of a second. Here it gets the page from memory instead. Before it uses anything
//! on such a page, the page is opened and compared. After anything that may change something, all is forgotten.

use super::{Desk, Helper, Lesson, Sight, Thing, World};
use crate::models::calendar::Day;
use crate::task::agent::Outcome;
use std::time::{Duration, Instant};

/// A page that was seen longer ago than this is looked at again.
const FRESH: Duration = Duration::from_secs(20);

pub(super) struct Recall<'a> {
    app: &'a mut dyn Desk,
    /// The parts of the app by name, and when they were seen.
    pages: Vec<(String, Sight, Instant)>,
    /// What the task sees now. The numbers it uses are from here.
    shown: Sight,
    /// The part that is shown from memory, while another page is open.
    ahead: Option<String>,
    /// The part that is really open.
    open: Option<String>,
}

impl<'a> Recall<'a> {
    pub fn new(app: &'a mut dyn Desk) -> Self {
        Self {
            app,
            pages: vec![],
            shown: Sight::default(),
            ahead: None,
            open: None,
        }
    }

    /// Opens the page that the task sees, if it saw it from memory. You should find the answer in front of you.
    pub fn finish(&mut self) -> Result<(), Outcome> {
        let Some(part) = self.ahead.take() else {
            return Ok(());
        };
        let real = self.app.see()?;
        let id = real.part(&part).map(|part| part.id).ok_or_else(changed)?;
        self.app.press(id)?;
        self.open = Some(part);
        Ok(())
    }

    /// The number that this thing really has, on a page that is really open.
    fn real(&mut self, id: usize) -> Result<usize, Outcome> {
        if self.ahead.is_none() {
            return Ok(id);
        }
        self.finish()?;
        let before = self.shown.clone();
        let now = self.see()?;
        if now == before {
            return Ok(id);
        }
        // Something is different now. It has to be the only one like it.
        let same = |sight: &Sight, id: usize| -> Option<(String, String, String)> {
            let thing = sight.things.iter().find(|thing| thing.id == id)?;
            let row = sight.row_of(id).map(|row| row.text.clone()).unwrap_or_default();
            Some((thing.kind.clone(), thing.name.clone(), row))
        };
        let wanted = same(&before, id).ok_or_else(changed)?;
        let all = now
            .things
            .iter()
            .filter(|thing| same(&now, thing.id).as_ref() == Some(&wanted));
        match all.collect::<Vec<_>>()[..] {
            [only] => Ok(only.id),
            _ => Err(changed()),
        }
    }

    fn remembered(&self, part: &str) -> Option<&Sight> {
        let page = self
            .pages
            .iter()
            .find(|(name, _, seen)| name == part && seen.elapsed() < FRESH);
        page.map(|(_, sight, _)| sight)
    }
}

fn changed() -> Outcome {
    Outcome::Stuck("The page changed while I looked for it.".into())
}

impl World for Recall<'_> {
    fn see(&mut self) -> Result<Sight, Outcome> {
        if self.ahead.is_none() {
            self.shown = self.app.see()?;
            if let Some(part) = &self.open {
                self.pages.retain(|(name, ..)| name != part);
                self.pages
                    .push((part.clone(), self.shown.clone(), Instant::now()));
            }
        }
        Ok(self.shown.clone())
    }

    fn press(&mut self, id: usize) -> Result<(), Outcome> {
        let thing = self.shown.things.iter().find(|thing| thing.id == id).cloned();
        let is_link = thing.as_ref().is_some_and(|thing| thing.kind == "link");
        if let Some(Thing { name, .. }) = thing
            && is_link
            && self.shown.is_around(id)
        {
            if let Some(page) = self.remembered(&name) {
                self.shown = page.clone();
                self.ahead = (self.open.as_ref() != Some(&name)).then_some(name);
                return Ok(());
            }
            // Nobody needs the page in between.
            let there = match self.ahead.take() {
                Some(_) => self
                    .app
                    .see()?
                    .part(&name)
                    .map(|part| part.id)
                    .ok_or_else(changed)?,
                None => id,
            };
            self.open = None;
            self.app.press(there)?;
            self.open = Some(name);
            return Ok(());
        }
        let id = self.real(id)?;
        self.open = None;
        if !is_link {
            self.pages.clear();
        }
        self.app.press(id)
    }

    fn write(&mut self, id: usize, text: &str) -> Result<(), Outcome> {
        let id = self.real(id)?;
        self.changes();
        self.app.write(id, text)
    }

    fn options(&mut self, id: usize) -> Result<Vec<String>, Outcome> {
        let id = self.real(id)?;
        self.app.options(id)
    }

    fn tell(&mut self, doing: &str) {
        self.app.tell(doing);
    }

    fn sure(&mut self, doing: &str, why: &str) -> Result<(), Outcome> {
        // You should see what it asks about. It may take a while until you answer.
        self.finish()?;
        self.changes();
        self.app.sure(doing, why)
    }

    fn for_each(&mut self, names: &[String]) {
        self.app.for_each(names);
    }

    fn about(&mut self, which: Option<usize>) {
        self.app.about(which);
    }

    fn changes(&mut self) {
        self.pages.clear();
        self.open = None;
        self.app.changes();
    }
}

impl Helper for Recall<'_> {
    fn say(&mut self, lesson: Lesson, prompt: &str, grammar: &str) -> Result<String, Outcome> {
        self.app.say(lesson, prompt, grammar)
    }
    fn likely(&mut self, lesson: Lesson, prompt: &str) -> Result<f64, Outcome> {
        self.app.likely(lesson, prompt)
    }
    fn read(&mut self, question: &str, page: &str, today: Day) -> Result<Option<String>, Outcome> {
        self.app.read(question, page, today)
    }
    fn things(&mut self, asked: &str, page: &str) -> Result<Vec<String>, Outcome> {
        self.app.things(asked, page)
    }
}

#[cfg(test)]
mod tests {
    use super::super::Row;
    use super::*;

    fn thing(id: usize, kind: &str, name: &str) -> Thing {
        Thing {
            id,
            kind: kind.into(),
            name: name.into(),
            ..Thing::default()
        }
    }

    /// Two lists, each with a line and a button.
    #[derive(Default)]
    struct App {
        at: usize,
        new_line: Option<&'static str>,
        pressed: Vec<String>,
    }
    impl World for App {
        fn see(&mut self) -> Result<Sight, Outcome> {
            let mut things = vec![thing(1, "link", "Bills"), thing(2, "link", "Guests")];
            let title = ["Bills", "Guests", "Ada"][self.at];
            let mut rows = vec![Row::around("[1] Bills [2] Guests", &[1, 2]), Row::new(title, &[])];
            let mut id = 3;
            for line in self.new_line.iter().chain(&["Ada"]) {
                things.push(thing(id, "link", line));
                rows.push(Row::new(&format!("[{id}] {line} | {title}"), &[id]));
                id += 1;
            }
            things.push(thing(id, "button", "Pay all"));
            rows.push(Row::new(&format!("[{id}] button Pay all"), &[id]));
            Ok(Sight::new(rows, things))
        }
        fn press(&mut self, id: usize) -> Result<(), Outcome> {
            let sight = self.see()?;
            let thing = sight.things.iter().find(|thing| thing.id == id).unwrap();
            self.pressed.push(format!("{} on {}", thing.name, sight.title()));
            self.at = match &*thing.name {
                "Bills" => 0,
                "Guests" => 1,
                "Ada" => 2,
                _ => self.at,
            };
            Ok(())
        }
        fn write(&mut self, _: usize, _: &str) -> Result<(), Outcome> {
            Ok(())
        }
    }
    impl Helper for App {
        fn say(&mut self, _: Lesson, _: &str, _: &str) -> Result<String, Outcome> {
            unreachable!()
        }
        fn likely(&mut self, _: Lesson, _: &str) -> Result<f64, Outcome> {
            unreachable!()
        }
        fn read(&mut self, _: &str, _: &str, _: Day) -> Result<Option<String>, Outcome> {
            unreachable!()
        }
        fn things(&mut self, _: &str, _: &str) -> Result<Vec<String>, Outcome> {
            unreachable!()
        }
    }

    /// Goes to this part and tells the title there.
    fn go(app: &mut Recall, part: &str) -> String {
        let id = app.see().unwrap().part(part).unwrap().id;
        app.press(id).unwrap();
        app.see().unwrap().title().into()
    }
    fn press(app: &mut Recall, name: &str) -> Result<(), Outcome> {
        let sight = app.see().unwrap();
        let id = sight.things.iter().find(|thing| thing.name == name).unwrap().id;
        app.press(id)
    }

    #[test]
    fn a_list_that_was_just_seen_is_not_opened_again() {
        let mut app = App::default();
        let mut recall = Recall::new(&mut app);
        for _ in 0..3 {
            assert_eq!(go(&mut recall, "Guests"), "Guests");
            assert_eq!(go(&mut recall, "Bills"), "Bills");
        }
        assert_eq!(app.pressed, ["Guests on Bills", "Bills on Guests"]);
    }

    #[test]
    fn it_opens_the_page_before_it_uses_something_there() {
        let mut app = App::default();
        let mut recall = Recall::new(&mut app);
        go(&mut recall, "Guests");
        go(&mut recall, "Bills");
        go(&mut recall, "Guests");
        press(&mut recall, "Ada").unwrap();
        assert_eq!(recall.see().unwrap().title(), "Ada");
        // And it knows the lists from there too.
        assert_eq!(go(&mut recall, "Bills"), "Bills");
        recall.finish().unwrap();
        let all = [
            "Guests on Bills",
            "Bills on Guests",
            "Guests on Bills",
            "Ada on Guests",
            "Bills on Ada",
        ];
        assert_eq!(app.pressed, all);
    }

    #[test]
    fn after_a_button_all_is_looked_at_again() {
        let mut app = App::default();
        let mut recall = Recall::new(&mut app);
        go(&mut recall, "Guests");
        go(&mut recall, "Bills");
        press(&mut recall, "Pay all").unwrap();
        go(&mut recall, "Guests");
        recall.changes();
        go(&mut recall, "Bills");
        let all = [
            "Guests on Bills",
            "Bills on Guests",
            "Pay all on Bills",
            "Guests on Bills",
            "Bills on Guests",
        ];
        assert_eq!(app.pressed, all);
    }

    #[test]
    fn a_page_that_is_different_now_gets_the_click_in_the_right_place_or_none() {
        let mut app = App::default();
        let mut recall = Recall::new(&mut app);
        go(&mut recall, "Guests");
        let ada = recall.see().unwrap().things[2].id;
        go(&mut recall, "Bills");
        go(&mut recall, "Guests");
        // Someone new stands where Ada was.
        let after = App {
            at: 0,
            new_line: Some("Tim"),
            pressed: vec![],
        };
        let (pages, shown, ahead) = (recall.pages, recall.shown, recall.ahead);
        let mut app = after;
        let mut recall = Recall {
            app: &mut app,
            pages,
            shown,
            ahead,
            open: Some("Bills".into()),
        };
        recall.press(ada).unwrap();
        assert_eq!(app.pressed, ["Guests on Bills", "Ada on Guests"]);

        let mut app = App {
            at: 0,
            new_line: Some("Ada"),
            pressed: vec![],
        };
        let mut recall = Recall::new(&mut app);
        recall.shown = App {
            at: 1,
            ..App::default()
        }
        .see()
        .unwrap();
        recall.ahead = Some("Guests".into());
        let end = recall.press(ada);
        assert!(matches!(end, Err(Outcome::Stuck(_))), "two of them: {end:?}");
        assert_eq!(app.pressed, ["Guests on Bills"]);
    }

    #[test]
    fn what_was_seen_long_ago_is_looked_at_again() {
        let mut app = App::default();
        let mut recall = Recall::new(&mut app);
        go(&mut recall, "Guests");
        go(&mut recall, "Bills");
        for page in &mut recall.pages {
            page.2 = Instant::now().checked_sub(FRESH * 2).unwrap();
        }
        go(&mut recall, "Guests");
        assert_eq!(app.pressed.len(), 3);
    }
}
