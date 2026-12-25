//! Splits a request into steps. Simple requests need no model. For the others the model proposes
//! steps, and they only count if they say what the person said: nothing added, nothing left out.

use super::picker::Ask;
use super::{asked, leaving, messages, scrolling, sites, spots, system};
use crate::action::Leaving;
use crate::view::harmless;
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// Something on the screen, in the person's own words.
    Do(String),
    /// Open this app, or switch to it.
    App(String),
    /// Quit this app or put it away, and what you said.
    Leave { app: String, how: Leaving, said: String },
    /// Open this website.
    Site(String),
    /// Be on this website or in this app, for what comes next.
    Go(String),
    /// Go to a place like your messages: what `spots` calls it, the app with that name, the website or app it should
    /// be in, and what you said without that.
    Spot {
        name: &'static str,
        app: Option<String>,
        place: Option<String>,
        said: String,
    },
    /// Write to someone, in the person's own words.
    Message(String),
    /// One of `KEYS`.
    Press(String),
    /// Return after a search. Only makes sense if the step before typed something.
    Submit,
    /// Scroll, in the person's own words. `scrolling` knows what they mean.
    Scroll(String),
}

pub const KEYS: [&str; 9] = [
    "return", "escape", "tab", "space", "delete", "up", "down", "left", "right",
];

const RULES: &str = "You split what someone wants on their Mac into steps, one on each line, in order. \
Each line is one of:
do: one click, or one text to type, on the screen. Say what, in the person's own words.
app: open or switch to this app.
press: a key.
scroll: up or down.
Text that is written, searched or named stays whole, even with \"and\" in it. After searching, press return.";

const EXAMPLES: [(&str, &str); 11] = [
    ("Click Subscribe", "do Click Subscribe"),
    (
        "Open Photos and delete the first picture",
        "app Photos\ndo Delete the first picture",
    ),
    (
        "Look for salt and vinegar chips",
        "do Type salt and vinegar chips into the search field\npress return",
    ),
    (
        "Turn on dark mode, then make the text bigger",
        "do Turn on dark mode\ndo Make the text bigger",
    ),
    (
        "Write thanks and see you soon in the message, and send it",
        "do Write thanks and see you soon in the message\ndo Send it",
    ),
    (
        "Scroll down and open the second one",
        "scroll down\ndo Open the second one",
    ),
    ("Open the Reports folder", "do Open the Reports folder"),
    (
        "Open Notes, make a new note and write Call Sam",
        "app Notes\ndo Make a new note\ndo Write Call Sam in the note",
    ),
    (
        "Name it Paris, London and Rome",
        "do Name it Paris, London and Rome",
    ),
    ("start Chess", "app Chess"),
    (
        "Set the name to Sam and the city to Oslo, and hit enter",
        "do Set the name to Sam\ndo Set the city to Oslo\npress return",
    ),
];

const GRAMMAR: &str = r#"root ::= line{1,8}
line ::= ("do " [^\n]{1,200} | "app " [^\n]{1,40} | "press " key | "scroll " ("up" | "down")) "\n"
key ::= "return" | "escape" | "tab" | "space" | "delete" | "up" | "down" | "left" | "right""#;

/// The same for every request, so the model has it in memory after the first one.
pub(super) static LESSON: LazyLock<String> = LazyLock::new(|| {
    let turn = |(request, steps): (&str, &str)| format!("{}{steps}\n<|im_end|>\n", asked(request));
    system(RULES) + &EXAMPLES.map(turn).concat()
});

/// Splits it. `is_app` knows the apps on this computer.
pub fn split<A: Ask>(
    request: &str,
    is_app: &dyn Fn(&str) -> bool,
    ask: &mut A,
) -> Result<Vec<Step>, A::Error> {
    all_steps(request, is_app, ask).map(together)
}

fn all_steps<A: Ask>(
    request: &str,
    is_app: &dyn Fn(&str) -> bool,
    ask: &mut A,
) -> Result<Vec<Step>, A::Error> {
    let request = request.trim();
    if request.is_empty() {
        return Ok(vec![]);
    }
    if let Some(first) = messages::before_sending(request) {
        // What is in quotes is one text, whatever it says.
        let outside = first.split('"').step_by(2).collect::<Vec<_>>().join(" ");
        let mut steps = if has_parts(&outside) {
            all_steps(first, is_app, ask)?
        } else {
            simple(first, is_app)
        };
        // A message to someone is sent anyway.
        if !matches!(steps.last(), Some(Step::Message(_))) {
            steps.push(Step::Message("send it".into()));
        }
        return Ok(steps);
    }
    if messages::parse(request).is_none()
        && let Some((first, message)) = messages::after(request)
    {
        let mut steps = all_steps(first, is_app, ask)?;
        let mut message = message.to_owned();
        // What "open Instagram" shows is not where its messages are, so it goes there right away.
        if let Some(
            Step::App(place)
            | Step::Site(place)
            | Step::Spot {
                name: "messages",
                place: Some(place),
                ..
            },
        ) = steps.last()
            && let Some(there) = messages::on(&message, place)
        {
            message = there;
            steps.pop();
        }
        steps.push(Step::Message(message));
        return Ok(steps);
    }
    if let Some((first, rest)) = scrolls_first(request) {
        let mut steps = simple(first, is_app);
        steps.extend(all_steps(rest, is_app, ask)?);
        return Ok(steps);
    }
    let whole = simple(request, is_app);
    let is_one = |step: &Step| matches!(step, Step::Leave { .. });
    if matches!(whole[..], [Step::Message(_)] | [Step::Scroll(_)])
        || whole.iter().all(is_one)
        || !has_parts(request)
    {
        return Ok(whole);
    }
    if let Some(steps) = by_verbs(request, is_app) {
        return Ok(steps);
    }
    let (answer, _) = ask.answer(&format!("{}{}", *LESSON, asked(&harmless(request))), GRAMMAR)?;
    Ok(believe(request, &answer, is_app).unwrap_or(whole))
}

/// Verbs that begin a step of their own.
const VERBS: &[&str] = &[
    "check", "choose", "click", "close", "go", "hide", "hit", "launch", "minimise", "minimize", "open",
    "pause", "play", "press", "quit", "scroll", "select", "show", "start", "switch", "tick", "turn",
    "uncheck", "untick", "visit",
];
/// After these comes text, and only a model can tell where that ends.
const TEXT_VERBS: &[&str] = &["enter", "look", "name", "search", "type", "write"];

/// Did you say yourself that something should be written?
pub fn asks_for_text(request: &str) -> bool {
    let is_verb = |word: &str| TEXT_VERBS.contains(&word.to_lowercase().as_str());
    request.contains('"') || request.split(|c: char| !c.is_alphanumeric()).any(is_verb)
}

/// Splits "Click X, tick Y and type Z" where every part clearly starts with something to do.
fn by_verbs(request: &str, is_app: &dyn Fn(&str) -> bool) -> Option<Vec<Step>> {
    if request.contains('"') {
        return None;
    }
    let mut parts: Vec<Vec<&str>> = vec![vec![]];
    for word in request.trim_end_matches('.').split_whitespace() {
        let ends = word.ends_with([',', ';']);
        let word = word.trim_end_matches([',', ';']);
        let joins = ["and", "then"].contains(&word.to_lowercase().as_str());
        if !joins {
            parts.last_mut()?.push(word);
        }
        if (joins || ends) && parts.last().is_some_and(|part| !part.is_empty()) {
            parts.push(vec![]);
        }
    }
    let last = parts.len() - 1;
    let clear = parts.iter().enumerate().all(|(i, part)| {
        let verb = part.first().map(|word| word.to_lowercase()).unwrap_or_default();
        let known = VERBS.contains(&verb.as_str()) || i == last && TEXT_VERBS.contains(&verb.as_str());
        // One word alone may belong to a name, like in "Save and Close".
        (known || scrolling::parse(&part.join(" ")).is_some()) && part.len() > 1
    });
    clear.then(|| {
        parts
            .iter()
            .flat_map(|part| simple(&part.join(" "), is_app))
            .collect()
    })
}

/// "Scroll until you see the lamps and add the red one": the scrolling, and what comes after it.
fn scrolls_first(request: &str) -> Option<(&str, &str)> {
    // Many more than those that can begin a step anywhere.
    const MORE: &[&str] = &[
        "add",
        "buy",
        "copy",
        "delete",
        "do",
        "follow",
        "get",
        "give",
        "like",
        "make",
        "move",
        "pick",
        "put",
        "read",
        "remove",
        "reply",
        "save",
        "send",
        "set",
        "share",
        "stop",
        "subscribe",
        "take",
        "tap",
        "tell",
        "then",
        "watch",
    ];
    let joins = |c: char| [',', ';', '.', ' '].contains(&c);
    for (at, _) in request.match_indices([' ', ',', ';', '.']) {
        let (first, mut rest) = (&request[..at], request[at..].trim_start_matches(joins));
        let is_after = request[at..].starts_with([',', ';', '.']);
        let mut is_joined = is_after;
        while let Some((word, after)) = rest.split_once(' ')
            && ["and", "then"].contains(&word.to_lowercase().as_str())
        {
            (rest, is_joined) = (after.trim_start(), true);
        }
        // What is in quotes is one text.
        if !is_joined || rest.is_empty() || first.matches('"').count() % 2 == 1 {
            continue;
        }
        let Some(order) = scrolling::parse(first) else {
            continue;
        };
        let verb = words(rest).into_iter().next().unwrap_or_default();
        let is_step = [VERBS, TEXT_VERBS, MORE]
            .iter()
            .any(|all| all.contains(&verb.as_str()))
            || scrolling::parse(rest).is_some();
        // "And conditions" may still belong to what you want to see.
        if is_step || order.until.is_none() && !is_after {
            return Some((first, rest));
        }
    }
    None
}

fn has_parts(request: &str) -> bool {
    request.contains([',', ';', '\n']) || words(request).iter().any(|w| w == "and" || w == "then")
}

/// Lower case, without the punctuation around them.
fn words(text: &str) -> Vec<String> {
    let clean = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    text.split_whitespace()
        .map(clean)
        .filter(|w| !w.is_empty())
        .collect()
}

/// An order to scroll, and first the website or the app if you said where.
fn scrolls(text: &str, is_app: &dyn Fn(&str) -> bool) -> Option<Vec<Step>> {
    let order = scrolling::parse(text);
    let is_all = order
        .as_ref()
        .is_some_and(|order| order.until.is_none() && order.near.is_none());
    let said: Vec<&str> = text.split_whitespace().collect();
    let joins = |word: &&str| ["at", "in", "on"].contains(&word.to_lowercase().as_str());
    if let Some(at) = said.iter().rposition(joins).filter(|_| !is_all) {
        let (first, name) = (said[..at].join(" "), said[at + 1..].join(" "));
        let name = name.trim_end_matches(['.', '!']);
        if (sites::address(name).is_some() || is_app(name)) && scrolling::parse(&first).is_some() {
            return Some(vec![Step::Go(name.into()), Step::Scroll(first)]);
        }
    }
    if order.is_some() {
        return Some(vec![Step::Scroll(text.trim().into())]);
    }
    // Whatever else it says, it wants to scroll. "Scroll" alone may be the beginning of a name.
    let is_scroll = said
        .first()
        .is_some_and(|word| word.to_lowercase().starts_with("scroll"));
    let first = (2..said.len())
        .rev()
        .find(|n| scrolling::parse(&said[..*n].join(" ")).is_some())?;
    // With one of these comes another thing to do.
    let joins = |word: &&str| ["and", "then", "&"].contains(&word.to_lowercase().as_str());
    let has_more = said[first..].iter().any(joins) || said[first - 1].ends_with([',', '.', ';']);
    (is_scroll && !has_more).then(|| vec![Step::Scroll(said[..first].join(" "))])
}

/// A request with only one step, and Return if it is a search.
pub fn simple(text: &str, is_app: &dyn Fn(&str) -> bool) -> Vec<Step> {
    if let Some(steps) = scrolls(text, is_app) {
        return steps;
    }
    if messages::is_to_send(text) || messages::parse(text).is_some() {
        return vec![Step::Message(text.to_owned())];
    }
    let is_known = |name: &str| is_app(name) || sites::address(name).is_some();
    if let Some(all) = leaving::parse(text, &is_known) {
        let step = |one: leaving::Leave| Step::Leave {
            app: one.app,
            how: one.how,
            said: text.trim().to_owned(),
        };
        return all.into_iter().map(step).collect();
    }
    if let Some(step) = spot_in(text, is_app) {
        return vec![step];
    }
    let said = words(text);
    let said: Vec<&str> = said.iter().map(String::as_str).collect();
    let step = match said.as_slice() {
        ["press" | "hit", key] | ["press" | "hit", "the", key, "key"] => key_named(key).map(Step::Press),
        ["open" | "launch" | "start" | "visit", name @ ..]
        | ["switch" | "go", "to", name @ ..]
        | ["take" | "bring", "me", "to", name @ ..] => app_named(name, is_app)
            .map(Step::App)
            .or_else(|| site_named(name))
            .or_else(|| {
                let meant = sites::meant(&name.join(" "))?;
                app_named(&[meant], is_app)
                    .map(Step::App)
                    .or_else(|| site_named(&[meant]))
            }),
        _ => None,
    };
    if let Some(step) = step {
        return vec![step];
    }
    if let Some((place, rest)) = elsewhere(text) {
        let mut steps = vec![Step::Go(place)];
        steps.extend(simple(&rest, is_app));
        return steps;
    }
    match searched(text) {
        Some(what) => vec![
            Step::Do(format!("Type {what} into the search field")),
            Step::Submit,
        ],
        None => vec![Step::Do(text.to_owned())],
    }
}

/// "Search for lamps on Amazon": where, and what to do there.
pub fn elsewhere(text: &str) -> Option<(String, String)> {
    const GOING: &[&str] = &[
        "check",
        "click",
        "find",
        "follow",
        "go",
        "like",
        "look",
        "open",
        "play",
        "press",
        "search",
        "see",
        "show",
        "subscribe",
        "tap",
        "view",
        "visit",
        "watch",
    ];
    if text.contains(['"', '“']) {
        return None;
    }
    let said: Vec<&str> = text
        .trim()
        .trim_end_matches(['.', '!'])
        .split_whitespace()
        .collect();
    let is_one = |word: &str, of: &[&str]| of.contains(&word.to_lowercase().as_str());
    let first = said.first().filter(|first| is_one(first, GOING))?;
    if is_one(first, &["search"])
        && let Some(at) = said.iter().position(|word| is_one(word, &["for"]))
        && let Some(name) = said.get(1..at).map(|name| name.join(" "))
        && sites::address(&name).is_some()
    {
        return Some((name, format!("search {}", said[at..].join(" "))));
    }
    let at = said
        .iter()
        .rposition(|word| is_one(word, &["at", "from", "in", "on"]))?;
    let name = said[at + 1..].join(" ");
    (at > 1 && sites::address(&name).is_some()).then(|| (name, looking(&said[..at])))
}

/// On a website, "find a red lamp" is a search.
fn looking(said: &[&str]) -> String {
    let lower: Vec<String> = said.iter().map(|word| word.to_lowercase()).collect();
    let lower: Vec<&str> = lower.iter().map(String::as_str).collect();
    let verb = match lower[..] {
        ["search" | "look", "for", ..] => 0,
        ["look", "up", ..] => 2,
        ["search" | "find", ..] => 1,
        _ => 0,
    };
    let small = lower[verb..]
        .first()
        .is_some_and(|word| ["a", "an", "some"].contains(word));
    let what = said[verb + usize::from(small)..].join(" ");
    let is_there =
        ["my", "that", "the", "this"].contains(&lower[verb..].first().copied().unwrap_or_default());
    if verb == 0 || is_there || is_thing_to_click(&what) {
        return said.join(" ");
    }
    format!("search for {what}")
}

/// "Go to my messages on Instagram", if that is a place many websites and apps have.
fn spot_in(text: &str, is_app: &dyn Fn(&str) -> bool) -> Option<Step> {
    if text.contains('"') {
        return None;
    }
    let said = words(text);
    let said: Vec<&str> = said
        .iter()
        .map(String::as_str)
        .filter(|word| *word != "please")
        .collect();
    let (mut what, is_clear) = match said.as_slice() {
        ["go", "home"] => (&said[1..], true),
        ["go", "back", "home"] => (&said[2..], true),
        ["show", "me", what @ ..]
        | ["take" | "bring", "me", "to", what @ ..]
        | ["go", "back", "to", what @ ..]
        | ["go" | "get" | "jump", "to" | "into", what @ ..]
        | ["open" | "see" | "show" | "view" | "visit", what @ ..] => (what, true),
        // Checkboxes get checked as well.
        ["check", what @ ..] => (what, false),
        _ => return None,
    };
    let mut place = None;
    let joins = ["at", "from", "in", "inside", "of", "on"];
    if let Some(at) = what
        .iter()
        .rposition(|word| joins.contains(word))
        .filter(|at| *at > 0)
    {
        let name = what[at + 1..].join(" ");
        if sites::address(&name).is_some() || is_app(&name) {
            (place, what) = (Some(name), &what[..at]);
        }
    }
    let is_mine = what.first().is_some_and(|first| ["my", "our"].contains(first));
    if !is_clear && !is_mine && place.is_none() {
        return None;
    }
    if is_mine || what.first() == Some(&"the") {
        what = &what[1..];
    }
    // "Instagram messages"
    for n in (1..what.len().min(4)).filter(|_| place.is_none()) {
        let name = what[..n].join(" ");
        let name = name.trim_end_matches("'s").trim_end_matches("’s");
        if sites::address(name).is_some() && spots::named(&what[n..].join(" ")).is_some() {
            (place, what) = (Some(name.to_owned()), &what[n..]);
            break;
        }
    }
    // "Show the calendar" is about the page, and so is "go home".
    let may_be_app = is_mine || matches!(said[..], ["open" | "visit", ..] | [_, "to" | "into" | "me", ..]);
    let app = app_named(what, is_app).filter(|_| place.is_none() && may_be_app && what != ["home"]);
    if let [rest @ .., "page" | "screen" | "section"] = what {
        what = rest;
    }
    let name = spots::named(&what.join(" "))?;
    // Nobody has an app called "email".
    let is_mail = name == "mail" && place.is_none() && may_be_app && is_app(name);
    let app = app.or(is_mail.then(|| name.to_owned()));
    let said = match place {
        Some(_) => format!("open {}", what.join(" ")),
        None => text.trim().to_owned(),
    };
    Some(Step::Spot {
        name,
        app,
        place,
        said,
    })
}

/// After "open Instagram", its messages are meant, and it can go there right away. After "scroll until you see
/// the lamp", that is what "it" means.
fn together(steps: Vec<Step>) -> Vec<Step> {
    let mut all: Vec<Step> = vec![];
    for mut step in steps {
        if let Step::Do(what) = &mut step
            && let Some(Step::Scroll(said)) = all.last()
            && let Some(until) = scrolling::parse(said).and_then(|order| order.until)
        {
            // "Add it to the cart" and "click on it", but not "tell me what it costs".
            let words: Vec<&str> = what.trim_end_matches('.').split(' ').collect();
            let it = words.iter().position(|word| *word == "it");
            if let Some(at) = it.filter(|at| *at == 1 || *at == 2 && words.len() == 3) {
                *what = [&words[..at], &[until.as_str()], &words[at + 1..]]
                    .concat()
                    .join(" ");
            }
        }
        if let Step::Spot {
            app,
            place: place @ None,
            ..
        } = &mut step
            && let Some(Step::Site(there) | Step::App(there)) = all.last()
        {
            (*place, *app) = (Some(there.clone()), None);
            all.pop();
        }
        all.push(step);
    }
    all
}

/// What to search for, if that is what it says.
fn searched(text: &str) -> Option<&str> {
    let (verb, rest) = text.split_once(' ')?;
    let (link, what) = rest.trim_start().split_once(' ')?;
    let what = what.trim().trim_end_matches('.');

    let is_search =
        ["search", "look"].contains(&verb.to_lowercase().as_str()) && link.to_lowercase() == "for";
    (is_search && !is_thing_to_click(what)).then_some(what)
}

/// "Type lamps on Amazon into the search field" is how the model puts it.
fn typed_elsewhere(text: &str) -> Option<String> {
    let what = text
        .strip_prefix("Type ")?
        .strip_suffix(" into the search field")?;
    let search = format!("search for {what}");
    elsewhere(&search).is_some().then_some(search)
}

/// "Look for the settings button" is about something to click.
pub(super) fn is_thing_to_click(what: &str) -> bool {
    let clickable = [
        "button", "link", "menu", "icon", "tab", "file", "folder", "field", "box",
    ];
    let words = words(what);
    words.last().is_none_or(|last| clickable.contains(&last.as_str()))
}

fn key_named(word: &str) -> Option<String> {
    let word = match word {
        "enter" => "return",
        "esc" => "escape",
        "spacebar" => "space",
        "backspace" => "delete",
        other => other,
    };
    KEYS.contains(&word).then(|| word.to_owned())
}

fn app_named(said: &[&str], is_app: &dyn Fn(&str) -> bool) -> Option<String> {
    let said = said.strip_prefix(&["the"]).unwrap_or(said);
    let short = said.strip_suffix(&["app"]).unwrap_or(said);
    [said, short]
        .iter()
        .map(|name| name.join(" "))
        .find(|name| !name.is_empty() && is_app(name))
}

fn site_named(said: &[&str]) -> Option<Step> {
    let name = said.strip_prefix(&["the"]).unwrap_or(said).join(" ");
    sites::address(&name).map(|_| Step::Site(name))
}

/// The steps, if they say the same as the request.
fn believe(request: &str, answer: &str, is_app: &dyn Fn(&str) -> bool) -> Option<Vec<Step>> {
    let mut steps: Vec<Step> = vec![];
    let asked_for = words(request);
    // It only knows up and down, and you may have said more.
    let mut orders = parts_of(request).into_iter();
    let mut orders = orders.by_ref().filter(|part| scrolling::parse(part).is_some());
    for line in answer.lines().filter(|line| !line.trim().is_empty()) {
        let (kind, what) = line.trim().split_once(' ')?;
        let new = match kind {
            "app" if is_app(what) => {
                let spot = spot_in(&format!("open {what}"), is_app);
                vec![spot.unwrap_or_else(|| Step::App(what.to_owned()))]
            }
            "app" if sites::address(what).is_some() => vec![Step::Site(what.to_owned())],
            // It often takes folders for apps.
            "app" => vec![Step::Do(format!("Open {what}"))],
            "scroll" => vec![Step::Scroll(orders.next().unwrap_or_else(|| line.trim().into()))],
            "press" if asked_for.iter().any(|w| key_named(w).as_deref() == Some(what)) => {
                vec![Step::Press(what.to_owned())]
            }
            "press" if what == "return" && is_search(&asked_for) => vec![Step::Submit],
            // It likes to finish with Return.
            "press" => vec![],
            "do" => match typed_elsewhere(what) {
                Some(search) => simple(&search, is_app),
                None => simple(what, is_app),
            },
            _ => return None,
        };
        for step in new {
            match (steps.last(), &step) {
                (Some(Step::Submit), Step::Submit) => {}
                // First as an app, then again in full.
                (Some(Step::Do(before)), Step::Do(now))
                    if before.starts_with("Open ") && says(now, before) =>
                {
                    *steps.last_mut()? = step;
                }
                _ => steps.push(step),
            }
        }
    }
    let told: String = steps.iter().map(|step| in_words(step) + " ").collect();
    let known = |w: &String| {
        SMALL.contains(&w.as_str())
            || asked_for
                .iter()
                .any(|a| a == w || key_named(a).as_ref() == Some(w))
    };
    let nothing_new = words(&told).iter().all(known);
    let in_order = steps.iter().all(|step| match step {
        Step::Do(what) => keeps_order(what, &asked_for),
        _ => true,
    });
    (nothing_new && in_order && says(&told, request)).then_some(steps)
}

/// What stands between "and", "then" and commas.
fn parts_of(request: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    for word in request.split_whitespace() {
        let clean = word.trim_end_matches([',', ';', '.']);
        let joins = ["and", "then"].contains(&clean.to_lowercase().as_str());
        if let (false, Some(part)) = (joins, parts.last_mut()) {
            *part += if part.is_empty() { "" } else { " " };
            *part += clean;
        }
        if joins || clean != word {
            parts.push(String::new());
        }
    }
    parts
}

/// Are the words of this step in the order in which you said them? Where to type something may come
/// from before: "Open the note and write hello" has a step "write hello in the note".
fn keeps_order(step: &str, said: &[String]) -> bool {
    let lower = step.to_lowercase();
    let place = [" in ", " into "]
        .iter()
        .filter_map(|word| lower.rfind(word))
        .max();
    let step = words(&lower[..place.unwrap_or(lower.len())]);
    // These are everywhere.
    let glue = [
        "a", "an", "and", "for", "in", "into", "it", "my", "of", "on", "the", "to", "with",
    ];
    let matters = |word: &&String| said.contains(word) && !glue.contains(&word.as_str());
    let mut rest = said.iter();
    let mut matter = step.iter().filter(matters);
    matter.all(|word| rest.any(|other| other == word))
}

/// Whether `text` has every word of `other` that matters.
fn says(text: &str, other: &str) -> bool {
    let text = words(text);
    let has = |w: &String| {
        SMALL.contains(&w.as_str()) || text.contains(w) || key_named(w).is_some_and(|key| text.contains(&key))
    };
    words(other).iter().all(has)
}

fn in_words(step: &Step) -> String {
    match step {
        Step::Do(what) => what.clone(),
        Step::Leave { said, .. } => said.clone(),
        Step::App(app) | Step::Site(app) => app.clone(),
        Step::Message(request) => request.clone(),
        Step::Go(place) => place.clone(),
        Step::Spot { said, place, .. } => format!("{said} {}", place.as_deref().unwrap_or_default()),
        Step::Press(key) => key.clone(),
        Step::Scroll(said) => said.clone(),
        // Goes without saying after a search.
        Step::Submit => String::new(),
    }
}

/// Does it ask to search, and not just mention a search box?
fn is_search(said: &[String]) -> bool {
    let after = |i: usize| said.get(i + 1).map_or("", String::as_str);
    let mut searches = said
        .iter()
        .enumerate()
        .filter(|(_, w)| ["search", "look", "find", "google"].contains(&w.as_str()));
    searches.any(|(i, _)| !["box", "field", "bar", "button", "", "and"].contains(&after(i)))
}

/// Words that may come and go without changing what is asked for.
const SMALL: &[&str] = &[
    "folder", "put", "a", "after", "also", "an", "and", "app", "box", "click", "field", "find", "for", "go",
    "google", "hit", "in", "into", "it", "key", "launch", "look", "my", "now", "on", "open", "please",
    "press", "search", "start", "switch", "text", "that", "the", "then", "to", "type", "with", "write", "of",
];

#[cfg(test)]
mod tests {
    use super::*;

    struct Script(Option<&'static str>);
    impl Ask for Script {
        type Error = String;
        fn answer(&mut self, _: &str, _: &str) -> Result<(String, f64), String> {
            let said = self.0.ok_or("the model was asked")?;
            Ok((said.into(), 1.0))
        }
        fn sure(&mut self, _: &str) -> Result<f64, String> {
            Err("not needed".into())
        }
    }
    fn is_app(name: &str) -> bool {
        ["safari", "notes", "text edit"].contains(&name.to_lowercase().as_str())
    }
    /// Without the model.
    fn simple(request: &str) -> Vec<Step> {
        split(request, &is_app, &mut Script(None)).expect(request)
    }
    /// What comes of it if the model says this.
    fn model(request: &str, says: &str) -> Vec<Step> {
        believe(request, says, &is_app).unwrap_or_else(|| super::simple(request, &is_app))
    }
    fn act(text: &str) -> Step {
        Step::Do(text.into())
    }
    fn press(key: &str) -> Step {
        Step::Press(key.into())
    }
    fn scroll(said: &str) -> Step {
        Step::Scroll(said.into())
    }
    fn spot(said: &str, name: &'static str, app: Option<&str>, place: Option<&str>) -> Step {
        Step::Spot {
            name,
            app: app.map(str::to_owned),
            place: place.map(str::to_owned),
            said: said.into(),
        }
    }

    #[test]
    fn places_can_be_on_a_website() {
        for (request, name, place) in [
            ("go to messages", "messages", None),
            ("open my dms", "messages", None),
            ("take me to my inbox", "messages", None),
            ("check my notifications", "notifications", None),
            ("go home", "home", None),
            ("go to the home page", "home", None),
        ] {
            assert_eq!(simple(request), [spot(request, name, None, place)], "{request}");
        }
        // The app is only meant by who opens it, or calls it theirs.
        for (request, app) in [
            ("open the notes", Some("notes")),
            ("check my notes", Some("notes")),
            ("show the notes", None),
        ] {
            assert_eq!(simple(request), [spot(request, "notes", app, None)], "{request}");
        }
        for (request, said, name, place) in [
            (
                "go to messages in instagram",
                "open messages",
                "messages",
                "instagram",
            ),
            ("open my DMs on Instagram.", "open dms", "messages", "instagram"),
            (
                "open instagram messages",
                "open messages",
                "messages",
                "instagram",
            ),
            ("open my instagram's inbox", "open inbox", "messages", "instagram"),
            (
                "show me the explore page on instagram",
                "open explore",
                "explore",
                "instagram",
            ),
            (
                "go to settings on nytimes.com",
                "open settings",
                "settings",
                "nytimes.com",
            ),
            ("open history in Safari", "open history", "history", "safari"),
        ] {
            assert_eq!(
                simple(request),
                [spot(said, name, None, Some(place))],
                "{request}"
            );
        }
        assert_eq!(
            simple("open instagram and go to messages"),
            [spot("go to messages", "messages", None, Some("instagram"))]
        );
        // Those are for something on the screen.
        for request in [
            "check notifications",
            "click messages",
            "open the messages from Lea",
            "open settings.txt",
        ] {
            assert_eq!(simple(request), [act(request)], "{request}");
        }
    }

    #[test]
    fn a_search_on_a_website_can_be_the_first_of_many_steps() {
        assert_eq!(
            model(
                "search for red lamps on amazon and open the first one",
                "do Type red lamps on amazon into the search field\npress return\ndo Open the first one"
            ),
            [
                Step::Go("amazon".into()),
                act("Type red lamps into the search field"),
                Step::Submit,
                act("Open the first one")
            ]
        );
        let home = |said: &str| simple(said)[0].clone();
        assert!(matches!(
            home("go back home"),
            Step::Spot {
                name: "home",
                app: None,
                ..
            }
        ));
        assert_eq!(simple("go back"), [act("go back")]);
    }

    #[test]
    fn unfinished_requests_are_no_problem() {
        for request in [
            "open the instagram messages page on youtube and text ozan",
            "go back to my notes in instagram",
            "take me to the inbox",
            "show me my notifications",
            "search youtube for some cats",
            "look up a red lamp on amazon",
            "open ozan's chat and say hi there on instagram",
            "send a message to ozan on instagram saying hey",
            "reply to ozan with ok",
            "write hi to ozan",
            "launch the messages app",
            "check my dms",
        ] {
            let words: Vec<&str> = request.split(' ').collect();
            for from in 0..words.len() {
                for to in from..=words.len() {
                    super::simple(&words[from..to].join(" "), &|name| name == "messages");
                }
            }
        }
    }

    #[test]
    fn anything_can_be_on_a_website() {
        let go = |place: &str| Step::Go(place.into());
        assert_eq!(
            simple("open the first video on youtube"),
            [go("youtube"), act("open the first video")]
        );
        for request in ["search for lamps on Amazon.", "search amazon for lamps"] {
            let steps = simple(request);
            let Step::Go(place) = &steps[0] else {
                panic!("{steps:?}")
            };
            assert_eq!(place.to_lowercase(), "amazon");
            assert_eq!(
                steps[1..],
                [act("Type lamps into the search field"), Step::Submit]
            );
        }
        // What to look for there can be said in many ways.
        for request in [
            "search red lamps on amazon",
            "look up red lamps on amazon",
            "find some red lamps on amazon",
        ] {
            let steps = [
                go("amazon"),
                act("Type red lamps into the search field"),
                Step::Submit,
            ];
            assert_eq!(simple(request), steps, "{request}");
        }
        assert_eq!(
            simple("find the menu on amazon"),
            [go("amazon"), act("find the menu")]
        );
        assert_eq!(simple("take me to youtube"), [Step::Site("youtube".into())]);
        assert_eq!(
            simple("open instagram and text ozan"),
            [Step::Message("text ozan on instagram".into())]
        );
        assert_eq!(
            simple("open my messages on instagram, then text ozan hey"),
            [Step::Message("text ozan hey on instagram".into())]
        );
        for request in [
            "type \"follow me on instagram\"",
            "write follow me on instagram",
            "share this on facebook",
            "click on x",
            "open the lamp in the corner",
            "turn on notifications",
        ] {
            assert_eq!(simple(request), [act(request)], "{request}");
        }
    }

    #[test]
    fn websites_are_opened_by_name() {
        let site = |name: &str| vec![Step::Site(name.into())];
        assert_eq!(simple("open instagram"), site("instagram"));
        assert_eq!(simple("Open the Instagram website."), site("instagram website"));
        assert_eq!(simple("go to nytimes.com"), site("nytimes.com"));
        assert_eq!(simple("visit youtube"), site("youtube"));
        assert_eq!(
            simple("open Safari and go to youtube"),
            [Step::App("safari".into()), Step::Site("youtube".into())]
        );
        assert_eq!(
            model(
                "open Instagram, and look for cats",
                "app Instagram\ndo look for cats"
            ),
            [
                Step::Site("Instagram".into()),
                act("Type cats into the search field"),
                Step::Submit
            ]
        );
        // An app comes first, and a file is no website.
        // A word like that can also mean something on the screen.
        assert_eq!(
            simple("open notes"),
            [spot("open notes", "notes", Some("notes"), None)]
        );
        assert_eq!(simple("open the notes app"), [Step::App("notes".into())]);
        assert_eq!(simple("switch to notes"), [Step::App("notes".into())]);
        assert_eq!(simple("open notes.txt"), [act("open notes.txt")]);
        assert_eq!(
            simple("click on instagram button"),
            [act("click on instagram button")]
        );
    }

    #[test]
    fn sending_is_a_step_of_its_own() {
        let send = |text: &str| Step::Message(text.into());
        for request in ["write \"hi, you\" and send it", "write \"hi, you\", then send it"] {
            assert_eq!(
                simple(request),
                [act("write \"hi, you\""), send("send it")],
                "{request}"
            );
        }
        assert_eq!(simple("press send"), [send("press send")]);
        // This is sent anyway, and "and send it" is not part of it.
        assert_eq!(simple("text ozan hi and send it"), [send("text ozan hi")]);
        assert_eq!(simple("open instagrm"), [Step::Site("instagram".into())]);
        assert_eq!(simple("open calculatr"), [act("open calculatr")]);
    }

    #[test]
    fn a_message_is_one_step() {
        let message = |text: &str| Step::Message(text.into());
        let request = "text ozan \"hey, open the door and come in\"";
        assert_eq!(simple(request), [message(request)]);
        // Its messages are on another page than what "open Instagram" shows.
        for (request, wanted) in [
            (
                "open instagram and text ozan \"hey\"",
                "text ozan \"hey\" on instagram",
            ),
            (
                "go to WhatsApp, then tell ozan that I'm late",
                "tell ozan that I'm late on whatsapp",
            ),
        ] {
            assert_eq!(simple(request), [message(wanted)], "{request}");
        }
        assert_eq!(
            simple("open safari and text ozan \"hey\""),
            [Step::App("safari".into()), message("text ozan \"hey\"")]
        );
        assert_eq!(
            simple("open instagram and text ozan \"hey\" on whatsapp"),
            [
                Step::Site("instagram".into()),
                message("text ozan \"hey\" on whatsapp")
            ]
        );
        assert_eq!(
            simple("tell the kitchen no onions"),
            [act("tell the kitchen no onions")]
        );
    }

    #[test]
    fn steps_keep_the_order_of_your_words() {
        // The model put "write" in front of everything.
        let request = "five people outside at 6, and write cake in the wishes";
        let mixed = "do Write five people outside at 6, and cake in the wishes";
        assert_eq!(model(request, mixed), [act(request)]);
        let right = "do five people outside at 6\ndo Write cake in the wishes";
        assert_eq!(
            model(request, right),
            [act("five people outside at 6"), act("Write cake in the wishes")]
        );
        // Where something goes may come from before.
        let request = "Make a note and write Call Sam";
        let steps = "do Make a note\ndo Write Call Sam in the note";
        assert_eq!(model(request, steps).len(), 2);
    }

    #[test]
    fn simple_requests_need_no_model() {
        assert_eq!(simple("Click Add lamp"), [act("Click Add lamp")]);
        for open in [
            "open Safari",
            "Launch safari.",
            "switch to Safari",
            "Open the Safari app",
            "go to safari",
        ] {
            assert_eq!(simple(open).len(), 1);
            assert!(
                matches!(&simple(open)[0], Step::App(app) if app.to_lowercase() == "safari"),
                "{open}"
            );
        }
        assert_eq!(simple("Press Enter"), [press("return")]);
        assert_eq!(simple("hit esc"), [press("escape")]);
        assert_eq!(simple("press 7"), [act("press 7")], "a button of the calculator");
        for order in [
            "scroll down",
            "Scroll up a bit",
            "keep scrolling",
            "go to the top",
        ] {
            assert_eq!(simple(order), [scroll(order)]);
        }
    }

    #[test]
    fn something_can_come_after_scrolling() {
        for (request, first, then) in [
            (
                "scroll down slowly and click Next page",
                "scroll down slowly",
                "click Next page",
            ),
            (
                "scroll down and add the oak lamp",
                "scroll down",
                "add the oak lamp",
            ),
            (
                "Scroll till you see Contact us, then click it",
                "Scroll till you see Contact us",
                "click Contact us",
            ),
            (
                "scroll until you see the lamps and add the red one",
                "scroll until you see the lamps",
                "add the red one",
            ),
            (
                "keep scrolling until you see jale and open it.",
                "keep scrolling until you see jale",
                "open jale",
            ),
            (
                "scroll to the reviews and click on the first one",
                "scroll to the reviews",
                "click on the first one",
            ),
        ] {
            assert_eq!(simple(request), [scroll(first), act(then)], "{request}");
        }
        // No verb comes after this "and".
        for whole in [
            "scroll until you see terms and conditions",
            "scroll until you see \"copy and open it\"",
            "scroll to salt and pepper",
            "scroll down, please",
        ] {
            assert_eq!(simple(whole), [scroll(whole)]);
        }
        assert_eq!(
            simple("open safari and keep scrolling down"),
            [Step::App("safari".into()), scroll("keep scrolling down")]
        );
        assert_eq!(
            simple("scroll down and then back up"),
            [scroll("scroll down"), scroll("back up")]
        );
    }

    #[test]
    fn scrolls_on_a_website_or_in_an_app() {
        for (request, place, order) in [
            ("scroll down on instagram", "instagram", "scroll down"),
            ("scroll up a little in Safari.", "Safari", "scroll up a little"),
            (
                "scroll until you see lamps on amazon",
                "amazon",
                "scroll until you see lamps",
            ),
        ] {
            assert_eq!(
                simple(request),
                [Step::Go(place.into()), scroll(order)],
                "{request}"
            );
        }
        assert_eq!(simple("scroll up in the chat"), [scroll("scroll up in the chat")]);
    }

    #[test]
    fn an_order_to_scroll_never_clicks() {
        assert_eq!(simple("scroll down like crazy"), [scroll("scroll down")]);
        assert_eq!(
            simple("scroll up a little for me dear friend"),
            [scroll("scroll up a little for me")]
        );
        assert_eq!(
            simple("scroll right in the offers"),
            [scroll("scroll right in the offers")]
        );
        for (order, last) in [
            ("add it to the cart", "add the oak lamp to the cart"),
            ("open it", "open the oak lamp"),
            ("tell me what it costs", "tell me what it costs"),
        ] {
            let steps = simple(&format!("scroll down until you see the oak lamp and {order}"));
            assert_eq!(steps.last(), Some(&act(last)), "{steps:?}");
        }
        // There is more to do, and that may not get lost.
        for more in [
            "scroll down and click Next page",
            "scroll down, then tell me what it costs",
            "scroll down a bit and read the reviews to me",
        ] {
            for steps in [simple(more), super::simple(more, &is_app)] {
                assert!(!matches!(steps[..], [Step::Scroll(_)]), "{more}: {steps:?}");
            }
        }
        let back = simple("go back").remove(0);
        for two in [
            "go back, scroll up",
            "go back and scroll up",
            "go back, then scroll up a bit",
        ] {
            let steps = simple(two);
            assert_eq!((steps.len(), &steps[0]), (2, &back), "{two}: {steps:?}");
        }
        // That is no such order.
        assert_eq!(simple("Scroll wheel settings"), [act("Scroll wheel settings")]);
    }

    #[test]
    fn the_model_may_leave_out_how_to_scroll() {
        assert_eq!(
            model(
                "Search for lamps and scroll down slowly",
                "do Type lamps into the search field\npress return\nscroll down"
            ),
            [
                act("Type lamps into the search field"),
                Step::Submit,
                scroll("scroll down slowly")
            ]
        );
    }

    #[test]
    fn what_is_not_an_app_is_looked_for_on_the_screen() {
        assert_eq!(
            simple("Open the Letters folder"),
            [act("Open the Letters folder")]
        );
    }

    #[test]
    fn a_search_says_plainly_what_to_do() {
        let search = [act("Type Green Lamps into the search field"), Step::Submit];
        assert_eq!(simple("Search for Green Lamps"), search);
        assert_eq!(simple("look for  Green Lamps."), search);
        for no_search in [
            "Click the search button",
            "Look for the settings button",
            "Look for",
        ] {
            assert_eq!(simple(no_search), [act(no_search)]);
        }
    }

    #[test]
    fn the_model_splits_longer_requests() {
        let steps = model(
            "Open Safari, scroll down and look for red lamps",
            "app Safari\nscroll down\ndo Type red lamps into the search field\npress return\n",
        );
        let look = act("Type red lamps into the search field");
        assert_eq!(
            steps,
            [
                Step::App("Safari".into()),
                scroll("scroll down"),
                look,
                Step::Submit
            ]
        );
    }

    #[test]
    fn steps_nobody_asked_for_are_not_believed() {
        let request = "Write see you at 5 and bring the report";
        let whole = [act(request)];
        assert_eq!(
            model(request, "do Write see you at 5 and bring the report\ndo Send it"),
            whole
        );
        assert_eq!(
            model(request, "do Write see you at 5\ndo Delete the report"),
            whole
        );
        assert_eq!(
            model(
                request,
                "do Write see you at 5 and bring the report\npress return"
            ),
            whole
        );
        assert_eq!(
            model("Tick the box and go on", "do Tick the box\napp Safari"),
            [act("Tick the box and go on")]
        );
    }

    #[test]
    fn nothing_may_be_left_out() {
        let request = "Tick gift wrap and click Next page";
        assert_eq!(model(request, "do Tick gift wrap"), [act(request)]);
    }

    #[test]
    fn the_models_small_mistakes_are_corrected() {
        // Letters is no app, and scrolling is not a thing on the screen.
        assert_eq!(
            model("Open Letters and scroll up", "app Letters\ndo Scroll up"),
            [act("Open Letters"), scroll("Scroll up")]
        );
        // Saying the same thing twice does not mean doing it twice.
        assert_eq!(
            model(
                "Open Letters and open notes.txt",
                "app Letters\ndo Open Letters\ndo Open notes.txt"
            ),
            [act("Open Letters"), act("Open notes.txt")]
        );
    }

    #[test]
    fn a_simple_start_does_not_hide_the_rest() {
        assert_eq!(
            model(
                "Scroll down and click Next page",
                "scroll down\ndo Click Next page"
            ),
            [scroll("Scroll down"), act("Click Next page")]
        );
    }

    #[test]
    fn a_folder_may_be_named_without_saying_folder() {
        assert_eq!(
            model("Open the Letters folder and close it", "app Letters\ndo Close it"),
            [act("Open Letters"), act("Close it")]
        );
    }

    #[test]
    fn a_return_nobody_asked_for_is_left_out() {
        assert_eq!(
            model(
                "Launch Safari and type Dear Sam",
                "app Safari\ndo Type Dear Sam\npress return"
            ),
            [Step::App("Safari".into()), act("Type Dear Sam")]
        );
        assert_eq!(
            model(
                "Put salt and pepper in the search box",
                "do Type salt and pepper in the search box\npress return"
            ),
            [act("Type salt and pepper in the search box")]
        );
    }

    fn quit(app: &str) -> Step {
        Step::Leave {
            app: app.into(),
            how: Leaving::Quit,
            said: format!("quit {app}"),
        }
    }

    #[test]
    fn an_app_is_closed_by_its_name() {
        assert_eq!(simple("quit safari"), [quit("safari")]);
        assert_eq!(
            simple("quit safari and scroll down"),
            [quit("safari"), scroll("scroll down")]
        );
        // The page is one of the tabs, and the window has others.
        assert_eq!(
            simple("close Instagram"),
            [Step::Leave {
                app: "instagram".into(),
                how: Leaving::Quit,
                said: "close Instagram".into()
            }]
        );
        assert_eq!(simple("close the window"), [act("close the window")]);
    }

    #[test]
    fn clear_requests_are_split_without_the_model() {
        assert_eq!(
            simple("Click Add lamp, tick gift wrap and type hello"),
            [act("Click Add lamp"), act("tick gift wrap"), act("type hello")]
        );
        assert_eq!(
            simple("open safari, then scroll down, and press enter."),
            [Step::App("safari".into()), scroll("scroll down"), press("return")]
        );
        assert_eq!(
            simple("Go back and open the first link."),
            [act("Go back"), act("open the first link")]
        );
    }

    #[test]
    fn unclear_requests_go_to_the_model() {
        for unclear in [
            "Make it bold and italic",
            // Where does the text end?
            "Type hello and close the window",
            "Search for lamps and click the green one",
            "Open notes.txt and type salt and pepper",
            // Could be the name of one button.
            "Click Save and Close",
            "Click \"Copy, open it and go on\"",
        ] {
            let asked = split(unclear, &is_app, &mut Script(None));
            assert!(asked.is_err(), "{unclear}: {asked:?}");
        }
    }

    #[test]
    fn keys_count_as_said() {
        assert_eq!(
            model(
                "Type hello, hit enter and scroll up",
                "do Type hello\npress return\nscroll up"
            ),
            [act("Type hello"), press("return"), scroll("scroll up")]
        );
        assert_eq!(
            model(
                "Type hello and scroll up",
                "do Type hello\npress escape\nscroll up"
            ),
            [act("Type hello"), scroll("scroll up")]
        );
    }

    #[test]
    fn nonsense_and_empty_requests() {
        assert_eq!(model("Do this and that", ""), [act("Do this and that")]);
        assert_eq!(simple("  "), []);
    }
}
