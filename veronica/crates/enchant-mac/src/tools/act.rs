//! `veronica do`: carries out requests in the front app, one after the other.

use crate::MODEL_PORT;
use crate::body::controls;
use crate::body::mac::MacBody;
use crate::ui;
use enchant_core::models::reader::Reader;
use enchant_core::models::server::LlamaServer;
use enchant_core::safety::control::Control;
use enchant_core::safety::policy::{Mode, Policy};
use enchant_core::task::agent::{Outcome, run_task};
use enchant_core::task::journal::Journal;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

/// With `only` it refuses to work anywhere but in windows with those titles.
pub fn act(requests: &[&str], mode: Mode, only: &[&str]) -> Result<(), String> {
    controls::allowed()?;
    let mut model = model();
    if !model.ready() {
        return Err("The local model is not running. Start it with scripts/serve-model.sh".into());
    }
    let mut journal = open_log()?;
    let (control, policy) = (Control::new(), Mutex::new(Policy::new(mode)));

    ui::run(&control, |ui| {
        for request in requests {
            let mut body = MacBody::new(ui.also(), only.iter().map(|title| (*title).to_owned()).collect());
            let begun = Instant::now();
            let outcome = run_task(
                request,
                &mut model,
                &mut body,
                &mut ui.also(),
                &policy,
                &control,
                control.start(),
                &mut journal,
            );
            println!(
                "{} ms  {request}\n        {outcome:?}",
                begun.elapsed().as_millis()
            );
            // What comes next may depend on it.
            if !matches!(outcome, Outcome::Done(_) | Outcome::Answer(_)) {
                break;
            }
        }
    })
}

/// Everything Veronica does is written down here.
pub fn open_log() -> Result<Journal, String> {
    Journal::open(&own_file("log.jsonl")?).map_err(|e| format!("the log could not be opened: {e}"))
}

/// The program that answers questions. It lies beside this one. Without it the other model does that.
fn reader() -> Option<Reader> {
    let own = std::env::current_exe().ok()?;
    Reader::start(&own.with_file_name("veronica-reader")).ok()
}

/// Veronica's model, and the one who reads. It still knows the icons from last time, if that file can be used.
pub fn model() -> LlamaServer {
    let remembering = |file: PathBuf| {
        LlamaServer::new(MODEL_PORT)
            .remembering(&file)
            .map_err(|e| e.to_string())
    };
    own_file("icons.jsonl")
        .and_then(remembering)
        .unwrap_or_else(|why| {
            eprintln!("Icons will be forgotten when Veronica ends: {why}");
            LlamaServer::new(MODEL_PORT)
        })
        .with_reader(reader())
}

fn own_file(name: &str) -> Result<PathBuf, String> {
    let home = std::env::home_dir().ok_or("your home folder was not found")?;
    Ok(home.join("Library/Application Support/Veronica").join(name))
}
