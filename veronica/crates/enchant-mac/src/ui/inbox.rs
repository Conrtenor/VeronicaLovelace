//! What you pressed or said, until the main thread gets to it.

use super::ears::{CHOICES, Choice, Language};
use enchant_core::hearing::{Heard, Request};
use enchant_core::safety::policy::Mode;
use objc2::rc::Retained;
use objc2::runtime::NSObject;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::NSMenuItem;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::VecDeque;

#[derive(Debug, Clone, PartialEq)]
pub enum Press {
    /// Show the bar, or hide it again.
    Open,
    /// The same with a shortcut that has Enter in it.
    Enter,
    /// Return in the bar.
    Submit,
    /// Escape in the bar.
    Close,
    /// Not this one. It goes on listening if it should.
    Rest,
    /// You told it to stop listening.
    Sleep,
    /// It has read out what it had to say.
    Said,
    Stop,
    Mode(Mode),
    /// Turns one way of listening on or off.
    Listen(Choice),
    /// The languages that macOS can understand.
    Languages(Vec<Language>),
    /// Turns the language at this place on or off.
    Speak(usize),
    /// This one could not be downloaded.
    NotFetched(String),
    /// You said something. At the end of a sentence with its sound.
    Heard(Heard, Option<String>),
    /// A better model heard the sentence with this number again. Without a request there was nothing in it. The last one is for
    /// the log: what each of them heard.
    Understood(u64, Option<Request>, Value),
    /// You said yes or no to the question next to the pointer.
    Answered(bool),
    /// The microphone is on.
    Listens {
        /// What this Mac plays itself does not count.
        filtered: bool,
    },
    /// It cannot listen, and why.
    Deaf(String),
    Quit,
}

impl Press {
    /// Enter sends what you wrote in the bar. Without a new text it only shows or hides the bar.
    pub fn meaning(self, has_new_text: bool) -> Self {
        match self {
            Self::Enter if has_new_text => Self::Submit,
            Self::Enter => Self::Open,
            other => other,
        }
    }
}

thread_local! {
    static INBOX: RefCell<VecDeque<Press>> = const { RefCell::new(VecDeque::new()) };
}

/// Only the main thread hears about what you press.
pub fn put(press: Press) {
    INBOX.with_borrow_mut(|inbox| inbox.push_back(press));
}

pub fn take() -> Option<Press> {
    INBOX.with_borrow_mut(VecDeque::pop_front)
}

pub fn is_empty() -> bool {
    INBOX.with_borrow(VecDeque::is_empty)
}

/// From the most careful to the least. The position is the tag of the menu item.
pub const MODES: [(Mode, &str); 3] = [
    (Mode::Ask, "Ask before everything"),
    (Mode::Auto, "Ask before serious things"),
    (Mode::Full, "Never ask"),
];

/// The mode that a menu item stands for. Anything unknown is the most careful one.
fn mode_of(tag: isize) -> Mode {
    let place = usize::try_from(tag).unwrap_or(0);
    MODES.get(place).map_or(Mode::Ask, |(mode, _)| *mode)
}

define_class!(
    // SAFETY: NSObject may be subclassed freely, and this has no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "VeronicaButtons"]
    /// Where buttons and menu items send their clicks.
    pub struct Buttons;

    /// SAFETY: actions take the thing that was clicked and return nothing.
    impl Buttons {
        #[unsafe(method(open:))]
        fn open(&self, _: &NSObject) {
            put(Press::Open);
        }
        #[unsafe(method(stop:))]
        fn stop(&self, _: &NSObject) {
            put(Press::Stop);
        }
        #[unsafe(method(quit:))]
        fn quit(&self, _: &NSObject) {
            put(Press::Quit);
        }
        #[unsafe(method(mode:))]
        fn mode(&self, item: &NSMenuItem) {
            put(Press::Mode(mode_of(item.tag())));
        }
        #[unsafe(method(listen:))]
        fn listen(&self, item: &NSMenuItem) {
            let place = usize::try_from(item.tag()).ok();
            if let Some((choice, _)) = place.and_then(|place| CHOICES.get(place)) {
                put(Press::Listen(*choice));
            }
        }
        #[unsafe(method(speak:))]
        fn speak(&self, item: &NSMenuItem) {
            if let Ok(place) = usize::try_from(item.tag()) {
                put(Press::Speak(place));
            }
        }
    }
);

impl Buttons {
    pub fn new(main: MainThreadMarker) -> Retained<Self> {
        // SAFETY: the plain `init` of NSObject.
        unsafe { msg_send![Self::alloc(main), init] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_mode_is_the_most_careful_one() {
        assert_eq!([0, 1, 2].map(mode_of), [Mode::Ask, Mode::Auto, Mode::Full]);
        assert_eq!([-1, 3].map(mode_of), [Mode::Ask, Mode::Ask]);
    }

    #[test]
    fn fn_enter_sends_what_you_typed() {
        assert_eq!(Press::Enter.meaning(true), Press::Submit);
        assert_eq!(
            Press::Enter.meaning(false),
            Press::Open,
            "that opens the bar, or closes it again"
        );
        assert_eq!(
            Press::Open.meaning(true),
            Press::Open,
            "the other shortcut only opens and closes"
        );
        assert_eq!(Press::Stop.meaning(true), Press::Stop);
    }

    #[test]
    fn presses_come_out_in_order() {
        put(Press::Open);
        put(Press::Stop);
        assert!(!is_empty());
        assert_eq!(
            (take(), take(), take()),
            (Some(Press::Open), Some(Press::Stop), None)
        );
    }
}
