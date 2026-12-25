//! Not getting in the person's way while they use their own mouse.

use std::time::Duration;

/// Is this a good moment to borrow the mouse? Not while a button is held, and preferably after a
/// short pause. It does not wait for a pause forever.
pub fn good_moment(since_input: Duration, button_down: bool, waited: Duration) -> bool {
    !button_down && (since_input >= Duration::from_millis(300) || waited >= Duration::from_secs(2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_a_pause_but_not_forever() {
        let ms = Duration::from_millis;
        assert!(good_moment(ms(300), false, ms(0)));
        assert!(!good_moment(ms(100), false, ms(0)));
        assert!(good_moment(ms(100), false, ms(2000)));
        assert!(
            !good_moment(ms(9000), true, ms(9000)),
            "never while they hold a button"
        );
    }
}
