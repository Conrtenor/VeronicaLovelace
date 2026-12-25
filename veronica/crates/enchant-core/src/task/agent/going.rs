//! Getting around: to a website or an app, and to places in there like your messages. What is on the screen comes
//! first, because that is what you are looking at.

use super::*;
use crate::models::{sites, spots};
use crate::safety::policy::is_browser;

/// Where folders have names like "Music", and nobody means those.
const FINDER: &str = "com.apple.finder";

/// What "close" is about.
pub(super) enum Leaves {
    App,
    /// Something else that is done like this.
    Else(Vec<Step>),
}

/// What was done, and the screen before that.
type Went = (String, View);

fn stuck() -> Outcome {
    Outcome::Stuck("The screen changed.".into())
}

impl Task<'_> {
    /// Makes sure that this website or app is in front. `None` if it was already.
    pub(super) fn go_to(&mut self, place: &str) -> Result<Option<(String, Option<View>)>, Outcome> {
        let view = self.view()?;
        if is_in(&view, place) {
            return Ok(None);
        }
        if self.body.has_app(place) {
            return self
                .open_app(place.into(), view)
                .map(|(did, seen)| Some((did, Some(seen))));
        }
        self.open_site(place, false).map(Some)
    }

    /// "Close Instagram" can be about an app, a tab, or something on the page with that name.
    pub(super) fn leaves(&mut self, app: &str, how: Leaving, said: &str) -> Result<Leaves, Outcome> {
        if self.body.is_open(app) {
            return Ok(Leaves::App);
        }
        let view = self.view()?;
        if is_browser(&view.app_id) && is_in(&view, app) {
            let what = if how == Leaving::Quit { "Close Tab" } else { said };
            return Ok(Leaves::Else(vec![Step::Do(what.into())]));
        }
        let is_tab = |item: &Item| item.kind == "tab" && is_about(matcher::label(item), app);
        if is_browser(&view.app_id) && how == Leaving::Quit && view.items.iter().any(is_tab) {
            return Ok(Leaves::Else(vec![
                Step::Go(app.into()),
                Step::Do("Close Tab".into()),
            ]));
        }
        let is_it = |item: &Item| !item.around && is_about(matcher::label(item), app);
        if view.items.iter().any(is_it) {
            return Ok(Leaves::Else(vec![Step::Do(said.into())]));
        }
        let mut name = app.chars();
        let first = name.next().map(|first| first.to_uppercase().to_string());
        Err(Outcome::Failed(format!(
            "{}{} is not open.",
            first.unwrap_or_default(),
            name.as_str()
        )))
    }

    /// Goes to a place that many websites and apps have. `None` if it does not know where that is.
    pub(super) fn go_to_spot(
        &mut self,
        name: &str,
        app: Option<String>,
        place: Option<&str>,
        said: &str,
        mut view: View,
    ) -> Result<Option<Went>, Outcome> {
        if let Some(place) = place {
            if !is_in(&view, place) {
                if !self.body.has_app(place)
                    && let Some(address) = sites::spot(place, name)
                {
                    return self.open_page(address, view).map(Some);
                }
                self.go_to(place)?;
                view = self.come_up(&view, |now| spots::on(now, name).is_some())?;
            }
            // Its own settings are not somewhere on the page.
            if is_browser(&view.app_id) && is_about(&view.app_name, place) {
                return Ok(None);
            }
        } else if matcher::with_name(&view.items, said).is_some() {
            return Ok(None);
        }
        let is_finder = view.app_id == FINDER;
        if view.loading && spots::on(&view, name).is_none() && sites::spot_here(&view.address, name).is_some()
        {
            view = self.come_up(&view, |now| spots::on(now, name).is_some())?;
        }
        for _ in 0..MAX_TRIES {
            let Some(link) = spots::on(&view, name).filter(|_| !is_finder).cloned() else {
                break;
            };
            if let Some(did) = self.go_through(&link, &view)? {
                return Ok(Some((did, view)));
            }
            view = self.view()?;
        }
        if let Some(address) = sites::spot_here(&view.address, name) {
            return self.open_page(address, view).map(Some);
        }
        match app {
            Some(app) => self.open_app(app, view).map(Some),
            // There are many people on such a page, and a guess would open one of them.
            None if name == "profile" && sites::spot_here(&view.address, "messages").is_some() => {
                Err(Outcome::NotFound(said.into()))
            }
            None => Ok(None),
        }
    }

    /// Clicks on something that opens something else. Some only listen to the mouse, and a link also has an address.
    /// `None` if it is not there any more.
    pub(super) fn go_through(&mut self, link: &Item, view: &View) -> Result<Option<String>, Outcome> {
        let Some(did) = self.carry_out(&use_item(link, 1, None))? else {
            return Ok(None);
        };
        if is_same_page(&link.leads, &view.address) {
            return Ok(Some(did));
        }
        let begun = Instant::now();
        let (mut now, changed) = self.settle(view, REACTION, View::eq)?;
        // Something always moves on some pages, so there only another address tells that it worked.
        let has_address = link.leads.starts_with("https://") && !view.address.is_empty();
        if changed && !has_address {
            return Ok(Some(did));
        }
        while changed && now.address == view.address {
            let patience = if now.loading { ARRIVING } else { LOADING };
            if begun.elapsed() > patience {
                break;
            }
            sleep(PAUSE);
            self.still_running()?;
            now = self.view()?;
        }
        if now.address != view.address {
            return Ok(Some(did));
        }
        let again = if link.leads.starts_with("https://") {
            self.carry_out(&(vec![Action::OpenSite(link.leads.clone())], None))?
        } else {
            self.body.by_mouse();
            self.carry_out(&use_item(link, 1, None))?
        };
        Ok(Some(again.unwrap_or(did)))
    }

    fn open_page(&mut self, address: String, view: View) -> Result<Went, Outcome> {
        let did = self.carry_out(&(vec![Action::OpenSite(address)], None))?;
        Ok((did.ok_or_else(stuck)?, view))
    }

    fn open_app(&mut self, name: String, view: View) -> Result<Went, Outcome> {
        let did = self.carry_out(&(vec![Action::OpenApp(name)], None))?;
        Ok((did.ok_or_else(stuck)?, view))
    }

    /// Waits until this is on the screen, or nothing more comes.
    fn come_up(&mut self, before: &View, is_there: impl Fn(&View) -> bool) -> Result<View, Outcome> {
        let begun = Instant::now();
        let (mut last, _) = self.settle(before, LOADING, View::eq)?;
        let mut since = Instant::now();
        while !is_there(&last) && since.elapsed() < LOADING && begun.elapsed() < ARRIVING {
            sleep(PAUSE);
            self.still_running()?;
            let now = self.view()?;
            if now != last || now.loading {
                (last, since) = (now, Instant::now());
            }
        }
        Ok(last)
    }

    /// Opens a website, or what is there for it already: a tab, or something `on_page` with that name. Returns what was done, and the screen before it.
    pub(super) fn open_site(&mut self, name: &str, on_page: bool) -> Result<(String, Option<View>), Outcome> {
        let view = self.view()?;
        if is_browser(&view.app_id) && sites::is_at(&view.address, name) {
            return Ok((format!("leave {name} open"), None));
        }
        let opens = ["app", "button", "file", "folder", "link"];
        let named = matcher::with_name(&view.items, name)
            .filter(|item| on_page && opens.contains(&item.kind.as_str()));
        let tab = || {
            view.items
                .iter()
                .find(|item| item.kind == "tab" && is_about(matcher::label(item), name))
        };
        let plan = match named.or_else(tab) {
            Some(item) if item.name.ends_with(", on") => {
                return Ok((format!("leave \"{}\" open", matcher::label(item)), None));
            }
            Some(item) => {
                let is_file = ["app", "file", "folder"].contains(&item.kind.as_str());
                use_item(item, if is_file { 2 } else { 1 }, None)
            }
            None => {
                let address = sites::address(name).ok_or_else(|| Outcome::NotFound(name.into()))?;
                (vec![Action::OpenSite(address)], None)
            }
        };
        let did = self.carry_out(&plan)?;
        did.map(|did| (did, Some(view)))
            .ok_or_else(|| Outcome::Stuck("The screen changed.".into()))
    }
}

/// Does this title have that name in it as whole words?
pub(super) fn is_about(title: &str, name: &str) -> bool {
    let words = |text: &str| -> Vec<String> {
        let words = text.split(|c: char| !c.is_alphanumeric());
        words
            .filter(|word| !word.is_empty())
            .map(str::to_lowercase)
            .collect()
    };
    let (title, name) = (words(title), words(name));
    !name.is_empty() && title.windows(name.len()).any(|some| some == name)
}

/// Is this app or website in front already?
pub(super) fn is_in(view: &View, place: &str) -> bool {
    if is_about(&view.app_name, place) {
        return true;
    }
    if view.address.starts_with("https://") {
        return sites::is_at(&view.address, place);
    }
    let is_open_tab = |item: &Item| {
        item.kind == "tab" && item.around && item.name.ends_with(", on") && is_about(&item.name, place)
    };
    is_about(&view.window, place) || view.items.iter().any(is_open_tab)
}

/// Do both lead to the same page? What comes after "#" is only another part of it.
fn is_same_page(a: &str, b: &str) -> bool {
    let page = |address: &str| {
        let page = address.split('#').next().unwrap_or_default();
        page.trim_end_matches('/').to_owned()
    };
    page(a) == page(b)
}
