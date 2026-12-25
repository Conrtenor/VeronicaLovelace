//! The one who reads: a language model in a program of its own. It gets text and gives text back, so it cannot
//! touch anything. It works beside the model that picks things, and neither waits for the other.

use super::server::ModelError;
use crate::safety::control::Control;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

/// How often a waiting task checks whether it was told to stop.
const TICK: Duration = Duration::from_millis(20);
/// Most answers take a second.
const PATIENCE: Duration = Duration::from_secs(20);
/// A translation takes a quarter of a second, and there is another way without one.
const SOON: Duration = Duration::from_secs(3);

/// What it said, and the numbers of the lines that say so.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Said {
    pub lines: Vec<usize>,
    pub answer: String,
}

/// Which language that was, and the same in English, if it can translate it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Translated {
    pub language: String,
    pub english: Option<String>,
}

pub struct Reader {
    program: Child,
    says: Receiver<Value>,
    questions: u64,
}

impl Reader {
    /// Starts the program. It ends together with this one, because then its input closes.
    pub fn start(program: &Path) -> std::io::Result<Self> {
        let mut program = Command::new(program)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let (tell, says) = channel();
        let lines = program.stdout.take().map(BufReader::new);
        thread::spawn(move || {
            for line in lines.into_iter().flat_map(BufRead::lines).map_while(Result::ok) {
                let said = serde_json::from_str(&line).unwrap_or(Value::Null);
                if tell.send(said).is_err() {
                    return;
                }
            }
        });
        Ok(Self {
            program,
            says,
            questions: 0,
        })
    }

    fn send(&mut self, what: &Value) -> Result<(), ModelError> {
        let input = self.program.stdin.as_mut().ok_or(ModelError::Unreachable)?;
        writeln!(input, "{what}").map_err(|_| ModelError::Unreachable)
    }

    pub fn ask(
        &mut self,
        rules: &str,
        prompt: &str,
        control: &Control,
        epoch: u64,
    ) -> Result<Said, ModelError> {
        let question = json!({"rules": rules, "prompt": prompt});
        let said = self.wait_for(question, PATIENCE, control, epoch)?;
        let Some(answer) = said["answer"].as_str() else {
            return Err(ModelError::Failed(format!("the reader said: {}", said["failed"])));
        };
        let lines = said["lines"].as_array().into_iter().flatten();
        let lines = lines.filter_map(|n| usize::try_from(n.as_u64()?).ok());
        Ok(Said {
            lines: lines.collect(),
            answer: answer.into(),
        })
    }

    /// An answer with a value for each of the fields in `shape`, which `main.swift` explains.
    pub fn fill(
        &mut self,
        rules: &str,
        prompt: &str,
        shape: &Value,
        control: &Control,
        epoch: u64,
    ) -> Result<Value, ModelError> {
        let question = json!({"rules": rules, "prompt": prompt, "shape": shape});
        let mut said = self.wait_for(question, PATIENCE, control, epoch)?;
        match said["said"].take() {
            Value::Null => Err(ModelError::Failed(format!("the reader said: {}", said["failed"]))),
            said => Ok(said),
        }
    }

    /// Word for word. If nobody knows which language this is, it can only be one of those in `among`.
    pub fn translate(
        &mut self,
        text: &str,
        language: Option<&str>,
        among: &[String],
        control: &Control,
        epoch: u64,
    ) -> Result<Translated, ModelError> {
        let question = json!({"translate": text, "language": language, "among": among});
        let said = self.wait_for(question, SOON, control, epoch)?;
        Ok(Translated {
            language: said["language"].as_str().unwrap_or("en").into(),
            english: said["answer"].as_str().map(str::to_owned),
        })
    }

    fn wait_for(
        &mut self,
        mut question: Value,
        patience: Duration,
        control: &Control,
        epoch: u64,
    ) -> Result<Value, ModelError> {
        self.questions += 1;
        let id = self.questions;
        question["id"] = json!(id);
        self.send(&question)?;
        let begun = Instant::now();
        while control.allows(epoch) && begun.elapsed() < patience {
            let said = match self.says.recv_timeout(TICK) {
                Ok(said) => said,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return Err(ModelError::Unreachable),
            };
            // An answer to an older question may still come.
            if said["id"] == json!(id) {
                return Ok(said);
            }
        }
        self.send(&json!({"stop": id}))?;
        Err(if control.allows(epoch) {
            ModelError::Failed("the reader stopped answering".into())
        } else {
            ModelError::Interrupted
        })
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        let _ = self.program.kill();
        let _ = self.program.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// A reader that says these lines after the first question.
    fn reader(says: &str) -> (tempfile::TempDir, Reader) {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("reader.sh");
        std::fs::write(&program, format!("#!/bin/sh\nread -r _\n{says}\nread -r stop\n")).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let reader = Reader::start(&program).unwrap();
        (folder, reader)
    }
    fn ask(says: &str) -> Result<Said, ModelError> {
        let control = Control::new();
        let epoch = control.start();
        reader(says).1.ask("rules", "prompt", &control, epoch)
    }

    #[test]
    fn takes_the_answer_to_this_question() {
        let said = ask(r#"echo '{"ready":true}'; echo '{"id":0,"answer":"old"}'
            echo '{"id":1,"lines":[3,4],"answer":"Two days."}'"#);
        assert_eq!(
            said,
            Ok(Said {
                lines: vec![3, 4],
                answer: "Two days.".into()
            })
        );
    }

    #[test]
    fn says_what_went_wrong() {
        assert_eq!(ask("exit 1"), Err(ModelError::Unreachable), "it is gone");
        let refused = ask(r#"echo '{"id":1,"failed":"not allowed"}'"#);
        assert!(matches!(refused, Err(ModelError::Failed(why)) if why.contains("not allowed")));
    }

    #[test]
    fn answers_in_a_shape() {
        let fill = |says| {
            let control = Control::new();
            let epoch = control.start();
            reader(says)
                .1
                .fill("rules", "prompt", &json!([]), &control, epoch)
        };
        let said = fill(r#"echo '{"id":1,"said":{"things":["cat"]}}'"#);
        assert_eq!(said, Ok(json!({"things": ["cat"]})));
        assert!(matches!(
            fill(r#"echo '{"id":1,"failed":"no"}'"#),
            Err(ModelError::Failed(_))
        ));
    }

    #[test]
    fn translates() {
        let translate = |says| {
            let control = Control::new();
            let epoch = control.start();
            reader(says)
                .1
                .translate("Dur", None, &["tr".into()], &control, epoch)
        };
        let of = |language: &str, english: Option<&str>| {
            Ok(Translated {
                language: language.into(),
                english: english.map(str::to_owned),
            })
        };
        let turkish = translate(r#"echo '{"ready":false}'; echo '{"id":1,"language":"tr","answer":"Stop"}'"#);
        assert_eq!(
            turkish,
            of("tr", Some("Stop")),
            "it can do that without its model"
        );
        assert_eq!(translate(r#"echo '{"id":1,"language":"el"}'"#), of("el", None));
        assert_eq!(translate("exit 1"), Err(ModelError::Unreachable));
    }

    #[test]
    fn a_stop_does_not_wait_for_the_answer() {
        let (_folder, mut reader) = reader("sleep 5");
        let control = Control::new();
        let epoch = control.start();
        let stops = control.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(100));
            stops.stop();
        });
        let begun = Instant::now();
        let said = reader.ask("rules", "prompt", &control, epoch);
        assert_eq!(said, Err(ModelError::Interrupted));
        assert!(
            begun.elapsed() < Duration::from_millis(400),
            "{:?}",
            begun.elapsed()
        );
    }
}
