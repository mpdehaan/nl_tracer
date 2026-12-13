//! Words: which of them tracer knows, and what a misspelled word was meant to
//! be. A word that is English (`dictionary`) is never taken for a typo, so
//! "tallest" and "range" stay as written; an unknown word one edit from
//! exactly one known word is read as that word and reported.

use crate::dictionary;

/// The class of a function word: the small closed words that hold a sentence
/// together or qualify what it says. Content words (things, colors,
/// materials, sizes) have their own tables beside the code that gives them
/// behavior.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordClass {
    /// "a", "the", "this".
    Article,
    /// "it", "its": the last thing named.
    It,
    /// "which", "one": a thing named again ("the red one").
    One,
    /// "they", "these": the last group named.
    They,
    /// "we", "you", "let": the speaker and listener.
    Speaker,
    /// "and", "so": joins without changing meaning.
    Joining,
    /// "or", "but", "if", "where": joins with a condition or choice.
    Contrast,
    /// "then", "there", "also": moves the description along.
    Connective,
    /// "of", "on", "with".
    Preposition,
    /// "will", "could", "should".
    Modal,
    /// "be", "is".
    Being,
    /// "put", "make", "sit", "see": verbs of placing, making and seeing.
    Placing,
    /// "color", "size": the name of a quality.
    Quality,
    /// "piece", "thing": a thing named only by what it is like.
    Generic,
    /// "each", "every", "all".
    Each,
    /// "about", "roughly", "maybe": how sure or exact.
    Hedge,
    /// "very", "slightly": how much.
    Degree,
    /// "not".
    Negation,
    /// "other", "except", "some", "only".
    Quantifier,
    /// "like": resembling something.
    Likeness,
}

/// Every function word and its class. A word is listed once.
const FUNCTION_WORDS: &[(&[&str], WordClass)] = &[
    (
        &["a", "an", "the", "that", "this", "another"],
        WordClass::Article,
    ),
    (&["it", "its"], WordClass::It),
    (&["which", "one"], WordClass::One),
    (
        &["they", "them", "their", "these", "those", "ones"],
        WordClass::They,
    ),
    (
        &["we", "i", "you", "us", "me", "our", "let", "please"],
        WordClass::Speaker,
    ),
    (&["and", "so"], WordClass::Joining),
    (
        &["or", "but", "if", "where", "when", "while"],
        WordClass::Contrast,
    ),
    (
        &[
            "then", "next", "there", "here", "also", "finally", "up", "imagine",
        ],
        WordClass::Connective,
    ),
    (
        &[
            "of", "in", "on", "at", "to", "by", "from", "for", "with", "as", "into", "onto", "upon",
        ],
        WordClass::Preposition,
    ),
    (
        &[
            "will", "would", "should", "can", "could", "may", "might", "must", "shall", "want",
        ],
        WordClass::Modal,
    ),
    (&["be", "is"], WordClass::Being),
    (
        &[
            "have", "do", "make", "made", "put", "place", "add", "create", "show", "arrange",
            "form", "hold", "sit", "stand", "rest", "lie", "measure", "shine", "exist", "compose",
            "organize", "see", "seen", "shaped",
        ],
        WordClass::Placing,
    ),
    (&["color", "pattern", "size"], WordClass::Quality),
    (
        &[
            "piece", "thing", "object", "part", "shape", "unit", "section",
        ],
        WordClass::Generic,
    ),
    (&["each", "every", "all"], WordClass::Each),
    (
        &[
            "about",
            "approximately",
            "roughly",
            "around",
            "exactly",
            "just",
            "maybe",
            "perhaps",
            "almost",
            "nearly",
            "probably",
            "kinda",
            "sorta",
        ],
        WordClass::Hedge,
    ),
    (
        &[
            "very",
            "really",
            "right",
            "slightly",
            "quite",
            "somewhat",
            "fairly",
            "rather",
            "extremely",
        ],
        WordClass::Degree,
    ),
    (&["not"], WordClass::Negation),
    (
        &[
            "whole",
            "entire",
            "other",
            "except",
            "exception",
            "different",
            "some",
            "only",
        ],
        WordClass::Quantifier,
    ),
    (&["like"], WordClass::Likeness),
];

impl WordClass {
    /// Whether words of this class qualify what is said (a hedge, "not",
    /// "except"): when nothing uses them yet they are reported, not dropped.
    pub fn qualifies(self) -> bool {
        matches!(
            self,
            WordClass::Hedge
                | WordClass::Degree
                | WordClass::Negation
                | WordClass::Quantifier
                | WordClass::Likeness
        )
    }

    /// Whether a phrasing may step over words of this class between its own
    /// words ("is *about* 2 m", "*the* sphere").
    pub fn can_skip(self) -> bool {
        matches!(
            self,
            WordClass::Article
                | WordClass::Being
                | WordClass::It
                | WordClass::They
                | WordClass::Each
                | WordClass::Hedge
                | WordClass::Degree
                | WordClass::Modal
                | WordClass::Joining
        )
    }

    /// Whether words of this class carry nothing inside a short phrase
    /// ("a box *made of* glass", "*the* red one").
    pub fn is_filler(self) -> bool {
        matches!(
            self,
            WordClass::Article
                | WordClass::Joining
                | WordClass::Being
                | WordClass::It
                | WordClass::Placing
                | WordClass::Preposition
        )
    }

    /// The class in words, for the report.
    pub fn label(self) -> &'static str {
        match self {
            WordClass::Hedge => "a hedge",
            WordClass::Degree => "a degree",
            WordClass::Negation => "a negation",
            WordClass::Quantifier => "a quantifier",
            WordClass::Likeness => "a likeness",
            _ => "a function word",
        }
    }
}

/// The class of a function word as written.
pub fn word_class(w: &str) -> Option<WordClass> {
    FUNCTION_WORDS
        .iter()
        .find(|(words, _)| words.contains(&w))
        .map(|(_, class)| *class)
}

/// The report line for a word that qualifies what is said but changes
/// nothing yet: "'about' (a hedge): noted, not used yet".
pub fn noted(w: &str) -> String {
    let class = word_class(w).map_or("a function word", WordClass::label);
    format!("'{w}' ({class}): noted, not used yet")
}

/// Every function word.
pub fn function_words() -> impl Iterator<Item = &'static str> {
    FUNCTION_WORDS
        .iter()
        .flat_map(|(words, _)| words.iter().copied())
}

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
    fn function_words_have_one_class_each() {
        let words: Vec<&str> = function_words().collect();
        for w in &words {
            assert_eq!(
                words.iter().filter(|x| x == &w).count(),
                1,
                "{w} listed twice"
            );
        }
        assert_eq!(word_class("about"), Some(WordClass::Hedge));
        assert_eq!(word_class("not"), Some(WordClass::Negation));
        assert_eq!(word_class("like"), Some(WordClass::Likeness));
        assert_eq!(word_class("quite"), Some(WordClass::Degree));
        assert_eq!(word_class("nearly"), Some(WordClass::Hedge));
        assert!(word_class("not").is_some_and(WordClass::qualifies));
        assert!(!word_class("the").is_some_and(WordClass::qualifies));
        assert_eq!(word_class("staircase"), None);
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
