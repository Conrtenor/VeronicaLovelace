//! `veronica test-stop`: does Control+Escape always stop it, and how fast? Acts on nothing.

use crate::body::{controls, input};
use crate::ui;
use enchant_core::safety::control::Control;
use std::thread::sleep;
use std::time::{Duration, Instant};

const TIMES: usize = 20;
const TOO_SLOW: Duration = Duration::from_millis(100);

pub fn test_stop() -> Result<(), String> {
    controls::allowed()?;
    let control = Control::new();
    let mut took = ui::run(&control, |ui| {
        let mut took = vec![];
        for n in 0..TIMES {
            let task = control.start();
            // The pointer is flying for some of them, and nothing happens for others.
            if n % 2 == 0 {
                ui.fly((300.0 + 57.0 * n as f64, 300.0 + 23.0 * n as f64));
            }
            sleep(Duration::from_millis(40 + 37 * (n as u64 * 7 % 11)));
            let pressed = Instant::now();
            input::press_stop()?;
            while control.allows(task) {
                if pressed.elapsed() > Duration::from_secs(1) {
                    return Err(format!("press {} did not stop it", n + 1));
                }
                sleep(Duration::from_micros(200));
            }
            took.push(pressed.elapsed());
        }
        Ok(took)
    })??;
    took.sort();
    let (middle, worst) = (took[TIMES / 2], took[TIMES - 1]);
    println!("stopped {TIMES} of {TIMES} times, middle {middle:.1?}, worst {worst:.1?}");
    if worst > TOO_SLOW {
        Err("That is too slow.".into())
    } else {
        Ok(())
    }
}
