//! `veronica page`: prints the whole page of the front window as text, the way questions are answered from it.

use crate::body::controls::{self, App};
use std::time::Instant;

/// Only in windows with those titles, if there are any.
pub fn page(only: &[&str]) -> Result<(), String> {
    controls::allowed()?;
    let app = App::front()?;
    if !only.is_empty() && !only.contains(&app.view.window.as_str()) {
        return Err(format!("I may only read: {}.", only.join(", ")));
    }
    let begun = Instant::now();
    let page = app.page();
    let took = begun.elapsed().as_millis();
    println!("{}", page.text());
    eprintln!("{} lines in {took} ms", page.lines.len());
    Ok(())
}
