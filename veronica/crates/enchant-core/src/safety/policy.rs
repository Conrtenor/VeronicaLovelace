//! The permission rules. Every action passes `Policy::check` before it happens.

use crate::action::Action;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mode {
    /// Every action needs a yes.
    Ask,
    /// Small things just happen, serious things ask.
    Auto,
    /// No questions.
    Full,
}

/// What an action would land on: the thing under the pointer for a click, the
/// focused field for typing. Anything unknown is `None`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Target {
    pub app_id: Option<String>,
    pub app_name: Option<String>,
    pub role: Option<String>,
    pub label: Option<String>,
    /// What a button without a name looks like. It may be something else.
    pub looks: Option<String>,
    /// A password field.
    pub secure: bool,
    /// One of Veronica's own windows.
    pub own_window: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Allow,
    Ask {
        /// Tells the person why it asks.
        reason: String,
        /// Serious things need a yes every time, so "for this task" is not offered.
        serious: bool,
    },
    Refuse(String),
}

/// Where macOS asks whether another program may do something, or for a password. "OK" there can hand
/// over your files, your screen or the whole Mac.
const MACOS_ASKS: &[&str] = &[
    "com.apple.UserNotificationCenter",
    "com.apple.tcc.AuthorizationPromptService",
    "com.apple.accessibility.universalAccessAuthWarn",
    "com.apple.coreservices.uiagent",
    "com.apple.SecurityAgent",
    "com.apple.LocalAuthentication.UIAgent",
    "com.apple.NetAuthAgent",
];
const SETTINGS: &str = "com.apple.systempreferences";
/// Switches in System Settings that are fine to flip. Any other one may let an app use your camera, your
/// files or your screen. Its name is only that of the app.
const EVERYDAY: &[&str] = &[
    "wi-fi",
    "bluetooth",
    "airplane mode",
    "do not disturb",
    "night shift",
    "true tone",
    "low power mode",
    "automatically adjust brightness",
    // Turkish
    "uçak modu",
    "rahatsız etmeyin",
    "düşük güç modu",
    "parlaklığı otomatik olarak ayarla",
];
const TERMINALS: &[&str] = &[
    "com.apple.Terminal",
    "com.googlecode.iterm2",
    "com.microsoft.VSCode",
];
const BROWSERS: &[&str] = &[
    "com.apple.Safari",
    "com.google.Chrome",
    "org.mozilla.firefox",
    "org.torproject.torbrowser",
];
const MESSAGING: &[&str] = &["com.apple.mail", "com.apple.MobileSMS", "net.whatsapp.WhatsApp"];

const SERIOUS: &[&str] = &[
    "send",
    "post",
    "publish",
    "share",
    "reply",
    "pay",
    "buy",
    "purchase",
    "order",
    "checkout",
    "subscribe",
    "delete",
    "erase",
    "remove",
    "replace",
    "empty trash",
    "don't save",
    "install",
    "uninstall",
    "allow",
    "authorize",
    "confirm",
    "submit",
    "sign",
    "log out",
    "shut down",
    "restart",
    "force quit",
    "move to trash",
    "move to bin",
    "clear",
    "revert",
    // Turkish
    "gönder",
    "paylaş",
    "yayınla",
    "yanıtla",
    "öde",
    "satın al",
    "sipariş",
    "abone ol",
    "sil",
    "kaldır",
    "çöp sepetini boşalt",
    "kaydetme",
    "yükle",
    "izin ver",
    "onayla",
    "çıkış yap",
    "sistemi kapat",
    "yeniden başlat",
    "çıkmaya zorla",
    "çöp sepetine taşı",
    "temizle",
    "geri döndür",
];
/// Of those, what a box can do that you tick. "Buy milk" on your list buys nothing, and you can untick
/// it. But others see at once what you share, and what a setting deletes is gone.
const SERIOUS_TO_TICK: &[&str] = &[
    "publish",
    "share",
    "delete",
    "erase",
    "remove",
    "install",
    "allow",
    "authorize",
    // Turkish
    "paylaş",
    "yayınla",
    "sil",
    "kaldır",
    "yükle",
    "izin ver",
];
/// Fields where Return looks something up rather than sending it.
const LOOKUP_FIELDS: &[&str] = &["address", "search", "url", "adres", "arama", "ara"];

pub struct Policy {
    mode: Mode,
    /// Kinds of action allowed in an app until the task ends.
    allowed: Vec<(Kind, String)>,
}

type Kind = std::mem::Discriminant<Action>;

impl Policy {
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            allowed: Vec::new(),
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Only the person changes the mode, through the bar.
    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    pub fn check(&self, action: &Action, target: &Target) -> Verdict {
        use Action::*;
        if matches!(action, Wait(_) | Screenshot | Terminate { .. } | Move { .. }) {
            return Verdict::Allow;
        }
        if target.own_window {
            return Verdict::Refuse("Veronica may not use its own windows.".into());
        }
        if app_in(target, MACOS_ASKS) {
            return Verdict::Refuse("macOS is asking you this, so only you can answer it.".into());
        }
        if target.secure && matches!(action, Type(_) | Keypress(_)) {
            return Verdict::Refuse("Veronica never types in password fields.".into());
        }
        if self.mode == Mode::Full {
            return Verdict::Allow;
        }
        if let Some(reason) = serious(action, target) {
            return Verdict::Ask {
                reason,
                serious: true,
            };
        }
        if self.is_allowed_for_task(action, target) {
            return Verdict::Allow;
        }
        let reason = match self.mode {
            Mode::Ask => Some("You asked to approve every action.".to_owned()),
            _ => unclear(action, target),
        };
        reason.map_or(Verdict::Allow, |reason| Verdict::Ask {
            reason,
            serious: false,
        })
    }

    /// The same for the click or the key that sends a message. Others see it at once, and it may be for the wrong
    /// person, so this asks in every mode and every time.
    pub fn check_message(&self, action: &Action, target: &Target) -> Verdict {
        match self.check(action, target) {
            Verdict::Refuse(why) => Verdict::Refuse(why),
            Verdict::Allow | Verdict::Ask { .. } => Verdict::Ask {
                reason: "They will see it at once, and it cannot be taken back.".into(),
                serious: true,
            },
        }
    }

    /// Allows this kind of action in this app until the task ends.
    pub fn allow_for_task(&mut self, action: &Action, target: &Target) {
        if let Some(app) = &target.app_id {
            self.allowed.push((std::mem::discriminant(action), app.clone()));
        }
    }

    pub fn end_task(&mut self) {
        self.allowed.clear();
    }

    fn is_allowed_for_task(&self, action: &Action, target: &Target) -> bool {
        let kind = std::mem::discriminant(action);
        self.allowed
            .iter()
            .any(|(k, app)| *k == kind && Some(app) == target.app_id.as_ref())
    }
}

/// Files that run something when you open them.
const PROGRAMS: &[&str] = &[
    ".app",
    ".command",
    ".tool",
    ".sh",
    ".pkg",
    ".mpkg",
    ".dmg",
    ".jar",
    ".scpt",
    ".workflow",
    ".terminal",
];

/// Things that are hard or impossible to undo.
fn serious(action: &Action, target: &Target) -> Option<String> {
    let label = target.label.as_deref().unwrap_or_default();
    if app_in(target, &[SETTINGS]) && gives_rights(action, target.role.as_deref(), label) {
        return Some("This may change what an app is allowed to do on your Mac.".into());
    }
    match action {
        Action::Click { .. } if is_field(target) => None,
        Action::Click { .. } if target.role.as_deref() == Some("checkbox") => {
            let is_on = words(label).last().is_some_and(|last| last == "on");
            (!is_on && has_phrase(label, SERIOUS_TO_TICK))
                .then(|| format!("Turning on \"{label}\" may be hard to undo."))
        }
        Action::Click { count: 2.., .. } if is_program(label) => {
            Some(format!("Opening \"{label}\" can run a program."))
        }
        Action::Click { .. } | Action::Drag { .. } if is_serious(label) => {
            Some(format!("\"{label}\" may be hard to undo."))
        }
        Action::Click { .. } | Action::Drag { .. } if target.looks.as_deref().is_some_and(is_serious) => {
            Some("This button has no name, and it looks like one that may be hard to undo.".into())
        }
        Action::Keypress(keys) => {
            let has = |names: &[&str]| keys.iter().any(|k| names.contains(&k.as_str()));
            let on_button = target.role.as_deref() == Some("button");
            if on_button && has(&["enter", "return", "space"]) && is_serious(label) {
                return Some(format!(
                    "This would press \"{label}\", which may be hard to undo."
                ));
            }
            if has(&["delete", "backspace"]) {
                let for_good = has(&["cmd", "command", "super", "win"]) && has(&["shift", "alt", "option"]);
                if for_good {
                    return Some("This shortcut can delete for good.".into());
                }
                // In a field it only takes away letters. Elsewhere it can be a message or a file.
                if !is_field(target) {
                    return Some("Delete may remove what is selected.".into());
                }
            }
            (has(&["enter", "return"]) && may_send(target)).then(|| "Return may send this.".into())
        }
        Action::Type(text) if text.contains('\n') && may_send(target) => {
            Some("A line break may send this.".into())
        }
        _ => None,
    }
}

/// Would this flip a switch in System Settings that is not an everyday one, or put an app on a list?
fn gives_rights(action: &Action, role: Option<&str>, label: &str) -> bool {
    let presses = match action {
        Action::Click { .. } | Action::Drag { .. } => true,
        Action::Keypress(keys) => keys
            .iter()
            .any(|key| ["space", "enter", "return"].contains(&&**key)),
        _ => false,
    };
    let mut name = words(label);
    if role != Some("checkbox") {
        return presses && (name == ["add"] || name == ["ekle"]);
    }
    // Its name ends with how it is now.
    name.pop_if(|last| last == "on" || last == "off");
    presses && !EVERYDAY.iter().any(|everyday| words(everyday) == name)
}

fn is_program(name: &str) -> bool {
    let name = name.to_lowercase();
    PROGRAMS.iter().any(|end| name.ends_with(end))
}

/// Clicking a field only puts the cursor in it, whatever it says inside.
fn is_field(target: &Target) -> bool {
    target.role.as_deref() == Some("field")
}

/// Things that are probably fine, but where we cannot tell.
fn unclear(action: &Action, target: &Target) -> Option<String> {
    match action {
        Action::Click { .. } if is_field(target) => None,
        Action::Click { .. } | Action::Drag { .. } if target.label.is_none() => {
            Some(if target.looks.is_some() {
                "This button has no name. I can only tell what it looks like.".into()
            } else {
                "This spot has no name, so I cannot tell what it does.".into()
            })
        }
        Action::Type(_) | Action::Keypress(_) if app_in(target, TERMINALS) => {
            Some("Typing in a terminal can run commands.".into())
        }
        _ => None,
    }
}

fn may_send(target: &Target) -> bool {
    let lookup = target
        .label
        .as_deref()
        .is_some_and(|l| has_phrase(l, LOOKUP_FIELDS));
    !lookup && (app_in(target, BROWSERS) || app_in(target, MESSAGING))
}

fn app_in(target: &Target, apps: &[&str]) -> bool {
    target.app_id.as_deref().is_some_and(|id| apps.contains(&id))
}

/// Is this an app for web pages?
pub fn is_browser(app_id: &str) -> bool {
    BROWSERS.contains(&app_id)
}

/// Does a button with this name do something hard to undo?
pub fn is_serious(label: &str) -> bool {
    has_phrase(label, SERIOUS)
}

/// Whole words only, so "Send" matches and "Sender" does not.
fn has_phrase(label: &str, phrases: &[&str]) -> bool {
    let label = words(label);
    phrases.iter().any(|phrase| {
        let phrase = words(phrase);
        label.windows(phrase.len()).any(|w| w == phrase)
    })
}

/// Splits into lower-case words. All four forms of the Turkish i become "i",
/// so "SİL", "SIL" and "Sil" are the same word.
fn words(text: &str) -> Vec<String> {
    let plain: String = text
        .chars()
        .map(|c| match c {
            'İ' | 'I' | 'ı' => 'i',
            '’' => '\'',
            other => other,
        })
        .collect();
    let plain = plain.to_lowercase();
    let split = plain.split(|c: char| !c.is_alphanumeric() && c != '\'');
    split.filter(|w| !w.is_empty()).map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_always_asks_in_every_mode() {
        let chat = Target {
            app_id: Some("com.example.chat".into()),
            role: Some("field".into()),
            label: Some("Message".into()),
            ..Target::default()
        };
        let send = Action::Keypress(vec!["return".into()]);
        for mode in [Mode::Ask, Mode::Auto, Mode::Full] {
            let mut policy = Policy::new(mode);
            policy.allow_for_task(&send, &chat);
            let verdict = policy.check_message(&send, &chat);
            assert!(matches!(verdict, Verdict::Ask { serious: true, .. }), "{mode:?}");
            // And what is never allowed stays so.
            let own = Target {
                own_window: true,
                ..chat.clone()
            };
            assert!(matches!(policy.check_message(&send, &own), Verdict::Refuse(_)));
        }
    }

    #[test]
    fn a_key_that_presses_a_serious_button_is_serious_too() {
        let on = |label: &str| Target {
            app_id: Some("com.apple.TextEdit".into()),
            role: Some("button".into()),
            label: Some(label.into()),
            ..Target::default()
        };
        let auto = Policy::new(Mode::Auto);
        for key in ["return", "enter", "space"] {
            let press = Action::Keypress(vec![key.into()]);
            assert!(
                matches!(
                    auto.check(&press, &on("Delete")),
                    Verdict::Ask { serious: true, .. }
                ),
                "{key}"
            );
            assert_eq!(auto.check(&press, &on("Cancel")), Verdict::Allow);
        }
        assert_eq!(
            auto.check(&Action::Keypress(vec!["escape".into()]), &on("Delete")),
            Verdict::Allow
        );
    }

    #[test]
    fn what_a_button_looks_like_is_not_its_name() {
        let looks = |like: &str| Target {
            looks: Some(like.into()),
            ..on(NOTES, "")
        };
        let mut auto = Policy::new(Mode::Auto);
        let reason = |verdict| match verdict {
            Verdict::Ask { reason, serious } => (reason.contains("no name"), serious),
            other => panic!("{other:?}"),
        };
        assert_eq!(
            reason(auto.check(&click(), &looks("pencil: edit"))),
            (true, false)
        );
        assert_eq!(reason(auto.check(&click(), &looks("bin: delete"))), (true, true));
        // A yes for this task was about harmless ones.
        auto.allow_for_task(&click(), &looks("pencil: edit"));
        assert_eq!(auto.check(&click(), &looks("star: favorite")), Verdict::Allow);
        assert_eq!(reason(auto.check(&click(), &looks("bin: delete"))), (true, true));
    }

    #[test]
    fn setting_a_number_is_a_small_thing() {
        let set = Action::Set {
            at: P,
            value: "3".into(),
        };
        let guests = on("com.apple.Safari", "Guests");
        assert_eq!(Policy::new(Mode::Auto).check(&set, &guests), Verdict::Allow);
        assert!(matches!(
            Policy::new(Mode::Ask).check(&set, &guests),
            Verdict::Ask { .. }
        ));
        let own = Target {
            own_window: true,
            ..guests
        };
        assert!(matches!(
            Policy::new(Mode::Full).check(&set, &own),
            Verdict::Refuse(_)
        ));
    }

    #[test]
    fn opening_an_app_is_a_small_thing() {
        let open = Action::OpenApp("Safari".into());
        assert_eq!(
            Policy::new(Mode::Auto).check(&open, &Target::default()),
            Verdict::Allow
        );
        assert!(matches!(
            Policy::new(Mode::Ask).check(&open, &Target::default()),
            Verdict::Ask { .. }
        ));
    }
    use crate::action::{Button, Point};

    const P: Point = Point { x: 1.0, y: 1.0 };

    fn click() -> Action {
        Action::Click {
            at: P,
            button: Button::Left,
            count: 1,
        }
    }
    fn open() -> Action {
        Action::Click {
            at: P,
            button: Button::Left,
            count: 2,
        }
    }
    fn field(label: &str) -> Target {
        Target {
            role: Some("field".into()),
            ..on(NOTES, label)
        }
    }
    fn drag() -> Action {
        Action::Drag { from: P, to: P }
    }
    fn typing(text: &str) -> Action {
        Action::Type(text.into())
    }
    fn keys(keys: &[&str]) -> Action {
        Action::Keypress(keys.iter().map(|k| k.to_string()).collect())
    }
    fn on(app_id: &str, label: &str) -> Target {
        Target {
            app_id: Some(app_id.into()),
            label: (!label.is_empty()).then(|| label.into()),
            ..Target::default()
        }
    }
    #[derive(Debug, PartialEq)]
    enum Says {
        Allow,
        Ask,
        Refuse,
    }
    fn says(policy: &Policy, action: &Action, target: &Target) -> Says {
        match policy.check(action, target) {
            Verdict::Allow => Says::Allow,
            Verdict::Ask { .. } => Says::Ask,
            Verdict::Refuse(_) => Says::Refuse,
        }
    }

    const NOTES: &str = "com.apple.Notes";
    const FINDER: &str = "com.apple.finder";
    const SAFARI: &str = "com.apple.Safari";
    const MAIL: &str = "com.apple.mail";
    const TERMINAL: &str = "com.apple.Terminal";

    #[test]
    fn auto_rules() {
        let auto = Policy::new(Mode::Auto);
        for (action, target, want) in [
            (
                Action::Scroll {
                    at: Point { x: 5.0, y: 5.0 },
                    dx: 0.0,
                    dy: -900.0,
                    seconds: 0.3,
                },
                Target::default(),
                Says::Allow,
            ),
            (Action::Bash("rm -rf /".into()), Target::default(), Says::Allow), // sandboxed
            (click(), on(NOTES, "New Note"), Says::Allow),
            (click(), on(MAIL, "Send"), Says::Ask),
            (click(), on(NOTES, ""), Says::Ask),
            (click(), field(""), Says::Allow), // only puts the cursor there
            (click(), field("Please send this"), Says::Allow),
            (open(), on(FINDER, "Letters"), Says::Allow),
            (open(), on(FINDER, "setup.command"), Says::Ask), // would run it
            (open(), on(FINDER, "Tool.PKG"), Says::Ask),
            (drag(), on(NOTES, "report.txt"), Says::Allow),
            (drag(), on(NOTES, ""), Says::Ask),
            (typing("ls"), on(TERMINAL, "shell"), Says::Ask),
            (keys(&["a"]), on(TERMINAL, "shell"), Says::Ask),
            (typing("hello"), on(MAIL, "Message body"), Says::Allow),
            (typing("hello\n"), on(MAIL, "Message body"), Says::Ask),
            (typing("one\ntwo"), on(NOTES, "Note"), Says::Allow),
            (keys(&["enter"]), on(MAIL, "Message body"), Says::Ask),
            (keys(&["return"]), on(SAFARI, "Comment"), Says::Ask),
            (keys(&["cmd", "return"]), on(MAIL, ""), Says::Ask),
            (keys(&["enter"]), on(SAFARI, "smart search field"), Says::Allow),
            (keys(&["enter"]), on(SAFARI, "Adres ve arama"), Says::Allow),
            (keys(&["enter"]), on(NOTES, "Note"), Says::Allow),
            (
                keys(&["cmd", "shift", "delete"]),
                on("com.apple.finder", ""),
                Says::Ask,
            ),
            (
                keys(&["cmd", "option", "backspace"]),
                on("com.apple.finder", ""),
                Says::Ask,
            ),
            (keys(&["cmd", "delete"]), on(FINDER, ""), Says::Ask), // moves it to the Trash
            (keys(&["delete"]), on(MAIL, "Messages"), Says::Ask),
            (keys(&["delete"]), field("Subject"), Says::Allow), // only a letter
            (keys(&["cmd", "shift", "delete"]), field("Subject"), Says::Ask),
            (keys(&["cmd", "w"]), on(NOTES, "Note"), Says::Allow),
            (typing("hello"), Target::default(), Says::Allow),
        ] {
            assert_eq!(says(&auto, &action, &target), want, "{action:?} on {target:?}");
        }
    }

    #[test]
    fn menu_commands_that_are_hard_to_undo() {
        for name in [
            "Shut Down…",
            "Restart…",
            "Force Quit…",
            "Move to Trash",
            "Move to Bin",
            "Clear History…",
            "Revert To › Last Opened",
            "Sistemi Kapat…",
            "Yeniden Başlat…",
            "Çöp Sepetine Taşı",
            "Çıkmaya Zorla…",
        ] {
            assert!(is_serious(name), "{name}");
        }
        for name in [
            "Zoom In",
            "New Folder",
            "Close Window",
            "Quit Safari",
            "Print…",
            "Trash",
            "Kapat",
        ] {
            assert!(!is_serious(name), "{name}");
        }
    }

    #[test]
    fn serious_words() {
        for w in [
            "Send",
            "SEND NOW",
            "Don’t Save",
            "Don't Save",
            "Gönder",
            "SİL",
            "Sil",
            "Satın Al",
            "SATIN AL",
            "Place order…",
        ] {
            assert!(is_serious(w), "{w}");
        }
        for w in [
            "Sender",
            "Signal",
            "Silver",
            "Postcode",
            "New Document",
            "Save",
            "",
        ] {
            assert!(!is_serious(w), "{w}");
        }
    }

    #[test]
    fn password_fields_refused_in_every_mode() {
        let field = Target {
            secure: true,
            ..on(SAFARI, "Password")
        };
        for mode in [Mode::Ask, Mode::Auto, Mode::Full] {
            let policy = Policy::new(mode);
            assert_eq!(says(&policy, &typing("x"), &field), Says::Refuse);
            assert_eq!(says(&policy, &keys(&["x"]), &field), Says::Refuse);
        }
        assert_eq!(says(&Policy::new(Mode::Full), &click(), &field), Says::Allow);
    }

    #[test]
    fn only_you_answer_what_macos_asks() {
        for mode in [Mode::Ask, Mode::Auto, Mode::Full] {
            for app in MACOS_ASKS {
                let mut policy = Policy::new(mode);
                for action in [click(), drag(), typing("x"), keys(&["return"])] {
                    policy.allow_for_task(&action, &on(app, "OK"));
                    assert_eq!(says(&policy, &action, &on(app, "OK")), Says::Refuse, "{app}");
                }
            }
        }
        let elsewhere = on("com.apple.Notes", "OK");
        assert_eq!(says(&Policy::new(Mode::Auto), &click(), &elsewhere), Says::Allow);
    }

    /// Ticking "Buy milk" on your list buys nothing, and you can untick it.
    #[test]
    fn ticking_a_box_is_no_big_thing_unless_it_gives_something_away() {
        let auto = Policy::new(Mode::Auto);
        let says = |role: &str, name: &str| {
            let target = Target {
                role: Some(role.into()),
                ..on("com.apple.Safari", name)
            };
            says(&auto, &click(), &target)
        };
        for name in [
            "Buy milk, off",
            "Send the parcel, off",
            "Pay rent, on",
            "Süt satın al, off",
        ] {
            assert_eq!(says("checkbox", name), Says::Allow, "{name}");
        }
        for name in [
            "Share my location, off",
            "Allow remote control, off",
            "Delete old messages, off",
            "Konumumu paylaş, off",
            "Share my location", // Nobody knows how it is now.
        ] {
            assert_eq!(says("checkbox", name), Says::Ask, "{name}");
        }
        // Turning that off gives nothing away.
        assert_eq!(says("checkbox", "Share my location, on"), Says::Allow);
        // A button does it at once.
        assert_eq!(says("button", "Buy milk"), Says::Ask);
        assert_eq!(says("button", "Pay rent, on"), Says::Ask);
    }

    #[test]
    fn asks_before_it_changes_what_apps_may_do() {
        let switch = |app: &str, name: &str| Target {
            role: Some("checkbox".into()),
            ..on(app, name)
        };
        let mut auto = Policy::new(Mode::Auto);
        // A yes for one switch is not a yes for the next.
        auto.allow_for_task(&click(), &on(SETTINGS, "Displays"));
        for name in [
            "Zoom, off",
            "Terminal, on",
            "FileVault",
            "Bluetooth Sharing, off",
            "Firewall, on",
        ] {
            assert_eq!(
                says(&auto, &click(), &switch(SETTINGS, name)),
                Says::Ask,
                "{name}"
            );
            assert_eq!(
                says(&auto, &keys(&["space"]), &switch(SETTINGS, name)),
                Says::Ask,
                "{name}"
            );
            assert_eq!(says(&auto, &click(), &switch(NOTES, name)), Says::Allow, "{name}");
        }
        for name in [
            "Wi-Fi, on",
            "Wi‑Fi, off",
            "Bluetooth",
            "Night Shift, on",
            "Düşük Güç Modu, off",
        ] {
            assert_eq!(
                says(&auto, &click(), &switch(SETTINGS, name)),
                Says::Allow,
                "{name}"
            );
        }
        // Lists of apps that may do something have a button to put more in.
        assert_eq!(says(&auto, &click(), &on(SETTINGS, "Add")), Says::Ask);
        assert_eq!(says(&auto, &click(), &on(SETTINGS, "Displays")), Says::Allow);
        let move_on = keys(&["down"]);
        assert_eq!(says(&auto, &move_on, &switch(SETTINGS, "Zoom, off")), Says::Allow);
    }

    #[test]
    fn own_window_refused_in_every_mode() {
        let ours = Target {
            own_window: true,
            ..on("os.enchant.veronica", "Once")
        };
        for mode in [Mode::Ask, Mode::Auto, Mode::Full] {
            for action in [click(), drag(), typing("x"), keys(&["space"])] {
                assert_eq!(
                    says(&Policy::new(mode), &action, &ours),
                    Says::Refuse,
                    "{action:?}"
                );
            }
        }
    }

    #[test]
    fn full_allows_serious_click() {
        assert_eq!(
            says(&Policy::new(Mode::Full), &click(), &on(MAIL, "Send")),
            Says::Allow
        );
    }

    #[test]
    fn looking_and_waiting_never_ask() {
        let policy = Policy::new(Mode::Ask);
        for action in [
            Action::Wait(1.0),
            Action::Screenshot,
            Action::Move { at: P },
            Action::Terminate {
                success: true,
                message: None,
            },
        ] {
            assert_eq!(
                says(&policy, &action, &Target::default()),
                Says::Allow,
                "{action:?}"
            );
        }
    }

    #[test]
    fn ask_mode_asks_for_a_harmless_click() {
        assert_eq!(
            says(&Policy::new(Mode::Ask), &click(), &on(NOTES, "New Note")),
            Says::Ask
        );
        assert_eq!(
            says(
                &Policy::new(Mode::Ask),
                &Action::Bash("ls".into()),
                &Target::default()
            ),
            Says::Ask
        );
    }

    #[test]
    fn task_permission_covers_that_kind_in_that_app() {
        let mut policy = Policy::new(Mode::Ask);
        policy.allow_for_task(&click(), &on(NOTES, "New Note"));
        assert_eq!(says(&policy, &click(), &on(NOTES, "Folders")), Says::Allow);
        assert_eq!(says(&policy, &typing("x"), &on(NOTES, "Folders")), Says::Ask);
        assert_eq!(says(&policy, &click(), &on(MAIL, "Folders")), Says::Ask);
    }

    #[test]
    fn task_permission_does_not_cover_serious_labels() {
        let mut policy = Policy::new(Mode::Auto);
        policy.allow_for_task(&click(), &on(MAIL, ""));
        assert_eq!(says(&policy, &click(), &on(MAIL, "")), Says::Allow);
        assert_eq!(says(&policy, &click(), &on(MAIL, "Send")), Says::Ask);
    }

    #[test]
    fn task_permission_does_not_cover_sending() {
        let mut policy = Policy::new(Mode::Auto);
        policy.allow_for_task(&keys(&["enter"]), &on(MAIL, "Message body"));
        assert_eq!(
            says(&policy, &keys(&["enter"]), &on(MAIL, "Message body")),
            Says::Ask
        );
    }

    #[test]
    fn a_question_says_whether_it_is_serious() {
        for mode in [Mode::Ask, Mode::Auto] {
            let ask = |target| Policy::new(mode).check(&click(), &target);
            assert!(matches!(
                ask(on(MAIL, "Send")),
                Verdict::Ask { serious: true, .. }
            ));
            assert!(matches!(ask(on(MAIL, "")), Verdict::Ask { serious: false, .. }));
        }
    }

    #[test]
    fn an_unknown_app_gets_no_task_permission() {
        let mut policy = Policy::new(Mode::Auto);
        policy.allow_for_task(&click(), &Target::default());
        assert_eq!(says(&policy, &click(), &Target::default()), Says::Ask);
    }

    #[test]
    fn task_permission_ends_with_task() {
        let mut policy = Policy::new(Mode::Ask);
        policy.allow_for_task(&click(), &on(NOTES, "New Note"));
        policy.end_task();
        assert_eq!(says(&policy, &click(), &on(NOTES, "New Note")), Says::Ask);
    }
}
