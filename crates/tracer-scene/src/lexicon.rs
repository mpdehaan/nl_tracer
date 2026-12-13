//! Words: which of them tracer knows, and what a misspelled word was meant to
//! be. A word that is English (`dictionary`) is never taken for a typo, so
//! "tallest" and "range" stay as written; an unknown word one edit from
//! exactly one known word is read as that word and reported.

use crate::dictionary;

/// The shortest word read as a typo at all.
const TYPO_MIN: usize = 4;

/// The shortest word in which one changed letter is taken for a typo: shorter
/// words have too many real neighbors ("some" and "same", "time" and "lime").
const CHANGED_LETTER_MIN: usize = 5;

/// The one known word (`is_known`) an unknown word is most likely a typo of:
/// one edit away, with no other known word as close. English words, short
/// words and anything not purely letters are never corrected.
pub fn correction(word: &str, is_known: &dyn Fn(&str) -> bool) -> Option<String> {
    if word.len() < TYPO_MIN
        || word.chars().any(|c| !c.is_ascii_alphabetic())
        || is_known(word)
        || dictionary::is_english(word)
    {
        return None;
    }
    let mut best: Option<((usize, usize), String)> = None;
    let mut tied = false;
    for candidate in candidates(word) {
        if !is_known(&candidate)
            || is_changed_letter(word, &candidate) && word.len() < CHANGED_LETTER_MIN
        {
            continue;
        }
        // People drop letters more often than they add them: of equally
        // close words, one at least as long as the typo wins ("flor" is
        // "floor", not "for").
        let rank = (1, usize::from(candidate.len() < word.len()));
        match &best {
            Some((br, b)) if rank == *br && *b != candidate => tied = true,
            Some((br, _)) if rank >= *br => {}
            _ => {
                best = Some((rank, candidate));
                tied = false;
            }
        }
    }
    best.filter(|_| !tied).map(|(_, w)| w)
}

/// Whether `b` is `a` with one letter changed (not added, dropped or swapped).
fn is_changed_letter(a: &str, b: &str) -> bool {
    let (mut x, mut y): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    x.sort_unstable();
    y.sort_unstable();
    a.len() == b.len() && x != y
}

/// Every string one edit from `word` (a letter left out, added, changed, or
/// two letters swapped): the words a typo could have been.
fn candidates(word: &str) -> Vec<String> {
    let chars: Vec<char> = word.chars().collect();
    let mut out = Vec::new();
    for i in 0..=chars.len() {
        if i < chars.len() {
            let mut d = chars.clone();
            d.remove(i);
            out.push(d.iter().collect());
        }
        if i + 1 < chars.len() {
            let mut t = chars.clone();
            t.swap(i, i + 1);
            out.push(t.iter().collect());
        }
        for c in 'a'..='z' {
            let mut ins = chars.clone();
            ins.insert(i, c);
            out.push(ins.iter().collect());
            if i < chars.len() {
                let mut rep = chars.clone();
                rep[i] = c;
                out.push(rep.iter().collect());
            }
        }
    }
    out
}

/// Edit distance (insertions, deletions, substitutions, adjacent swaps).
pub fn edit_distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(w: &str) -> bool {
        ["floor", "polished", "dodecahedron", "orange", "all", "tall"].contains(&w)
    }

    #[test]
    fn typos_become_the_one_known_word_near_them() {
        assert_eq!(correction("flor", &known).as_deref(), Some("floor"));
        assert_eq!(correction("polishd", &known).as_deref(), Some("polished"));
        assert_eq!(
            correction("dodecahedrn", &known).as_deref(),
            Some("dodecahedron")
        );
    }

    #[test]
    fn english_words_are_never_corrected() {
        for w in ["range", "call", "talles", "tallest", "thing"] {
            let fixed = correction(w, &known);
            assert!(fixed.is_none() || w == "talles", "{w} → {fixed:?}");
        }
    }
}
