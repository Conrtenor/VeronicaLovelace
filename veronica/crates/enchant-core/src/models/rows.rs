//! Every note in a list has its own "Pin" and "Delete", and every person in a table their own "Remove".
//! Which one you mean is in the words beside it. So this finds the row you named, and then only what is
//! in that row counts.

use super::picker::said_words;
use super::{form, matcher, words};
use crate::view::{Item, View};
use std::collections::HashMap;

/// Things that belong together, by where they are in the view.
#[derive(Debug, Clone, Default, PartialEq)]
struct Row {
    /// What tells which row it is. The first one is its title.
    words: Vec<usize>,
    /// What you can do there.
    things: Vec<usize>,
}

const THINGS: [&str; 6] = ["button", "checkbox", "field", "link", "option", "popup"];
/// The words of a row are not farther above its things than this, in points.
const FAR: f64 = 140.0;

fn is_text(item: &Item) -> bool {
    ["text", "heading"].contains(&item.kind.as_str())
}

/// What it is called. A list without a name of its own only shows what was chosen in it.
fn name(item: &Item) -> &str {
    let label = matcher::label(item);
    if item.kind == "popup" && label == item.name {
        ""
    } else {
        label
    }
}

fn rows(view: &View) -> Vec<Row> {
    let mut times: HashMap<(&str, &str), usize> = HashMap::new();
    let is_thing = |item: &Item| !item.around && THINGS.contains(&item.kind.as_str());
    for item in view.items.iter().filter(|item| is_thing(item)) {
        *times.entry((&item.kind, name(item))).or_default() += 1;
    }
    let repeats = |item: &Item| is_thing(item) && times[&(item.kind.as_str(), name(item))] > 1;
    // A title can be something to click or to tick, but then there is only one like it. Where you type or
    // choose is no title: that is a form.
    let is_form = |item: &Item| ["field", "popup"].contains(&item.kind.as_str());
    let is_title = |item: &Item| (is_text(item) || is_thing(item) && !is_form(item)) && !repeats(item);

    let mut order: Vec<usize> = (0..view.items.len()).filter(|i| !view.items[*i].around).collect();
    // A card may have its button in the corner of the picture, and its title below. Backwards that is
    // like any other row.
    let is_backwards = things_come_first(view, &order, &repeats, &is_title);
    if is_backwards {
        order.reverse();
    }
    let mut rows = vec![Row::default()];
    for i in order {
        let item = &view.items[i];
        let row = rows.last_mut().expect("there is one from the beginning");
        if repeats(item) {
            row.things.push(i);
        } else if is_title(item) && item.name.contains(char::is_alphabetic) {
            // "Unpin" in a row of "Pin" is no title, because the row has one already.
            if row.things.is_empty() && (item.kind != "button" || row.words.is_empty()) {
                row.words.push(i);
            } else if !row.things.is_empty() {
                rows.push(Row {
                    words: vec![i],
                    things: vec![],
                });
            }
        }
    }
    rows.retain(|row| !row.things.is_empty());
    // How far it is from one row to the next.
    let tops: Vec<f64> = rows.iter().map(|row| view.items[row.things[0]].frame.y).collect();
    let steps = tops.windows(2).map(|pair| (pair[1] - pair[0]).abs());
    let step = steps.filter(|step| *step > 0.0).min_by(f64::total_cmp);
    for row in &mut rows {
        let thing = view.items[row.things[0]].frame;
        // The row above would end here, or the one below would begin.
        let far = step.map_or(FAR, |step| (step - thing.height).clamp(0.0, FAR));
        row.words.retain(|&i| {
            let (_, y) = view.items[i].frame.middle();
            match is_backwards {
                true => y <= thing.y + thing.height + step.unwrap_or(FAR),
                false => y >= thing.y - far,
            }
        });
    }
    // Above the first row there may be all kinds of other words, like the names of the columns.
    rows.retain(|row| !row.words.is_empty());
    let count = |row: &Row| row.words.len();
    let most = rows.iter().skip(1).map(count).max().unwrap_or(0);
    if let Some(first) = rows.first_mut() {
        first.words.drain(..first.words.len().saturating_sub(most));
    }
    if is_backwards {
        rows.reverse();
        for row in &mut rows {
            row.words.reverse();
            row.things.reverse();
        }
    }
    if rows.len() > 1 { rows } else { vec![] }
}

/// Does what you can do with each thing come before its title? Between two of these buttons there is a title
/// and maybe a text. If the same comes after the last button, but not before the first, that is how it is.
fn things_come_first(
    view: &View,
    order: &[usize],
    is_thing: &dyn Fn(&Item) -> bool,
    is_title: &dyn Fn(&Item) -> bool,
) -> bool {
    let mut groups: Vec<Vec<&str>> = vec![vec![]];
    let (mut was_thing, mut last) = (false, None);
    let (mut above, mut blocks) = (0, 0);
    for item in order.iter().map(|&i| &view.items[i]) {
        if is_thing(item) {
            if !was_thing {
                groups.push(vec![]);
                blocks += 1;
                // It is higher than the title that was read before it, so that one is beside it.
                let is_above = |title: &Item| item.frame.y + item.frame.height < title.frame.y;
                above += usize::from(last.is_some_and(is_above));
            }
            was_thing = true;
        } else if is_title(item) && item.name.contains(char::is_alphabetic) {
            groups
                .last_mut()
                .expect("there is one from the beginning")
                .push(&item.kind);
            (was_thing, last) = (false, Some(item));
        }
    }
    let [first, between @ .., end] = &groups[..] else {
        return false;
    };
    let count = |group: &&Vec<&str>| between.iter().filter(|other| other == group).count();
    let Some(usual) = between.iter().filter(|group| !group.is_empty()).max_by_key(count) else {
        return false;
    };
    // In a table of pictures only the first of each line comes after a title above it.
    above * 2 > blocks || end.starts_with(usual) && !first.ends_with(usual)
}

/// The same as one text, or an empty one if it is in no row.
pub fn beside(view: &View, item: &Item) -> String {
    let i = view
        .items
        .iter()
        .position(|other| other.id == item.id && other.kind == item.kind);
    let words = i.and_then(|i| words_beside(view, i));
    words.map_or(String::new(), |words| words.join(" "))
}

/// The words of the row that this thing is in.
pub(super) fn words_beside(view: &View, i: usize) -> Option<Vec<&str>> {
    let row = rows(view).into_iter().find(|row| row.things.contains(&i))?;
    Some(row.words.iter().map(|&i| view.items[i].name.as_str()).collect())
}

/// Only the row you named, if there are rows and you named one of them. Its words are headings there,
/// because you said them to tell which one you mean.
pub fn named(view: &View, request: &str) -> Option<View> {
    let rows = rows(view);
    let text = |i: usize| view.items[i].name.as_str();
    let all: Vec<Vec<String>> = rows
        .iter()
        .map(|row| row.words.iter().flat_map(|&i| words(text(i))).collect())
        .collect();
    // What is in several rows does not tell which one it is.
    let telling = |i: usize, of: usize| {
        let others = || all.iter().enumerate().filter(|(other, _)| *other != of);
        let only_here = |word: &String| !others().any(|(_, words)| words.contains(word));
        words(text(i))
            .into_iter()
            .filter(only_here)
            .collect::<Vec<_>>()
            .join(" ")
    };
    let said = |i: usize, of: usize| said_words(request, &telling(i, of));
    let hits = |i: usize, of: usize| said(i, of).iter().filter(|said| **said).count();
    let only = |which: &dyn Fn(&(usize, &Row)) -> bool| {
        let mut rows = rows.iter().enumerate().filter(which);
        rows.next().filter(|_| rows.next().is_none()).map(|(_, row)| row)
    };
    let in_title = |(of, row): &(usize, &Row)| hits(row.words[0], *of) > 0;
    let row = if rows.iter().enumerate().any(|row| in_title(&row)) {
        // "The note about the garden" is not the one called "Notes from May".
        let whole = |(of, row): &(usize, &Row)| {
            let said = said(row.words[0], *of);
            said.contains(&true) && !said.contains(&false)
        };
        // "The pictures from Greece" are not the "Old family pictures", if "pictures" is all over the page.
        let rare = |(_, row): &(usize, &Row)| {
            let is_in = |i: &usize| row.words.contains(i) || row.things.contains(i);
            let elsewhere = |word: &String| {
                let mut others = (0..view.items.len()).filter(|i| !is_in(i));
                others.any(|i| words(text(i)).contains(word))
            };
            let only_here = words(text(row.words[0]))
                .into_iter()
                .filter(|word| !elsewhere(word));
            said_words(request, &only_here.collect::<Vec<_>>().join(" ")).contains(&true)
        };
        only(&in_title).or_else(|| only(&whole)).or_else(|| only(&rare))?
    } else {
        let below = |(of, row): &(usize, &Row)| row.words.iter().any(|&i| hits(i, *of) > 0);
        only(&below)?
    };
    let first = *row.words.iter().chain(&row.things).min()?;
    let last = *row
        .things
        .iter()
        .chain(row.words.iter().filter(|word| **word > row.things[0]))
        .max()?;
    let mut items: Vec<Item> = view.items[first..=last].to_vec();
    for item in items.iter_mut().filter(|item| is_text(item)) {
        item.kind = "heading".into();
    }
    Some(View {
        items,
        icons: vec![],
        ..view.clone()
    })
}

/// "Archive the one about books" is the button "Archive" in that row. That needs no model.
pub fn button_for(row: &View, request: &str) -> Option<usize> {
    let said = words(request);
    let fits = |i: &usize| {
        let item = &row.items[*i];
        let name = words(&item.name);
        ["button", "link"].contains(&item.kind.as_str())
            && name.first().is_some_and(|verb| said.first() == Some(verb))
            && name.iter().all(|word| said.contains(word))
    };
    let mut buttons = (0..row.items.len()).filter(fits);
    buttons.next().filter(|_| buttons.next().is_none())
}

/// "Select the orders of Ben and Lea" is about several rows. Says what to do in each of them.
pub fn several(view: &View, request: &str) -> Option<Vec<String>> {
    let verb = request.split_whitespace().next()?;
    let mut parts: Vec<String> = vec![];
    for part in request.replace(" and ", ", ").split(", ") {
        parts.push(match parts.is_empty() {
            true => part.trim().to_owned(),
            false => format!("{verb} {}", part.trim()),
        });
    }
    if parts.len() < 2 {
        return None;
    }
    let mut seen: Vec<usize> = vec![];
    for (i, part) in parts.iter().enumerate() {
        let row = named(view, part)?;
        let first = row.items.first()?.id;
        let has: Vec<String> = row.items.iter().flat_map(|item| words(&item.name)).collect();
        let is_there = |said: &String| !form::tells(said) || has.iter().any(|word| form::alike(said, word));
        // In "select Lea and export it" the second one is about something else.
        let is_all = i == 0 || words(part).iter().skip(1).all(is_there);
        if seen.contains(&first) || !is_all || thing_for(&row, part).is_none() {
            return None;
        }
        seen.push(first);
    }
    Some(parts)
}

/// The thing to use in this row for one of `several`. The inner one is `None` if it is so already.
pub fn thing_for(row: &View, request: &str) -> Option<Option<usize>> {
    let verb = words(request).into_iter().next()?;
    let goes_on = match verb.as_str() {
        "check" | "choose" | "mark" | "pick" | "select" | "tick" => true,
        "deselect" | "uncheck" | "unselect" | "untick" => false,
        _ => return button_for(row, request).map(Some),
    };
    let mut boxes = (0..row.items.len()).filter(|i| row.items[*i].kind == "checkbox");
    let i = boxes.next().filter(|_| boxes.next().is_none())?;
    let is_on = row.items[i].name.ends_with(", on");
    Some((is_on != goes_on).then_some(i))
}

/// Is this list one of several like "Role of Anna" and "Role of Kerem", and you did not say this one?
pub fn is_of_others(view: &View, list: &Item, request: &str) -> bool {
    let name = |item: &Item| words(matcher::label(item));
    let own = name(list);
    if own.len() < 3 {
        return false;
    }
    let is_like = |other: &&Item| {
        let other = (other.kind == list.kind && other.id != list.id).then(|| name(other));
        other.is_some_and(|other| other.len() > 2 && other[..2] == own[..2])
    };
    let says_who = |word: &String| words(request).iter().any(|said| form::alike(said, word));
    view.items.iter().filter(is_like).count() > 1 && !own[2..].iter().any(says_who)
}

/// The title that opens this row, if you want it open and nothing else there could do that.
pub fn title_to_open(view: &View, row: &View, request: &str) -> Option<Item> {
    let is_open = words(request).first().is_some_and(|verb| verb == "open");
    let menu = menu(row);
    let could =
        |(i, item): (usize, &Item)| Some(i) != menu && ["button", "link"].contains(&item.kind.as_str());
    if !is_open || row.items.iter().enumerate().any(could) {
        return None;
    }
    // All words of a row are headings there.
    let title = row.items.iter().find(|item| item.kind == "heading")?;
    let title = view.items.iter().find(|item| item.id == title.id)?;
    (title.kind == "heading").then(|| title.clone())
}

/// What opens more things to do with this row, like "More actions".
pub fn menu(row: &View) -> Option<usize> {
    const NAMES: [&str; 6] = [
        "actions",
        "menu",
        "more",
        "more actions",
        "more options",
        "options",
    ];
    let is_menu = |i: &usize| {
        let item = &row.items[*i];
        match item.kind.as_str() {
            "popup" => matcher::label(item) == item.name,
            "button" => NAMES.contains(&words(&item.name).join(" ").as_str()),
            _ => false,
        }
    };
    let mut menus = (0..row.items.len()).filter(is_menu);
    menus.next().filter(|_| menus.next().is_none())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::Rect;

    fn view(lines: &[(&str, &str)]) -> View {
        let item = |(i, &(kind, name)): (usize, &(&str, &str))| Item {
            id: i,
            kind: kind.into(),
            name: name.into(),
            ..Item::default()
        };
        View {
            items: lines.iter().enumerate().map(item).collect(),
            ..View::default()
        }
    }
    fn notes() -> View {
        let mut lines = vec![
            ("heading", "Notes"),
            ("field", "Search notes, empty"),
            ("button", "All"),
            ("button", "New note"),
        ];
        for (title, text, pin) in [
            ("Garden", "Order tulip bulbs, cut the hedge", "Pin"),
            ("Books to read", "The long winter, A house by the sea", "Pin"),
            ("Gift ideas", "Scarf for Mum, puzzle for Leo", "Pin"),
            ("Meeting with Lena", "Bring the plans for the kitchen", "Unpin"),
        ] {
            lines.extend([
                ("heading", title),
                ("text", text),
                ("button", pin),
                ("button", "Archive"),
                ("button", "Delete"),
            ]);
        }
        lines.extend([
            ("button", "Previous"),
            ("text", "Page 1 of 2"),
            ("button", "Next"),
        ]);
        view(&lines)
    }
    fn names(view: Option<View>) -> Vec<String> {
        view.map_or(vec![], |view| {
            view.items.into_iter().map(|item| item.name).collect()
        })
    }

    #[test]
    fn finds_the_row_that_you_named() {
        let row = |request: &str| names(named(&notes(), request));
        assert_eq!(
            row("Pin the note about the garden"),
            [
                "Garden",
                "Order tulip bulbs, cut the hedge",
                "Pin",
                "Archive",
                "Delete"
            ]
        );
        assert_eq!(row("archive the one about books")[0], "Books to read");
        assert_eq!(
            row("unpin the meeting with Lena")[2..],
            ["Unpin", "Archive", "Delete"]
        );
        assert_eq!(
            row("delete the one with the tulips")[0],
            "Garden",
            "words further down count, too"
        );
        assert!(row("write a new note").is_empty());
        assert!(
            row("pin the garden and the gift ideas").is_empty(),
            "these are two"
        );
        assert!(row("go to the next page").is_empty());
        let mut more = notes();
        more.items[14].name = "Notes from May".into();
        assert_eq!(names(named(&more, "pin the note about the garden"))[0], "Garden");
    }

    #[test]
    fn what_is_in_a_row_keeps_its_place() {
        let all = notes();
        let row = named(&all, "Pin the gift ideas").unwrap();
        assert!(
            row.items
                .iter()
                .all(|item| all.items[item.id].frame == item.frame)
        );
        assert_eq!(
            row.items[0].kind, "heading",
            "it is there to tell which row this is"
        );
        assert_eq!(row.items[1].kind, "heading");
    }

    #[test]
    fn the_first_row_of_a_table_has_no_words_from_above() {
        let mut lines = vec![
            ("heading", "Team members"),
            ("popup", "Role: Viewer"),
            ("button", "Send invite"),
            ("text", "Name"),
            ("text", "Role"),
            ("text", "Active"),
        ];
        for (name, mail, role, active) in [
            ("Ada Young", "ada@example.com", "Admin", "Active, on"),
            ("Ben Ortiz", "ben@example.com", "Viewer", "Active, on"),
            ("Carla Fox", "carla@example.com", "Editor", "Active, off"),
        ] {
            let more = [("popup", role), ("checkbox", active), ("button", "Remove")];
            lines.extend([("text", name), ("text", mail)]);
            lines.extend(more);
        }
        let view = view(&lines);
        assert_eq!(
            names(named(&view, "Make Ada a viewer")),
            ["Ada Young", "ada@example.com", "Admin", "Active, on", "Remove"]
        );
        assert_eq!(names(named(&view, "Make Ben an editor"))[2], "Viewer");
        assert!(names(named(&view, "Which role is active?")).is_empty());
    }

    #[test]
    fn a_title_can_be_a_link_or_a_box() {
        let shop = view(&[
            ("link", "Oak table"),
            ("text", "$90"),
            ("button", "Add to cart"),
            ("link", "Pine chair"),
            ("text", "$40"),
            ("button", "Add to cart"),
        ]);
        assert_eq!(
            names(named(&shop, "Add the chair to my cart")),
            ["Pine chair", "$40", "Add to cart"]
        );
        let tasks = view(&[
            ("checkbox", "Water the plants, off"),
            ("button", "Edit"),
            ("button", "Remove"),
            ("checkbox", "Call Sam, off"),
            ("button", "Edit"),
            ("button", "Remove"),
        ]);
        assert_eq!(names(named(&tasks, "edit the call with Sam"))[0], "Call Sam, off");
    }

    #[test]
    fn words_far_above_are_not_part_of_a_row() {
        let mut view = view(&[
            ("heading", "Lamp of the day"),
            ("button", "Buy"),
            ("text", "All lamps"),
            ("text", "Red lamp"),
            ("button", "Buy"),
        ]);
        for (item, y) in view.items.iter_mut().zip([0.0, 30.0, 300.0, 600.0, 620.0]) {
            item.frame = Rect {
                y,
                height: 20.0,
                ..Rect::default()
            };
        }
        assert_eq!(names(named(&view, "Buy the red lamp")), ["Red lamp", "Buy"]);
        assert!(names(named(&view, "show all")).is_empty());
    }

    #[test]
    fn what_is_above_a_table_is_no_part_of_it() {
        // The form above the table has a list with the same name.
        let mut lines = vec![
            ("text", "Team", 100.0),
            ("popup", "Role: Viewer", 190.0),
            ("button", "Send invite", 190.0),
            ("text", "Name", 251.0),
        ];
        let rows = [("Ada Young", 291.0), ("Ben Ortiz", 347.0), ("Carla Fox", 403.0)];
        for (name, y) in rows {
            lines.extend([
                ("text", name, y),
                ("popup", "Role: Admin", y),
                ("button", "Remove", y),
            ]);
        }
        let mut view = view(
            &lines
                .iter()
                .map(|&(kind, name, _)| (kind, name))
                .collect::<Vec<_>>(),
        );
        for (item, (_, _, y)) in view.items.iter_mut().zip(&lines) {
            item.frame = Rect {
                y: *y,
                height: 20.0,
                ..Rect::default()
            };
        }
        assert!(names(named(&view, "Send an invite to Mia")).is_empty());
        assert_eq!(
            names(named(&view, "remove Ada")),
            ["Ada Young", "Role: Admin", "Remove"]
        );
    }

    #[test]
    fn without_repeated_things_there_are_no_rows() {
        let view = view(&[
            ("text", "Garden"),
            ("button", "Save"),
            ("text", "Books"),
            ("button", "Close"),
        ]);
        assert_eq!(named(&view, "save the garden"), None);
        assert_eq!(words_beside(&view, 1), None);
    }

    #[test]
    fn the_verb_can_be_the_name_of_the_button() {
        let button = |request: &str| {
            let row = named(&notes(), request)?;
            button_for(&row, request).map(|i| row.items[i].name.clone())
        };
        assert_eq!(button("Archive the one about books").as_deref(), Some("Archive"));
        assert_eq!(button("throw away the gift ideas"), None, "that is for the model");
        let shop = view(&[
            ("heading", "The Quiet Harbor"),
            ("button", "Add to list"),
            ("button", "Add a note"),
            ("heading", "Paper Moon Hotel"),
            ("button", "Add to list"),
            ("button", "Add a note"),
        ]);
        let row = named(&shop, "Add The Quiet Harbor to my list").unwrap();
        assert_eq!(button_for(&row, "Add The Quiet Harbor to my list"), Some(1));
    }

    fn orders() -> View {
        let mut lines = vec![("heading", "Orders"), ("popup", "Status: All")];
        for (number, name, box_) in [
            ("#1042", "Maria Lopez", "Select order #1042, off"),
            ("#1041", "Tom Becker", "Select order #1041, on"),
            ("#1040", "Lea Martin", "Select order #1040, off"),
        ] {
            lines.extend([
                ("checkbox", box_),
                ("link", number),
                ("text", name),
                ("popup", "More actions"),
            ]);
        }
        view(&lines)
    }

    #[test]
    fn a_request_can_be_about_several_rows() {
        let each = |parts: &[&str]| Some(parts.iter().map(|part| (*part).to_owned()).collect::<Vec<_>>());
        assert_eq!(
            several(&orders(), "Select the orders of Maria and Lea"),
            each(&["Select the orders of Maria", "Select Lea"])
        );
        assert_eq!(
            several(&orders(), "tick Maria, Tom and Lea"),
            each(&["tick Maria", "tick Tom", "tick Lea"])
        );
        assert_eq!(
            several(&notes(), "archive the ones about the garden and the books"),
            each(&["archive the ones about the garden", "archive the books"])
        );
        for request in [
            "select the order of Maria",
            "select Maria and export it",
            "select Maria and Kim", // Nobody is called Kim.
            "open Maria and Lea",   // Only one can be open.
            "write to Maria and Lea",
        ] {
            assert_eq!(several(&orders(), request), None, "{request}");
        }
    }

    #[test]
    fn in_each_row_the_same_thing_is_used() {
        let used = |view: &View, request: &str| {
            let row = named(view, request).unwrap();
            thing_for(&row, request).map(|i| i.map(|i| row.items[i].name.clone()))
        };
        let is = |name: &str| Some(Some(name.to_owned()));
        assert_eq!(used(&orders(), "select Maria"), is("Select order #1042, off"));
        assert_eq!(used(&orders(), "select Tom"), Some(None), "it is on already");
        assert_eq!(used(&orders(), "unselect Tom"), is("Select order #1041, on"));
        assert_eq!(used(&notes(), "archive the garden"), is("Archive"));
        assert_eq!(used(&notes(), "select the garden"), None);
    }

    #[test]
    fn the_lists_of_people_you_did_not_name_stay_closed() {
        let team = view(&[
            ("popup", "Role: Viewer"),
            ("popup", "Role of Anna Schmidt: Admin"),
            ("popup", "Role of Kerem Aydin: Editor"),
            ("popup", "Role of Lucy Brown: Viewer"),
            ("popup", "Shirt size: M"),
            ("popup", "Shirt colour: Red"),
            ("popup", "Shirt fit: Wide"),
        ]);
        let others = |request: &str| -> Vec<usize> {
            let is_of = |i: &usize| is_of_others(&team, &team.items[*i], request);
            (0..team.items.len()).filter(is_of).collect()
        };
        assert_eq!(others("who has not answered yet?"), [1, 2, 3]);
        assert_eq!(others("Kerem is the boss now"), [1, 3]);
    }

    /// Pictures with a button in their corner, and what they are called below. Three beside each other.
    fn albums(columns: usize) -> View {
        let mut items = vec![
            ("heading", "Albums", 0.0, 0.0),
            ("button", "New album", 60.0, 40.0),
        ];
        let names = ["Greece", "Birthday", "Garden", "Skiing", "Family"];
        for (i, name) in names.iter().enumerate() {
            let (x, y) = (300.0 * (i % columns) as f64, 100.0 + 200.0 * (i / columns) as f64);
            items.extend([
                ("popup", "More", x + 250.0, y),
                ("heading", *name, x, y + 130.0),
                ("text", "Some photos", x, y + 155.0),
            ]);
        }
        items.push(("checkbox", "Show dates, off", 0.0, 1200.0));
        let mut albums = view(
            &items
                .iter()
                .map(|(kind, name, ..)| (*kind, *name))
                .collect::<Vec<_>>(),
        );
        for (item, (_, _, x, y)) in albums.items.iter_mut().zip(&items) {
            item.frame = Rect {
                x: *x,
                y: *y,
                width: 40.0,
                height: 20.0,
            };
        }
        albums
    }

    #[test]
    fn a_button_can_come_before_the_title() {
        for columns in [1, 3] {
            let albums = albums(columns);
            for (i, name) in ["Greece", "Birthday", "Garden", "Skiing", "Family"]
                .iter()
                .enumerate()
            {
                let row = named(&albums, &format!("rename the {name} album")).expect(name);
                let own = menu(&row).map(|i| row.items[i].id);
                assert_eq!(own, Some(2 + 3 * i), "{name}, {columns} beside each other");
                assert_eq!(words_beside(&albums, 2 + 3 * i).unwrap()[0], *name);
            }
        }
    }

    #[test]
    fn a_word_that_is_everywhere_does_not_tell_which_row() {
        let mut albums = albums(3);
        for (i, name) in [
            (3, "Summer in Greece"),
            (12, "Skiing with friends"),
            (15, "Old family pictures"),
        ] {
            albums.items[i].name = name.into();
        }
        let last = albums.items.len() - 1;
        albums.items[last].name = "Show dates on the pictures, off".into();
        for (request, menu_of) in [
            ("open the pictures from Greece", 2),
            ("share the skiing pictures", 11),
            ("share the family pictures", 14),
        ] {
            let row = named(&albums, request).expect(request);
            assert_eq!(menu(&row).map(|i| row.items[i].id), Some(menu_of), "{request}");
        }
        assert_eq!(named(&albums, "share the pictures of Greece and of skiing"), None);
    }

    #[test]
    fn a_title_opens_its_row_if_nothing_else_does() {
        let albums = albums(3);
        let opens = |view: &View, request: &str| {
            let row = named(view, request).expect(request);
            title_to_open(view, &row, request).map(|item| item.name)
        };
        assert_eq!(
            opens(&albums, "open the album from Greece"),
            Some("Greece".into())
        );
        assert_eq!(opens(&albums, "rename the album from Greece"), None);
        // Here a button may do that.
        let mut other = albums.clone();
        for item in other.items.iter_mut().filter(|item| item.name == "More") {
            (item.kind, item.name) = ("button".into(), "Look inside".into());
        }
        assert_eq!(opens(&other, "open the album from Greece"), None);
        // A plain text leads nowhere.
        let mut plain = albums.clone();
        for item in plain.items.iter_mut().filter(|item| item.kind == "heading") {
            item.kind = "text".into();
        }
        assert_eq!(opens(&plain, "open the album from Greece"), None);
    }

    #[test]
    fn a_row_can_have_a_menu() {
        let row = named(&orders(), "mark the order of Maria as shipped").unwrap();
        assert_eq!(row.items[menu(&row).unwrap()].name, "More actions");
        // Here there is nothing more to open, and a list that shows a choice is no menu.
        assert_eq!(menu(&named(&notes(), "keep the garden").unwrap()), None);
        assert_eq!(menu(&view(&[("text", "Lea"), ("popup", "Role: Guest")])), None);
    }
}
