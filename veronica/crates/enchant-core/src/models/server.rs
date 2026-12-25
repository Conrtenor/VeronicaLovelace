//! Talks to the model, which runs in `llama-server` on this machine.

use crate::action::Way;
use crate::hearing::Request;
use crate::hearing::tongues::is_like_an_order;
use crate::models::answerer::{self, Who};
use crate::models::calendar::Day;
use crate::models::fold;
use crate::models::form::{self, Form};
use crate::models::icons::Icons;
use crate::models::looker::{self, Place, Seen};
use crate::models::matcher::SUBMENU;
use crate::models::meaning;
use crate::models::picker::{self, Choice, Pick};
use crate::models::planner;
use crate::models::reader::{Reader, Said, Translated};
use crate::models::splitter::{self, Step};
use crate::models::wording;
use crate::models::{asked, system};
use crate::safety::control::Control;
use crate::task::agent::{Mind, Outcome};
use crate::task::long::{Helper, Lesson};
use crate::view::{Item, View};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
pub enum ModelError {
    /// Nothing is listening. The model has not been started.
    Unreachable,
    /// The person said stop.
    Interrupted,
    /// It should have said yes or no, and said something else.
    Unclear,
    Failed(String),
}

pub struct LlamaServer {
    port: u16,
    /// How long the server may stay silent before we give up.
    patience: Duration,
    /// What to read ahead, with the number of questions so far.
    ahead: Sender<(u64, Value)>,
    questions: Arc<AtomicU64>,
    icons: Icons,
    /// The one who answers questions, if there is one on this computer.
    reader: Option<Reader>,
    /// Which way it scrolled last.
    way: Option<Way>,
    scrolled: bool,
}

/// How often a waiting task checks whether it was told to stop.
const TICK: Duration = Duration::from_millis(20);

/// The model remembers eight conversations, so that none of them pushes another one out.
const LIST: u8 = 0;
const PICTURE: u8 = 1;
const CHECK: u8 = 2;
const SPLIT: u8 = 3;
const MENUS: u8 = 4;
const MENU_CHECK: u8 = 5;
const FORM: u8 = 6;
const MEANING: u8 = 7;
/// Questions are only asked here if the reader cannot answer, so they borrow a place that is rarely used.
const READ: u8 = MENU_CHECK;

impl LlamaServer {
    pub fn new(port: u16) -> Self {
        let (ahead, waiting) = channel();
        let questions = Arc::new(AtomicU64::new(0));
        let so_far = questions.clone();
        thread::spawn(move || read_what_comes(port, &waiting, &so_far));
        Self {
            port,
            patience: Duration::from_secs(60),
            ahead,
            questions,
            icons: Icons::default(),
            reader: None,
            way: None,
            scrolled: false,
        }
    }

    /// The same, but it keeps the names of icons in this file, also after Veronica ends.
    pub fn remembering(self, file: &Path) -> io::Result<Self> {
        let icons = Icons::open(file, looker::way())?;
        Ok(Self { icons, ..self })
    }

    /// The same, with someone else to answer questions.
    pub fn with_reader(self, reader: Option<Reader>) -> Self {
        Self { reader, ..self }
    }

    /// Is the model loaded and listening?
    pub fn ready(&self) -> bool {
        let url = format!("http://127.0.0.1:{}/health", self.port);
        agent(Duration::from_secs(1))
            .get(url)
            .call()
            .is_ok_and(|r| r.status() == 200)
    }

    /// A short answer that has to follow `grammar`, and how likely the model found it. With an empty grammar it only reads the
    /// prompt, so that a later question starting the same way is answered faster.
    pub fn answer(
        &self,
        slot: u8,
        prompt: &str,
        grammar: &str,
        control: &Control,
        epoch: u64,
    ) -> Result<(String, f64), ModelError> {
        let (said, words) = self.answer_with_words(slot, prompt, grammar, control, epoch)?;
        Ok((said, how_likely(&words)))
    }

    /// The answer, and each of its words with how likely that was.
    fn answer_with_words(
        &self,
        slot: u8,
        prompt: &str,
        grammar: &str,
        control: &Control,
        epoch: u64,
    ) -> Result<(String, Value), ModelError> {
        let mut body = json!({
            "prompt": prompt, "n_predict": 0, "temperature": 0, "cache_prompt": true, "id_slot": slot
        });
        if !grammar.is_empty() {
            body["n_predict"] = json!(300);
            body["n_probs"] = json!(1);
            body["grammar"] = json!(grammar);
        }
        let mut reply = self.ask("completion", body, control, epoch)?;
        let said = reply["content"].as_str().unwrap_or_default().to_owned();
        Ok((said, reply["completion_probabilities"].take()))
    }

    /// How likely it says yes and not no, from 0 to 1.
    fn chance_of_yes(
        &self,
        slot: u8,
        prompt: &str,
        control: &Control,
        epoch: u64,
    ) -> Result<f64, ModelError> {
        let body = json!({
            "prompt": prompt, "n_predict": 1, "n_probs": 20, "temperature": 0, "cache_prompt": true,
            "id_slot": slot
        });
        let reply = self.ask("completion", body, control, epoch)?;
        share_of_yes(&reply["completion_probabilities"][0]["top_logprobs"])
    }

    /// A question that can hold pictures.
    fn chat(
        &self,
        messages: &Value,
        more: Value,
        control: &Control,
        epoch: u64,
    ) -> Result<Value, ModelError> {
        let mut body = json!({
            "messages": messages, "temperature": 0, "cache_prompt": true, "id_slot": PICTURE
        });
        for (name, value) in more.as_object().into_iter().flatten() {
            body[name] = value.clone();
        }
        let mut reply = self.ask("v1/chat/completions", body, control, epoch)?;
        Ok(reply["choices"][0].take())
    }

    /// Lets the model read a screen, and waits for it.
    pub fn read(&self, view: &View, control: &Control, epoch: u64) -> Result<(), ModelError> {
        self.answer(LIST, &picker::screen_part(view), "", control, epoch)
            .map(drop)
    }

    /// Lets the model learn what is the same in every question, so that the first one is as fast
    /// as the others.
    pub fn warm_up(&self) -> Result<(), ModelError> {
        let lessons = [
            (LIST, &*picker::LESSON),
            (CHECK, &*picker::CHECK_LESSON),
            (SPLIT, &*splitter::LESSON),
            (MENUS, &*picker::LESSON),
            (MENU_CHECK, &*picker::MENU_LESSON),
            (FORM, &*form::LESSON),
            (MEANING, &*meaning::LESSON),
        ];
        for (slot, lesson) in lessons {
            post(&completion(self.port), &only_read(slot, lesson).to_string())?;
            // Without this it would only be slower after it slept.
            let _ = keep_lesson(self.port, slot, "save");
        }
        Ok(())
    }

    /// After a while without work the model sleeps, to give its memory back. This wakes it, and gives it its lessons back, in
    /// about half a second. It does nothing if the model is awake.
    pub fn rouse(&self) {
        rouse(self.port);
    }

    /// The same, while something else goes on.
    pub fn rouse_meanwhile(&self) -> thread::JoinHandle<()> {
        let port = self.port;
        thread::spawn(move || rouse(port))
    }

    /// For picking things on behalf of one task.
    pub fn during<'a>(&'a self, control: &'a Control, epoch: u64) -> During<'a> {
        During {
            server: self,
            slot: LIST,
            check: CHECK,
            control,
            epoch,
        }
    }

    /// For picking things from this view on behalf of one task.
    pub fn for_picking<'a>(&'a self, view: &View, control: &'a Control, epoch: u64) -> During<'a> {
        let mut ask = self.during(control, epoch);
        (ask.slot, ask.check) = places_for(view);
        ask
    }

    /// For splitting a request on behalf of one task.
    pub fn splitting<'a>(&'a self, control: &'a Control, epoch: u64) -> During<'a> {
        During {
            slot: SPLIT,
            ..self.during(control, epoch)
        }
    }

    /// For making a plan on behalf of one task. This shares its place with other languages, which are as rare.
    pub fn planning<'a>(&'a self, control: &'a Control, epoch: u64) -> During<'a> {
        During {
            slot: MEANING,
            ..self.during(control, epoch)
        }
    }

    /// For finding a place for every detail on behalf of one task.
    pub fn filling<'a>(&'a self, control: &'a Control, epoch: u64) -> During<'a> {
        During {
            slot: FORM,
            ..self.during(control, epoch)
        }
    }

    /// The same request in English. Nobody knows the language of what you typed, but it is one of those in `among`.
    pub fn in_english(
        &mut self,
        request: &Request,
        among: &[String],
        control: &Control,
        epoch: u64,
    ) -> Result<String, ModelError> {
        let said = &request.text;
        let known = Some(request.language.as_str()).filter(|language| !language.is_empty());
        // Germans say "scroll" too.
        let is_plain =
            is_like_an_order("en", said) && fold(said).first().is_some_and(|word| word != "scroll");
        if known == Some("en") || known.is_none() && is_plain {
            return Ok(said.clone());
        }
        self.asked();
        let translated = match &mut self.reader {
            Some(reader) => reader.translate(said, known, among, control, epoch),
            None => Err(ModelError::Unreachable),
        };
        let Translated { language, english } = match translated {
            Err(ModelError::Interrupted) => return Err(ModelError::Interrupted),
            // Typed, it is most likely English.
            Err(_) => Translated {
                language: known.unwrap_or("en").into(),
                english: None,
            },
            Ok(translated) => translated,
        };
        // "Burak hey" can be anything, and stays the same.
        if language == "en"
            || known.is_none() && english.as_deref().is_some_and(|same| fold(same) == fold(said))
        {
            return Ok(said.clone());
        }
        let mut ask = During {
            slot: MEANING,
            ..self.during(control, epoch)
        };
        meaning::in_english(said, &language, english.as_deref(), &mut ask)
    }

    /// From now on, what it was told to read ahead only takes time away from this question.
    fn asked(&self) {
        self.questions.fetch_add(1, SeqCst);
    }

    fn ask(&self, path: &str, body: Value, control: &Control, epoch: u64) -> Result<Value, ModelError> {
        let url = format!("http://127.0.0.1:{}/{path}", self.port);
        // On its own thread, so that waiting for it can be stopped.
        let (done, answer) = channel();
        thread::spawn(move || {
            let read = |mut r: ureq::http::Response<ureq::Body>| r.body_mut().read_to_string().map_err(lost);
            let _ = done.send(post(&url, &body.to_string()).and_then(read));
        });
        let begun = Instant::now();
        while control.allows(epoch) {
            match answer.recv_timeout(TICK) {
                Ok(text) => return serde_json::from_str(&text?).map_err(lost),
                Err(_) if begun.elapsed() > self.patience => {
                    return Err(ModelError::Failed("the model stopped answering".into()));
                }
                Err(_) => {}
            }
        }
        Err(ModelError::Interrupted)
    }
}

/// Answers the questions of a long task.
pub struct LongTask<'a> {
    pub server: &'a mut LlamaServer,
    pub control: &'a Control,
    pub epoch: u64,
}

impl LongTask<'_> {
    /// These places in memory are for lists and menus. A long task needs them for a while.
    fn slot(lesson: Lesson) -> u8 {
        match lesson {
            Lesson::Step | Lesson::Form | Lesson::Press | Lesson::Belongs => MENUS,
            Lesson::Go | Lesson::Part | Lesson::Again => MENU_CHECK,
            Lesson::Fits => FORM,
        }
    }

    fn prompt(lesson: Lesson, question: &str) -> String {
        let turn = |(question, answer): (&str, &str)| format!("{}{answer}<|im_end|>\n", asked(question));
        let examples: String = lesson.examples().map(turn).collect();
        // Only the marks between speakers matter here. The screen keeps its quotes.
        let question = question.replace("<|", "(").replace("|>", ")");
        format!("{}{examples}{}", system(lesson.rules()), asked(&question))
    }

    fn fill(&mut self, rules: &str, prompt: &str, shape: &Value) -> Result<Value, Outcome> {
        let reader = self.server.reader.as_mut();
        let reader = reader.ok_or_else(|| Outcome::Failed("Long tasks need Apple Intelligence.".into()))?;
        reader
            .fill(rules, prompt, shape, self.control, self.epoch)
            .map_err(Outcome::from)
    }
}

impl Helper for LongTask<'_> {
    fn say(&mut self, lesson: Lesson, question: &str, grammar: &str) -> Result<String, Outcome> {
        let (slot, prompt) = (Self::slot(lesson), Self::prompt(lesson, question));
        let (said, _) = self
            .server
            .answer(slot, &prompt, grammar, self.control, self.epoch)?;
        Ok(said.trim().into())
    }
    fn likely(&mut self, lesson: Lesson, question: &str) -> Result<f64, Outcome> {
        let (slot, prompt) = (Self::slot(lesson), Self::prompt(lesson, question));
        match self.server.chance_of_yes(slot, &prompt, self.control, self.epoch) {
            // It began to say something else, so it is not sure of a yes.
            Err(ModelError::Unclear) => Ok(0.0),
            chance => Ok(chance?),
        }
    }
    fn read(&mut self, question: &str, page: &str, today: Day) -> Result<Option<String>, Outcome> {
        let prompt = format!(
            "Question: {question}\n\nToday is {}.\n\nPage:\n{page}",
            today.in_full()
        );
        let shape = json!([
            {"name": "found", "about": "Does this page answer the question?", "any": ["yes", "no"]},
            {"name": "answer", "about": "The answer, in the words of the page. Empty if it is not there."}
        ]);
        let said = self.fill(READ_PAGE, &prompt, &shape)?;
        let answer = said["answer"]
            .as_str()
            .filter(|answer| said["found"] == "yes" && !answer.is_empty());
        Ok(answer.map(str::to_owned))
    }
    fn things(&mut self, wanted: &str, page: &str) -> Result<Vec<String>, Outcome> {
        let shape = json!([{"name": "things", "about": "Every thing asked for, word for word", "many": 12}]);
        let said = self.fill(
            LIST_THINGS,
            &format!("Asked for: {wanted}\n\nText:\n{page}"),
            &shape,
        )?;
        let things = said["things"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str);
        Ok(things.map(str::to_owned).collect())
    }
}

const READ_PAGE: &str = "You get a page and a question. Answer only from the page, in one short sentence with all \
names, numbers, dates and times that belong to it. Compare numbers carefully. If the page does not say it, found is no.";
const LIST_THINGS: &str = "You get a text and a question for a list. Give every thing that is asked for, in the words \
of the text, one for each. Give nothing that is not asked for. If the text has none, give an empty list.";

pub struct During<'a> {
    server: &'a LlamaServer,
    slot: u8,
    check: u8,
    control: &'a Control,
    epoch: u64,
}

impl picker::Ask for During<'_> {
    type Error = ModelError;
    fn answer(&mut self, prompt: &str, grammar: &str) -> Result<(String, f64), ModelError> {
        self.server
            .answer(self.slot, prompt, grammar, self.control, self.epoch)
    }
    fn lines(&mut self, prompt: &str, grammar: &str) -> Result<Vec<(String, f64)>, ModelError> {
        let server = self.server;
        let (said, words) = server.answer_with_words(self.slot, prompt, grammar, self.control, self.epoch)?;
        Ok(each_line(&said, &words))
    }
    fn sure(&mut self, prompt: &str) -> Result<f64, ModelError> {
        self.server
            .chance_of_yes(self.check, prompt, self.control, self.epoch)
    }
}

impl looker::Ask for During<'_> {
    type Error = ModelError;
    fn answer(&mut self, messages: &Value, grammar: &str, most: usize) -> Result<String, ModelError> {
        let more = json!({"grammar": grammar, "max_tokens": most});
        let reply = self.server.chat(messages, more, self.control, self.epoch)?;
        let text = reply["message"]["content"].as_str();
        Ok(text.unwrap_or_default().to_owned())
    }
    fn sure(&mut self, messages: &Value) -> Result<f64, ModelError> {
        let more = json!({"max_tokens": 1, "logprobs": true, "top_logprobs": 20});
        let reply = self.server.chat(messages, more, self.control, self.epoch)?;
        share_of_yes(&reply["logprobs"]["content"][0]["top_logprobs"])
    }
}

impl Mind for LlamaServer {
    fn plan(
        &mut self,
        request: &str,
        control: &Control,
        epoch: u64,
    ) -> Result<Vec<planner::Part>, ModelError> {
        self.asked();
        planner::plan(request, &mut self.planning(control, epoch))
    }
    fn helper<'a>(&'a mut self, control: &'a Control, epoch: u64) -> Option<Box<dyn Helper + 'a>> {
        self.asked();
        Some(Box::new(LongTask {
            server: self,
            control,
            epoch,
        }))
    }
    fn planned(&mut self) {
        let port = self.port;
        // What these places in memory knew about lists and menus comes back for the next simple request.
        thread::spawn(move || {
            for slot in [MENUS, MENU_CHECK, FORM] {
                let _ = keep_lesson(port, slot, "restore");
            }
        });
    }
    fn way(&mut self) -> &mut Option<Way> {
        &mut self.way
    }
    fn scrolled(&mut self) -> &mut bool {
        &mut self.scrolled
    }
    fn read_ahead(&mut self, view: &View) {
        let list = (places_for(view).0, picker::screen_part(view));
        let form = form::screen_part(view).map(|part| (FORM, part));
        for (slot, part) in [Some(list), form].into_iter().flatten() {
            let _ = self
                .ahead
                .send((self.questions.load(SeqCst), only_read(slot, &part)));
        }
    }

    fn split(
        &mut self,
        request: &str,
        is_app: &dyn Fn(&str) -> bool,
        control: &Control,
        epoch: u64,
    ) -> Result<Vec<Step>, ModelError> {
        self.asked();
        splitter::split(request, is_app, &mut self.splitting(control, epoch))
    }

    fn pick(
        &mut self,
        view: &View,
        request: &str,
        control: &Control,
        epoch: u64,
    ) -> Result<Choice, ModelError> {
        self.asked();
        picker::decide(view, request, &mut self.for_picking(view, control, epoch))
    }

    fn fill(
        &mut self,
        view: &View,
        request: &str,
        control: &Control,
        epoch: u64,
    ) -> Result<Form, ModelError> {
        self.asked();
        form::fill(view, request, &mut self.filling(control, epoch))
    }

    fn leads_to(
        &mut self,
        view: &View,
        question: &str,
        control: &Control,
        epoch: u64,
    ) -> Result<Option<Pick>, ModelError> {
        self.asked();
        // The list with everything stays in its place, for what you say next.
        let mut ask = self.during(control, epoch);
        ask.slot = READ;
        picker::leads_to(view, question, &mut ask)
    }

    fn answer_from(
        &mut self,
        who: Who,
        prompt: &str,
        control: &Control,
        epoch: u64,
    ) -> Result<Said, ModelError> {
        self.asked();
        match (who, &mut self.reader) {
            (Who::Reader, None) => Err(ModelError::Unreachable),
            (Who::Reader, Some(reader)) => reader.ask(answerer::RULES, prompt, control, epoch),
            (Who::Second, _) => {
                let messages = json!([
                    {"role": "system", "content": answerer::RULES}, {"role": "user", "content": prompt}
                ]);
                let more = json!({"id_slot": READ, "max_tokens": 120});
                let reply = self.chat(&messages, more, control, epoch)?;
                let answer = reply["message"]["content"].as_str().unwrap_or_default();
                Ok(Said {
                    lines: vec![],
                    answer: answer.into(),
                })
            }
        }
    }

    fn usual_name(&mut self, request: &str, control: &Control, epoch: u64) -> Result<String, ModelError> {
        self.asked();
        // Both questions are rare, so they share a place in memory.
        wording::usual_name(request, &mut self.splitting(control, epoch))
    }

    fn knows(&self, look: u64) -> Option<String> {
        self.icons.name(look).map(str::to_owned)
    }

    fn remember(&mut self, look: u64, name: String) {
        self.icons.add([(look, name)]);
    }

    fn learn(&mut self, png: &[u8], look: u64, control: &Control, epoch: u64) -> Result<(), ModelError> {
        let name = looker::name(png, &mut self.during(control, epoch))?;
        self.icons.add([(look, name)]);
        Ok(())
    }

    fn point(
        &mut self,
        png: &[u8],
        request: &str,
        control: &Control,
        epoch: u64,
    ) -> Result<Place, ModelError> {
        self.asked();
        looker::point(png, request, &mut self.during(control, epoch))
    }

    fn find(
        &mut self,
        png: &[u8],
        request: &str,
        control: &Control,
        epoch: u64,
    ) -> Result<Option<Seen>, ModelError> {
        looker::find(png, request, &mut self.during(control, epoch))
    }
}

fn completion(port: u16) -> String {
    format!("http://127.0.0.1:{port}/completion")
}

fn lesson_file(slot: u8) -> String {
    format!("lesson-{slot}.bin")
}

/// Writes down what the model knows in this place, or reads it again.
fn keep_lesson(port: u16, slot: u8, action: &str) -> Result<(), ModelError> {
    let url = format!("http://127.0.0.1:{port}/slots/{slot}?action={action}");
    post(&url, &json!({"filename": lesson_file(slot)}).to_string()).map(drop)
}

/// What a server says about itself.
pub(super) fn about(port: u16) -> Option<Value> {
    let request = agent(Duration::from_secs(1)).get(format!("http://127.0.0.1:{port}/props"));
    let mut reply = allowed(request, key().as_deref()).call().ok()?;
    serde_json::from_str(&reply.body_mut().read_to_string().ok()?).ok()
}

fn rouse(port: u16) {
    if about(port).is_some_and(|props| props["is_sleeping"] == true) {
        // The first one wakes it. What cannot be read again is learned with the next question.
        for slot in [LIST, SPLIT, CHECK, MENUS, MENU_CHECK, FORM, MEANING] {
            let _ = keep_lesson(port, slot, "restore");
        }
    }
}

/// Asks nothing. A later question that starts the same way is answered faster.
fn only_read(slot: u8, prompt: &str) -> Value {
    json!({
        "prompt": prompt, "n_predict": 0, "temperature": 0, "cache_prompt": true, "id_slot": slot
    })
}

/// Where questions about this view are remembered, and the check for them. One menu is short, so it
/// goes where the screen is. All of them together take over a second to read again.
fn places_for(view: &View) -> (u8, u8) {
    let menu = |item: &Item| item.name.split(SUBMENU).next().map(str::to_owned);
    match (view.items.first(), view.items.last()) {
        (Some(first), Some(last)) if first.kind == "menu item" => {
            let one = menu(first) == menu(last);
            (if one { LIST } else { MENUS }, MENU_CHECK)
        }
        _ => (LIST, CHECK),
    }
}

/// Reads one thing after the other. Once a question was asked, or something newer came for the same
/// place, it is no longer worth the time.
fn read_what_comes(port: u16, waiting: &Receiver<(u64, Value)>, questions: &AtomicU64) {
    let mut next: VecDeque<(u64, Value)> = VecDeque::new();
    while let Some(first) = next.pop_front().or_else(|| waiting.recv().ok()) {
        next.extend(waiting.try_iter());
        let newer = next.iter().any(|(_, body)| body["id_slot"] == first.1["id_slot"]);
        if !newer && first.0 == questions.load(SeqCst) {
            // If this goes wrong, the question itself will tell.
            let _ = post(&completion(port), &first.1.to_string());
        }
    }
}

/// How much of "yes" and "no" together is "yes", from the words it was most likely to say.
fn share_of_yes(words: &Value) -> Result<f64, ModelError> {
    let chance = |word: &str| -> f64 {
        let is = |w: &&Value| {
            w["token"]
                .as_str()
                .is_some_and(|t| t.trim().eq_ignore_ascii_case(word))
        };
        let same = words.as_array().into_iter().flatten().filter(is);
        same.filter_map(|w| w["logprob"].as_f64()).map(f64::exp).sum()
    };
    let (yes, no) = (chance("yes"), chance("no"));
    if yes + no > 0.0 {
        Ok(yes / (yes + no))
    } else if words.as_array().is_some_and(|words| !words.is_empty()) {
        Err(ModelError::Unclear)
    } else {
        Err(ModelError::Failed("the model did not answer the check".into()))
    }
}

fn agent(limit: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .proxy(None) // never let a system proxy see the screen
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(1)))
        .timeout_global(Some(limit))
        .build()
        .into()
}

fn lost(why: impl std::fmt::Display) -> ModelError {
    ModelError::Failed(format!("the model connection was lost: {why}"))
}

/// `serve-model.sh` makes this key. Without it every website in the browser could ask the model, and find out from what it
/// remembers what is on the screen.
fn key_in(home: &Path) -> Option<String> {
    let file = home.join("Library/Application Support/Veronica/model.key");
    let key = std::fs::read_to_string(file).ok()?.trim().to_owned();
    (!key.is_empty()).then_some(key)
}

fn key() -> Option<String> {
    key_in(Path::new(&std::env::var_os("HOME")?))
}

fn allowed<B>(request: ureq::RequestBuilder<B>, key: Option<&str>) -> ureq::RequestBuilder<B> {
    match key {
        Some(key) => request.header("Authorization", format!("Bearer {key}")),
        None => request,
    }
}

pub(super) fn post(url: &str, body: &str) -> Result<ureq::http::Response<ureq::Body>, ModelError> {
    send(url, body, key().as_deref())
}

fn send(url: &str, body: &str, key: Option<&str>) -> Result<ureq::http::Response<ureq::Body>, ModelError> {
    let request = agent(Duration::from_secs(300)).post(url);
    let sent = allowed(request, key)
        .header("Content-Type", "application/json")
        .send(body);
    let mut response = sent.map_err(|e| match e {
        ureq::Error::ConnectionFailed => ModelError::Unreachable,
        ureq::Error::Io(io) if io.kind() == std::io::ErrorKind::ConnectionRefused => ModelError::Unreachable,
        other => lost(other),
    })?;
    if response.status() != 200 {
        let why = response.body_mut().read_to_string().unwrap_or_default();
        return Err(ModelError::Failed(format!(
            "the model refused the request: {why}"
        )));
    }
    Ok(response)
}

/// The lines of an answer, and how likely it found each of them. That a line ends is not its choice.
fn each_line(said: &str, words: &Value) -> Vec<(String, f64)> {
    let words = words.as_array().map(Vec::as_slice).unwrap_or_default();
    let ends = |word: &Value| word["token"].as_str().is_some_and(|token| token.ends_with('\n'));
    let mut likely = words
        .split(ends)
        .filter(|line| !line.is_empty())
        .map(|line| how_likely(&json!(line)));
    let lines = said.lines().filter(|line| !line.is_empty());
    lines
        .map(|line| (line.to_owned(), likely.next().unwrap_or(0.0)))
        .collect()
}

/// How likely it found its whole answer, from 0 to 1. A line ends the answer, and that it ends there
/// is not the model's choice but the grammar's. 0 if it does not say.
fn how_likely(words: &Value) -> f64 {
    let words = words.as_array().map(Vec::as_slice).unwrap_or_default();
    let answer = words.iter().take_while(|word| word["token"] != "\n");
    let whole: Option<f64> = answer.map(|word| word["logprob"].as_f64()).sum();
    whole.filter(|_| !words.is_empty()).map_or(0.0, f64::exp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};

    /// Answers one request with `answer`. Returns the port and the request's path and body.
    fn server(answer: impl FnOnce(&mut TcpStream) + Send + 'static) -> (u16, Receiver<(String, String)>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, rx) = channel();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let (mut path, mut length) = (String::new(), 0);
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if path.is_empty() {
                    path = line.split(' ').nth(1).unwrap().to_owned();
                }
                if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                    length = n.trim().parse().unwrap();
                }
                if line == "\r\n" {
                    break;
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let _ = tx.send((path, String::from_utf8(body).unwrap()));
            answer(&mut stream);
        });
        (port, rx)
    }
    fn ask(port: u16) -> Result<(String, f64), ModelError> {
        let control = Control::new();
        let task = control.start();
        LlamaServer::new(port).answer(LIST, "Question", "root ::= x", &control, task)
    }

    #[test]
    fn brings_the_key_that_only_this_person_can_read() {
        let home = tempfile::tempdir().unwrap();
        assert_eq!(key_in(home.path()), None);
        let folder = home.path().join("Library/Application Support/Veronica");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("model.key"), "abc123\n").unwrap();
        assert_eq!(key_in(home.path()).as_deref(), Some("abc123"));

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/completion", listener.local_addr().unwrap());
        let asked = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let lines = BufReader::new(stream.try_clone().unwrap()).lines();
            let head: Vec<String> = lines
                .map_while(Result::ok)
                .take_while(|line| !line.is_empty())
                .collect();
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}");
            head.join("\n").to_lowercase()
        });
        send(&url, "{}", Some("abc123")).unwrap();
        assert!(asked.join().unwrap().contains("authorization: bearer abc123"));
        // Otherwise every website in the browser could ask it, too.
        let script = include_str!("../../../../scripts/serve-model.sh");
        assert!(script.contains("--api-key-file \"$key\""));
    }

    #[test]
    fn nothing_listening_is_unreachable() {
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let begun = Instant::now();
        assert_eq!(ask(port), Err(ModelError::Unreachable));
        assert!(begun.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn server_errors_are_reported() {
        let (port, _) = server(|s| {
            let body = r#"{"error":{"message":"context too long"}}"#;
            let _ = write!(
                s,
                "HTTP/1.1 400 Bad Request\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
        });
        assert!(matches!(ask(port), Err(ModelError::Failed(why)) if why.contains("context too long")));
    }

    #[test]
    fn a_reply_that_breaks_off_is_a_failure() {
        let (port, _) = server(|s| {
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 90\r\n\r\n{\"content\":\"click the");
        });
        assert!(matches!(ask(port), Err(ModelError::Failed(_))));
    }

    #[test]
    fn silent_server_fails() {
        let (port, _) = server(|_| thread::sleep(Duration::from_secs(3)));
        let control = Control::new();
        let task = control.start();
        let model = LlamaServer {
            port,
            patience: Duration::from_millis(200),
            ..LlamaServer::new(port)
        };
        let begun = Instant::now();
        let got = model.answer(LIST, "", "", &control, task);
        assert!(matches!(got, Err(ModelError::Failed(_))));
        assert!(begun.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn short_answers_follow_the_grammar_and_reuse_what_was_read() {
        let (port, requests) = server(|s| {
            // Of the new line and what follows it only knows that the grammar asked for them.
            let body = r#"{"content":"click it\n","completion_probabilities":[
                {"token":"click","logprob":-0.7},{"token":" it","logprob":-0.3},
                {"token":"\n","logprob":-13.5},{"token":"","logprob":-0.5}]}"#;
            let _ = write!(
                s,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
        });
        let control = Control::new();
        let task = control.start();
        let got = LlamaServer::new(port).answer(LIST, "Question", "root ::= x", &control, task);
        let (said, likely) = got.unwrap();
        assert_eq!(said, "click it\n");
        assert!((likely - (-1.0f64).exp()).abs() < 1e-9, "{likely}");
        let (path, body) = requests.recv().unwrap();
        let body: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(path, "/completion");
        assert_eq!(
            (&body["prompt"], &body["grammar"]),
            (&json!("Question"), &json!("root ::= x"))
        );
        assert_eq!(
            (&body["cache_prompt"], &body["temperature"]),
            (&json!(true), &json!(0))
        );
        assert_eq!(body["n_probs"], 1);
    }

    #[test]
    fn an_answer_without_its_likelihood_is_not_a_sure_one() {
        let nothing = json!({"content": "click it"});
        assert_eq!(how_likely(&nothing["completion_probabilities"]), 0.0);
        assert_eq!(how_likely(&json!([{"token": "click"}])), 0.0);
    }

    #[test]
    fn every_line_of_an_answer_has_its_own_likelihood() {
        let word = |token: &str, chance: f64| json!({"token": token, "logprob": chance.ln()});
        let words = json!([
            word("one", 0.5),
            word(" two", 0.5),
            word("\n", 0.1),
            word("three", 0.8),
            word("\"\n", 0.1),
            word("four", 0.7)
        ]);
        let lines = each_line("one two\nthree\"\n\nfour", &words);
        let said: Vec<&str> = lines.iter().map(|(line, _)| line.as_str()).collect();
        assert_eq!(said, ["one two", "three\"", "four"]);
        for ((_, likely), right) in lines.iter().zip([0.25, 0.8, 0.7]) {
            assert!((likely - right).abs() < 1e-9, "{likely}");
        }
        // Without them nothing is likely.
        assert_eq!(each_line("one", &json!(null)), [("one".to_owned(), 0.0)]);
    }

    #[test]
    fn questions_about_pictures_have_their_own_place_in_memory() {
        let reply = |choice: &str| {
            let body = format!(r#"{{"choices":[{choice}]}}"#);
            server(move |s| {
                let _ = write!(
                    s,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
            })
        };
        let control = Control::new();
        let task = control.start();
        let messages = json!([{"role": "user", "content": "Is it there?"}]);
        let sent = |requests: Receiver<(String, String)>| -> Value {
            let (path, body) = requests.recv().unwrap();
            assert_eq!(path, "/v1/chat/completions");
            serde_json::from_str(&body).unwrap()
        };

        let (port, requests) = reply(r#"{"message":{"content":"12, 3]"}}"#);
        let got = looker::Ask::answer(
            &mut LlamaServer::new(port).during(&control, task),
            &messages,
            "root ::= x",
            40,
        );
        assert_eq!(got, Ok("12, 3]".into()));
        let body = sent(requests);
        assert_eq!(
            (&body["messages"], &body["grammar"]),
            (&messages, &json!("root ::= x"))
        );
        assert_eq!((&body["id_slot"], &body["max_tokens"]), (&json!(1), &json!(40)));

        let words = r#"[{"token":"yes","logprob":0.0},{"token":"no","logprob":0.0}]"#;
        let (port, requests) = reply(&format!(
            r#"{{"logprobs":{{"content":[{{"top_logprobs":{words}}}]}}}}"#
        ));
        let got = looker::Ask::sure(&mut LlamaServer::new(port).during(&control, task), &messages);
        assert_eq!(got, Ok(0.5));
        let body = sent(requests);
        assert_eq!((&body["id_slot"], &body["top_logprobs"]), (&json!(1), &json!(20)));
    }

    /// Answers this many requests, and tells what they were.
    fn busy_server(times: usize) -> (u16, Receiver<Value>) {
        let (port, asked) = server_saying("{}", times);
        let (tx, rx) = channel();
        thread::spawn(move || asked.iter().try_for_each(|(_, body)| tx.send(body)));
        (port, rx)
    }

    /// The same with this answer. It also tells the path and what it was asked with.
    fn server_saying(answer: &'static str, times: usize) -> (u16, Receiver<(String, Value)>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, rx) = channel();
        thread::spawn(move || {
            for _ in 0..times {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let (mut path, mut line, mut length) = (String::new(), String::new(), 0);
                reader.read_line(&mut path).unwrap();
                while reader.read_line(&mut line).unwrap() > 2 {
                    if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                        length = n.trim().parse().unwrap();
                    }
                    line.clear();
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                thread::sleep(Duration::from_millis(10));
                let path = path.split(' ').nth(1).unwrap().to_owned();
                let _ = tx.send((path, serde_json::from_slice(&body).unwrap_or_default()));
                let length = answer.len();
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {length}\r\n\r\n{answer}"
                );
            }
        });
        (port, rx)
    }

    #[test]
    fn reads_ahead_one_after_the_other() {
        let view = |window: &str, kind: &str| View {
            window: window.into(),
            items: vec![
                Item {
                    name: "Zoom In".into(),
                    kind: kind.into(),
                    ..Item::default()
                };
                2
            ]
            .into_iter()
            .zip(["File › ", "View › "])
            .map(|(item, menu)| Item {
                name: menu.to_owned() + &item.name,
                ..item
            })
            .collect(),
            ..View::default()
        };
        let (port, asked) = busy_server(4);
        let mut model = LlamaServer::new(port);
        model.read_ahead(&view("Page", "button"));
        model.read_ahead(&view("menus", "menu item"));
        let next = || asked.recv_timeout(Duration::from_secs(5)).unwrap();
        for (slot, window) in [(LIST, "Page"), (MENUS, "menus")] {
            let body = next();
            assert_eq!((&body["id_slot"], &body["n_predict"]), (&json!(slot), &json!(0)));
            assert!(body["prompt"].as_str().unwrap().contains(window));
        }
        // Where there is something to fill in, it also gets ready for that.
        model.read_ahead(&view("Form", "field"));
        for slot in [LIST, FORM] {
            let body = next();
            assert_eq!(body["id_slot"], json!(slot));
            assert!(body["prompt"].as_str().unwrap().contains("Form"));
        }
    }

    #[test]
    fn english_needs_no_translation() {
        // Nothing listens on this port, so any question would fail.
        let mut model = LlamaServer::new(1);
        let control = Control::new();
        let task = control.start();
        let mut in_english = |language: &str, text: &str| {
            let request = Request {
                text: text.into(),
                language: language.into(),
            };
            model.in_english(&request, &["tr".into()], &control, task)
        };
        assert_eq!(in_english("en", "Burak hey"), Ok("Burak hey".into()));
        assert_eq!(in_english("", "open Safari"), Ok("open Safari".into()), "typed");
        assert_eq!(
            in_english("", "messages"),
            Ok("messages".into()),
            "nobody can tell"
        );
        assert_eq!(in_english("tr", "Biraz aşağı"), Err(ModelError::Unreachable));
    }

    #[test]
    fn remembers_icons() {
        let said = json!({"choices": [{"message": {"content": "umbrella: open"}}]});
        let (port, requests) = server(move |s| {
            let said = said.to_string();
            let _ = write!(
                s,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{said}",
                said.len()
            );
        });
        let control = Control::new();
        let task = control.start();
        let folder = tempfile::tempdir().unwrap();
        let remembering = |port| LlamaServer::new(port).remembering(&folder.path().join("icons"));
        let mut model = remembering(port).unwrap();
        assert_eq!(model.knows(7), None);
        model.learn(b"png", 7, &control, task).unwrap();
        assert_eq!(
            remembering(1).unwrap().knows(7),
            model.knows(7),
            "also after a restart"
        );
        assert_eq!(model.knows(7).as_deref(), Some("umbrella: open"));
        let body: Value = serde_json::from_str(&requests.recv().unwrap().1).unwrap();
        assert_eq!(body["id_slot"], json!(PICTURE));
        // The person has not asked anything yet, so what it reads ahead is still worth the time.
        assert_eq!(model.questions.load(SeqCst), 0);
    }

    #[test]
    fn a_sleeping_model_gets_its_lessons_back() {
        let paths = |answer, times| -> Vec<(String, Value)> {
            let (port, asked) = server_saying(answer, times);
            LlamaServer::new(port).rouse();
            asked.try_iter().collect()
        };
        let asked = paths(r#"{"is_sleeping":true}"#, 8);
        assert_eq!((asked.len(), asked[0].0.as_str()), (8, "/props"));
        // The list comes first, because that is what the next question needs.
        assert_eq!(asked[1].0, format!("/slots/{LIST}?action=restore"));
        assert_eq!(asked[1].1["filename"], lesson_file(LIST));
        assert!(
            asked[1..]
                .iter()
                .all(|(path, _)| path.ends_with("?action=restore"))
        );

        let awake = paths(r#"{"is_sleeping":false}"#, 8);
        assert_eq!(awake.len(), 1, "what it knows about the screen must stay");
        LlamaServer::new(1).rouse(); // nobody there: the request itself will tell
    }

    #[test]
    fn learns_its_lessons_before_the_first_question() {
        let (port, asked) = server_saying("{}", 14);
        LlamaServer::new(port).warm_up().unwrap();
        let asked: Vec<_> = asked.iter().collect();
        let slots: Vec<_> = asked.iter().filter(|(path, _)| path == "/completion").collect();
        let mut slots: Vec<_> = slots.iter().map(|(_, body)| body["id_slot"].clone()).collect();
        slots.sort_by_key(Value::as_u64);
        assert_eq!(slots, [LIST, CHECK, SPLIT, MENUS, MENU_CHECK, FORM, MEANING]);
        // Each is written down right after it was learned, for when the model wakes up.
        for pair in asked.chunks(2) {
            let slot = &pair[0].1["id_slot"];
            assert_eq!(pair[1].0, format!("/slots/{slot}?action=save"));
        }
        // The model has a place for each of them, and one for pictures.
        let script = include_str!("../../../../scripts/serve-model.sh");
        assert!(script.contains(&format!("-np {} ", MEANING + 1)));
        assert!(script.contains("--slot-save-path"));
        // What it remembers takes half the room this way, with the same answers and speed. With fewer than 16,384 places three
        // full screens at once end in an error.
        assert!(script.contains("-ctk q8_0 -ctv q8_0 "));
        assert!(script.contains("-c 16384 "));
        assert_eq!(LlamaServer::new(1).warm_up(), Err(ModelError::Unreachable));
    }

    #[test]
    fn commands_in_menus_have_their_own_places_in_memory() {
        let slots = |kind: &str, names: &[&str]| {
            let item = |name: &&str| Item {
                name: (*name).into(),
                kind: kind.into(),
                ..Item::default()
            };
            let view = View {
                items: names.iter().map(item).collect(),
                ..View::default()
            };
            let control = Control::new();
            let model = LlamaServer::new(1);
            let task = control.start();
            let ask = model.for_picking(&view, &control, task);
            (ask.slot, ask.check)
        };
        assert_eq!(slots("button", &["Send", "Save"]), (0, 2));
        let all = ["File › Open…", "Edit › Undo", "Edit › Find › Find…"];
        assert_eq!(slots("menu item", &all), (4, 5));
        // Looking into one menu must not push out what it knows about all of them.
        assert_eq!(slots("menu item", &all[1..]), (0, 5));
    }

    #[test]
    fn in_a_long_task_no_yes_is_a_no() {
        let likely = |port| {
            let control = Control::new();
            let epoch = control.start();
            let mut server = LlamaServer::new(port);
            let mut task = LongTask {
                server: &mut server,
                control: &control,
                epoch,
            };
            task.likely(Lesson::Fits, "They want: cats")
        };
        let other = r#"{"completion_probabilities":[{"top_logprobs":[{"token":"Tim","logprob":-0.1}]}]}"#;
        assert_eq!(likely(server_saying(other, 1).0), Ok(0.0));
        assert!(
            matches!(likely(server_saying("{}", 1).0), Err(Outcome::Failed(_))),
            "that is no answer at all"
        );
    }

    #[test]
    fn being_sure_is_the_share_of_yes() {
        let reply = |words: Value| {
            let body = json!({"completion_probabilities": [{"top_logprobs": words}]}).to_string();
            let (port, _) = server(move |s| {
                let _ = write!(
                    s,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
            });
            let control = Control::new();
            let task = control.start();
            LlamaServer::new(port).chance_of_yes(CHECK, "Right?", &control, task)
        };
        let word = |token: &str, chance: f64| json!({"token": token, "logprob": chance.ln()});
        let sure = reply(json!([
            word("yes", 0.5),
            word(" Yes", 0.1),
            word("no", 0.2),
            word("maybe", 0.2)
        ]));
        assert!((sure.unwrap() - 0.75).abs() < 1e-9);
        assert!(reply(json!([word("banana", 1.0)])).is_err());
    }

    #[test]
    fn stopping_interrupts_a_short_answer() {
        let (port, requests) = server(|_| thread::sleep(Duration::from_secs(3)));
        let control = Control::new();
        let task = control.start();
        let button = control.clone();
        let stopped_at = thread::spawn(move || {
            requests.recv().unwrap();
            let now = Instant::now();
            button.stop();
            now
        });
        let got = LlamaServer::new(port).answer(LIST, "", "", &control, task);
        assert_eq!(got, Err(ModelError::Interrupted));
        assert!(stopped_at.join().unwrap().elapsed() < Duration::from_millis(100));
    }

    #[test]
    fn ready_asks_the_server() {
        let (port, requests) = server(|s| {
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 15\r\n\r\n{\"status\":\"ok\"}");
        });
        assert!(LlamaServer::new(port).ready());
        assert_eq!(requests.recv().unwrap().0, "/health");
        assert!(!LlamaServer::new(port).ready(), "the server has gone");
    }
}
