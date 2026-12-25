//! Places that many websites and apps have, like your messages or the settings. "Open messages" means the ones on the
//! screen. Only if there are none does it mean the app with that name.

use super::{fold, matcher, sites};
use crate::view::{Item, View};

struct Spot {
    /// What people and pages call it, the usual name first. Without accents.
    names: &'static [&'static str],
    /// The address of it on many websites, after the name of the website.
    paths: &'static [&'static str],
}

const fn spot(names: &'static [&'static str], paths: &'static [&'static str]) -> Spot {
    Spot { names, paths }
}

const SPOTS: &[Spot] = &[
    spot(
        &[
            "messages",
            "dms",
            "dm",
            "direct messages",
            "direct messaging",
            "inbox",
            "chats",
            "messaging",
            "mesajlar",
            "mesajlarim",
            "gelen kutusu",
            "sohbetler",
        ],
        &["direct/inbox", "messages", "messaging", "inbox"],
    ),
    spot(&["notifications", "alerts", "bildirimler"], &["notifications"]),
    spot(
        &[
            "home",
            "home page",
            "homepage",
            "main page",
            "front page",
            "feed",
            "home feed",
            "timeline",
            "ana sayfa",
            "anasayfa",
        ],
        &["", "home", "feed"],
    ),
    spot(&["profile", "profil", "profilim"], &["profile", "me"]),
    spot(&["account", "hesap", "hesabim"], &["account"]),
    spot(
        &["settings", "preferences", "ayarlar"],
        &["settings", "preferences"],
    ),
    spot(&["explore", "discover", "kesfet"], &["explore", "discover"]),
    spot(&["reels"], &["reels"]),
    spot(&["shorts"], &["shorts"]),
    spot(
        &[
            "saved",
            "saved posts",
            "bookmarks",
            "kaydedilenler",
            "yer isaretleri",
        ],
        &["saved", "bookmarks"],
    ),
    spot(
        &["cart", "basket", "shopping cart", "bag", "sepet", "sepetim"],
        &["cart", "basket", "bag", "sepet"],
    ),
    spot(
        &["orders", "order history", "siparislerim"],
        &["orders", "order-history"],
    ),
    spot(&["subscriptions", "abonelikler"], &["subscriptions"]),
    spot(&["history", "watch history", "gecmis"], &["history"]),
    spot(&["watch later"], &[]),
    spot(&["library", "kitaplik"], &["library"]),
    spot(&["friends", "arkadaslar"], &["friends"]),
    spot(&["groups", "gruplar"], &["groups"]),
    spot(&["marketplace"], &["marketplace"]),
    spot(&["jobs", "is ilanlari"], &["jobs"]),
    spot(&["network", "ag"], &["mynetwork", "network"]),
    spot(
        &["favorites", "favourites", "favoriler", "favorilerim"],
        &["favorites"],
    ),
    spot(&["following", "takip"], &["following"]),
    // The rest are common words that are apps on a Mac as well.
    spot(&["calendar", "takvim"], &["calendar"]),
    spot(&["notes", "notlar"], &["notes"]),
    spot(&["photos", "fotograflar"], &["photos"]),
    spot(&["music", "muzik"], &["music"]),
    spot(&["maps", "map", "haritalar", "harita"], &["maps", "map"]),
    spot(&["mail", "email", "emails", "e posta"], &["mail"]),
    spot(&["news", "haberler"], &["news"]),
    spot(&["reminders", "animsaticilar"], &["reminders"]),
    spot(&["books", "kitaplar"], &["books"]),
    spot(&["contacts", "kisiler"], &["contacts"]),
    spot(&["games", "oyunlar"], &["games"]),
    spot(&["weather", "hava durumu"], &["weather"]),
    spot(&["podcasts"], &["podcasts"]),
    spot(&["shortcuts"], &["shortcuts"]),
    spot(&["stocks"], &["stocks"]),
    spot(&["tv"], &["tv"]),
];

/// The usual name of the place that you call this.
pub fn named(said: &str) -> Option<&'static str> {
    let said = fold(said).join(" ");
    let spot = SPOTS.iter().find(|spot| spot.names.contains(&said.as_str()))?;
    Some(spot.names[0])
}

/// What leads there on this screen.
pub fn on<'a>(view: &'a View, spot: &str) -> Option<&'a Item> {
    const CLICKABLE: &[&str] = &["button", "icon", "link", "popup", "tab"];
    let spot = SPOTS.iter().find(|one| one.names[0] == spot)?;
    // How well it fits, where 0 is the best.
    let fits = |item: &'a Item| {
        let is_link = !item.leads.is_empty();
        if item.around || !is_link && !CLICKABLE.contains(&item.kind.as_str()) {
            return None;
        }
        let name = fold(matcher::label(item)).join(" ");
        if spot.names.contains(&name.as_str()) {
            return Some((0, item));
        }
        if is_link && leads_to(&item.leads, view, spot) {
            return Some((1, item));
        }
        let rest = |of: &&str| name.strip_prefix(*of).filter(|rest| rest.starts_with(' '));
        let rest = spot.names.iter().find_map(rest)?;
        rest.split_whitespace()
            .all(tells_what_is_new)
            .then_some((2, item))
    };
    let all = view.items.iter().chain(&view.icons).filter_map(fits);
    let best = all.min_by_key(|(well, _)| *well).map(|(_, item)| item);
    best.or_else(|| (spot.names[0] == PROFILE).then(|| own_profile(view)).flatten())
}

const PROFILE: &str = "profile";

/// Often only a small picture of you, in one line with the links to the other places. Those of other people
/// are somewhere else.
fn own_profile(view: &View) -> Option<&Item> {
    const NEAR: f64 = 12.0;
    let others = SPOTS.iter().filter(|other| other.names[0] != PROFILE);
    let others: Vec<&Item> = others.filter_map(|other| on(view, other.names[0])).collect();
    let is_in_line = |item: &Item| {
        let near = |a: f64, b: f64| (a - b).abs() < NEAR;
        let (x, y) = item.frame.middle();
        let below = |other: &&&Item| near(other.frame.x, item.frame.x) || near(other.frame.middle().0, x);
        let beside = |other: &&&Item| near(other.frame.middle().1, y);
        others.iter().filter(below).count() > 1 || others.iter().filter(beside).count() > 1
    };
    let is_person = |item: &&Item| {
        let words = fold(matcher::label(item));
        let says = |word: &String| ["avatar", "profil", "profile"].contains(&word.as_str());
        !item.leads.is_empty() && !item.around && words.iter().any(says) && is_in_line(item)
    };
    let mut all = view.items.iter().filter(is_person);
    all.next().filter(|_| all.next().is_none())
}

fn leads_to(address: &str, view: &View, spot: &Spot) -> bool {
    let path = |address: &str| {
        let path = sites::parts(address).map_or("", |(_, path)| path);
        path.split(['?', '#'])
            .next()
            .unwrap_or_default()
            .trim_matches('/')
            .to_owned()
    };
    let is_known = || sites::spot_here(&view.address, spot.names[0]).is_some_and(|known| known == address);
    sites::is_same_site(address, &view.address)
        && (spot.paths.contains(&path(address).as_str()) || is_known())
}

/// "Messages, 3 unread" is still the link to the messages.
fn tells_what_is_new(word: &str) -> bool {
    const NEW: &[&str] = &[
        "bildirim",
        "link",
        "message",
        "messages",
        "new",
        "notification",
        "notifications",
        "okunmamis",
        "unread",
        "yeni",
    ];
    NEW.contains(&word) || word.chars().all(char::is_numeric)
}

/// What to call a link without a name on this page: "explore" if it leads to ".../explore/".
pub fn name_from(address: &str, page: &str) -> Option<String> {
    let (_, path) = sites::parts(address)?;
    if !sites::is_same_site(address, page) {
        return sites::at(address).map(str::to_owned);
    }
    let whole = |address: &str| address.split('#').next().unwrap_or_default().to_owned();
    if address.contains('#') && whole(address) == whole(page) {
        return None;
    }
    let path = path.split(['?', '#']).next()?.trim_matches('/');
    if path.is_empty() {
        return Some("home".into());
    }
    let last = path.rsplit('/').next()?.trim_start_matches('@');
    let last = [".html", ".htm", ".php"]
        .iter()
        .find_map(|end| last.strip_suffix(end))
        .unwrap_or(last);
    // Numbers and mixed letters stand for something that has no name.
    let is_plain = last.chars().all(|c| c.is_ascii_lowercase() || "-_.".contains(c));
    let name = last.replace(['-', '_', '.'], " ").trim().to_owned();
    (is_plain && name.len() > 2).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people_call_the_same_place_by_many_names() {
        for (said, wanted) in [
            ("messages", Some("messages")),
            ("DMs", Some("messages")),
            ("inbox", Some("messages")),
            ("Ana Sayfa", Some("home")),
            ("keşfet", Some("explore")),
            ("photos", Some("photos")),
            ("message", None),
            ("spotify", None),
            ("", None),
        ] {
            assert_eq!(named(said), wanted, "{said}");
        }
    }

    #[test]
    fn my_profile_is_the_one_beside_the_other_places() {
        use crate::view::Rect;
        let at = |name: &str, path: &str, x: f64, y: f64| Item {
            frame: Rect {
                x,
                y,
                width: 44.0,
                height: 44.0,
            },
            ..link(name, "link", &format!("https://www.instagram.com/{path}"))
        };
        let nav = || {
            vec![
                at("Home", "", 14.0, 20.0),
                at("Explore", "explore/", 14.0, 80.0),
                at("Reels", "reels/", 14.0, 140.0),
            ]
        };
        let post = at("lea's profile picture", "lea/", 200.0, 80.0);
        let mine = at("marta.test's profile picture", "marta.test/", 14.0, 260.0);
        let mut items = nav();
        items.extend([post.clone(), mine.clone()]);
        assert_eq!(on(&page(items), "profile"), Some(&mine));
        let mut items = nav();
        items.push(post);
        assert_eq!(on(&page(items), "profile"), None, "that is someone else");
    }

    fn link(name: &str, kind: &str, leads: &str) -> Item {
        Item {
            name: name.into(),
            kind: kind.into(),
            leads: leads.into(),
            ..Item::default()
        }
    }
    fn page(items: Vec<Item>) -> View {
        View {
            address: "https://www.instagram.com/lea/".into(),
            items,
            ..View::default()
        }
    }
    fn found(view: &View, spot: &str) -> Option<usize> {
        let item = on(view, spot)?;
        view.items.iter().position(|other| other == item)
    }

    #[test]
    fn finds_the_place_by_its_name_or_by_where_it_leads() {
        let inbox = "https://www.instagram.com/direct/inbox/";
        let at = |items: Vec<Item>| found(&page(items), "messages");
        assert_eq!(
            at(vec![link("Lea", "link", ""), link("Messages", "link", "")]),
            Some(1)
        );
        assert_eq!(at(vec![link("DMs", "tab", "")]), Some(0));
        // Real pages add how many are new, or use another language.
        assert_eq!(
            at(vec![link(
                "Direct messaging - 0 new notifications link",
                "link",
                ""
            )]),
            Some(0)
        );
        assert_eq!(at(vec![link("Messages, 3 unread", "button", "")]), Some(0));
        assert_eq!(
            at(vec![link("Home", "link", ""), link("Nachrichten", "link", inbox)]),
            Some(1)
        );
        // Its own name counts more than where something leads.
        assert_eq!(
            at(vec![link("See all", "link", inbox), link("Messages", "link", "")]),
            Some(1)
        );
        // Those are something else.
        for other in [
            link("Message", "button", ""),
            link("Messages from Lea", "link", ""),
            link("Messages", "text", ""),
            link("Archive", "link", "https://www.instagram.com/direct/inbox/old/"),
            link("Archive", "link", "https://example.com/direct/inbox/"),
        ] {
            assert_eq!(at(vec![other.clone()]), None, "{other:?}");
        }
        let mut of_the_browser = link("Messages", "button", "");
        of_the_browser.around = true;
        assert_eq!(at(vec![of_the_browser]), None);
    }

    #[test]
    fn an_icon_can_be_found_by_where_it_leads() {
        let mut view = page(vec![]);
        view.icons = vec![
            link("", "icon", "https://www.instagram.com/"),
            link("", "icon", "https://www.instagram.com/direct/inbox/?x=1"),
        ];
        assert_eq!(on(&view, "messages"), Some(&view.icons[1]));
        assert_eq!(on(&view, "home"), Some(&view.icons[0]));
        assert_eq!(on(&view, "settings"), None);
    }

    #[test]
    fn names_a_link_by_its_address() {
        let page = "https://www.instagram.com/direct/inbox/";
        for (address, wanted) in [
            ("https://www.instagram.com/explore/", Some("explore")),
            ("https://www.instagram.com/burak_tanar/", Some("burak tanar")),
            (
                "https://www.instagram.com/shop/new-lamps.html?x=1",
                Some("new lamps"),
            ),
            ("https://www.instagram.com/", Some("home")),
            // Somewhere else, only the website matters.
            ("https://www.youtube.com/@lea", Some("youtube")),
            ("https://example.com/shop", None),
            // Nobody would say that.
            ("https://www.instagram.com/p/DFx9kQ2a/", None),
            ("https://www.instagram.com/p/1234567/", None),
            // It leads to where you are.
            ("https://www.instagram.com/direct/inbox/#top", None),
            ("#", None),
            ("", None),
        ] {
            assert_eq!(name_from(address, page).as_deref(), wanted, "{address}");
        }
    }

    #[test]
    fn the_table_is_sound() {
        let all: Vec<&str> = SPOTS.iter().flat_map(|spot| spot.names).copied().collect();
        for name in &all {
            assert_eq!(all.iter().filter(|other| *other == name).count(), 1, "{name}");
            assert_eq!(fold(name).join(" "), *name);
        }
        for (site, spot) in sites::all_spots() {
            assert_eq!(named(spot), Some(spot), "{spot} on {site}");
        }
    }
}
