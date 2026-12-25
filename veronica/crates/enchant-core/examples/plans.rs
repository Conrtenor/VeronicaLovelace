//! Prints the plan for every request that comes in, one on each line, and how long it took. Needs `scripts/serve-model.sh`.
//! `PORT` asks another model. `PLAIN=1` tells that one not to think first.

use enchant_core::models::picker::Ask;
use enchant_core::models::planner;
use enchant_core::models::server::LlamaServer;
use enchant_core::safety::control::Control;
use std::time::Instant;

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
    let port = std::env::var("PORT").ok().and_then(|port| port.parse().ok());
    let (model, control) = (LlamaServer::new(port.unwrap_or(18080)), Control::new());
    let is_plain = std::env::var("PLAIN").is_ok();
    let task = control.start();
    for request in std::io::stdin().lines().map_while(Result::ok) {
        let begun = Instant::now();
        let plan = planner::plan(&request, &mut Plain(model.planning(&control, task), is_plain));
        println!("# {request}\n{plan:?}\n{} ms", begun.elapsed().as_millis());
        if let Ok(plan) = plan {
            println!("lost: {:?}", planner::forgotten(&request, &plan));
        }
    }
}
