//! Veronica's eyes and hands on a Mac.

use super::controls::App;
use super::{apps, capture, controls, input, symbols};
use crate::ui::Ui;
use core_foundation::date::CFDate;
use core_foundation::timezone::CFTimeZone;
use enchant_core::action::{Action, Point};
use enchant_core::models::beyond::Whole;
use enchant_core::models::calendar::Day;
use enchant_core::models::page::Page;
use enchant_core::safety::control::Control;
use enchant_core::safety::policy::Target;
use enchant_core::task::agent::Body;
use enchant_core::view::{Commands, Item, Rect, View, as_typed};
use std::mem::take;
use std::sync::mpsc::Receiver;
use std::thread::sleep;
use std::time::{Duration, Instant};

/// How long an app gets to do what it was told, before that counts as not working.
const PATIENCE: Duration = Duration::from_millis(500);
/// How long an app gets to show a file.
const OPENING: Duration = Duration::from_secs(4);
/// How long a new app gets to show a window. Some never do.
const WINDOW: Duration = Duration::from_millis(1500);
const TICK: Duration = Duration::from_millis(5);
/// How late apps are with what is greyed out in their menus. Measured: up to 955 ms.
const CATCHING_UP: Duration = Duration::from_millis(1200);

pub struct MacBody {
    ui: Ui,
    /// Only work in windows with these titles, if there are any. For tests.
    only: Vec<String>,
    app: Option<App>,
    /// Where the window was when its picture was taken.
    pictured: Option<Rect>,
    /// The pictures of the icons in the view, in the same order.
    icons: Vec<Option<capture::Icon>>,
    /// Tells when the pointer arrives.
    landing: Option<Receiver<Instant>>,
    /// When it opened a file. The app for it comes to the front a little later.
    opened: Option<Instant>,
    /// What the next action was checked for.
    item: Option<Item>,
    /// The next click has to be one of the mouse.
    by_mouse: bool,
    /// How far the page went with the last scroll.
    moved: (f64, f64),
    /// Which app was asked for its menus, and when for the first time since it did something.
    pub menus_since: Option<(i32, Instant)>,
}

impl MacBody {
    pub fn new(ui: Ui, only: Vec<String>) -> Self {
        apps::learn();
        symbols::learn();
        Self {
            ui,
            only,
            app: None,
            pictured: None,
            icons: vec![],
            landing: None,
            opened: None,
            item: None,
            by_mouse: false,
            moved: (0.0, 0.0),
            menus_since: None,
        }
    }

    fn app(&self) -> Result<&App, String> {
        self.app.as_ref().ok_or_else(|| "nothing was read yet".into())
    }

    /// From now on it works in the app that has just come to the front. Its window needs a moment more.
    fn go_on_in_front(&mut self, control: &Control, epoch: u64) {
        self.app = None;
        let begun = Instant::now();
        while begun.elapsed() < WINDOW
            && control.allows(epoch)
            && App::front().is_ok_and(|app| app.view.window.is_empty())
        {
            sleep(TICK);
        }
    }

    /// Waits until the pointer is there, so that you see where the click goes.
    fn wait_for_pointer(&mut self, control: &Control, epoch: u64) {
        let Some(lands) = self.landing.take().and_then(|l| l.recv_timeout(PATIENCE).ok()) else {
            return;
        };
        while Instant::now() < lands && control.allows(epoch) {
            sleep(TICK);
        }
    }

    fn click(&mut self, at: Point, count: u8, control: &Control, epoch: u64) -> Result<(), String> {
        let by_mouse = take(&mut self.by_mouse);
        let app = self.app()?;
        if let Some(item) = &self.item
            && count == 1
            && !by_mouse
        {
            let done = match item.kind.as_str() {
                "field" => app.focus(item),
                _ => app.press(item)?,
            };
            if done {
                return Ok(());
            }
            if app.is_command(item) {
                return Err(format!("\"{}\" could not be used.", item.name));
            }
        }
        // Everyone shares the mouse, so this only works on what you can see.
        if !app.in_front() || !capture::on_top(app.pid, at) {
            return Err(format!(
                "{} is not in front any more, so I did not click.",
                app.view.app_name
            ));
        }
        input::click(at, count, control, epoch)
    }

    fn type_text(&self, text: &str, control: &Control, epoch: u64) -> Result<(), String> {
        let app = self.app()?;
        app.prepare_field();
        input::type_text(app.pid, text, control, epoch)?;
        // The app takes the text in on its own time.
        let begun = Instant::now();
        while control.allows(epoch)
            && !app
                .typed()
                .is_some_and(|now| as_typed(&now).contains(&as_typed(text)))
        {
            if begun.elapsed() > PATIENCE {
                return Err("The text did not arrive.".into());
            }
            sleep(TICK);
        }
        Ok(())
    }
}

/// Seconds since 1970 on a clock that hangs here.
fn here() -> f64 {
    let now = CFDate::now();
    // Apple counts from the first of January 2001.
    let since_1970 = now.abs_time() + 978_307_200.0;
    since_1970 + CFTimeZone::system().seconds_from_gmt(now)
}

fn today() -> Day {
    Day::after_1970((here() / 86_400.0).floor() as i64)
}

fn clock() -> String {
    let minutes = (here().rem_euclid(86_400.0) / 60.0) as u32;
    format!("{}:{:02}", minutes / 60, minutes % 60)
}

impl Body for MacBody {
    fn tell(&mut self, doing: &str) {
        self.ui.tell(doing);
    }

    fn has_app(&self, name: &str) -> bool {
        apps::find(name).is_some()
    }

    fn is_open(&self, name: &str) -> bool {
        apps::find(name).is_some_and(|app| apps::is_running(&app))
    }

    fn open_apps(&self) -> Vec<String> {
        apps::open_names()
    }

    fn view(&mut self) -> Result<View, String> {
        // Once it has begun in an app it stays there, even if you go and do something else.
        let app = match (&self.app, self.opened.take()) {
            (Some(app), Some(since)) => match newcomer(app.pid, since) {
                Some(new) => new,
                None => app.again()?,
            },
            (Some(app), None) => app.again()?,
            (None, _) => App::front()?,
        };
        if !self.only.is_empty() && !self.only.contains(&app.view.window) {
            return Err(format!("I may only work in: {}.", self.only.join(", ")));
        }
        let view = app.view.clone();
        self.pictured = None;
        self.app = Some(app);
        Ok(view)
    }

    fn picture(&mut self, part: Option<Rect>) -> Result<(Vec<u8>, Rect), String> {
        let window = self.app()?.wanted(&self.only);
        if let Some(part) = part {
            let png = capture::close_up(&window, &part);
            return png.map(|png| (png, part)).map_err(|e| e.to_string());
        }
        let (png, frame) = capture::whole(&window).map_err(|e| e.to_string())?;
        self.pictured = Some(frame);
        Ok((png, frame))
    }

    fn looks(&mut self, view: &View) -> Result<Vec<Option<u64>>, String> {
        let places: Vec<Rect> = view.icons.iter().map(|icon| icon.frame).collect();
        self.icons = capture::icons(&self.app()?.wanted(&self.only), &places).map_err(|e| e.to_string())?;
        let look = |icon: &Option<capture::Icon>| icon.as_ref().map(capture::Icon::look);
        Ok(self.icons.iter().map(look).collect())
    }

    fn icon(&mut self, which: usize) -> Result<Vec<u8>, String> {
        let icon = self.icons.get(which).and_then(Option::as_ref);
        icon.ok_or("that icon is gone")?.png().map_err(|e| e.to_string())
    }

    fn known(&mut self, which: usize) -> Option<String> {
        symbols::name(self.icons.get(which)?.as_ref()?).map(str::to_owned)
    }

    fn commands(&mut self, menu: Option<&Item>) -> Commands {
        let Some(app) = self.app.as_mut() else {
            return Commands::default();
        };
        let same = self.menus_since.filter(|(pid, _)| *pid == app.pid);
        let (_, since) = *self.menus_since.insert(same.unwrap_or((app.pid, Instant::now())));
        let settled = since.elapsed() > CATCHING_UP;
        Commands {
            settled,
            ..app.commands(menu)
        }
    }

    fn choices(&mut self, list: &Item) -> Vec<Item> {
        self.app.as_mut().map_or(vec![], |app| app.choices(list))
    }

    fn opens(&mut self, button: &Item) -> bool {
        self.app.as_ref().is_some_and(|app| app.opens(button))
    }

    fn choices_by_key(&mut self, list: &Item) -> Vec<Item> {
        self.app.as_mut().map_or(vec![], |app| app.choices_by_key(list))
    }

    fn offers(&mut self, field: &Item, text: &str) -> Vec<Item> {
        self.app.as_mut().map_or(vec![], |app| app.offers(field, text))
    }

    fn calendar(&mut self, list: &Item, before: &[Item]) -> Vec<Item> {
        self.app.as_mut().map_or(vec![], |app| app.calendar(list, before))
    }

    fn today(&self) -> Day {
        today()
    }

    fn clock(&self) -> String {
        clock()
    }

    fn page(&mut self) -> Result<Page, String> {
        Ok(self.app()?.page())
    }

    fn shows(&mut self, place: &Rect) -> bool {
        self.app().is_ok_and(|app| app.shows(place))
    }

    fn took(&mut self, list: &Item, choice: &Item) -> bool {
        self.app.as_ref().is_some_and(|app| app.took(list, choice))
    }

    fn close(&mut self, list: &Item) {
        if let Some(app) = &self.app {
            app.close(list);
        }
    }

    fn whole(&mut self) -> Option<Whole> {
        self.app.as_mut()?.whole()
    }

    fn moved(&mut self) -> (f64, f64) {
        self.moved
    }

    fn point(&mut self, at: Point) {
        self.landing = Some(self.ui.fly((at.x, at.y)));
    }

    fn target(&mut self, action: &Action, expected: Option<&Item>) -> Option<Target> {
        if let Action::OpenApp(_) | Action::OpenSite(_) = action {
            return Some(Target::default());
        }
        if let Action::Leave { app, .. } = action {
            let app = apps::find(app)?;
            return Some(Target {
                app_name: Some(apps::name_shown(&app)),
                ..Target::default()
            });
        }
        let app = self.app.as_ref()?;
        self.item = expected.cloned();
        match (action, expected) {
            (Action::Type(_), Some(field)) => {
                let begun = Instant::now();
                loop {
                    // The cursor needs a moment to get there.
                    if let Some((frame, target)) = app.focused()
                        && close(&frame, &field.frame)
                    {
                        return Some(target);
                    }
                    if begun.elapsed() > PATIENCE {
                        return None;
                    }
                    sleep(TICK);
                }
            }
            (_, Some(item)) => app.target(item),
            (Action::Keypress(keys), None) => Some(app.target_of_key(keys.last()?)),
            (Action::Scroll { .. }, None) => Some(app.target_of_key("")),
            (Action::Click { at, .. }, None) => {
                let same_place = self.pictured.is_some() && app.window() == self.pictured;
                same_place.then(|| app.target_at((at.x, at.y)))
            }
            _ => None,
        }
    }

    fn by_mouse(&mut self) {
        self.by_mouse = true;
    }

    fn act(&mut self, action: &Action, control: &Control, epoch: u64) -> Result<(), String> {
        // While it scrolls, the pointer only shows you where.
        if let Action::Scroll { .. } | Action::Show { .. } = action {
            self.moved = (0.0, 0.0);
        } else {
            self.wait_for_pointer(control, epoch);
        }
        if !control.allows(epoch) {
            return Ok(());
        }
        self.menus_since = None;
        match action {
            Action::Click { at, count, .. } => {
                self.click(*at, *count, control, epoch)?;
                let is_file = |item: &Item| ["file", "app"].contains(&item.kind.as_str());
                self.opened = (*count > 1 && self.item.as_ref().is_some_and(is_file)).then(Instant::now);
                Ok(())
            }
            Action::Type(text) => self.type_text(text, control, epoch),
            Action::Set { value, .. } => {
                let item = self.item.as_ref().ok_or("There is nothing to set.")?;
                self.app()?.set_number(item, value, &|| control.allows(epoch))
            }
            Action::OpenApp(name) => {
                let app = apps::find(name).ok_or_else(|| format!("There is no app called {name}."))?;
                if !self.only.is_empty() && !apps::is_running(&app) {
                    return Err(format!("A test does not start {name}."));
                }
                apps::open(&app, control, epoch)?;
                self.go_on_in_front(control, epoch);
                Ok(())
            }
            Action::Leave { app: name, how } => {
                let app = apps::find(name).ok_or_else(|| format!("There is no app called {name}."))?;
                let titles = || apps::pid(&app).map(controls::titles).unwrap_or_default();
                if !self.only.is_empty() && !titles().iter().all(|title| self.only.contains(title)) {
                    return Err(format!("A test does not touch {name}."));
                }
                apps::leave(&app, *how, control, epoch)?;
                self.go_on_in_front(control, epoch);
                Ok(())
            }
            Action::OpenSite(address) => {
                // In a test the page comes up in the test window, and not in your browser.
                let app = if self.only.is_empty() {
                    apps::browser()?
                } else {
                    apps::running(self.app()?.pid).ok_or("The test window is gone.")?
                };
                apps::open_site(&app, address, control, epoch)?;
                self.go_on_in_front(control, epoch);
                Ok(())
            }
            Action::Keypress(keys) if keys.len() == 1 => input::press_key(self.app()?.pid, &keys[0]),
            Action::Scroll { at, dx, dy, seconds } => {
                let may = || control.allows(epoch);
                self.moved = self.app()?.scroll_by(*at, (*dx, *dy), *seconds, &may)?;
                Ok(())
            }
            Action::Show { .. } => {
                let item = self.item.as_ref().ok_or("There is nothing to show.")?;
                self.moved = self.app()?.show(item, &|| control.allows(epoch))?;
                Ok(())
            }
            other => Err(format!("I cannot do this yet: {other:?}")),
        }
    }
}

/// The app that came to the front because of a file, or `None` if none did.
fn newcomer(before: i32, since: Instant) -> Option<App> {
    while since.elapsed() < OPENING {
        if let Ok(app) = App::front()
            && app.pid != before
            && !app.view.window.is_empty()
        {
            return Some(app);
        }
        sleep(TICK);
    }
    None
}

fn close(a: &Rect, b: &Rect) -> bool {
    let near = |a: f64, b: f64| (a - b).abs() <= 2.0;
    near(a.x, b.x) && near(a.y, b.y) && near(a.width, b.width) && near(a.height, b.height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_which_day_it_is() {
        let date = std::process::Command::new("date")
            .arg("+%B %-d, %Y")
            .output()
            .unwrap();
        assert_eq!(
            today().to_string(),
            String::from_utf8(date.stdout).unwrap().trim()
        );
        let time = || {
            let time = std::process::Command::new("date")
                .arg("+%-H:%M")
                .output()
                .unwrap();
            String::from_utf8(time.stdout).unwrap().trim().to_owned()
        };
        // The minute may end between the two.
        let (before, now, after) = (time(), clock(), time());
        assert!(now == before || now == after, "{now} is not {before}");
    }
}
