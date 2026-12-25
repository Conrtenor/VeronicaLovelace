//! Finds and opens the apps on this Mac.

use super::controls;
use enchant_core::action::Leaving;
use enchant_core::safety::control::Control;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace};
use objc2_foundation::{NSFileManager, NSString, NSURL};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

const FOLDERS: [&str; 4] = [
    "/Applications",
    "/System/Applications",
    "/System/Applications/Utilities",
    "/System/Library/CoreServices/Finder.app",
];
/// People leave these out: "open Chrome".
const MAKERS: [&str; 3] = ["google", "microsoft", "adobe"];
/// Large apps take a while to start.
const STARTING: Duration = Duration::from_secs(15);
/// How long an app may take to say goodbye. If it asks about something that is not saved, it waits for you.
const QUITTING: Duration = Duration::from_secs(5);
const FINDER: &str = "Finder.app";
const TICK: Duration = Duration::from_millis(15);

/// Gets to know the apps in the background, so that the first request does not have to.
pub fn learn() {
    std::thread::spawn(|| find(""));
}

/// Is it made with Electron, like Slack and VS Code? Such an app only tells what is in its windows
/// when someone asks it to.
pub fn is_electron(app: &Path) -> bool {
    app.join("Contents/Frameworks/Electron Framework.framework")
        .exists()
}

/// The app with this name, in any spelling of upper and lower case.
pub fn find(name: &str) -> Option<PathBuf> {
    let own = std::env::home_dir().map(|home| home.join("Applications"));
    let folders = FOLDERS.iter().map(PathBuf::from).chain(own);
    let apps: Vec<PathBuf> = folders.flat_map(apps_in).collect();
    let is = |app: &&PathBuf| same(name, &file_name(app));

    let shown = |app: &&PathBuf| same(name, &name_shown(app));
    // It can also be somewhere else, if it is open.
    let running = || running_as(name).as_deref().and_then(place_of);
    let there = apps.iter().find(is).or_else(|| apps.iter().find(shown));
    there.cloned().or_else(running)
}

/// The open app with this name. Not one that only works in the background.
fn running_as(name: &str) -> Option<Retained<NSRunningApplication>> {
    let all = NSWorkspace::sharedWorkspace().runningApplications();
    all.iter().find(|app| {
        app.activationPolicy() == NSApplicationActivationPolicy::Regular
            && app
                .localizedName()
                .is_some_and(|shown| same(name, &shown.to_string()))
    })
}

fn apps_in(folder: PathBuf) -> Vec<PathBuf> {
    let is_app = |path: &PathBuf| path.extension().is_some_and(|end| end == "app");
    if is_app(&folder) {
        return vec![folder];
    }
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    entries.map(|entry| entry.path()).filter(is_app).collect()
}

fn file_name(app: &Path) -> String {
    app.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

/// The name on the screen, which depends on your language. Asking takes a moment, so it is kept.
pub fn name_shown(app: &Path) -> String {
    static KNOWN: Mutex<BTreeMap<PathBuf, String>> = Mutex::new(BTreeMap::new());
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    known.entry(app.into()).or_insert_with(|| ask_name(app)).clone()
}

fn ask_name(app: &Path) -> String {
    let path = NSString::from_str(&app.to_string_lossy());
    let name = NSFileManager::defaultManager()
        .displayNameAtPath(&path)
        .to_string();
    name.strip_suffix(".app").map(str::to_owned).unwrap_or(name)
}

fn same(said: &str, app: &str) -> bool {
    let plain = |text: &str| text.to_lowercase().replace(' ', "");
    let (said, app) = (plain(said), plain(app));
    let short = MAKERS.iter().find_map(|maker| app.strip_prefix(maker));
    !said.is_empty() && (said == app || short == Some(&said))
}

/// Opens it or brings it to the front, and waits until it is there.
pub fn open(app: &Path, control: &Control, epoch: u64) -> Result<(), String> {
    open_with(app, None, control, epoch)
}

/// The app that opens websites on this Mac.
pub fn browser() -> Result<PathBuf, String> {
    let any = NSURL::URLWithString(&NSString::from_str("https://example.com/"));
    any.and_then(|url| NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&url))
        .and_then(|app| app.path())
        .map(|path| path.to_string().into())
        .ok_or_else(|| "There is no browser on this Mac.".into())
}

/// Opens this address in that app.
pub fn open_site(app: &Path, address: &str, control: &Control, epoch: u64) -> Result<(), String> {
    if !address.starts_with("https://") {
        return Err(format!("I cannot open {address}."));
    }
    open_with(app, Some(address), control, epoch)
}

fn open_with(app: &Path, address: Option<&str>, control: &Control, epoch: u64) -> Result<(), String> {
    let name = file_name(app);
    let opened = Command::new("/usr/bin/open")
        .arg("-a")
        .arg(app)
        .args(address)
        .status();
    if !opened.is_ok_and(|status| status.success()) {
        return Err(format!("{name} could not be opened."));
    }
    let begun = Instant::now();
    while control.allows(epoch) && !in_front(app) {
        if begun.elapsed() > STARTING {
            return Err(format!("{name} did not come to the front."));
        }
        sleep(TICK);
    }
    Ok(())
}

fn in_front(app: &Path) -> bool {
    // Some of Apple's apps have a second address, so only the last part counts.
    let front = NSWorkspace::sharedWorkspace().frontmostApplication();
    front
        .and_then(|front| place_of(&front))
        .is_some_and(|front| front.file_name() == app.file_name())
}

/// The names of all open apps, as they are on the screen.
pub fn open_names() -> Vec<String> {
    let all = NSWorkspace::sharedWorkspace().runningApplications();
    all.iter()
        .filter(|app| app.activationPolicy() == NSApplicationActivationPolicy::Regular)
        .filter_map(|app| Some(app.localizedName()?.to_string()))
        .collect()
}

/// Did somebody open it already?
pub fn is_running(app: &Path) -> bool {
    process(app).is_some()
}

fn process(app: &Path) -> Option<Retained<NSRunningApplication>> {
    let all = NSWorkspace::sharedWorkspace().runningApplications();
    all.iter()
        .find(|one| place_of(one).is_some_and(|place| place.file_name() == app.file_name()))
}

/// Its number, if it is open.
pub fn pid(app: &Path) -> Option<i32> {
    process(app).map(|app| app.processIdentifier())
}

/// Quits it, or puts it away. It never forces anything, so an app can still ask you about what is not saved.
pub fn leave(app: &Path, how: Leaving, control: &Control, epoch: u64) -> Result<(), String> {
    let name = name_shown(app);
    let running = process(app).ok_or_else(|| format!("{name} is not open."))?;
    let pid = running.processIdentifier();
    let is_finder = app.file_name().is_some_and(|file| file == FINDER);
    let (done, patience): (Box<dyn Fn() -> bool>, _) = match how {
        Leaving::Quit if pid == std::process::id().cast_signed() => {
            return Err("Quit me in my menu at the top of the screen.".into());
        }
        // The Mac needs it for the desktop.
        Leaving::Quit if is_finder => return controls::leave_windows(pid, &name, how, true),
        Leaving::Quit => {
            running.terminate();
            (Box::new(move || !controls::is_alive(pid)), QUITTING)
        }
        Leaving::Hide => {
            running.hide();
            (Box::new(move || controls::is_hidden(pid)), QUITTING / 5)
        }
        Leaving::Close | Leaving::Minimise => return controls::leave_windows(pid, &name, how, false),
    };
    let begun = Instant::now();
    while control.allows(epoch) && !done() {
        if begun.elapsed() > patience {
            return Err(match how {
                Leaving::Quit => format!("{name} is still open. It may be asking you something."),
                _ => format!("{name} did not go away."),
            });
        }
        sleep(TICK);
    }
    Ok(())
}

/// Where the running app with this number is.
pub fn running(pid: i32) -> Option<PathBuf> {
    place_of(&*NSRunningApplication::runningApplicationWithProcessIdentifier(
        pid,
    )?)
}

fn place_of(app: &NSRunningApplication) -> Option<PathBuf> {
    Some(app.bundleURL()?.path()?.to_string().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_which_apps_are_made_with_electron() {
        let app = tempfile::tempdir().unwrap();
        assert!(!is_electron(app.path()));
        let inside = "Contents/Frameworks/Electron Framework.framework";
        std::fs::create_dir_all(app.path().join(inside)).unwrap();
        assert!(is_electron(app.path()));
        assert!(!is_electron(Path::new("/System/Applications/TextEdit.app")));
    }

    #[test]
    fn finds_apps_the_way_people_say_them() {
        for name in [
            "Safari",
            "textedit",
            "Text Edit",
            "FINDER",
            "calculator",
            "system settings",
        ] {
            assert!(find(name).is_some(), "{name}");
        }
        assert_eq!(
            find("Finder"),
            Some("/System/Library/CoreServices/Finder.app".into())
        );
        for name in ["", "Letters", "the", "saf"] {
            assert_eq!(find(name), None, "{name}");
        }
    }

    #[test]
    fn there_is_a_browser_for_websites_and_nothing_else_goes_there() {
        let browser = browser().unwrap();
        assert!(browser.join("Contents/MacOS").exists(), "{}", browser.display());
        let control = Control::new();
        let epoch = control.start();
        for address in ["file:///etc/hosts", "-e", "javascript:alert(1)"] {
            assert!(
                open_site(Path::new("/none.app"), address, &control, epoch)
                    .is_err_and(|why| why.starts_with("I cannot"))
            );
        }
    }

    #[test]
    fn knows_what_is_running() {
        assert!(is_running(&find("Finder").unwrap()));
        assert!(!is_running(Path::new("/Applications/Nobody has this.app")));
    }

    #[test]
    fn the_maker_can_be_left_out() {
        assert!(same("chrome", "Google Chrome") && same("google chrome", "Google Chrome"));
        assert!(!same("google", "Google Chrome") && !same("settings", "System Settings"));
    }
}
