//! How often is a question about a page answered correctly, and how fast? Needs the built app and the model server.
//!
//!     cargo run --release --example bench_questions                        the questions for tuning
//!     cargo run --release --example bench_questions -- questions-blind     those written before the first run
//!     … second                                                             only ask the model that picks things
//!     … all                                                                show everything that was said
//!     … long                                                               every page is in the middle of a long one

use enchant_core::models::answerer::{self, Who};
use enchant_core::models::page::{Line, Page};
use enchant_core::models::reader::Reader;
use enchant_core::models::server::{LlamaServer, ModelError};
use enchant_core::safety::control::Control;
use enchant_core::task::agent::Mind;
use enchant_core::view::Rect;
use std::path::Path;
use std::time::Instant;

struct Question {
    page: usize,
    asks: String,
    needs: Vec<String>,
    never: Vec<String>,
}

fn read(text: &str) -> (Vec<Page>, Vec<Question>) {
    let (mut pages, mut questions): (Vec<Page>, Vec<Question>) = (vec![], vec![]);
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("== ") {
            pages.push(Page {
                window: name.into(),
                ..Page::default()
            });
            continue;
        }
        let Some(page) = pages.len().checked_sub(1) else {
            continue; // What this file is about.
        };
        let last = questions.last_mut().filter(|last| last.page == page);
        match (line.split_once(' '), last) {
            (Some(("?", asks)), _) => questions.push(Question {
                page,
                asks: asks.into(),
                needs: vec![],
                never: vec![],
            }),
            (Some(("+", words)), Some(last)) => last.needs.push(words.into()),
            (Some(("-", words)), Some(last)) => last.never.push(words.into()),
            _ => pages[page].lines.push(Line {
                text: line.into(),
                frame: Rect::default(),
            }),
        }
    }
    (pages, questions)
}

/// This page with the others around it, one after the other.
fn among_others(pages: &[Page], i: usize) -> Page {
    let before = pages.len() / 2;
    let order = (0..pages.len()).map(|n| (i + n + pages.len() - before) % pages.len());
    Page {
        lines: order.flat_map(|n| pages[n].lines.clone()).collect(),
        ..pages[i].clone()
    }
}

fn has(answer: &str, words: &str) -> bool {
    let answer = answer.to_lowercase().replace('’', "'");
    words
        .to_lowercase()
        .split(" | ")
        .any(|word| match word.strip_prefix('=') {
            Some(whole) => answer.split(|c: char| !c.is_alphanumeric()).any(|w| w == whole),
            None => answer.contains(word),
        })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let is_set = |word: &str| args.iter().any(|arg| arg == word);
    let (only_second, show_all) = (is_set("second"), is_set("all"));
    let set = args
        .iter()
        .find(|arg| !["second", "all", "long"].contains(&arg.as_str()));
    let set = set.map_or("questions", |set| set);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = std::fs::read_to_string(root.join(format!("bench/{set}.txt"))).expect("there is no such set");
    let (mut pages, questions) = read(&text);
    if is_set("long") {
        pages = (0..pages.len()).map(|i| among_others(&pages, i)).collect();
    }
    // READER is another one to compare with.
    let program =
        std::env::var("READER").unwrap_or("dist/Veronica.app/Contents/MacOS/veronica-reader".into());
    let reader = Reader::start(&root.join(program)).ok();
    let mut mind = LlamaServer::new(18080).with_reader(reader);
    let control = Control::new();
    let epoch = control.start();
    let (mut right, mut made_up, mut missed, mut helped) = (0, 0, 0, 0);
    let mut times = vec![];
    for question in &questions {
        let begun = Instant::now();
        let mut asked = 0;
        let mut said = vec![];
        let now = "Tuesday, October 6, 2026, 16:20";
        let found = answerer::answer(&pages[question.page], &question.asks, now, &mut |who, prompt| {
            asked += 1;
            if only_second && who == Who::Reader {
                return Err(ModelError::Unreachable);
            }
            let answer = mind.answer_from(who, prompt, &control, epoch);
            said.push(match &answer {
                Ok(answer) => format!("{who:?} {:?}: {}", answer.lines, answer.answer),
                Err(why) => format!("{who:?}: {why:?}"),
            });
            answer
        });
        times.push(begun.elapsed().as_millis());
        helped += usize::from(asked > 1);
        let answer = found.expect("no model answers").map(|answer| answer.text);
        let is_right = match &answer {
            None => question.needs.is_empty(),
            Some(answer) => {
                !question.needs.is_empty()
                    && question.needs.iter().all(|words| has(answer, words))
                    && !question.never.iter().any(|words| has(answer, words))
            }
        };
        right += usize::from(is_right);
        made_up += usize::from(question.needs.is_empty() && answer.is_some());
        missed += usize::from(!question.needs.is_empty() && answer.is_none());
        if !is_right || show_all {
            let (page, mark) = (
                &pages[question.page].window,
                if is_right { "right" } else { "WRONG" },
            );
            println!(
                "{mark}  {page}: {}\n       {}",
                question.asks,
                said.join("\n       ")
            );
        }
    }
    times.sort_unstable();
    println!(
        "{right} of {} right, {made_up} made up, {missed} missed, {helped} times the other model was asked. \
         Middle {} ms, slowest {} ms.",
        questions.len(),
        times[times.len() / 2],
        times[times.len() - 1]
    );
}
