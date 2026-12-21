//! "Did you mean": a suggestion is made only when exactly one candidate is close.
use std::collections::BTreeSet;

/// A candidate is close when it is this many edits (insert, delete, change one character) from the word, or fewer.
const CLOSE: usize = 2;

/// The note that names the one candidate, when exactly one of the candidates is within edit distance 2 of the word.
pub(crate) fn did_you_mean(word: &str, candidates: &[&str]) -> Option<String> {
    let close: BTreeSet<&str> = candidates
        .iter()
        .copied()
        .filter(|candidate| *candidate != word && edit_distance(word, candidate) <= CLOSE)
        .collect();
    match close.into_iter().collect::<Vec<_>>().as_slice() {
        [only] => Some(format!("Did you mean `{only}`?")),
        _ => None,
    }
}

/// The number of single-character edits between two words (Levenshtein), or more than `CLOSE` when it is clearly larger.
fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len().abs_diff(b.len()) > CLOSE {
        return CLOSE + 1;
    }
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    for (i, left) in a.iter().enumerate() {
        let mut current = vec![i + 1];
        for (j, right) in b.iter().enumerate() {
            let change = previous[j] + usize::from(left != right);
            let insert = current[j] + 1;
            let delete = previous[j + 1] + 1;
            current.push(change.min(insert).min(delete));
        }
        previous = current;
    }
    previous[b.len()]
}
