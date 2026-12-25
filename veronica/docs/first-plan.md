# Hands on the Mac Implementation Plan

"Enchant" in here is what Veronica was called until 24 December.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A macOS app where you type a request and a local model works the screen for you, with permission modes and an instant stop. You can keep using the Mac while it works.

**Architecture:** `enchant-core` holds everything that decides (reading replies, history, permissions, stopping, the task loop) and contains no Mac code. `enchant-mac` implements its `Body` and `Approver` traits with Apple's screen capture, input, accessibility and sandbox tools, and draws the bar. The model runs in a separate `llama-server` on this machine.

**Tech Stack:** Rust 1.98, llama.cpp 1.2.0, Mage-VL-Cowork 4B (GGUF, Q8), `screencapturekit` 12.0.2, `core-graphics` 0.25.0, `objc2` 0.6 with `objc2-app-kit` 0.3, `accessibility-sys` 0.2.0.

**Not in this plan:** voice, Talker, direct commands, the guard model, "Always" approvals, file undo, step replay. They are phase 1. Without the guard, Auto follows fixed rules and asks when a target is unknown.

## Global Constraints

- Minimum macOS 15. Developed on macOS 27, Apple silicon.
- `enchant-core` must not depend on any macOS crate.
- The app talks only to `127.0.0.1`. Nothing else leaves the machine.
- Models ask, the app acts. Every action passes `Policy::check` and then the control gate, immediately before it is performed.
- It stops only when told to (Stop button, Control+Escape, typing "stop"), within 0.1 seconds. The person's own mouse and keyboard use never stops it.
- Before each action it waits for a 0.3 second gap in the person's input, for up to 2 seconds, and never acts while they hold a mouse button.
- Never, in any mode: type in password fields, act on Enchant's own windows, change its own mode.
- Coordinates from the model are `[0, 999]` on both axes. At most 15 actions per reply, 50 steps per task.
- Sampling: temperature 0.7, top_p 0.8, max 4096 tokens. History: 3 previous replies in full, 3 screenshots.
- Screenshots are kept in memory only and never written to disk, except by the test tools on request.
- The interface is in English.
- Commit messages end with the attribution line required by the session that writes them.

## Review Focus

1. **Turkish and other non-English labels** ("Gönder", "SİL"): treated as serious, like their English versions. Test in Task 5.
2. **Non-US keyboard layouts:** typed text and shortcuts come out right on a Turkish layout. Test in Task 7.
3. **You keep working while it thinks:** if the spot it wants to click has changed, it looks again instead of clicking the wrong thing. Test in Task 6. The same task covers a stop while it is thinking: the late reply is thrown away.
4. **The model's shell command tries to drive apps** (`open`, `osascript`) to get around permissions: blocked. Test in Task 8.
5. **The model server is down or dies mid-task:** a clear message, no hang, no further actions. Tests in Tasks 3 and 6.

## Files

```
Cargo.toml                         workspace
scripts/serve-hands.sh             starts the model
scripts/make-app.sh                builds and signs Enchant.app
crates/enchant-core/src/
  action.rs                the list of things the assistant can do
  models/server.rs         talks to llama-server
  models/hands/            reply.rs, transcript.rs, system_prompt.txt: the format Hands was trained on
  safety/                  policy.rs permissions, control.rs stopping, manners.rs good moment to act?
  task/                    agent.rs the task loop, journal.rs the log
crates/enchant-mac/src/
  body/                    capture.rs, input.rs, inspect.rs, shell.rs, mod.rs (MacBody)
  tools/                   look.rs, bench.rs
  ui.rs  main.rs
bench/tasks.toml                   the 20 tasks
docs/results/                      measurements
```

---

### Task 1: Project and reading the model's replies

**Files:**
- Create: `Cargo.toml`, `.gitignore`, `crates/enchant-core/Cargo.toml`, `crates/enchant-core/src/lib.rs`, `crates/enchant-core/src/models/hands/reply.rs`

**Interfaces:**
- Produces:
```rust
pub struct Point { pub x: f64, pub y: f64 }            // 0..=999
pub enum Button { Left, Right, Middle }
pub enum Action {
    Click { at: Point, button: Button, count: u8 },    // count 1, 2 or 3
    Move { at: Point },
    Drag { from: Point, to: Point },
    Type(String),
    Keypress(Vec<String>),                             // lower case names
    Scroll { at: Option<Point>, dx: i32, dy: i32 },
    Wait(f64),
    Screenshot,
    Terminate { success: bool, message: Option<String> },
    Bash(String),
}
pub struct Step { pub summary: String, pub actions: Vec<Action> }
pub enum ParseError { NoToolCall, MixedTools, BadCall(String) }
pub fn parse_response(text: &str) -> Result<Step, ParseError>;
```
All derive `Debug, Clone, PartialEq`.

- [ ] **Step 1:** Run `git init -b main` in the project root, add `.gitignore` with `/target`, `/models`, `/dist`, `.DS_Store`, and commit the existing `docs/`.
- [ ] **Step 2: Write the failing tests** in `action.rs`:

```rust
const CLICK: &str = "<think>\nx\n</think>\n\nAction: Click the button.\n\n<tool_call>\n{\"name\": \"computer_use\", \"arguments\": {\"action\": \"click\", \"coordinate\": [500, 250]}}\n</tool_call>";

#[test] fn reads_click_and_summary() {
    let s = parse_response(CLICK).unwrap();
    assert_eq!(s.summary, "Click the button.");
    assert_eq!(s.actions, vec![Action::Click { at: Point { x: 500.0, y: 250.0 }, button: Button::Left, count: 1 }]);
}
#[test] fn reads_several_calls_in_order()      // type, then keypress ["Tab"] -> [Type("a"), Keypress(["tab"])]
#[test] fn splits_joined_keys()                // "keys": "ctrl+c" -> ["ctrl", "c"]
#[test] fn keeps_only_first_15_calls()
#[test] fn clamps_coordinates()                // [1200, -5] -> 999.0, 0.0
#[test] fn mixed_tools_is_an_error()           // computer_use + bash -> MixedTools
#[test] fn no_call_is_an_error()               // plain text -> NoToolCall
#[test] fn click_without_coordinate_is_bad()   // BadCall
#[test] fn ignores_tool_call_text_inside_think()  // a <tool_call> quoted in <think> is not acted on
#[test] fn terminate_reads_status_and_message()   // status "failure" -> success false
```

- [ ] **Step 3:** Run `cargo test -p enchant-core`. Expected: fails to compile, `parse_response` not found.
- [ ] **Step 4: Implement** with `serde_json`. Drop everything up to the last `</think>` before looking for calls. One bad call makes the whole reply `BadCall`, so a half-understood reply is never acted on.
- [ ] **Step 5:** Run `cargo test -p enchant-core`. Expected: 10 passed.
- [ ] **Step 6:** Commit: `add action parsing`.

### Task 2: History in the format the model was trained on

**Files:**
- Create: `crates/enchant-core/src/models/hands/system_prompt.txt`, `crates/enchant-core/src/models/hands/transcript.rs`

**Interfaces:**
- Produces:
```rust
pub enum Observation { Screen(Vec<u8>), Output(String) }   // JPEG bytes, or shell output
pub struct Transcript;
impl Transcript {
    pub fn new(instruction: &str) -> Self;
    pub fn push(&mut self, seen: Observation, reply: String, summary: String);
    pub fn messages(&self, current: &Observation) -> Vec<serde_json::Value>;  // OpenAI chat format
    pub fn steps(&self) -> usize;
}
```

- [ ] **Step 1:** Save the prompt. It is the string `MAGE_HYBRID_SYSTEM_PROMPT` in `mage_vl_cowork/osworld_eval/mm_agents/mage_hybrid_agent.py` of `github.com/microsoft/Mage` (Apache 2.0). Extract it with Python's `ast.literal_eval`, with no trailing newline.
- [ ] **Step 2: Write the failing tests:**

```rust
#[test] fn prompt_is_an_exact_copy() {
    // 4230 bytes; use the sha2 crate as a dev-dependency
    assert_eq!(sha256_hex(SYSTEM_PROMPT), "db6aefb8923bfae10d6548d1f968b0b08be02825a6b171643bec8731351ecb36");
}
#[test] fn first_message() {
    // no steps yet, Screen: [system, user]; user content = [image_url, text], text is exactly:
    // "\nPlease generate the next move according to the UI screenshot, instruction and previous actions.\n\nInstruction: Open Notes\nThe computer is a Mac. Use cmd, not ctrl, for shortcuts.\n\nPrevious actions:\nNone"
}
#[test] fn after_a_command() {
    // the current observation is Output("hi"): last user content == "<tool_response>\nhi\n</tool_response>"
}
#[test] fn older_steps_become_one_line_each() {
    // 5 steps done: 3 assistant messages remain; first user text contains "Step 1: a\nStep 2: b" and not "Step 3"
}
#[test] fn keeps_three_screenshots() {
    // 5 screen steps done: exactly 3 image_url parts;
    // the first user content is a string starting "[This screenshot has been collapsed.]"
}
```

- [ ] **Step 3:** Run them. Expected: FAIL.
- [ ] **Step 4: Implement**, following `_build_messages` in the same file. When the first kept step is shell output, the lead sentence says "tool output" instead of "UI screenshot" and the output follows in a `<tool_response>` block. The original's merging of pairs of old steps only starts past step 49, so leave it out.
- [ ] **Step 5:** Run them. Expected: PASS. Commit: `add transcript in Hands' training format`.

### Task 3: Talking to the model

**Files:**
- Create: `scripts/serve-hands.sh`, `crates/enchant-core/src/safety/control.rs`, `crates/enchant-core/src/models/server.rs`

**Interfaces:**
- Produces:
```rust
#[derive(Clone)] pub struct Control;                    // shared between threads
impl Control {
    pub fn new() -> Self;
    pub fn start(&self) -> u64;                         // begins a task, returns its epoch
    pub fn stop(&self);
    pub fn running(&self) -> bool;
    pub fn allows(&self, epoch: u64) -> bool;           // still running, and still that task
}
pub struct Reply { pub text: String, pub read_ms: f64, pub write_ms: f64, pub tokens: u32 }
pub enum ModelError { Unreachable, Interrupted, Failed(String) }
pub trait Model { fn next(&mut self, messages: &[serde_json::Value], control: &Control, epoch: u64) -> Result<Reply, ModelError>; }
pub struct LlamaServer;                                 // implements Model
impl LlamaServer { pub fn new(port: u16) -> Self; pub fn ready(&self) -> bool; }
```
Stopping is final for that task: a later `start` gives a new epoch, so nothing left over from the old task can act.

- [ ] **Step 1: Write failing tests** for `Control`: `allows_the_running_task`, `stop_refuses_it`, `old_task_is_refused_after_a_new_start`, `stop_when_idle_does_nothing`, `clones_share_state`.
- [ ] **Step 2: Write failing tests** for `LlamaServer` against a small `std::net::TcpListener` stand-in:
  - `sends_sampling_settings`: the body has `temperature` 0.7, `top_p` 0.8, `max_tokens` 4096, `stream` true.
  - `joins_streamed_text_and_reads_timings`: from the final chunk's `timings` (`prompt_ms`, `predicted_ms`, `predicted_n`).
  - `nothing_listening_is_unreachable`: returns `Unreachable` in under 2 seconds.
  - `stopping_mid_reply_interrupts`: returns `Interrupted` within 100 ms of `control.stop()`, even if the server has gone silent.
  - `silent_server_fails`: no data for 60 seconds gives `Failed`. Make the limit a private field so the test uses 200 ms.
- [ ] **Step 3:** Run them. Expected: FAIL.
- [ ] **Step 4: Implement** with blocking `reqwest` on a worker thread that passes chunks through a channel. `next` waits on the channel in 20 ms slices and checks `control.allows(epoch)` each time. Endpoint: `/v1/chat/completions`.
- [ ] **Step 5:** Run them. Expected: PASS.
- [ ] **Step 6: Write `scripts/serve-hands.sh`:**

```bash
#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
exec llama-server --host 127.0.0.1 --port 18080 \
  -m models/Mage-VL-Cowork-Q8_0.gguf --mmproj models/mmproj-Mage-VL-Cowork-Q8_0.gguf \
  -c 32768 -np 1 --jinja --reasoning-format none
```

`--reasoning-format none` keeps the `<think>` text in the reply, which the parser and history need.

- [ ] **Step 7: Ask the user before downloading.** `brew install llama.cpp`, and from `huggingface.co/ggml-org/Mage-VL-Cowork-GGUF`: `Mage-VL-Cowork-Q8_0.gguf` (4.69 GB) and `mmproj-Mage-VL-Cowork-Q8_0.gguf` (0.35 GB), into `models/`.
- [ ] **Step 8:** Start the script, then run `curl -s 127.0.0.1:18080/health`. Expected: `{"status":"ok"}`. If the model type is not recognised, the Homebrew build predates llama.cpp pull request 31819: use `brew install --HEAD llama.cpp`.
- [ ] **Step 9:** Commit: `add model client`.

### Task 4: Seeing the screen, and an early reality check

**Files:**
- Create: `crates/enchant-mac/Cargo.toml`, `crates/enchant-mac/src/main.rs`, `crates/enchant-mac/src/body/capture.rs`, `scripts/make-app.sh`, `docs/results/early-check.md`

**Interfaces:**
- Consumes: `Point`, `parse_response` (Task 1), `Transcript` (Task 2), `LlamaServer` (Task 3)
- Produces:
```rust
pub struct Frame { pub jpeg: Vec<u8>, pub hash: u64, pub width: u32, pub height: u32 }  // size in points
pub enum CaptureError { NotAllowed, NoScreen, Failed(String) }
pub struct Screen;
impl Screen {
    pub fn main() -> Result<Self, CaptureError>;
    pub fn frame(&self) -> Result<Frame, CaptureError>;
    pub fn settle(&self, limit: Duration) -> Result<Frame, CaptureError>;  // waits for the picture to stop changing
    pub fn to_screen(&self, p: Point) -> (f64, f64);                       // allows for the black bar
}
```
Command: `enchant look "<request>"` captures the screen, asks the model for one step, and prints the reply, parsed actions and timings. It never acts.

- [ ] **Step 1: Write failing tests** for the parts that need no screen: `to_screen` maps (0,0) to (0,0) and (999,999) to (1511,981) on a 1512x982 screen; `settled` returns true after 3 equal hashes in a row.
- [ ] **Step 2: Implement.** Capture at 1920x1080, the size Hands was trained on, keeping the screen's shape and filling the rest with black (see `docs/results/early-check.md`), JPEG quality 95, main display only. Leave out Enchant's own windows by excluding our app in the content filter. `settle` samples every 50 ms. Use `screencapturekit` with feature `macos_15_0`. If its Swift part does not build with this Mac's toolchain, use `objc2-screen-capture-kit` 0.3.2 behind the same `Screen` type.
- [ ] **Step 3: Write `scripts/make-app.sh`.** It builds release, assembles `dist/Enchant.app` (identifier `os.enchant.mac`, `LSUIElement` true), and signs it with a certificate named `Enchant Dev`, failing with a clear message if it is missing. A fixed certificate matters: without one, macOS forgets the permissions after every build.
- [ ] **Step 4: The user does two things,** which must not be done for them: create the certificate by running `scripts/make-certificate.sh`, and allow Enchant under System Settings, Privacy & Security, Screen & System Audio Recording.
- [ ] **Step 5: Early check.** Prepare 10 ordinary screens (Finder, Safari, TextEdit, System Settings, Calculator, two each), with no private content visible. For each, run `dist/Enchant.app/Contents/MacOS/enchant look "Click <one named control>"` and note whether the point falls on that control, plus the timings. Record in `docs/results/early-check.md`.

  **Gate:** 7 of 10 or better, continue. Fewer, stop and tell the user before building more. The next model to try is ScaleCUA-9B.
- [ ] **Step 6:** Commit: `add screen capture and early check`.

### Task 5: Permission rules

**Files:**
- Create: `crates/enchant-core/src/safety/policy.rs`

**Interfaces:**
- Consumes: `Action` (Task 1)
- Produces:
```rust
pub enum Mode { Ask, Auto, Full }
#[derive(Default)] pub struct Target {
    pub app_id: Option<String>, pub app_name: Option<String>,
    pub role: Option<String>, pub label: Option<String>,
    pub secure: bool, pub own_window: bool,
}
pub enum Verdict { Allow, Ask(String), Refuse(String) }   // the text is shown to the user
pub struct Policy;
impl Policy {
    pub fn new(mode: Mode) -> Self;
    pub fn mode(&self) -> Mode;
    pub fn set_mode(&mut self, mode: Mode);               // called only by the bar
    pub fn check(&self, action: &Action, target: &Target) -> Verdict;
    pub fn allow_for_task(&mut self, action: &Action, target: &Target);  // this kind of action in this app
    pub fn end_task(&mut self);                           // forgets those
}
pub fn is_serious(label: &str) -> bool;
```
For clicks, scrolls and drags the target is what is under the (starting) point. For typing and keys it is the focused control.

**The rules, first match wins:**

1. Own window: Refuse. Typing or keys in a secure field: Refuse.
2. Wait, Screenshot, Terminate, Move: Allow.
3. Full: Allow.
4. Allowed for this task: Allow, but never for a serious label.
5. Ask mode: Ask.
6. Auto:
   - Scroll: Allow. Bash: Allow, because it runs in the sandbox from Task 8.
   - Click or Drag: serious label asks, no label asks, otherwise Allow.
   - Any typing or keys in a terminal app: Ask.
   - Return, or text containing a line break, in a browser, mail or chat app: Ask, unless the field is an address or search field.
   - `cmd+shift+delete` and `cmd+alt+delete`: Ask.
   - Other typing and keys: Allow.

Serious words, matched as whole words: send, post, publish, share, reply, pay, buy, purchase, order, checkout, subscribe, delete, erase, remove, empty trash, don't save, install, uninstall, allow, authorize, confirm, submit, sign, log out. In Turkish: gönder, paylaş, yayınla, yanıtla, öde, satın al, sipariş, abone ol, sil, kaldır, çöp sepetini boşalt, kaydetme, yükle, izin ver, onayla, çıkış yap.

App groups: terminals `com.apple.Terminal`, `com.googlecode.iterm2`, `com.microsoft.VSCode`; browsers `com.apple.Safari`, `com.google.Chrome`, `org.mozilla.firefox`, `org.torproject.torbrowser`; messaging `com.apple.mail`, `com.apple.MobileSMS`, `net.whatsapp.WhatsApp`.

- [ ] **Step 1: Write failing tests.** A table test `auto_rules` with one row per bullet above, plus:

```rust
#[test] fn serious_words() {
    for w in ["Send", "SEND NOW", "Don’t Save", "Don't Save", "Gönder", "SİL", "Satın Al"] { assert!(is_serious(w), "{w}"); }
    for w in ["Sender", "Signal", "Silver", "Postcode", "New Document"] { assert!(!is_serious(w), "{w}"); }
}
#[test] fn password_fields_refused_in_every_mode()
#[test] fn own_window_refused_in_every_mode()
#[test] fn full_allows_serious_click()
#[test] fn task_permission_does_not_cover_serious_labels()
#[test] fn task_permission_ends_with_task()
#[test] fn ask_mode_asks_for_a_harmless_click()
```

- [ ] **Step 2:** Run them. Expected: FAIL.
- [ ] **Step 3: Implement.** Before comparing, turn `İ`, `I` and `ı` into `i`, then lower-case, and turn `’` into `'`, on both sides.
- [ ] **Step 4:** Run them. Expected: PASS. Commit: `add permission rules`.

### Task 6: The task loop

**Files:**
- Create: `crates/enchant-core/src/task/agent.rs`, `crates/enchant-core/src/task/journal.rs`

**Interfaces:**
- Consumes: everything produced by Tasks 1, 2, 3 and 5
- Produces:
```rust
pub trait Body {
    fn look(&mut self) -> Result<(Vec<u8>, u64), String>;                 // settled JPEG and its hash
    fn target(&mut self, action: &Action) -> Target;
    fn unchanged(&mut self, action: &Action) -> bool;                     // does the spot still look as it did in the last look?
    fn act(&mut self, action: &Action, mode: Mode, control: &Control, epoch: u64) -> Result<Option<String>, String>;  // Some = shell output
}
pub struct Prompt { pub action: String, pub reason: String, pub app: Option<String> }
pub enum Answer { Once, ForTask, No }
pub trait Approver { fn ask(&mut self, prompt: &Prompt, control: &Control) -> Answer; }
pub enum Outcome { Done(Option<String>), Failed(String), Stopped, Declined(String), Stuck(String), StepLimit(String) }
pub struct Journal;  // one JSON line per event: time, task id, kind, detail
impl Journal { pub fn open(path: &Path) -> io::Result<Self>; pub fn write(&mut self, task: u64, kind: &str, detail: serde_json::Value); }
pub fn run_task(request: &str, model: &mut dyn Model, body: &mut dyn Body, approver: &mut dyn Approver,
                policy: &Mutex<Policy>, control: &Control, journal: &mut Journal, on_step: &mut dyn FnMut(usize, &str)) -> Outcome;
```

**How it behaves:**
- For every action, in order: `target`, `check`, ask if needed, `control.allows(epoch)`, `act`.
- Before the first action of a reply, and again after any question to the person, it also checks `unchanged`. If the spot changed, it drops the reply and looks again. Five times in a row gives `Stuck("The screen kept changing.")`. Later actions in a reply are not checked, because its own earlier ones change the screen.
- A stop at any point ends the task as `Stopped`.
- A reply that was dropped before any of it was carried out is not added to the history.
- An unreadable reply gets one new try, then `Failed`.
- "No" ends the task as `Declined`. A refusal by the rules ends it as `Failed`, with the reason.
- `Stuck`: the same actions twice in a row, with the same screen hash before each.
- Several shell commands in one reply have their outputs joined with line breaks.

- [ ] **Step 1: Write failing tests** with a scripted model, body and approver that record calls:
  - `clicks_then_finishes`: click, then terminate success gives `Done`, and `act` ran once.
  - `asks_before_a_serious_click`: with label "Send", `ask` is called before `act`.
  - `no_means_nothing_happens`: gives `Declined`, and `act` never ran.
  - `stop_between_actions`: a reply with 3 actions, stopped after the first, gives `Stopped` and 1 `act`.
  - `stop_while_thinking`: stopped during `next`; the late reply causes no `act`.
  - `stop_while_asking`: stopped during `ask`, which then answers `Once`; no `act`.
  - `looks_again_if_the_spot_changed`: `unchanged` false once gives two looks, and one `act`.
  - `looks_again_if_it_changed_during_a_question`.
  - `gives_up_if_the_screen_keeps_changing`: false five times gives `Stuck`, and no `act`.
  - `model_gone`: `Unreachable` on step 2 gives `Failed("The local model is not running.")` and no further `act`.
  - `one_bad_reply_is_retried`, `two_bad_replies_fail`, `same_step_twice_is_stuck`, `fifty_steps_is_the_limit`.
  - `journal_hides_nothing_but_secrets`: each action has a line with its verdict, and a refused password entry is logged without the text.
- [ ] **Step 2:** Run them. Expected: FAIL.
- [ ] **Step 3: Implement.** The loop is the only caller of `Body::act`.
- [ ] **Step 4:** Run `cargo test -p enchant-core`. Expected: all pass. Commit: `add task loop`.

> **Changed on 2026-12-22:** tasks 7 to 10 were rewritten around the shared view and the one small
> model. The first version is in git.

### Task 7: One step, for real (done)

`enchant do "<request>"` reads the front app, picks, checks permission and acts. Things are pressed
through Accessibility where possible, otherwise with the mouse, which then goes back to where it
was. Right before acting it checks that the thing is still what it was. Control+Escape stops it.

### Task 8: Several steps (mostly done)

- [x] Split a request into steps first. A split only counts if it says what the person said.
- [x] After each step: wait until the screen stands still, and read it again.
- [x] Press keys, scroll, open an app by name, and follow a file into its app.
- [ ] Requests that need thinking, such as "write an email to Ada about lunch". There the next step
      depends on what is on the screen, and the model has to know what was already done.
- [ ] Look further down the page if something cannot be found.
- [ ] A benchmark with whole tasks, next to `bench/pick.txt`.

### Task 9: Reading ahead

- [x] Between two steps, the model reads the new list while the screen still settles.
- [x] Read the front app and its menus when you open the bar, while you type. Reading it all day
  would cost battery and privacy, and gain nothing.
- [ ] Do the same with the picture, so that the 2 seconds for a new one are hidden.

### Task 10: The app

- [x] The bar: type a request, see what it does, the Stop button, the three modes.
- [x] It starts the model by itself, and the model ends with it, also after a crash.
- [ ] The 20 everyday tasks from the design, and the decision for phase 1.
