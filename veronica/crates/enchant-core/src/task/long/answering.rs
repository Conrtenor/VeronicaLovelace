//! "Answer Greta's question": reads what they ask, looks for the answer in the app, and writes that to them. A model alone
//! took the question for the answer and sent it back.

use super::sight::{Row, Sight};
use super::words::{plain, telling};
use super::{Long, Outcome};
use crate::models::planner::stems;
use regex::{Captures, Regex};
use std::sync::LazyLock;

macro_rules! pattern {
    ($name:ident, $text:expr) => {
        static $name: LazyLock<Regex> =
            LazyLock::new(|| Regex::new($text).expect("a pattern that is written here"));
    };
}
pattern!(
    ANSWERS,
    r"^(?i:please )?(?i:answer|reply to|respond to) (\p{Lu}[\w-]*(?: \p{Lu}[\w-]*)*)(?:['’]s? (?i:(?:last |new |latest )?(?:questions?|message|e?-?mail|letter|note)))?$"
);
pattern!(
    ANSWERS_FROM,
    r"^(?i:please )?(?i:answer|reply to|respond to) (?i:the (?:last |new |latest )?(?:questions?|message|e?-?mail|letter|note) (?:from|of|by)) (\p{Lu}[\w-]*(?: \p{Lu}[\w-]*)*)$"
);
pattern!(QUESTION, r"[^.!?\n|]+\?");
pattern!(CHOICES, r#": "([^"\n]*)"(?: \([^)\n]*\))?"#);
pattern!(ME, r"(?i)\b(i|we|me|us|my|our|mine|ours)\b");
pattern!(DO_THEY, r"\b([Dd]o|[Hh]ave|[Aa]re|[Aa]m) (\p{Lu})");

/// Whose question you want to have answered, if you did not say what to write.
pub(super) fn whose_question(request: &str) -> Option<String> {
    let request = request.trim().trim_end_matches(['.', '!']);
    let found = ANSWERS
        .captures(request)
        .or_else(|| ANSWERS_FROM.captures(request))?;
    Some(found[1].to_owned())
}

/// The questions in a text.
fn questions_in(text: &str) -> Option<String> {
    let all: Vec<&str> = QUESTION
        .find_iter(text)
        .map(|found| found.as_str().trim())
        .collect();
    (!all.is_empty()).then(|| all.join(" "))
}

/// "When do we start?" of Greta is "When does Greta start?"
fn about_them(question: &str, who: &str) -> String {
    let name = |found: &Captures| match found[1].to_lowercase().as_str() {
        "my" | "our" | "mine" | "ours" => format!("{who}'s"),
        _ => who.to_owned(),
    };
    let question = ME.replace_all(question, name);
    let one = |found: &Captures| {
        let verb = match &found[1] {
            "do" => "does",
            "Do" => "Does",
            "have" => "has",
            "Have" => "Has",
            "Are" | "Am" => "Is",
            _ => "is",
        };
        format!("{verb} {}", &found[2])
    };
    DO_THEY.replace_all(&question, one).into_owned()
}

/// A page as it is now, without what else could be chosen in its lists.
fn without_choices(page: &str) -> String {
    CHOICES.replace_all(page, ": $1").into_owned()
}

/// Is this the line with the names of the columns?
fn is_head(sight: &Sight, row: &Row) -> bool {
    row.ids.is_empty() && row.text.split(" | ").count() > 2 && sight.with_heads(row) == row.full()
}

fn says_name(text: &str, name: &str) -> bool {
    format!(" {} ", plain(text)).contains(&format!(" {} ", plain(name)))
}

impl Long<'_> {
    pub(super) fn answer_question_of(&mut self, name: &str) -> Result<Outcome, Outcome> {
        let (who, question) = self.question_of(name)?;
        let answer = self.look_up_for(&who, &question)?.ok_or_else(|| {
            Outcome::Stuck(format!(
                "I did not find the answer to what {who} asks: {question}"
            ))
        })?;
        let mut letters = answer.trim().trim_end_matches('.').chars();
        let first = letters.next().map(|first| first.to_uppercase().to_string());
        let answer = first.unwrap_or_default() + letters.as_str();
        let what = format!("tell {who}: {answer}");
        if !self.act(&what, None)? {
            return Err(super::stuck(&[what], &[]));
        }
        Ok(Outcome::Done(what))
    }

    /// The full name, and what they ask in their last letter that has a question.
    fn question_of(&mut self, name: &str) -> Result<(String, String), Outcome> {
        let sight = self.app.see()?;
        let mail = sight.mail().map(|part| (part.id, part.name.clone()));
        let Some((id, part)) = mail else {
            return Err(Outcome::Stuck(format!(
                "I do not see where the messages of {name} are."
            )));
        };
        self.app.press(id)?;
        self.at = Some(part);
        let list = self.app.see()?;
        let is_theirs = |row: &&Row| !row.around && says_name(&row.text, name);
        let rows: Vec<Row> = list.rows.iter().filter(is_theirs).cloned().collect();
        for row in &rows {
            let link = list.in_row(row, &["link"]).map(|link| link.name.clone());
            let who = link
                .clone()
                .filter(|link| says_name(link, name))
                .unwrap_or_else(|| name.into());
            let page = match link {
                Some(link) => {
                    let now = self.app.see()?;
                    let Some(id) = now.links().find(|other| other.name == link).map(|link| link.id) else {
                        continue;
                    };
                    self.app.press(id)?;
                    let page = self.app.see()?.text();
                    self.go_back()?;
                    page
                }
                None => row.text.clone(),
            };
            if let Some(question) = questions_in(&page) {
                return Ok((who, question));
            }
        }
        Err(Outcome::Stuck(if rows.is_empty() {
            format!("I found no message from {name}.")
        } else {
            format!("I found no question from {name}. Say what I should write.")
        }))
    }

    /// First what the app says about them, then what it says about the thing they ask for. Letters are no answer.
    fn look_up_for(&mut self, who: &str, question: &str) -> Result<Option<String>, Outcome> {
        let asked = about_them(question, who);
        let parts: Vec<String> = self.app.see()?.parts().map(|part| part.name.clone()).collect();
        let parts: Vec<String> = parts.into_iter().filter(|part| !Sight::is_mail(part)).collect();
        let words = telling(question);
        for is_theirs in [true, false] {
            for part in &parts {
                let Some(id) = self.app.see()?.part(part).map(|part| part.id) else {
                    continue;
                };
                self.app.press(id)?;
                self.at = Some(part.clone());
                let list = self.app.see()?;
                let fits = |row: &&Row| {
                    let says = stems(&row.text);
                    let has_name = says_name(&row.text, who);
                    let is_about = words.iter().any(|word| says.contains(word));
                    !row.around
                        && !is_head(&list, row)
                        && if is_theirs {
                            has_name
                        } else {
                            is_about && !has_name
                        }
                };
                let rows: Vec<Row> = list.rows.iter().filter(fits).cloned().collect();
                for row in rows.iter().take(MOST_LINES) {
                    let mut page = list.with_heads(row);
                    if let Some(link) = list.in_row(row, &["link"]).map(|link| link.name.clone()) {
                        let now = self.app.see()?;
                        if let Some(id) = now.links().find(|other| other.name == link).map(|link| link.id) {
                            self.app.press(id)?;
                            page = format!("{page}\n{}", self.app.see()?.text());
                            self.go_back()?;
                        }
                    }
                    if let Some(answer) = self.read_in(&asked, without_choices(&page))? {
                        return Ok(Some(answer));
                    }
                }
            }
        }
        Ok(None)
    }
}

/// So many lines of a list it looks into for one question.
const MOST_LINES: usize = 5;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_when_you_leave_the_answer_to_it() {
        for (request, who) in [
            ("Answer Olga's question", Some("Olga")),
            ("Please reply to Olga Brun's last message", Some("Olga Brun")),
            ("Answer the question from Olga.", Some("Olga")),
            ("Reply to Olga", Some("Olga")),
            ("Answer Olga's question with yes", None),
            ("Reply to Olga that we meet at 9", None),
            ("Answer the phone", None),
            ("What is Olga's question?", None),
        ] {
            assert_eq!(whose_question(request).as_deref(), who, "{request}");
        }
    }

    #[test]
    fn what_could_be_chosen_is_not_what_is_so() {
        let page =
            "Tour of Olga\nPlace: \"fountain\" (none, fountain, station)\nDay: \"8 January\"\nSize (in m): 4";
        let clean = "Tour of Olga\nPlace: fountain\nDay: 8 January\nSize (in m): 4";
        assert_eq!(without_choices(page), clean);
    }

    #[test]
    fn the_head_of_a_table_is_no_line() {
        let rows = ["Guest | Boat | Time", "Olga | Seagull | 09:30"].map(Row::text);
        let sight = Sight::new(rows.to_vec(), vec![]);
        assert_eq!(rows.map(|row| is_head(&sight, &row)), [true, false]);
    }

    #[test]
    fn their_we_is_not_yours() {
        for (question, about) in [
            ("When do we start?", "When does Olga start?"),
            ("Is my tour paid?", "Is Olga's tour paid?"),
            ("Where are we?", "Where is Olga?"),
            ("Which guide leads us?", "Which guide leads Olga?"),
        ] {
            assert_eq!(about_them(question, "Olga"), about);
        }
    }
}
