//! `veronica` without anything else: always there, until you quit it.

use crate::body::controls;
use crate::body::mac::MacBody;
use crate::tools::act::{model, open_log};
use crate::ui::{self, Job, Ui};
use enchant_core::models::server::{LlamaServer, ModelError};
use enchant_core::safety::control::Control;
use enchant_core::safety::policy::{Mode, Policy};
use enchant_core::task::agent::{
    Answer, Approver, Draft, Outcome, Prompt, is_for_this_mac, look_ahead, run_task,
};
use enchant_core::task::journal;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, RecvError, RecvTimeoutError};
use std::thread::{JoinHandle, sleep};
use std::time::{Duration, Instant};

/// How long the model may take to load.
const LOADING: Duration = Duration::from_secs(90);

/// After this it looks a second time. Apps are up to a second late with what is greyed out in their
/// menus, and a page may still be loading when you open the bar.
const SETTLED: Duration = Duration::from_millis(1000);

/// How long apps stay awake for the next request. While they are, VS Code thinks that a screen reader
/// is on, and turns off things like word wrap.
const REST: Duration = Duration::from_secs(5);

/// With `only` it refuses to work anywhere but in windows with those titles. That is for tests, which can also have
/// it listen to sound files: `sounds` is a file with their names.
pub fn live(only: &[&str], sounds: Option<&str>) -> Result<(), String> {
    controls::allowed()?;
    let mut journal = open_log()?;
    let (control, policy) = (Control::new(), Mutex::new(Policy::new(Mode::Auto)));
    let only: Vec<String> = only.iter().map(|title| (*title).to_owned()).collect();

    ui::live(&control, &policy, !only.is_empty(), sounds, |ui, jobs| {
        let mut model = model();
        let mut server = wake(&model, &ui);
        // Without it, what macOS heard has to do.
        let _hears_again = start("serve-ears.sh").ok();
        // Since when the app in front knows that someone wants to read its menus.
        let mut menus_since = None;
        // The number of a look that needs a second one.
        let mut look_again = None;
        let mut person = Person {
            ui: ui.also(),
            by_voice: false,
            draft: None,
        };
        // The model may sleep. It wakes up while the screen is read and you type.
        let mut waking: Option<JoinHandle<()>> = None;
        loop {
            let job = if let Some(epoch) = look_again {
                jobs.recv_timeout(SETTLED).or_else(|end| match end {
                    RecvTimeoutError::Timeout => Ok(Job::Look { epoch }),
                    RecvTimeoutError::Disconnected => Err(RecvError),
                })
            } else {
                next_job(
                    &jobs,
                    REST,
                    controls::keeps_awake,
                    || control.running(),
                    controls::let_rest,
                )
            };
            let Ok(job) = job else { break };
            let mut body = MacBody::new(ui.also(), only.clone());
            look_again = match job {
                Job::Look { epoch } if look_again.is_none() => {
                    menus_since = None;
                    Some(epoch)
                }
                _ => None,
            };
            body.menus_since = menus_since;
            match job {
                // If this goes wrong, the request itself will tell.
                Job::Look { epoch } => {
                    waking = Some(model.rouse_meanwhile());
                    let names = &mut |names| ui.names(names);
                    let _ = look_ahead(&mut model, &mut body, &control, epoch, names);
                    menus_since = body.menus_since;
                }
                Job::Do {
                    request,
                    among,
                    heard,
                    overheard,
                    by_voice,
                    epoch,
                    asked,
                } => {
                    person.by_voice = by_voice;
                    if !model.ready() {
                        server = wake(&model, &ui);
                    }
                    let _ = waking.take().map(JoinHandle::join);
                    model.rouse();
                    let english = model.in_english(&request, &among, &control, epoch);
                    if overheard
                        && let Ok(english) = &english
                        && !is_for_this_mac(english, &request.text, &request.language, &mut model, &mut body)
                    {
                        // What people say in a room is nobody's business, so this is not written down anywhere.
                        ui.finished(epoch, Outcome::NotMeant);
                        continue;
                    }
                    if let Some(heard) = heard {
                        journal.write(epoch, "heard", journal::heard(heard));
                    }
                    if let Ok(english) = &english
                        && *english != request.text
                    {
                        // So that you see what it understood.
                        ui.tell(english);
                        println!(
                            "        {} \"{}\" is \"{english}\"",
                            request.language, request.text
                        );
                    }
                    let outcome = match (&server, &english) {
                        (Err(why), _) => Outcome::Failed(why.clone()),
                        (_, Err(ModelError::Interrupted)) => Outcome::Stopped,
                        // If it cannot do that, it may still understand your words.
                        (Ok(_), english) => run_task(
                            english.as_ref().unwrap_or(&request.text),
                            &mut model,
                            &mut body,
                            &mut person,
                            &policy,
                            &control,
                            epoch,
                            &mut journal,
                        ),
                    };
                    println!(
                        "{} ms  {}\n        {outcome:?}",
                        asked.elapsed().as_millis(),
                        request.text
                    );
                    ui.finished(epoch, outcome);
                }
            }
        }
    })
}

/// You, as a task sees you.
struct Person {
    ui: Ui,
    /// You said what it does now.
    by_voice: bool,
    /// The text that you can send with "send it", also a little later.
    draft: Option<Draft>,
}

impl Approver for Person {
    fn ask(&mut self, prompt: &Prompt, control: &Control, epoch: u64) -> Answer {
        self.ui.ask(prompt, control, epoch)
    }
    fn waiting(&mut self) -> Option<&mut Option<Draft>> {
        self.by_voice.then_some(&mut self.draft)
    }
}

/// Waits for the next job. Once nothing happened for `wait`, it lets the apps rest that Veronica keeps
/// awake, unless you are still busy with the bar.
fn next_job<T>(
    jobs: &Receiver<T>,
    wait: Duration,
    awake: impl Fn() -> bool,
    busy: impl Fn() -> bool,
    let_rest: impl Fn(),
) -> Result<T, RecvError> {
    while awake() {
        match jobs.recv_timeout(wait) {
            Ok(job) => return Ok(job),
            Err(RecvTimeoutError::Disconnected) => return Err(RecvError),
            Err(RecvTimeoutError::Timeout) if busy() => {}
            Err(RecvTimeoutError::Timeout) => let_rest(),
        }
    }
    jobs.recv()
}

/// The program the model runs in. It ends together with Veronica, also if Veronica crashes.
struct Server(Child);

/// Runs a program that ends when its input closes. macOS closes that when Veronica is gone, whatever
/// the reason was.
const WITH_US: &str = r#"
exec 3<&0
(read -r _ <&3; ps -p $$ -o command= | grep -q "$1" && kill $$) &
exec /bin/bash "$0" </dev/null 3<&-
"#;

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Makes sure that the model is there and has learned its lessons. Starts it if nobody else did.
fn wake(model: &LlamaServer, ui: &Ui) -> Result<Option<Server>, String> {
    let begun = Instant::now();
    let mut server = None;
    if !model.ready() {
        ui.tell("Waking up…");
        server = Some(start("serve-model.sh")?);
    }
    while !model.ready() {
        let ended = server
            .as_mut()
            .and_then(|server| server.0.try_wait().ok().flatten());
        if ended.is_some() || begun.elapsed() > LOADING {
            return Err(why_it_ended(ended.and_then(|end| end.code())));
        }
        if !ui.tell("Waking up…") {
            return Err("Veronica was closed.".into());
        }
        sleep(Duration::from_millis(100));
    }
    let loaded = begun.elapsed().as_millis();
    model
        .warm_up()
        .map_err(|why| format!("The local model does not work: {why:?}"))?;
    println!(
        "Awake after {} ms, {loaded} of them loading.",
        begun.elapsed().as_millis()
    );
    Ok(server)
}

fn start(script: &str) -> Result<Server, String> {
    let own = std::env::current_exe().map_err(|e| e.to_string())?;
    let script =
        script_of(&own, script).ok_or("A part of Veronica.app is missing. Build or install it again.")?;
    ends_with_us(&script, "llama-server")
        .map(Server)
        .map_err(|why| format!("The local model could not start: {why}"))
}

/// The script that starts the model is a part of the app, so the app may be in any folder.
fn script_of(own: &Path, name: &str) -> Option<PathBuf> {
    let script = own.ancestors().nth(2)?.join("Resources").join(name);
    script.is_file().then_some(script)
}

/// What `serve-model.sh` ends with if something is not there.
const NO_PROGRAM: i32 = 3;
const NO_MODEL: i32 = 4;

/// What to do if the model is missing. `own` is where this program is.
fn get_model(own: &Path) -> String {
    let script = script_of(own, "get-model.sh").map(|script| format!("\"{}\"", script.display()));
    let script = script.unwrap_or_else(|| "scripts/get-model.sh".into());
    format!("Veronica's model is not on this Mac yet. Get it once in Terminal (4.9 GB): bash {script}")
}

fn why_it_ended(code: Option<i32>) -> String {
    match code {
        Some(NO_PROGRAM) => {
            "Veronica needs llama.cpp to run its model. Install it in Terminal: brew install llama.cpp"
        }
        Some(NO_MODEL) => return get_model(&std::env::current_exe().unwrap_or_default()),
        _ => "The local model could not start. Open Veronica again, and if that does not help, update llama.cpp in Terminal: brew upgrade llama.cpp",
    }
    .into()
}

/// `name` is part of the command it runs as. Its number may belong to something else by then.
fn ends_with_us(program: &Path, name: &str) -> std::io::Result<Child> {
    Command::new("/bin/sh")
        .args(["-c", WITH_US])
        .arg(program)
        .arg(name)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::mpsc::channel;

    /// A program that sleeps, and Veronica's end of it.
    fn sleeper(name: &str) -> (tempfile::TempDir, Child) {
        let folder = tempfile::tempdir().unwrap();
        let script = folder.path().join("sleeper.sh");
        std::fs::write(&script, "#!/bin/sh\nexec sleep 30\n").unwrap();
        // macOS runs no scripts that came from the internet, but bash may read them. This one may not run either.
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o644)).unwrap();
        let child = ends_with_us(&script, name).unwrap();
        sleep(Duration::from_millis(200));
        (folder, child)
    }

    #[test]
    fn finds_its_script_wherever_the_app_is() {
        let app = tempfile::tempdir().unwrap();
        let inside = app.path().join("Veronica.app/Contents");
        std::fs::create_dir_all(inside.join("Resources")).unwrap();
        let own = inside.join("MacOS/veronica");
        assert_eq!(script_of(&own, "serve-model.sh"), None);
        let script = inside.join("Resources/serve-model.sh");
        std::fs::write(&script, "").unwrap();
        assert_eq!(script_of(&own, "serve-model.sh"), Some(script));
    }

    /// Runs the real script in an empty home. A program that only says where it is stands in for the model's.
    fn serve(prepare: impl Fn(&Path), with_server: bool) -> (Option<i32>, String) {
        serve_with(
            include_str!("../../../scripts/serve-model.sh"),
            prepare,
            with_server,
        )
    }
    fn serve_with(text: &str, prepare: impl Fn(&Path), with_server: bool) -> (Option<i32>, String) {
        let folder = tempfile::tempdir().unwrap();
        let home = folder.path().canonicalize().unwrap();
        let resources = home.join("Apps/Veronica.app/Contents/Resources");
        std::fs::create_dir_all(&resources).unwrap();
        let script = resources.join("serve-model.sh");
        std::fs::write(&script, text).unwrap();
        prepare(&home);
        let server = home.join("bin/llama-server");
        std::fs::create_dir_all(home.join("bin")).unwrap();
        if with_server {
            std::fs::write(&server, "#!/bin/sh\npwd\n").unwrap();
            std::fs::set_permissions(&server, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let ran = Command::new("/bin/bash")
            .arg(&script)
            .env_clear()
            .env("HOME", &home)
            .env("PATH", format!("{}:/usr/bin:/bin", home.join("bin").display()))
            .env("VERONICA_PROGRAMS", home.join("bin"))
            .output()
            .unwrap();
        let said = String::from_utf8(ran.stdout).unwrap();
        let place = said.trim().replace(home.to_str().unwrap(), "~");
        (ran.status.code(), place)
    }

    fn put_model(folder: PathBuf) {
        std::fs::create_dir_all(&folder).unwrap();
        for file in ["MAI-UI-2B.Q8_0.gguf", "MAI-UI-2B.mmproj-Q8_0.gguf"] {
            std::fs::write(folder.join(file), "").unwrap();
        }
    }

    #[test]
    fn finds_the_model_in_your_library_or_next_to_the_app() {
        let library = "Library/Application Support/Veronica/models/mai-ui-2b";
        let there = |home: &Path| put_model(home.join(library));
        assert_eq!(serve(there, true), (Some(0), format!("~/{library}")));
        // Built from the source: the app is in dist, and the models are beside that.
        let beside = |home: &Path| put_model(home.join("models/mai-ui-2b"));
        assert_eq!(serve(beside, true), (Some(0), "~/models/mai-ui-2b".into()));
    }

    #[test]
    fn finds_the_model_for_hearing() {
        use enchant_core::models::listener::PORT;
        let script = include_str!("../../../scripts/serve-ears.sh");
        let there = |home: &Path| {
            let folder = home.join("models/qwen3-asr-1.7b");
            std::fs::create_dir_all(&folder).unwrap();
            for file in ["Qwen3-ASR-1.7B-Q8_0.gguf", "mmproj-Qwen3-ASR-1.7B-Q8_0.gguf"] {
                std::fs::write(folder.join(file), "").unwrap();
            }
        };
        assert_eq!(
            serve_with(script, there, true),
            (Some(0), "~/models/qwen3-asr-1.7b".into())
        );
        assert_eq!(serve_with(script, |_| {}, true).0, Some(NO_MODEL));
        assert!(script.contains(&format!("--port {PORT} ")));
        assert!(script.contains("--api-key-file \"$key\""));
    }

    #[test]
    fn says_which_part_is_missing() {
        let nothing = |_: &Path| {};
        assert_eq!(serve(nothing, true).0, Some(NO_MODEL));
        let model = |home: &Path| put_model(home.join("models/mai-ui-2b"));
        assert_eq!(serve(model, false).0, Some(NO_PROGRAM));
        // Half a download is no model.
        let half = |home: &Path| {
            model(home);
            std::fs::remove_file(home.join("models/mai-ui-2b/MAI-UI-2B.mmproj-Q8_0.gguf")).unwrap();
        };
        assert_eq!(serve(half, true).0, Some(NO_MODEL));
        assert!(why_it_ended(Some(NO_MODEL)).contains("get-model.sh"));
        // Whoever downloaded the app has only what is in it.
        let app = tempfile::tempdir().unwrap();
        let inside = app.path().join("My Apps/Veronica.app/Contents");
        std::fs::create_dir_all(inside.join("Resources")).unwrap();
        let own = inside.join("MacOS/veronica");
        assert!(get_model(&own).ends_with("bash scripts/get-model.sh"));
        let script = inside.join("Resources/get-model.sh");
        std::fs::write(&script, "").unwrap();
        assert!(get_model(&own).ends_with(&format!("bash \"{}\"", script.display())));
        assert!(why_it_ended(Some(NO_PROGRAM)).contains("brew install llama.cpp"));
        assert!(why_it_ended(Some(1)).contains("could not start"));
    }

    /// How often apps were let go before the next job came, if a job comes after this many waits.
    fn rests(waits: u64, awake: bool, bar_open: bool) -> (usize, Result<u8, RecvError>) {
        let ((send, jobs), rested) = (channel(), Cell::new(0));
        let wait = Duration::from_millis(40);
        let job = std::thread::scope(|scope| {
            scope.spawn(move || {
                sleep(wait * waits as u32 + wait / 2);
                let _ = send.send(1);
            });
            let rest = || rested.set(rested.get() + 1);
            next_job(&jobs, wait, || awake && rested.get() == 0, || bar_open, rest)
        });
        (rested.get(), job)
    }

    #[test]
    fn lets_apps_rest_when_nothing_happens() {
        assert_eq!(rests(3, true, false), (1, Ok(1)));
        assert_eq!(rests(0, true, false), (0, Ok(1)), "the next request came soon");
        assert_eq!(rests(3, true, true), (0, Ok(1)), "you are still typing");
        assert_eq!(rests(3, false, false), (0, Ok(1)), "there is nothing to let go");
    }

    #[test]
    fn ends_when_nobody_can_send_a_job() {
        let (send, jobs) = channel::<u8>();
        drop(send);
        for awake in [true, false] {
            let next = next_job(&jobs, Duration::from_millis(40), || awake, || false, || {});
            assert_eq!(next, Err(RecvError));
        }
    }

    #[test]
    fn the_model_ends_when_veronica_is_gone() {
        let (_folder, mut child) = sleeper("sleep 30");
        assert!(child.try_wait().unwrap().is_none(), "it runs");
        // All that is left of a crash is a closed pipe.
        drop(child.stdin.take());
        let begun = Instant::now();
        while child.try_wait().unwrap().is_none() {
            assert!(begun.elapsed() < Duration::from_secs(5), "it still runs");
            sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn nothing_else_is_ended() {
        let (_folder, mut child) = sleeper("some other program");
        drop(child.stdin.take());
        sleep(Duration::from_millis(400));
        assert!(child.try_wait().unwrap().is_none());
        child.kill().unwrap();
        child.wait().unwrap();
    }
}
