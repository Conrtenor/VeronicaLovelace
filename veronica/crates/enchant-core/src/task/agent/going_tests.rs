//! Does "open messages" mean the ones on the screen?

use super::writing_tests::{Chats, app, run_picking, run_with};
use super::*;
use crate::safety::policy::Mode;
use std::cell::Cell;

const INBOX: &str = "https://www.instagram.com/direct/inbox/";

fn messages(app: Option<&str>, place: Option<&str>) -> Vec<Step> {
    vec![Step::Spot {
        name: "messages",
        app: app.map(str::to_owned),
        place: place.map(str::to_owned),
        said: "open messages".into(),
    }]
}
fn feed() -> Chats {
    Chats {
        window: "Instagram",
        address: "https://www.instagram.com/".into(),
        links: vec![("Home", "https://www.instagram.com/"), ("", INBOX)],
        apps: vec!["messages"],
        ..app()
    }
}
fn done(steps: &[Step], chats: Chats) -> (Outcome, Vec<Action>) {
    let run = run_with(steps, chats, Answer::No, Mode::Auto, false);
    (run.outcome, run.chats.acts)
}
fn site(address: &str) -> Action {
    Action::OpenSite(address.into())
}
fn on_the_link() -> Action {
    click((645.0, 55.0), 1)
}

#[test]
fn messages_are_the_ones_on_the_screen() {
    let (outcome, acts) = done(&messages(Some("messages"), None), feed());
    assert_eq!(acts, [on_the_link()], "{outcome:?}");
    // The website has some, but no link to them is there now.
    let no_link = || Chats {
        links: vec![],
        ..feed()
    };
    assert_eq!(
        done(&messages(Some("messages"), None), no_link()).1,
        [site(INBOX)]
    );
    // The same if it has nothing to do with a known website.
    let shop = Chats {
        address: "https://example.com/".into(),
        links: vec![("Messages", "https://example.com/m")],
        ..feed()
    };
    assert_eq!(done(&messages(Some("messages"), None), shop).1.len(), 1);
}

#[test]
fn without_any_on_the_screen_it_is_the_app() {
    let elsewhere = || Chats {
        window: "Lamps",
        address: "https://example.com/".into(),
        links: vec![],
        ..feed()
    };
    let (outcome, acts) = done(&messages(Some("messages"), None), elsewhere());
    assert_eq!(
        (outcome, acts),
        (
            Outcome::Done("open messages".into()),
            vec![Action::OpenApp("messages".into())]
        )
    );
    // Without such an app it is looked for in the usual way.
    let run = run_with(&messages(None, None), elsewhere(), Answer::No, Mode::Auto, false);
    assert_eq!(run.outcome, Outcome::NotFound("open messages".into()));
    assert!(run.picked > 0);
}

#[test]
fn a_link_that_does_nothing_is_opened_by_its_address() {
    let (_, acts) = done(
        &messages(None, None),
        Chats {
            is_dead: true,
            ..feed()
        },
    );
    assert_eq!(acts, [on_the_link(), site(INBOX)]);
    // It is there already.
    let there = Chats {
        is_dead: true,
        address: INBOX.into(),
        ..feed()
    };
    assert_eq!(done(&messages(None, None), there).1, [on_the_link()]);
}

#[test]
fn a_button_that_does_nothing_gets_a_click_of_the_mouse() {
    let page = |needs_mouse| Chats {
        needs_mouse,
        address: "https://example.com/".into(),
        links: vec![("Messages", "app://dms")],
        ..feed()
    };
    let run = |chats| run_with(&messages(None, None), chats, Answer::No, Mode::Auto, false);
    let deaf = run(page(true));
    assert_eq!(
        deaf.chats.acts,
        [click((645.0, 15.0), 1), click((645.0, 15.0), 1)]
    );
    assert_eq!(
        (deaf.chats.by_mouse, deaf.chats.address.as_str()),
        (1, "app://dms")
    );
    assert_eq!(run(page(false)).chats.by_mouse, 0);
}

#[test]
fn the_second_one_is_counted_and_not_guessed() {
    let page = |is_dead| Chats {
        is_dead,
        rows: vec![],
        address: "https://example.com/".into(),
        links: vec![
            ("Red lamp", "https://example.com/dp/1"),
            ("Blue lamp", "https://example.com/dp/2"),
            ("Old lamp", "https://example.com/dp/3"),
        ],
        ..feed()
    };
    let steps = [Step::Do("open the second one".into())];
    let run = |chats| run_with(&steps, chats, Answer::No, Mode::Auto, false);
    let there = run(page(false));
    assert_eq!((there.chats.acts, there.picked), (vec![on_the_link()], 0));
    let dead = run(page(true)).chats.acts;
    assert_eq!(dead, [on_the_link(), site("https://example.com/dp/2")]);
}

#[test]
fn nobody_else_is_taken_for_you() {
    let steps = [Step::Spot {
        name: "profile",
        app: None,
        place: None,
        said: "open my profile".into(),
    }];
    let run = |address: &str| {
        let page = Chats {
            address: address.into(),
            links: vec![("lea's profile picture", "https://www.instagram.com/lea/")],
            ..feed()
        };
        run_with(&steps, page, Answer::No, Mode::Auto, false)
    };
    let there = run("https://www.instagram.com/");
    let wanted = Outcome::NotFound("open my profile".into());
    assert_eq!((there.outcome, there.picked), (wanted, 0));
    // Elsewhere there are not so many people, and it may have another name.
    assert!(run("https://example.com/").picked > 0);
}

#[test]
fn goes_to_the_website_you_named() {
    let steps = messages(None, Some("instagram"));
    assert_eq!(done(&steps, feed()).1, [on_the_link()], "it is there already");
    let elsewhere = || Chats {
        window: "Lamps",
        address: "https://example.com/".into(),
        links: vec![],
        ..feed()
    };
    assert_eq!(done(&steps, elsewhere()).1, [site(INBOX)]);
    // An app with that name has its own.
    let slack = Chats {
        apps: vec!["slack"],
        links: vec![("DMs", "app://dms")],
        ..elsewhere()
    };
    assert_eq!(
        done(&messages(None, Some("slack")), slack).1,
        [Action::OpenApp("slack".into()), click((645.0, 15.0), 1)]
    );
}

#[test]
fn the_settings_of_the_browser_are_not_on_the_page() {
    let steps = [Step::Spot {
        name: "settings",
        app: None,
        place: Some("safari".into()),
        said: "open settings".into(),
    }];
    let chats = Chats {
        links: vec![("Settings", "https://example.com/s")],
        apps: vec!["safari"],
        browser: "Safari",
        ..feed()
    };
    let run = run_with(&steps, chats, Answer::No, Mode::Auto, false);
    assert_eq!((run.picked > 0, run.chats.acts), (true, vec![]));
}

#[test]
fn what_comes_next_happens_on_that_website() {
    let steps = [Step::Go("instagram".into()), Step::Press("escape".into())];
    let elsewhere = Chats {
        window: "Lamps",
        address: "https://example.com/".into(),
        links: vec![],
        ..feed()
    };
    let run = |chats| done(&steps, chats).1;
    let first = site("https://www.instagram.com/");
    assert_eq!(run(elsewhere)[0], first);
    assert!(!run(feed()).contains(&first), "it is there already");
}

#[test]
fn waits_until_a_page_is_there() {
    let steps = [Step::Site("instagram".into()), Step::Press("escape".into())];
    let chats = Chats {
        window: "Lamps",
        links: vec![],
        address: "https://example.com/".into(),
        arriving: std::cell::Cell::new(30),
        ..feed()
    };
    let run = run_with(&steps, chats, Answer::No, Mode::Auto, false);
    assert_eq!(run.chats.arriving.get(), 0);
}

fn close_window() -> Chats {
    Chats {
        window: "Claude",
        rows: vec![],
        more: vec![("Close window", "button", false)],
        has_search: false,
        ..app()
    }
}
fn leave(app: &str) -> Step {
    Step::Leave {
        app: app.into(),
        how: Leaving::Quit,
        said: format!("close {app}"),
    }
}

#[test]
fn quits_the_app_you_named_and_not_the_one_in_front() {
    let world = || Chats {
        open_apps: vec!["safari"],
        ..close_window()
    };
    let (outcome, acts) = done(&[leave("safari")], world());
    assert_eq!(outcome, Outcome::Done("quit safari".into()));
    let quit = Action::Leave {
        app: "safari".into(),
        how: Leaving::Quit,
    };
    assert_eq!(acts, [quit]);
    let (outcome, acts) = done(&[leave("notes")], world());
    assert_eq!(outcome, Outcome::Failed("Notes is not open.".into()));
    assert_eq!(acts, []);
}

#[test]
fn the_window_in_front_only_closes_if_you_mean_it() {
    let run = |said: &str| {
        let steps = [Step::Do(said.into())];
        run_picking(
            Pick::Click(0),
            &steps,
            close_window(),
            Answer::No,
            Mode::Auto,
            false,
        )
    };
    let other = run("close Foobar");
    assert_eq!(other.outcome, Outcome::NotFound("close Foobar".into()));
    assert_eq!(other.chats.acts, []);
    // Nor anything else that ends the app in front.
    for command in [
        "Apple › Force Quit Chats",
        "Chats › Quit Chats",
        "File › Close All",
    ] {
        let world = Chats {
            more: vec![(command, "menu item", false)],
            ..close_window()
        };
        let steps = [Step::Do("close Foobar".into())];
        let run = run_picking(Pick::Click(0), &steps, world, Answer::Once, Mode::Auto, false);
        assert_eq!(run.chats.acts, [], "{command}");
    }
    for (said, command) in [
        ("close the document", "File › Close"),
        ("close the tab", "File › Close Tab"),
        ("hide the sidebar", "View › Hide Sidebar"),
    ] {
        let world = Chats {
            more: vec![(command, "menu item", false)],
            ..close_window()
        };
        let steps = [Step::Do(said.into())];
        let run = run_picking(Pick::Click(0), &steps, world, Answer::Once, Mode::Auto, false);
        assert_eq!(run.chats.acts.len(), 1, "{said}: {:?}", run.outcome);
    }
    for said in ["close the window", "close this", "close Claude"] {
        assert_eq!(run(said).chats.acts.len(), 1, "{said}: {:?}", run(said).outcome);
    }
}

#[test]
fn closing_a_website_closes_its_tab() {
    let page = || Chats {
        browser: "Safari",
        open_apps: vec!["Safari"],
        more: vec![("Close Tab", "button", true)],
        ..feed()
    };
    let on_tab = Chats {
        rows: vec![],
        has_search: false,
        ..page()
    };
    let steps = [leave("instagram")];
    let run = run_picking(Pick::Click(2), &steps, on_tab, Answer::No, Mode::Auto, false);
    assert_eq!(run.chats.acts, [click((945.0, 15.0), 1)], "{:?}", run.outcome);
    // It can also be a tab that you do not see now. Then it goes there first.
    let behind = Chats {
        rows: vec![],
        links: vec![],
        has_search: false,
        address: "https://example.com/".into(),
        more: vec![("(1) Instagram, off", "tab", true), ("Close Tab", "button", true)],
        ..page()
    };
    let run = run_picking(Pick::Click(1), &steps, behind, Answer::No, Mode::Auto, false);
    assert_eq!(
        run.chats.acts,
        [click((945.0, 15.0), 1), click((945.0, 55.0), 1)],
        "{:?}",
        run.outcome
    );
    let (outcome, _) = done(&[leave("youtube")], page());
    assert_eq!(outcome, Outcome::Failed("Youtube is not open.".into()));
}

#[test]
fn a_page_that_moves_all_the_time_is_not_yet_another_page() {
    let lively = |is_dead| Chats {
        is_dead,
        is_lively: true,
        ..feed()
    };
    assert_eq!(
        done(&messages(None, None), lively(true)).1,
        [on_the_link(), site(INBOX)]
    );
    assert_eq!(done(&messages(None, None), lively(false)).1, [on_the_link()]);
}

#[test]
fn waits_for_the_link_while_the_page_still_loads() {
    let loading = Chats {
        arriving: Cell::new(4),
        late_links: true,
        ..feed()
    };
    assert_eq!(done(&messages(None, None), loading).1, [on_the_link()]);
}

#[test]
fn a_website_that_is_open_is_not_opened_again() {
    let page = |address: &str| Chats {
        address: address.into(),
        browser: "Safari",
        ..feed()
    };
    let steps = [Step::Site("instagram".into())];
    for address in ["https://www.instagram.com/", INBOX] {
        let (outcome, acts) = done(&steps, page(address));
        assert_eq!(outcome, Outcome::Done("leave instagram open".into()));
        assert_eq!(acts, [], "{address}");
    }
    let elsewhere = done(&steps, page("https://example.com/")).1;
    assert_eq!(elsewhere, [site("https://www.instagram.com/")]);
}
