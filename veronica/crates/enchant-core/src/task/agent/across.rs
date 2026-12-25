//! Tasks that go through more than one app. Each part is an ordinary request in its own app, with the same questions
//! and the same stop. Only what was found out goes along.

use super::*;
use crate::models::legs::{self, Leg};
use crate::models::messages::is_surely_one;
use crate::task::long;

/// A note with more letters than this is not only about one thing.
const LONGEST_NOTE: usize = 300;
/// What is said here needs what came before.
static POINTS_BACK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(it|its|them|their|they|her|him|his|he|she|there|then|that (day|date|time|name|number|place|one))\b")
        .expect("a pattern that is written here")
});

fn app_of(leg: &mut Leg) -> &mut Option<String> {
    let (Leg::Look { app, .. }
    | Leg::Write { app }
    | Leg::Do { app, .. }
    | Leg::Each { app, .. }
    | Leg::Copy { app, .. }
    | Leg::Update { app, .. }
    | Leg::Gather { app, .. }) = leg;
    app
}

impl Task<'_> {
    /// `None` if this is all about one app.
    pub(super) fn go_across(&mut self, request: &str) -> Result<Option<Outcome>, Outcome> {
        // The words of a message are not for you to do.
        if is_surely_one(request) {
            return Ok(None);
        }
        let body = &*self.body;
        // Most requests name no app, and then nobody has to look.
        if legs::legs(request, &|name| body.has_app(name)).is_none() {
            return Ok(None);
        }
        let view = self.view()?;
        let body = &*self.body;
        // "Books" can be an app, and a part of the one that is here.
        let is_here = |name: &str| {
            view.items
                .iter()
                .any(|item| matcher::label(item).eq_ignore_ascii_case(name))
        };
        let is_app =
            |name: &str| name.eq_ignore_ascii_case(&view.app_name) || body.has_app(name) && !is_here(name);
        let Some(mut legs) = legs::legs(request, &is_app) else {
            return Ok(None);
        };
        // What has no name is the app that you began in.
        for leg in &mut legs {
            if let Leg::Each { from, .. } | Leg::Copy { from, .. } | Leg::Update { from, .. } = leg {
                from.get_or_insert_with(|| view.app_name.clone());
            }
            app_of(leg).get_or_insert_with(|| view.app_name.clone());
        }
        self.log("across", json!({"legs": format!("{legs:?}")}));
        let (mut facts, mut done): (Vec<(String, String)>, Vec<String>) = (vec![], vec![]);
        for leg in &legs {
            match self.do_leg(leg, &mut facts) {
                Ok(did) => done.extend(did),
                Err(Outcome::Stuck(why)) if !done.is_empty() => {
                    return Err(Outcome::Stuck(format!(
                        "{why} The rest is done: {}.",
                        done.join(", then ")
                    )));
                }
                Err(Outcome::NotFound(what)) if !done.is_empty() => {
                    let done = done.join(", then ");
                    return Err(Outcome::Stuck(format!(
                        "I could not find: {what}. The rest is done: {done}."
                    )));
                }
                Err(other) => return Err(other),
            }
        }
        Ok(Some(Outcome::Done(done.join(", then "))))
    }

    fn do_leg(&mut self, leg: &Leg, facts: &mut Vec<(String, String)>) -> Result<Option<String>, Outcome> {
        let first = match leg {
            Leg::Each { from, .. } | Leg::Copy { from, .. } | Leg::Update { from, .. } => from.clone(),
            _ => app_of(&mut leg.clone()).clone(),
        };
        self.begin_in(first.as_deref())?;
        match leg {
            Leg::Look { question, .. } => {
                let answer = self.find_out(question)?;
                facts.push((question.clone(), answer));
                Ok(None)
            }
            Leg::Write { .. } => {
                let texts: Vec<String> = facts
                    .iter()
                    .map(|(asked, said)| legs::to_write(asked, said))
                    .collect();
                self.write_down(&texts.join("\n")).map(Some)
            }
            Leg::Each {
                things, app, step, ..
            } => {
                let names = self.all_of(things)?;
                self.log("each", json!({"names": names}));
                self.begin_in(app.as_deref())?;
                let today = self.body.today();
                match self.in_window(|window| long::for_each(&names, step, window, today))? {
                    Outcome::Done(did) => Ok(Some(did)),
                    other => Err(other),
                }
            }
            Leg::Gather { things, what, .. } => {
                let today = self.body.today();
                let all = self.in_window(|window| long::gather(things, what, window, today))?;
                if all.is_empty() {
                    return Err(Outcome::Stuck(format!("I found no {things}.")));
                }
                facts.push((format!("What is {what}?"), all.join(", ")));
                Ok(None)
            }
            Leg::Copy { app, step, .. } => {
                let text = self.open_text()?;
                let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
                if text.is_empty() || text.chars().count() > LONGEST_NOTE {
                    return Err(Outcome::Stuck("That text is not a short note.".into()));
                }
                self.do_all(app.as_deref(), step, &[format!("{step}: {text}")])
            }
            Leg::Update { app, what, .. } => {
                let new = legs::pairs(&self.open_text()?);
                if new.is_empty() {
                    return Err(Outcome::Stuck(format!("I found no new {what} there.")));
                }
                let step =
                    |(name, value): &(String, String)| format!("change the {what} of {name} to {value}");
                let steps: Vec<String> = new.iter().map(step).collect();
                self.do_all(app.as_deref(), &format!("change the {what}"), &steps)
            }
            Leg::Do { what, .. } if !POINTS_BACK.is_match(what) => match self.run(what)? {
                Outcome::Done(did) | Outcome::Answer(did) => Ok(Some(did)),
                other => Err(other),
            },
            Leg::Do { what, .. } => {
                let known: Vec<String> = facts
                    .iter()
                    .map(|(asked, said)| format!("{asked} {said}"))
                    .collect();
                let mut what = if known.is_empty() {
                    what.clone()
                } else {
                    self.with_facts(what, &known)?
                };
                if let Some((asked, _)) = facts.last() {
                    what = legs::with_name(asked, &what);
                }
                match self.run(&what)? {
                    Outcome::Done(did) | Outcome::Answer(did) => Ok(Some(did)),
                    other => Err(other),
                }
            }
        }
    }

    /// Goes there. Each app begins anew.
    fn begin_in(&mut self, app: Option<&str>) -> Result<(), Outcome> {
        if let Some(app) = app
            && let Some((_, Some(before))) = self.go_to(app)?
        {
            self.settle(&before, LOADING, View::eq)?;
        }
        (self.has_begun, self.has_changed, self.has_no_chat) = (false, false, false);
        (self.early, self.seen) = (None, None);
        Ok(())
    }

    /// Does these steps there. Only `request` is in your own words, and says what is allowed.
    fn do_all(
        &mut self,
        app: Option<&str>,
        request: &str,
        steps: &[String],
    ) -> Result<Option<String>, Outcome> {
        self.log("steps", json!({"steps": steps}));
        self.begin_in(app)?;
        let plan: Vec<planner::Part> = steps.iter().cloned().map(planner::Part::Do).collect();
        match self.carry_out_plan(request, &plan)? {
            Outcome::Done(did) | Outcome::Answer(did) => Ok(Some(did)),
            other => Err(other),
        }
    }

    /// All that is written in the window.
    fn open_text(&mut self) -> Result<String, Outcome> {
        // The text of a document is the name of its field, with all that is before a ":".
        let view = self.view()?;
        let mut fields = view.items.iter().filter(|item| item.kind == "field");
        match fields.next().filter(|_| fields.next().is_none()) {
            Some(field) => Ok(field.name.clone()),
            None => Ok(self.all_there_is()?.text()),
        }
    }

    /// The names of all that is asked for: from the text that is open, or from the lists of an app with many pages.
    fn all_of(&mut self, things: &str) -> Result<Vec<String>, Outcome> {
        let sight = self.all_there_is()?;
        let names = if sight.parts().count() > 1 {
            let all = self.find_out(&format!("Which {things}?"))?;
            all.split([',', '\n'])
                .flat_map(|part| part.split(" and "))
                .map(|name| name.trim().to_owned())
                .collect()
        } else {
            let text = self.open_text()?;
            if let Some(all) = legs::listed(&text) {
                return Ok(all);
            }
            self.in_window(|window| window.things(things, &text))?
        };
        let names: Vec<String> = names.into_iter().filter(|name| !name.is_empty()).collect();
        if names.is_empty() {
            return Err(Outcome::Stuck(format!("I found no {things} there.")));
        }
        Ok(names)
    }

    /// Looks for the answer on this page, and then in the rest of the app.
    fn find_out(&mut self, question: &str) -> Result<String, Outcome> {
        self.body.tell("read the page");
        let unknown = || Outcome::Stuck(format!("I could not find out: {question}"));
        let known = |found: Result<Option<Outcome>, Outcome>| match found {
            Err(Outcome::NotFound(_)) => Err(unknown()),
            other => other,
        };
        let planned = known(self.do_with_plan(question))?;
        self.early = None;
        let found = match planned {
            Some(answer) => Some(answer),
            None if long::asks_for_all(question) => known(self.look_everywhere(question))?,
            None => match self.read_for(question)? {
                Some(answer) => Some(answer),
                None => known(self.look_everywhere(question))?,
            },
        };
        match found {
            Some(Outcome::Answer(answer)) if !answer.trim().is_empty() => Ok(answer),
            _ => Err(unknown()),
        }
    }

    /// A question may have any words in it, and the plan may leave it out.
    fn look_everywhere(&mut self, question: &str) -> Result<Option<Outcome>, Outcome> {
        if self.all_there_is()?.parts().count() < 2 {
            return Ok(None);
        }
        let mut plan = self.plan(question)?;
        if plan.is_empty() || plan.iter().any(|part| matches!(part, planner::Part::Do(_))) {
            plan = vec![planner::Part::Find(question.into())];
        }
        self.carry_out_plan(question, &plan).map(Some)
    }

    /// Puts this at the end of the text that is open.
    fn write_down(&mut self, text: &str) -> Result<String, Outcome> {
        let view = self.view()?;
        let fields: Vec<&Item> = view.items.iter().filter(|item| item.kind == "field").collect();
        let [field] = fields[..] else {
            let place = &view.app_name;
            return Err(Outcome::Stuck(format!(
                "I am not sure where in {place} to write \"{text}\"."
            )));
        };
        let (item, text) = (field.clone(), Some(text.to_owned()));
        self.fill_in_one(&Detail { item, text }, &view)?
            .ok_or_else(|| Outcome::Stuck("The screen changed.".into()))
    }

    fn with_facts(&mut self, what: &str, facts: &[String]) -> Result<String, Outcome> {
        let helper = self.mind.helper(self.control, self.epoch);
        let mut helper = helper.ok_or_else(|| Outcome::Failed("The local model is not running.".into()))?;
        let said = long::say_again(&mut *helper, what, facts);
        drop(helper);
        self.still_running()?;
        said
    }
}
