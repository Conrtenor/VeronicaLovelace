//! The shortcuts that work in any app: Control+Escape stops Veronica, and fn+Enter opens the bar. So does
//! Control+Option+Space, because many keyboards have no fn key.
//!
//! macOS tells us about these only. Veronica never sees what else you type.

use super::inbox::{self, Press};
use enchant_core::safety::control::Control;
use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;
use std::ffi::c_void;
use std::ptr;
use std::sync::OnceLock;

const ESCAPE: u32 = 53;
const SPACE: u32 = 49;
const RETURN: u32 = 36;
/// What Return becomes on a Mac keyboard while fn is held. It is also on a number pad.
const ENTER: u32 = 76;
const CONTROL: u32 = 1 << 12;
const OPTION: u32 = 1 << 11;
const SHIFT: u32 = 1 << 9;
const FN: u32 = 1 << 17;
/// Fail if another app has this shortcut already.
const ONLY_US: u32 = 1;
const STOP: u32 = 1;
const OPEN: u32 = 2;
const OPEN_OR_SEND: u32 = 3;

const KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
const HOT_KEY_PRESSED: u32 = 5;
const DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");
const HOT_KEY_ID: u32 = u32::from_be_bytes(*b"hkid");

#[repr(C)]
#[derive(Default)]
struct HotKeyId {
    signature: u32,
    id: u32,
}
#[repr(C)]
struct EventType {
    class: u32,
    kind: u32,
}
type Handler = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(
        target: *mut c_void,
        handler: Handler,
        types_count: usize,
        types: *const EventType,
        data: *mut c_void,
        out: *mut *mut c_void,
    ) -> i32;
    fn RegisterEventHotKey(
        key: u32,
        modifiers: u32,
        id: HotKeyId,
        target: *mut c_void,
        options: u32,
        out: *mut *mut c_void,
    ) -> i32;
    fn GetEventParameter(
        event: *mut c_void,
        name: u32,
        kind: u32,
        actual_kind: *mut u32,
        size: usize,
        actual_size: *mut usize,
        data: *mut c_void,
    ) -> i32;
}

static RUNNING: OnceLock<Control> = OnceLock::new();

extern "C" fn pressed(_: *mut c_void, event: *mut c_void, _: *mut c_void) -> i32 {
    let mut key = HotKeyId::default();
    // SAFETY: `event` is the event macOS is telling us about, and `key` has the size it is given.
    let error = unsafe {
        GetEventParameter(
            event,
            DIRECT_OBJECT,
            HOT_KEY_ID,
            ptr::null_mut(),
            size_of::<HotKeyId>(),
            ptr::null_mut(),
            (&raw mut key).cast(),
        )
    };
    let opens = match key.id {
        OPEN => Some(Press::Open),
        OPEN_OR_SEND => Some(Press::Enter),
        _ => None,
    };
    if let Some(press) = opens.filter(|_| error == 0) {
        inbox::put(press);
        return 0;
    }
    // If there is any doubt which one it was, it stops.
    stop();
    0
}

/// Whatever is going on, on the main thread.
pub fn stop() {
    if let Some(control) = RUNNING.get() {
        control.stop();
    }
    inbox::put(Press::Stop);
    // A question that is still open is no longer needed.
    if let Some(main) = MainThreadMarker::new() {
        let app = NSApplication::sharedApplication(main);
        if app.modalWindow().is_some() {
            app.abortModal();
        }
    }
}

/// From now on Control+Escape stops whatever `control` runs. Without it Veronica must not act.
pub fn stops(control: &Control, _: MainThreadMarker) -> Result<(), String> {
    if RUNNING.set(control.clone()).is_err() {
        return Err("the stop shortcut is already in use by Veronica".into());
    }
    let types = EventType {
        class: KEYBOARD,
        kind: HOT_KEY_PRESSED,
    };
    let mut handler = ptr::null_mut();
    // SAFETY: on the main thread, with one event type, and nothing here is used after the call
    // except `pressed`, which lives as long as the program.
    let installed = unsafe {
        let target = GetApplicationEventTarget();
        InstallEventHandler(target, pressed, 1, &types, ptr::null_mut(), &mut handler)
    };
    match (installed, register(STOP, ESCAPE, CONTROL, 0)) {
        (0, 0) => Ok(()),
        errors => Err(format!(
            "Control+Escape is not available, so there is no way to stop. {errors:?}"
        )),
    }
}

/// From now on shortcuts open the bar. Returns the first of them that no other app has. Comes after `stops`.
pub fn opens(is_test: bool, _: MainThreadMarker) -> Result<Shortcut, String> {
    let take = |shortcut: &&Shortcut| {
        let is_free = |(key, held): &(u32, u32)| register(shortcut.id, *key, *held, ONLY_US) == 0;
        shortcut.keys.iter().filter(|key| is_free(key)).count() > 0
    };
    let taken: Vec<&Shortcut> = shortcuts(is_test).iter().filter(take).collect();
    let first = taken.first().map(|shortcut| **shortcut);
    first.ok_or_else(|| "other apps already use all shortcuts that could open the bar".into())
}

#[derive(Debug, Clone, Copy)]
pub struct Shortcut {
    pub name: &'static str,
    id: u32,
    /// Each key, and what is held down with it.
    keys: &'static [(u32, u32)],
}
/// Only apps that keep a shortcut to themselves can be noticed, and ChatGPT does not do that with Option+Space,
/// so both would open.
const YOURS: &[Shortcut] = &[
    Shortcut {
        name: "fn+Enter",
        id: OPEN_OR_SEND,
        keys: &[(ENTER, FN), (RETURN, FN)],
    },
    Shortcut {
        name: "Control+Option+Space",
        id: OPEN,
        keys: &[(SPACE, CONTROL | OPTION)],
    },
];
const FOR_TESTS: &[Shortcut] = &[Shortcut {
    name: "Control+Shift+Space",
    id: OPEN,
    keys: &[(SPACE, CONTROL | SHIFT)],
}];

/// Which of them this Veronica takes. One for tests only works in test windows, so it leaves yours alone.
fn shortcuts(is_test: bool) -> &'static [Shortcut] {
    if is_test { FOR_TESTS } else { YOURS }
}

fn register(id: u32, key: u32, modifiers: u32, options: u32) -> i32 {
    let id = HotKeyId {
        signature: u32::from_be_bytes(*b"ench"),
        id,
    };
    let mut out = ptr::null_mut();
    // SAFETY: plain numbers, and a place for the answer that is not used.
    unsafe { RegisterEventHotKey(key, modifiers, id, GetApplicationEventTarget(), options, &mut out) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_for_tests_leaves_your_shortcut_alone() {
        let names = |is_test| -> Vec<&str> { shortcuts(is_test).iter().map(|one| one.name).collect() };
        assert_eq!(names(false), ["fn+Enter", "Control+Option+Space"]);
        assert_eq!(names(true), ["Control+Shift+Space"]);
    }

    #[test]
    fn return_and_the_number_pad_stay_yours() {
        let keys = |is_test| shortcuts(is_test).iter().flat_map(|one| one.keys);
        // Without another key held down, macOS would take them away from every app.
        assert!(keys(false).chain(keys(true)).all(|(_, held)| *held != 0));
        // Keyboards send fn+Enter as one or the other.
        assert_eq!(shortcuts(false)[0].keys, [(76, 1 << 17), (36, 1 << 17)]);
    }
}
