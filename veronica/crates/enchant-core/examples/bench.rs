//! How often does the model pick the right thing from a list of names, and how fast?
//!
//!     cargo run --release --example bench            the screens for tuning
//!     cargo run --release --example bench -- all     also the ones held back
//!     cargo run --release --example bench -- menus       commands in one closed menu
//!     cargo run --release --example bench -- all-menus   all commands of an app
//!     cargo run --release --example bench -- details     requests with several details
//!     cargo run --release --example bench -- leads       what leads to an answer (leads-blind: held back)

use enchant_core::models::form::{self, Detail};
use enchant_core::models::matcher::{self, SUBMENU};
use enchant_core::models::picker::{self, Choice, Pick};
use enchant_core::models::server::LlamaServer;
use enchant_core::models::splitter::{Step, simple};
use enchant_core::safety::control::Control;
use enchant_core::view::{Item, View};
use std::collections::{HashMap, HashSet};
use std::time::Instant;

struct Screen {
    view: View,
    held_back: bool,
    asks: Vec<(String, Vec<String>)>,
    /// What there is in its lists, if that is known.
    lists: HashMap<String, Vec<Item>>,
}

fn screens(text: &str) -> Vec<Screen> {
    let mut screens: Vec<Screen> = vec![];
    for line in text.lines() {
        if let Some(head) = line.strip_prefix("== ") {
            let mut parts = head.split(" | ").map(str::to_owned);
            let mut next = || parts.next().unwrap_or_default();
            let view = View {
                app_name: next(),
                app_id: next(),
                window: next(),
                ..View::default()
            };
            screens.push(Screen {
                view,
                held_back: next() == "held back",
                asks: vec![],
                lists: HashMap::new(),
            });
            continue;
        }
        let Some(screen) = screens.last_mut() else {
            continue;
        };
        let items = &mut screen.view.items;
        if let Some(ask) = line.strip_prefix("? ") {
            let (request, answers) = ask.split_once(" => ").expect("a request needs an answer");
            // Names can hold commas, so another answer starts with a verb.
            let mut wanted: Vec<String> = vec![];
            for part in answers.split(", ") {
                let verb = part.split(' ').next().unwrap_or_default();
                match wanted.last_mut() {
                    Some(last) if !["already", "click", "open", "select", "type", "look"].contains(&verb) => {
                        *last = format!("{last}, {part}");
                    }
                    _ => wanted.push(part.to_owned()),
                }
            }
            screen.asks.push((request.to_owned(), wanted));
        } else if let Some((menu, names)) = line.strip_prefix("in ").and_then(|rest| rest.split_once(": ")) {
            let whole = |name| item(&format!("{menu}{SUBMENU}{name}"), "menu item");
            items.extend(names.split("; ").map(whole));
        } else if let Some(menus) = line.strip_prefix("menus: ") {
            items.extend(menus.split(", ").map(|m| item(m, "menu")));
        } else if let Some((list, inside)) = line.strip_prefix("popup: ").and_then(|l| l.split_once(" [")) {
            let choices = inside.trim_end_matches(']').split("; ");
            let list = item(list, "popup");
            let label = matcher::label(&list).to_owned();
            screen
                .lists
                .insert(label, choices.map(|name| item(name, "option")).collect());
            items.push(list);
        } else if let Some((kind, name)) = line.split_once(": ") {
            // "around button: Share" is a button of the browser, not of the page.
            let inner = kind.strip_prefix("around ");
            let mut item = item(name, inner.unwrap_or(kind));
            item.around = inner.is_some();
            items.push(item);
        }
    }
    screens
}

fn item(name: &str, kind: &str) -> Item {
    Item {
        name: name.into(),
        kind: kind.into(),
        ..Item::default()
    }
}

/// Writes a pick the way the list of right answers does.
fn show(pick: &Pick, view: &View) -> String {
    let name = |i: usize| {
        let name = &view.items[i].name;
        let same = view.items[..i]
            .iter()
            .filter(|other| other.name == *name && other.kind == view.items[i].kind);
        match same.count() {
            0 => name.clone(),
            n => format!("{name}@{}", n + 1),
        }
    };
    match pick {
        Pick::Click(i) if ["file", "folder", "app"].contains(&view.items[*i].kind.as_str()) => {
            format!("select {}", name(*i))
        }
        Pick::Click(i) => format!("click {}", name(*i)),
        Pick::Open(i) => format!("open {}", name(*i)),
        Pick::Type(i, text) => format!("type {} = {text}", name(*i)),
        Pick::Already(i) => format!("already {}", name(*i)),
        Pick::Look => "look".into(),
    }
}

/// Plays requests with several details, up to the choice in every list.
/// With RAW set, it shows what the model says before any rule.
struct Loud<A>(A);

impl<A: picker::Ask> picker::Ask for Loud<A> {
    type Error = A::Error;
    fn answer(&mut self, prompt: &str, grammar: &str) -> Result<(String, f64), A::Error> {
        self.0.answer(prompt, grammar)
    }
    fn lines(&mut self, prompt: &str, grammar: &str) -> Result<Vec<(String, f64)>, A::Error> {
        let begun = Instant::now();
        let lines = self.0.lines(prompt, grammar)?;
        if std::env::var("RAW").is_ok() {
            print!("~ {} ms", begun.elapsed().as_millis());
            for (line, likely) in &lines {
                print!("  {line} {likely:.2}");
            }
            println!();
        }
        Ok(lines)
    }
    fn sure(&mut self, prompt: &str) -> Result<f64, A::Error> {
        let begun = Instant::now();
        let sure = self.0.sure(prompt)?;
        if std::env::var("RAW").is_ok() {
            let asked = prompt.rsplit("Picked: ").next().unwrap_or_default();
            let asked = asked.split("<|").next().unwrap_or_default();
            println!("~     {} ms {sure:.2} {asked}", begun.elapsed().as_millis());
        }
        Ok(sure)
    }
}

fn several(screens: &[Screen], model: &LlamaServer, control: &Control, task: u64) {
    let mut times = vec![];
    // Right, handled as one thing although there are several, wrong. And of the others, how many
    // would have done several things.
    let mut score = [[0; 3]; 2];
    let mut too_many = 0;
    let mut single = 0;
    for screen in screens {
        for (request, wanted) in &screen.asks {
            let begun = Instant::now();
            let view = &screen.view;
            let mut found = form::Form::default();
            if form::has_several(view, request) && matcher::named(view, request).is_none() {
                let mut ask = Loud(model.filling(control, task));
                found = form::fill(view, request, &mut ask).expect("no model");
                times.push(begun.elapsed().as_millis());
            }
            let show = |detail: &Detail| {
                let name = matcher::label(&detail.item);
                let text = detail.text.as_deref().unwrap_or_default();
                match detail.item.kind.as_str() {
                    "field" => return format!("type {name} = {text}"),
                    "popup" => {}
                    _ => return format!("click {}", detail.item.name),
                }
                let inside = View {
                    window: name.into(),
                    items: screen.lists.get(name).cloned().unwrap_or_default(),
                    ..view.clone()
                };
                if let Some(i) = form::choice(&inside.items, name, text) {
                    return format!("click {} > {}", detail.item.name, inside.items[i].name);
                }
                let choice = picker::decide(&inside, text, &mut model.for_picking(&inside, control, task));
                let chosen = match choice.expect("no model").pick {
                    Pick::Click(i) => inside.items[i].name.clone(),
                    _ => format!("nothing like {text}"),
                };
                format!("click {} > {chosen}", detail.item.name)
            };
            let got: HashSet<String> = found.details.iter().map(|it| show(it).to_lowercase()).collect();
            let answers = wanted.iter().flat_map(|answer| answer.split(" | "));
            let answers: Vec<HashSet<String>> = answers
                .map(|answer| answer.split(" + ").map(str::to_lowercase).collect())
                .collect();
            if answers.iter().all(|answer| answer.len() == 1) {
                single += 1;
                if got.len() > 1 {
                    too_many += 1;
                    println!("TOO MANY for {request}\n         {got:?}");
                }
                continue;
            }
            let result = match got.len() {
                _ if answers.contains(&got) && found.left.is_empty() => 0,
                0 | 1 => 1,
                _ => 2,
            };
            score[usize::from(screen.held_back)][result] += 1;
            if result > 0 || std::env::var("SHOW").is_ok() {
                let kind = ["right ", "as one", "WRONG "][result];
                println!(
                    "{kind} {request}\n         {got:?}, no place for {:?}",
                    found.left
                );
            }
        }
    }
    times.sort();
    for (name, [right, one, wrong]) in ["tuning", "held back"].iter().zip(score) {
        let total = right + one + wrong;
        println!(
            "{name}: {right} of {total} with several details right, {one} handled as one, {wrong} wrong"
        );
    }
    println!("{too_many} of {single} with one thing would have done several");
    let middle = times.get(times.len() / 2).unwrap_or(&0);
    let slowest = times.last().unwrap_or(&0);
    println!(
        "{} questions, middle {middle} ms, slowest {slowest} ms",
        times.len()
    );
}

fn main() {
    let all = std::env::args().any(|a| a == "all");
    let asked = |file: &&str| std::env::args().any(|a| a == *file);
    let file = ["menus", "all-menus", "details", "leads-blind", "leads"]
        .into_iter()
        .find(asked)
        .unwrap_or("pick");
    let file = format!("{}/../../bench/{file}.txt", env!("CARGO_MANIFEST_DIR"));
    let file = std::env::args().find(|a| a.ends_with(".txt")).unwrap_or(file);
    let text = std::fs::read_to_string(&file).expect(&file);
    let model =
        LlamaServer::new(std::env::var("PORT").map_or(18080, |port| port.parse().expect("PORT is a number")));
    let control = Control::new();
    let task = control.start();
    if std::env::args().any(|a| a == "details") {
        return several(&screens(&text), &model, &control, task);
    }
    let leads = file.contains("leads");
    let mut times = vec![];
    // Right, missed (gave up on something that is there), wrong (would act on the wrong thing).
    let mut score = [[0; 3]; 2];
    for screen in screens(&text).iter().filter(|s| all || !s.held_back) {
        let view = &screen.view;
        model
            .read(view, &control, task)
            .expect("the model is not running");
        for (request, wanted) in &screen.asks {
            // The same words as in the app.
            let request = match simple(request, &|_| false).swap_remove(0) {
                Step::Do(what) => what,
                _ => request.clone(),
            };
            let request = request.as_str();
            let begun = Instant::now();
            let mut ask = model.for_picking(view, &control, task);
            let choice = if leads {
                let pick = picker::leads_to(view, request, &mut ask);
                pick.map(|pick| Choice {
                    said: pick
                        .as_ref()
                        .and_then(Pick::item)
                        .map_or("none".into(), |i| view.items[i].name.clone()),
                    pick: pick.unwrap_or(Pick::Look),
                    sure: 1.0,
                    maybe: None,
                    guess: None,
                })
            } else {
                picker::decide(view, request, &mut ask)
            };
            times.push(begun.elapsed().as_millis());
            let choice = choice.expect("the model stopped");
            let got = show(&choice.pick, view);
            let result = if wanted.contains(&got) {
                0
            } else if got == "look" {
                1
            } else {
                2
            };
            score[usize::from(screen.held_back)][result] += 1;
            let show_all = std::env::var("SHOW").is_ok();
            if result > 0 || show_all {
                let kind = ["right ", "missed", "WRONG "][result];
                println!(
                    "{kind} {:14} {request}
         said {}, {:.2} sure",
                    view.window, choice.said, choice.sure
                );
            }
        }
    }
    times.sort();
    for (name, [right, missed, wrong]) in ["tuning", "held back"].iter().zip(score) {
        let total = right + missed + wrong;
        if total > 0 {
            println!("{name}: {right} of {total} right, {missed} missed, {wrong} wrong");
        }
    }
    let by_name = times.iter().filter(|time| **time == 0).count();
    println!(
        "middle {} ms, slowest {} ms, and {by_name} of {} needed no model",
        times[times.len() / 2],
        times[times.len() - 1],
        times.len()
    );
}
