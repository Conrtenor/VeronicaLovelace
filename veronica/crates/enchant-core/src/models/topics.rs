//! What people ask, and what the page for it is usually called. "How long does delivery take?" is answered behind
//! "Shipping". A small model does not know that well, and this takes no time.

use super::page::{alike, telling};
use super::{matcher, words};
use crate::view::View;

/// Words of a question, and names of what leads to the answer, the best one first.
const TOPICS: &[(&[&str], &[&str])] = &[
    (
        &[
            "deliver",
            "delivery",
            "shipping",
            "ship",
            "arrive",
            "postage",
            "parcel",
            "where is my order",
        ],
        &["delivery", "shipping", "postage", "track"],
    ),
    (
        &[
            "return",
            "refund",
            "exchange",
            "something back",
            "it back",
            "them back",
            "money back",
            "pot back",
            "send back",
            "give back",
        ],
        &["returns", "return", "refunds"],
    ),
    (
        &[
            "open",
            "opens",
            "close",
            "closes",
            "closed",
            "opening",
            "hours",
            "until when",
        ],
        &["hours", "opening", "visit"],
    ),
    (
        &[
            "phone number",
            "email",
            "e mail",
            "telephone",
            "contact",
            "can i call",
            "reach them",
            "reach you",
        ],
        &["contact", "imprint"],
    ),
    (
        &[
            "park",
            "parking",
            "get there",
            "bus",
            "train station",
            "directions",
            "address",
            "how far",
            "find you",
            "where are you",
            "where is the",
            "where are they",
        ],
        &[
            "directions",
            "getting here",
            "find us",
            "how to get here",
            "location",
            "map",
            "contact",
        ],
    ),
    (
        &[
            "breakfast",
            "lunch",
            "dinner",
            "eat",
            "food",
            "vegetarian",
            "vegan",
        ],
        &["restaurant", "menu", "food", "dining", "cafe"],
    ),
    (
        &[
            "job",
            "jobs",
            "hiring",
            "vacancies",
            "looking for people",
            "work for you",
            "work there",
        ],
        &["jobs", "careers", "vacancies"],
    ),
    (
        &[
            "who runs",
            "who owns",
            "who are",
            "who is responsible",
            "who works",
            "who plays",
            "who founded",
        ],
        &[
            "team",
            "members",
            "who is who",
            "staff",
            "people",
            "about us",
            "about",
        ],
    ),
    (
        &[
            "reviews",
            "ratings",
            "people think",
            "people say",
            "others say",
            "others think",
            "buyers say",
            "people like",
            "any good",
        ],
        &["reviews", "ratings"],
    ),
    (
        &["warranty", "guarantee", "break", "breaks", "broken", "repair"],
        &["warranty", "guarantee", "repairs", "support"],
    ),
    (
        &[
            "heavy",
            "weigh",
            "weight",
            "dimensions",
            "how big",
            "how wide",
            "how tall",
        ],
        &["specs", "specifications", "technical", "dimensions"],
    ),
];
/// These are about something that has a price. Only if it is nothing special, a page with all prices has it.
const PRICES: (&[&str], &[&str]) = (
    &["cost", "costs", "how much", "price", "prices", "expensive", "pay"],
    &["prices", "pricing", "tickets", "fees", "rates"],
);
const PEOPLE: &[&str] = &[
    "adult",
    "child",
    "children",
    "families",
    "family",
    "group",
    "kid",
    "pensioner",
    "people",
    "person",
    "senior",
    "student",
    "ticket",
    "two",
    "three",
    "four",
];

/// The one thing on this list that is about the same as the question. `None` if that is not clear.
pub fn leads_to(list: &View, question: &str) -> Option<usize> {
    let asked = words(question);
    let names: Vec<Vec<String>> = list
        .items
        .iter()
        .map(|item| words(matcher::label(item)))
        .collect();
    let only = |fits: &dyn Fn(&Vec<String>) -> bool| {
        let mut found = (0..names.len()).filter(|i| fits(&names[*i]));
        found.next().filter(|_| found.next().is_none())
    };
    let by_name = |known: &[&str]| known.iter().find_map(|name| only(&|item| has(item, name)));
    let about = |(asks, _): &(&[&str], &[&str])| asks.iter().any(|words| has(&asked, words));
    if let Some(i) = TOPICS
        .iter()
        .filter(|topic| about(topic))
        .find_map(|topic| by_name(topic.1))
    {
        return Some(i);
    }
    let special = telling(question);
    let special: Vec<&String> = special
        .iter()
        .filter(|word| {
            !["close", "open"].contains(&word.as_str())
                && !PRICES.0.contains(&word.as_str())
                && !PEOPLE.iter().any(|other| alike(word, other))
        })
        .collect();
    if about(&PRICES) && special.is_empty() {
        return by_name(PRICES.1);
    }
    only(&|item| {
        item.iter()
            .any(|name| special.iter().any(|word| alike(word, name)))
    })
}

/// Are these words in there, one after the other? "Open an account" is not about being open.
fn has(all: &[String], phrase: &str) -> bool {
    let phrase: Vec<&str> = phrase.split(' ').collect();
    let does_something = |next: Option<&String>| {
        ["open", "close"].contains(&phrase[0])
            && next.is_some_and(|next| ["a", "an", "it", "my", "the", "this"].contains(&next.as_str()))
    };
    all.windows(phrase.len())
        .enumerate()
        .any(|(i, some)| some == phrase && !does_something(all.get(i + phrase.len())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::Item;

    fn leads(names: &[&str], question: &str) -> Option<String> {
        let item = |name: &&str| Item {
            name: (*name).into(),
            kind: "link".into(),
            ..Item::default()
        };
        let list = View {
            items: names.iter().map(item).collect(),
            ..View::default()
        };
        leads_to(&list, question).map(|i| list.items[i].name.clone())
    }

    #[test]
    fn knows_what_pages_are_called() {
        let shop = [
            "Home",
            "Shipping",
            "Returns",
            "Opening hours",
            "Contact",
            "Prices",
        ];
        for (question, wanted) in [
            ("how long does delivery take?", Some("Shipping")),
            ("can I send it back?", Some("Returns")),
            ("are you open on Sunday?", Some("Opening hours")),
            ("what is their phone number?", Some("Contact")),
            ("how much is it for a family?", Some("Prices")),
            // It is about something that has a page of its own, or none.
            ("how much is a red lamp?", None),
            ("how do I open an account?", None),
            ("who won the match?", None),
        ] {
            assert_eq!(leads(&shop, question).as_deref(), wanted, "{question}");
        }
    }

    #[test]
    fn a_word_of_the_question_is_enough_if_only_one_has_it() {
        assert_eq!(
            leads(&["Rooms", "Spa"], "how big are the rooms?").as_deref(),
            Some("Rooms")
        );
        assert_eq!(
            leads(&["Red lamps", "Blue lamps"], "how bright are the lamps?"),
            None
        );
        // The better name wins over the other one.
        let both = ["Imprint", "Contact"];
        assert_eq!(
            leads(&both, "what is your email address?").as_deref(),
            Some("Contact")
        );
    }
}
