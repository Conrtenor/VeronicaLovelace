//! Whether the assistant may act right now.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};

/// Shared between the task, the stop button and the stop shortcut.
///
/// Every task gets its own number. An action is allowed only while its own
/// task is the running one, so nothing left over from a stopped task can act.
#[derive(Clone, Default)]
pub struct Control(Arc<Tasks>);

#[derive(Default)]
struct Tasks {
    started: AtomicU64,
    /// 0 when nothing is running.
    running: AtomicU64,
}

impl Control {
    pub fn new() -> Self {
        Self::default()
    }

    /// Begins a task and returns its number.
    pub fn start(&self) -> u64 {
        let epoch = self.0.started.fetch_add(1, SeqCst) + 1;
        self.0.running.store(epoch, SeqCst);
        epoch
    }

    pub fn stop(&self) {
        self.0.running.store(0, SeqCst);
    }

    pub fn running(&self) -> bool {
        self.0.running.load(SeqCst) != 0
    }

    pub fn allows(&self, epoch: u64) -> bool {
        epoch != 0 && self.0.running.load(SeqCst) == epoch
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_the_running_task() {
        let c = Control::new();
        let task = c.start();
        assert!(c.running() && c.allows(task));
    }

    #[test]
    fn stop_refuses_it() {
        let c = Control::new();
        let task = c.start();
        assert!(c.allows(task));
        c.stop();
        assert!(!c.running() && !c.allows(task));
    }

    #[test]
    fn old_task_is_refused_after_a_new_start() {
        let c = Control::new();
        let old = c.start();
        c.stop();
        let new = c.start();
        assert!(c.allows(new) && !c.allows(old));
    }

    #[test]
    fn stop_when_idle_does_nothing() {
        let c = Control::new();
        c.stop();
        assert!(!c.running());
        let task = c.start();
        assert!(c.allows(task));
    }

    #[test]
    fn clones_share_state() {
        let c = Control::new();
        let button = c.clone();
        let task = c.start();
        assert!(button.allows(task));
        button.stop();
        assert!(!c.allows(task));
    }

    #[test]
    fn nothing_is_allowed_before_a_task_starts() {
        let c = Control::new();
        assert!((0..3).all(|epoch| !c.allows(epoch)));
        assert!(c.allows(c.start()));
    }
}
