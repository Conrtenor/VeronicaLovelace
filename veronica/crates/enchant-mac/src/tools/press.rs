//! `veronica press`: presses keys in another Veronica that is running, the way you would. For tests.

use crate::body::capture::{self, Wanted};
use crate::body::input;
use enchant_core::action::Point;
use enchant_core::safety::control::Control;
use objc2_app_kit::NSRunningApplication;
use objc2_foundation::ns_string;
use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

/// Someone who types fast.
const KEY: Duration = Duration::from_millis(60);

/// `open`, `stop`, `return`, `escape`, `wait`, `stop-button`, or a text to type.
pub fn press(what: &[&str]) -> Result<(), String> {
    for what in what {
        match *what {
            "open" => input::press_open()?,
            "stop" => input::press_stop()?,
            "wait" => sleep(Duration::from_secs(1)),
            "return" | "escape" => input::press_key(running()?, what)?,
            "stop-button" => {
                let bar = Wanted {
                    app_id: "os.enchant.veronica",
                    title: "Veronica",
                    place: None,
                    only: &[],
                };
                let (_, bar) = capture::window(&bar, 1).map_err(|e| e.to_string())?;
                let control = Control::new();
                let epoch = control.start();
                let (x, y) = (bar.x + bar.width - 54.0, bar.y + bar.height / 2.0);
                input::click(Point { x, y }, 1, &control, epoch)?;
            }
            text => {
                let control = Control::new();
                let (pid, epoch) = (running()?, control.start());
                for letter in text.chars() {
                    input::type_text(pid, &letter.to_string(), &control, epoch)?;
                    sleep(KEY);
                }
            }
        }
        // Leaving right away can lose the press.
        sleep(Duration::from_millis(150));
    }
    Ok(())
}

fn running() -> Result<i32, String> {
    let own = i32::try_from(std::process::id()).unwrap_or(0);
    // While other apps start or quit, macOS sometimes says that an app is not there.
    for _ in 0..10 {
        let all =
            NSRunningApplication::runningApplicationsWithBundleIdentifier(ns_string!("os.enchant.veronica"));
        // A test copy may run beside the person's own Veronica, and that one is not to be touched.
        let is_same = |app: &NSRunningApplication| {
            let path = app.executableURL().and_then(|url| url.path());
            path.is_some_and(|path| {
                std::env::current_exe().is_ok_and(|own| own == Path::new(&path.to_string()))
            })
        };
        let mut others = all.iter().filter(|app| app.processIdentifier() != own);
        if let Some(app) = others.find(|app| is_same(app)) {
            return Ok(app.processIdentifier());
        }
        sleep(Duration::from_millis(20));
    }
    Err("This copy of Veronica is not running.".into())
}
