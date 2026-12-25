//! Tasks that take several pages. A plan from `models::planner` is carried out here: code goes through lists,
//! compares, remembers and checks, and only asks a model short questions. It works on any `World`, so the same code
//! runs on real windows and on the made-up apps in `bench/long`.

mod answering;
mod days;
mod doing;
mod doubt;
mod finding;
mod recall;
pub mod sight;
pub mod words;

#[cfg(test)]
mod tests;

use crate::models::calendar::Day;
use crate::models::planner::{Part, forgotten};
use crate::task::agent::Outcome;
use recall::Recall;
use regex::Regex;
use serde_json::Value;
pub use sight::{Row, Sight, Thing};
use std::sync::LazyLock;
use words::{CLOCK, GOES_AWAY, clock, plain, reckon};

/// The app that is worked in.
pub trait World {
    fn see(&mut self) -> Result<Sight, Outcome>;
    /// Clicks on this, and waits for what comes of it.
    fn press(&mut self, id: usize) -> Result<(), Outcome>;
    /// Puts this into a field, or chooses it in a list.
    fn write(&mut self, id: usize, text: &str) -> Result<(), Outcome>;
    /// What there is to choose in this list, if `see` did not tell.
    fn options(&mut self, _id: usize) -> Result<Vec<String>, Outcome> {
        Ok(vec![])
    }
    /// Tells what it is doing.
    fn tell(&mut self, _doing: &str) {}
    /// Asks you whether it is right to do this, because of what speaks against it. `Err` if it is not.
    fn sure(&mut self, _doing: &str, _why: &str) -> Result<(), Outcome> {
        Ok(())
    }
    /// What comes now is done for all of these, one after the other. One yes from you can be for all of them.
    fn for_each(&mut self, _names: &[String]) {}
    /// Now it is about this one of them. `None` once all are done.
    fn about(&mut self, _which: Option<usize>) {}
    /// What comes next may change something, so nothing that was seen before can be trusted.
    fn changes(&mut self) {}
}

/// The models. They only answer, and what they say is checked.
pub trait Helper {
    /// A short answer that has to follow `grammar`.
    fn say(&mut self, lesson: Lesson, prompt: &str, grammar: &str) -> Result<String, Outcome>;
    /// How likely the answer is yes, from 0 to 1.
    fn likely(&mut self, lesson: Lesson, prompt: &str) -> Result<f64, Outcome>;
    /// Answers a question from a page. `None` if the page does not say it.
    fn read(&mut self, question: &str, page: &str, today: Day) -> Result<Option<String>, Outcome>;
    /// Everything in this text that is asked for.
    fn things(&mut self, asked: &str, page: &str) -> Result<Vec<String>, Outcome>;
}

/// What a model was taught for a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lesson {
    /// Is this line one of the things?
    Fits,
    /// What to open to find something.
    Go,
    /// Which part of the app to look in.
    Part,
    /// Says a step again with the facts in it.
    Again,
    /// What to click next.
    Step,
    /// What goes into this field.
    Form,
    /// Is this the button for it?
    Press,
    /// Is this the form for it?
    Belongs,
}

static LESSONS: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("lessons.json")).expect("the lessons are JSON"));

impl Lesson {
    pub const ALL: [Self; 8] = [
        Self::Fits,
        Self::Go,
        Self::Part,
        Self::Again,
        Self::Step,
        Self::Form,
        Self::Press,
        Self::Belongs,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Fits => "fits",
            Self::Go => "go",
            Self::Part => "part",
            Self::Again => "again",
            Self::Step => "step",
            Self::Form => "form",
            Self::Press => "press",
            Self::Belongs => "belongs",
        }
    }

    pub fn rules(self) -> &'static str {
        LESSONS[self.name()]["rules"].as_str().unwrap_or_default()
    }

    /// Questions and their answers.
    pub fn examples(self) -> impl Iterator<Item = (&'static str, &'static str)> {
        let all = LESSONS[self.name()]["examples"].as_array().into_iter().flatten();
        all.filter_map(|pair| Some((pair[0].as_str()?, pair[1].as_str()?)))
    }
}

/// So many words in a row for a grammar, each as it is.
fn one_of<'a>(names: impl IntoIterator<Item = &'a str>) -> String {
    let quoted = |name| Value::from(name).to_string();
    names.into_iter().map(quoted).collect::<Vec<_>>().join(" | ")
}

/// Both in one.
pub trait Desk: World + Helper {}
impl<T: World + Helper> Desk for T {}

/// Carries out the plan for this request. `Err` ends it early.
pub fn carry_out(request: &str, plan: &[Part], app: &mut dyn Desk, today: Day) -> Result<Outcome, Outcome> {
    if let Some(who) = answering::whose_question(request) {
        let mut app = Recall::new(app);
        let mut long = Long::new(&mut app, today);
        long.request = request.into();
        let end = long.answer_question_of(&who)?;
        app.finish()?;
        return Ok(end);
    }
    let plan = &in_your_words(request, plan)[..];
    let goes_through_all = plan.iter().any(|part| matches!(part, Part::Each { .. }));
    let lost = forgotten(request, plan);
    let acts = plan.iter().any(|part| matches!(part, Part::Do(_)));
    // The model may not make a "pay it" out of a "write it down".
    let invented = plan
        .iter()
        .find(|part| matches!(part, Part::Do(what) if !is_your_verb(what, request)));
    if let Some(invented) = invented {
        let why = format!(
            "I am not sure that you want me to: {}. Please say it in another way.",
            invented.text()
        );
        return Err(Outcome::Stuck(why));
    }
    let numbers = lost_numbers(request, plan);
    if acts && !numbers.is_empty() {
        let why = format!(
            "I am not sure what you mean with \"{}\". Please say it in another way.",
            numbers.join(", ")
        );
        return Err(Outcome::Stuck(why));
    }
    // What you do not want is not in a plan.
    if goes_through_all && !lost.is_empty() && !SAYS_NOT.is_match(request) {
        let why = format!(
            "I am not sure that I understood \"{}\". Please say it in another way.",
            lost.join(", ")
        );
        return Err(Outcome::Stuck(why));
    }
    let mut app = Recall::new(app);
    let mut long = Long::new(&mut app, today);
    long.request = request.into();
    long.plan = plan.iter().map(Part::text).collect::<Vec<_>>().join("\n");
    let end = long.run(plan)?;
    app.finish()?;
    Ok(end)
}

/// Does the same for each of these. The name goes where "{}" is.
pub fn for_each(names: &[String], step: &str, app: &mut dyn Desk, today: Day) -> Result<Outcome, Outcome> {
    let mut app = Recall::new(app);
    let mut long = Long::new(&mut app, today);
    let (mut done, mut missed) = (vec![], vec![]);
    long.app.for_each(names);
    for (n, name) in names.iter().enumerate() {
        long.app.about(Some(n));
        let what = step.replace("{}", name);
        let list = if long.act(&what, None)? {
            &mut done
        } else {
            &mut missed
        };
        list.push(what);
    }
    long.app.about(None);
    if missed.is_empty() {
        Ok(Outcome::Done(done.join(", then ")))
    } else {
        Err(stuck(&missed, &done))
    }
}

/// Finds out the same about each of the things: from its line, or else from its page.
pub fn gather(things: &str, what: &str, app: &mut dyn Desk, today: Day) -> Result<Vec<String>, Outcome> {
    let mut app = Recall::new(app);
    let mut long = Long::new(&mut app, today);
    // "The phone numbers of the Juniors".
    let is_group = !things.contains(' ') && things.starts_with(char::is_uppercase);
    let mut all = if is_group {
        long.of_group(things, what)?
    } else {
        vec![]
    };
    if all.is_empty() {
        all = long.each(things, SURE, None, false)?;
    }
    let mut found = vec![];
    for one in &all {
        let question = format!("What is {what}?");
        let mut answer = long.app.read(&question, &one.text, today)?;
        if answer.as_ref().is_none_or(|answer| words::is_none(answer)) {
            long.go_back()?;
            let link = long
                .app
                .see()?
                .links()
                .find(|link| link.name == one.name)
                .map(|link| link.id);
            if let Some(link) = link {
                long.app.press(link)?;
                let page = long.app.see()?.text();
                answer = long.app.read(&question, &page, today)?;
            }
        }
        let answer = answer.filter(|answer| !words::is_none(answer));
        found.push(
            answer.ok_or_else(|| Outcome::Stuck(format!("I could not find {what} for {}.", one.name)))?,
        );
    }
    found.dedup();
    Ok(found)
}

/// Is this step something that you asked for, if it is something serious?
fn is_your_verb(step: &str, request: &str) -> bool {
    let begins: Vec<&str> = step.split_whitespace().take(2).collect();
    words::may_press(&begins.join(" "), request)
}

/// Does this question ask about something that you did not say?
fn invents(question: &str, request: &str) -> bool {
    let said = words::telling(request);
    let start = |word: &str| word.chars().take(4).collect::<String>();
    let is_said = |word: &String| said.iter().any(|other| start(other) == start(word));
    let mut asked = words::telling(question);
    asked.retain(|word| {
        ![
            "do", "doe", "does", "which", "what", "how", "many", "much", "when", "where",
        ]
        .contains(&word.as_str())
    });
    !asked.iter().all(is_said)
}

fn first_small(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(|first| first.to_lowercase().to_string());
    first.unwrap_or_default() + chars.as_str()
}

/// Numbers in the request that are nowhere in the plan. Times can be written in another way.
fn lost_numbers(request: &str, plan: &[Part]) -> Vec<String> {
    let planned: Vec<&str> = plan.iter().map(Part::text).collect();
    let planned = planned.join(" ");
    let request = CLOCK.replace_all(request, "");
    let said = FIGURE.find_iter(&request).map(|number| number.as_str());
    let said = said.map(|number| number.trim_end_matches(['.', ':']));
    said.filter(|number| !planned.contains(number))
        .map(String::from)
        .collect()
}

/// "The article about the storm" is not just "the article": says which one again, if the plan lost that.
fn says_which(request: &str, plan: &mut [Part]) {
    const TELL: &[&str] = &[
        "about", "of", "from", "by", "for", "in", "through", "under", "behind",
    ];
    const ENDS: &[&str] = &[
        "with", "to", "on", "at", "that", "who", "which", "and", "into", "as", "so", "because", "if", "when",
        "then",
    ];
    use crate::models::planner::stems;
    let words: Vec<&str> = request.split_whitespace().collect();
    let is_the = |word: &str| word.eq_ignore_ascii_case("the");
    for (i, some) in words.windows(4).enumerate() {
        let (thing, tells) = (some[1].to_lowercase(), some[2]);
        if !is_the(some[0]) || !TELL.contains(&tells) {
            continue;
        }
        let mut which = vec![tells];
        for word in &words[i + 3..] {
            if ENDS.contains(&word.to_lowercase().as_str()) {
                break;
            }
            which.push(word.trim_end_matches([',', '.', '?', '!', ':']));
            if word.ends_with([',', '.', '?', '!', ':']) {
                break;
            }
        }
        let is_twice = words
            .windows(2)
            .filter(|two| is_the(two[0]) && two[1].to_lowercase() == thing)
            .count()
            > 1;
        // "Which article is about the storm?" has found it, and then "the article" is that one.
        let looks_for_it = |part: &Part| match part {
            Part::Find(question) => stems(question).get(1) == stems(&thing).first(),
            Part::Each { .. } | Part::Pick(..) => true,
            Part::Do(_) | Part::End => false,
        };
        let which = which.join(" ");
        let told = words::telling(&which);
        if is_twice || told.is_empty() || plan.iter().any(looks_for_it) {
            continue;
        }
        for part in plan.iter_mut() {
            let Part::Do(what) = part else { continue };
            let lower = what.to_lowercase();
            let bare = format!("the {thing}");
            let Some(at) = lower.find(&bare).map(|at| at + bare.len()) else {
                continue;
            };
            let is_word = what[at..]
                .chars()
                .next()
                .is_none_or(|next| !next.is_alphanumeric());
            let says = stems(what);
            if is_word && !told.iter().any(|word| says.contains(word)) {
                what.insert_str(at, &format!(" {which}"));
            }
        }
    }
}

/// Stands for the last answer in a step.
const THAT: &str = "{that}";

/// "A remark on it: {that} has the hole" with what was found.
fn with_that(step: &str, answer: &str) -> Option<String> {
    let (before, after) = step.split_once(THAT)?;
    let (head, says) = before.split_once(": ")?;
    let answer = answer.trim().trim_end_matches('.');
    // "Fjord has the hole" says all of it already.
    let told = words::telling(&format!("{says} {after}"));
    Some(if words::has_all(answer, &told) {
        format!("{head}: {answer}")
    } else {
        format!("{before}{answer}{after}")
    })
}

/// "When the shop opens" as "When does the shop open?"
fn when_does(asks: &str, rest: &str) -> String {
    if let Some((who, how)) = rest.split_once(" is ") {
        return format!("{asks} is {who} {how}?");
    }
    let last = rest.rsplit_once(' ');
    match last.and_then(|(start, verb)| Some((start, verb.strip_suffix('s')?))) {
        Some((start, verb)) => format!("{asks} does {start} {verb}?"),
        None => format!("{asks} {rest}?"),
    }
}

/// "Accept all ideas from Bergen": what to do, and with which things.
fn all_of(step: &str) -> Option<(String, String)> {
    let all = FOR_ALL.captures(step)?;
    let is_one_thing =
        words::whom(step).is_none() && !BECOMES.is_match(&all[2]) && !ONLY_LOOKS.is_match(step);
    is_one_thing.then(|| (all[1].to_lowercase(), all[2].trim_end_matches('.').to_owned()))
}

/// The plan, without what the model often gets wrong in requests like these.
fn in_your_words(request: &str, plan: &[Part]) -> Vec<Part> {
    let mut plan = with_your_words(request, plan);
    says_which(request, &mut plan);
    plan
}

fn with_your_words(request: &str, plan: &[Part]) -> Vec<Part> {
    // "A remark that says which tent has the hole": first which one, and then the remark.
    if let [Part::Do(step)] | [Part::Do(step), Part::End] = plan
        && let Some(says) = SAYS_WHICH.captures(step.trim_end_matches('.'))
    {
        let (asks, rest) = (says[2].to_lowercase(), says[3].trim());
        let (question, what) = if asks == "when" || asks == "where" {
            (when_does(&asks, rest), format!("{rest}: {THAT}"))
        } else {
            (format!("{asks} {rest}?"), format!("{THAT} {rest}"))
        };
        return vec![
            Part::Find(doing::first_big(&question)),
            Part::Do(format!("{}: {what}", &says[1])),
        ];
    }
    let request = request.trim().trim_end_matches(['.', '!']);
    let steps = || plan.iter().filter(|part| **part != Part::End);
    let only_does = steps().count() > 0 && steps().all(|part| matches!(part, Part::Do(_)));
    if only_does && DETAIL.is_match(request) && !AND.is_match(request) {
        return vec![Part::Do(request.into())];
    }
    // "Create an order for Nele: 3 cakes" says all there is to say.
    if doing::is_new(request)
        && request.contains(": ")
        && !SEVERAL.is_match(request)
        && !AND.is_match(request)
    {
        return vec![Part::Do(first_small(request))];
    }
    if let ([Part::Find(_)], Some(which)) = (plan, WHICH_ARE.captures(request.trim_end_matches('?'))) {
        let things = format!("{} that {} {}", &which[1], &which[2], &which[3]);
        return vec![Part::Each {
            things,
            only_one: false,
        }];
    }
    if let [Part::Find(first), Part::Find(more)] = plan
        && ABOUT_ALL.is_match(more)
        && let Some(which) = WHICH_ARE.captures(first.trim_end_matches('?'))
    {
        let things = format!("{} that {} {}", &which[1], &which[2], &which[3]);
        let all = Part::Each {
            things,
            only_one: false,
        };
        return vec![all, Part::Find(more.clone())];
    }
    // The model forgets a number, but you said it.
    if doing::is_some_of_them(request) && !AND.is_match(request) && !lost_numbers(request, plan).is_empty() {
        return vec![Part::Do(first_small(request))];
    }
    // "Helen's booking" is no question. The step can say it itself.
    if let [Part::Find(find), Part::Do(what)] = plan
        && let (Some(of), Some(does)) = (THEIR_THING.captures(find), DOES_IT.captures(what))
        && !AND.is_match(request)
        && request.contains(&of[1])
        && crate::models::planner::stems(request).first() == crate::models::planner::stems(&does[1]).first()
    {
        return vec![Part::Do(first_small(request))];
    }
    // "Give his tour on 9 January to Edith": nobody asked when it is.
    if let [Part::Find(find), Part::Do(what)] = plan
        && let Some(is) = WHEN_IS.captures(find)
        && !OF_A_TIME.is_match(request)
        && !LOOKS_UP.is_match(&is[1])
    {
        if !POINTS_AT.is_match(what) {
            return vec![Part::Do(what.clone())];
        }
        let full = IT.replace(what, regex::NoExpand(&is[1])).into_owned();
        if !POINTS_AT.is_match(&full) {
            return vec![Part::Do(full)];
        }
    }
    // "Tell everyone who": the plan would only tell the first.
    if let [Part::Find(find), Part::Do(what)] = plan
        && EVERYONE_WHO.is_match(request)
        && TO_THEM.is_match(what)
        && let Some(who) = find.strip_prefix("Who ")
    {
        let each = Part::Each {
            things: format!("person who {}", who.trim_end_matches('?')),
            only_one: false,
        };
        return vec![each, Part::Do(what.clone())];
    }
    // What is no question says only again what it is about.
    if let [Part::Find(find), Part::Do(what)] = plan
        && !find.contains('?')
        && !ASKS.is_match(find)
        && POINTS_AT.is_match(what)
        && !AND.is_match(request)
        && !SEVERAL.is_match(request)
        && !LOOKS_UP.is_match(request)
        && crate::models::planner::stems(request).first() == crate::models::planner::stems(what).first()
    {
        return vec![Part::Do(first_small(request))];
    }
    // "The phone number of the customer who ordered tea" are two questions.
    if let ([Part::Find(_)], Some(of)) = (plan, OF_THE_ONE.captures(request)) {
        return vec![
            Part::Find(format!("Which {} {}?", &of[2], &of[3])),
            Part::Find(format!("What is {} of that {}?", &of[1], &of[2])),
        ];
    }
    let mut plan = plan.to_vec();
    // "The cheapest cake" is found by comparing.
    if let Some(Part::Find(find)) = plan.first()
        && let Some(best) = THE_BEST.captures(find)
        && let Some(best_of) = crate::models::planner::best(&best[1].to_lowercase())
    {
        plan[0] = Part::Pick(best_of, best[2].to_owned());
    }
    if let Some(Part::Find(find)) = plan.first()
        && let Some(best) = BEST_AT_THE_END.captures(find)
        && let Some(best_of) = crate::models::planner::best(&best[2].to_lowercase())
    {
        plan[0] = Part::Pick(best_of, best[1].to_owned());
    }
    // "Give the shift to the one who can do it, Ines wrote me who that is"
    if let ([Part::Find(find), Part::Do(what)], Some(one)) = (&mut plan[..], TO_THE_ONE.captures(request))
        && WHO_OR_WHICH.is_match(find)
    {
        if let Some(by) = WROTE_ME.captures(request).filter(|by| !find.contains(&by[1])) {
            *find = format!("{}, as {} wrote?", find.trim_end_matches('?'), &by[1]);
        }
        *what = format!("{} to that person", first_small(&one[1]));
    }
    // The model forgets whose "it" is.
    if let ([Part::Find(_), Part::Do(what), ..], Some(theirs)) =
        (&mut plan[..], DOES_THEIRS.captures(request))
        && let Some((verb, rest)) = what.split_once(" it ")
        && verb.eq_ignore_ascii_case(&theirs[1])
    {
        *what = format!("{verb} {} {rest}", &theirs[2]);
    }
    if let ([Part::Find(find), ..], Some(one)) = (&plan[..], THE_ONE.captures(request))
        && !AND.is_match(request)
        && invents(find, request)
    {
        return vec![
            Part::Find(format!("Which {} is it that {}?", &one[2], &one[3])),
            Part::Do(format!("{} it", one[1].to_lowercase())),
        ];
    }
    if let (Some(Part::Find(find)), Some(asks)) = (plan.first_mut(), ASKS_FOR.captures(request))
        && WHEN_DOES.is_match(find)
        && !WHEN_DOES.is_match(request)
    {
        let owner = OWNER.captures(request).map(|owner| owner[1].to_owned());
        let is_name = asks[2].starts_with(char::is_uppercase);
        let is_big = |name: &String| name.starts_with(char::is_uppercase);
        let who = owner
            .filter(|name| !is_name && is_big(name))
            .unwrap_or_else(|| asks[2].into());
        let verb = asks[3].to_lowercase();
        let verb = verb.replace("asks", "ask");
        let verb = verb.trim_end_matches('s');
        *find = format!("Which {} does {who} {verb}{}?", &asks[1], &asks[4]);
    }
    // "Pia wants her car earlier, change the due date": whose due date?
    if let (Some(who), [.., Part::Do(what)]) = (WANTS.captures(request), &mut plan[..])
        && !what.contains(&who[1])
        && let Some(thing) = THE_THING.captures(what)
    {
        *what = format!("{} of {}{}", &thing[1], &who[1], &thing[2]);
    }
    // "Order 5 of the part": the model forgets the number, or repeats itself.
    if let (Some(one @ Part::Each { .. }), Some(some)) = (plan.first(), SOME_OF.captures(request))
        && !AND.is_match(request)
    {
        let verb = some[1].to_lowercase();
        let mut one = one.clone();
        if let Part::Each { only_one, .. } = &mut one {
            *only_one &= !EVERY_ONE.is_match(request);
        }
        return vec![one, Part::Do(format!("{verb} {} of it", &some[2]))];
    }
    plan.dedup();
    // "Every one" is not only the first.
    if let Some(Part::Each { things, only_one }) = plan.first_mut() {
        *only_one &= !EVERY_ONE.is_match(request);
        // "Give all visits of Lea to Tim": to whom they go is not what they are.
        if let Some(gives) = GIVES.captures(request)
            && let Some(are) = things.strip_suffix(&format!(" to {}", &gives[1]))
        {
            *things = are.to_owned();
        }
    }
    // "Start the rehearsal of the play at the time Ben asks for": the model forgets which rehearsal.
    if let ([Part::Find(_), Part::Do(what)], Some(said)) = (&mut plan[..], AT_THE_TIME.captures(request))
        && let Some(at) = AT_THAT_TIME.find(what).map(|at| at.start())
    {
        let (mine, theirs) = (words::telling(&said[1]), words::telling(&what[..at]));
        let verb = |text: &str| crate::models::planner::stems(text).into_iter().next();
        let same_verb = verb(&said[1]) == verb(what);
        if same_verb && theirs.len() < mine.len() {
            *what = format!("{}{}", first_small(&said[1]), &what[at..]);
        }
    }
    // "To what Ben needs now": what the list says is how it was.
    if let ([Part::Find(find), Part::Do(_)], true) = (&mut plan[..], TO_WHAT_THEY_NEED.is_match(request))
        && let Some(who) = WHO_NEEDS.captures(find).filter(|_| !find.contains(" wrote"))
    {
        *find = format!("{}, as {} wrote?", find.trim_end_matches('?'), &who[1]);
    }
    // "Write down Luna's new weight": in its place, and not anywhere.
    if let ([Part::Find(_), Part::Do(what)], Some(new)) = (&mut plan[..], WRITE_DOWN.captures(request)) {
        *what = format!("change {} {} to that", &new[1], &new[2]);
    }
    let has_each = plan.iter().any(|part| matches!(part, Part::Each { .. }));
    // The plan speaks of several, but goes to one.
    let several = |part: &Part| matches!(part, Part::Do(what) if SEVERAL.is_match(what));
    let looks_up = matches!(plan.first(), Some(Part::Find(_))) && plan.get(1).is_some_and(several);
    if let (true, false, false, Some(every)) =
        (looks_up, has_each, AND.is_match(request), EVERY.captures(request))
    {
        let things = every[3].to_owned();
        let what = first_small(&every[1]);
        return vec![
            Part::Each {
                things,
                only_one: false,
            },
            Part::Do(format!("{what} {} it", every[2].to_lowercase())),
        ];
    }
    if let (true, false, false, Some(all)) =
        (looks_up, has_each, AND.is_match(request), ALL.captures(request))
    {
        let things = all[2].to_owned();
        return vec![
            Part::Each {
                things,
                only_one: false,
            },
            Part::Do(format!("{} it", all[1].to_lowercase())),
        ];
    }
    plan
}

/// Sure enough that something is one of those you mean.
const SURE: f64 = 0.7;
/// How often it looks whether there are more, once all that it saw are gone.
const LAST_LOOKS: usize = 10;
/// The same if it is gone afterwards.
const VERY_SURE: f64 = 0.85;

struct Long<'a> {
    app: &'a mut dyn Desk,
    today: Day,
    /// The part of the app it is in.
    at: Option<String>,
    /// The last thing it opened to read it.
    opened: Option<String>,
    /// The page with the last answer.
    source: Option<String>,
    /// The page of this is about the one you named, though it may not say so.
    theirs: Option<String>,
    /// What the last step was about.
    on: Option<String>,
    /// All that you said, and the steps that the plan made of it.
    request: String,
    plan: String,
    /// The lines and buttons that led to where this step is now.
    trail: String,
    /// The words of the lines that it saw in lists.
    lines: Vec<Vec<String>>,
    /// What a field had before this step changed it.
    replaced: Option<String>,
    /// It pressed the button for a new one.
    makes_one: bool,
    /// You were asked about this step.
    is_sure: bool,
    /// So many people have to fit in.
    room: Option<f64>,
    /// All that the line says that is meant. Another one can have the same name.
    line: Option<String>,
}

macro_rules! pattern {
    ($name:ident, $text:expr) => {
        static $name: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(&format!("(?i){}", $text)).expect("a pattern that is written here"));
    };
}
pattern!(ALL, r"^(\w+) all (?:the |my )?([^,]+)$");
pattern!(
    ASKS_FOR,
    r"\bthe (\w+) (?:that )?(\w+) (asks for|wants|needs|suggests|proposes)((?: in (?:his|her|their|the) \w+)?)"
);
pattern!(WHEN_DOES, r"^(when|where|how) ");
pattern!(OWNER, r"\b(\p{Lu}\w+)['’]s\b");
pattern!(
    SAYS_WHICH,
    r"^((?:please )?(?:add|put|write|leave|make) an? (?:remark|note|comment) .+?) (?:that says|saying) (which \w+|who|when|where) (.+)$"
);
pattern!(
    BEST_AT_THE_END,
    r"^(?:which|what) ([^,?]+?) is (?:the )?(cheapest|most expensive|best rated|worst rated|largest|smallest|newest|oldest)\??$"
);
pattern!(
    FOR_ALL,
    r"^(?:please )?(\w+(?: off| on| up| out| down| back)?) all (?:of )?(?:the |my )?([^,:]+)$"
);
pattern!(BECOMES, r"(^| )(to|as|into) ");
pattern!(
    ONLY_LOOKS,
    r"^(?:please )?(show|list|see|view|find|look|read|open|count)\b"
);
pattern!(SEVERAL, r"\b(each|every|all|them|those|these)\b");
pattern!(
    WANTS,
    r"^((?-i:[A-Z])\w+) (?:wants|needs|would like|asks) [^,]+, "
);
pattern!(THE_THING, r"^(\w+ the \w+(?: \w+)?)( to .+)$");
pattern!(WHO_OR_WHICH, r"^(who|which|what \w+s) ");
pattern!(
    THEIR_THING,
    r"^((?-i:[A-Z])[\w-]*(?: (?-i:[A-Z])[\w-]*)*)['’]s \w+$"
);
pattern!(DOES_IT, r"^(\w+(?: off)?) (?:it|that)$");
pattern!(
    WHICH_ARE,
    r"^(?:which|what (?:are the (?:names|titles) of (?:all )?(?:the )?)?) ?(.+?s) (?:that |who |which )?(are|have|need|owe|want|cost|belong|still) (.+)$"
);

/// Does this ask for all that are like that, and not for one?
pub fn asks_for_all(question: &str) -> bool {
    WHICH_ARE.is_match(question.trim_end_matches('?'))
}
pattern!(THE_ONE, r"^(\w+) the (\w+) (?:that|which|who) (.+)$");
pattern!(
    OF_THE_ONE,
    r"^(?:what is|what's|tell me|find|give me) ((?:the )?[\w -]+?) of the (\w+) (?:who|that|which) ([^,]+?)\??$"
);
pattern!(
    THE_BEST,
    r"^(?:(?:what|which) is )?(?:the )?(cheapest|most expensive|best rated|worst rated|largest|smallest|newest|oldest) ([^,?]+)\??$"
);
pattern!(
    TO_THE_ONE,
    r"^(\w+ [^,]+?) to (?:the (?:one|person)|whoever|someone) (?:who|that)\b"
);
pattern!(
    NOTES_IT,
    r"^(?:add|put|write|make) (?:an?|the) (?:remark|note|comment)(?: on it| to it)? that "
);
pattern!(EVERY_ONE, r"\b(every|all|each)\b");
pattern!(
    GIVES,
    r"^(?:give|move|assign|hand|send|pass) (?:all|every|each) .+ to (.+)$"
);
pattern!(
    WRITE_DOWN,
    r"^(?:write down|note down|note|enter|record|update) ((?-i:[A-Z])[\w-]*['’]s) (?:new )?([\w ]+?),"
);
pattern!(THEIR, r"\b(their|his|her)\b");
pattern!(IS_A_NAME, r"^(?-i:\p{Lu})[\w'’-]+(?: (?-i:\p{Lu})[\w'’-]+){0,2}$");
pattern!(WHO, r"^(who|which|whose)\b");
pattern!(A_NOTE, r"^(\w+) an? ");
pattern!(WROTE_ME, r"\b((?-i:[A-Z])\w+) (?:wrote|told) (?:me|us)\b");
pattern!(
    DOES_THEIRS,
    r"^(\w+) ((?-i:[A-Z])[\w-]*(?: (?-i:[A-Z])[\w-]*)*['’]s?(?: \w+){1,2}?) (?:to|on|for)\b"
);
pattern!(TO_THEM, r"\b(it|them|him|her|everyone|everybody)\b");
pattern!(
    ASKS,
    r"^(who|whom|whose|which|what|when|where|why|how|is|are|do|does|did|has|have|can|will)\b"
);
pattern!(
    LOOKS_UP,
    r"\b(that|which|who|asks?|asked|wants?|needs?|wrote|says?|best|worst|most|least|\w{3,}est|e?mails?|messages?|letters?|notes?)\b"
);
pattern!(
    AT_THE_TIME,
    r"^(.+?) (?:at|to|on|for) the (?:time|day|date|hour)\b"
);
pattern!(AT_THAT_TIME, r" (at|to|on|for) that (time|day|date|hour)\b");
pattern!(
    TO_WHAT_THEY_NEED,
    r" to (what|how many|how much) .*\b(needs?|wants?)\b"
);
pattern!(WHO_NEEDS, r"\b((?-i:[A-Z])\w+) (?:needs?|wants?)\b");
pattern!(
    POINTS_AT,
    r"\b(it|its|them|they|their|theirs|him|his|he|she|her|hers|that|this|these|those|there|then)\b"
);
pattern!(
    WHEN_IS,
    r"^(?:when|where) (?:is|are) (.+?)(?: (?:currently|now|at the moment))?\??$"
);
pattern!(
    OF_A_TIME,
    r"\b(times?|days?|dates?|hours?|when|where|while|before|after|same|place|then|there)\b"
);
pattern!(
    EVERYONE_WHO,
    r"\b(everyone|everybody|all people|all those) (who|that)\b"
);
pattern!(STANDS_FOR, r"^(it|them|him)$");
pattern!(ABOUT_ALL, r"\b(they|them|their|each|those|these)\b");
pattern!(EVERY, r"^(.+?) (for|to|on|in|from) (?:every|each) ([^,]+)$");
pattern!(SOME_OF, r"^(\w+) (\d+) of ");
pattern!(AND, r"\b(and|then)\b");
pattern!(
    DETAIL,
    r", (?:(?:her|his|its|their|the) \w+(?: \w+)? (?:is|are)|(?:it|he|she|they) (?:is|are|has|have|costs?)) "
);
pattern!(SHOW_ME, r"^(tell|show) me ");
pattern!(
    LEADS_ON,
    r"\b(asks?|asking|wants?|needs?|looking) (for|about|to know)\b"
);
pattern!(SAYS_NOT, r"\b(except|leave|not)\b");
pattern!(THEIRS, r"\b(its|it|their|they|his|he|her|she)\b");
pattern!(IT, r"\b(it|them)\b");
pattern!(POINTS_BACK, r"\b(it|its|them|that|the new \w+)\b");
// Not "remove the star from it": that one stays in the list.
pattern!(
    ENDS_IT,
    r"^(please )?(delete|remove|erase|trash|cancel|call off|archive) (it|them|this)\b"
);
pattern!(NEW_NAME, r"\brename\b.* to (.+)$");
pattern!(FIGURE, r"\d[\d.:]*");

impl<'a> Long<'a> {
    fn new(app: &'a mut dyn Desk, today: Day) -> Self {
        Self {
            app,
            today,
            at: None,
            opened: None,
            source: None,
            theirs: None,
            on: None,
            request: String::new(),
            plan: String::new(),
            trail: String::new(),
            lines: vec![],
            replaced: None,
            makes_one: false,
            is_sure: false,
            room: None,
            line: None,
        }
    }
}

impl Long<'_> {
    fn run(&mut self, plan: &[Part]) -> Result<Outcome, Outcome> {
        let (mut facts, mut answers, mut done) = (vec![], vec![], vec![]);
        // What did not work, though the rest did.
        let mut missed: Vec<String> = vec![];
        let (mut it, mut last): (Option<String>, Option<String>) = (None, None);
        let lost = |what: &str| Outcome::Stuck(format!("I could not find: {what}"));
        // The best one with its price.
        let mut best_is: Option<String> = None;
        let mut plan = plan.to_vec();
        let mut i = 0;
        loop {
            if let Some(Part::Do(step)) = plan.get(i)
                && let Some((verb, things)) = all_of(step)
                && !self.has_button_for_all(&verb, &things)?
            {
                let all = Part::Each {
                    things,
                    only_one: false,
                };
                plan.splice(i..=i, [all, Part::Do(format!("{verb} it")), Part::End]);
            }
            let Some(part) = plan.get(i) else { break };
            i += 1;
            match part {
                Part::End => {}
                Part::Pick(best, things) => {
                    let (one, with_worth) = self.pick(*best, things)?.ok_or_else(|| lost(things))?;
                    facts.push(format!("with it: {one}"));
                    let has_step = plan.iter().any(|part| matches!(part, Part::Do(_)));
                    if !has_step && matches!(plan.get(i), Some(Part::Find(_))) {
                        // "What is the cheapest, and how many are left?" asks for both.
                        answers.push(with_worth.clone());
                    }
                    it = Some(one);
                    best_is = Some(with_worth);
                }
                Part::Find(_) | Part::Do(_)
                    if matches!(part, Part::Find(_)) || SHOW_ME.is_match(part.text()) =>
                {
                    let question = part.text();
                    // "Their" is of the one that was just found.
                    let named = match (i.checked_sub(2).and_then(|i| plan.get(i)), answers.last()) {
                        (Some(Part::Find(who)), Some(name)) if WHO.is_match(who) => {
                            Some(name.trim_end_matches('.').to_owned())
                                .filter(|name| IS_A_NAME.is_match(name))
                        }
                        _ => None,
                    };
                    let full = match named.filter(|_| THEIR.is_match(question)) {
                        Some(name) => THEIR
                            .replace(question, regex::NoExpand(&format!("{name}'s")))
                            .into_owned(),
                        None => self.again(question, &facts, None)?,
                    };
                    // "What is their number?" is most likely on the page with the last answer.
                    let same_page = self.source.clone().filter(|_| THEIRS.is_match(question));
                    let answer = match same_page {
                        Some(page) if !answers.is_empty() => self.read_in(question, page)?,
                        _ => None,
                    };
                    let by_day = match answer {
                        None if WHO_OR_WHICH.is_match(&full) => self.by_days(&full)?,
                        _ => None,
                    };
                    if by_day.as_ref().is_some_and(Vec::is_empty) {
                        return Err(lost(question));
                    }
                    let names =
                        by_day.map(|all| all.into_iter().map(|one| one.name).collect::<Vec<_>>().join(", "));
                    let who = match (&answer, &names) {
                        (None, None) => self.who_did(&full)?,
                        _ => None,
                    };
                    let answer = match answer.or(names).or(who) {
                        Some(answer) => answer,
                        None => self.find(&full, false)?.ok_or_else(|| lost(question))?,
                    };
                    let leads_on = LEADS_ON.is_match(question)
                        && !answer.contains(|c: char| c.is_ascii_digit())
                        && !matches!(plan.get(i), Some(Part::Find(_)));
                    let mut fact = format!("{question} {answer}");
                    if leads_on {
                        let short = answer.trim_end_matches(['?', '.']);
                        if let Some(more) = self.find(&format!("What is {short}?"), true)? {
                            fact = format!("{question} {short}: {more}");
                        }
                    }
                    facts.push(fact);
                    answers.push(answer);
                }
                Part::Each { things, only_one } => {
                    let steps = plan[i..].iter().map_while(|part| match part {
                        Part::Do(what) => Some(what.as_str()),
                        _ => None,
                    });
                    let steps: Vec<&str> = steps.collect();
                    i += steps.len();
                    let sight = self.app.see()?;
                    let goes_to = steps
                        .iter()
                        .find_map(|step| sight.section(step))
                        .map(|to| to.name.clone());
                    let sure = if steps.iter().any(|step| GOES_AWAY.is_match(step)) {
                        VERY_SURE
                    } else {
                        SURE
                    };
                    self.room = only_one.then(|| words::room_for(things)).flatten();
                    let all = self.each(things, sure, goes_to.as_deref(), *only_one);
                    self.room = None;
                    let mut all = all?;
                    if *only_one {
                        all.truncate(1);
                    }
                    if all.is_empty() {
                        return Err(Outcome::Stuck(format!("I found no {things}.")));
                    }
                    if steps
                        .iter()
                        .any(|step| words::whom(step).is_some_and(|whom| TO_THEM.is_match(&whom)))
                    {
                        all = self.people_of(all)?;
                    }
                    let names: Vec<String> = all.iter().map(|one| one.name.clone()).collect();
                    if let (true, Some(Part::Find(more))) = (steps.is_empty(), plan.get(i))
                        && ABOUT_ALL.is_match(more)
                        && !only_one
                        && let Some(told) = self.tell_of_each(&all, more)?
                    {
                        i += 1;
                        answers.push(told);
                        continue;
                    }
                    if steps.is_empty() {
                        answers.push(names.join(", "));
                        continue;
                    }
                    let ends = !only_one && matches!(&steps[..], [step] if ENDS_IT.is_match(step));
                    let mut looks = LAST_LOOKS;
                    loop {
                        let list = if ends { Some(self.list()?) } else { None };
                        let names: Vec<String> = all.iter().map(|one| one.name.clone()).collect();
                        self.app.for_each(&names);
                        for (n, one) in all.iter().enumerate() {
                            self.app.about(Some(n));
                            for step in &steps {
                                let mut facts = facts.clone();
                                facts.push(format!("with it: {}", one.name));
                                let what = match with_its_name(step, &one.name) {
                                    Some(what) if facts.len() == 1 => what,
                                    Some(what) => {
                                        let said = self.again(&what, &facts, None)?;
                                        let has_name = plain(&said).contains(&plain(&one.name));
                                        if has_name { said } else { what }
                                    }
                                    None => self.again(step, &facts, None)?,
                                };
                                self.line = Some(one.text.clone());
                                let list = if self.act_on(&what, Some(&one.name))? {
                                    &mut done
                                } else {
                                    &mut missed
                                };
                                list.push(what);
                            }
                        }
                        self.app.about(None);
                        let Some(list) = list.filter(|_| missed.is_empty()) else {
                            break;
                        };
                        // "All" is only done if none is left.
                        let left = self.still_in(&list, &all)?;
                        if !left.is_empty() {
                            let done = done.join(", then ");
                            return Err(Outcome::Stuck(format!(
                                "I did this: {done}. But this is still there: {}.",
                                left.join(", ")
                            )));
                        }
                        all = self.new_in(&list, things, sure)?;
                        if all.is_empty() {
                            break;
                        }
                        looks -= 1;
                        if looks == 0 {
                            let done = done.join(", then ");
                            return Err(Outcome::Stuck(format!("I did this: {done}. There are more.")));
                        }
                    }
                }
                Part::Find(_) | Part::Do(_) => {
                    let step = part.text();
                    // "Add a remark that it is a present": to what the last step was about.
                    if let (true, Some(on), Some(_)) = (NOTES_IT.is_match(step), self.on.clone(), &last) {
                        // It is not a new thing of its own.
                        let on_it = A_NOTE.replace(step, "$1 the ");
                        if !self.act(&on_it, Some(&on))? {
                            return Err(stuck(&[step.to_owned()], &done));
                        }
                        done.push(step.to_owned());
                        continue;
                    }
                    let filled = answers.last().and_then(|answer: &String| with_that(step, answer));
                    let again = match filled {
                        Some(filled) => filled,
                        None => self.again(step, &facts, last.as_deref())?,
                    };
                    let mut what = reckon(&clock(&again), self.today);
                    if IT.is_match(step)
                        && IT.is_match(&what)
                        && let Some(one) = it.as_ref().or(self.opened.as_ref())
                    {
                        what = IT.replace(&what, regex::NoExpand(one)).into_owned();
                    }
                    let same = it.clone().filter(|one| plain(&what).contains(&plain(one)));
                    let worked = self.act(&what, same.as_deref())?;
                    last = Some(what.clone());
                    if let Some(name) = NEW_NAME.captures(&what) {
                        it = Some(name[1].to_owned());
                        last = Some(format!("{} has its new name", &name[1]));
                    }
                    if !worked {
                        return Err(stuck(&[what], &done));
                    }
                    done.push(what);
                }
            }
        }
        if !missed.is_empty() {
            return Err(stuck(&missed, &done));
        }
        // "What is the cheapest boat?" has nothing after it.
        if let (true, true, Some(one)) = (done.is_empty(), answers.is_empty(), best_is) {
            answers.push(one);
        }
        let done = done.join(", then ");
        let ends_with_question = plan.iter().rev().find(|part| **part != Part::End);
        let ends_with_question = matches!(ends_with_question, Some(Part::Find(_)));
        Ok(
            match (done.is_empty(), answers.is_empty() || !ends_with_question) {
                // What it looked up on the way was only for that.
                (false, true) => Outcome::Done(done),
                (false, false) => {
                    let last = answers.last().cloned().unwrap_or_default();
                    Outcome::Answer(format!("I did this: {done}. {}", words::for_people(&last)))
                }
                (true, _) => Outcome::Answer(words::for_people(&answers.join(" "))),
            },
        )
    }

    /// "Which flats are empty, and what do they cost?": the answer for each. `None` if a line does not say it.
    fn tell_of_each(&mut self, all: &[finding::Found], question: &str) -> Result<Option<String>, Outcome> {
        let mut told = vec![];
        for one in all {
            let Some(answer) = self.read_in(question, one.text.clone())? else {
                return Ok(None);
            };
            told.push(format!("{}: {answer}", one.name));
        }
        Ok(Some(told.join(", ")))
    }

    /// Is there one button that does this for all of them, and for no others?
    fn has_button_for_all(&mut self, verb: &str, things: &str) -> Result<bool, Outcome> {
        use crate::models::planner::stems;
        self.go_to(things)?;
        let sight = self.app.see()?;
        let verb = stems(verb);
        let part = sight.section(things).map(|part| stems(&part.name));
        let mut which = words::telling(things);
        which.retain(|word| !part.as_ref().is_some_and(|part| part.contains(word)));
        let is_it = |thing: &Thing| {
            let says = stems(&thing.name);
            let is_for_all = says
                .iter()
                .any(|word| ["all", "everything"].contains(&word.as_str()));
            thing.kind == "button"
                && is_for_all
                && says.first() == verb.first()
                && which.iter().all(|word| says.contains(word))
        };
        Ok(sight.things.iter().any(is_it))
    }

    /// Says a step again with everything in it that was found out.
    fn again(&mut self, what: &str, facts: &[String], last: Option<&str>) -> Result<String, Outcome> {
        let mut facts = facts.to_vec();
        if let (true, Some(last)) = (facts.is_empty() && POINTS_BACK.is_match(what), last) {
            facts.push(format!("before this: {last}"));
        }
        if facts.is_empty() {
            return Ok(what.into());
        }
        say_again(self.app, what, &facts)
    }
}

/// "Tell them that ..." with the name for "them", if it is clear which word stands for it.
fn with_its_name(step: &str, name: &str) -> Option<String> {
    let is_letter = words::whom(step).is_some_and(|whom| TO_THEM.is_match(&whom));
    let is_only = POINTS_AT.find_iter(step).count() == 1;
    let word = POINTS_AT
        .find(step)
        .filter(|word| STANDS_FOR.is_match(word.as_str()))?;
    (is_only || is_letter).then(|| format!("{}{name}{}", &step[..word.start()], &step[word.end()..]))
}

/// Says a step again with these facts in it.
pub fn say_again(
    helper: &mut (impl Helper + ?Sized),
    what: &str,
    facts: &[String],
) -> Result<String, Outcome> {
    let prompt = format!(
        "Facts:\n{}\nSay it again with the facts: {what}",
        facts.join("\n")
    );
    let said = helper.say(Lesson::Again, &prompt, "root ::= [^\\n]{3,300}")?;
    // The numbers are yours.
    let keeps = FIGURE
        .find_iter(what)
        .all(|number| said.contains(number.as_str()));
    let keeps = keeps && is_your_verb(&said, what);
    Ok(if keeps { said } else { what.into() })
}

fn stuck(missed: &[String], done: &[String]) -> Outcome {
    let mut why = format!("I did not find out how to: {}.", missed.join(", or: "));
    if !done.is_empty() {
        why += &format!(" The rest is done: {}.", done.join(", then "));
    }
    Outcome::Stuck(why)
}
