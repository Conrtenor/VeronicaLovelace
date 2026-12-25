//! Websites that people call by their name. "Open Instagram" needs an address, and only a list that was written by
//! hand may say which one: a model could make one up, and a page could name a false one.

struct Site {
    names: &'static [&'static str],
    address: &'static str,
    /// Where the places of `spots` are, after the name of the website. With "messages" you can write to people there.
    spots: &'static [(&'static str, &'static str)],
}

const fn site(
    names: &'static [&'static str],
    address: &'static str,
    spots: &'static [(&'static str, &'static str)],
) -> Site {
    Site {
        names,
        address,
        spots,
    }
}

/// Without spaces, because people write "you tube" as well.
const SITES: &[Site] = &[
    site(
        &["instagram", "insta"],
        "https://www.instagram.com/",
        &[
            ("messages", "/direct/inbox/"),
            ("home", "/"),
            ("explore", "/explore/"),
            ("reels", "/reels/"),
            ("settings", "/accounts/edit/"),
        ],
    ),
    site(
        &["whatsapp", "whatsappweb"],
        "https://web.whatsapp.com/",
        &[("messages", "/")],
    ),
    site(
        &["messenger", "facebookmessenger"],
        "https://www.messenger.com/",
        &[("messages", "/")],
    ),
    site(&["telegram"], "https://web.telegram.org/", &[("messages", "/")]),
    site(
        &["discord"],
        "https://discord.com/app",
        &[("messages", "/channels/@me")],
    ),
    site(
        &["x", "twitter"],
        "https://x.com/",
        &[
            ("messages", "/messages"),
            ("home", "/home"),
            ("notifications", "/notifications"),
            ("explore", "/explore"),
            ("saved", "/i/bookmarks"),
            ("settings", "/settings/account"),
        ],
    ),
    site(
        &["linkedin"],
        "https://www.linkedin.com/",
        &[
            ("messages", "/messaging/"),
            ("home", "/feed/"),
            ("notifications", "/notifications/"),
            ("jobs", "/jobs/"),
            ("network", "/mynetwork/"),
        ],
    ),
    site(
        &["facebook"],
        "https://www.facebook.com/",
        &[
            ("messages", "/messages/"),
            ("home", "/"),
            ("notifications", "/notifications/"),
            ("friends", "/friends/"),
            ("groups", "/groups/feed/"),
            ("marketplace", "/marketplace/"),
            ("saved", "/saved/"),
            ("settings", "/settings/"),
        ],
    ),
    site(
        &["youtube"],
        "https://www.youtube.com/",
        &[
            ("home", "/"),
            ("shorts", "/shorts/"),
            ("subscriptions", "/feed/subscriptions"),
            ("history", "/feed/history"),
            ("watch later", "/playlist?list=WL"),
            ("library", "/feed/you"),
        ],
    ),
    site(&["google"], "https://www.google.com/", &[("home", "/")]),
    site(&["gmail"], "https://mail.google.com/", &[("mail", "/mail/")]),
    site(&["googlemaps"], "https://www.google.com/maps", &[]),
    site(&["googledrive"], "https://drive.google.com/", &[]),
    site(&["googledocs"], "https://docs.google.com/", &[]),
    site(&["googlecalendar"], "https://calendar.google.com/", &[]),
    site(
        &["reddit"],
        "https://www.reddit.com/",
        &[
            ("home", "/"),
            ("notifications", "/notifications"),
            ("settings", "/settings/"),
        ],
    ),
    site(
        &["tiktok"],
        "https://www.tiktok.com/",
        &[
            ("messages", "/messages"),
            ("explore", "/explore"),
            ("following", "/following"),
        ],
    ),
    site(&["netflix"], "https://www.netflix.com/", &[]),
    site(
        &["twitch"],
        "https://www.twitch.tv/",
        &[("home", "/"), ("following", "/directory/following")],
    ),
    site(&["pinterest"], "https://www.pinterest.com/", &[("home", "/")]),
    site(&["wikipedia"], "https://www.wikipedia.org/", &[]),
    site(
        &["amazon"],
        "https://www.amazon.com/",
        &[
            ("home", "/"),
            ("cart", "/gp/cart/view.html"),
            ("orders", "/gp/css/order-history"),
        ],
    ),
    site(&["ebay"], "https://www.ebay.com/", &[("home", "/")]),
    site(
        &["github"],
        "https://github.com/",
        &[
            ("home", "/"),
            ("notifications", "/notifications"),
            ("explore", "/explore"),
            ("settings", "/settings/profile"),
        ],
    ),
    site(&["stackoverflow"], "https://stackoverflow.com/", &[]),
    site(&["chatgpt"], "https://chatgpt.com/", &[]),
    site(&["claude"], "https://claude.ai/", &[]),
    site(&["spotify"], "https://open.spotify.com/", &[("home", "/")]),
    site(&["notion"], "https://www.notion.so/", &[]),
    site(&["figma"], "https://www.figma.com/", &[]),
    site(
        &["trendyol"],
        "https://www.trendyol.com/",
        &[("home", "/"), ("cart", "/sepet")],
    ),
    site(&["hepsiburada"], "https://www.hepsiburada.com/", &[("home", "/")]),
];
/// What addresses end with. Only those that no file ends with: "setup.app" and "notes.md" are files.
const ENDS: &[&str] = &[
    "ai", "at", "be", "ca", "ch", "co", "com", "de", "dev", "edu", "es", "eu", "fr", "gg", "gov", "io", "it",
    "me", "net", "nl", "org", "se", "so", "tr", "tv", "uk", "us",
];

/// Where that is. `None` if it is neither a known name nor an address.
pub fn address(name: &str) -> Option<String> {
    let name = name.trim().to_lowercase();
    if let Some(site) = known(&name) {
        return Some(site.address.into());
    }
    is_address(&name).then(|| {
        let end = if name.contains('/') { "" } else { "/" };
        format!("https://{name}{end}")
    })
}

/// The website with almost this name: "instagrm". Short names have too many words that are almost the same.
pub fn meant(name: &str) -> Option<&'static str> {
    let name = name.trim().to_lowercase();
    let names = SITES.iter().flat_map(|site| site.names).copied();
    let slips = |site: &'static str| Some((super::typos::slips(&name, site)?, site));
    let found = names.filter(|site| site.len() > 5).filter_map(slips).min()?;
    (found.0 > 0).then_some(found.1)
}

/// Where you write messages there.
pub fn chats(name: &str) -> Option<String> {
    spot(name, "messages")
}

/// The same, but only if that is not the first page of the website.
pub fn chats_elsewhere(name: &str) -> Option<String> {
    chats(name).filter(|chats| address(name).as_ref() != Some(chats))
}

/// Where this place is on that website, if the table knows it.
pub fn spot(name: &str, spot: &str) -> Option<String> {
    let site = known(&name.trim().to_lowercase())?;
    Some(on_host(host_of(site.address)?.0, path_of(site, spot)?))
}

/// The usual name of the website that this address belongs to.
pub fn at(address: &str) -> Option<&'static str> {
    site_at(address).map(|site| site.names[0])
}

/// Does this address belong to the website that someone calls `place`?
pub fn is_at(address: &str, place: &str) -> bool {
    match known(&place.trim().to_lowercase()) {
        Some(site) => at(address) == Some(site.names[0]),
        None => self::address(place).is_some_and(|there| is_same_site(address, &there)),
    }
}

/// Where this place is on the website that has this address.
pub fn spot_here(address: &str, spot: &str) -> Option<String> {
    Some(on_host(host_of(address)?.0, path_of(site_at(address)?, spot)?))
}

/// Is that a page for writing messages, on a website that has some?
pub fn is_for_chats(address: &str) -> bool {
    let first = |path: &str| {
        path.trim_start_matches('/')
            .split(['/', '?', '#'])
            .next()
            .map(str::to_owned)
    };
    let chats = site_at(address).and_then(|site| path_of(site, "messages"));
    host_of(address)
        .zip(chats)
        .is_some_and(|((_, path), chats)| first(path) == first(chats) || chats == "/")
}

/// Do both belong to the same website? The country at the end does not matter.
pub fn is_same_site(a: &str, b: &str) -> bool {
    parts(a)
        .zip(parts(b))
        .is_some_and(|((a, _), (b, _))| is_same_host(a, b))
}

fn is_same_host(a: &str, b: &str) -> bool {
    fn bare(host: &str) -> &str {
        let host = host.strip_prefix("www.").unwrap_or(host);
        host.strip_prefix("m.").unwrap_or(host)
    }
    // "amazon" for "amazon.com.tr", but nothing for "amazon.example.com".
    fn name(host: &str) -> Option<&str> {
        let (name, ends) = bare(host).split_once('.')?;
        ends.split('.').all(|end| ENDS.contains(&end)).then_some(name)
    }
    bare(a) == bare(b) || name(a).is_some() && name(a) == name(b)
}

/// The website, and the part of it if two have the same host, like Google and its maps.
fn site_at(address: &str) -> Option<&'static Site> {
    let (host, path) = host_of(address)?;
    let own = |site: &Site| host_of(site.address).unwrap_or_default();
    let mut here = SITES.iter().filter(|site| is_same_host(own(site).0, host));
    let length = |site: &&Site| own(site).1.trim_end_matches('/').len();
    let begins = |site: &&Site| path.starts_with(own(site).1.trim_end_matches('/'));
    here.clone()
        .filter(begins)
        .max_by_key(length)
        .or_else(|| here.next())
}

fn path_of(site: &Site, spot: &str) -> Option<&'static str> {
    let mut all = site.spots.iter();
    all.find(|(name, _)| *name == spot).map(|(_, path)| *path)
}

fn on_host(host: &str, path: &str) -> String {
    format!("https://{host}{path}")
}

/// The same as `parts`, but only for pages that nobody can change on the way.
fn host_of(address: &str) -> Option<(&str, &str)> {
    parts(address).filter(|_| address.starts_with("https://"))
}

/// "www.instagram.com" and "/direct/inbox/?x=1".
pub(super) fn parts(address: &str) -> Option<(&str, &str)> {
    let rest = address
        .strip_prefix("https://")
        .or(address.strip_prefix("http://"))?;
    Some(rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len())))
}

#[cfg(test)]
pub(super) fn all_spots() -> impl Iterator<Item = (&'static str, &'static str)> {
    let spots = |site: &'static Site| site.spots.iter().map(|(spot, _)| (site.names[0], *spot));
    SITES.iter().flat_map(spots)
}

fn known(name: &str) -> Option<&'static Site> {
    let name = name.strip_prefix("the ").unwrap_or(name);
    let endings = [" website", " webpage", " homepage", " site", " page", " app"];
    let name = endings
        .iter()
        .find_map(|end| name.strip_suffix(end))
        .unwrap_or(name);
    let name = name.replace(' ', "");
    SITES.iter().find(|site| site.names.contains(&name.as_str()))
}

/// Something like "news.bbc.co.uk/sport", and nothing with a user, a port or another kind of link in it.
fn is_address(name: &str) -> bool {
    let (host, path) = name.split_once('/').unwrap_or((name, ""));
    let is_part = |part: &str| {
        let is_fine = |c: char| c.is_ascii_alphanumeric() || c == '-';
        !part.is_empty() && part.chars().all(is_fine)
    };
    let is_plain = |c: char| c.is_ascii_alphanumeric() || "-_.~/?=&%+".contains(c);
    let parts: Vec<&str> = host.split('.').collect();
    parts.len() > 1
        && parts.iter().all(|part| is_part(part))
        && parts.last().is_some_and(|end| ENDS.contains(end))
        && path.chars().all(is_plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_big_ones_and_addresses() {
        for (name, wanted) in [
            ("instagram", Some("https://www.instagram.com/")),
            ("Instagram", Some("https://www.instagram.com/")),
            ("the instagram website", Some("https://www.instagram.com/")),
            ("you tube", Some("https://www.youtube.com/")),
            ("twitter", Some("https://x.com/")),
            ("nytimes.com", Some("https://nytimes.com/")),
            ("news.bbc.co.uk/sport", Some("https://news.bbc.co.uk/sport")),
            // These are files, or nothing at all.
            ("notes.txt", None),
            ("setup.app", None),
            ("letters", None),
            ("the", None),
            ("", None),
            // Nobody can say where that leads.
            ("javascript:alert(1)", None),
            ("file:///etc", None),
            ("user@example.com", None),
            ("example.com:8080", None),
        ] {
            assert_eq!(address(name).as_deref(), wanted, "{name}");
        }
    }

    #[test]
    fn chats_have_an_address_of_their_own() {
        assert_eq!(
            chats("instagram").as_deref(),
            Some("https://www.instagram.com/direct/inbox/")
        );
        assert_eq!(chats("WhatsApp").as_deref(), Some("https://web.whatsapp.com/"));
        assert_eq!(chats("wikipedia"), None);
        assert!(chats_elsewhere("instagram").is_some());
        assert_eq!(chats_elsewhere("whatsapp"), None);
    }

    #[test]
    fn knows_which_website_an_address_belongs_to() {
        for (address, wanted) in [
            ("https://www.instagram.com/direct/inbox/", Some("instagram")),
            ("https://instagram.com", Some("instagram")),
            ("https://www.amazon.com.tr/gp/cart", Some("amazon")),
            ("https://m.youtube.com/watch?v=1", Some("youtube")),
            ("https://discord.com/channels/@me", Some("discord")),
            ("https://www.google.com/maps/place/x", Some("googlemaps")),
            ("https://www.google.com/search?q=maps", Some("google")),
            ("https://mail.google.com/mail/u/0/#inbox", Some("gmail")),
            // Others can use the name as well.
            ("https://instagram.example.com/", None),
            ("https://example.com/instagram.com", None),
            ("http://www.instagram.com/", None),
            ("", None),
        ] {
            assert_eq!(at(address), wanted, "{address}");
        }
        assert!(is_at("https://www.instagram.com/lea/", "Insta"));
        assert!(is_at("https://www.nytimes.com/section", "nytimes.com"));
        assert!(!is_at("https://www.instagram.com/lea/", "youtube"));
        assert!(!is_at("https://www.instagram.com/lea/", "notes"));
    }

    #[test]
    fn knows_where_places_are() {
        let orders = |address| spot_here(address, "orders");
        assert_eq!(
            orders("https://www.amazon.com.tr/dp/1").as_deref(),
            Some("https://www.amazon.com.tr/gp/css/order-history")
        );
        assert_eq!(orders("https://www.instagram.com/"), None);
        assert_eq!(
            spot("you tube", "history").as_deref(),
            Some("https://www.youtube.com/feed/history")
        );
        assert_eq!(spot("nytimes.com", "history"), None);
        for site in SITES {
            for (_, path) in site.spots {
                assert!(path.starts_with('/'), "{path}");
            }
        }
    }
}
