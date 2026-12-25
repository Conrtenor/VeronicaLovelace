//! The part of a task that is a question. It is answered from the page, and nothing is changed for it.

use super::*;
use crate::models::answerer;
use crate::task::long::asks_for_all;

impl Task<'_> {
    /// Answers a question about what is on the screen. If it is not there, it may open one thing that is about it.
    pub(super) fn tell_about(&mut self, question: &str) -> Result<Outcome, Outcome> {
        let mut view = self.view()?;
        // The page may only show today, and the question is about Friday.
        if let Some(i) = moments::other_day(&view, question, self.body.today()) {
            let plan = use_item(&view.items[i], 1, None);
            if self.is_harmless(&plan) && self.carry_out(&plan)?.is_some() {
                view = self.settle(&view, REACTION, View::eq)?.0;
            }
        }
        // The answer to "Which files are large?" is every one of them.
        if asks_for_all(question)
            && let Ok(Some(answer @ Outcome::Answer(_))) = self.look_further(question)
        {
            return Ok(answer);
        }
        self.still_running()?;
        self.body.tell("read the page");
        if let Some(answer) = self.read_for(question)? {
            return Ok(answer);
        }
        if let Some(outcome) = self.look_further(question)? {
            return Ok(outcome);
        }
        let nothing = || Outcome::Stuck("I found no answer to that on this page.".into());
        let Some((name, plan)) = self.leads_to(&view, question)? else {
            return Err(nothing());
        };
        self.carry_out(&plan)?.ok_or_else(nothing)?;
        self.settle(&view, LOADING, View::eq)?;
        self.body.tell("read the page");
        match self.read_for(question)? {
            Some(answer) => Ok(answer),
            None => Ok(Outcome::Answer(format!(
                "I found no answer to that, but I opened \"{name}\" for you."
            ))),
        }
    }

    pub(super) fn read_for(&mut self, question: &str) -> Result<Option<Outcome>, Outcome> {
        let begun = Instant::now();
        let page = self.body.page().map_err(Outcome::Failed)?;
        self.still_running()?;
        let read = begun.elapsed().as_millis() as u64;
        let now = format!("{}, {}", self.body.today().in_full(), self.body.clock());
        let (mut asked, mut trouble) = (vec![], vec![]);
        let (mind, control, epoch) = (&mut *self.mind, self.control, self.epoch);
        let found = answerer::answer(&page, question, &now, &mut |who, prompt| {
            asked.push(format!("{who:?}"));
            let said = mind.answer_from(who, prompt, control, epoch);
            trouble.extend(said.as_ref().err().map(|why| format!("{why:?}")));
            said
        });
        self.still_running()?;
        self.log(
            "read",
            json!({"lines": page.lines.len(), "read_ms": read, "asked": asked, "trouble": trouble,
                "answer_ms": begun.elapsed().as_millis() as u64 - read}),
        );
        let Some(answer) = found.map_err(failed)? else {
            return Ok(None);
        };
        if let Some(place) = answer.place.filter(|place| self.body.shows(place)) {
            self.body.point(beginning(&place));
        }
        Ok(Some(Outcome::Answer(answer.text)))
    }

    /// Something to open that is about this question, and nothing that changes anything: "Opening hours" for
    /// "when are you open?".
    fn leads_to(&mut self, view: &View, question: &str) -> Result<Option<(String, Plan)>, Outcome> {
        let begun = Instant::now();
        let pick = self.mind.leads_to(view, question, self.control, self.epoch);
        self.still_running()?;
        let pick = pick.map_err(failed)?;
        let item = pick.as_ref().and_then(Pick::item).map(|i| &view.items[i]);
        self.log(
            "leads to",
            json!({"thing": item.map(|item| &item.name), "pick_ms": begun.elapsed().as_millis() as u64}),
        );
        let Some(item) = item else {
            return Ok(None);
        };
        let times = if matches!(pick, Some(Pick::Open(_))) { 2 } else { 1 };
        let (name, plan) = (matcher::label(item).to_owned(), use_item(item, times, None));
        Ok(self.is_harmless(&plan).then_some((name, plan)))
    }

    /// Is it one click that nobody has to be asked about?
    fn is_harmless(&mut self, (actions, item): &Plan) -> bool {
        let [action @ Action::Click { .. }] = &actions[..] else {
            return false;
        };
        let target = self.body.target(action, item.as_ref());
        target.is_some_and(|target| lock(self.policy).check(action, &target) == Verdict::Allow)
    }
}
