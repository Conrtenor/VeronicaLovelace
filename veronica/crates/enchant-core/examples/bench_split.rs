//! How often is a request split into the right steps, and how fast?
//!
//!     cargo run --release --example bench_split            the requests for tuning
//!     cargo run --release --example bench_split -- all     also the ones held back

use enchant_core::models::server::LlamaServer;
use enchant_core::models::splitter::{Step, split};
use enchant_core::safety::control::Control;
use std::time::Instant;

const APPS: &[&str] = &[
    "calculator",
    "chess",
    "finder",
    "mail",
    "music",
    "notes",
    "photos",
    "safari",
    "textedit",
];

fn show(step: &Step) -> String {
    match step {
        Step::Do(what) => format!("do {what}"),
        Step::App(app) => format!("app {app}"),
        Step::Leave { app, how, .. } => format!("{how:?} {app}"),
        Step::Site(site) => format!("site {site}"),
        Step::Message(request) => format!("message {request}"),
        Step::Go(place) => format!("site {place}"),
        // Without anything like that on the screen, it is the app.
        Step::Spot { app: Some(app), .. } => format!("app {app}"),
        Step::Spot { said, .. } => format!("do {said}"),
        Step::Press(key) => format!("press {key}"),
        Step::Submit => "press return".into(),
        Step::Scroll(said) => said.to_lowercase(),
    }
}

/// The same kind of step, with all the words that matter.
fn fits(step: &str, wanted: &str) -> bool {
    let step = step.to_lowercase();
    let mut words = wanted.split_whitespace();
    step.split(' ').next() == words.next() && words.all(|word| step.contains(word))
}

fn main() {
    let all = std::env::args().any(|a| a == "all");
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../bench/split.txt");
    let text = std::fs::read_to_string(file).expect("bench/split.txt");
    let (tuning, held_back) = text
        .split_once("\n== held back\n")
        .expect("a part that is held back");
    let model =
        LlamaServer::new(std::env::var("PORT").map_or(18080, |port| port.parse().expect("PORT is a number")));
    let control = Control::new();
    let task = control.start();
    let is_app = |name: &str| APPS.contains(&name.to_lowercase().as_str());
    // The first question also reads the examples.
    split("one and two", &is_app, &mut model.splitting(&control, task)).expect("the model is not running");

    let mut times = vec![];
    for (name, part) in [
        ("tuning", tuning),
        ("held back", if all { held_back } else { "" }),
    ] {
        let (mut right, mut count) = (0, 0);
        for (request, wanted) in part.lines().filter_map(|line| line.split_once(" => ")) {
            if request.starts_with('"') {
                continue; // the explanation at the top
            }
            let begun = Instant::now();
            let steps =
                split(request, &is_app, &mut model.splitting(&control, task)).expect("the model stopped");
            times.push(begun.elapsed().as_millis());
            let got: Vec<String> = steps.iter().map(show).collect();
            let wanted: Vec<&str> = wanted.split(" | ").collect();
            count += 1;
            if got.len() == wanted.len() && got.iter().zip(&wanted).all(|(g, w)| fits(g, w)) {
                right += 1;
            } else {
                println!("{request}\n         {}", got.join(" | "));
            }
        }
        if count > 0 {
            println!("{name}: {right} of {count} right");
        }
    }
    times.sort();
    println!(
        "middle {} ms, slowest {} ms",
        times[times.len() / 2],
        times[times.len() - 1]
    );
}
