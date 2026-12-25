//! Writing to someone. Every step is fixed and none asks a model, because a message to the wrong person cannot be
//! taken back: find the chat, see that it is theirs, write, ask you, and look once more before it is sent.

use super::going::is_in;
use super::*;
use crate::models::messages::OPEN_CHAT;
use crate::models::{sites, spots};
use crate::view::as_typed;

/// How long a chat may take to open, and a message to go out.
const CHATTING: Duration = Duration::from_millis(if cfg!(test) { 60 } else { 4000 });
/// Of people with the same name twice on the list, it tries this many places.
const MAX_ROWS: usize = 3;

/// A chat that is open.
struct Chat {
    /// As the app calls them.
    name: String,
    /// Does the app say that it is with the right person?
    is_sure: bool,
    /// What you wrote, if the name had a slip in it.
    said: Option<String>,
    field: Item,
}

/// The chat as it is now.
fn chat_now(view: &View, who: &str) -> Option<Chat> {
    let i = messages::message_field(view)?;
    let field = view.items[i].clone();
    if let Some(name) = messages::open_chat(view, i, who) {
        return Some(Chat {
            name: short(&name),
            is_sure: true,
            said: None,
            field,
        });
    }
    let above = messages::header(view, &field);
    let (names, others): (Vec<&Item>, Vec<&Item>) =
        above.into_iter().partition(|item| item.kind == "heading");
    let title = names
        .into_iter()
        .chain(others)
        .map(matcher::label)
        // Instagram has this above a group, and it is no name.
        .filter(|label| !label.to_lowercase().ends_with(" of the chat"))
        .map(short)
        // A picture alone does not say whose it is.
        .find(|name| !name.is_empty());
    Some(Chat {
        name: title.unwrap_or_else(|| "the open chat".into()),
        // You see yourself which chat is open.
        is_sure: who == OPEN_CHAT,
        said: None,
        field,
    })
}

/// The open chat, whoever it is with. Letters and forms have such a field as well.
fn chat_here(view: &View) -> Option<Chat> {
    let is_chat = |chat: &Chat| !messages::is_letter(view) && !messages::is_form(view, &chat.field);
    chat_now(view, OPEN_CHAT).filter(is_chat)
}

pub(super) fn short(name: &str) -> String {
    let name = messages::without_picture(name);
    match name.char_indices().nth(40) {
        Some((end, _)) => format!("{}…", name[..end].trim_end()),
        None => name,
    }
}

fn holds(field: &Item, text: &str) -> bool {
    let (name, text) = (as_typed(&field.name), as_typed(text));
    name == text || name.split_once(": ").is_some_and(|(_, value)| value == text)
}

fn is_empty(field: &Item) -> bool {
    field.name == "empty" || field.name.ends_with(", empty")
}

fn stuck<T>(why: &str) -> Result<T, Outcome> {
    Err(Outcome::Stuck(why.into()))
}

/// What has to come before a message is sent.
#[derive(Clone, Copy, PartialEq)]
enum Yes {
    /// A yes to a question.
    Needed,
    /// The same, or a "send it" once you have seen the text.
    Later,
    /// You saw this text in this chat and said "send it".
    Said,
}

impl Task<'_> {
    /// Writes to someone. `None` if this may be no message at all, and there is nobody with that name.
    /// If something was `opened` for this, it may still be loading.
    pub(super) fn write_to(
        &mut self,
        request: &str,
        mut view: View,
        opened: bool,
    ) -> Result<Option<String>, Outcome> {
        if messages::is_to_send(request) {
            return self.send_draft(&view);
        }
        let Some(mut message) = messages::parse(request) else {
            return Ok(None);
        };
        if message.ways[0].0 == OPEN_CHAT {
            return self.write_here(&message, &view);
        }
        if message.place.is_none() && !has_chats(&view) {
            if message.is_vague {
                return Ok(None);
            }
            // "Ozan hey" is no name then.
            message.ways.retain(|(_, text)| !text.is_empty());
        }
        message.is_certain |= chats_of(&view).is_some();
        if let Some(place) = &message.place
            && !is_in(&view, place)
        {
            view = self.go_to_chats(place, &message)?;
        } else if opened && message.is_certain {
            view = self.arrive(&message)?;
        }
        if message.is_certain
            && is_lost(&view, &message)
            && sites::chats(&view.app_name).is_none()
            && let Some(address) = chats_elsewhere(&view)
        {
            view = self.go_to_inbox(address, &view, &message)?;
        }
        let mut way = message.ways.iter().position(|(who, _)| knows(&view, who));
        let mut said = None;
        if way.is_none()
            && (message.is_certain || is_about_chats(&view))
            && let Some((further, now)) = self.further_in_list(&message)?
        {
            (way, view) = (Some(further), now);
        }
        if way.is_none() && (message.is_certain || is_about_chats(&view)) {
            (way, said) = correct(&mut message, &view)?.unzip();
        }
        if way.is_none() && message.is_certain {
            view = self.look_for(&message, view)?;
            way = message.ways.iter().position(|(who, _)| knows(&view, who));
        }
        if way.is_none() && message.is_certain {
            (way, said) = correct(&mut message, &view)?.unzip();
        }
        let Some(way) = way.or(message.is_certain.then_some(message.ways.len() - 1)) else {
            return Ok(None);
        };
        let (who, text) = &message.ways[way];
        let mut chat = self.open_chat(who, view)?;
        chat.said = said;
        if text.is_empty() {
            if !chat.is_sure {
                return stuck(&format!(
                    "A chat opened, but I could not check that it is with {who}. Please look at it."
                ));
            }
            let said = chat.said.map(|said| format!(" (you wrote \"{said}\")"));
            let said = said.unwrap_or_default();
            return Ok(Some(format!("open the chat with {}{said}", chat.name)));
        }
        self.send(who, text, &chat, Yes::Later).map(Some)
    }

    /// Writes to whoever the open chat is with.
    fn write_here(&mut self, message: &messages::Message, view: &View) -> Result<Option<String>, Outcome> {
        let text = &message.ways[0].1;
        if text.is_empty() {
            return stuck("What should I write? Say, for example: text him \"hey\".");
        }
        let is_there = message.place.as_ref().is_none_or(|place| is_in(view, place));
        match chat_here(view).filter(|_| is_there) {
            Some(chat) => self.send(OPEN_CHAT, text, &chat, Yes::Later).map(Some),
            None if message.is_vague => Ok(None),
            None => stuck("No chat is open, so I don't know who you mean. Say the name."),
        }
    }

    /// Writes this into the open chat, and does not send it. `None` if there is no chat, or something in it already.
    pub(super) fn draft(&mut self, text: &str, view: &View) -> Result<Option<String>, Outcome> {
        if !chat_here(view).is_some_and(|chat| is_empty(&chat.field)) {
            return Ok(None);
        }
        self.write_in(messages::message_field, text)?;
        if self.is_last {
            let is_written = |view: &View| chat_here(view).is_some_and(|chat| holds(&chat.field, text));
            let view = self.wait_for(REACTION, is_written)?;
            if let Some(chat) = chat_here(&view).filter(|chat| holds(&chat.field, text)) {
                self.wait_for_send_it(OPEN_CHAT, text, &chat, &view)?;
            }
        }
        Ok(Some(format!("type \"{text}\" in {}", view.app_name)))
    }

    /// Sends what is written in the open chat, after you said yes. `None` if there is no chat.
    fn send_draft(&mut self, view: &View) -> Result<Option<String>, Outcome> {
        let Some(chat) = chat_here(view) else {
            return Ok(None);
        };
        if is_empty(&chat.field) {
            return stuck("Nothing is written in this chat yet. Say, for example: text him \"hey\".");
        }
        let waited = self.approver.waiting().and_then(Option::take);
        if let Some(draft) = waited
            && draft.task != self.epoch
            && draft.at.elapsed() < TO_SEND
            && draft.app == view.app_name
            && let Some(chat) = chat_now(view, &draft.who)
            && chat.name == draft.chat
            && holds(&chat.field, &draft.text)
        {
            return self.send(&draft.who, &draft.text, &chat, Yes::Said).map(Some);
        }
        let text = matcher::value(&chat.field).to_owned();
        self.send(OPEN_CHAT, &text, &chat, Yes::Needed).map(Some)
    }

    /// If you speak, the task ends here, and your "send it" is the yes. You see the text and the chat until then.
    fn wait_for_send_it(&mut self, who: &str, text: &str, chat: &Chat, view: &View) -> Result<(), Outcome> {
        let task = self.epoch;
        let Some(place) = self.approver.waiting().filter(|_| chat.is_sure) else {
            return Ok(());
        };
        *place = Some(Draft {
            text: text.into(),
            who: who.into(),
            chat: chat.name.clone(),
            app: view.app_name.clone(),
            task,
            at: Instant::now(),
        });
        let said = chat.said.as_ref().map(|said| format!(" (I heard \"{said}\")"));
        let said = said.unwrap_or_default();
        Err(Outcome::Written(format!(
            "I wrote \"{text}\" to {}{said}. Say \"send it\".",
            chat.name
        )))
    }

    /// From somewhere else on this website to its messages. A link on the page is faster than a new page.
    fn go_to_inbox(
        &mut self,
        address: String,
        view: &View,
        message: &messages::Message,
    ) -> Result<View, Outcome> {
        if let Some(link) = spots::on(view, "messages")
            && self.carry_out(&use_item(link, 1, None))?.is_some()
            && self.settle(view, REACTION, View::eq)?.1
        {
            let now = self.arrive(message)?;
            if !is_lost(&now, message) {
                return Ok(now);
            }
        }
        self.open_chats(Action::OpenSite(address), message)
    }

    /// Finds this person further down or up in the list, and brings them into sight. Nothing has to be typed for that.
    fn further_in_list(&mut self, message: &messages::Message) -> Result<Option<(usize, View)>, Outcome> {
        let Some(whole) = self.body.whole() else {
            return Ok(None);
        };
        for (way, (who, _)) in message.ways.iter().enumerate() {
            let people = messages::people(&whole.view, who);
            if let Some(i) = people.first()
                && whole.is_out(&whole.view.items[*i])
                && messages::is_one_person(&whole.view, &people)
                && let Some((view, _)) = self.show(&whole, *i)?
                && knows(&view, who)
            {
                return Ok(Some((way, view)));
            }
        }
        Ok(None)
    }

    /// Types the name into the search for chats, if there is one.
    fn look_for(&mut self, message: &messages::Message, view: View) -> Result<View, Outcome> {
        let Some((who, _)) = message.ways.last().filter(|_| has_search(&view)) else {
            return Ok(view);
        };
        self.write_in(messages::search_field, who)?;
        let is_found = |view: &View| {
            let mut names = message.ways.iter().map(|(who, _)| who);
            names.any(|who| !messages::people(view, who).is_empty())
        };
        self.wait_for(CHATTING, is_found)
    }

    /// Puts the cursor in this field and writes. Some fields move or are replaced when the cursor gets there.
    fn write_in(&mut self, find: fn(&View) -> Option<usize>, text: &str) -> Result<(), Outcome> {
        for _ in 0..=MAX_TRIES {
            let view = self.view()?;
            let Some(field) = find(&view).map(|i| view.items[i].clone()) else {
                break;
            };
            let cursor = click(field.frame.middle(), 1);
            if self.carry_out(&(vec![cursor], Some(field.clone())))?.is_none() {
                continue;
            }
            let field = self.at_rest(find, field)?;
            let text = Action::Type(text.into());
            if let Some(what) = self.get_permission(&text, Some(&field))? {
                return self.perform(&text, &what);
            }
        }
        stuck("The screen changed.")
    }

    /// The field once it does not move any more.
    fn at_rest(&mut self, find: fn(&View) -> Option<usize>, mut field: Item) -> Result<Item, Outcome> {
        let begun = Instant::now();
        while begun.elapsed() < REACTION {
            let view = self.view()?;
            let now = find(&view).map(|i| view.items[i].clone());
            if now.as_ref().is_none_or(|now| now.frame == field.frame) {
                return Ok(now.unwrap_or(field));
            }
            field = now.unwrap_or(field);
            sleep(PAUSE);
            self.still_running()?;
        }
        Ok(field)
    }

    /// Opens the app or the website where the chats are.
    fn go_to_chats(&mut self, place: &str, message: &messages::Message) -> Result<View, Outcome> {
        let action = if self.body.has_app(place) {
            Action::OpenApp(place.into())
        } else if let Some(address) = sites::chats(place) {
            Action::OpenSite(address)
        } else {
            return stuck(&format!("There is no app called {place} on this Mac."));
        };
        self.open_chats(action, message)
    }

    fn open_chats(&mut self, action: Action, message: &messages::Message) -> Result<View, Outcome> {
        let before = self.view()?;
        self.carry_out(&(vec![action], None))?;
        // The page that is there now may have that name on it as well.
        self.settle(&before, LOADING, View::eq)?;
        self.arrive(message)
    }

    /// Waits until this person is on the screen, or a place to look for them and nothing more comes.
    fn arrive(&mut self, message: &messages::Message) -> Result<View, Outcome> {
        let begun = Instant::now();
        let mut last = self.view()?;
        let mut since = Instant::now();
        loop {
            let is_there = message.ways.iter().any(|(who, _)| knows(&last, who));
            let is_all = has_search(&last) && !last.loading && since.elapsed() > LOADING;
            if is_there || is_all || begun.elapsed() > ARRIVING {
                return Ok(last);
            }
            sleep(PAUSE);
            self.still_running()?;
            let now = self.view()?;
            if now != last {
                (last, since) = (now, Instant::now());
            }
        }
    }

    /// Opens the chat with this person, if it is not open yet.
    fn open_chat(&mut self, who: &str, view: View) -> Result<Chat, Outcome> {
        let people = messages::people(&view, who);
        // "Ozan Demir" may be open, but if there is an "Ozan", that is who you mean.
        let is_exact = |view: &View, people: &[usize]| {
            let mut names = people.iter().map(|i| matcher::label(&view.items[*i]));
            names.any(|name| messages::is_exactly(name, who))
        };
        let is_right =
            |chat: &Chat, exact: bool| chat.is_sure && (!exact || messages::is_exactly(&chat.name, who));
        let exact = is_exact(&view, &people);
        if let Some(chat) = chat_now(&view, who).filter(|chat| is_right(chat, exact)) {
            return Ok(chat);
        }
        if people.is_empty() {
            self.has_no_chat = chats_of(&view).is_none();
            return stuck(&format!(
                "I found no chat with \"{who}\" here. Open your messages first, or say where they are, \
                 like: text {who} \"hey\" on Instagram."
            ));
        }
        if !messages::is_one_person(&view, &people) {
            let names = people
                .iter()
                .take(4)
                .map(|i| format!("\"{}\"", short(&view.items[*i].name)));
            let names: Vec<String> = names.collect();
            return stuck(&format!(
                "I found more than one: {}. Say the whole name, or open the right chat first.",
                names.join(" and ")
            ));
        }
        let title = |view: &View| chat_now(view, who).map(|chat| chat.name);
        let exact = is_exact(&view, &people);
        for i in people.into_iter().take(MAX_ROWS) {
            let before = title(&view);
            let row = view.items[i].clone();
            let is_open = |view: &View| chat_now(view, who).is_some_and(|chat| is_right(&chat, exact));
            let last = self.view()?;
            self.do_to(click(row.frame.middle(), 1), &row)?;
            let same = |now: &View| *now == last && now.address == last.address;
            let now = self.wait_for(LOADING, |now| !same(now))?;
            if same(&now) {
                self.body.by_mouse();
                self.do_to(click(row.frame.middle(), 1), &row)?;
            }
            if messages::is_about_messages(matcher::label(&row)) {
                self.open_message(who, &row, is_open)?;
            }
            let now = self.wait_for(CHATTING, is_open)?;
            match chat_now(&now, who) {
                Some(chat) if is_right(&chat, exact) => return Ok(chat),
                // Some apps show another name there. You see it before anything is sent.
                Some(chat) if Some(&chat.name) != before.as_ref() => return Ok(chat),
                _ => {}
            }
        }
        self.has_no_chat = chats_of(&view).is_none();
        stuck(&format!("The chat with {who} did not open."))
    }

    /// The messages with a word in them are a list of their own. Every one of them leads to the chat.
    fn open_message(
        &mut self,
        who: &str,
        from: &Item,
        is_open: impl Fn(&View) -> bool,
    ) -> Result<(), Outcome> {
        // Yours lead there as well, and they are where the row was before.
        let is_row = |item: &Item| {
            let (now, then) = (&item.frame, &from.frame);
            item.kind == from.kind && (now.x - then.x).abs() < 2.0 && (now.width - then.width).abs() < 2.0
        };
        let message = |view: &View| {
            if view.items.iter().any(|item| item.name == from.name) {
                return None;
            }
            let theirs = messages::people(view, who).into_iter().next();
            theirs.or_else(|| view.items.iter().position(is_row))
        };
        let view = self.wait_for(CHATTING, |view| is_open(view) || message(view).is_some())?;
        if let Some(row) = message(&view).filter(|_| !is_open(&view)) {
            let row = view.items[row].clone();
            self.do_to(click(row.frame.middle(), 1), &row)?;
        }
        Ok(())
    }

    /// Writes it, asks you, and sends it.
    fn send(&mut self, who: &str, text: &str, chat: &Chat, yes: Yes) -> Result<String, Outcome> {
        if !is_empty(&chat.field) && !holds(&chat.field, text) {
            return stuck("You have already begun to write in this chat, so I left it as it is.");
        }
        if is_empty(&chat.field) {
            let empty = |view: &View| messages::message_field(view).filter(|i| is_empty(&view.items[*i]));
            self.write_in(empty, text)?;
        }
        let is_ready = |chat: &Chat, view: &View| {
            let now = chat_now(view, who)?;
            (now.name == chat.name && holds(&now.field, text)).then_some(now.field)
        };
        // The button often comes with the first letter.
        let has_button = |view: &View| {
            is_ready(chat, view).is_some_and(|field| messages::send_button(view, &field).is_some())
        };
        let view = self.wait_for(REACTION, has_button)?;
        let Some(field) = is_ready(chat, &view) else {
            return stuck("The text did not get into the chat, so I sent nothing.");
        };
        let what = format!("send \"{text}\" to {} in {}", chat.name, view.app_name);
        let (action, button) = way_to_send(&view, &field);
        match yes {
            Yes::Said => self.log("confirmed", json!({"action": what})),
            _ => {
                if yes == Yes::Later && self.is_last {
                    self.wait_for_send_it(who, text, chat, &view)?;
                }
                self.ask_to_send(&what, &action, button.as_ref(), (who, chat))?;
            }
        }
        // Your answer took a moment. Things may have moved, but the yes was for this text in this chat.
        let changed = "The chat changed while I asked you, so I sent nothing.";
        let view = self.view()?;
        let Some(field) = is_ready(chat, &view) else {
            return stuck(changed);
        };
        // The button may have come or gone since then. It is the same text to the same person.
        let (action, button) = way_to_send(&view, &field);
        let has_button = button.is_some();
        if !has_button {
            // Return goes to where the cursor is, and that has to be this field.
            self.do_to(click(field.frame.middle(), 1), &field)?;
        }
        let Some(target) = self.body.target(&action, button.as_ref()) else {
            return stuck(changed);
        };
        if !has_button && target.role.as_deref() != Some("field") {
            return stuck(changed);
        }
        if let Verdict::Refuse(why) = lock(self.policy).check_message(&action, &target) {
            return Err(Outcome::Failed(why));
        }
        self.perform(&action, &what)?;
        let is_gone = |view: &View| {
            let now = chat_now(view, who).map(|chat| chat.field);
            now.is_none_or(|field| !holds(&field, text))
        };
        let after = self.wait_for(CHATTING, is_gone)?;
        if !is_gone(&after) {
            return stuck("I pressed send, but the message is still there. Please check it.");
        }
        Ok(what)
    }

    /// Goes on only after a yes, in every mode.
    fn ask_to_send(
        &mut self,
        what: &str,
        action: &Action,
        on: Option<&Item>,
        (who, chat): (&str, &Chat),
    ) -> Result<(), Outcome> {
        let Some(target) = self.body.target(action, on) else {
            return stuck("The chat changed, so I sent nothing.");
        };
        let mut reason = match lock(self.policy).check_message(action, &target) {
            Verdict::Refuse(why) => return Err(Outcome::Failed(why)),
            Verdict::Ask { reason, .. } => reason,
            Verdict::Allow => String::new(),
        };
        if let Some(said) = &chat.said {
            reason =
                format!("You wrote \"{said}\". If you mean someone else, open that chat first. {reason}");
        }
        if !chat.is_sure {
            reason = format!("I could not check that this chat is with {who}. Look at it first. {reason}");
        }
        let prompt = Prompt {
            action: what.into(),
            reason,
            can_allow_for_task: false,
            can_say_yes: chat.is_sure,
        };
        let answer = self.approver.ask(&prompt, self.control, self.epoch);
        self.still_running()?;
        self.log("asked", json!({"action": what, "answer": format!("{answer:?}")}));
        match answer {
            Answer::No => Err(Outcome::Declined(what.into())),
            Answer::Once | Answer::ForTask => Ok(()),
        }
    }

    /// One action on one thing, with the usual permission.
    fn do_to(&mut self, action: Action, item: &Item) -> Result<(), Outcome> {
        if let Action::Click { at, .. } = action {
            self.body.point(at);
        }
        let Some(what) = self.get_permission(&action, Some(item))? else {
            return stuck("The screen changed.");
        };
        self.still_running()?;
        self.perform(&action, &what)
    }

    /// Looks until this is so, or time is up.
    fn wait_for(&mut self, patience: Duration, is_so: impl Fn(&View) -> bool) -> Result<View, Outcome> {
        let begun = Instant::now();
        loop {
            let view = self.view()?;
            if is_so(&view) || begun.elapsed() > patience {
                return Ok(view);
            }
            sleep(PAUSE);
            self.still_running()?;
        }
    }
}

/// Nobody here has that name. If someone's is almost the same, that is who you mean. Which way of reading the
/// message that is, and what you wrote.
fn correct(message: &mut messages::Message, view: &View) -> Result<Option<(usize, String)>, Outcome> {
    for (way, (who, _)) in message.ways.iter_mut().enumerate() {
        match &messages::nearly(view, who)[..] {
            [] => {}
            [name] => return Ok(Some((way, replace(who, name.clone())))),
            names => {
                let names: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();
                return stuck(&format!(
                    "There is no \"{who}\" here. Did you mean {}?",
                    names.join(" or ")
                ));
            }
        }
    }
    Ok(None)
}

/// Is this a place for messages? On any other page a name does not belong into the search.
fn has_chats(view: &View) -> bool {
    is_about_chats(view) || chats_of(view).is_some()
}

/// Is this another part of a website that has messages? On its first page, a name leads to pictures of that person.
fn is_lost(view: &View, message: &messages::Message) -> bool {
    let is_there = || message.ways.iter().any(|(who, _)| knows(view, who));
    !is_about_chats(view) || !is_there() && !has_search(view)
}

/// The page for messages of this website, if it has one.
fn chats_of(view: &View) -> Option<String> {
    on_site(view, sites::chats)
}

/// The same, if that is not its first page.
fn chats_elsewhere(view: &View) -> Option<String> {
    on_site(view, sites::chats_elsewhere)
}

/// Asks about the website of this page. Without an address, its title may say which one that is.
fn on_site(view: &View, about: fn(&str) -> Option<String>) -> Option<String> {
    match sites::at(&view.address) {
        Some(site) => about(site),
        // A single letter like "X" can mean anything.
        None => words_of(view)
            .filter(|word| word.chars().count() > 1)
            .find_map(about),
    }
}

/// Is this the page with the messages, as far as its title and the open chat tell?
fn is_about_chats(view: &View) -> bool {
    const FOR_CHATS: &[&str] = &[
        "chat",
        "chats",
        "direct",
        "inbox",
        "message",
        "messages",
        "messaging",
        "mesajlar",
        "sohbet",
        "sohbetler",
    ];
    messages::message_field(view).is_some()
        || sites::is_for_chats(&view.address)
        || words_of(view).any(|word| FOR_CHATS.contains(&word.to_lowercase().as_str()))
}

fn has_search(view: &View) -> bool {
    has_chats(view) && messages::search_field(view).is_some()
}

fn words_of(view: &View) -> impl Iterator<Item = &str> {
    [view.app_name.as_str(), view.window.as_str()]
        .into_iter()
        .flat_map(|title| title.split(|c: char| !c.is_alphanumeric()))
}

/// The button for it, or Return if there is none.
fn way_to_send(view: &View, field: &Item) -> (Action, Option<Item>) {
    let button = messages::send_button(view, field).map(|i| view.items[i].clone());
    let action = button.as_ref().map_or_else(
        || Action::Keypress(vec!["return".into()]),
        |button| click(button.frame.middle(), 1),
    );
    (action, button)
}

/// Is this person here, in the open chat or on the list?
fn knows(view: &View, who: &str) -> bool {
    chat_now(view, who).is_some_and(|chat| chat.is_sure) || !messages::people(view, who).is_empty()
}
