//! The time that a task goes by. In tests it only passes while the task waits, so they end the same way on a slow machine.

#[cfg(not(test))]
pub use std::{thread::sleep, time::Instant};
#[cfg(test)]
pub use tests::{Instant, sleep};

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::time::Duration;

    thread_local! {
        static NOW: Cell<Duration> = const { Cell::new(Duration::ZERO) };
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Instant(Duration);

    impl Instant {
        pub fn now() -> Self {
            Self(NOW.get())
        }
        /// As if that had happened longer ago.
        pub fn before(self, time: Duration) -> Self {
            sleep(time);
            self
        }
        pub fn elapsed(&self) -> Duration {
            NOW.get().saturating_sub(self.0)
        }
    }

    pub fn sleep(time: Duration) {
        NOW.set(NOW.get() + time);
    }

    #[test]
    fn only_waiting_takes_time() {
        let begun = Instant::now();
        std::thread::sleep(Duration::from_millis(3));
        assert_eq!(begun.elapsed(), Duration::ZERO);
        sleep(Duration::from_secs(5));
        assert_eq!(begun.elapsed(), Duration::from_secs(5));
    }
}
