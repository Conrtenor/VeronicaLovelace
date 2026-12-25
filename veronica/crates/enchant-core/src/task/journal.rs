//! The log of everything the assistant did. One JSON object per line.

use serde_json::{Value, json};
use std::fs::{DirBuilder, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Journal(File);

impl Journal {
    /// Opens the log for adding to. Only the person who runs Veronica can read it.
    pub fn open(path: &Path) -> io::Result<Self> {
        private(path).map(Self)
    }

    pub fn write(&mut self, task: u64, kind: &str, detail: Value) {
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        let line = json!({"time": time, "task": task, "kind": kind, "detail": detail});
        // A full disk must not stop a task halfway through.
        if let Err(e) = writeln!(self.0, "{line}") {
            eprintln!("could not write to the log: {e}");
        }
    }
}

/// A file for adding to that only the person who runs Veronica can read.
pub fn private(path: &Path) -> io::Result<File> {
    if let Some(folder) = path.parent() {
        DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
    }
    OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)
}

const HIDDEN: &str = "(hidden, because it may hold a password)";

/// What the models heard you say, for the log.
pub fn heard(versions: Value) -> Value {
    if may_hold_password(&versions.to_string()) {
        return HIDDEN.into();
    }
    versions
}

/// Does this talk about a password? Then it may well say it, too.
pub fn may_hold_password(text: &str) -> bool {
    const SECRETS: [&str; 6] = ["passw", "passcode", "passphrase", "şifre", "sifre", "parola"];
    let text = text.to_lowercase();
    let mut words = text.split(|c: char| !c.is_alphanumeric());
    // You can also pin a note, but that rarely comes with numbers.
    let has_pin = words.any(|w| w == "pin") && text.contains(|c: char| c.is_ascii_digit());
    has_pin || SECRETS.iter().any(|secret| text.contains(secret))
}

/// The same without any words. Numbers stay.
pub fn without_words(detail: Value) -> Value {
    match detail {
        Value::String(_) => HIDDEN.into(),
        Value::Array(list) => list.into_iter().map(without_words).collect(),
        Value::Object(map) => map
            .into_iter()
            .map(|(name, value)| (name, without_words(value)))
            .collect(),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_heard_hides_a_password_in_any_version() {
        let harmless = json!({"macos": "open Safari", "model": [["en", "Open Safari.", 0.99]]});
        assert_eq!(heard(harmless.clone()), harmless);
        for secret in [
            json!({"macos": "type my password is x", "model": []}),
            json!({"macos": "type my passport", "model": [["en", "Type my password is x.", 0.99]]}),
        ] {
            assert_eq!(heard(secret), HIDDEN);
        }
    }

    #[test]
    fn notices_talk_about_passwords() {
        for yes in [
            "my password is x",
            "Passcode 1234",
            "PIN: 1234",
            "type abc as the passwort",
            "şifre 1234",
            "Parola",
        ] {
            assert!(may_hold_password(yes), "{yes}");
        }
        for no in ["Pin this note", "Open Shopping", "spin it"] {
            assert!(!may_hold_password(no), "{no}");
        }
    }

    #[test]
    fn hiding_words_keeps_the_rest() {
        let all = json!({"action": "type \"x\"", "act_ms": 12, "list": ["y", true]});
        assert_eq!(
            without_words(all),
            json!({"action": HIDDEN, "act_ms": 12, "list": [HIDDEN, true]})
        );
    }
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn adds_lines_and_keeps_old_ones() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new folder/log.jsonl");
        Journal::open(&path)
            .unwrap()
            .write(1, "request", json!({"text": "Open\nNotes"}));
        Journal::open(&path).unwrap().write(2, "outcome", json!("done"));
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<Value> = text.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["task"], 1);
        assert_eq!(lines[0]["kind"], "request");
        assert_eq!(lines[0]["detail"]["text"], "Open\nNotes");
        assert!(lines[0]["time"].as_u64().unwrap() > 1_700_000_000_000);
    }

    #[test]
    fn only_the_person_can_read_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("log.jsonl");
        Journal::open(&path).unwrap().write(1, "request", json!(null));
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
}
