//! What the model called the icons it has seen, so that it never reads the same one twice.

use crate::task::journal::private;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

/// Then it forgets all icons. An app that draws them a little differently each time would fill it.
const MANY: usize = 5_000;

/// Names by what the icons look like. Without a file it knows them until Veronica ends.
#[derive(Default)]
pub struct Icons {
    names: HashMap<u64, String>,
    file: Option<File>,
    way: u64,
}

impl Icons {
    /// Goes on with the names in this file. Only those count that were given in the same way.
    pub fn open(path: &Path, way: u64) -> io::Result<Self> {
        let file = private(path)?;
        let text = String::from_utf8_lossy(&fs::read(path)?).into_owned();
        let read = |line: &str| {
            let line: Value = serde_json::from_str(line).ok()?;
            let name = line["name"].as_str()?.to_owned();
            (line["way"] == way).then_some((line["look"].as_u64()?, name))
        };
        let names: HashMap<_, _> = text.lines().filter_map(read).collect();
        let tidy = text.is_empty() || (text.ends_with('\n') && names.len() == text.lines().count());
        let mut icons = Self {
            names,
            file: Some(file),
            way,
        };
        if !tidy {
            let names = std::mem::take(&mut icons.names);
            icons.clear();
            icons.add(names);
        }
        Ok(icons)
    }

    pub fn name(&self, look: u64) -> Option<&str> {
        self.names.get(&look).map(String::as_str)
    }

    pub fn add(&mut self, named: impl IntoIterator<Item = (u64, String)>) {
        if self.names.len() > MANY {
            self.clear();
        }
        let mut lines = String::new();
        for (look, name) in named {
            // One it could not read gets another chance after a restart.
            if !name.is_empty() {
                let _ = writeln!(lines, "{}", json!({"look": look, "name": name, "way": self.way}));
            }
            self.names.insert(look, name);
        }
        // If it cannot be written down, it still knows them until Veronica ends.
        if let Some(Err(e)) = self.file.as_mut().map(|file| file.write_all(lines.as_bytes())) {
            eprintln!("could not write down the icons: {e}");
        }
    }

    fn clear(&mut self) {
        self.names.clear();
        if let Some(Err(e)) = self.file.as_ref().map(|file| file.set_len(0)) {
            eprintln!("could not forget the icons: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    fn named(look: u64, name: &str) -> [(u64, String); 1] {
        [(look, name.to_owned())]
    }

    #[test]
    fn still_knows_them_after_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("Veronica/icons.jsonl");
        let mut icons = Icons::open(&file, 1).unwrap();
        // The largest number there is, so that none gets rounded.
        icons.add(named(u64::MAX, "pencil: edit"));
        icons.add(named(8, "heart: like"));
        assert_eq!(icons.name(8), Some("heart: like"));
        drop(icons);
        let mut icons = Icons::open(&file, 1).unwrap();
        assert_eq!(icons.name(u64::MAX), Some("pencil: edit"));
        assert_eq!(icons.name(9), None);
        icons.add(named(9, "bell: alerts"));
        let icons = Icons::open(&file, 1).unwrap();
        assert_eq!([8, 9].map(|look| icons.name(look).is_some()), [true; 2]);
        let mode = fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "nobody else can read it");
    }

    #[test]
    fn names_given_in_another_way_do_not_count() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("icons.jsonl");
        Icons::open(&file, 1).unwrap().add(named(7, "pencil: edit"));
        assert_eq!(Icons::open(&file, 2).unwrap().name(7), None);
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "",
            "they are of no use any more"
        );
    }

    #[test]
    fn a_broken_file_does_not_get_in_the_way() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("icons.jsonl");
        Icons::open(&file, 1).unwrap().add(named(7, "pencil: edit"));
        let good = fs::read_to_string(&file).unwrap();
        // It ended in the middle of a line, or right before the next one.
        for text in [
            format!("{good}{{\"look\":8,\"na"),
            format!("nonsense\n{good}"),
            good.trim_end().into(),
        ] {
            fs::write(&file, &text).unwrap();
            let mut icons = Icons::open(&file, 1).unwrap();
            assert_eq!(icons.name(7), Some("pencil: edit"), "{text}");
            icons.add(named(9, "bell: alerts"));
            let icons = Icons::open(&file, 1).unwrap();
            assert_eq!([7, 9].map(|look| icons.name(look).is_some()), [true; 2], "{text}");
        }
        fs::write(&file, [0xff, 0xfe, 0x00]).unwrap();
        assert_eq!(Icons::open(&file, 1).unwrap().name(7), None);
    }

    #[test]
    fn an_icon_it_could_not_read_gets_another_chance() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("icons.jsonl");
        let mut icons = Icons::open(&file, 1).unwrap();
        icons.add(named(7, ""));
        assert_eq!(icons.name(7), Some(""), "but not right away");
        assert_eq!(Icons::open(&file, 1).unwrap().name(7), None);
    }

    #[test]
    fn does_not_grow_forever() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("icons.jsonl");
        let mut icons = Icons::open(&file, 1).unwrap();
        icons.add((0..=MANY as u64).map(|look| (look, "dot".to_owned())));
        icons.add(named(1_000_000, "bell: alerts"));
        assert_eq!(
            (icons.name(5), icons.name(1_000_000)),
            (None, Some("bell: alerts"))
        );
        assert_eq!(fs::read_to_string(&file).unwrap().lines().count(), 1);
    }

    #[test]
    fn works_without_a_file_too() {
        let mut icons = Icons::default();
        icons.add(named(7, "pencil: edit"));
        assert_eq!(icons.name(7), Some("pencil: edit"));
    }
}
