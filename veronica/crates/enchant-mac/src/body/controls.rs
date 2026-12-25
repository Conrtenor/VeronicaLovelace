//! Reads what is on the screen by name and position, through macOS Accessibility.

use super::apps;
use super::capture::{self, Wanted};
use super::input;
use accessibility_sys::*;
use core_foundation::array::CFArray;
use core_foundation::base::{CFHash, CFRange, CFType, CFTypeRef, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::CFDictionary;
use core_foundation::number::CFNumber;
use core_foundation::string::CFString;
use core_foundation::url::CFURL;
use enchant_core::action::{Leaving, Point};
use enchant_core::models::matcher::{SUBMENU, last_part};
use enchant_core::models::messages;
use enchant_core::models::page::{self, Page};
use enchant_core::models::spots;
use enchant_core::safety::policy::{Target, is_browser};
use enchant_core::view::{Commands, Item, Rect, View};
use objc2::rc::Retained;
use objc2_app_kit::{NSRunningApplication, NSWorkspace};
use objc2_foundation::ns_string;
use std::collections::{BTreeMap, HashSet};
use std::mem::{replace, take};
use std::ops::Range;
use std::path::Path;
use std::ptr;
use std::sync::{Mutex, MutexGuard, Once, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

mod scrolling;

/// Only here do pictures and names stand for files. In other apps they may just mention one.
const FINDER: &str = "com.apple.finder";
/// A screen with more than this is cut off. The model reads every line.
const MOST_ITEMS: usize = 250;
/// The same for a whole page, also below the edge of the window, and how long reading that may take.
const MOST_ON_PAGE: usize = 3000;
const READING: Duration = Duration::from_millis(2500);
/// How long it waits for the words on a page if there are none.
const FILLING: Duration = Duration::from_millis(1000);
/// How long the first look at any other app may find no page in it. It took 50 ms.
const LOOKING_TWICE: Duration = Duration::from_millis(150);
/// Some apps answer slowly. After this we use what we have.
const PATIENCE: Duration = Duration::from_millis(700);
/// How long an app gets to find out where its own page is.
const WAKING: Duration = Duration::from_millis(200);
/// How close words have to be to a control to be its label, in points.
const NEAR: f64 = 30.0;
/// How far an arrow can be from the words it belongs to, in points.
const MOST_BETWEEN: f64 = 400.0;
/// Less room than this beside the words is not a box, in points.
const SMALLEST_BOX: f64 = 8.0;

/// How long a window may take to go away.
const LEAVING: Duration = Duration::from_secs(3);
/// The buttons that every window has.
const OF_THE_WINDOW: [&str; 3] = ["Close window", "Minimise window", "Full screen"];

/// How many icons it takes from one screen.
const MOST_ICONS: usize = 60;
/// How wide and high icons are, in points.
const ICON: std::ops::RangeInclusive<f64> = 10.0..=80.0;

/// For things that were already checked to be on the screen.
const EVERYWHERE: Rect = Rect {
    x: -1e5,
    y: -1e5,
    width: 2e5,
    height: 2e5,
};

/// Has the person allowed Veronica to use the computer? If not, macOS asks them.
pub fn allowed() -> Result<(), String> {
    // SAFETY: a constant string from the system, and a dictionary that outlives the call.
    let yes = unsafe {
        let ask = CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt);
        let options = CFDictionary::from_CFType_pairs(&[(ask, CFBoolean::true_value())]);
        AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef())
    };
    yes.then_some(()).ok_or_else(|| {
        "Veronica may not use the computer yet. Allow it in System Settings, Privacy & Security, \
         Accessibility, then start it again."
            .into()
    })
}

/// How long the cursor may take to get to a field.
const MOVING: Duration = Duration::from_millis(150);
/// How long a list gets to open.
const OPENING: Duration = Duration::from_millis(400);
/// How long a page may take to find what fits the words in a field.
const LOOKING_UP: Duration = Duration::from_millis(1200);
/// macOS lets a list fade away for 0.4 s, and the app only hears about the choice after that.
const FADING: Duration = Duration::from_millis(1000);
/// Longer menus are lists of bookmarks and such, not of commands.
const LONG_MENU: usize = 60;
/// How often it presses "+" before it gives up.
const MOST_PRESSES: usize = 100;

/// How long an app made with Electron may take before it tells what is in it. It waits 2 s on purpose.
const WAKING_UP: Duration = Duration::from_millis(3500);
/// The apps that Veronica keeps awake, and since when. Not those that someone else woke up.
static AWAKE: Mutex<BTreeMap<i32, Instant>> = Mutex::new(BTreeMap::new());

fn awake() -> MutexGuard<'static, BTreeMap<i32, Instant>> {
    AWAKE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Apps made with Electron only tell what is in their windows after someone asks them to. Is it one of
/// those, and does it still need a moment?
fn waking(app: &NSRunningApplication, element: &CFType) -> bool {
    let folder = app.bundleURL().and_then(|url| url.path());
    if !folder.is_some_and(|folder| apps::is_electron(Path::new(&folder.to_string()))) {
        return false;
    }
    let since = *awake().entry(app.processIdentifier()).or_insert_with(|| {
        AT_THE_END.call_once(|| {
            // SAFETY: the function is there as long as the program is.
            unsafe { atexit(let_all_rest) };
        });
        keep_awake(element, true);
        Instant::now()
    });
    since.elapsed() < WAKING_UP
}

/// The first time anyone asks, an app with a page in it says that there is none. Is it that early?
fn is_first_look(seen: &mut BTreeMap<i32, Instant>, pid: i32, is_browser: bool, now: Instant) -> bool {
    let since = *seen.entry(pid).or_insert(now);
    now.duration_since(since) < if is_browser { FILLING } else { LOOKING_TWICE }
}

fn is_early(pid: i32, is_browser: bool) -> bool {
    static SEEN: Mutex<BTreeMap<i32, Instant>> = Mutex::new(BTreeMap::new());
    let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    is_first_look(&mut seen, pid, is_browser, Instant::now())
}

/// Is there an app that Veronica keeps awake?
pub fn keeps_awake() -> bool {
    !awake().is_empty()
}

static AT_THE_END: Once = Once::new();

unsafe extern "C" {
    /// Runs `last` when this program ends. That is the only thing that happens if macOS quits it.
    fn atexit(last: extern "C" fn()) -> i32;
}

extern "C" fn let_all_rest() {
    let_rest();
}

/// Lets those apps be as they were. Some work differently while they are awake.
pub fn let_rest() {
    for pid in std::mem::take(&mut *awake()).into_keys() {
        keep_awake(&app_element(pid), false);
    }
}

fn keep_awake(app: &CFType, yes: bool) {
    let name = CFString::from_static_string("AXManualAccessibility");
    let yes = CFBoolean::from(yes);
    // Some versions report an error although it works, so this does not look at the answer.
    // SAFETY: `app` is an accessibility element, and the name and the value outlive the call.
    unsafe {
        let app = app.as_CFTypeRef() as AXUIElementRef;
        AXUIElementSetAttributeValue(app, name.as_concrete_TypeRef(), yes.as_CFTypeRef());
    }
}

fn app_element(pid: i32) -> CFType {
    // SAFETY: the call returns a new object, which `CFType` then owns.
    unsafe {
        let element = AXUIElementCreateApplication(pid);
        AXUIElementSetMessagingTimeout(element, 0.3);
        CFType::wrap_under_create_rule(element.cast())
    }
}

/// An app that was read, with a hold on everything in it.
pub struct App {
    pub pid: i32,
    /// Asked for this process again, macOS sometimes says there is none while other apps start or quit.
    running: Retained<NSRunningApplication>,
    pub view: View,
    /// The same things before they got their names from each other.
    single: Vec<Item>,
    /// Where its window was when it was read.
    place: Option<Rect>,
    element: CFType,
    /// `Item::id` is the position in here.
    things: Vec<CFType>,
    /// How many of those are on the screen. After them come commands in closed menus.
    on_screen: usize,
    /// Which of them are choices in a list that the page drew itself.
    drawn: Range<usize>,
    /// Which of them `whole` found. Most of those are out of sight.
    far: Range<usize>,
    /// There is a web page in it.
    page: bool,
    /// The main part of the window said it was somewhere else.
    lost: bool,
}

impl App {
    /// The app in front.
    pub fn front() -> Result<Self, String> {
        let front = NSWorkspace::sharedWorkspace().frontmostApplication();
        Self::read_all(&front.ok_or("no app is in front")?, false)
    }

    /// Reads the same app again.
    pub fn again(&self) -> Result<Self, String> {
        if self.running.isTerminated() {
            return Err(format!("{} was closed", self.view.app_name));
        }
        Self::read_all(&self.running, self.lost)
    }

    /// The first time anyone asks, Safari may say that its page is one window height too low. A
    /// moment later it knows better. If an app always says such things, that is how it is.
    fn read_all(app: &Retained<NSRunningApplication>, always_lost: bool) -> Result<Self, String> {
        let begun = Instant::now();
        loop {
            let read = Self::read(app)?;
            if !read.lost || always_lost || begun.elapsed() > WAKING {
                return Ok(read);
            }
            sleep(Duration::from_millis(10));
        }
    }

    pub fn in_front(&self) -> bool {
        let front = NSWorkspace::sharedWorkspace().frontmostApplication();
        front.is_some_and(|app| app.processIdentifier() == self.pid)
    }

    /// Everything with a name: its menus and its current window.
    fn read(app: &Retained<NSRunningApplication>) -> Result<Self, String> {
        let text =
            |s: Option<Retained<objc2_foundation::NSString>>| s.map_or(String::new(), |s| s.to_string());
        let pid = app.processIdentifier();
        let mut view = View {
            app_id: text(app.bundleIdentifier()),
            app_name: text(app.localizedName()),
            ..View::default()
        };
        let element = app_element(pid);
        let mut walk = Walk {
            shows_files: view.app_id == FINDER,
            deadline: Instant::now() + PATIENCE,
            most: MOST_ITEMS,
            whole: false,
            all_rows: false,
            columns: None,
            items: vec![],
            icons: vec![],
            things: vec![],
            browser: is_browser(&view.app_id),
            page: false,
            inside: false,
            address: String::new(),
            loading: false,
            leads: String::new(),
            aside: false,
            place: Rect::default(),
            port: None,
            seen: HashSet::new(),
            lost: false,
        };
        if let Some(bar) = get(&element, kAXMenuBarAttribute) {
            walk.visit(&bar, &EVERYWHERE);
        }
        let mut place = None;
        if let Some(window) = window(&element) {
            let (raw, children) = read(&window);
            view.window = raw.title;
            place = Some(raw.frame);
            children.iter().for_each(|child| walk.visit(child, &raw.frame));
            walk.visit_forgotten(&element, &raw.frame);
            // Other windows, like the one for saving a file, always tell what is in them.
            let empty = raw.subrole == kAXStandardWindowSubrole && !walk.page;
            view.waking = empty && (waking(app, &element) || is_early(pid, walk.browser));
        }
        let single = walk.items.clone();
        view.items = join_labels(walk.items);
        view.icons = walk.icons;
        view.address = walk.address;
        view.loading = walk.loading;
        Ok(Self {
            pid,
            running: app.clone(),
            view,
            single,
            place,
            element,
            on_screen: walk.things.len(),
            drawn: 0..0,
            far: 0..0,
            page: walk.page,
            things: walk.things,
            lost: walk.lost,
        })
    }

    /// Everything that is written in the window, also further down, for answering questions.
    pub fn page(&self) -> Page {
        let begun = Instant::now();
        loop {
            let items = self.written();
            // The first time anyone asks, a web page says that there is nothing in it.
            let says = |item: &Item| ["text", "heading"].contains(&item.kind.as_str());
            if items.iter().any(says) || begun.elapsed() > FILLING {
                return Page::new(&self.view.app_name, &self.view.window, &items);
            }
            sleep(Duration::from_millis(50));
        }
    }

    /// Can you see the words that begin here? They may be further down, or below a bar at the top.
    pub fn shows(&self, place: &Rect) -> bool {
        let (x, y) = (
            place.x + place.width.min(24.0) / 2.0,
            place.y + place.height.min(24.0) / 2.0,
        );
        let words = [kAXStaticTextRole, "AXHeading", "AXLink"];
        let is_it = |raw: Raw| words.contains(&raw.role.as_str()) && overlap(&raw.frame, place);
        capture::on_top(self.pid, Point { x, y })
            && self.at((x, y)).is_some_and(|thing| is_it(read(&thing).0))
    }

    fn written(&self) -> Vec<Item> {
        let mut walk = self.walk_all(READING, false);
        // What is around a page says nothing about it, and nobody asked about the other tabs.
        if walk.page {
            walk.items.retain(|item| !item.around);
        }
        let mut items = join_labels(walk.items);
        items.retain(|item| {
            let words = item.name.strip_suffix(", not available").unwrap_or(&item.name);
            !OF_THE_WINDOW.contains(&words) && (item.kind != "text" || words != self.view.window)
        });
        items
    }

    /// Reads all of the window, also what is out of sight. Long lists only name the rows that you can see, unless
    /// it wants `all_rows`.
    fn walk_all(&self, patience: Duration, all_rows: bool) -> Walk {
        let mut walk = Walk {
            shows_files: self.view.app_id == FINDER,
            deadline: Instant::now() + patience,
            most: MOST_ON_PAGE,
            whole: true,
            all_rows,
            columns: None,
            items: vec![],
            icons: vec![],
            things: vec![],
            browser: is_browser(&self.view.app_id),
            page: false,
            inside: false,
            address: String::new(),
            loading: false,
            leads: String::new(),
            aside: false,
            place: Rect::default(),
            port: None,
            seen: HashSet::new(),
            lost: false,
        };
        if let Some(window) = window(&self.element) {
            let (_, children) = read(&window);
            children.iter().for_each(|child| walk.visit(child, &EVERYWHERE));
            walk.visit_forgotten(&self.element, &EVERYWHERE);
        }
        walk
    }

    /// The window it read, for taking a picture of it.
    pub fn wanted<'a>(&'a self, only: &'a [String]) -> Wanted<'a> {
        Wanted {
            app_id: &self.view.app_id,
            title: &self.view.window,
            place: self.place,
            only,
        }
    }

    /// Where the current window is now.
    pub fn window(&self) -> Option<Rect> {
        Some(read(&window(&self.element)?).0.frame)
    }

    /// What acting on this item would land on. `None` if it is no longer what it was.
    pub fn target(&self, item: &Item) -> Option<Target> {
        let raw = self.raw(self.things.get(item.id)?);
        if self.is_command(item) {
            let same = !raw.disabled && raw.title.trim() == last_part(&item.name);
            return same.then(|| self.describe(&raw, Some(item)));
        }
        still_there(&raw, item).then(|| self.describe(&raw, Some(item)))
    }

    /// Is this in a closed menu, so not on the screen?
    pub fn is_command(&self, item: &Item) -> bool {
        item.id >= self.on_screen && !self.drawn.contains(&item.id) && !self.far.contains(&item.id)
    }

    /// The commands in this closed menu, or in all of them. They can be pressed without opening it.
    /// Their place is that of the menu, so that the pointer has somewhere to go.
    pub fn commands(&mut self, menu: Option<&Item>) -> Commands {
        let all = || self.view.items.iter().filter(|item| item.kind == "menu").cloned();
        let menus: Vec<Item> = menu.map_or_else(|| all().collect(), |menu| vec![menu.clone()]);
        let deadline = Instant::now() + PATIENCE;
        let mut found = Commands::default();
        for menu in menus {
            let lists = self.things.get(menu.id).map_or(vec![], |menu| read(menu).1);
            for list in lists {
                let inside = format!("{}{SUBMENU}", menu.name);
                self.add_commands(&list, &inside, 1, &menu.frame, deadline, &mut found);
            }
        }
        if Instant::now() > deadline {
            // From half a list, a model would pick something that only looks right.
            return Commands::default();
        }
        found
    }

    fn add_commands(
        &mut self,
        list: &CFType,
        inside: &str,
        depth: u8,
        place: &Rect,
        deadline: Instant,
        found: &mut Commands,
    ) {
        let things = read(list).1;
        if things.len() > LONG_MENU {
            return;
        }
        for thing in things {
            if Instant::now() > deadline {
                return;
            }
            let (raw, lists) = read(&thing);
            let name = format!("{inside}{}", raw.title.trim());
            if raw.title.trim().is_empty() {
                continue;
            }
            if lists.is_empty() {
                let id = self.things.len();
                self.things.push(thing);
                let to = if raw.disabled {
                    &mut found.off
                } else {
                    &mut found.on
                };
                to.push(Item {
                    id,
                    name,
                    kind: "menu item".into(),
                    frame: *place,
                    ..Item::default()
                });
            } else if depth == 1 && !raw.disabled {
                for list in lists {
                    self.add_commands(&list, &format!("{name}{SUBMENU}"), 2, place, deadline, found);
                }
            }
        }
    }

    /// What there is to choose from in this list, which was just opened. Empty if no list opens.
    pub fn choices(&mut self, list: &Item) -> Vec<Item> {
        let begun = Instant::now();
        let mut last = vec![];
        self.drawn = 0..0;
        let open = loop {
            if let Some(open) = self.open_list(list) {
                break open;
            }
            // Many pages draw their lists themselves. Then the choices are just new things on the page.
            if self.page {
                let now = self.new_things();
                if now.len() > 1 && now == last {
                    return self.take_in(now);
                }
                last = now;
            }
            if begun.elapsed() > OPENING {
                return vec![];
            }
            sleep(Duration::from_millis(5));
        };
        let mut found = vec![];
        for thing in read(&open).1.into_iter().take(MOST_ITEMS) {
            let (raw, more) = read(&thing);
            let Some(name) = choice(&raw, !more.is_empty()) else {
                continue;
            };
            found.push(Item {
                id: self.things.len(),
                name,
                kind: "option".into(),
                frame: raw.frame,
                ..Item::default()
            });
            self.things.push(thing);
        }
        found
    }

    /// Does this button say that it opens something, and is that closed?
    pub fn opens(&self, button: &Item) -> bool {
        let Some(thing) = self.things.get(button.id).filter(|_| self.page && !button.around) else {
            return false;
        };
        // Safari always answers this, but only names it where the page says so.
        let is_open = get(thing, "AXExpanded").and_then(|open| open.downcast::<CFBoolean>());
        is_open.is_some_and(|open| !bool::from(open)) && has_attribute(thing, "AXExpanded")
    }

    /// The same for a list that only opens for the mouse or a key. macOS presses it, and nothing happens.
    pub fn choices_by_key(&mut self, list: &Item) -> Vec<Item> {
        if !self.page || list.around || !self.new_things().is_empty() || !self.focus(list) {
            return vec![];
        }
        match input::press_key(self.pid, "space") {
            Ok(()) => self.choices(list),
            Err(_) => vec![],
        }
    }

    /// What this field offers for the words in it, if it is one that has a list.
    pub fn offers(&mut self, field: &Item, text: &str) -> Vec<Item> {
        self.drawn = 0..0;
        let has_list = |thing: &CFType| {
            let (raw, _) = read(thing);
            // In a search, choosing something is already the next step.
            raw.role == kAXComboBoxRole && !label(&raw).to_lowercase().contains("search")
        };
        if !self.page || !self.things.get(field.id).is_some_and(has_list) {
            return vec![];
        }
        let begun = Instant::now();
        let text = text.trim().to_lowercase();
        let mut last = vec![];
        while begun.elapsed() < if last.is_empty() { OPENING } else { LOOKING_UP } {
            let mut now = self.new_things();
            // The field itself has new words in it, too.
            now.retain(|(item, _)| !within(&item.frame, &field.frame));
            let fits = |(item, _): &(Item, CFType)| item.name.to_lowercase().contains(&text);
            if now.iter().any(fits) && now == last {
                return self.take_in(now);
            }
            last = now;
            sleep(Duration::from_millis(5));
        }
        vec![]
    }

    /// All that this opened on the page, if that is not a list of the system. Waits until it is something
    /// else than this.
    pub fn calendar(&mut self, list: &Item, before: &[Item]) -> Vec<Item> {
        let names = |items: &mut dyn Iterator<Item = &Item>| -> Vec<String> {
            items.map(|item| item.name.clone()).collect()
        };
        let before = names(&mut before.iter());
        let begun = Instant::now();
        let mut last = vec![];
        while self.page && begun.elapsed() < OPENING && self.open_list(list).is_none() {
            let now = self.all_new_things(true);
            let is_new = now.len() > 1 && names(&mut now.iter().map(|(item, _)| item)) != before;
            if is_new && now == last {
                return self.take_in(now);
            }
            last = now;
            sleep(Duration::from_millis(5));
        }
        vec![]
    }

    /// What is on the page now and was not when it was read, without what is only there to be read.
    fn new_things(&self) -> Vec<(Item, CFType)> {
        self.all_new_things(false)
    }

    fn all_new_things(&self, headings: bool) -> Vec<(Item, CFType)> {
        let Ok(now) = self.again() else {
            return vec![];
        };
        new_in(&self.single, &now.single, headings)
            .into_iter()
            .filter_map(|item| Some((item.clone(), now.things.get(item.id)?.clone())))
            .collect()
    }

    /// Keeps them, so that they can be clicked.
    fn take_in(&mut self, new: Vec<(Item, CFType)>) -> Vec<Item> {
        let begin = self.things.len();
        let mut items = vec![];
        for (mut item, thing) in new {
            item.id = self.things.len();
            self.things.push(thing);
            items.push(item);
        }
        self.drawn = begin..self.things.len();
        items
    }

    /// The list that this button opened. Most apps say that it is in the button. Safari does not, but
    /// it tells what is at a spot in there.
    fn open_list(&self, list: &Item) -> Option<CFType> {
        let is_menu = |thing: &CFType| read(thing).0.role == kAXMenuRole;
        let inside = read(self.things.get(list.id)?).1;
        if let Some(menu) = inside.into_iter().find(is_menu) {
            return Some(menu);
        }
        let frame = capture::menu(self.pid)?;
        // At the very top can be an arrow for more.
        let spots = [frame.middle(), (frame.middle().0, frame.y + 20.0)];
        spots.into_iter().find_map(|spot| {
            let parent = get(&self.at(spot)?, kAXParentAttribute)?;
            is_menu(&parent).then_some(parent)
        })
    }

    /// Waits until this list shows what was chosen in it. `false` if it did not take the choice.
    pub fn took(&self, list: &Item, choice: &Item) -> bool {
        let begun = Instant::now();
        loop {
            let now = self.things.get(list.id).map(|list| read(list).0.value);
            let now = now.unwrap_or_default();
            // While it still fades, it can show the old one.
            if capture::menu(self.pid).is_none() && shows(&list.name, &choice.name, now.trim()) {
                return true;
            }
            // A calendar stays open in some pages, and the field says the day in its own way.
            let says_more = !now.trim().is_empty() && !list.name.ends_with(now.trim());
            if self.drawn.contains(&choice.id) && says_more {
                return true;
            }
            // Some lists on pages never show it, and are only gone.
            if self.drawn.contains(&choice.id) && self.target(choice).is_none() {
                return true;
            }
            if begun.elapsed() > FADING {
                return false;
            }
            sleep(Duration::from_millis(10));
        }
    }

    /// Closes this list, and nothing in it is chosen.
    pub fn close(&self, list: &Item) {
        if !self.drawn.is_empty() {
            return self.close_drawn(list);
        }
        if let Some(open) = self.open_list(list) {
            let _ = perform(&open, kAXCancelAction);
        }
        let begun = Instant::now();
        while capture::menu(self.pid).is_some() && begun.elapsed() < OPENING {
            sleep(Duration::from_millis(10));
        }
    }

    /// The same for a list that the page drew itself. Most close when you click them again. Escape comes
    /// second, because it could also close what the list is in.
    fn close_drawn(&self, list: &Item) {
        let is_open = || {
            let thing = self.things.get(self.drawn.start);
            thing.is_some_and(|thing| item(&read(thing).0, &EVERYWHERE).is_some())
        };
        let gone = || {
            let begun = Instant::now();
            while is_open() && begun.elapsed() < MOVING {
                sleep(Duration::from_millis(10));
            }
            !is_open()
        };
        let _ = self.press(list);
        if !gone() {
            let _ = input::press_key(self.pid, "escape");
            gone();
        }
    }

    /// The thing at this place on the screen, if it is one of this app.
    fn at(&self, place: (f64, f64)) -> Option<CFType> {
        at(&self.element, place)
    }

    /// What is at this place on the screen, by name if it has one.
    pub fn target_at(&self, (x, y): (f64, f64)) -> Target {
        let mut thing = self.at((x, y));
        // The innermost thing often has no name of its own.
        for _ in 0..=3 {
            let Some(element) = thing else { break };
            let raw = self.raw(&element);
            if item(&raw, &EVERYWHERE).is_some_and(|item| item.covers((x, y))) {
                return self.describe(&raw, None);
            }
            thing = get(&element, kAXParentAttribute);
        }
        self.describe(&Raw::default(), None)
    }

    /// What typing would go into: the field the cursor is in.
    pub fn focused(&self) -> Option<(Rect, Target)> {
        let raw = self.raw(&get(&self.element, kAXFocusedUIElementAttribute)?);
        Some((raw.frame, self.describe(&raw, None)))
    }

    /// What pressing a key would act on. Return presses the blue button of a window, if it has one.
    pub fn target_of_key(&self, key: &str) -> Target {
        let focused = get(&self.element, kAXFocusedUIElementAttribute);
        let raw = focused
            .as_ref()
            .map(|focused| self.raw(focused))
            .unwrap_or_default();
        let on_button = item(&raw, &EVERYWHERE).is_some_and(|item| item.kind == "button");
        if key != "return" || raw.role == kAXTextAreaRole || on_button {
            return self.describe(&raw, None);
        }
        // Questions often sit inside a window, so the button may belong to something in between.
        let mut around = focused.or_else(|| window(&self.element));
        while let Some(thing) = around {
            if let Some(button) = get(&thing, kAXDefaultButtonAttribute) {
                return self.describe(&self.raw(&button), None);
            }
            around = get(&thing, kAXParentAttribute);
        }
        self.describe(&raw, None)
    }

    fn raw(&self, thing: &CFType) -> Raw {
        let mut raw = read(thing).0;
        if self.view.app_id != FINDER {
            raw.file.clear();
        }
        raw
    }

    fn describe(&self, raw: &Raw, known: Option<&Item>) -> Target {
        let now = item(raw, &EVERYWHERE);
        let kind = now.as_ref().map(|item| item.kind.clone());
        // What is written in a field is not its name.
        let label = match kind.as_deref() {
            Some("field" | "password field") => Some(label(raw).to_owned()).filter(|l| !l.is_empty()),
            _ => known.or(now.as_ref()).map(|item| item.name.clone()),
        };
        // The name of an icon is only what the model sees in it.
        let icon = known.filter(|item| item.kind == "icon");
        Target {
            app_id: Some(self.view.app_id.clone()),
            app_name: Some(self.view.app_name.clone()),
            // A link that is only a picture says nothing itself.
            role: kind.or_else(|| {
                known
                    .filter(|item| item.kind == "link")
                    .map(|item| item.kind.clone())
            }),
            label: label.filter(|_| icon.is_none()),
            looks: icon.map(|icon| icon.name.clone()).filter(|name| !name.is_empty()),
            secure: raw.subrole == kAXSecureTextFieldSubrole,
            own_window: self.pid == std::process::id() as i32,
        }
    }

    /// Presses it without the mouse. `false` if it cannot be pressed like that.
    #[allow(non_upper_case_globals)] // Apple's names
    pub fn press(&self, item: &Item) -> Result<bool, String> {
        match self.things.get(item.id) {
            Some(thing) => Self::press_it(thing),
            None => Ok(false),
        }
    }

    #[allow(non_upper_case_globals)] // Apple's names
    fn press_it(thing: &CFType) -> Result<bool, String> {
        if !can_press(thing) {
            return Ok(false);
        }
        match perform(thing, kAXPressAction) {
            // A menu that opens keeps the app busy, so it answers late. It was still pressed.
            kAXErrorSuccess | kAXErrorCannotComplete => Ok(true),
            kAXErrorActionUnsupported => Ok(false),
            error => Err(format!("The app refused the click ({error}).")),
        }
    }

    /// The same thing, also if the page has put a new one in its place.
    fn same_again(&self, item: &Item) -> Option<CFType> {
        let is_it = |thing: &CFType| still_there(&self.raw(thing), item);
        // First what is on the screen now. Safari still answers for a number that the page has replaced, and
        // says the old one.
        let mut thing = self.at(item.frame.middle());
        for _ in 0..3 {
            match thing {
                Some(found) if is_it(&found) => return Some(found),
                Some(other) => thing = get(&other, kAXParentAttribute),
                None => break,
            }
        }
        let is_near = |thing: &&CFType| nearly_there(&self.raw(thing), item);
        self.things.get(item.id).filter(is_near).cloned()
    }

    /// Sets a slider or a counter to this number, or a field to this day. Goes on as long as it `may`.
    pub fn set_number(&self, item: &Item, value: &str, may: &dyn Fn() -> bool) -> Result<(), String> {
        let gone = || "It is not there any more.".to_owned();
        let thing = self.things.get(item.id).ok_or_else(gone)?;
        if item.parts {
            return set_parts(thing, value, self.pid, may);
        }
        let no_number = || format!("\"{value}\" is no number.");
        // "+10%" is a part of the way up.
        let part = value
            .strip_suffix('%')
            .filter(|part| part.starts_with(['+', '-']));
        let is_slider = read(thing).0.role == kAXSliderRole;
        if let (Some(part), true) = (part, is_slider) {
            return nudge(thing, part.parse().map_err(|_| no_number())?, may);
        }
        let wanted: Option<f64> = match part {
            None => Some(value.parse().map_err(|_| no_number())?),
            Some(_) => None, // The next number.
        };
        if let (Some(wanted), true) = (wanted, is_slider) {
            return slide(thing, wanted, may);
        }
        let i = self
            .view
            .items
            .iter()
            .position(|other| other.id == item.id && other.dial);
        let i = i
            .filter(|i| (1..self.view.items.len() - 1).contains(i))
            .ok_or_else(gone)?;
        let (less, more) = (&self.view.items[i - 1], &self.view.items[i + 1]);
        let now = || {
            begins_with_number(&read(&self.same_again(item)?).0.value)?
                .parse::<f64>()
                .ok()
        };
        let one = if value.starts_with('-') { -1.0 } else { 1.0 };
        let wanted = wanted.or_else(|| Some(now()? + one)).ok_or_else(gone)?;
        for _ in 0..MOST_PRESSES {
            let before = now().ok_or_else(gone)?;
            if before == wanted || !may() {
                return Ok(());
            }
            let button = if before < wanted { more } else { less };
            let pressed = match self.same_again(button) {
                Some(button) => Self::press_it(&button)?,
                None => false,
            };
            if !pressed {
                return Err(format!("It only goes to {before}."));
            }
            let begun = Instant::now();
            while now().is_none_or(|now| now == before) {
                if begun.elapsed() > OPENING {
                    return Err(format!("It only goes to {before}."));
                }
                sleep(Duration::from_millis(3));
            }
        }
        Err(format!("{value} is too far away."))
    }

    /// Puts the cursor in a field without the mouse. `false` if that did not work.
    pub fn focus(&self, item: &Item) -> bool {
        let Some(thing) = self.things.get(item.id) else {
            return false;
        };
        if !set(thing, kAXFocusedAttribute, CFBoolean::true_value().as_CFTypeRef()) {
            return false;
        }
        // Some apps say yes and leave the cursor where it was.
        let begun = Instant::now();
        while begun.elapsed() < MOVING {
            let now = get(&self.element, kAXFocusedUIElementAttribute);
            if now.is_some_and(|now| within(&read(&now).0.frame, &item.frame)) {
                return true;
            }
            sleep(Duration::from_millis(5));
        }
        false
    }

    /// Selects everything in a one-line field, so that typing replaces it. In a longer text it
    /// puts the cursor at the end, unless something is selected.
    pub fn prepare_field(&self) {
        let Some(field) = get(&self.element, kAXFocusedUIElementAttribute) else {
            return;
        };
        let raw = read(&field).0;
        let length = raw.value.encode_utf16().count() as isize;
        let selected = selected(&field);
        let Some((location, length)) = where_to_type(raw.role == kAXTextAreaRole, length, selected) else {
            return;
        };
        let range = CFRange { location, length };
        // SAFETY: the value is made from a CFRange, as its type says, and is ours to free.
        unsafe {
            let value = AXValueCreate(kAXValueTypeCFRange, (&raw const range).cast());
            if !value.is_null() {
                let value = CFType::wrap_under_create_rule(value.cast());
                set(&field, kAXSelectedTextRangeAttribute, value.as_CFTypeRef());
            }
        }
    }

    /// What the field with the cursor says now.
    pub fn typed(&self) -> Option<String> {
        Some(read(&get(&self.element, kAXFocusedUIElementAttribute)?).0.value)
    }
}

/// How much of the text in this field is selected.
fn selected(field: &CFType) -> isize {
    let mut range = CFRange {
        location: 0,
        length: 0,
    };
    if let Some(value) = get(field, kAXSelectedTextRangeAttribute) {
        // SAFETY: the type is checked first, and it only writes to `range` if the value is one.
        unsafe {
            if value.type_of() == AXValueGetTypeID() {
                let value = value.as_CFTypeRef() as AXValueRef;
                AXValueGetValue(value, kAXValueTypeCFRange, (&raw mut range).cast());
            }
        }
    }
    range.length
}

/// What to select before typing, as a place and a length. `None` leaves it as it is.
fn where_to_type(long_text: bool, length: isize, selected: isize) -> Option<(isize, isize)> {
    match (long_text, selected) {
        (true, 0) => Some((length, 0)),
        (true, _) => None,
        (false, _) => Some((0, length)),
    }
}

fn number(element: &CFType) -> Option<f64> {
    get(element, kAXValueAttribute)?.downcast::<CFNumber>()?.to_f64()
}

/// The parts of a field for a day or a time, which are somewhere in these: what each is called, and its number.
fn parts(inside: &[CFType]) -> Vec<(String, i64, CFType)> {
    let mut found = vec![];
    let mut inside = inside.to_vec();
    for _ in 0..3 {
        let mut next = vec![];
        for thing in inside {
            let (raw, children) = read(&thing);
            if raw.role == kAXIncrementorRole {
                let number = raw.value.parse().unwrap_or(0);
                found.push((raw.description.to_lowercase(), number, thing));
            }
            next.extend(children);
        }
        inside = next;
    }
    found
}

fn part_called(name: &str, parts: &[(String, i64)]) -> Option<i64> {
    parts
        .iter()
        .find(|(other, _)| other == name)
        .map(|(_, value)| *value)
}

/// The pattern for this field and what is in it. The part for "AM" and "PM" is the only one without a name.
fn all_parts(parts: &[(String, i64)]) -> Option<(&'static str, String)> {
    let part = |name| part_called(name, parts);
    match (
        part("year"),
        part("month"),
        part("day"),
        part("hour"),
        part("minutes"),
    ) {
        // What is empty says 0.
        (Some(year), Some(month), Some(day), None, None) => {
            let is_empty = year == 0 || month == 0 || day == 0;
            let day = format!("{year:04}-{month:02}-{day:02}");
            Some((A_DAY, if is_empty { String::new() } else { day }))
        }
        (None, None, None, Some(hour), Some(minute)) => {
            let half = part("");
            let is_empty = hour == 0 && (half.is_some() || minute == 0) || half == Some(-1);
            let hour = half.map_or(hour, |half| hour % 12 + 12 * half);
            let time = format!("{hour:02}:{minute:02}");
            Some((A_TIME, if is_empty { String::new() } else { time }))
        }
        _ => None,
    }
}

/// The numbers for the parts, if it should say this. The field may have a part for "AM" and "PM".
fn wanted_parts(value: &str, has_half: bool) -> Option<Vec<(&'static str, i64)>> {
    let numbers = value.split(['-', ':']).map(|number| number.parse::<i64>().ok());
    match (numbers.collect::<Option<Vec<_>>>()?.as_slice(), has_half) {
        ([year, month, day], _) => Some(vec![("day", *day), ("month", *month), ("year", *year)]),
        ([hour, minute], false) => Some(vec![("minutes", *minute), ("hour", *hour)]),
        ([hour, minute], true) => {
            let hours = (hour + 11) % 12 + 1;
            Some(vec![("minutes", *minute), ("hour", hours), ("", hour / 12)])
        }
        _ => None,
    }
}

/// Is 0 something that this part can really say? If not, it is empty.
fn can_be_zero(name: &str, has_half: bool) -> bool {
    match name {
        "day" | "month" | "year" => false,
        "hour" => !has_half,
        _ => true,
    }
}

/// Sets each part of such a field. Safari says yes to a number and does nothing with it, but going one up or
/// down works, and 30 of those take less than 20 ms. Pages only hear "change" from those, and many wait for
/// "input". That comes from a key, but not if it was the first thing in an empty part. So the first part goes
/// one too far, and a key brings it back once the others are right.
fn set_parts(field: &CFType, value: &str, pid: i32, may: &dyn Fn() -> bool) -> Result<(), String> {
    let all = parts(&read(field).1);
    let has_half = all.iter().any(|(name, ..)| name.is_empty());
    let wanted =
        wanted_parts(value, has_half).ok_or_else(|| format!("\"{value}\" does not fit in there."))?;
    let known: Vec<_> = all
        .iter()
        .map(|(name, number, _)| (name.clone(), *number))
        .collect();
    let is_empty = all_parts(&known).is_none_or(|(_, value)| value.is_empty());
    let mut changes = vec![];
    for (name, number) in wanted {
        let part = all
            .iter()
            .find(|(other, ..)| other == name)
            .map(|(.., part)| part);
        let part = part.ok_or("It is not there any more.")?;
        // It may say 0 already, but only because it is empty.
        if is_empty || number_of(part) != Some(number) {
            changes.push((part, number, can_be_zero(name, has_half)));
        }
    }
    let mut back = None;
    for (i, &(part, number, can_be_zero)) in changes.iter().enumerate() {
        if is_empty && may() {
            let _ = perform(part, kAXIncrementAction);
            // Safari may need a moment. Counting on from the 0 of an empty part would go one too far.
            if !can_be_zero {
                waits_for(|| number_of(part) != Some(0));
            }
        }
        step_to(part, number, may)?;
        if i > 0 || !may() {
            continue;
        }
        let ways = [(kAXDecrementAction, "up"), (kAXIncrementAction, "down")];
        let way = ways.into_iter().find(|(away, _)| {
            let _ = perform(part, away);
            waits_for(|| number_of(part) != Some(number))
        });
        back = way.map(|(_, key)| key);
    }
    let Some(&(first, number, _)) = changes.first() else {
        return Ok(());
    };
    if let Some(key) = back
        && may()
        && focus(first)
        && may()
    {
        super::input::press_key(pid, key)?;
        waits_for(|| number_of(first) == Some(number));
    }
    step_to(first, number, may)
}

fn number_of(part: &CFType) -> Option<i64> {
    number(part).map(|number| number as i64)
}

/// `false` if it does not happen soon.
fn waits_for(is_it: impl Fn() -> bool) -> bool {
    let begun = Instant::now();
    while !is_it() {
        if begun.elapsed() > MOVING {
            return false;
        }
        sleep(Duration::from_millis(1));
    }
    true
}

/// Puts the cursor there.
fn focus(thing: &CFType) -> bool {
    let yes = CFBoolean::true_value();
    let is_there = || {
        get(thing, kAXFocusedAttribute)
            .and_then(|v| v.downcast::<CFBoolean>())
            .is_some_and(bool::from)
    };
    set(thing, kAXFocusedAttribute, yes.as_CFTypeRef()) && waits_for(is_there)
}

/// Lets a part of a field go up or down to this number.
fn step_to(part: &CFType, wanted: i64, may: &dyn Fn() -> bool) -> Result<(), String> {
    for _ in 0..MOST_PRESSES {
        let before = number_of(part).ok_or("It is not there any more.")?;
        if before == wanted || !may() {
            return Ok(());
        }
        let up = before < wanted;
        let _ = perform(
            part,
            if up {
                kAXIncrementAction
            } else {
                kAXDecrementAction
            },
        );
        waits_for(|| number_of(part) != Some(before));
        // It may have an end, or only go in steps of 15.
        if number_of(part).is_none_or(|now| (now - wanted).abs() >= (before - wanted).abs()) {
            return Err(format!("It does not go from {before} to {wanted}."));
        }
    }
    Err(format!("{wanted} is too far away."))
}

/// Where this many percent of the way from here lead to, but not past the end. On a slider for whole
/// numbers that is a whole number, too.
fn nudged(now: f64, (least, most): (f64, f64), percent: f64) -> f64 {
    let way = percent / 100.0 * (most - least);
    let way = if most - least > 5.0 {
        way.signum() * way.abs().round().max(1.0)
    } else {
        way
    };
    (now + way).clamp(least, most)
}

/// Moves a slider a part of its way up or down.
fn nudge(slider: &CFType, percent: f64, may: &dyn Fn() -> bool) -> Result<(), String> {
    let before = number(slider).ok_or("It shows no number.")?;
    let wanted = nudged(before, limits(slider), percent);
    if wanted == before {
        return Err("It is at the end already.".into());
    }
    let moved = slide(slider, wanted, may);
    // It may only take some numbers. What counts is that it went the right way.
    let went = number(slider).is_some_and(|now| (now - before) * percent > 0.0);
    if went {
        Ok(())
    } else {
        moved.and(Err("The slider did not move.".into()))
    }
}

/// The least and the most that this slider can be.
fn limits(slider: &CFType) -> (f64, f64) {
    let limit = |name| get(slider, name).and_then(|v| v.downcast::<CFNumber>()?.to_f64());
    let least = limit(kAXMinValueAttribute).unwrap_or(0.0);
    (least, limit(kAXMaxValueAttribute).unwrap_or(100.0))
}

/// Moves a slider as close to this number as it gets.
fn slide(slider: &CFType, wanted: f64, may: &dyn Fn() -> bool) -> Result<(), String> {
    let (least, most) = limits(slider);
    // On a slider from 0 to 1, 50 is the middle.
    let wanted = if most <= 1.0 && wanted > 1.0 {
        least + wanted / 100.0 * (most - least)
    } else {
        wanted
    };
    if !(least..=most).contains(&wanted) {
        return Err(format!("It only goes from {least} to {most}."));
    }
    // It may only take some numbers, like 200 and 210.
    let is_there = || number(slider).is_some_and(|now| (now - wanted).abs() <= (most - least) / 40.0);
    let arrives = || {
        let begun = Instant::now();
        while !is_there() && begun.elapsed() < MOVING {
            sleep(Duration::from_millis(3));
        }
        is_there()
    };
    // Safari says yes to a number and does nothing with it. It only takes one that is written out.
    let written = CFString::new(&wanted.to_string());
    for value in [written.as_CFTypeRef(), CFNumber::from(wanted).as_CFTypeRef()] {
        if may() && set(slider, kAXValueAttribute, value) && arrives() {
            return Ok(());
        }
    }
    let mut last = f64::INFINITY;
    while let Some(off) = number(slider).map(|now| now - wanted).filter(|_| may()) {
        if off.abs() >= last {
            break; // It does not get any closer.
        }
        last = off.abs();
        let _ = perform(
            slider,
            if off < 0.0 {
                kAXIncrementAction
            } else {
                kAXDecrementAction
            },
        );
        sleep(Duration::from_millis(5));
    }
    if is_there() || !may() {
        Ok(())
    } else {
        Err("The slider did not move there.".into())
    }
}

fn window(app: &CFType) -> Option<CFType> {
    get(app, kAXFocusedWindowAttribute).or_else(|| get(app, kAXMainWindowAttribute))
}

/// Closes or minimises the window of this app that was used last, or all of them.
pub fn leave_windows(pid: i32, name: &str, how: Leaving, all: bool) -> Result<(), String> {
    let app = app_element(pid);
    let windows = || {
        get(&app, kAXWindowsAttribute)
            .map(|windows| elements(&windows))
            .unwrap_or_default()
    };
    let is_away = |window: &CFType| is_true(window, kAXMinimizedAttribute);
    let mut these = match all {
        true => windows(),
        false => window(&app)
            .into_iter()
            .chain(windows())
            .filter(|window| how == Leaving::Close || !is_away(window))
            .take(1)
            .collect(),
    };
    these.retain(|window| get(window, kAXCloseButtonAttribute).is_some());
    if these.is_empty() {
        return Err(format!("{name} has no window open."));
    }
    for window in these {
        let before = windows().len();
        let done = || match how {
            Leaving::Minimise => is_away(&window),
            _ => windows().len() < before,
        };
        if how == Leaving::Minimise {
            set(
                &window,
                kAXMinimizedAttribute,
                CFBoolean::true_value().as_CFTypeRef(),
            );
        } else if let Some(button) = get(&window, kAXCloseButtonAttribute) {
            perform(&button, kAXPressAction);
        }
        let begun = Instant::now();
        while !done() {
            if begun.elapsed() > LEAVING {
                return Err(format!(
                    "The window of {name} is still there. It may be asking you something."
                ));
            }
            sleep(Duration::from_millis(15));
        }
    }
    Ok(())
}

/// The titles of all its windows.
pub fn titles(pid: i32) -> Vec<String> {
    let windows = get(&app_element(pid), kAXWindowsAttribute);
    let windows = windows.map(|windows| elements(&windows)).unwrap_or_default();
    let title = |window: &CFType| get(window, kAXTitleAttribute)?.downcast::<CFString>();
    windows
        .iter()
        .map(|window| title(window).map_or(String::new(), |title| title.to_string()))
        .collect()
}

/// Is there still a program with this number?
pub fn is_alive(pid: i32) -> bool {
    // SAFETY: signal 0 only asks, and does nothing to the program.
    unsafe { libc::kill(pid, 0) == 0 }
}

pub fn is_hidden(pid: i32) -> bool {
    is_true(&app_element(pid), kAXHiddenAttribute)
}

fn is_true(element: &CFType, attribute: &str) -> bool {
    get(element, attribute)
        .and_then(|value| value.downcast::<CFBoolean>())
        .is_some_and(bool::from)
}

fn set(element: &CFType, attribute: &str, value: CFTypeRef) -> bool {
    let name = CFString::new(attribute);
    // SAFETY: `element` is an accessibility element, and the caller keeps `value` alive.
    unsafe {
        AXUIElementSetAttributeValue(
            element.as_CFTypeRef() as AXUIElementRef,
            name.as_concrete_TypeRef(),
            value,
        ) == kAXErrorSuccess
    }
}

/// One thing on a page, for `veronica shape`.
pub struct Shape {
    pub role: String,
    pub words: Vec<String>,
    pub frame: Rect,
    pub address: String,
    /// What can be done with it, and what it is right now.
    pub marks: String,
}

/// Goes through the open page of this website in Safari, if there is one, and through nothing else.
pub fn shape(website: &str, tell: &mut dyn FnMut(usize, &Shape)) -> Result<(), String> {
    let all = NSRunningApplication::runningApplicationsWithBundleIdentifier(ns_string!("com.apple.Safari"));
    let safari = all.firstObject().ok_or("Safari is not open.")?;
    let element = app_element(safari.processIdentifier());
    let windows = get(&element, kAXWindowsAttribute)
        .map(|windows| elements(&windows))
        .unwrap_or_default();
    let mut found = 0;
    for window in windows {
        let Some(page) = page_in(&window, 0) else { continue };
        let address = read(&page).0.file;
        let host = address
            .split("://")
            .nth(1)
            .and_then(|rest| rest.split('/').next())
            .unwrap_or_default();
        if host == website || host.strip_suffix(website).is_some_and(|sub| sub.ends_with('.')) {
            found += 1;
            outline(&page, 0, tell);
        }
    }
    (found > 0)
        .then_some(())
        .ok_or_else(|| format!("No window of Safari shows {website}."))
}

fn page_in(element: &CFType, depth: usize) -> Option<CFType> {
    let (raw, children) = read(element);
    if raw.role == "AXWebArea" {
        return Some(element.clone());
    }
    let children = children.iter().filter(|_| depth < 12);
    children.into_iter().find_map(|child| page_in(child, depth + 1))
}

fn outline(element: &CFType, depth: usize, tell: &mut dyn FnMut(usize, &Shape)) {
    let (raw, children) = read(element);
    let flag = |name| {
        get(element, name)
            .and_then(|v| v.downcast::<CFBoolean>())
            .is_some_and(bool::from)
    };
    let mut marks = String::new();
    for (is_so, mark) in [
        (can_press(element), " press"),
        (flag(kAXFocusedAttribute), " focused"),
        (raw.disabled, " off"),
        (raw.selected, " selected"),
    ] {
        marks += if is_so { mark } else { "" };
    }
    let words = [&raw.title, &raw.description, &raw.placeholder, &raw.value];
    let shape = Shape {
        role: format!("{} {}", raw.role, raw.subrole).trim().to_owned(),
        words: words
            .into_iter()
            .filter(|text| !text.is_empty())
            .cloned()
            .collect(),
        frame: raw.frame,
        address: raw.file.clone(),
        marks,
    };
    let says_nothing = shape.words.is_empty() && shape.address.is_empty() && shape.marks.is_empty();
    if !says_nothing {
        tell(depth, &shape);
    }
    let deeper = depth + usize::from(!says_nothing);
    children.iter().for_each(|child| outline(child, deeper, tell));
}

struct Walk {
    shows_files: bool,
    deadline: Instant,
    most: usize,
    /// Also what is out of sight or cannot be used now.
    whole: bool,
    /// The tops of the columns of the table that it is in.
    columns: Option<Vec<Rect>>,
    items: Vec<Item>,
    icons: Vec<Item>,
    things: Vec<CFType>,
    browser: bool,
    /// There is a page in it, like in a browser.
    page: bool,
    /// What it visits now is in that page.
    inside: bool,
    /// Where that page is from, and whether it is still coming.
    address: String,
    loading: bool,
    /// What it visits now is in a link that leads there.
    leads: String,
    /// What it visits now is in a part that is only for getting around.
    aside: bool,
    /// The place of the outer page, and everything in it that was read.
    place: Rect,
    /// Also the rows of lists that are out of sight.
    all_rows: bool,
    /// The part of the window where that page shows, if it reads all of it.
    port: Option<Rect>,
    seen: HashSet<usize>,
    lost: bool,
}

thread_local! {
    static ATTRIBUTES: CFArray<CFString> = attributes();
}

/// Asked for in one go, because every question to another app takes time. The order matters.
fn attributes() -> CFArray<CFString> {
    let names = [
        kAXRoleAttribute,
        kAXSubroleAttribute,
        kAXTitleAttribute,
        kAXDescriptionAttribute,
        kAXPlaceholderValueAttribute,
        kAXValueAttribute,
        kAXSelectedAttribute,
        kAXEnabledAttribute,
        kAXPositionAttribute,
        kAXSizeAttribute,
        kAXChildrenAttribute,
        kAXVisibleRowsAttribute,
        kAXVisibleChildrenAttribute,
        kAXURLAttribute,
    ];
    CFArray::from_CFTypes(&names.map(CFString::new))
}

impl Walk {
    /// Reads what the page has at a few places and did not list.
    fn visit_forgotten(&mut self, app: &CFType, window: &Rect) {
        if !self.page {
            return;
        }
        let Rect { x, y, width, height } = self.place;
        let focused = get(app, kAXFocusedUIElementAttribute);
        // Beside the field you write in is the button that sends it.
        let line = focused.as_ref().map(|field| read(field).0.frame.middle().1);
        let beside = line.map(|line| (x + width * BESIDE, line));
        let probes = PROBES
            .iter()
            .map(|(right, down)| (x + width * right, y + height * down));
        let places: Vec<(f64, f64)> = beside.into_iter().chain(probes).collect();
        for i in 0..=places.len() {
            // Only now, because the last one may have found this as well.
            let found = if i == 0 {
                focused.clone()
            } else {
                at(app, places[i - 1])
            };
            let children = |of: &CFType| {
                let all = get(of, kAXChildrenAttribute);
                all.map(|all| elements(&all)).unwrap_or_default()
            };
            let was_read = |thing: &CFType| self.seen.contains(&mark_of(thing));
            let part =
                found.and_then(|from| forgotten(from, |of| get(of, kAXParentAttribute), children, was_read));
            if let Some(part) = part {
                self.inside = true;
                self.visit(&part, window);
                self.inside = false;
            }
        }
    }

    fn visit(&mut self, element: &CFType, window: &Rect) {
        if self.items.len() >= self.most || Instant::now() > self.deadline {
            return;
        }
        let (mut raw, mut children) = read(element);
        if self.all_rows && [kAXOutlineRole, kAXTableRole, kAXListRole].contains(&raw.role.as_str()) {
            children = scrolling::with_all_rows(element, children);
        }
        let greyed = self.whole && take(&mut raw.disabled);
        let is_page = raw.role == "AXWebArea";
        if is_page && !self.page {
            self.place = raw.frame;
            let around = self.whole.then(|| get(element, kAXParentAttribute)).flatten();
            self.port = around.map(|around| read(&around).0.frame);
            self.address.clone_from(&raw.file);
            self.loading = is_loading(element);
        }
        let leads = if raw.leads.is_empty() {
            self.leads.clone()
        } else {
            raw.leads.clone()
        };
        if !self.shows_files {
            raw.file.clear();
        }
        self.page |= is_page;
        if self.page {
            self.seen.insert(mark_of(element));
        }
        // Closed menus list everything inside them. Only an open one is on the screen.
        let closed = raw.role == kAXMenuBarItemRole && !raw.selected;
        let hidden = raw.frame.width > 0.0 && raw.frame.height > 0.0 && !overlap(&raw.frame, window);
        if hidden && raw.role != kAXMenuBarItemRole {
            self.lost |= is_main_part(&raw, window);
            return;
        }
        // The title of a card is often a link. That is what you want to click.
        let is_link = |name: &str| is_led_by(name, &links_in(&children, 0), &self.address);
        let found = item(&raw, window).filter(|item| item.kind != "heading" || !is_link(&item.name));
        if let Some(mut item) = found {
            item.id = self.things.len();
            item.around = self.browser && !self.inside;
            item.leads.clone_from(&leads);
            item.aside = self.aside;
            if greyed && item.kind != "text" {
                item.name += ", not available";
            }
            if let Some(columns) = self.columns.as_ref().filter(|_| item.kind == "text") {
                let on_top = columns.iter().any(|top| within(&item.frame, top));
                item.kind = if on_top { page::COLUMN } else { page::CELL }.into();
            }
            self.things.push(element.clone());
            let holds_more = [kAXMenuBarItemRole, kAXMenuItemRole].contains(&raw.role.as_str())
                || self.inside && messages::hides_name(&item.name);
            self.items.push(item);
            if !holds_more {
                return;
            }
        }
        let before = self.things.len();
        if !closed {
            let was_inside = self.inside;
            self.inside |= is_page;
            let outer = replace(&mut self.leads, leads.clone());
            let was_aside = self.aside;
            self.aside |= is_aside(&raw);
            let tops = (self.whole && raw.role == kAXTableRole).then(|| tops_of_columns(element));
            let around = tops.map(|tops| replace(&mut self.columns, tops));
            children.iter().for_each(|child| self.visit(child, window));
            if let Some(around) = around {
                self.columns = around;
            }
            self.inside = was_inside;
            self.leads = outer;
            self.aside = was_aside;
        }
        // Some buttons have no name themselves, but the words in them are listed.
        if self.things.len() == before
            && self.icons.len() < MOST_ICONS
            && let Some(mut icon) = icon(&raw, window)
        {
            icon.id = before;
            icon.leads = leads;
            icon.aside = self.aside;
            self.things.push(element.clone());
            match named_by_address(&icon, &self.address).filter(|_| !self.whole) {
                Some(link) => self.items.push(link),
                None => self.icons.push(icon),
            }
        }
    }
}

/// How many things can be in each other on a page.
const DEEPEST: usize = 60;
/// Where to look for what a page did not list, as parts of its width and height.
const BESIDE: f64 = 0.97;
const PROBES: &[(f64, f64)] = &[(0.55, 0.35), (0.55, 0.65), (0.6, 0.95)];

/// Safari sometimes forgets to list a part of a page after that has changed. The part still knows where it
/// belongs. This is the whole part that `from` is in, if it is one of those.
fn forgotten<T: PartialEq>(
    from: T,
    parent: impl Fn(&T) -> Option<T>,
    children: impl Fn(&T) -> Vec<T>,
    was_read: impl Fn(&T) -> bool,
) -> Option<T> {
    let mut now = from;
    for _ in 0..DEEPEST {
        if was_read(&now) {
            return None;
        }
        let above = parent(&now)?;
        if was_read(&above) {
            // Otherwise it was left out on purpose.
            return (!children(&above).contains(&now)).then_some(now);
        }
        now = above;
    }
    None
}

/// The same thing has the same number, however it was found.
fn mark_of(thing: &CFType) -> usize {
    // SAFETY: `thing` is a valid object as long as we have it.
    unsafe { CFHash(thing.as_CFTypeRef()) }
}

/// The thing at this place on the screen, if it is one of this app.
fn at(app: &CFType, (x, y): (f64, f64)) -> Option<CFType> {
    let mut found = ptr::null_mut();
    // SAFETY: `app` is an accessibility element, and what it finds is ours to free.
    unsafe {
        let app = app.as_CFTypeRef() as AXUIElementRef;
        let error = AXUIElementCopyElementAtPosition(app, x as f32, y as f32, &mut found);
        (error == kAXErrorSuccess && !found.is_null()).then(|| CFType::wrap_under_create_rule(found.cast()))
    }
}

/// Is this page still coming? Safari says so, and other browsers say nothing.
fn is_loading(page: &CFType) -> bool {
    let loaded = get(page, "AXLoaded").and_then(|loaded| loaded.downcast::<CFBoolean>());
    loaded.is_some_and(|loaded| !bool::from(loaded))
}

/// Pages can say which part has their menu, their top or their end.
fn is_aside(raw: &Raw) -> bool {
    [
        "AXLandmarkNavigation",
        "AXLandmarkBanner",
        "AXLandmarkContentInfo",
    ]
    .contains(&raw.subrole.as_str())
}

/// A link that is only a picture, with a name from where it leads.
fn named_by_address(icon: &Item, page: &str) -> Option<Item> {
    Some(Item {
        name: spots::name_from(&icon.leads, page)?,
        kind: "link".into(),
        ..icon.clone()
    })
}

/// Where the names of a table's columns are, if it has any.
fn tops_of_columns(table: &CFType) -> Option<Vec<Rect>> {
    let tops = elements(&get(table, "AXColumnHeaderUIElements")?);
    let places = tops.iter().map(|top| read(top).0.frame).collect::<Vec<_>>();
    (places.len() > 1).then_some(places)
}

/// Icons can be letters of a special font. Those have no meaning to anyone else.
fn without_symbols(text: &str) -> String {
    let symbol = |c: &char| matches!(c, '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..);
    text.chars().filter(|c| !symbol(c)).collect()
}

/// Is it a box or a picture of the size of an icon? In Finder, pictures are files.
fn may_be_button(raw: &Raw) -> bool {
    let fits = |size: f64| ICON.contains(&size);
    [kAXGroupRole, kAXImageRole].contains(&raw.role.as_str())
        && fits(raw.frame.width)
        && fits(raw.frame.height)
        && !raw.file.starts_with("file:")
}

/// Asks the app to do this with it, for example to press it.
fn perform(element: &CFType, action: &str) -> AXError {
    let action = CFString::new(action);
    // SAFETY: `element` is an accessibility element.
    unsafe {
        AXUIElementPerformAction(
            element.as_CFTypeRef() as AXUIElementRef,
            action.as_concrete_TypeRef(),
        )
    }
}

/// The name of something in an open list, if you can choose it.
fn choice(raw: &Raw, holds_more: bool) -> Option<String> {
    let name = raw.title.trim();
    (!name.is_empty() && !raw.disabled && !holds_more).then(|| name.to_owned())
}

/// Did a list take this choice, if it had this name before and is now set to `now`?
fn shows(list: &str, choice: &str, now: &str) -> bool {
    now.is_empty() || now == choice || !list.ends_with(now)
}

fn can_press(element: &CFType) -> bool {
    let mut names = ptr::null();
    // SAFETY: `element` is an accessibility element, and the list of names is ours to free.
    unsafe {
        let error = AXUIElementCopyActionNames(element.as_CFTypeRef() as AXUIElementRef, &mut names);
        if error != kAXErrorSuccess || names.is_null() {
            return false;
        }
        let names: CFArray<CFString> = CFArray::wrap_under_create_rule(names);
        names.iter().any(|name| *name == kAXPressAction)
    }
}

fn read(element: &CFType) -> (Raw, Vec<CFType>) {
    let mut values = ptr::null();
    // SAFETY: `element` is an accessibility element, and the array it returns is ours to free.
    let values: CFArray<CFType> = unsafe {
        let error = AXUIElementCopyMultipleAttributeValues(
            element.as_CFTypeRef() as AXUIElementRef,
            ATTRIBUTES.with(|names| names.as_concrete_TypeRef()),
            0,
            &mut values,
        );
        if error != kAXErrorSuccess || values.is_null() {
            return Default::default();
        }
        CFArray::wrap_under_create_rule(values)
    };
    // Whatever an app does not know comes back as another type, so it reads as empty.
    let value = |i: isize| values.get(i).map(|v| (*v).clone());
    let text = |i| {
        value(i)
            .and_then(|v| v.downcast::<CFString>())
            .map_or(String::new(), |s| s.to_string())
    };
    let flag = |i| value(i).and_then(|v| v.downcast::<CFBoolean>()).map(bool::from);
    let state = || {
        let number = value(5).and_then(|v| v.downcast::<CFNumber>());
        let whole = number.as_ref().and_then(CFNumber::to_i64);
        let part = number.and_then(|n| n.to_f64()).map(|n| format!("{n:.2}"));
        let whole = whole.or(flag(5).map(i64::from)).map(|n| n.to_string());
        whole.or(part).unwrap_or_default()
    };
    let (x, y) = value(8).map_or((0.0, 0.0), |v| pair(&v, kAXValueTypeCGPoint));
    let (width, height) = value(9).map_or((0.0, 0.0), |v| pair(&v, kAXValueTypeCGSize));
    let role = text(0);
    // A picture of a window is found by its exact title.
    let name = |i| {
        if role == kAXWindowRole {
            text(i)
        } else {
            without_symbols(&text(i))
        }
    };
    let mut raw = Raw {
        subrole: text(1),
        title: name(2),
        description: name(3),
        placeholder: name(4),
        value: Some(name(5)).filter(|t| !t.is_empty()).unwrap_or_else(state),
        selected: flag(6).unwrap_or(false),
        disabled: flag(7) == Some(false),
        frame: Rect { x, y, width, height },
        file: value(13)
            .and_then(|v| v.downcast::<CFURL>())
            .map_or(String::new(), |url| url.get_string().to_string()),
        leads: String::new(),
        role,
    };
    // Many web pages draw their buttons as plain boxes. macOS only knows that you can press them.
    if may_be_button(&raw) && can_press(element) {
        raw.role = kAXButtonRole.into();
        raw.subrole.clear();
    }
    // Long lists only say which rows are visible if you ask. That saves reading thousands.
    let list = |i| {
        value(i)
            .map(|v| elements(&v))
            .filter(|l: &Vec<CFType>| !l.is_empty())
    };
    let children = list(11)
        .or_else(|| list(12))
        .or_else(|| list(10))
        .unwrap_or_default();
    // Safari says the same about a list you can type in, and a button that opens a list. Only the first has
    // a place for the cursor.
    let is_text = |child: &CFType| read(child).0.role == kAXStaticTextRole;
    if raw.role == kAXComboBoxRole
        && children.first().is_some_and(is_text)
        && get(element, "AXInsertionPointLineNumber").is_none()
    {
        raw.role = kAXPopUpButtonRole.into();
    }
    // Native windows have such fields only to show something, and those cannot be pressed.
    if raw.role == kAXTextFieldRole
        && raw.subrole.is_empty()
        && raw.file.is_empty()
        && !raw.disabled
        && !can_set(element, kAXValueAttribute)
        && can_press(element)
    {
        raw.role = kAXPopUpButtonRole.into();
        raw.subrole = READ_ONLY.into();
    }
    if raw.role == "AXLink" && raw.file.starts_with("http") {
        raw.leads.clone_from(&raw.file);
    }
    if raw.role == DATE_FIELD {
        raw.subrole.clear();
        let parts: Vec<_> = parts(&children)
            .into_iter()
            .map(|(name, value, _)| (name, value))
            .collect();
        if let Some((hint, value)) = all_parts(&parts) {
            raw.subrole = IN_PARTS.into();
            raw.placeholder = hint.into();
            raw.value = value;
        }
    }
    if raw.role == kAXPopUpButtonRole {
        // On pages, what is chosen is often only written on the button.
        let both = raw.value.is_empty() && !raw.title.is_empty() && !raw.description.is_empty();
        let kind = || get(element, "AXPopupValue").and_then(|kind| kind.downcast::<CFString>());
        if both && kind().is_some_and(|kind| kind == "listbox") {
            raw.value = replace(&mut raw.title, take(&mut raw.description));
        }
        raw.title = without_value(&raw.title, &raw.value).to_owned();
    }
    (raw, children)
}

fn get(element: &CFType, attribute: &str) -> Option<CFType> {
    let mut value = ptr::null();
    let name = CFString::new(attribute);
    // SAFETY: `element` is an accessibility element, and the value it returns is ours to free.
    unsafe {
        let element = element.as_CFTypeRef() as AXUIElementRef;
        let error = AXUIElementCopyAttributeValue(element, name.as_concrete_TypeRef(), &mut value);
        (error == kAXErrorSuccess && !value.is_null()).then(|| CFType::wrap_under_create_rule(value))
    }
}

fn can_set(element: &CFType, attribute: &str) -> bool {
    let name = CFString::new(attribute);
    let mut yes = 0;
    // SAFETY: `element` is an accessibility element, and the answer is written to `yes`.
    unsafe {
        let element = element.as_CFTypeRef() as AXUIElementRef;
        AXUIElementIsAttributeSettable(element, name.as_concrete_TypeRef(), &mut yes) == kAXErrorSuccess
            && yes != 0
    }
}

fn has_attribute(element: &CFType, attribute: &str) -> bool {
    let mut names = ptr::null();
    // SAFETY: `element` is an accessibility element, and the array it returns is ours to free.
    let names: CFArray<CFString> = unsafe {
        let error = AXUIElementCopyAttributeNames(element.as_CFTypeRef() as AXUIElementRef, &mut names);
        if error != kAXErrorSuccess || names.is_null() {
            return false;
        }
        CFArray::wrap_under_create_rule(names)
    };
    names.iter().any(|name| *name == attribute)
}

fn elements(value: &CFType) -> Vec<CFType> {
    let Some(list) = value.downcast::<CFArray>() else {
        return vec![];
    };
    // SAFETY: arrays of children only hold accessibility elements. Each one is kept alive.
    list.iter()
        .map(|e| unsafe { CFType::wrap_under_get_rule(*e) })
        .collect()
}

/// Reads a point or a size. Both are two numbers.
fn pair(value: &CFType, kind: u32) -> (f64, f64) {
    let mut numbers = [0.0_f64; 2];
    // SAFETY: the type is checked first, and both kinds are exactly two 64-bit numbers.
    unsafe {
        if value.type_of() == AXValueGetTypeID() {
            AXValueGetValue(
                value.as_CFTypeRef() as AXValueRef,
                kind,
                numbers.as_mut_ptr().cast(),
            );
        }
    }
    (numbers[0], numbers[1])
}

/// What macOS says about one thing on the screen.
#[derive(Debug, Clone, Default)]
struct Raw {
    role: String,
    subrole: String,
    title: String,
    description: String,
    placeholder: String,
    /// Text, or "0" and "1" for things that are off or on.
    value: String,
    selected: bool,
    disabled: bool,
    frame: Rect,
    /// The address of the file or folder this stands for, in Finder.
    file: String,
    /// Where a link on a page leads.
    leads: String,
}

/// Does the first one lie inside the second? Two points more or less do not matter.
fn within(a: &Rect, b: &Rect) -> bool {
    a.x >= b.x - 2.0
        && a.y >= b.y - 2.0
        && a.x + a.width <= b.x + b.width + 2.0
        && a.y + a.height <= b.y + b.height + 2.0
}

/// Which things of the second list were not in the first. What only moved is not new.
fn appeared(before: &[Item], now: &[Item], headings: bool) -> Vec<usize> {
    let same = |a: &Item, b: &Item| a.kind == b.kind && a.name == b.name;
    let is_new = |i: &usize| {
        let item = &now[*i];
        let count = |items: &[Item]| items.iter().filter(|other| same(other, item)).count();
        let stood = |other: &Item| same(other, item) && within(&item.frame, &other.frame);
        !["menu", "image"].contains(&item.kind.as_str())
            && (headings || item.kind != "heading")
            && count(now) > count(before)
            && !before.iter().any(stood)
    };
    let begins = |a: &Item, b: &Item| {
        let (a, b) = (&a.frame, &b.frame);
        let off = [a.x - b.x, a.y - b.y, a.height - b.height];
        off.iter().all(|off| off.abs() <= 2.0)
    };
    // It only says something else now, like a list in which something was chosen a moment ago. If what stood
    // there is still somewhere, this came on top of it.
    let changed = |i: &usize| {
        let there = &now[*i];
        let is_gone = |old: &Item| !now.iter().any(|item| same(item, old));
        before
            .iter()
            .any(|old| old.kind == there.kind && begins(old, there) && is_gone(old))
    };
    let (other, new): (Vec<usize>, Vec<usize>) = (0..now.len()).filter(is_new).partition(changed);
    // But one entry of a list can be just where something else was before.
    let next_to_new = |i: &usize| {
        new.iter().any(|j| {
            let (a, b) = (&now[*i].frame, &now[*j].frame);
            let gap = (a.y - b.y).abs() - a.height.min(b.height);
            (a.x - b.x).abs() <= 2.0 && gap <= 1.5 * a.height
        })
    };
    let entries = other.into_iter().filter(next_to_new);
    let mut all: Vec<usize> = new.iter().copied().chain(entries).collect();
    all.sort_unstable();
    all
}

/// The same things themselves. Their names only come from each other: what else is on the screen now stands
/// under them.
fn new_in(before: &[Item], now: &[Item], headings: bool) -> Vec<Item> {
    let new = appeared(before, now, headings);
    join_labels(new.into_iter().map(|i| now[i].clone()).collect())
}

/// Is this still the thing it was when the view was made?
/// The same thing, a little to the left or the right of where it was: "10" is wider than "9", and then the
/// button after it moves.
fn nearly_there(now: &Raw, then: &Item) -> bool {
    let (from, to) = (then.frame.middle(), now.frame.middle());
    let moved = Item {
        frame: now.frame,
        ..then.clone()
    };
    (from.0 - to.0).abs() <= NEAR && (from.1 - to.1).abs() <= 2.0 && still_there(now, &moved)
}

fn still_there(now: &Raw, then: &Item) -> bool {
    if then.kind == "icon" {
        return icon(now, &EVERYWHERE).is_some_and(|now| within(&then.frame, &now.frame));
    }
    let leads = &now.leads;
    let Some(now) = item(now, &EVERYWHERE) else {
        // It may have no name but the one from its address.
        let is_same = then.kind == "link" && !leads.is_empty() && then.leads == *leads;
        return is_same && within(&then.frame, &now.frame);
    };
    // The view may use only a part of it, and may have added the words beside it to its name.
    let shows = then.kind == "popup" && ["button", "text"].contains(&now.kind.as_str());
    let same_kind = now.kind == then.kind || shows;
    if then.dial {
        // It is there as long as it is a number. "1" is narrower than "0", and "10" is wider.
        let number = now.name.rsplit(": ").next().and_then(begins_with_number);
        let is_here = within(&then.frame, &now.frame) || within(&now.frame, &then.frame);
        return is_here && number.is_some();
    }
    within(&then.frame, &now.frame) && same_kind && then.name.ends_with(&now.name)
}

/// Its own name, without what is written in it.
fn label(raw: &Raw) -> &str {
    let mut names = vec![&raw.title, &raw.description];
    if raw.subrole != IN_PARTS {
        names.push(&raw.placeholder);
    }
    names
        .into_iter()
        .map(|name| name.trim())
        .find(|name| !name.is_empty())
        .unwrap_or("")
}

/// "Delivery" for "Delivery Every week", if that is what is chosen. Many pages name their lists like this.
fn without_value<'a>(name: &'a str, value: &str) -> &'a str {
    let label = name.strip_suffix(value).filter(|_| !value.is_empty());
    let label = label.filter(|label| label.ends_with([' ', ':', ',']));
    let label = label.map(|label| label.trim_end_matches([' ', ':', ',']));
    label.filter(|label| !label.is_empty()).unwrap_or(name)
}

/// A field that you cannot type in, but it can be clicked. So it opens something, mostly a calendar.
const READ_ONLY: &str = "read only";
/// The browser's own field for a day or a time. Nothing can be typed in there from outside, but each of its
/// parts can go one up or down.
const DATE_FIELD: &str = "AXDateTimeArea";
const IN_PARTS: &str = "in parts";
const A_DAY: &str = "YYYY-MM-DD";
const A_TIME: &str = "HH:MM";
/// How far a word can be from where its column begins, in points.
const COLUMN: f64 = 14.0;

/// These stand beside what opens a list.
const ARROWS: [char; 8] = ['▾', '▼', '▿', '▽', '⌄', '⏷', '˅', '﹀'];

fn without_arrow(words: &str) -> &str {
    words.trim_end_matches(|c: char| ARROWS.contains(&c) || c.is_whitespace())
}

/// Turns it into something the model can pick, or `None` if there is nothing to pick.
#[allow(non_upper_case_globals)] // Apple's names
fn item(raw: &Raw, window: &Rect) -> Option<Item> {
    let secure = raw.subrole == kAXSecureTextFieldSubrole;
    let kind = match raw.role.as_str() {
        kAXImageRole | kAXStaticTextRole | kAXTextFieldRole if raw.file.starts_with("file:") => {
            match raw.file.strip_suffix('/') {
                Some(folder) if folder.ends_with(".app") => "app",
                Some(_) => "folder",
                None => "file",
            }
        }
        kAXButtonRole => "button",
        kAXMenuBarItemRole => "menu",
        kAXMenuItemRole => "menu item",
        kAXCheckBoxRole => "checkbox",
        kAXRadioButtonRole if raw.subrole == "AXTabButton" => "tab",
        kAXRadioButtonRole => "option",
        kAXPopUpButtonRole | kAXMenuButtonRole => "popup",
        kAXTextFieldRole | kAXTextAreaRole | kAXComboBoxRole if secure => "password field",
        kAXTextFieldRole | kAXTextAreaRole | kAXComboBoxRole => "field",
        kAXSliderRole => "field",
        DATE_FIELD if raw.subrole == IN_PARTS => "field",
        kAXStaticTextRole => "text",
        kAXImageRole => "image",
        "AXLink" => "link",
        "AXHeading" => "heading",
        _ => return None,
    };
    let label = label(raw);
    let value = raw.value.trim();
    let dial = raw.role == kAXSliderRole;
    if dial && (label.is_empty() || value.is_empty()) {
        return None; // Nobody could tell what it is for.
    }
    let words = if label.is_empty() { value } else { label };
    if ["text", "button"].contains(&kind) && !without_arrow(words).is_empty() && words.ends_with(ARROWS) {
        // "Sort by ▾" opens a list.
        let list = Raw {
            role: kAXPopUpButtonRole.into(),
            title: without_arrow(words).into(),
            value: String::new(),
            ..raw.clone()
        };
        return item(&list, window);
    }
    let name = match kind {
        "checkbox" | "option" | "tab" => {
            let state = if raw.selected || value == "1" { "on" } else { "off" };
            if label.is_empty() {
                state.to_owned()
            } else {
                format!("{label}, {state}")
            }
        }
        "password field" => if label.is_empty() { "Password" } else { label }.to_owned(),
        "field" => match (label, value) {
            ("", "") => "empty".to_owned(),
            ("", value) => value.to_owned(),
            (label, "") => format!("{label}, empty"),
            (label, value) => format!("{label}: {value}"),
        },
        "popup" if raw.subrole == READ_ONLY && value.is_empty() => format!("{label}, empty"),
        "popup" if !label.is_empty() && !value.is_empty() => format!("{label}: {value}"),
        "file" | "folder" | "app" if label.is_empty() => value.to_owned(),
        "text" | "heading" | "popup" if label.is_empty() || kind == "text" => {
            if value.is_empty() { label } else { value }.to_owned()
        }
        "button" if label.is_empty() => match raw.subrole.as_str() {
            kAXCloseButtonSubrole => OF_THE_WINDOW[0],
            kAXMinimizeButtonSubrole => OF_THE_WINDOW[1],
            kAXFullScreenButtonSubrole | kAXZoomButtonSubrole => OF_THE_WINDOW[2],
            _ => "",
        }
        .to_owned(),
        _ => label.to_owned(),
    };
    let (x, y) = raw.frame.middle();
    let visible = raw.frame.width > 0.0
        && raw.frame.height > 0.0
        && (window.x..window.x + window.width).contains(&x)
        && (window.y..window.y + window.height).contains(&y);
    let usable = visible && !raw.disabled && !name.is_empty();
    usable.then(|| Item {
        id: 0,
        name,
        kind: kind.into(),
        frame: raw.frame,
        secure,
        dial,
        hint: raw.placeholder.trim().into(),
        parts: raw.subrole == IN_PARTS,
        ..Item::default()
    })
}

/// A button that says nothing about itself, so that only its picture tells what it is.
#[allow(non_upper_case_globals)] // Apple's names
fn icon(raw: &Raw, window: &Rect) -> Option<Item> {
    if !matches!(
        raw.role.as_str(),
        kAXButtonRole | kAXPopUpButtonRole | kAXMenuButtonRole | "AXLink"
    ) {
        return None;
    }
    // Those have a meaning that macOS knows, like closing the window, or the ends of a scroll bar.
    let known = !raw.subrole.is_empty() && raw.role == kAXButtonRole;
    let fits = |size: f64| ICON.contains(&size);
    // With a name it would be one of the usual things.
    let named = Raw {
        title: "?".into(),
        ..raw.clone()
    };
    let nameless = item(raw, window).is_none();
    let usable = item(&named, window)?;
    (!known && nameless && fits(raw.frame.width) && fits(raw.frame.height)).then(|| Item {
        name: String::new(),
        kind: "icon".into(),
        ..usable
    })
}

/// Do these links, with their names and where they lead, make up this heading?
fn is_led_by(heading: &str, links: &[(String, String)], address: &str) -> bool {
    let letters = |text: &str| text.chars().filter(|c| c.is_alphanumeric()).count();
    let stays_here = |leads: &str| {
        let page = |place: &str| place.split('#').next().unwrap_or_default().to_owned();
        leads.contains('#') && (leads.starts_with('#') || page(leads) == page(address))
    };
    let leading = links.iter().filter(|(_, leads)| !stays_here(leads));
    let named: usize = leading.map(|(name, _)| letters(name)).sum();
    named > 0 && named * 2 >= letters(heading)
}

/// The links in this element, with their names and where they lead.
fn links_in(children: &[CFType], depth: usize) -> Vec<(String, String)> {
    let mut links = vec![];
    for child in children {
        let (raw, inside) = read(child);
        if raw.role == "AXLink" {
            let name = label(&raw);
            let name = if name.is_empty() {
                words_in(&inside)
            } else {
                name.to_owned()
            };
            links.push((name, raw.leads.clone()));
        } else if depth < DEEPEST_LINK {
            links.extend(links_in(&inside, depth + 1));
        }
    }
    links
}

fn words_in(children: &[CFType]) -> String {
    let words = children.iter().map(|child| read(child).0);
    let words = words.map(|raw| {
        if raw.value.is_empty() {
            raw.title
        } else {
            raw.value
        }
    });
    words.collect::<Vec<_>>().join(" ")
}

/// The part that scrolls, if it is at least a quarter of the window. That is never out of sight.
fn is_main_part(raw: &Raw, window: &Rect) -> bool {
    let size = |r: &Rect| r.width * r.height;
    raw.role == kAXScrollAreaRole && size(&raw.frame) * 4.0 >= size(window)
}

fn overlap(a: &Rect, b: &Rect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

/// The words next to a box are often listed as a thing of their own, and clicking them may do
/// nothing. So a box without a name takes the words after it, and words that only repeat the
/// name of the control beside them are left out.
fn join_labels(mut items: Vec<Item>) -> Vec<Item> {
    let nameless = |item: &Item| {
        ["checkbox", "option", "tab"].contains(&item.kind.as_str())
            && ["on", "off"].contains(&item.name.as_str())
    };
    for i in 0..items.len() {
        if !nameless(&items[i]) {
            continue;
        }
        let gap = |text: &Item| text.frame.x - (items[i].frame.x + items[i].frame.width);
        let after = items
            .iter()
            .filter(|t| t.kind == "text" && (-2.0..=20.0).contains(&gap(t)));
        let same_line = after.filter(|t| {
            let (_, middle) = items[i].frame.middle();
            (t.frame.y..t.frame.y + t.frame.height).contains(&middle)
        });
        if let Some(text) = same_line.min_by(|a, b| gap(a).total_cmp(&gap(b))) {
            items[i].name = format!("{}, {}", text.name, items[i].name);
        }
    }
    join_columns(&mut items);
    items.retain(|item| !nameless(item));
    join_arrows(&mut items);
    join_counters(&mut items);

    let labels = |control: &Item, text: &Item| {
        let words = text.name.trim_end_matches([':', ' ']);
        let rest = control.name.strip_prefix(words);
        let named = rest.is_some_and(|rest| rest.is_empty() || rest.starts_with([',', ':']));
        let near = Rect {
            x: control.frame.x - NEAR,
            y: control.frame.y - NEAR,
            width: control.frame.width + 2.0 * NEAR,
            height: control.frame.height + 2.0 * NEAR,
        };
        control.kind != "text" && named && overlap(&near, &text.frame)
    };
    // Browsers report one area for a box and its words together. Aim at the part without words.
    let words: Vec<Item> = items.iter().filter(|i| i.kind == "text").cloned().collect();
    for item in items
        .iter_mut()
        .filter(|i| ["checkbox", "option"].contains(&i.kind.as_str()))
    {
        let Some(text) = words
            .iter()
            .find(|t| labels(item, t) && overlap(&item.frame, &t.frame))
        else {
            continue;
        };
        let end = item.frame.x + item.frame.width;
        let text_end = text.frame.x + text.frame.width;
        let (before, after) = (text.frame.x - item.frame.x, end - text_end);
        // Boxes nearly always come before their words. After the words there may just be space.
        if before >= SMALLEST_BOX {
            item.frame.width = before;
        } else if after >= SMALLEST_BOX {
            item.frame.x = text_end;
            item.frame.width = after;
        }
    }

    let all = items.clone();
    items.retain(|item| item.kind != "text" || !all.iter().any(|control| labels(control, item)));
    items
}

/// Lists and boxes below each other in a table have no names. The words at the top of the column are for
/// all of them.
fn join_columns(items: &mut [Item]) {
    let is_nameless = |item: &Item| match item.kind.as_str() {
        "popup" => !item.name.contains(": ") && !item.name.ends_with(", empty"),
        "checkbox" => ["on", "off"].contains(&item.name.as_str()),
        _ => false,
    };
    let below = |a: &Item, b: &Item| a.frame.y >= b.frame.y + b.frame.height - 2.0;
    let mut names = vec![];
    for (i, first) in items.iter().enumerate().filter(|(_, item)| is_nameless(item)) {
        let in_column = |other: &&Item| (other.frame.x - first.frame.x).abs() <= COLUMN;
        let is_same = |other: &&Item| other.kind == first.kind && is_nameless(other);
        let above = items.iter().filter(in_column).filter(|other| below(first, other));
        let Some(over) = above.max_by(|a, b| a.frame.y.total_cmp(&b.frame.y)) else {
            continue;
        };
        let near = first.frame.y - (over.frame.y + over.frame.height) <= 2.0 * NEAR;
        if over.kind != "text" || !near {
            continue;
        }
        // Down the column until something else comes.
        let mut rest: Vec<(usize, &Item)> = items.iter().enumerate().skip(i).collect();
        rest.retain(|(_, item)| in_column(item) && (item.id == first.id || below(item, first)));
        rest.sort_by(|(_, a), (_, b)| a.frame.y.total_cmp(&b.frame.y));
        let column: Vec<usize> = rest
            .into_iter()
            .take_while(|(_, item)| is_same(item))
            .map(|(i, _)| i)
            .collect();
        if column.len() > 1 {
            names.push((column, over.name.trim_end_matches([':', ' ']).to_owned()));
        }
    }
    for (column, name) in names {
        for i in column {
            let mark = if items[i].kind == "popup" { ": " } else { ", " };
            items[i].name = format!("{name}{mark}{}", items[i].name);
        }
    }
}

/// So far down in a heading it looks for a link.
const DEEPEST_LINK: usize = 2;
const LESS: [&str; 9] = [
    "decrease",
    "decrement",
    "fewer",
    "less",
    "lower",
    "minus",
    "reduce",
    "remove",
    "subtract",
];
const MORE: [&str; 7] = ["add", "increase", "increment", "more", "plus", "raise", "up"];

/// What is left of "Decrease the number of guests", if it begins with one of these words or is this sign.
fn counts<'a>(button: &'a Item, words: &[&str], signs: &[&str]) -> Option<Vec<&'a str>> {
    const SMALL: [&str; 9] = [
        "1", "amount", "by", "count", "number", "of", "one", "the", "value",
    ];
    let is = |word: &str, list: &[&str]| list.contains(&word.to_lowercase().as_str());
    let name = button.name.trim();
    if !["button", "link"].contains(&button.kind.as_str()) {
        return None;
    }
    // "One more" says it with its second word.
    let mut parts = name.split_whitespace().skip_while(|word| is(word, &["1", "one"]));
    let first = parts.next().unwrap_or(name);
    let begins = is(first, words) || is(name, signs);
    begins.then(|| parts.filter(|word| !is(word, &SMALL)).collect())
}

/// The number that this begins with, like 2 of "2 guests".
fn begins_with_number(words: &str) -> Option<&str> {
    let words = words.trim();
    let end = words.find(|c: char| !c.is_ascii_digit()).unwrap_or(words.len());
    (end > 0 && !words[end..].starts_with(['.', ',', ':', '/', '%'])).then(|| &words[..end])
}

/// A number between "-" and "+" can be set. What it counts is in the name of those, or beside them.
fn join_counters(items: &mut [Item]) {
    for i in 1..items.len().saturating_sub(1) {
        let (less, this, more) = (&items[i - 1], &items[i], &items[i + 1]);
        let (_, middle) = this.frame.middle();
        let beside = |item: &Item| (item.frame.y..item.frame.y + item.frame.height).contains(&middle);
        let Some(number) = begins_with_number(&this.name).filter(|_| this.kind == "text") else {
            continue;
        };
        let what = counts(less, &LESS, &["-", "−", "–", "‒", "➖"]);
        let (Some(what), Some(_)) = (what, counts(more, &MORE, &["+", "＋", "➕"])) else {
            continue;
        };
        if !beside(less) || !beside(more) {
            continue;
        }
        let what = if what.is_empty() {
            let is_words = |item: &&Item| {
                ["text", "heading"].contains(&item.kind.as_str()) && item.name.contains(char::is_alphabetic)
            };
            let before = || items[..i - 1].iter().rev().take(6).filter(is_words);
            let line = |item: &&Item| {
                let (top, end) = (less.frame.y, less.frame.y + less.frame.height);
                item.frame.y < end && item.frame.y + item.frame.height > top
            };
            // Of "Adults" and "Ages 13 or above" the upper one is the name.
            let same_line = before()
                .filter(line)
                .min_by(|a, b| a.frame.y.total_cmp(&b.frame.y));
            let over = before().find(|item| {
                let gap = less.frame.y - (item.frame.y + item.frame.height);
                (-2.0..=NEAR).contains(&gap)
            });
            let Some(words) = same_line.or(over) else {
                continue;
            };
            words.name.trim_end_matches([':', ' ']).to_owned()
        } else {
            what.join(" ")
        };
        let name = format!("{what}: {number}");
        let this = &mut items[i];
        (this.name, this.dial) = (name, true);
        this.kind = "field".into();
    }
}

/// Words with an arrow at their right are a list that the page made of plain boxes. What is right above
/// says what it is for.
fn join_arrows(items: &mut Vec<Item>) {
    let is_arrow = |item: &Item| item.kind == "text" && without_arrow(&item.name).is_empty();
    for i in 1..items.len() {
        let (before, list) = items.split_at_mut(i);
        let list = &mut list[0];
        let words = before.last_mut().expect("it starts at 1");
        let (_, middle) = list.frame.middle();
        let gap = list.frame.x - (words.frame.x + words.frame.width);
        let beside = (words.frame.y..words.frame.y + words.frame.height).contains(&middle);
        if !is_arrow(list) || words.kind != "text" || !beside || !(-2.0..=MOST_BETWEEN).contains(&gap) {
            continue;
        }
        let place = words.frame;
        let (value, over) = (words.name.clone(), before.len().checked_sub(2));
        let label = over.map(|i| &before[i]).filter(|over| {
            let below = place.y - (over.frame.y + over.frame.height);
            over.kind == "text" && (-2.0..=NEAR).contains(&below) && (over.frame.x - place.x).abs() <= NEAR
        });
        let name = label.map_or(value.clone(), |label| {
            format!("{}: {value}", label.name.trim_end_matches([':', ' ']))
        });
        let words = before.last_mut().expect("it starts at 1");
        (words.name, words.kind) = (name, "popup".into());
    }
    items.retain(|item| !is_arrow(item));
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Rect = Rect {
        x: 100.0,
        y: 100.0,
        width: 800.0,
        height: 600.0,
    };

    #[test]
    fn a_heading_that_leads_somewhere_is_a_link() {
        let here = "https://news.example/today";
        let link = |name: &str, leads: &str| (name.to_owned(), leads.to_owned());
        let leads = |heading: &str, links: &[(String, String)]| is_led_by(heading, links, here);
        assert!(leads(
            "Three Sisters",
            &[link("Three Sisters", "https://news.example/sisters")]
        ));
        // Some apps do not say where it leads.
        assert!(leads("Three Sisters", &[link("Three Sisters", "")]));
        assert!(leads(
            "ada / garden",
            &[link("ada", "/ada"), link("garden", "/ada/garden")]
        ));
        // These only go to another place on the same page.
        assert!(!leads(
            "How to begin",
            &[link("How to begin", "https://news.example/today#begin")]
        ));
        assert!(!leads("How to begin", &[link("#", "https://news.example/other")]));
        assert!(!leads("Today", &[]));
        assert!(!leads(
            "What changed in the last ten days (edit)",
            &[link("edit", "/edit")]
        ));
    }

    fn raw(role: &str) -> Raw {
        Raw {
            role: role.into(),
            frame: Rect {
                x: 200.0,
                y: 200.0,
                width: 50.0,
                height: 20.0,
            },
            ..Raw::default()
        }
    }
    fn seen(raw: Raw) -> Option<(String, String)> {
        item(&raw, &WINDOW).map(|i| (i.name, i.kind))
    }
    fn is(name: &str, kind: &str) -> Option<(String, String)> {
        Some((name.into(), kind.into()))
    }

    #[test]
    fn only_some_parts_of_a_date_or_time_can_be_zero() {
        for name in ["day", "month", "year"] {
            assert!(!can_be_zero(name, false), "{name}");
        }
        assert!(can_be_zero("minutes", true));
        assert!(can_be_zero("hour", false), "midnight");
        assert!(!can_be_zero("hour", true), "that is 12 AM");
        assert!(can_be_zero("", true), "AM");
    }

    #[test]
    fn a_counter_stays_the_same_when_its_number_gets_narrower() {
        let number = |value: &str, x: f64, width: f64| Raw {
            role: kAXStaticTextRole.into(),
            value: value.into(),
            frame: Rect {
                x,
                y: 346.0,
                width,
                height: 24.0,
            },
            ..Raw::default()
        };
        let then = Item {
            name: "Pizza Funghi: 0".into(),
            kind: "field".into(),
            dial: true,
            frame: number("0", 826.0, 12.0).frame,
            ..Item::default()
        };
        // "1" is narrower than "0", and "10" is wider.
        assert!(still_there(&number("1", 829.0, 9.0), &then));
        assert!(still_there(&number("10", 814.0, 24.0), &then));
        assert!(
            !still_there(&number("1", 700.0, 9.0), &then),
            "that is another one"
        );
        assert!(
            !still_there(&number("Pizza", 826.0, 40.0), &then),
            "that is no number"
        );
    }

    #[test]
    fn one_less_and_one_more_are_a_counter() {
        let row = |name: &str, kind: &str, x: f64| Item {
            name: name.into(),
            kind: kind.into(),
            frame: Rect {
                x,
                y: 100.0,
                width: 30.0,
                height: 20.0,
            },
            ..Item::default()
        };
        let mut items = vec![
            row("Green salad", "text", 0.0),
            row("One less", "button", 100.0),
            row("0", "text", 140.0),
            row("One more", "button", 180.0),
        ];
        join_counters(&mut items);
        assert_eq!((items[2].name.as_str(), items[2].dial), ("Green salad: 0", true));
    }

    #[test]
    fn a_little_more_stays_on_the_slider() {
        assert_eq!(nudged(14.0, (10.0, 24.0), 10.0), 15.0);
        assert_eq!(nudged(50.0, (0.0, 100.0), -30.0), 20.0);
        assert_eq!(nudged(0.5, (0.0, 1.0), 10.0), 0.6);
        assert_eq!(nudged(95.0, (0.0, 100.0), 10.0), 100.0);
        assert_eq!(nudged(3.0, (0.0, 6.0), 10.0), 4.0, "at least one step");
    }

    #[test]
    fn typing_goes_where_a_person_expects_it() {
        // A one-line field is replaced.
        assert_eq!(where_to_type(false, 12, 0), Some((0, 12)));
        assert_eq!(where_to_type(false, 12, 3), Some((0, 12)));
        // A longer text goes on at the end, unless you selected something to replace.
        assert_eq!(where_to_type(true, 12, 0), Some((12, 0)));
        assert_eq!(where_to_type(true, 12, 3), None);
    }

    #[test]
    fn lines_and_greyed_out_things_in_a_list_are_no_choices() {
        let named = |title: &str, disabled| Raw {
            title: title.into(),
            disabled,
            ..raw(kAXMenuItemRole)
        };
        assert_eq!(
            choice(&named(" German ", false), false).as_deref(),
            Some("German")
        );
        assert_eq!(choice(&named("Recently Used", true), false), None);
        assert_eq!(choice(&named("", false), false), None, "a line");
        assert_eq!(
            choice(&named("More", false), true),
            None,
            "it only opens another list"
        );
    }

    #[test]
    fn a_list_shows_what_was_chosen_in_it() {
        let shows = |list: &str, now: &str| shows(list, "German", now);
        assert!(shows("Language: English", "German"));
        assert!(!shows("Language: English", "English"), "the choice got lost");
        // Some shorten what they show, and some show nothing.
        assert!(shows("Language: English", "DE"));
        assert!(shows("Actions", ""));
        // It was German already.
        assert!(shows("Language: German", "German"));
    }

    #[test]
    fn what_a_page_shows_after_a_click_is_what_there_is_to_choose() {
        let thing = |name: &str, y: f64| Item {
            name: name.into(),
            kind: "text".into(),
            frame: Rect {
                x: 200.0,
                y,
                width: 80.0,
                height: 20.0,
            },
            ..Item::default()
        };
        let closed = [
            thing("Round trip", 200.0),
            thing("Class", 240.0),
            thing("Economy", 260.0),
        ];
        // It covers what is below.
        let over = [
            closed[0].clone(),
            thing("Round trip", 230.0),
            thing("One way", 260.0),
            closed[1].clone(),
        ];
        assert_eq!(appeared(&closed, &over, false), [1, 2]);
        // It pushes what is below further down.
        let between = [
            closed[0].clone(),
            thing("Round trip", 230.0),
            thing("One way", 260.0),
            thing("Class", 300.0),
            thing("Economy", 320.0),
        ];
        assert_eq!(appeared(&closed, &between, false), [1, 2]);
        assert!(appeared(&closed, &closed, false).is_empty() && appeared(&closed, &[], false).is_empty());
        // What was chosen a moment ago in another list is not new either.
        let chosen = [closed[0].clone(), closed[1].clone(), thing("Business", 260.0)];
        assert!(appeared(&closed, &chosen, false).is_empty());
        assert_eq!(appeared(&chosen, &over, false), [1, 2], "and here is a list");
        // Menus and headings are nothing to choose.
        let title = Item {
            kind: "heading".into(),
            ..thing("Choose one", 230.0)
        };
        assert!(appeared(&closed, &[title], false).is_empty());
    }

    fn at(kind: &str, name: &str, (x, y): (f64, f64), (width, height): (f64, f64)) -> Item {
        Item {
            name: name.into(),
            kind: kind.into(),
            frame: Rect { x, y, width, height },
            ..Item::default()
        }
    }
    fn named(items: &[Item]) -> Vec<(&str, &str)> {
        items
            .iter()
            .map(|item| (item.kind.as_str(), item.name.as_str()))
            .collect()
    }

    #[test]
    fn a_slider_is_a_field_for_a_number() {
        let slider = |title: &str| Raw {
            title: title.into(),
            value: "350".into(),
            ..raw("AXSlider")
        };
        let named = item(&slider("Price, up to"), &EVERYWHERE).unwrap();
        assert_eq!(
            (named.kind.as_str(), named.name.as_str()),
            ("field", "Price, up to: 350")
        );
        assert!(named.dial);
        assert!(
            item(&slider(""), &EVERYWHERE).is_none(),
            "nobody could tell what it is for"
        );
    }

    #[test]
    fn a_number_between_less_and_more_is_a_counter() {
        let page = |less: &str, more: &str| {
            join_labels(vec![
                at("heading", "Who is coming?", (290.0, 291.0), (820.0, 25.0)),
                at("text", "Adults", (290.0, 334.0), (46.0, 20.0)),
                at("text", "Ages 13 or above", (290.0, 353.0), (111.0, 17.0)),
                at("button", less, (1009.0, 336.0), (33.0, 33.0)),
                at("text", "1", (1056.0, 343.0), (8.0, 19.0)),
                at("button", more, (1078.0, 336.0), (32.0, 33.0)),
            ])
        };
        for (less, more) in [
            ("decrease value", "increase value"),
            ("−", "+"),
            ("Remove one", "Add one"),
        ] {
            let items = page(less, more);
            assert_eq!(named(&items)[4], ("field", "Adults: 1"), "{less}");
            assert!(items[4].dial);
            // They stay, because you may also say "one more".
            assert_eq!(named(&items)[5], ("button", more));
        }
        assert_eq!(
            named(&page("Decrease guests", "Increase guests"))[4].1,
            "guests: 1"
        );
        assert_eq!(named(&page("Back", "Forward"))[4], ("text", "1"), "page 1");
        assert_eq!(named(&page("Zoom out", "Zoom in"))[4].0, "text");
    }

    #[test]
    fn a_counter_with_no_words_beside_it_has_them_above() {
        let items = join_labels(vec![
            at("text", "Quantity", (300.0, 100.0), (60.0, 20.0)),
            at("button", "-", (300.0, 126.0), (30.0, 30.0)),
            at("text", "2 pieces", (340.0, 131.0), (60.0, 20.0)),
            at("button", "+", (410.0, 126.0), (30.0, 30.0)),
        ]);
        assert_eq!(named(&items)[1], ("field", "Quantity: 2"));
    }

    #[test]
    fn a_list_in_a_table_has_the_name_of_its_column() {
        let mut page = vec![
            at("text", "Name", (298.0, 251.0), (45.0, 20.0)),
            at("text", "Role", (574.0, 251.0), (34.0, 20.0)),
            at("text", "Active", (812.0, 251.0), (50.0, 20.0)),
        ];
        for (i, role) in ["Admin", "Viewer", "Editor"].into_iter().enumerate() {
            let y = 291.0 + 56.0 * i as f64;
            page.push(at("text", "Someone", (298.0, y), (78.0, 20.0)));
            page.push(at("popup", role, (574.0, y), (111.0, 35.0)));
            page.push(at("checkbox", "on", (812.0, y + 5.0), (45.0, 27.0)));
        }
        let items = join_labels(page);
        let named: Vec<_> = named(&items)
            .into_iter()
            .filter(|(kind, _)| *kind != "text")
            .collect();
        assert_eq!(named[..2], [("popup", "Role: Admin"), ("checkbox", "Active, on")]);
        assert_eq!(
            named[4..],
            [("popup", "Role: Editor"), ("checkbox", "Active, on")]
        );
        // Lists below each other with words between them are no column.
        let form = join_labels(vec![
            at("text", "Color", (300.0, 100.0), (60.0, 20.0)),
            at("popup", "Red", (300.0, 124.0), (90.0, 30.0)),
            at("text", "Size", (300.0, 170.0), (60.0, 20.0)),
            at("popup", "Large", (300.0, 194.0), (90.0, 30.0)),
        ]);
        assert_eq!(form.last().unwrap().name, "Large");
    }

    #[test]
    fn what_was_chosen_before_is_no_new_choice() {
        let text = |name: &str, y: f64| at("text", name, (282.0, y), (76.0, 20.0));
        let before = [text("Round trip", 206.0), text("No bags", 260.0)];
        // Meanwhile the first list was used, and now the second one is open.
        let now = [
            text("One way", 206.0),
            text("No bags", 260.0),
            text("No bags", 290.0),
            text("1 bag", 320.0),
        ];
        assert_eq!(
            named(&new_in(&before, &now, false)),
            [("text", "No bags"), ("text", "1 bag")]
        );
        // Right over something else that is still there it is new.
        let over = [before[0].clone(), before[1].clone(), text("1 bag", 206.0)];
        assert_eq!(named(&new_in(&before, &over, false)), [("text", "1 bag")]);
    }

    #[test]
    fn a_button_may_be_a_list_of_days() {
        let then = |kind: &str, name: &str| at(kind, name, (200.0, 200.0), (50.0, 20.0));
        let now = |title: &str| Raw {
            title: title.into(),
            ..raw("AXButton")
        };
        assert!(still_there(&now("Pick a day"), &then("popup", "Pick a day")));
        assert!(!still_there(&now("Pay"), &then("popup", "Pick a day")));
        assert!(!still_there(&now("Pick a day"), &then("checkbox", "Pick a day")));
    }

    #[test]
    fn a_list_over_a_table_has_all_its_choices() {
        let row = |name: &str, y: f64| at("popup", name, (574.0, y), (111.0, 35.0));
        let option = |name: &str, y: f64| at("text", name, (580.0, y), (60.0, 20.0));
        let closed = [row("Viewer", 347.0), row("Editor", 403.0)];
        let mut open = closed.to_vec();
        // "Editor" stands on the list of the next row, but it is not its name.
        open.extend([
            option("Viewer", 390.0),
            option("Editor", 415.0),
            option("Admin", 440.0),
        ]);
        let new = new_in(&closed, &open, false);
        assert_eq!(
            named(&new),
            [("text", "Viewer"), ("text", "Editor"), ("text", "Admin")]
        );
        // What belongs together in there still does.
        open.extend([
            at("checkbox", "off", (580.0, 470.0), (20.0, 20.0)),
            at("text", "All rooms", (604.0, 470.0), (80.0, 20.0)),
        ]);
        assert_eq!(
            named(&new_in(&closed, &open, false))[3],
            ("checkbox", "All rooms, off")
        );
    }

    #[test]
    fn a_field_where_nobody_can_type_opens_something() {
        let date = |value: &str| Raw {
            title: "Check in".into(),
            placeholder: "Add date".into(),
            value: value.into(),
            subrole: READ_ONLY.into(),
            ..raw("AXPopUpButton")
        };
        assert_eq!(seen(date("")), is("Check in, empty", "popup"));
        assert_eq!(seen(date("01/15/2027")), is("Check in: 01/15/2027", "popup"));
    }

    #[test]
    fn a_field_tells_what_it_wants() {
        let date = Raw {
            title: "Date".into(),
            placeholder: "MM/DD/YYYY".into(),
            ..raw("AXTextField")
        };
        let field = item(&date, &WINDOW).unwrap();
        assert_eq!(
            (field.name.as_str(), field.hint.as_str()),
            ("Date, empty", "MM/DD/YYYY")
        );
        assert!(!field.parts);
    }

    #[test]
    fn puts_the_parts_of_a_day_together() {
        let of = |parts: &[(&str, i64)]| {
            let parts: Vec<_> = parts
                .iter()
                .map(|(name, value)| ((*name).to_owned(), *value))
                .collect();
            all_parts(&parts)
        };
        let is = |hint: &'static str, value: &str| Some((hint, value.to_owned()));
        assert_eq!(
            of(&[("month", 1), ("day", 8), ("year", 2027)]),
            is(A_DAY, "2027-01-08")
        );
        assert_eq!(of(&[("day", 0), ("month", 0), ("year", 0)]), is(A_DAY, ""));
        assert_eq!(of(&[("hour", 6), ("minutes", 5), ("", 1)]), is(A_TIME, "18:05"));
        assert_eq!(of(&[("hour", 12), ("minutes", 0), ("", 0)]), is(A_TIME, "00:00"));
        assert_eq!(of(&[("hour", 0), ("minutes", 0), ("", -1)]), is(A_TIME, ""));
        assert_eq!(
            of(&[("hour", 8), ("minutes", 0), ("", -1)]),
            is(A_TIME, ""),
            "a part is missing"
        );
        assert_eq!(of(&[("hour", 18), ("minutes", 30)]), is(A_TIME, "18:30"));
        // A month alone, or a day with a time, is something else.
        assert_eq!(of(&[("month", 1), ("year", 2027)]), None);
        assert_eq!(
            of(&[
                ("month", 1),
                ("day", 8),
                ("year", 2027),
                ("hour", 1),
                ("minutes", 0)
            ]),
            None
        );
        assert_eq!(of(&[]), None);

        let wants = |value: &str, half: bool| wanted_parts(value, half);
        // It is not a whole day before the last one, so the page only hears of it then.
        assert_eq!(
            wants("2027-01-08", false).unwrap(),
            [("day", 8), ("month", 1), ("year", 2027)]
        );
        assert_eq!(
            wants("18:05", true).unwrap(),
            [("minutes", 5), ("hour", 6), ("", 1)]
        );
        assert_eq!(
            wants("00:30", true).unwrap(),
            [("minutes", 30), ("hour", 12), ("", 0)]
        );
        assert_eq!(wants("18:05", false).unwrap(), [("minutes", 5), ("hour", 18)]);
        assert_eq!(wants("soon", false), None);
    }

    #[test]
    fn the_browsers_own_field_for_a_day_is_a_field() {
        let date = |value: &str| Raw {
            title: "Pick-up date".into(),
            placeholder: A_DAY.into(),
            value: value.into(),
            subrole: IN_PARTS.into(),
            ..raw("AXDateTimeArea")
        };
        assert_eq!(seen(date("")), is("Pick-up date, empty", "field"));
        assert_eq!(seen(date("2027-01-08")), is("Pick-up date: 2027-01-08", "field"));
        let field = item(&date(""), &WINDOW).unwrap();
        assert!(field.parts && field.hint == A_DAY);
        // The pattern is ours, so it is no name for it.
        let nameless = Raw {
            title: String::new(),
            ..date("")
        };
        assert_eq!(seen(nameless), is("empty", "field"));
        // Without its parts it is nothing that can be set.
        assert_eq!(
            seen(Raw {
                subrole: String::new(),
                ..date("")
            }),
            None
        );
    }

    #[test]
    fn an_arrow_after_words_makes_a_list() {
        let trip = [
            ("Trip", "text", 270.0, 180.0, 25.0),
            ("Round trip", "text", 282.0, 206.0, 76.0),
            ("▾", "text", 514.0, 206.0, 8.0),
            ("Search", "button", 270.0, 260.0, 100.0),
        ];
        let seen = [("Trip: Round trip", "popup"), ("Search", "button")];
        assert_eq!(joined(&trip), list(&seen));
        // Nothing says what it is for.
        let far = [("Hello", "text", 270.0, 100.0, 25.0), trip[1], trip[2]];
        assert_eq!(joined(&far), list(&[("Hello", "text"), ("Round trip", "popup")]));
        // An arrow somewhere else is only an arrow.
        let alone = [trip[0], ("▾", "text", 514.0, 300.0, 8.0)];
        assert_eq!(joined(&alone), list(&[("Trip", "text")]));
        // The arrow can be in the same words.
        let one = |role, value: &str| {
            let raw = Raw {
                value: value.into(),
                ..raw(role)
            };
            item(&raw, &WINDOW).map(|i| (i.name, i.kind))
        };
        let popup = Some(("Round trip".to_owned(), "popup".to_owned()));
        assert_eq!(one("AXStaticText", "Round trip ▾"), popup);
        let button = Raw {
            title: "Sort by ▼".into(),
            ..raw("AXButton")
        };
        let button = item(&button, &WINDOW).unwrap();
        assert_eq!((button.name.as_str(), button.kind.as_str()), ("Sort by", "popup"));
    }

    #[test]
    fn the_name_of_a_list_does_not_repeat_what_is_chosen_in_it() {
        assert_eq!(without_value("Delivery Every week", "Every week"), "Delivery");
        assert_eq!(without_value("Roast: Light", "Light"), "Roast");
        assert_eq!(without_value("Bags", "1"), "Bags");
        // Nothing else says what it is for.
        assert_eq!(without_value("Light", "Light"), "Light");
        assert_eq!(
            without_value("Highlight", "light"),
            "Highlight",
            "only whole words"
        );
        assert_eq!(without_value("Roast", ""), "Roast");
    }

    #[test]
    fn a_list_made_of_words_is_still_there_until_the_words_change() {
        let words = Raw {
            value: "Round trip".into(),
            ..raw("AXStaticText")
        };
        let popup = Item {
            name: "Trip: Round trip".into(),
            kind: "popup".into(),
            ..item(&words, &WINDOW).unwrap()
        };
        assert!(still_there(&words, &popup));
        let other = Raw {
            value: "One way".into(),
            ..words.clone()
        };
        assert!(!still_there(&other, &popup));
        let button = Item {
            kind: "button".into(),
            ..popup
        };
        assert!(!still_there(&words, &button));
    }

    #[test]
    fn a_small_button_without_a_name_is_an_icon() {
        let icon = |raw: &Raw| icon(raw, &WINDOW).map(|i| (i.name, i.kind));
        for role in ["AXButton", "AXPopUpButton", "AXMenuButton", "AXLink"] {
            assert_eq!(icon(&raw(role)), is("", "icon"), "{role}");
        }
        for role in ["AXGroup", "AXTextField", "AXMenuItem", "AXCheckBox", "AXImage"] {
            assert_eq!(icon(&raw(role)), None, "{role}");
        }
        let button = |change: fn(&mut Raw)| {
            let mut raw = raw("AXButton");
            change(&mut raw);
            icon(&raw)
        };
        assert_eq!(button(|b| b.description = "Send".into()), None, "it has a name");
        assert_eq!(button(|b| b.subrole = "AXCloseButton".into()), None);
        assert_eq!(button(|b| b.subrole = "AXIncrementArrow".into()), None);
        assert_eq!(button(|b| b.disabled = true), None);
        assert_eq!(button(|b| b.frame.x = 2000.0), None, "out of sight");
        assert_eq!(button(|b| b.frame.width = 300.0), None, "more than an icon");
        assert_eq!(button(|b| b.frame.height = 4.0), None, "too small to see");
    }

    #[test]
    fn a_small_box_may_be_a_button() {
        let shaped = |role: &str, width, file: &str| {
            let frame = Rect {
                width,
                ..raw(role).frame
            };
            may_be_button(&Raw {
                frame,
                file: file.into(),
                ..raw(role)
            })
        };
        assert!(shaped("AXGroup", 36.0, "") && shaped("AXImage", 36.0, "https://example.com/a.png"));
        assert!(!shaped("AXGroup", 300.0, ""), "it may hold other things");
        assert!(
            !shaped("AXImage", 36.0, "file:///Users/sam/a.png"),
            "a file in Finder"
        );
        assert!(!shaped("AXStaticText", 36.0, ""));
    }

    #[test]
    fn a_symbol_from_a_font_is_not_a_name() {
        assert_eq!(without_symbols("\u{f1f8}"), "");
        assert_eq!(without_symbols("\u{f1f8} Delete"), " Delete");
        assert_eq!(without_symbols("Größe › ğ ✓ 🎵"), "Größe › ğ ✓ 🎵");
    }

    #[test]
    fn an_icon_is_still_there_until_it_moves_or_gets_a_name() {
        let now = raw("AXButton");
        let mut then = icon(&now, &WINDOW).unwrap();
        then.name = "pencil: edit".into();
        assert!(still_there(&now, &then));
        let moved = Raw {
            frame: Rect {
                x: 400.0,
                ..now.frame
            },
            ..raw("AXButton")
        };
        assert!(!still_there(&moved, &then));
        let named = Raw {
            title: "Delete".into(),
            ..raw("AXButton")
        };
        assert!(!still_there(&named, &then));
    }

    #[test]
    fn finds_what_a_page_forgot_to_list() {
        // 1 is the page. 2 lists 3, but not 4, which has 5 and 6 in it. 7 is in 3, and nobody went there.
        let parent =
            |of: &u8| [None, None, Some(1), Some(2), Some(2), Some(4), Some(5), Some(3)][*of as usize];
        let children = |of: &u8| match of {
            1 => vec![2],
            2 => vec![3],
            3 => vec![7],
            4 => vec![5],
            5 => vec![6],
            _ => vec![],
        };
        let was_read = |thing: &u8| [1, 2, 3].contains(thing);
        let forgotten = |from| forgotten(from, parent, children, was_read);
        assert_eq!(
            forgotten(6),
            Some(4),
            "all of it, and not only the innermost part"
        );
        assert_eq!(forgotten(4), Some(4));
        assert_eq!(forgotten(3), None, "it was read");
        assert_eq!(forgotten(7), None, "it was left out on purpose");
        assert_eq!(
            super::forgotten(6, parent, children, |_| false),
            None,
            "it is somewhere else"
        );
    }

    #[test]
    fn the_first_look_at_an_app_is_not_the_last() {
        let (mut seen, start) = (BTreeMap::new(), Instant::now());
        let after = |ms| start + Duration::from_millis(ms);
        assert!(is_first_look(&mut seen, 1, false, start));
        assert!(is_first_look(&mut seen, 1, false, after(100)));
        assert!(!is_first_look(&mut seen, 1, false, after(200)));
        assert!(!is_first_look(&mut seen, 1, false, after(9000)), "only once");
        // A browser nearly always has a page, so it gets more time.
        assert!(is_first_look(&mut seen, 2, true, after(200)));
        assert!(is_first_look(&mut seen, 2, true, after(1000)));
        assert!(!is_first_look(&mut seen, 2, true, after(1300)));
    }

    #[test]
    fn a_link_without_a_name_gets_one_from_its_address() {
        let inbox = "https://www.instagram.com/direct/inbox/";
        let now = Raw {
            leads: inbox.into(),
            ..raw("AXLink")
        };
        let mut then = icon(&now, &WINDOW).unwrap();
        then.leads = inbox.into();
        let page = "https://www.instagram.com/";
        let link = named_by_address(&then, page).unwrap();
        assert_eq!((link.name.as_str(), link.kind.as_str()), ("inbox", "link"));
        assert_eq!(
            named_by_address(&then, "https://example.com/"),
            Some(Item {
                name: "instagram".into(),
                ..link.clone()
            })
        );
        assert!(still_there(&now, &link));
        let other = Raw {
            leads: "https://www.instagram.com/reels/".into(),
            ..now.clone()
        };
        assert!(!still_there(&other, &link), "it leads somewhere else now");
        then.leads.clear();
        assert_eq!(named_by_address(&then, page), None);
    }

    #[test]
    fn only_a_large_scroll_area_is_the_main_part() {
        let raw = |role: &str, height: f64| Raw {
            role: role.into(),
            frame: Rect {
                y: 900.0,
                height,
                ..WINDOW
            },
            ..Raw::default()
        };
        assert!(is_main_part(&raw("AXScrollArea", 500.0), &WINDOW));
        assert!(!is_main_part(&raw("AXScrollArea", 100.0), &WINDOW));
        // Long pages are full of large groups further down.
        assert!(!is_main_part(&raw("AXGroup", 500.0), &WINDOW));
    }

    #[test]
    fn buttons_are_named_by_title_or_description() {
        assert_eq!(
            seen(Raw {
                title: "Send".into(),
                ..raw("AXButton")
            }),
            is("Send", "button")
        );
        assert_eq!(
            seen(Raw {
                description: "Search".into(),
                ..raw("AXButton")
            }),
            is("Search", "button")
        );
        assert_eq!(
            seen(Raw {
                subrole: "AXCloseButton".into(),
                ..raw("AXButton")
            }),
            is("Close window", "button")
        );
    }

    #[test]
    fn files_and_folders_are_called_that() {
        let icon = |name: &str, file: &str| Raw {
            title: name.into(),
            file: file.into(),
            ..raw("AXImage")
        };
        assert_eq!(
            seen(icon("Letters", "file:///x/Letters/")),
            is("Letters", "folder")
        );
        assert_eq!(
            seen(icon("notes.txt", "file:///x/notes.txt")),
            is("notes.txt", "file")
        );
        assert_eq!(seen(icon("Chess", "file:///x/Chess.app/")), is("Chess", "app"));
        assert_eq!(seen(icon("Logo", "")), is("Logo", "image"));
    }

    #[test]
    fn knows_whether_a_thing_is_still_the_same() {
        let send = Raw {
            title: "Send".into(),
            ..raw("AXButton")
        };
        let item = item(&send, &WINDOW).unwrap();
        assert!(still_there(&send, &item));
        assert!(!still_there(
            &Raw {
                title: "Delete".into(),
                ..send.clone()
            },
            &item
        ));
        assert!(!still_there(
            &Raw {
                disabled: true,
                ..send.clone()
            },
            &item
        ));
        assert!(!still_there(&Raw::default(), &item), "it is gone");
        let mut moved = send.clone();
        moved.frame.y += 40.0;
        assert!(!still_there(&moved, &item));
    }

    #[test]
    fn a_counter_can_move_a_little_with_its_number() {
        let more = Raw {
            title: "More adults".into(),
            ..raw("AXButton")
        };
        let then = item(&more, &WINDOW).unwrap();
        let moved = |x: f64, y: f64| {
            let mut moved = more.clone();
            moved.frame.x += x;
            moved.frame.y += y;
            moved
        };
        assert!(nearly_there(&more, &then));
        assert!(nearly_there(&moved(6.0, 0.0), &then));
        assert!(!nearly_there(&moved(0.0, 34.0), &then), "that is the next row");
        assert!(!nearly_there(&moved(300.0, 0.0), &then));
        let other = Raw {
            title: "Buy".into(),
            ..moved(6.0, 0.0)
        };
        assert!(!nearly_there(&other, &then));
        // "10" is wider than "9".
        let ten = Raw {
            value: "10".into(),
            ..raw("AXStaticText")
        };
        let mut then = item(&ten, &WINDOW).unwrap();
        then.dial = true;
        let mut nine = Raw {
            value: "9".into(),
            ..ten
        };
        nine.frame.width -= 9.0;
        assert!(nearly_there(&nine, &then));
    }

    #[test]
    fn a_box_that_got_its_name_from_the_words_beside_it_is_still_the_same() {
        // On its own it is just "off", and its area includes the words.
        let gift = Raw {
            value: "0".into(),
            ..raw("AXCheckBox")
        };
        let mut item = item(&gift, &WINDOW).unwrap();
        item.name = "Gift wrap, off".into();
        item.frame.width = 16.0;
        assert!(still_there(&gift, &item));
        assert!(
            !still_there(
                &Raw {
                    value: "1".into(),
                    ..gift
                },
                &item
            ),
            "someone ticked it"
        );
    }

    #[test]
    fn on_and_off_are_part_of_the_name() {
        let bold = |value: &str| Raw {
            description: "bold".into(),
            value: value.into(),
            ..raw("AXCheckBox")
        };
        assert_eq!(seen(bold("0")), is("bold, off", "checkbox"));
        assert_eq!(seen(bold("1")), is("bold, on", "checkbox"));
        assert_eq!(
            seen(Raw {
                title: "List".into(),
                value: "1".into(),
                ..raw("AXRadioButton")
            }),
            is("List, on", "option")
        );
        assert_eq!(
            seen(Raw {
                title: "Lamp shop".into(),
                subrole: "AXTabButton".into(),
                ..raw("AXRadioButton")
            }),
            is("Lamp shop, off", "tab")
        );
    }

    #[test]
    fn fields_say_what_is_in_them() {
        let field = Raw {
            placeholder: "Search lamps".into(),
            ..raw("AXTextField")
        };
        assert_eq!(seen(field.clone()), is("Search lamps, empty", "field"));
        assert_eq!(
            seen(Raw {
                value: "desk".into(),
                ..field
            }),
            is("Search lamps: desk", "field")
        );
        assert_eq!(
            seen(Raw {
                value: "Dear Ada".into(),
                ..raw("AXTextArea")
            }),
            is("Dear Ada", "field")
        );
        assert_eq!(seen(raw("AXTextArea")), is("empty", "field"));
    }

    #[test]
    fn passwords_are_never_read() {
        let field = Raw {
            subrole: "AXSecureTextField".into(),
            title: "Password".into(),
            value: "hunter2".into(),
            ..raw("AXTextField")
        };
        let got = item(&field, &WINDOW).unwrap();
        assert_eq!(
            (got.name.as_str(), got.kind.as_str(), got.secure),
            ("Password", "password field", true)
        );
    }

    #[test]
    fn text_is_listed_by_what_it_says() {
        assert_eq!(
            seen(Raw {
                value: "Blue lamp".into(),
                ..raw("AXStaticText")
            }),
            is("Blue lamp", "text")
        );
    }

    #[test]
    fn what_cannot_be_used_is_left_out() {
        let send = Raw {
            title: "Send".into(),
            ..raw("AXButton")
        };
        let at = |x, y, width, height| Raw {
            frame: Rect { x, y, width, height },
            ..send.clone()
        };
        assert_eq!(seen(raw("AXButton")), None, "no name");
        assert_eq!(
            seen(Raw {
                title: "Box".into(),
                ..raw("AXGroup")
            }),
            None,
            "only holds other things"
        );
        assert_eq!(
            seen(Raw {
                disabled: true,
                ..send.clone()
            }),
            None,
            "greyed out"
        );
        assert_eq!(seen(at(200.0, 200.0, 0.0, 20.0)), None, "no size");
        assert_eq!(
            seen(at(200.0, 900.0, 50.0, 20.0)),
            None,
            "scrolled out of the window"
        );
        assert!(
            seen(at(120.0, 690.0, 50.0, 20.0)).is_none(),
            "its middle is not visible"
        );
    }

    /// Lays things out as (name, kind, x, y, width) and returns the names and kinds that are left.
    fn joined(things: &[(&str, &str, f64, f64, f64)]) -> Vec<(String, String)> {
        let items = things.iter().map(|&(name, kind, x, y, width)| Item {
            id: 0,
            name: name.into(),
            kind: kind.into(),
            frame: Rect {
                x,
                y,
                width,
                height: 20.0,
            },
            ..Item::default()
        });
        join_labels(items.collect())
            .into_iter()
            .map(|i| (i.name, i.kind))
            .collect()
    }
    fn list(things: &[(&str, &str)]) -> Vec<(String, String)> {
        things
            .iter()
            .map(|&(name, kind)| (name.into(), kind.into()))
            .collect()
    }

    #[test]
    fn the_words_next_to_a_box_are_not_a_second_thing_to_click() {
        let gift = [
            ("Gift wrap, off", "checkbox", 200.0, 200.0, 14.0),
            ("Gift wrap", "text", 220.0, 200.0, 60.0),
        ];
        assert_eq!(joined(&gift), list(&[("Gift wrap, off", "checkbox")]));
        let name = [
            ("Name:", "text", 200.0, 200.0, 40.0),
            ("Name: Ada", "field", 245.0, 200.0, 100.0),
        ];
        assert_eq!(joined(&name), list(&[("Name: Ada", "field")]));
    }

    #[test]
    fn a_box_without_a_name_takes_the_words_after_it() {
        let two = [
            ("off", "checkbox", 200.0, 200.0, 14.0),
            ("Gift wrap", "text", 220.0, 200.0, 60.0),
            ("on", "checkbox", 290.0, 200.0, 14.0),
            ("Express", "text", 310.0, 200.0, 60.0),
        ];
        assert_eq!(
            joined(&two),
            list(&[("Gift wrap, off", "checkbox"), ("Express, on", "checkbox")])
        );
    }

    #[test]
    fn a_box_nobody_can_name_is_left_out() {
        assert_eq!(joined(&[("off", "checkbox", 200.0, 200.0, 14.0)]), []);
        let below = [
            ("off", "checkbox", 200.0, 200.0, 14.0),
            ("Total", "text", 220.0, 260.0, 60.0),
        ];
        assert_eq!(joined(&below), list(&[("Total", "text")]));
    }

    #[test]
    fn the_same_words_somewhere_else_stay() {
        // In System Settings, "Wi-Fi" in the sidebar opens the page. The switch turns it off.
        let wifi = [
            ("Wi-Fi", "text", 120.0, 200.0, 60.0),
            ("Wi-Fi, on", "checkbox", 700.0, 200.0, 30.0),
        ];
        assert_eq!(joined(&wifi).len(), 2);
        let other = [
            ("Gift wrap, off", "checkbox", 200.0, 200.0, 14.0),
            ("Gift", "text", 220.0, 200.0, 60.0),
        ];
        assert_eq!(joined(&other).len(), 2, "only part of the name");
    }

    #[test]
    fn boxes_without_a_name_are_still_seen() {
        assert_eq!(seen(raw("AXCheckBox")), is("off", "checkbox"));
        assert_eq!(
            seen(Raw {
                value: "1".into(),
                ..raw("AXRadioButton")
            }),
            is("on", "option")
        );
    }

    #[test]
    fn clicks_land_on_the_box_and_not_on_its_words() {
        // Safari reports one area for a box and its words together. These are its real numbers.
        let at = |x, width| Rect {
            x,
            y: 510.0,
            width,
            height: 22.0,
        };
        let thing = |name: &str, kind: &str, frame| Item {
            id: 0,
            name: name.into(),
            kind: kind.into(),
            frame,
            ..Item::default()
        };
        let both = |words| {
            join_labels(vec![
                thing("Gift wrap, off", "checkbox", at(266.0, 94.0)),
                thing("Gift wrap", "text", words),
            ])
        };
        let after = both(at(284.0, 76.0));
        assert_eq!((after.len(), after[0].frame), (1, at(266.0, 18.0)));
        let wide = join_labels(vec![
            thing("Best quality, on", "option", at(153.0, 238.0)),
            thing("Best quality", "text", at(173.0, 80.0)),
        ]);
        assert_eq!(
            wide[0].frame,
            at(153.0, 20.0),
            "the empty space after the words is not the box"
        );
        let before = both(at(266.0, 76.0));
        assert_eq!((before.len(), before[0].frame), (1, at(342.0, 18.0)));
        let everywhere = both(at(266.0, 94.0));
        assert_eq!(
            (everywhere.len(), everywhere[0].frame),
            (1, at(266.0, 94.0)),
            "nothing left to aim at"
        );
    }
}
