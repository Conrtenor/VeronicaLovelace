//! Turns a request that takes several pages into a short plan. The model only writes the plan, once. Going through
//! lists, comparing, remembering and checking is done by code, because small models lose their way with that.

use super::picker::Ask;
use super::{asked, system, words};
use crate::view::harmless;
use regex::Regex;
use std::sync::LazyLock;

/// What to compare, if one of several things is wanted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Best {
    Cheapest,
    MostExpensive,
    BestRated,
    WorstRated,
    Largest,
    Smallest,
    Newest,
    Oldest,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    /// Look this up first.
    Find(String),
    /// What comes next is done for each of these, or only for the first one.
    Each {
        things: String,
        only_one: bool,
    },
    Pick(Best, String),
    Do(String),
    /// "Each" ends here.
    End,
}

/// The rules, and requests with their plans. The simulator in `bench/long` learns from the same ones.
const LESSONS: &str = include_str!("planner.txt");

const GRAMMAR: &str = r#"root ::= line{1,8}
line ::= ("find " [^\n]{3,160} | "each " [^\n]{3,160} | "one " [^\n]{3,160} | "pick " best " of " [^\n]{3,160} | "do " [^\n]{3,200} | "end") "\n"
best ::= "cheapest" | "most expensive" | "best rated" | "worst rated" | "largest" | "smallest" | "newest" | "oldest""#;

const BEST: [(&str, Best); 8] = [
    ("cheapest", Best::Cheapest),
    ("most expensive", Best::MostExpensive),
    ("best rated", Best::BestRated),
    ("worst rated", Best::WorstRated),
    ("largest", Best::Largest),
    ("smallest", Best::Smallest),
    ("newest", Best::Newest),
    ("oldest", Best::Oldest),
];

/// "Cheapest" as what to compare.
pub fn best(said: &str) -> Option<Best> {
    BEST.iter().find(|(name, _)| *name == said).map(|(_, best)| *best)
}

/// Words that say nothing about which thing is meant.
const LITTLE: &str = "a an the all any every each everything everyone everybody thing one my your his her their our \
its that which who whom is are was were be of in on at by from for to with and or i we you he she they it them this \
these those there have has do does can should must want need me no not so take cost than yet already still people person whose come \
ha wa thi hi doe";

/// What a plan may say in another way, or leave out.
const SAID_OTHERWISE: &str = "then but please leave alone order place compare both turn make empty clear read look \
check find see put add";

/// The same for every request, so the model has it in memory after the first one.
pub(super) static LESSON: LazyLock<String> = LazyLock::new(|| {
    let (rules, plans) = LESSONS.trim().split_once("\n\n").unwrap_or_default();
    let turn = |lesson: &str| {
        let (request, plan) = lesson.split_once('\n').unwrap_or_default();
        format!("{}{plan}\n<|im_end|>\n", asked(request))
    };
    system(rules) + &plans.split("\n\n").map(turn).collect::<String>()
});

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("a pattern that is written here")
}

static NOT_WANTED: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)^((not|don't|never)\b|leave .* (alone|as it is|on|off)$|keep )"));
static COMPARES: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)est\b|\b(most|least|best|worst|better|worse|\w+er)\b"));
/// They end like "cheaper", and compare nothing.
static NO_COMPARISON: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)\b(under|over|after|her|other|whether|together|remember|number|order|dinner|letter|paper|water|newsletter|either|never|every)\b",
    )
});
static SOURCE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?i)\b(in|from) (his|her|their|the|my|\w+'s) (last |new )?(e?mail|message|letter|note)s?\b")
});
static WRITTEN: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)\b(e?mail|message|letter|note)s?\b"));

/// Words in lower case and without the "s" at the end, so that "mails" and "mail" are the same.
pub fn stems(text: &str) -> Vec<String> {
    let stem = |word: String| match word.strip_suffix("ies") {
        Some(start) => format!("{start}y"),
        None => word.strip_suffix('s').map(str::to_owned).unwrap_or(word),
    };
    words(text).into_iter().map(stem).collect()
}

/// Does this word say nothing about which thing is meant?
pub fn is_little(stem: &str) -> bool {
    LITTLE.split(' ').any(|little| little == stem)
}

/// Makes a plan for this request.
pub fn plan<A: Ask>(request: &str, ask: &mut A) -> Result<Vec<Part>, A::Error> {
    let (said, _) = ask.answer(&format!("{}{}", *LESSON, asked(&harmless(request))), GRAMMAR)?;
    let compares = COMPARES.is_match(&NO_COMPARISON.replace_all(request, ""));
    let mut parts: Vec<Part> = said.lines().filter_map(|line| part(line, compares)).collect();
    let mut questions = parts.iter_mut().filter_map(|part| match part {
        Part::Find(question) => Some(question),
        _ => None,
    });
    if let (Some(question), None, Some(source)) = (questions.next(), questions.next(), SOURCE.find(request))
        && !WRITTEN.is_match(question)
    {
        *question = format!("{} {}?", question.trim_end_matches('?'), source.as_str());
    }
    Ok(parts)
}

fn part(line: &str, compares: bool) -> Option<Part> {
    let line = line.trim();
    if line == "end" {
        return Some(Part::End);
    }
    let (kind, rest) = line.split_once(' ')?;
    let each = |things: &str, only_one| Part::Each {
        things: things.into(),
        only_one,
    };
    match kind {
        "find" => Some(Part::Find(rest.into())),
        "each" => Some(each(rest, false)),
        "one" => Some(each(rest, true)),
        "pick" => {
            let (best, things) = rest.split_once(" of ")?;
            let (_, best) = BEST.iter().find(|(name, _)| *name == best)?;
            Some(if compares {
                Part::Pick(*best, things.into())
            } else {
                each(things, true)
            })
        }
        "do" if !NOT_WANTED.is_match(rest) => Some(Part::Do(rest.into())),
        _ => None,
    }
}

/// The words of the request that the plan says nothing about. Doing something with all of a list would be wrong then.
pub fn forgotten(request: &str, plan: &[Part]) -> Vec<String> {
    let compared = |part: &Part| match part {
        Part::Pick(wanted, _) => BEST
            .iter()
            .find(|(_, best)| best == wanted)
            .map(|(name, _)| stems(name)),
        _ => None,
    };
    let said = |part| {
        stems(Part::text(part))
            .into_iter()
            .chain(compared(part).unwrap_or_default())
    };
    let planned: Vec<String> = plan.iter().flat_map(said).collect();
    let start = |word: &str| word.chars().take(4).collect::<String>();
    let is_there = |word: &String| planned.iter().any(|other| start(other) == start(word));
    let otherwise = |word: &str| SAID_OTHERWISE.split(' ').any(|other| other == word);
    let mut lost = stems(request);
    lost.retain(|word| word.chars().count() > 2 && !is_little(word) && !otherwise(word) && !is_there(word));
    lost
}

impl Best {
    pub fn name(self) -> &'static str {
        BEST.iter()
            .find(|(_, best)| *best == self)
            .map_or("", |(name, _)| name)
    }
}

impl Part {
    /// What it says, without the kind.
    pub fn text(&self) -> &str {
        match self {
            Part::Find(text) | Part::Do(text) | Part::Pick(_, text) | Part::Each { things: text, .. } => text,
            Part::End => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Model(&'static str, String);
    impl Ask for Model {
        type Error = ();
        fn answer(&mut self, prompt: &str, _: &str) -> Result<(String, f64), ()> {
            self.1 = prompt.into();
            Ok((self.0.into(), 1.0))
        }
        fn sure(&mut self, _: &str) -> Result<f64, ()> {
            unreachable!()
        }
    }
    fn plan_of(request: &str, says: &'static str) -> Vec<Part> {
        plan(request, &mut Model(says, String::new())).unwrap()
    }
    fn each(things: &str) -> Part {
        Part::Each {
            things: things.into(),
            only_one: false,
        }
    }
    fn one(things: &str) -> Part {
        Part::Each {
            things: things.into(),
            only_one: true,
        }
    }
    fn act(what: &str) -> Part {
        Part::Do(what.into())
    }
    fn find(what: &str) -> Part {
        Part::Find(what.into())
    }

    #[test]
    fn reads_every_kind_of_line() {
        let says = "find When is my flight?\neach mails from shops\ndo delete it\nend\n\
            pick best rated of hotels in Rome\none quiet hotels\ndo book it\n";
        let request = "Delete the mails from shops and book the best rated quiet hotel in Rome for my flight";
        assert_eq!(
            plan_of(request, says),
            [
                find("When is my flight?"),
                each("mails from shops"),
                act("delete it"),
                Part::End,
                Part::Pick(Best::BestRated, "hotels in Rome".into()),
                one("quiet hotels"),
                act("book it"),
            ]
        );
    }

    #[test]
    fn the_model_gets_the_lessons_and_then_the_request() {
        let mut model = Model("do play jazz\n", String::new());
        plan("Play jazz", &mut model).unwrap();
        assert!(model.1.starts_with(&*LESSON));
        assert!(LESSON.contains("Unfollow all the bakeries<|im_end|>\n<|im_start|>assistant\neach bakeries that I follow\ndo unfollow it\n<|im_end|>"));
        assert!(model.1.ends_with("Play jazz<|im_end|>\n<|im_start|>assistant\n"));
    }

    #[test]
    fn nothing_is_compared_that_you_did_not_ask_to_compare() {
        let says = "pick cheapest of hotels with a pool\ndo book it\n";
        assert_eq!(
            plan_of("Book the hotel with a pool after dinner", says)[0],
            one("hotels with a pool")
        );
        assert_eq!(
            plan_of("Book the cheaper hotel with a pool", says)[0],
            Part::Pick(Best::Cheapest, "hotels with a pool".into())
        );
    }

    #[test]
    fn what_you_do_not_want_is_no_step() {
        let says =
            "do turn off the lamps\ndo leave the heater on\ndo don't open the door\ndo note down the time\n";
        assert_eq!(
            plan_of(
                "Turn off the lamps but leave the heater on and don't open the door, note down the time",
                says
            ),
            [act("turn off the lamps"), act("note down the time")]
        );
    }

    #[test]
    fn where_it_is_written_belongs_to_the_question() {
        let request = "Go to the restaurant that Omar suggests in his mail";
        let says = "find Which restaurant does Omar suggest?\ndo go to that restaurant\n";
        assert_eq!(
            plan_of(request, says)[0],
            find("Which restaurant does Omar suggest in his mail?")
        );
        let two = "find Which restaurant does Omar suggest?\nfind Where is it?\n";
        assert_eq!(
            plan_of(request, two)[0],
            find("Which restaurant does Omar suggest?"),
            "nobody knows which of them it belongs to"
        );
    }

    #[test]
    fn tells_which_of_your_words_the_plan_lost() {
        let lost = |request: &str, says| forgotten(request, &plan_of(request, says));
        assert_eq!(
            lost(
                "Take the milk from the shopping list and turn off the lamps",
                "each things on the shopping list\ndo remove it\nend\neach lamps\ndo turn it on\n"
            ),
            ["milk", "off"]
        );
        assert_eq!(
            lost(
                "Empty the cart, then add the blue vase",
                "each things in the cart\ndo remove it\nend\ndo add the blue vase\n"
            ),
            [""; 0]
        );
        assert_eq!(
            lost("Order the cheapest lamp", "pick cheapest of lamps\ndo order it\n"),
            [""; 0],
            "what to compare is a part of the plan"
        );
    }
}
