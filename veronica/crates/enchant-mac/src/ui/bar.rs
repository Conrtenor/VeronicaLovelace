//! What you ask Veronica through: a small black pill above the Dock that is only there while you type. Opening it does
//! not take you out of the app you are in, so Veronica knows which one you mean. What it has to tell you stands in a
//! bubble next to its pointer.

use super::bubble::{Bubble, dress};
use super::inbox::{self, Press};
use super::motion::Spot;
use super::sprites::colour;
use enchant_core::hearing::{TIME_TO_SEND, since_read};
use enchant_core::task::agent::Outcome;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::*;
use objc2_foundation::{
    NSAttributedString, NSMutableAttributedString, NSPoint, NSRange, NSRect, NSSize, NSString, ns_string,
};
use std::time::{Duration, Instant};

const WIDTH: f64 = 320.0;
const HEIGHT: f64 = 40.0;
/// From the Dock, or from the bottom of the screen.
const GAP: f64 = 12.0;
/// Beside the text.
const PADDING: f64 = 18.0;
/// What stands in the empty field.
const TYPE: &str = "What should I do?";
pub const SPEAK: &str = "Listening. You can type too.";
/// What it has read out stays this much longer.
const AFTERWARDS: Duration = Duration::from_millis(800);
/// The key numbers of macOS.
const RETURN: [u16; 2] = [36, 76];
const ESCAPE: u16 = 53;

define_class!(
    // SAFETY: NSPanel may be subclassed, and this has no `Drop`.
    #[unsafe(super(NSPanel, NSWindow, NSResponder, objc2::runtime::NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "VeronicaBar"]
    struct Panel;

    /// SAFETY: overrides a method that takes nothing and returns a yes or no.
    impl Panel {
        /// Windows without a title bar get no key presses unless they ask for them.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            true
        }
    }
);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Shows {
    Nothing,
    /// You are typing. Only now the pill is there.
    Field,
    /// You called it by its name, and what you say next is for it. The keyboard belongs to the app you are in.
    Called,
    /// It listens, and waits for an order.
    Listening,
    /// It does something. Only the pointer shows it.
    Work,
    /// The bubble says how that went, until then.
    Result(Instant),
    /// A text is written, and since then it listens for a "send it".
    Written(Instant),
}

pub struct Bar {
    panel: Retained<Panel>,
    field: Retained<NSTextField>,
    bubble: Bubble,
    shows: Shows,
    /// What was in the field when it opened.
    before: String,
    /// What it understood so far.
    heard: String,
    /// It goes on listening afterwards.
    pub stays: bool,
    /// It is reading out what it shows, so that has to stay.
    pub talks: bool,
}

impl Bar {
    pub fn new(main: MainThreadMarker) -> Self {
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(WIDTH, HEIGHT));
        let panel: Retained<Panel> = unsafe {
            // SAFETY: the usual way to make a panel, on the main thread.
            msg_send![
                Panel::alloc(main),
                initWithContentRect: frame,
                styleMask: NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
                backing: NSBackingStoreType::Buffered,
                defer: false,
            ]
        };
        dress(&panel, HEIGHT / 2.0, main);
        panel.setAnimationBehavior(NSWindowAnimationBehavior::None);

        let field = NSTextField::labelWithString(ns_string!(""), main);
        let font = NSFont::systemFontOfSize(15.0);
        let height = (font.ascender() - font.descender() + font.leading()).ceil() + 2.0;
        field.setFont(Some(&font));
        field.setFrame(NSRect::new(
            NSPoint::new(PADDING, (HEIGHT - height) / 2.0),
            NSSize::new(WIDTH - 2.0 * PADDING, height),
        ));
        field.setTextColor(Some(&NSColor::whiteColor()));
        field.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        field.setUsesSingleLineMode(true);
        field.setEditable(true);
        field.setSelectable(true);
        field.setFocusRingType(NSFocusRingType::None);
        if let Some(cell) = field.cell() {
            cell.setScrollable(true);
        }
        if let Some(view) = panel.contentView() {
            view.addSubview(&field);
        }
        let bar = Self {
            panel,
            field,
            bubble: Bubble::new(main),
            shows: Shows::Nothing,
            before: String::new(),
            heard: String::new(),
            stays: false,
            talks: false,
        };
        bar.hint(TYPE);
        bar
    }

    /// Ready for you to type. What you asked last is still there if that did not work.
    pub fn open(&mut self) {
        self.go(Shows::Field);
        self.before = self.field.stringValue().to_string();
        self.hint(TYPE);
        self.place();
        self.panel.makeKeyAndOrderFront(None);
        self.panel.makeFirstResponder(Some(&self.field));
        // SAFETY: nobody sent this.
        unsafe { self.field.selectText(None) };
    }

    /// Stands in the field while it is empty.
    pub fn hint(&self, text: &str) {
        let hint = hint(text, self.field.font().as_deref());
        self.field.setPlaceholderAttributedString(Some(&hint));
    }

    /// You said its name.
    pub fn call(&mut self) {
        self.go(Shows::Called);
    }

    /// Only listens from now on.
    pub fn listen(&mut self) {
        self.go(Shows::Listening);
    }

    /// Goes on listening, or closes.
    pub fn rest(&mut self) {
        if self.stays { self.listen() } else { self.close() }
    }

    pub fn close(&mut self) {
        self.go(Shows::Nothing);
    }

    /// You asked for something. From here on the keyboard belongs to the app again.
    pub fn work(&mut self) {
        self.go(Shows::Work);
    }

    /// The pill is only there while you type, and the bubble while it tells you something.
    fn go(&mut self, shows: Shows) {
        self.shows = shows;
        self.heard.clear();
        if shows != Shows::Field && self.panel.isVisible() {
            // The keyboard goes back while the text field is still there. Without one, macOS turns on a stand-in
            // for it, at the same moment as the app in front, and that can hang for 3 s.
            self.panel.orderOut(None);
        }
        if !matches!(shows, Shows::Result(_) | Shows::Written(_)) {
            self.bubble.hide();
        }
    }

    /// Writes down what you say.
    pub fn hear(&mut self, text: &str) {
        if !self.attends() || text.is_empty() {
            return;
        }
        text.clone_into(&mut self.heard);
        if self.typing() {
            self.field.setStringValue(&NSString::from_str(text));
            if let Some(editor) = self.field.currentEditor() {
                editor.setSelectedRange(NSRange::new(self.field.stringValue().length(), 0));
            }
        }
    }

    /// Did you use the keyboard since it opened? Then what you say is not meant for Veronica.
    pub fn typed(&self) -> bool {
        self.has_new_text() && self.field.stringValue().to_string() != self.heard
    }

    /// What you typed or said. After that it works.
    pub fn submit(&mut self) -> Option<String> {
        let request = self.field.stringValue().to_string().trim().to_owned();
        if request.is_empty() {
            return None;
        }
        self.work();
        Some(request)
    }

    /// Asks this next to the pointer. You answer by voice.
    pub fn ask(&mut self, question: &str, tip: Spot) {
        self.bubble.show(question, tip);
    }

    /// You see that it is done. Everything else needs words, and they stand next to the pointer.
    pub fn finish(&mut self, outcome: &Outcome, tip: Spot) {
        if let Outcome::Done(_) | Outcome::Answer(_) | Outcome::Written(_) = outcome {
            self.field.setStringValue(ns_string!(""));
        }
        let Some((text, time)) = result(outcome) else {
            return self.rest();
        };
        self.go(match outcome {
            Outcome::Written(_) => Shows::Written(Instant::now()),
            _ => Shows::Result(Instant::now() + time),
        });
        self.bubble.show(&text, tip);
    }

    /// Is there something to read next to the pointer?
    pub fn tells(&self) -> bool {
        self.bubble.shown()
    }

    /// How long it has been waiting for a "send it", if it does.
    pub fn written(&self) -> Option<Duration> {
        match self.shows {
            Shows::Written(since) => Some(since.elapsed()),
            _ => None,
        }
    }

    /// It has read everything out. The time to answer begins now.
    pub fn said(&mut self) {
        self.talks = false;
        let now = Instant::now();
        self.shows = match self.shows {
            Shows::Written(shown) => Shows::Written(since_read(shown)),
            Shows::Result(until) => Shows::Result(until.max(now + AFTERWARDS)),
            other => other,
        };
    }

    pub fn typing(&self) -> bool {
        self.shows == Shows::Field
    }

    /// Is what you say now for it, without its name?
    pub fn attends(&self) -> bool {
        matches!(self.shows, Shows::Field | Shows::Called)
    }

    pub fn listening(&self) -> bool {
        self.shows == Shows::Listening
    }

    /// Did you write something since it opened? What is left from the last time does not count.
    pub fn has_new_text(&self) -> bool {
        let text = self.field.stringValue().to_string();
        self.typing() && !text.trim().is_empty() && text != self.before
    }

    pub fn working(&self) -> bool {
        self.shows == Shows::Work
    }

    /// Does time or a click somewhere else end what it does now?
    pub fn waits(&self) -> bool {
        !matches!(self.shows, Shows::Nothing | Shows::Listening)
    }

    /// Called often while it waits. A click somewhere else closes it, and time does the rest.
    pub fn beat(&mut self) {
        match self.shows {
            Shows::Field if !self.panel.isKeyWindow() => inbox::put(Press::Rest),
            Shows::Result(until) if Instant::now() > until && !self.talks => self.rest(),
            Shows::Written(since) if since.elapsed() > TIME_TO_SEND && !self.talks => self.rest(),
            _ => {}
        }
    }

    /// Return and Escape are for the bar itself. Everything else goes to the text.
    pub fn takes(&self, event: &NSEvent) -> bool {
        if event.r#type() != NSEventType::KeyDown || !self.typing() || !self.panel.isKeyWindow() {
            return false;
        }
        // While you are still composing a letter, those keys are part of that.
        let editor = self.field.currentEditor();
        let composing = editor
            .and_then(|editor| editor.downcast::<NSTextView>().ok())
            .is_some_and(|text| NSTextInputClient::hasMarkedText(&*text));
        let press = match event.keyCode() {
            _ if composing => return false,
            code if RETURN.contains(&code) => Press::Submit,
            ESCAPE => Press::Close,
            _ => return false,
        };
        inbox::put(press);
        true
    }

    fn place(&self) {
        // The screen with the window you are working in.
        if let Some(screen) = NSScreen::mainScreen(self.panel.mtm()) {
            let area = screen.visibleFrame();
            self.panel.setFrameOrigin(NSPoint::new(
                area.origin.x + (area.size.width - WIDTH) / 2.0,
                area.origin.y + GAP,
            ));
        }
    }
}

fn hint(text: &str, font: Option<&NSFont>) -> Retained<NSAttributedString> {
    let text = NSMutableAttributedString::from_nsstring(&NSString::from_str(text));
    let all = NSRange::new(0, text.length());
    // SAFETY: these names stand for a colour and a font.
    unsafe {
        text.addAttribute_value_range(NSForegroundColorAttributeName, &colour(1.0, 1.0, 1.0, 0.5), all);
        if let Some(font) = font {
            text.addAttribute_value_range(NSFontAttributeName, font, all);
        }
    }
    text.into_super()
}

/// How it went, in words for you, and how long that stays. `None` if there is nothing to say.
fn result(outcome: &Outcome) -> Option<(String, Duration)> {
    let long = Duration::from_secs(5);
    Some(match outcome {
        Outcome::Done(_) | Outcome::Stopped | Outcome::NotMeant => return None,
        // Enough to read it twice.
        Outcome::Answer(text) => (
            sentence(text),
            Duration::from_secs(6) + Duration::from_millis(90) * text.chars().count() as u32,
        ),
        Outcome::Written(what) => (what.clone(), TIME_TO_SEND),
        Outcome::Declined(_) => ("I did not do it".into(), Duration::from_secs(2)),
        Outcome::NotFound(what) => (format!("I could not find this: {what}"), long),
        Outcome::Failed(why) | Outcome::Stuck(why) => (sentence(why), long),
    })
}

/// With a capital letter.
fn sentence(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().map(|c| c.to_uppercase().to_string());
    first.unwrap_or_default() + letters.as_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_how_it_went() {
        let said = |outcome: Outcome| result(&outcome).map(|(text, _)| text).unwrap_or_default();
        assert_eq!(
            said(Outcome::NotFound("play it".into())),
            "I could not find this: play it"
        );
        assert_eq!(
            said(Outcome::Failed("notes was closed".into())),
            "Notes was closed"
        );
        assert_eq!(said(Outcome::Answer("two days.".into())), "Two days.");
        assert_eq!(said(Outcome::Written("I wrote it.".into())), "I wrote it.");
        let time = |outcome: Outcome| result(&outcome).map(|(_, time)| time).unwrap_or_default();
        let answer = |text: &str| time(Outcome::Answer(text.into()));
        assert!(
            answer("No.") > Duration::from_secs(5) && answer(&"a word ".repeat(20)) > Duration::from_secs(15)
        );
        // What went wrong takes longer to read.
        assert!(time(Outcome::Failed("No".into())) > time(Outcome::Declined("send it".into())));
    }

    #[test]
    fn says_nothing_about_what_you_can_see() {
        let done = Outcome::Done("click \"OK\" in Notes".into());
        for outcome in [done, Outcome::Stopped, Outcome::NotMeant] {
            assert_eq!(result(&outcome), None, "{outcome:?}");
        }
    }

    #[test]
    fn sentences_begin_with_a_capital() {
        assert_eq!(sentence("click \"OK\""), "Click \"OK\"");
        assert_eq!(sentence("çiz"), "Çiz");
        assert_eq!(sentence(""), "");
    }
}
