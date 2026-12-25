//! Carries out long tasks in the made-up apps of `bench/long`, without a screen. `sim.js` starts it with the reader as
//! its argument and sends one request on a line. After that every line is an answer to what this asks for: {"see": true},
//! {"press": id} or {"write": id, "text"}. {"done": "..."} ends a task.

use enchant_core::models::calendar::Day;
use enchant_core::models::picker::Ask;
use enchant_core::models::planner;
use enchant_core::models::reader::Reader;
use enchant_core::models::server::{LlamaServer, LongTask};
use enchant_core::safety::control::Control;
use enchant_core::task::agent::Outcome;
use enchant_core::task::long::{Helper, Lesson, Row, Sight, Thing, World, carry_out};
use serde_json::{Value, json};
use std::path::Path;

struct Pipe<'a>(LongTask<'a>);

fn ask(what: &Value) -> Result<Value, Outcome> {
    println!("{what}");
    let mut line = String::new();
    let read = std::io::stdin().read_line(&mut line);
    read.ok()
        .and_then(|_| serde_json::from_str(&line).ok())
        .ok_or(Outcome::Stopped)
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().into()
}

impl World for Pipe<'_> {
    fn see(&mut self) -> Result<Sight, Outcome> {
        let seen = ask(&json!({"see": true}))?;
        let id = |value: &Value| value.as_u64().unwrap_or_default() as usize;
        let all = |value: &Value| value.as_array().cloned().unwrap_or_default();
        let row = |row: &Value| {
            let (shown, ids) = (
                text(&row["raw"]),
                all(&row["ids"]).iter().map(id).collect::<Vec<_>>(),
            );
            if row["nav"] == true {
                Row::around(&shown, &ids)
            } else {
                Row::new(&shown, &ids)
            }
        };
        let thing = |thing: &Value| Thing {
            id: id(&thing["id"]),
            kind: text(&thing["kind"]),
            name: text(&thing["name"]),
            value: text(&thing["value"]),
            options: all(&thing["options"]).iter().map(text).collect(),
            on: thing["on"] == true,
            // On the Mac a field for any text has no format.
            format: Some(text(&thing["type"]))
                .filter(|format| format != "text")
                .unwrap_or_default(),
            alone: thing["kind"] == "list" && text(&thing["n"]).is_empty(),
        };
        let rows = all(&seen["rows"]).iter().map(row).collect();
        Ok(Sight::new(rows, all(&seen["things"]).iter().map(thing).collect()))
    }
    fn press(&mut self, id: usize) -> Result<(), Outcome> {
        ask(&json!({"press": id})).map(drop)
    }
    fn write(&mut self, id: usize, text: &str) -> Result<(), Outcome> {
        ask(&json!({"write": id, "text": text})).map(drop)
    }
    fn tell(&mut self, doing: &str) {
        eprintln!("    {doing}");
    }
    fn sure(&mut self, doing: &str, why: &str) -> Result<(), Outcome> {
        eprintln!("    ASKS: {doing}? {why}");
        // Nobody is there to answer. With ASK=no it counts as a no.
        match std::env::var("ASK").as_deref() {
            Ok("no") => Err(Outcome::Declined(doing.into())),
            _ => Ok(()),
        }
    }
}

impl Helper for Pipe<'_> {
    fn say(&mut self, lesson: Lesson, prompt: &str, grammar: &str) -> Result<String, Outcome> {
        self.0.say(lesson, prompt, grammar)
    }
    fn likely(&mut self, lesson: Lesson, prompt: &str) -> Result<f64, Outcome> {
        self.0.likely(lesson, prompt)
    }
    fn read(&mut self, question: &str, page: &str, today: Day) -> Result<Option<String>, Outcome> {
        self.0.read(question, page, today)
    }
    fn things(&mut self, asked: &str, page: &str) -> Result<Vec<String>, Outcome> {
        self.0.things(asked, page)
    }
}

/// Some models write their thoughts first, unless the answer begins with none.
struct Plain<A>(A, bool);
impl<A: Ask> Ask for Plain<A> {
    type Error = A::Error;
    fn answer(&mut self, prompt: &str, grammar: &str) -> Result<(String, f64), A::Error> {
        let none = if self.1 { "<think>\n\n</think>\n\n" } else { "" };
        self.0.answer(&format!("{prompt}{none}"), grammar)
    }
    fn sure(&mut self, prompt: &str) -> Result<f64, A::Error> {
        self.0.sure(prompt)
    }
}

fn main() {
    let reader = std::env::args().nth(1).expect("the program of the reader");
    let reader = Reader::start(Path::new(&reader)).expect("the reader starts");
    // Another model can answer on another port, to compare them.
    let port = std::env::var("PORT").ok().and_then(|port| port.parse().ok());
    let port = port.unwrap_or(18080);
    let (mut server, control) = (LlamaServer::new(port).with_reader(Some(reader)), Control::new());
    // One model can write the plans, and another do the rest.
    let plans = std::env::var("PLAN_PORT").ok().and_then(|port| port.parse().ok());
    let planner_model = LlamaServer::new(plans.unwrap_or(port));
    let is_plain = std::env::var("PLAIN").is_ok();
    let today = Day {
        year: 2027,
        month: 1,
        day: 4,
    };
    let mut request = String::new();
    while std::io::stdin()
        .read_line(&mut request)
        .is_ok_and(|read| read > 0)
    {
        let epoch = control.start();
        let plan = planner::plan(
            request.trim(),
            &mut Plain(planner_model.planning(&control, epoch), is_plain),
        );
        let outcome = plan.map_err(Outcome::from).and_then(|plan| {
            eprintln!("    {plan:?}");
            carry_out(
                request.trim(),
                &plan,
                &mut Pipe(LongTask {
                    server: &mut server,
                    control: &control,
                    epoch,
                }),
                today,
            )
        });
        let said = match outcome.unwrap_or_else(|end| end) {
            Outcome::Answer(answer) => answer,
            other => format!("{other:?}"),
        };
        println!("{}", json!({"done": said}));
        request.clear();
    }
}
