//! Names and words with a slip in them: "burk" for "burak", "lambalar" for "lambaalr", "mesage" for "message".

/// How many slips there are between these words, if `said` can be `meant` with a slip or two. 0 if they are the same.
/// Both are in small letters. Short words have too many others that are almost the same.
pub fn slips(said: &str, meant: &str) -> Option<usize> {
    let (a, b): (Vec<char>, Vec<char>) = (said.chars().collect(), meant.chars().collect());
    let most = match a.len().max(b.len()) {
        0..=3 => 0,
        4..=7 => 1,
        _ => 2,
    };
    // Hardly anyone gets the first letter wrong, except by swapping it with the second.
    let begins = match (&a[..], &b[..]) {
        ([a, ..], [b, ..]) if a == b => true,
        ([a, second, ..], [b, other, ..]) => a == other && second == b,
        _ => false,
    };
    Some(distance(&a, &b)).filter(|slips| begins && *slips <= most)
}

/// How many letters are wrong, missing, too many, or swapped with the next one.
pub(crate) fn distance(a: &[char], b: &[char]) -> usize {
    let mut rows = vec![vec![0; b.len() + 1]; a.len() + 1];
    for i in 0..=a.len() {
        for j in 0..=b.len() {
            rows[i][j] = if i == 0 || j == 0 {
                i + j
            } else {
                let wrong = rows[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
                let other = 1 + rows[i - 1][j].min(rows[i][j - 1]);
                let is_swap = i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1];
                let swapped = if is_swap {
                    1 + rows[i - 2][j - 2]
                } else {
                    usize::MAX
                };
                wrong.min(other).min(swapped)
            };
        }
    }
    rows[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_was_meant() {
        for (said, meant, slips_in_it) in [
            ("burak", "burak", 0),
            ("burk", "burak", 1),
            ("buark", "burak", 1),
            ("ubrak", "burak", 1),
            ("burakk", "burak", 1),
            ("buraj", "burak", 1),
            ("lambalar", "lambaalr", 1),
            ("ozn", "ozan", 1),
            ("instargm", "instagram", 2),
        ] {
            assert_eq!(slips(said, meant), Some(slips_in_it), "{said} for {meant}");
        }
    }

    #[test]
    fn other_words_are_no_slips() {
        for (said, other) in [
            ("ali", "alp"),
            ("can", "cem"),
            ("lea", "leo"),
            ("burk", "murk"),
            ("yildiz", "yilmaz"),
            ("ozan", "burak"),
            ("", "a"),
            ("a", ""),
        ] {
            assert_eq!(slips(said, other), None, "{said} for {other}");
        }
    }
}
