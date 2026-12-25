//! Long tasks on real windows. `task::long` says what to click and what to write, and here that goes the same way
//! as everything else: with your permission, and never after a stop.

use super::*;
use crate::models::planner::{self, stems};
use crate::task::long::sight::without_count;
use crate::task::long::words::plain;
use crate::task::long::{self, Desk, Helper, Lesson, Sight, World};
use regex::Regex;
use std::sync::LazyLock;

macro_rules! pattern {
    ($name:ident, $text:expr) => {
        static $name: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(&format!("(?i){}", $text)).expect("a pattern that is written here"));
    };
}
// About many things, or about the one that is best in something.
pattern!(
    MANY,
    r"\b(all|every|everyone|everybody|everything|each|both|cheapest|(most|least) \w+|best|worst|better|largest|biggest|smallest|newest|latest|oldest|highest|lowest|longest|shortest|fastest)\b"
);
// Something has to be looked up first.
pattern!(
    LOOKED_UP,
    r"\b(that|which|who) (is|are|was|has|have|had|takes?|costs?|says?)\b|\b(asks?|asked|suggests?|suggested|wants|needs) |\b(in|from) (his|her|their|the|my|\w+'s) (\w+ )?(e?mail|message|letter|note|newsletter)s?\b"
);
pattern!(OPENS_IT, r"^(please )?(open|show|go|see|view|look|read|visit)\b");
// The same in something you want to tell someone.
pattern!(
    TELLS_FACT,
    r"\b(what|when|where|which|how (much|many|long|far|old)|everyone|everybody)\b"
);
// These are about what you see now.
pattern!(
    RIGHT_HERE,
    r"^(please )?(scroll|click|press|tap|type|select|search|play|pause|zoom|copy|paste|undo|redo|mute|unmute)\b"
);
// Things of the Mac and not of an app.
pattern!(
    OF_THE_MAC,
    r"\b(tabs?|apps?|screen|volume|brightness|desktop)\b|\b(this|that|these|all|every|both|other|new|my) (\w+ )?windows?\b|^(please )?(close|open|minimi[sz]e|maximi[sz]e|move|resize|hide|show|switch|arrange|make|zoom|bring) .*\bwindows?\b"
);
pattern!(
    SENDS,
    r"^(send|reply|post|publish|tweet|gönder|yanıtla|senden|antworten|enviar|responder|invia|rispondi|envoyer|répondre)\b"
);

// What you can do with anything, so no button has to say it.
pattern!(
    EVERYWHERE,
    r"^(please )?(open|go to|go|show|close|choose|pick|set|put|enter|fill in|fill|write|turn|switch|check|tick|mark|use|start|stop|change|make|get|take|give|find|look at)\b"
);

/// A request with more words than this is rarely about only one thing on the screen.
const MANY_WORDS: usize = 5;
/// An app with fewer parts than this has nowhere else to look.
const PARTS: usize = 2;
/// One question names this many things at most, and a yes is only for those.
const IN_ONE_QUESTION: usize = 20;

/// Things that get the same done to them, one after the other.
pub(super) struct Batch {
    names: Vec<String>,
    pub(super) now: usize,
    /// What you said yes to, and for how many of them.
    allowed: HashMap<String, usize>,
    /// The screen shows that this is really about the one it should be.
    pub(super) is_it: bool,
    /// What was just done to this one. The app may ask whether you are sure.
    did: Option<(usize, String)>,
}

impl Batch {
    pub(super) fn new(names: &[String]) -> Self {
        Self {
            names: names.to_vec(),
            now: 0,
            allowed: HashMap::new(),
            is_it: false,
            did: None,
        }
    }

    /// What a button does, whichever of them it is for.
    fn key(&self, target: &Target) -> String {
        let label = plain(target.label.as_deref().unwrap_or_default());
        let name = self.names.get(self.now).map_or(String::new(), |name| plain(name));
        format!("{:?} {}", target.app_id, label.replace(&name, "").trim())
    }

    pub(super) fn is_allowed(&mut self, target: &Target) -> bool {
        let key = self.key(target);
        let is_sure = self.is_it
            || self
                .did
                .as_ref()
                .is_some_and(|(n, did)| *n == self.now && *did == key);
        let is_allowed = is_sure && self.allowed.get(&key).is_some_and(|until| self.now < *until);
        if is_allowed {
            self.did = Some((self.now, key));
        }
        is_allowed
    }

    /// The names a question is about. Empty if it is only about one thing.
    fn asked(&self) -> &[String] {
        let left = self.names.get(self.now..).unwrap_or_default();
        if self.is_it && left.len() > 1 {
            &left[..left.len().min(IN_ONE_QUESTION)]
        } else {
            &[]
        }
    }

    pub(super) fn question(&self, what: &str) -> String {
        match self.asked() {
            [] => what.into(),
            all => format!(
                "{what}, and the same for all of these {}: {}",
                all.len(),
                all.join(", ")
            ),
        }
    }

    pub(super) fn allow(&mut self, target: &Target) {
        let (key, many) = (self.key(target), self.asked().len());
        if many > 0 {
            self.allowed.insert(key.clone(), self.now + many);
        }
        self.did = Some((self.now, key));
    }
}

/// The window that a long task works in.
struct Window<'a, 'b> {
    task: &'a mut Task<'b>,
    whole: Whole,
    is_whole: bool,
    sight: Sight,
    /// What there is to choose in the lists that were opened.
    options: HashMap<String, Vec<String>>,
}

impl Window<'_, '_> {
    fn item(&self, id: usize) -> Result<Item, Outcome> {
        let item = id.checked_sub(1).and_then(|i| self.whole.view.items.get(i));
        item.cloned().ok_or_else(changed)
    }

    /// Brings it into sight if it is not, and tells where it is now. Only the last look at a window tells how to
    /// get at the things in it, so this is always a new one.
    fn bring(&mut self, id: usize) -> Result<(Item, View), Outcome> {
        let item = self.item(id)?;
        if self.is_whole && self.whole.is_out(&item) {
            let shown = self.task.show(&self.whole, id - 1)?;
            let (view, item) = shown.ok_or_else(changed)?;
            return Ok((item.ok_or_else(changed)?, view));
        }
        let view = self.task.view()?;
        let now = beyond::same(&view, &item).cloned();
        Ok((now.ok_or_else(changed)?, view))
    }

    /// Is it clear from the screen that this belongs to the thing it is about?
    fn is_about(&self, id: usize, name: &str) -> bool {
        let name = plain(name);
        let has = |text: &str| !name.is_empty() && plain(text).contains(&name);
        let thing = self.sight.things.iter().find(|thing| thing.id == id);
        has(self.sight.title())
            || thing.is_some_and(|thing| has(&thing.name))
            || self.sight.row_of(id).is_some_and(|row| has(&row.text))
    }

    /// The words that this button sends, and where to.
    fn letter(&self, id: usize) -> Option<String> {
        let button = self.sight.things.iter().find(|thing| thing.id == id)?;
        if button.kind != "button" || !SENDS.is_match(&button.name) {
            return None;
        }
        let form = self.sight.forms().into_iter().find(|form| form.button.id == id);
        let fields = form.map_or(vec![], |form| form.fields);
        let written = fields.iter().filter(|field| !field.value.trim().is_empty());
        let words: Vec<String> = written
            .map(|field| format!("{}: \"{}\"", field.name, field.value))
            .collect();
        Some(format!(
            "{} on \"{}\" ({})",
            button.name,
            self.sight.title(),
            words.join(", ")
        ))
    }

    /// Asks you in every mode. `Err` if you say no.
    fn you_say(&mut self, what: &str, reason: String) -> Result<(), Outcome> {
        let prompt = Prompt {
            action: what.into(),
            reason,
            can_allow_for_task: false,
            can_say_yes: true,
        };
        let task = &mut *self.task;
        let answer = task.approver.ask(&prompt, task.control, task.epoch);
        task.still_running()?;
        task.log("asked", json!({"action": what, "answer": format!("{answer:?}")}));
        match answer {
            Answer::No => Err(Outcome::Declined(what.into())),
            _ => Ok(()),
        }
    }

    /// Others will read this, so it asks in every mode, and shows all the words.
    fn send(&mut self, id: usize, letter: &str) -> Result<(), Outcome> {
        let (item, _) = self.bring(id)?;
        let action = click(item.frame.middle(), 1);
        let target = self.task.body.target(&action, Some(&item)).ok_or_else(changed)?;
        let what = format!("{letter} in {}", self.whole.view.app_name);
        let reason = match lock(self.task.policy).check_message(&action, &target) {
            Verdict::Refuse(why) => return Err(Outcome::Failed(why)),
            Verdict::Ask { reason, .. } => reason,
            Verdict::Allow => String::new(),
        };
        self.you_say(&what, reason)?;
        // The yes was for exactly these words.
        self.see()?;
        let place = |button: &Item| button.kind == item.kind && button.name == item.name;
        let now = self.whole.view.items.iter().position(place).ok_or_else(changed)? + 1;
        if self.letter(now).as_deref() != Some(letter) {
            return Err(Outcome::Stuck(
                "The words changed while I asked you, so I sent nothing.".into(),
            ));
        }
        let (item, before) = self.bring(now)?;
        let action = click(item.frame.middle(), 1);
        if self.task.body.target(&action, Some(&item)).is_none() {
            return Err(changed());
        }
        self.task.body.point(middle(&item));
        self.task.perform(&action, &what)?;
        self.task.settle(&before, LOADING, View::eq)?;
        self.see().map(drop)
    }

    fn helper<T>(&mut self, ask: impl FnOnce(&mut dyn Helper) -> Result<T, Outcome>) -> Result<T, Outcome> {
        let helper = self.task.mind.helper(self.task.control, self.task.epoch);
        let mut helper = helper.ok_or_else(|| Outcome::Failed("The local model is not running.".into()))?;
        let said = ask(&mut *helper);
        drop(helper);
        self.task.still_running()?;
        said
    }
}

/// Does something on this page have at least two of your words in its name? Then one of them may be misheard.
pub(super) fn is_named_here(request: &str, sight: &Sight) -> bool {
    let mut asked = stems(request);
    asked.retain(|word| !planner::is_little(word));
    // A click on a line only opens it. More than that needs something here that says it.
    let verb = stems(request).into_iter().find(|word| word != "please");
    let says_it = |name: &str| verb.as_ref().is_some_and(|verb| stems(name).contains(verb));
    let has_button = |thing: &long::Thing| thing.kind != "link" && says_it(&thing.name);
    let is_enough = OPENS_IT.is_match(request) || sight.things.iter().any(has_button);
    sight.things.iter().any(|thing| {
        let name = stems(&thing.name);
        let is_named = asked.iter().filter(|word| name.contains(word)).count() > 1;
        is_named && (is_enough || thing.kind != "link" || says_it(&thing.name))
    })
}

/// How long to wait for what comes of a click, if nothing does. A page that is open already mostly stays as it is.
fn patience(kind: &str, name: &str, title: &str) -> Duration {
    let is_open = !title.is_empty() && without_count(name) == without_count(title);
    match kind {
        "link" if is_open => SAME_PAGE,
        "link" => LOADING,
        _ => REACTION,
    }
}

fn changed() -> Outcome {
    Outcome::Stuck("The screen changed.".into())
}

impl World for Window<'_, '_> {
    fn see(&mut self) -> Result<Sight, Outcome> {
        let view = self.task.view()?;
        let whole = self.task.body.whole();
        self.task.still_running()?;
        self.is_whole = whole.is_some();
        self.whole = whole.unwrap_or(Whole {
            view,
            shown: Rect::default(),
        });
        self.sight = Sight::of(&self.whole.view);
        for thing in &mut self.sight.things {
            if let Some(options) = self.options.get(&thing.name).filter(|_| thing.kind == "list") {
                thing.options.clone_from(options);
            }
        }
        Ok(self.sight.clone())
    }

    fn press(&mut self, id: usize) -> Result<(), Outcome> {
        if let Some(letter) = self.letter(id) {
            return self.send(id, &letter);
        }
        let now = self
            .task
            .batch
            .as_ref()
            .and_then(|batch| batch.names.get(batch.now).cloned());
        let is_it = now.is_some_and(|name| self.is_about(id, &name));
        if let Some(batch) = &mut self.task.batch {
            batch.is_it = is_it;
        }
        let (item, before) = self.bring(id)?;
        let patience = patience(&item.kind, &item.name, self.sight.title());
        let click = Detail { item, text: None };
        self.task.fill_in_one(&click, &before)?.ok_or_else(changed)?;
        self.task.settle(&before, patience, View::eq)?;
        // The numbers of things are for the page that is there now.
        self.see().map(drop)
    }

    fn write(&mut self, id: usize, text: &str) -> Result<(), Outcome> {
        let (item, view) = self.bring(id)?;
        if item.kind == "popup" {
            for _ in 0..=MAX_TRIES {
                match self.task.choose(&item, &view, text, By::Name(text.into()))? {
                    Chose::This(_) => return Ok(()),
                    Chose::Moved => {}
                    Chose::Opened(_) | Chose::Nothing => break,
                }
            }
            let list = matcher::label(&item);
            return Err(Outcome::Stuck(format!(
                "I could not choose \"{text}\" in \"{list}\"."
            )));
        }
        let today = self.task.body.today();
        let written = if item.parts {
            None
        } else {
            moments::written(&item, text, text, today)
        };
        let text = Some(written.unwrap_or_else(|| text.into()));
        self.task
            .fill_in_one(&Detail { item, text }, &view)?
            .ok_or_else(changed)?;
        Ok(())
    }

    fn options(&mut self, id: usize) -> Result<Vec<String>, Outcome> {
        let (list, _) = self.bring(id)?;
        let mut choices = vec![];
        if self.task.carry_out(&use_item(&list, 1, None))?.is_some() {
            choices = self.task.body.choices(&list);
            self.task.still_running()?;
            if choices.is_empty() {
                choices = self.task.body.choices_by_key(&list);
                self.task.still_running()?;
            }
            if !choices.is_empty() {
                self.task.body.close(&list);
            }
        }
        let names: Vec<String> = choices.into_iter().map(|item| item.name).collect();
        self.options.insert(matcher::label(&list).into(), names.clone());
        Ok(names)
    }

    fn tell(&mut self, doing: &str) {
        self.task.body.tell(doing);
    }
    fn sure(&mut self, doing: &str, why: &str) -> Result<(), Outcome> {
        self.you_say(doing, format!("{why} Is this what you mean?"))
    }
    fn for_each(&mut self, names: &[String]) {
        self.task.batch = Some(Batch::new(names));
    }
    fn about(&mut self, which: Option<usize>) {
        match (which, &mut self.task.batch) {
            (Some(which), Some(batch)) => batch.now = which,
            _ => self.task.batch = None,
        }
    }
}

impl Helper for Window<'_, '_> {
    fn say(&mut self, lesson: Lesson, prompt: &str, grammar: &str) -> Result<String, Outcome> {
        self.helper(|helper| helper.say(lesson, prompt, grammar))
    }
    fn likely(&mut self, lesson: Lesson, prompt: &str) -> Result<f64, Outcome> {
        self.helper(|helper| helper.likely(lesson, prompt))
    }
    fn read(&mut self, question: &str, page: &str, today: Day) -> Result<Option<String>, Outcome> {
        self.helper(|helper| helper.read(question, page, today))
    }
    fn things(&mut self, asked: &str, page: &str) -> Result<Vec<String>, Outcome> {
        self.helper(|helper| helper.things(asked, page))
    }
}

impl Task<'_> {
    pub(super) fn all_there_is(&mut self) -> Result<Sight, Outcome> {
        let view = self.view()?;
        let whole = self.body.whole();
        Ok(Sight::of(&whole.map_or(view, |whole| whole.view)))
    }

    /// Makes a plan if this is more than one thing on this page, and carries it out. `None` if it is not.
    pub(super) fn do_with_plan(&mut self, request: &str) -> Result<Option<Outcome>, Outcome> {
        // "Star it and write to Lea" is more than a message.
        let is_message = messages::is_surely_one(request) && messages::after(request).is_none();
        let is_long = match is_message {
            true => TELLS_FACT.is_match(request) || LOOKED_UP.is_match(request),
            false => MANY.is_match(request) || LOOKED_UP.is_match(request),
        };
        let has_many = request.split_whitespace().count() > MANY_WORDS && !is_message;
        if RIGHT_HERE.is_match(request) || OF_THE_MAC.is_match(request) || !is_long && !has_many {
            return Ok(None);
        }
        let sight = self.all_there_is()?;
        if sight.parts().count() < PARTS {
            return Ok(None);
        }
        // "Mark all as read" can be the name of a button.
        if matcher::with_name(&self.view()?.items, request).is_some() {
            return Ok(None);
        }
        // One step knows more about forms that are open already.
        let is_here =
            !sight.forms().is_empty() || is_named_here(request, &sight) || self.is_all_here(request, &sight);
        if is_here && !is_long {
            return Ok(None);
        }
        // An app, a website, a text that you name, or scrolling is clear without a plan.
        let steps = self.split(request)?;
        let is_do = |step: &Step| matches!(step, Step::Do(what) if messages::to_write(what).is_none());
        let tells = |step: &Step| matches!(step, Step::Message(_));
        let is_clear = if is_long {
            !steps.iter().any(|step| is_do(step) || tells(step))
        } else {
            !steps.iter().any(is_do) || !steps.iter().all(|step| is_do(step) || tells(step))
        };
        // A question is not split later.
        if sorter::sort(request) == [Part::Do(request.trim().into())] {
            self.early = Some(steps);
        }
        if is_clear {
            return Ok(None);
        }
        let plan = self.plan(request)?;
        let looks_up = plan.iter().any(|part| {
            matches!(
                part,
                planner::Part::Find(_) | planner::Part::Each { .. } | planner::Part::Pick(..)
            )
        });
        let is_worth_it = looks_up || !is_message && !is_here;
        if !is_worth_it {
            return Ok(None);
        }
        self.carry_out_plan(request, &plan).map(Some)
    }

    /// Nothing on this page fits. It may be in another part of the app.
    pub(super) fn look_further(&mut self, request: &str) -> Result<Option<Outcome>, Outcome> {
        // What you put in quotes is to be written right here.
        let is_text = request.contains(['"', '“', '„']);
        if is_text
            || RIGHT_HERE.is_match(request)
            || OF_THE_MAC.is_match(request)
            || leaving::is_of_some_app(request)
        {
            return Ok(None);
        }
        if self.all_there_is()?.parts().count() < PARTS {
            return Ok(None);
        }
        let plan = self.plan(request)?;
        self.carry_out_plan(request, &plan).map(Some)
    }

    /// Is every thing that you name on this page?
    fn is_all_here(&self, request: &str, sight: &Sight) -> bool {
        let here = stems(&sight.shown());
        let words = stems(&EVERYWHERE.replace(request, ""));
        words
            .iter()
            .all(|word| planner::is_little(word) || here.contains(word))
    }

    pub(super) fn plan(&mut self, request: &str) -> Result<Vec<planner::Part>, Outcome> {
        let begun = Instant::now();
        let plan = self.mind.plan(request, self.control, self.epoch);
        self.still_running()?;
        let plan = plan.map_err(failed)?;
        self.log(
            "planned",
            json!({"plan": format!("{plan:?}"), "plan_ms": begun.elapsed().as_millis() as u64}),
        );
        Ok(plan)
    }

    pub(super) fn carry_out_plan(
        &mut self,
        request: &str,
        plan: &[planner::Part],
    ) -> Result<Outcome, Outcome> {
        if plan.is_empty() {
            return Err(Outcome::NotFound(request.into()));
        }
        let today = self.body.today();
        self.step = request.into();
        let outcome = self.in_window(|window| long::carry_out(request, plan, window, today));
        self.mind.planned();
        outcome
    }

    pub(super) fn in_window<T>(
        &mut self,
        work: impl FnOnce(&mut dyn Desk) -> Result<T, Outcome>,
    ) -> Result<T, Outcome> {
        let mut window = Window {
            task: self,
            whole: Whole::default(),
            is_whole: false,
            sight: Sight::default(),
            options: HashMap::new(),
        };
        let outcome = work(&mut window);
        self.batch = None;
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_to_the_page_that_is_open_needs_less_time() {
        assert_eq!(patience("link", "Bills", "Guests"), LOADING);
        assert_eq!(patience("link", "Guests", "Guests"), SAME_PAGE);
        assert_eq!(patience("link", "Inbox (3)", "Inbox"), SAME_PAGE);
        assert_eq!(patience("link", "", ""), LOADING);
        assert_eq!(patience("button", "Guests", "Guests"), REACTION);
        assert!(SAME_PAGE < REACTION && REACTION < LOADING);
    }

    #[test]
    fn not_every_window_is_one_of_the_mac() {
        for of_the_mac in [
            "Close this window",
            "Close all Safari windows",
            "make the window bigger",
            "Open a new tab",
            "Move the window to the left",
        ] {
            assert!(OF_THE_MAC.is_match(of_the_mac), "{of_the_mac}");
        }
        for of_an_app in [
            "What is the price of the side window?",
            "Give the job with the broken window to the mechanic who knows windows",
        ] {
            assert!(!OF_THE_MAC.is_match(of_an_app), "{of_an_app}");
        }
    }
}
