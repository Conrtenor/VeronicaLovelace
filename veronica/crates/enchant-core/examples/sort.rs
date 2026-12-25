//! Shows how requests are sorted: one on each line of the input.

use enchant_core::models::sorter::{Part, sort};

fn main() {
    for line in std::io::stdin().lines().map_while(Result::ok) {
        let parts = sort(&line);
        let kinds: Vec<&str> = parts
            .iter()
            .map(|part| if let Part::Ask(_) = part { "ask" } else { "do" })
            .collect();
        println!("{}\t{line}", kinds.join("+"));
    }
}
