//! What is on the screen, as rows of text with the things in them that can be used.

use super::words::{self, plain};
use crate::models::planner::stems;
use crate::models::{matcher, moments, page, sites};
use crate::view::{Item, View};
use regex::Regex;
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Thing {
    pub id: usize,
    /// "link", "button", "checkbox", "field" or "list".
    pub kind: String,
    pub name: String,
    /// What a field or a list says now.
    pub value: String,
    /// What there is to choose.
    pub options: Vec<String>,
    /// A checkbox that is ticked.
    pub on: bool,
    /// "date", "time" or "search", if a field is for that.
    pub format: String,
    /// It acts as soon as something is chosen, so it belongs to no form.
    pub alone: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Row {
    /// The way a model gets it, with a number before everything that can be used.
    pub shown: String,
    /// Without the numbers.
    pub text: String,
    /// What can be used in it.
    pub ids: Vec<usize>,
    /// The heading above it.
    pub head: String,
    /// It is only for getting around in the app.
    pub around: bool,
}

/// Shorter text without anything to use is a heading.
const LONG: usize = 40;
static NUMBERED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[\d+\] (button [^\[]*|link |checkbox |field |list )?")
        .expect("a pattern that is written here")
});
static OFFERED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[(\d+)\] (button |checkbox |field |list )?([^\[]*)")
        .expect("a pattern that is written here")
});

impl Row {
    pub fn new(shown: &str, ids: &[usize]) -> Self {
        Self {
            text: NUMBERED.replace_all(shown, "").trim().into(),
            shown: shown.into(),
            ids: ids.into(),
            ..Self::default()
        }
    }
    pub fn text(text: &str) -> Self {
        Self::new(text, &[])
    }
    pub fn around(shown: &str, ids: &[usize]) -> Self {
        Self {
            around: true,
            ..Self::new(shown, ids)
        }
    }
    /// With the heading above it.
    pub fn full(&self) -> String {
        if self.head.is_empty() {
            self.text.clone()
        } else {
            format!("{}: {}", self.head, self.text)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sight {
    pub rows: Vec<Row>,
    pub things: Vec<Thing>,
}

/// Fields that stand together, and the button after them.
#[derive(Debug, Clone, PartialEq)]
pub struct Form {
    pub fields: Vec<Thing>,
    /// The checkboxes among them.
    pub boxes: Vec<Thing>,
    pub button: Thing,
}

impl Form {
    /// Stays the same while it is filled in.
    pub fn key(&self) -> String {
        self.names() + "," + &self.button.name
    }
    pub fn names(&self) -> String {
        self.fields
            .iter()
            .map(|field| field.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// These would end it.
static IS_MAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(post|e?mails?|messages|inbox|letters|chats?)\b")
        .expect("a pattern that is written here")
});
static IS_SEARCH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(search|find|filter)\b").expect("a pattern that is written here"));
static LEAVES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(log|sign) ?(out|off)$|^(abmelden|çıkış|çıkış yap|cerrar sesión|esci|déconnexion)$")
        .expect("a pattern that is written here")
});
static BEGINS_NEW: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\+?\s*(new|add|create|compose|write|enrol|register)\b")
        .expect("a pattern that is written here")
});
/// So many links before the first heading are for getting around.
const WAYS: usize = 3;

/// What an app adds to the name of a thing that cannot be used now.
const NOT_NOW: &str = ", not available";
fn name_of(item: &Item) -> &str {
    item.name.strip_suffix(NOT_NOW).unwrap_or(&item.name)
}

/// Something in a window, the way a long task sees it. `None` if it is only text.
fn thing(id: usize, item: &Item) -> Option<Thing> {
    let kind = match item.kind.as_str() {
        "link" | "file" | "folder" | "app" | "tab" => "link",
        "button" | "option" => "button",
        "checkbox" => "checkbox",
        "field" => "field",
        "popup" => "list",
        _ => return None,
    };
    let is_filled = ["field", "list"].contains(&kind) && item.name.contains(": ");
    let format = match kind {
        "field" if matcher::is_for_search(item) => "search",
        "field" => moments::format_of(item),
        _ => "",
    };
    Some(Thing {
        id,
        kind: kind.into(),
        name: matcher::label(item).trim().into(),
        value: if is_filled {
            matcher::value(item).into()
        } else {
            String::new()
        },
        on: item.name.ends_with(", on"),
        format: format.into(),
        ..Thing::default()
    })
}

fn shown(thing: &Thing) -> String {
    let (id, name, value) = (thing.id, &thing.name, &thing.value);
    match thing.kind.as_str() {
        "link" => format!("[{id}] {name}"),
        "checkbox" => format!(
            "[{id}] checkbox {name}: {}",
            if thing.on { "ticked" } else { "not ticked" }
        ),
        "button" => format!("[{id}] button {name}"),
        kind => format!("[{id}] {kind} {name}: \"{value}\""),
    }
}

/// "Teams, on", "Members, off" and so on, above the page: the parts of the app.
fn tabs(all: &[(usize, &Item)]) -> Vec<usize> {
    let is_tab = |item: &Item| ["option", "tab"].contains(&item.kind.as_str());
    let above = all.iter().take_while(|(_, item)| item.kind != "heading");
    let tabs: Vec<&(usize, &Item)> = above
        .skip_while(|(_, item)| !is_tab(item))
        .take_while(|(_, item)| is_tab(item))
        .collect();
    let on = tabs
        .iter()
        .filter(|(_, item)| item.name.ends_with(", on"))
        .count();
    let off = tabs
        .iter()
        .filter(|(_, item)| item.name.ends_with(", off"))
        .count();
    let is_menu = on == 1 && off + 1 == tabs.len() && tabs.len() >= WAYS;
    tabs.iter().filter(|_| is_menu).map(|(i, _)| *i).collect()
}

/// A card has at most so many lines under its name.
const MOST_LINES: usize = 6;

/// Can this line be opened, or does it have a button that names it?
fn is_own_thing(row: &Row, things: &[Thing]) -> bool {
    let names: Vec<String> = row
        .text
        .split(" | ")
        .map(|cell| plain(cell.split(", ").next().unwrap_or(cell)))
        .filter(|name| name.contains(char::is_alphabetic))
        .collect();
    let mut used = things.iter().filter(|thing| row.ids.contains(&thing.id));
    used.any(|thing| {
        let button = plain(&thing.name);
        let is_for = |name: &String| button != *name && format!(" {button} ").contains(&format!(" {name} "));
        thing.kind == "link" || thing.kind == "button" && names.iter().any(is_for)
    })
}

/// Many lists are made of cards: a name, a few lines and some buttons. Each becomes one row, like in a table.
fn with_cards(rows: Vec<Row>, heads: &[usize], things: &[Thing]) -> Vec<Row> {
    let end = |n: usize| heads.get(n + 1).copied().unwrap_or(rows.len());
    let is_field = |id: &usize| {
        things
            .iter()
            .any(|thing| thing.id == *id && thing.kind == "field")
    };
    let is_card = |n: usize| {
        let lines = &rows[heads[n] + 1..end(n)];
        let is_plain = |row: &Row| !row.around && !row.ids.iter().any(is_field);
        (1..=MOST_LINES).contains(&lines.len()) && lines.iter().all(is_plain)
    };
    // "Living room" with a light and a lamp under it is a group. One is enough to know it of the page.
    let is_group = |n: usize| {
        rows[heads[n] + 1..end(n)]
            .iter()
            .any(|row| is_own_thing(row, things))
    };
    if (1..heads.len()).any(|n| is_card(n) && is_group(n)) {
        return rows;
    }
    // The first heading is the title of the page.
    let cards: Vec<usize> = (1..heads.len()).filter(|n| is_card(*n)).collect();
    let has_neighbour = |n: usize| cards.contains(&(n + 1)) || n > 0 && cards.contains(&(n - 1));
    let mut all: Vec<Row> = rows[..heads.first().copied().unwrap_or(rows.len())].to_vec();
    for n in 0..heads.len() {
        let part = &rows[heads[n]..end(n)];
        if cards.contains(&n) && has_neighbour(n) {
            let shown: Vec<&str> = part.iter().map(|row| row.shown.as_str()).collect();
            let ids: Vec<usize> = part.iter().flat_map(|row| row.ids.clone()).collect();
            all.push(Row::new(&shown.join(" | "), &ids));
        } else {
            all.extend_from_slice(part);
        }
    }
    all
}

/// The same for cards whose name is a link. Nothing says that those are headings.
fn with_link_cards(rows: Vec<Row>, things: &[Thing]) -> Vec<Row> {
    let is_name = |row: &Row| {
        let [id] = row.ids[..] else {
            return false;
        };
        let link = things.iter().find(|thing| thing.id == id && thing.kind == "link");
        !row.around && link.is_some_and(|link| link.name.trim() == row.text)
    };
    let is_text = |row: &&Row| !row.around && row.ids.is_empty();
    let lines_under = |i: usize| rows[i + 1..].iter().take_while(is_text).count();
    let names: Vec<(usize, usize)> = (0..rows.len())
        .filter(|i| is_name(&rows[*i]))
        .map(|i| (i, lines_under(i)))
        .filter(|(_, under)| *under > 0)
        .collect();
    // One card begins where the one before it ends.
    let goes_on = |n: usize| {
        names
            .get(n + 1)
            .is_some_and(|next| names[n].0 + names[n].1 + 1 == next.0)
    };
    let whole = (0..names.len()).filter(|n| goes_on(*n)).map(|n| names[n]);
    let mut cards: Vec<(usize, usize)> = whole.filter(|card| card.1 <= MOST_LINES).collect();
    // What stands under the last one may be about all of them. The others tell how many lines are its own.
    let most = cards.iter().map(|card| card.1).max().unwrap_or(0);
    let last = (1..names.len()).filter(|n| goes_on(n - 1) && !goes_on(*n));
    cards.extend(last.map(|n| (names[n].0, names[n].1.min(most))));
    let mut all: Vec<Row> = vec![];
    let mut i = 0;
    while i < rows.len() {
        let under = cards.iter().find(|card| card.0 == i).map_or(0, |card| card.1);
        let part = &rows[i..=i + under];
        if under == 0 {
            all.push(part[0].clone());
        } else {
            let shown: Vec<&str> = part.iter().map(|row| row.shown.as_str()).collect();
            all.push(Row::new(&shown.join(" | "), &part[0].ids));
        }
        i += under + 1;
    }
    all
}

impl Sight {
    /// Does this only lead to another part of the app?
    pub fn leads(view: &View, item: &Item) -> bool {
        if !["option", "tab", "button"].contains(&item.kind.as_str()) {
            return item.kind == "link";
        }
        let sight = Self::of(view);
        let place = view.items.iter().position(|other| other == item);
        place.is_some_and(|i| sight.parts().any(|part| part.id == i + 1 && part.kind == "link"))
    }

    /// All that a window has in it. The number of a thing is its place in the view, counted from 1.
    pub fn of(view: &View) -> Self {
        let leaves = |item: &Item| {
            LEAVES.is_match(&item.name)
                || !item.leads.is_empty()
                    && !view.address.is_empty()
                    && item.leads.contains("://")
                    && !sites::is_same_site(&item.leads, &view.address)
        };
        let is_left_out = |item: &Item| {
            item.around
                || item.secure
                || item.name.trim().is_empty()
                || ["menu", "menu item", "password field", "icon"].contains(&item.kind.as_str())
                || ["Close window", "Minimise window", "Full screen"].contains(&name_of(item))
                || item.kind == "text" && item.name == view.window
        };
        let all: Vec<(usize, &Item)> = view
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| !is_left_out(item))
            .collect();
        let is_way = |item: &Item| ["link", "tab", "button"].contains(&item.kind.as_str());
        // Not every website says which links are for getting around.
        let first: Vec<usize> = all
            .iter()
            .take_while(|(_, item)| item.kind == "link")
            .map(|(i, _)| *i)
            .collect();
        let ends_in_heading = all
            .get(first.len())
            .is_some_and(|(_, item)| item.kind == "heading");
        let says_so = all.iter().any(|(_, item)| item.aside && is_way(item));
        let tabs = tabs(&all);
        let before_page = all
            .iter()
            .find(|(_, item)| item.kind == "heading")
            .map_or(0, |(i, _)| *i);
        let is_around = |i: usize, item: &Item| {
            if !tabs.is_empty() && i < before_page && (tabs.contains(&i) || item.kind == "text") {
                return true;
            }
            item.aside && is_way(item)
                || !says_so && ends_in_heading && first.len() >= WAYS && first.contains(&i)
        };
        let (mut rows, mut things): (Vec<Row>, Vec<Thing>) = (vec![], vec![]);
        // The rows that are headings.
        let mut heads: Vec<usize> = vec![];
        let mut columns: Vec<&Item> = vec![];
        let mut last: Option<(crate::view::Rect, bool)> = None;
        for (i, item) in all {
            let new = item.frame;
            if item.kind == page::COLUMN {
                columns.retain(|column| (column.frame.y - new.y).abs() < new.height);
                columns.push(item);
            }
            let around = is_around(i, item);
            let beside = last.is_some_and(|(old, was_around)| {
                was_around == around && item.kind != "heading" && page::is_beside(&old, &new)
            });
            let mut thing = thing(i + 1, item).filter(|_| !leaves(item) && !item.name.ends_with(NOT_NOW));
            // Many menus are made of buttons. They only lead somewhere, unless they say something else.
            if let Some(thing) = &mut thing
                && around
                && thing.kind == "button"
                && !BEGINS_NEW.is_match(&thing.name)
                && words::may_press(&thing.name, "")
            {
                thing.kind = "link".into();
            }
            let name = item.name.split_whitespace().collect::<Vec<_>>().join(" ");
            let text = match (&thing, page::over(&columns, item, !beside)) {
                (Some(thing), _) => shown(thing),
                (None, Some(column)) if item.kind != page::COLUMN => format!("{column}: {name}"),
                (None, _) => name,
            };
            let ids: Vec<usize> = thing.iter().map(|thing| thing.id).collect();
            things.extend(thing);
            let is_way = around && rows.last().is_some_and(|row| row.around);
            if let (true, Some(row)) = (is_way, rows.last_mut()) {
                // All on one line, wherever they stand.
                let both = [&row.ids[..], &ids].concat();
                *row = Row::around(&format!("{} {text}", row.shown), &both);
                last = Some((new, around));
            } else if let (true, Some(row), Some((old, _))) = (beside, rows.last_mut(), &mut last) {
                old.width = new.x + new.width - old.x;
                let both = [&row.ids[..], &ids].concat();
                *row = Row {
                    around,
                    ..Row::new(&format!("{} | {text}", row.shown), &both)
                };
            } else {
                last = Some((new, around));
                if item.kind == "heading" && !around {
                    heads.push(rows.len());
                }
                rows.push(Row {
                    around,
                    ..Row::new(&text, &ids)
                });
            }
        }
        Self::new(with_cards(rows, &heads, &things), things)
    }

    /// Finds out which rows are headings, and what stands under them.
    pub fn new(rows: Vec<Row>, things: Vec<Thing>) -> Self {
        let mut rows = with_link_cards(rows, &things);
        let (mut head, mut has_title) = (String::new(), false);
        for row in &mut rows {
            row.head.clone_from(&head);
            if row.ids.is_empty() && !row.around && row.text.chars().count() < LONG && !row.text.is_empty() {
                if has_title {
                    head.clone_from(&row.text);
                }
                has_title = true;
            }
        }
        Self { rows, things }
    }

    pub fn is_around(&self, id: usize) -> bool {
        self.rows.iter().any(|row| row.around && row.ids.contains(&id))
    }
    /// The parts of the app.
    pub fn parts(&self) -> impl Iterator<Item = &Thing> {
        self.things.iter().filter(|thing| self.is_around(thing.id))
    }
    /// The links that are not parts of the app.
    pub fn links(&self) -> impl Iterator<Item = &Thing> {
        let links = self.things.iter().filter(|thing| thing.kind == "link");
        links.filter(|thing| !self.is_around(thing.id))
    }
    pub fn part(&self, name: &str) -> Option<&Thing> {
        self.parts()
            .find(|part| without_count(&part.name) == without_count(name))
    }
    pub fn title(&self) -> &str {
        let title = self
            .rows
            .iter()
            .find(|row| !row.around && row.ids.is_empty() && !row.text.is_empty());
        title.map_or("", |row| &row.text)
    }
    /// All that is written on the page.
    pub fn text(&self) -> String {
        let rows = self.rows.iter().filter(|row| !row.around && !row.text.is_empty());
        rows.map(|row| row.text.as_str()).collect::<Vec<_>>().join("\n")
    }
    /// Is this the name of a part with messages?
    pub fn is_mail(name: &str) -> bool {
        IS_MAIL.is_match(name)
    }
    /// The part with the messages, if there is only one.
    pub fn mail(&self) -> Option<&Thing> {
        let mut parts = self.parts().filter(|part| IS_MAIL.is_match(&part.name));
        parts.next().filter(|_| parts.next().is_none())
    }
    /// What a row of a table says, with the heading of each column.
    pub fn with_heads(&self, row: &Row) -> String {
        let cells: Vec<&str> = row.text.split(" | ").collect();
        let place = self.rows.iter().position(|other| other == row).unwrap_or(0);
        let is_head = |other: &&Row| {
            let is_text = !other.around && other.ids.is_empty();
            is_text && other.text.split(" | ").count() == cells.len()
        };
        let head = self.rows[..place].iter().rev().find(is_head);
        let Some(head) = head.filter(|_| cells.len() > 2) else {
            return row.full();
        };
        let pairs = head.text.split(" | ").zip(cells);
        let pairs: Vec<String> = pairs.map(|(head, cell)| format!("{head}: {cell}")).collect();
        pairs.join(" | ")
    }
    pub fn shown(&self) -> String {
        let rows: Vec<&str> = self.rows.iter().map(|row| row.shown.as_str()).collect();
        rows.join("\n").trim().into()
    }
    /// The same, but only what may be chosen has a number.
    pub fn offering(&self, ids: &[usize]) -> String {
        let keep = |found: &regex::Captures| {
            let is_offered = found[1].parse().is_ok_and(|id| ids.contains(&id));
            match (is_offered, found.get(2)) {
                (true, _) => found[0].to_owned(),
                (false, Some(_)) => String::new(),
                (false, None) => found[3].to_owned(),
            }
        };
        let rows = self
            .rows
            .iter()
            .map(|row| OFFERED.replace_all(&row.shown, keep).into_owned());
        rows.filter(|row| !row.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }
    /// The row this is in.
    pub fn row_of(&self, id: usize) -> Option<&Row> {
        self.rows.iter().find(|row| row.ids.contains(&id))
    }
    /// The first thing in this row of one of these kinds.
    pub fn in_row(&self, row: &Row, kinds: &[&str]) -> Option<&Thing> {
        self.things
            .iter()
            .find(|thing| row.ids.contains(&thing.id) && kinds.contains(&&*thing.kind))
    }

    /// The part of the app with the same name as something in what you say.
    pub fn section(&self, what: &str) -> Option<&Thing> {
        let said = stems(what);
        let like =
            |a: &str, b: &str| a == b || a.len().min(b.len()) > 4 && (a.starts_with(b) || b.starts_with(a));
        self.parts().find(|part| {
            let name = stems(without_count(&part.name));
            !name.is_empty() && name.iter().all(|word| said.iter().any(|other| like(word, other)))
        })
    }

    pub fn forms(&self) -> Vec<Form> {
        let (mut all, mut fields, mut boxes) = (vec![], vec![], vec![]);
        for thing in &self.things {
            let is_field =
                thing.kind == "field" && thing.format != "search" && !IS_SEARCH.is_match(&thing.name)
                    || thing.kind == "list" && !thing.alone;
            if is_field {
                fields.push(thing.clone());
                continue;
            }
            if thing.kind == "checkbox" && !fields.is_empty() {
                boxes.push(thing.clone());
                continue;
            }
            let (fields, boxes) = (std::mem::take(&mut fields), std::mem::take(&mut boxes));
            if !fields.is_empty() && thing.kind == "button" {
                all.push(Form {
                    fields,
                    boxes,
                    button: thing.clone(),
                });
            }
        }
        all
    }
}

/// "Mail (3)" is "Mail".
pub(in crate::task) fn without_count(name: &str) -> &str {
    name.split(" (").next().unwrap_or(name)
}

/// Are both the same, apart from signs and capital letters?
pub fn same(a: &str, b: &str) -> bool {
    plain(a) == plain(b)
}
