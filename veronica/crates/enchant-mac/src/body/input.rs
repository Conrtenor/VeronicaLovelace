//! The real mouse and keyboard, for what cannot be done without them.

use enchant_core::action::Point;
use enchant_core::safety::control::Control;
use enchant_core::safety::manners::good_moment;
use enchant_core::view::Rect;
use objc2_core_foundation::{CFRetained, CGPoint};
use objc2_core_graphics::*;
use std::ffi::{c_char, c_void};
use std::mem::transmute;
use std::sync::LazyLock;
use std::thread::sleep;
use std::time::{Duration, Instant};

const RETURN: u16 = 36;
/// The numbers macOS uses for the keys Veronica can press.
const KEYS: [(&str, u16); 9] = [
    ("return", RETURN),
    ("tab", 48),
    ("space", 49),
    ("delete", 51),
    ("escape", 53),
    ("left", 123),
    ("right", 124),
    ("down", 125),
    ("up", 126),
];
/// The most an app takes in one key press, in UTF-16 units.
const PIECE: usize = 20;
/// Time for the app to take in each press.
const BEAT: Duration = Duration::from_millis(8);

/// Clicks with the mouse, then puts your pointer back where it was.
pub fn click(at: Point, count: u8, control: &Control, epoch: u64) -> Result<(), String> {
    let begun = Instant::now();
    while control.allows(epoch) && !good_moment(since_input(), button_down(), begun.elapsed()) {
        sleep(BEAT);
    }
    let yours = CGEvent::location(CGEvent::new(None).as_deref());
    let spot = CGPoint::new(at.x, at.y);
    for n in 1..=count {
        if !control.allows(epoch) {
            break;
        }
        // A press is always followed by a release, whatever happens in between.
        for kind in [CGEventType::LeftMouseDown, CGEventType::LeftMouseUp] {
            let event = CGEvent::new_mouse_event(None, kind, spot, CGMouseButton::Left)
                .ok_or("the mouse could not be used")?;
            CGEvent::set_integer_value_field(Some(&event), CGEventField::MouseEventClickState, n.into());
            CGEvent::set_flags(Some(&event), CGEventFlags(0));
            CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
            sleep(BEAT);
        }
    }
    CGWarpMouseCursorPosition(yours);
    // Without this, macOS ignores your mouse for a moment after the jump.
    CGAssociateMouseAndMouseCursorPosition(true);
    Ok(())
}

/// Where an event keeps the number of the window it is for. Apple gives names to the last two only.
const WINDOW: [CGEventField; 3] = [CGEventField(51), CGEventField(91), CGEventField(92)];

/// Tells an event where in the window it is.
type SetPlace = unsafe extern "C" fn(*const CGEvent, CGPoint);

unsafe extern "C" {
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
}

/// macOS has this function, but Apple does not document it. If it goes away one day, only the quiet way to scroll
/// goes with it.
fn set_place() -> Option<SetPlace> {
    static FOUND: LazyLock<Option<SetPlace>> = LazyLock::new(|| {
        const ANYWHERE: *mut c_void = -2_isize as *mut c_void;
        // SAFETY: the name ends with a zero, and the function takes these two and returns nothing.
        unsafe {
            let found = dlsym(ANYWHERE, c"CGEventSetWindowLocation".as_ptr());
            (!found.is_null()).then(|| transmute::<*mut c_void, SetPlace>(found))
        }
    });
    *FOUND
}

/// A place in a window where the wheel turns.
pub struct Over {
    pub pid: i32,
    pub window: i64,
    pub frame: Rect,
    pub at: Point,
}

/// Turns the wheel by so many points to the right and down, only in this window. Your mouse stays where it is.
/// `false` if that is not possible.
pub fn wheel(over: &Over, dx: i32, dy: i32) -> bool {
    let (Some(set_place), Some(event)) = (set_place(), wheel_event(over.at, dx, dy)) else {
        return false;
    };
    for field in WINDOW {
        CGEvent::set_integer_value_field(Some(&event), field, over.window);
    }
    let inside = CGPoint::new(over.at.x - over.frame.x, over.at.y - over.frame.y);
    // SAFETY: the event lives until the end of this function.
    unsafe { set_place(&raw const *event, inside) };
    CGEvent::post_to_pid(over.pid, Some(&event));
    true
}

fn wheel_event(at: Point, dx: i32, dy: i32) -> Option<CFRetained<CGEvent>> {
    // For macOS, more than 0 is up and to the left.
    let event = CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Pixel, 2, -dy, -dx, 0)?;
    CGEvent::set_location(Some(&event), CGPoint::new(at.x, at.y));
    CGEvent::set_flags(Some(&event), CGEventFlags(0));
    Some(event)
}

/// Types into one app, wherever its cursor is. Other apps do not notice.
pub fn type_text(pid: i32, text: &str, control: &Control, epoch: u64) -> Result<(), String> {
    for piece in pieces(text) {
        if !control.allows(epoch) {
            break;
        }
        let units: Vec<u16> = piece.encode_utf16().collect();
        let line_break = piece == "\n";
        for down in [true, false] {
            let event = CGEvent::new_keyboard_event(None, if line_break { RETURN } else { 0 }, down)
                .ok_or("the keyboard could not be used")?;
            if !line_break {
                // SAFETY: the pointer and the length belong to `units`, which outlives the call.
                unsafe {
                    CGEvent::keyboard_set_unicode_string(Some(&event), units.len() as _, units.as_ptr());
                }
            }
            // You may be holding Shift or Command yourself.
            CGEvent::set_flags(Some(&event), CGEventFlags(0));
            CGEvent::post_to_pid(pid, Some(&event));
        }
        sleep(BEAT);
    }
    Ok(())
}

/// Presses one key in one app. Other apps do not notice.
pub fn press_key(pid: i32, name: &str) -> Result<(), String> {
    let known = KEYS.iter().find(|(key, _)| *key == name);
    let (_, code) = known.ok_or_else(|| format!("I do not know the key \"{name}\"."))?;
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(None, *code, down).ok_or("the keyboard could not be used")?;
        CGEvent::set_flags(Some(&event), CGEventFlags(0));
        CGEvent::post_to_pid(pid, Some(&event));
        sleep(BEAT);
    }
    Ok(())
}

/// Presses Control+Escape like a person would. For testing.
pub fn press_stop() -> Result<(), String> {
    press_shortcut(53, CGEventFlags::MaskControl)
}

/// Presses Control+Shift+Space like a person would, which opens the bar of a copy for tests.
pub fn press_open() -> Result<(), String> {
    press_shortcut(49, CGEventFlags::MaskControl | CGEventFlags::MaskShift)
}

fn press_shortcut(key: u16, with: CGEventFlags) -> Result<(), String> {
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(None, key, down).ok_or("the keyboard could not be used")?;
        CGEvent::set_flags(Some(&event), with);
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
    }
    Ok(())
}

/// Splits text into what fits in one key press. A line break is a press of its own.
fn pieces(text: &str) -> Vec<String> {
    let mut pieces: Vec<String> = vec![];
    for c in text.chars() {
        match pieces.last_mut() {
            Some(last)
                if c != '\n' && last != "\n" && last.encode_utf16().count() + c.len_utf16() <= PIECE =>
            {
                last.push(c);
            }
            _ => pieces.push(c.into()),
        }
    }
    pieces
}

/// How long the person has not touched the mouse or keyboard.
fn since_input() -> Duration {
    const ANY: CGEventType = CGEventType(u32::MAX);
    let seconds = CGEventSource::seconds_since_last_event_type(CGEventSourceStateID::HIDSystemState, ANY);
    Duration::from_secs_f64(seconds.clamp(0.0, 1e6))
}

fn button_down() -> bool {
    CGEventSource::button_state(CGEventSourceStateID::HIDSystemState, CGMouseButton::Left)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_split_into_what_fits() {
        assert_eq!(pieces("Milk"), ["Milk"]);
        assert_eq!(pieces("a\nb\n\n"), ["a", "\n", "b", "\n", "\n"]);
        assert_eq!(
            pieces(&"x".repeat(45))
                .iter()
                .map(String::len)
                .collect::<Vec<_>>(),
            [20, 20, 5]
        );
        assert!(pieces("").is_empty());
    }

    #[test]
    fn every_key_that_can_be_asked_for_has_a_number() {
        for key in enchant_core::models::splitter::KEYS {
            assert!(KEYS.iter().any(|(name, _)| *name == key), "{key}");
        }
    }

    #[test]
    fn letters_are_never_cut_in_half() {
        // Each of these takes two units, so only ten fit after one more letter.
        let text = format!("ş{}", "🦀".repeat(15));
        let pieces = pieces(&text);
        assert_eq!(pieces.concat(), text);
        assert!(pieces.iter().all(|p| p.encode_utf16().count() <= PIECE));
    }
}
