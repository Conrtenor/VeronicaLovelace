//! A request that goes through more than one app: "Look up Jon's email in Folio and write it into TextEdit".

use regex::Regex;
use std::sync::LazyLock;

/// What is to do in one app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Leg {
    /// Something has to be found out there. `None` is the app that is there now.
    Look { app: Option<String>, question: String },
    /// What was found out is written down there.
    Write { app: Option<String> },
    /// The same is done in `app` for each of the `things` that are found in `from`. They go where "{}" is.
    Each {
        from: Option<String>,
        things: String,
        app: Option<String>,
        step: String,
    },
    /// The same is found out about each of the things.
    Gather {
        app: Option<String>,
        things: String,
        what: String,
    },
    /// What stands in `from` is needed for this, as it is.
    Copy {
        from: Option<String>,
        app: Option<String>,
        step: String,
    },
    /// `from` says for several things what this is now.
    Update {
        from: Option<String>,
        app: Option<String>,
        what: String,
    },
    /// Anything else.
    Do { app: Option<String>, what: String },
}

macro_rules! pattern {
    ($name:ident, $text:expr) => {
        static $name: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(&format!("(?i){}", $text)).expect("a pattern that is written here"));
    };
}
pattern!(
    PLACE,
    r"\b(?:in|into|inside|to|from|on|at) (?:the |my )?(\w+(?: \w+){0,2})"
);
pattern!(BETWEEN, r",? (?:and )?then |, and |, | and ");
pattern!(OPENS, r"^(?:please )?(?:open|go to|switch to) (.+)$");
pattern!(
    LOOKS,
    r"^(?:please )?(?:look up|look|find out|find|get|copy|check|see|read|take) (.+)$"
);
pattern!(
    NOT_LOOKS,
    r"^(?:please )?(?:take (?:back|off|out|away|down)|get rid|see to|check (?:in|off|out)) "
);
pattern!(
    WRITES,
    r"^(?:please )?(?:write|put|add|paste|type|save|note)(?: down)?(?: (.+?))?(?: down)?$"
);
pattern!(
    POINTS,
    r"^(?:it|them|that|this|those|these|the (?:answer|result))$"
);
// "Jon's email", but not "hello".
pattern!(
    DESCRIBES,
    r"^(?:(?:which|who|what|when|where|how)\b|the \w+ of |the (?:names|emails|numbers|titles) |[\w-]+(?: [\w-]+)?['’]s )"
);
pattern!(
    NAMES_OF,
    r"^(?:all )?the (?:names|titles) of (?:all )?(?:the )?(\w+(?: \w+)?) (?:who|that|which) (.+)$"
);
pattern!(
    ON_LIST,
    r"^(.+? )(?:everything|all (?:of )?(?:the )?([\w-]+(?: [\w-]+)?)|every ([\w-]+)|each ([\w-]+)) (?:that|who|which) (?:is|are|stands?) (?:on (?:the|my) (?:list|note)|named|written(?: down)?|listed|mentioned|noted)( (?:from|to|in|on) (?:the |my )?[\w-]+)?$"
);
pattern!(
    FOR_EVERY,
    r"^for (?:every|each|all(?: the)?) (.+?),? (?:write|put|add|note|save)(?: down)? (the .+)$"
);
pattern!(
    OF_EVERY,
    r"^(?:write|put|add|note|save|copy)(?: down)? (the .+?) (?:of|for) (?:every|each|all(?: the)?) (.+)$"
);
pattern!(
    PLURAL_OF,
    r"^(?:write|put|add|note|save|copy)(?: down)? (the [\w-]+(?: [\w-]+)?)s of (?:all )?(?:the )?([\w-]+s)$"
);
pattern!(NAMES, r"\b(?:name|title)$");
pattern!(GOES_INTO, r" (?:in)?to (?:the |my )?[\w-]+(?: [\w-]+)?$");
pattern!(WHICH, r"^(?:which|what) (\w+s .+)\?$");
pattern!(
    EACH_OF_THEM,
    r"\b(?:(?:each|every one|all|both) of them|them all|each one|them)\b"
);
pattern!(
    FROM_NOTE,
    r"^(.+?) (?:from|with|using) (?:the|my|this) (?:notes?|text|details|document|data)$"
);
pattern!(
    TO_NEW,
    r"^(?:please )?(?:change|set|update) (?:all )?(?:the )?(\w+(?: \w+)?)s (?:of|for) (?:all )?(?:the )?\w+(?: \w+)? to the new (?:ones|\w+)$"
);
pattern!(
    IS_NOW,
    r"((?-i:[A-Z])[\w-]*(?: [\w-]+){0,3}?)(?: is| are| costs|:| =) (\d(?:[\d.,:]*\d)?)"
);
pattern!(TELLS, r"^(?:please )?(?:tell|answer|reply|thank|message|ask)\b");
pattern!(BULLET, r"^(?:[-*•–]|\d+[.)])\s+");
pattern!(BIG, r"(?-i:[A-Z])[\w-]+(?: (?-i:[A-Z])[\w-]+)*");
pattern!(ENDS_WITH_THING, r" the \w+$");
/// What is longer than this is a sentence.
const WORDS_ON_LIST: usize = 5;
pattern!(ASKS, r"^(?:which|who|what|when|where|how)\b");
pattern!(MANY, r"^(?:all|the (?:names|emails|numbers|titles))\b");
pattern!(
    BEGINS,
    r"^(?:please )?(?:open|go|switch|look|find|get|copy|check|see|read|take|write|put|add|paste|type|save|note|close|decline|accept|raise|lower|rename|answer|tell|thank|ask|lend|give|move|change|set|mark|make|create|send|tell|order|cancel|delete|remove|star|book|reply|extend|pay|start|stop)\b"
);
pattern!(MAIL, r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+");
pattern!(PHONE, r"\+?\d[\d /-]{5,}\d");
pattern!(ASKS_MAIL, r"\be-?mail\b");
pattern!(ASKS_PHONE, r"\b(?:phone|telephone|mobile)\b");

/// The parts of a request that names another app. `None` if it is all about one app.
/// `is_app` tells whether that is an app, and not something on the screen with the same name.
pub fn legs(request: &str, is_app: &dyn Fn(&str) -> bool) -> Option<Vec<Leg>> {
    let request = request.trim().trim_end_matches(['.', '!']);
    if let Some(all) = by_list(request, is_app)
        .or_else(|| by_note(request, is_app))
        .or_else(|| gathers(request, is_app))
    {
        return Some(all);
    }
    let mut all: Vec<Leg> = vec![];
    let mut app: Option<String> = None;
    let mut named: Vec<String> = vec![];
    for piece in pieces(request) {
        if let Some(opened) = OPENS.captures(piece)
            && is_app(&opened[1])
        {
            app = Some(opened[1].to_owned());
            named.extend(app.clone());
            continue;
        }
        let (places, said) = places(piece, is_app);
        named.extend(places.iter().cloned());
        // People are not in the note, but where you looked before.
        let looked = all.iter().find_map(|leg| match leg {
            Leg::Look { app, .. } if places.is_empty() && TELLS.is_match(&said) => Some(app.clone()),
            _ => None,
        });
        let to = looked.unwrap_or_else(|| places.last().cloned().or(app.clone()));
        let looks = LOOKS.captures(&said).filter(|_| !NOT_LOOKS.is_match(&said));
        let writes = WRITES.captures(&said);
        let written = writes.map(|writes| writes.get(1).map_or("it", |what| what.as_str()).to_owned());
        let has_looked = all.iter().any(|leg| matches!(leg, Leg::Look { .. }));
        match (looks, written) {
            (Some(what), _) => {
                // "Copy the message into TextEdit": it is not in there yet.
                let is_carried = places.len() == 1 && GOES_INTO.is_match(piece);
                let from = if is_carried {
                    app.clone()
                } else if places.len() > 1 {
                    places.first().cloned()
                } else {
                    to.clone()
                };
                let question = question(&what[1]);
                all.push(Leg::Look { app: from, question });
                if places.len() > 1 || is_carried {
                    all.push(Leg::Write { app: to.clone() });
                }
            }
            (None, Some(what)) if POINTS.is_match(&what) && has_looked => {
                all.push(Leg::Write { app: to.clone() })
            }
            (None, Some(what)) if DESCRIBES.is_match(&what) && !has_looked && places.len() == 1 => {
                let question = question(&what);
                all.push(Leg::Look {
                    app: app.clone(),
                    question,
                });
                all.push(Leg::Write { app: to.clone() });
            }
            _ => match all.last_mut() {
                Some(Leg::Do { app, what }) if *app == to => *what += &format!(" and {said}"),
                _ => all.push(Leg::Do {
                    app: to.clone(),
                    what: said,
                }),
            },
        }
        app = to;
    }
    join_loops(&mut all);
    named.sort_by_key(|name| name.to_lowercase());
    named.dedup_by_key(|name| name.to_lowercase());
    let place = |leg: &Leg| match leg {
        Leg::Look { app, .. }
        | Leg::Write { app }
        | Leg::Do { app, .. }
        | Leg::Each { app, .. }
        | Leg::Copy { app, .. }
        | Leg::Update { app, .. }
        | Leg::Gather { app, .. } => app.as_ref().map(|app| app.to_lowercase()),
    };
    let first = place(all.first()?);
    let is_across = all.iter().any(|leg| {
        let elsewhere = matches!(leg, Leg::Each { from, app, .. } if from != app);
        elsewhere || place(leg) != first
    });
    let finds_out = all
        .iter()
        .any(|leg| matches!(leg, Leg::Look { .. } | Leg::Each { .. }));
    (is_across && (finds_out || named.len() > 1)).then_some(all)
}

/// "Order everything that is on the list in TextEdit".
fn by_list(request: &str, is_app: &dyn Fn(&str) -> bool) -> Option<Vec<Leg>> {
    let (places, said) = places(request, is_app);
    let list = ON_LIST.captures(&said)?;
    // "Named in TextEdit from the club in WebTest": the list is where the first one is.
    let after = list.get(5).map_or("", |after| after.as_str());
    let (from, other) = if after.is_empty() {
        places.split_last()?
    } else {
        places.split_first()?
    };
    let things = (2..=4)
        .find_map(|i| list.get(i))
        .map_or("things", |things| things.as_str());
    Some(vec![Leg::Each {
        from: Some(from.clone()),
        things: things.into(),
        app: other.first().cloned(),
        step: format!("{}{{}}{after}", &list[1]),
    }])
}

/// "Create a booking in Seaview from the note in TextEdit".
fn by_note(request: &str, is_app: &dyn Fn(&str) -> bool) -> Option<Vec<Leg>> {
    let (places, said) = places(request, is_app);
    let (from, other) = places.split_last()?;
    let (from, app) = (Some(from.clone()), other.first().cloned());
    if let Some(new) = TO_NEW.captures(&said) {
        let what = new[1].to_owned();
        return Some(vec![Leg::Update { from, app, what }]);
    }
    let step = FROM_NOTE.captures(&said)?[1].to_owned();
    Some(vec![Leg::Copy { from, app, step }])
}

/// "For every invoice, write the name of the customer into TextEdit".
fn gathers(request: &str, is_app: &dyn Fn(&str) -> bool) -> Option<Vec<Leg>> {
    let (places, said) = places(request, is_app);
    let to = places.last()?.clone();
    let (things, what) = match (FOR_EVERY.captures(&said), OF_EVERY.captures(&said)) {
        (Some(every), _) => (every[1].to_owned(), every[2].to_owned()),
        (None, Some(every)) => (every[2].to_owned(), every[1].to_owned()),
        _ => {
            let all = PLURAL_OF.captures(&said).filter(|all| !NAMES.is_match(&all[1]))?;
            (all[2].to_owned(), all[1].to_owned())
        }
    };
    let things = if things.ends_with('s') {
        things
    } else {
        format!("{things}s")
    };
    let app = (places.len() > 1).then(|| places[0].clone());
    Some(vec![
        Leg::Gather { app, things, what },
        Leg::Write { app: Some(to) },
    ])
}

/// "See which invoices were paid, and mark each of them" is one loop.
fn join_loops(all: &mut Vec<Leg>) {
    for i in 1..all.len() {
        let (before, after) = all.split_at_mut(i);
        if let (Some(Leg::Look { app: from, question }), Some(Leg::Do { app, what })) =
            (before.last(), after.first())
            && let (Some(which), Some(them)) = (WHICH.captures(question), EACH_OF_THEM.find(what))
        {
            let step = format!("{}{{}}{}", &what[..them.start()], &what[them.end()..]);
            let (from, app, things) = (from.clone(), app.clone(), which[1].to_owned());
            all[i - 1] = Leg::Each {
                from,
                things,
                app,
                step,
            };
            all.remove(i);
            return;
        }
    }
}

/// The parts that begin with something to do. What is in quotes stays whole.
fn pieces(request: &str) -> Vec<&str> {
    let mut all = vec![];
    let mut from = 0;
    for cut in BETWEEN.find_iter(request) {
        if !is_quoted(request, cut.start()) && BEGINS.is_match(&request[cut.end()..]) {
            all.push(request[from..cut.start()].trim());
            from = cut.end();
        }
    }
    all.push(request[from..].trim());
    all
}

/// The apps that are named here, and the words without them.
fn places(piece: &str, is_app: &dyn Fn(&str) -> bool) -> (Vec<String>, String) {
    let (mut apps, mut rest, mut from) = (vec![], String::new(), 0);
    let mut at = 0;
    while let Some(place) = PLACE.captures_at(piece, at) {
        let (Some(all), Some(name)) = (place.get(0), place.get(1)) else {
            break;
        };
        let mut said = name.as_str();
        while !is_app(said) {
            match said.rsplit_once(' ') {
                Some((shorter, _)) => said = shorter,
                None => break,
            }
        }
        if !is_app(said) || is_quoted(piece, all.start()) {
            at = name.start();
            continue;
        }
        apps.push(said.to_owned());
        rest += piece[from..all.start()].trim_end();
        from = name.start() + said.len();
        from += piece[from..].strip_prefix(" app").map_or(0, |_| " app".len());
        at = from;
    }
    rest += &piece[from..];
    (apps, rest.trim().to_owned())
}

fn is_quoted(text: &str, at: usize) -> bool {
    text[..at].matches(['"', '“', '”', '„']).count() % 2 == 1
}

fn question(what: &str) -> String {
    let what = what.trim();
    if let Some(all) = NAMES_OF.captures(what) {
        return format!("Which {} {}?", &all[1], &all[2]);
    }
    if ASKS.is_match(what) {
        let mut letters = what.chars();
        let first = letters.next().map(|first| first.to_uppercase().to_string());
        return format!("{}{}?", first.unwrap_or_default(), letters.as_str());
    }
    let is = if MANY.is_match(what) { "are" } else { "is" };
    format!("What {is} {what}?")
}

/// The part of an answer that you want to have written down: only the address, if you asked for one.
pub fn to_write(question: &str, answer: &str) -> String {
    let only = |pattern: &Regex| {
        let mut found = pattern.find_iter(answer);
        let first = found.next()?;
        found.next().is_none().then(|| first.as_str().to_owned())
    };
    let part = if ASKS_MAIL.is_match(question) {
        only(&MAIL)
    } else if ASKS_PHONE.is_match(question) {
        only(&PHONE)
    } else {
        None
    };
    part.unwrap_or_else(|| answer.trim().to_owned())
}

/// What is on a list like "To buy: milk, bread", or with one thing on each line. `None` if it is no list.
pub fn listed(text: &str) -> Option<Vec<String>> {
    let mut lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let has_title = lines.len() > 1 && lines[0].ends_with(':');
    if has_title {
        lines.remove(0);
    }
    let all: Vec<&str> = match lines[..] {
        [] => return None,
        [line] if !has_title => {
            let (_, all) = line.split_once(": ")?;
            let all = all.trim_end_matches('.').split([',', ';']);
            all.flat_map(|part| part.split(" and ")).collect()
        }
        _ => lines
            .iter()
            .map(|line| BULLET.find(line).map_or(*line, |bullet| &line[bullet.end()..]))
            .collect(),
    };
    let all: Vec<String> = all
        .into_iter()
        .map(|one| one.trim().to_owned())
        .filter(|one| !one.is_empty())
        .collect();
    // A sentence is not on a list.
    let is_short = |one: &String| {
        one.split_whitespace().count() <= WORDS_ON_LIST && !one.ends_with('.') && !one.contains(": ")
    };
    (!all.is_empty() && all.iter().all(is_short)).then_some(all)
}

/// "Give Jonas the job": which job? The one that you asked about before.
pub fn with_name(question: &str, what: &str) -> String {
    let after_first = question.split_once(' ').map_or("", |(_, rest)| rest);
    let mut names = BIG.find_iter(after_first);
    match (names.next(), names.next()) {
        (Some(name), None) if ENDS_WITH_THING.is_match(what) && !what.contains(name.as_str()) => {
            format!("{what} of {}", name.as_str())
        }
        _ => what.into(),
    }
}

/// "Room 101 is 75, Room 301 is 260": what is new for each.
pub fn pairs(text: &str) -> Vec<(String, String)> {
    let all = IS_NOW.captures_iter(text);
    all.map(|one| (one[1].to_owned(), one[2].to_owned())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_app(name: &str) -> bool {
        ["Folio", "TextEdit", "Notes"]
            .iter()
            .any(|app| app.eq_ignore_ascii_case(name))
    }
    fn split(request: &str) -> Vec<Leg> {
        legs(request, &is_app).unwrap_or_default()
    }
    fn app(name: &str) -> Option<String> {
        (!name.is_empty()).then(|| name.to_owned())
    }
    fn look(place: &str, question: &str) -> Leg {
        Leg::Look {
            app: app(place),
            question: question.into(),
        }
    }
    fn write(place: &str) -> Leg {
        Leg::Write { app: app(place) }
    }
    fn act(place: &str, what: &str) -> Leg {
        Leg::Do {
            app: app(place),
            what: what.into(),
        }
    }

    #[test]
    fn finds_out_in_one_app_and_writes_in_another() {
        let both = [look("Folio", "What is Jon's email?"), write("TextEdit")];
        assert_eq!(
            split("Look up Jon's email in Folio and write it into TextEdit"),
            both
        );
        assert_eq!(split("copy Jon's email from Folio into TextEdit."), both);
        assert_eq!(
            split("Open Folio, find Jon's email, then open TextEdit and write it down"),
            both
        );
        let which = [look("Folio", "Which books are on the shelf?"), write("TextEdit")];
        assert_eq!(
            split("Check in Folio which books are on the shelf, and then add them to TextEdit"),
            which
        );
    }

    #[test]
    fn asks_for_the_names_of_all_of_them() {
        let both = [look("Folio", "Which members owe something?"), write("TextEdit")];
        let request = "Copy the names of the members who owe something from Folio into TextEdit";
        assert_eq!(split(request), both);
    }

    #[test]
    fn begins_in_the_app_that_is_there() {
        let both = [look("", "What is Jon's email?"), write("TextEdit")];
        assert_eq!(split("Write Jon's email into TextEdit"), both);
        assert_eq!(split("Get Jon's email and put it into TextEdit"), both);
        let who = [look("", "Who owes something?"), write("TextEdit")];
        assert_eq!(split("Write down in TextEdit who owes something"), who);
    }

    #[test]
    fn does_something_with_what_it_found_out() {
        let both = [
            look("TextEdit", "Which book Mira wants?"),
            act("Folio", "lend it to her until 20 January"),
        ];
        assert_eq!(
            split("Look in TextEdit which book Mira wants, then lend it to her in Folio until 20 January"),
            both
        );
        let two = [
            act("Folio", "Take back River Atlas"),
            act("TextEdit", "write \"done\""),
        ];
        assert_eq!(
            split("Take back River Atlas in Folio, then write \"done\" in TextEdit"),
            two
        );
    }

    fn each(from: &str, things: &str, place: &str, step: &str) -> Leg {
        Leg::Each {
            from: app(from),
            things: things.into(),
            app: app(place),
            step: step.into(),
        }
    }

    #[test]
    fn does_the_same_for_all_that_is_on_a_list_in_another_app() {
        let all = [each(
            "TextEdit",
            "invoices were paid today",
            "Folio",
            "mark {} as paid",
        )];
        assert_eq!(
            split("See in TextEdit which invoices were paid today, and mark each of them as paid in Folio"),
            all
        );
        let list = [each("TextEdit", "things", "Folio", "Order {}")];
        assert_eq!(
            split("Order everything in Folio that is on the list in TextEdit"),
            list
        );
        let named = [each("TextEdit", "students", "", "Call off the lessons of {}")];
        assert_eq!(
            split("Call off the lessons of all the students that are named in TextEdit"),
            named
        );
    }

    #[test]
    fn gathers_something_from_each_of_them() {
        let all = [
            Leg::Gather {
                app: None,
                things: "unpaid invoices".into(),
                what: "the name of the customer".into(),
            },
            write("TextEdit"),
        ];
        assert_eq!(
            split("For every unpaid invoice, write the name of the customer into TextEdit"),
            all
        );
        assert_eq!(
            split("Write the name of the customer of every unpaid invoice into TextEdit"),
            all
        );
    }

    #[test]
    fn a_list_is_everything_on_it() {
        let all = ["4 oil filters", "10 spark plugs"];
        assert_eq!(
            listed("Order list: 4 oil filters, 10 spark plugs.\n").unwrap(),
            all
        );
        assert_eq!(
            listed("Order list:\n- 4 oil filters\n- 10 spark plugs\n").unwrap(),
            all
        );
        assert_eq!(listed("4 oil filters\n10 spark plugs").unwrap(), all);
        assert_eq!(
            listed("Call off: Ben Osei and Deniz Aksoy").unwrap(),
            ["Ben Osei", "Deniz Aksoy"]
        );
        for text in [
            "",
            "Mira would like to read Night Kitchen.",
            "The bread workshop moves to the Large hall, on Friday.",
            "Note: please call Jon back as soon as you can",
        ] {
            assert_eq!(listed(text), None, "{text}");
        }
    }

    #[test]
    fn a_step_keeps_the_name_that_you_asked_about() {
        let keep = |question: &str, what: &str| with_name(question, what);
        assert_eq!(
            keep("Who takes over the VW Golf?", "give Jonas the job"),
            "give Jonas the job of VW Golf"
        );
        assert_eq!(
            keep("Which book does Mira want?", "lend Night Kitchen to Mira"),
            "lend Night Kitchen to Mira"
        );
        assert_eq!(
            keep("Where does the workshop move to?", "change its place"),
            "change its place"
        );
    }

    #[test]
    fn is_not_for_requests_about_one_app() {
        for request in [
            "Write hello into TextEdit",
            "Write \"Jon's email\" into TextEdit",
            "Open TextEdit",
            "Look up Jon's email",
            "Find Jon's email in Folio",
            "Lend Night Kitchen to Emre and tell him about it",
            "Put the lamp on the shelf",
        ] {
            assert_eq!(split(request), [], "{request}");
        }
    }

    #[test]
    fn writes_only_what_was_asked_for() {
        let all = "Jon Adler's email is jon@adler.example.";
        assert_eq!(to_write("What is Jon's email?", all), "jon@adler.example");
        assert_eq!(
            to_write("What is Omar's phone number?", "Omar has a Golf. 0160 555 64"),
            "0160 555 64"
        );
        assert_eq!(to_write("Which books are there?", "Soup, Bread"), "Soup, Bread");
        let two = "jon@a.example and mira@b.example";
        assert_eq!(to_write("What are the emails?", two), two);
    }

    #[test]
    fn a_note_goes_along_whole() {
        let legs = |request: &str| legs(request, &|name| ["WebTest", "TextEdit"].contains(&name));
        let note = |app: &str| Some(app.to_owned());
        assert_eq!(
            legs("Create a booking in WebTest from the note in TextEdit"),
            Some(vec![Leg::Copy {
                from: note("TextEdit"),
                app: note("WebTest"),
                step: "Create a booking".into()
            }])
        );
        assert_eq!(
            legs("Change the prices of the rooms in WebTest to the new ones in TextEdit"),
            Some(vec![Leg::Update {
                from: note("TextEdit"),
                app: note("WebTest"),
                what: "price".into()
            }])
        );
    }

    #[test]
    fn answering_is_something_to_do() {
        let is_app = |name: &str| ["WebTest", "TextEdit"].contains(&name);
        let all = legs(
            "Find out when Ada comes, note it in TextEdit and answer her that it is fine",
            &is_app,
        );
        assert_eq!(all.unwrap().len(), 3);
    }

    #[test]
    fn a_list_can_say_what_is_new() {
        let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        let new = [pair("Room 101", "75"), pair("Room 301", "260")];
        assert_eq!(
            pairs("New prices per night: Room 101 is 75, Room 301 is 260."),
            new
        );
        assert_eq!(pairs("Room 101: 75\nRoom 301: 260"), new);
        assert_eq!(pairs("The weather is nice today, and we go out."), []);
    }

    #[test]
    fn knows_more_ways_through_two_apps() {
        let legs = |request: &str| legs(request, &|name| ["WebTest", "TextEdit"].contains(&name)).unwrap();
        let app = |name: &str| Some(name.to_owned());
        assert_eq!(
            legs("See in TextEdit which court is closed and close it in WebTest"),
            [
                Leg::Look {
                    app: app("TextEdit"),
                    question: "Which court is closed?".into()
                },
                Leg::Do {
                    app: app("WebTest"),
                    what: "close it".into()
                },
            ]
        );
        assert_eq!(
            legs("Copy the message from Nora into TextEdit"),
            [
                Leg::Look {
                    app: None,
                    question: "What is the message from Nora?".into()
                },
                Leg::Write { app: app("TextEdit") },
            ]
        );
        assert_eq!(
            legs("Write the phone numbers of the Juniors into TextEdit"),
            [
                Leg::Gather {
                    app: None,
                    things: "Juniors".into(),
                    what: "the phone number".into()
                },
                Leg::Write { app: app("TextEdit") },
            ]
        );
        assert_eq!(
            legs("Remove all members that are named in TextEdit from the club in WebTest"),
            [Leg::Each {
                from: app("TextEdit"),
                things: "members".into(),
                app: app("WebTest"),
                step: "Remove {} from the club".into(),
            }]
        );
    }
}
