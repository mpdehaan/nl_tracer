//! The words of prose, made comparable: sentences split into tokens, numbers
//! read in every form people write them ("5x5", "five-by-five",
//! "twenty-five", "1/3", "50%"), contractions opened, British spellings and
//! typos made into known words, and every word reduced to its stem (Snowball,
//! with irregular verbs first), so tense and voice stop mattering: "sits",
//! "sat" and "sitting" all compare as "sit".

use rust_stemmers::{Algorithm, Stemmer};
use std::sync::LazyLock;
use tracer_scene::units;

#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    /// A word as written (lowercase) and its stem.
    Word {
        text: String,
        stem: String,
    },
    Number(f64),
    /// "(3, 0.5, 0)" or "(2, 1)".
    Point(Vec<f64>),
    /// A comma or colon: where one phrase may end and another start.
    Comma,
}

impl Token {
    pub fn stem(&self) -> Option<&str> {
        match self {
            Token::Word { stem, .. } => Some(stem),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Token::Word { text, .. } => Some(text),
            _ => None,
        }
    }

    pub fn word(text: &str) -> Token {
        Token::Word {
            text: text.to_string(),
            stem: stem(text),
        }
    }
}

/// One sentence: its words as written and its tokens.
pub struct Sentence {
    pub text: String,
    pub tokens: Vec<Token>,
}

/// Forms of irregular verbs and the word they compare as.
const IRREGULAR: &[(&str, &str)] = &[
    ("is", "be"),
    ("are", "be"),
    ("am", "be"),
    ("was", "be"),
    ("were", "be"),
    ("been", "be"),
    ("being", "be"),
    ("sat", "sit"),
    ("stood", "stand"),
    ("held", "hold"),
    ("made", "make"),
    ("lay", "lie"),
    ("laid", "lie"),
    ("lain", "lie"),
    ("hung", "hang"),
    ("shone", "shine"),
    ("saw", "see"),
    ("seen", "see"),
    ("has", "have"),
    ("had", "have"),
    ("does", "do"),
    ("did", "do"),
    ("done", "do"),
    ("built", "build"),
    ("put", "put"),
    ("set", "set"),
    ("others", "other"),
    ("ones", "one"),
];

/// British spellings and the American ones the vocabulary uses.
const SPELLINGS: &[(&str, &str)] = &[
    ("centre", "center"),
    ("colour", "color"),
    ("metre", "meter"),
    ("grey", "gray"),
];

/// Contractions, opened: "there's" → "there is".
const CONTRACTIONS: &[(&str, &str)] = &[
    ("n't", " not"),
    ("'re", " are"),
    ("'ll", " will"),
    ("'ve", " have"),
    ("'d", " would"),
    ("'m", " am"),
];

static STEMMER: LazyLock<Stemmer> = LazyLock::new(|| Stemmer::create(Algorithm::English));

/// The stem a word compares as.
pub fn stem(word: &str) -> String {
    match IRREGULAR.iter().find(|(form, _)| *form == word) {
        Some((_, base)) => base.to_string(),
        None => STEMMER.stem(word).into_owned(),
    }
}

/// Splits `text` into sentences. Sentences end at . ! ? ; and at a line that
/// starts a list ("- " or "* "). `known` says whether a word is in the
/// vocabulary in any form; an unknown word one or two edits from exactly one
/// word of the vocabulary as written (`is_word`) is read as that word, and
/// each such reading is returned (as written, read as).
pub fn sentences(
    text: &str,
    known: &dyn Fn(&str) -> bool,
    is_word: &dyn Fn(&str) -> bool,
) -> (Vec<Sentence>, Vec<(String, String)>) {
    let mut corrections = Vec::new();
    let sentences = split(text)
        .into_iter()
        .filter_map(|raw| {
            let tokens = tokens(&raw, known, is_word, &mut corrections);
            (!tokens.is_empty()).then(|| Sentence {
                text: raw.split_whitespace().collect::<Vec<_>>().join(" "),
                tokens,
            })
        })
        .collect();
    (sentences, corrections)
}

/// The raw text of each sentence.
fn split(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = text.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        let at_line_start = i == 0
            || chars[..i]
                .iter()
                .rev()
                .take_while(|c| **c != '\n')
                .all(|c| c.is_whitespace());
        let bullet = (c == '-' || c == '*') && at_line_start && chars.get(i + 1) == Some(&' ');
        // A full stop inside a number ("0.5") does not end the sentence.
        let decimal = c == '.'
            && chars.get(i + 1).is_some_and(char::is_ascii_digit)
            && i > 0
            && chars[i - 1].is_ascii_digit();
        if bullet || (matches!(c, '.' | '!' | '?' | ';') && !decimal) {
            out.push(std::mem::take(&mut current));
            continue;
        }
        current.push(c);
    }
    out.push(current);
    out.into_iter().filter(|s| !s.trim().is_empty()).collect()
}

fn tokens(
    raw: &str,
    known: &dyn Fn(&str) -> bool,
    is_word: &dyn Fn(&str) -> bool,
    corrections: &mut Vec<(String, String)>,
) -> Vec<Token> {
    let mut out = Vec::new();
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit()
            || (c == '-'
                && chars.get(i + 1).is_some_and(char::is_ascii_digit)
                && !matches!(out.last(), Some(Token::Number(_))))
        {
            let start = i;
            i += 1;
            while i < chars.len()
                && (chars[i].is_ascii_digit()
                    || (chars[i] == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit)))
            {
                i += 1;
            }
            let mut n: f64 = chars[start..i]
                .iter()
                .collect::<String>()
                .parse()
                .unwrap_or(0.0);
            // "1/3": a fraction.
            if chars.get(i) == Some(&'/') && chars.get(i + 1).is_some_and(char::is_ascii_digit) {
                let d_start = i + 1;
                i += 1;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                let d: f64 = chars[d_start..i]
                    .iter()
                    .collect::<String>()
                    .parse()
                    .unwrap_or(1.0);
                if d != 0.0 {
                    n /= d;
                }
            }
            out.push(Token::Number(n));
            // "5x5": a grid's size.
            if matches!(chars.get(i), Some('x' | '×'))
                && chars.get(i + 1).is_some_and(char::is_ascii_digit)
            {
                out.push(Token::word("by"));
                i += 1;
            }
            if chars.get(i) == Some(&'%') {
                out.push(Token::word("percent"));
                i += 1;
            }
            continue;
        }
        if c == '(' {
            if let Some(close) = chars[i..].iter().position(|&ch| ch == ')') {
                let inner: String = chars[i + 1..i + close].iter().collect();
                let values: Option<Vec<f64>> =
                    inner.split(',').map(|v| v.trim().parse().ok()).collect();
                if let Some(v) = values.filter(|v| v.len() == 2 || v.len() == 3) {
                    out.push(Token::Point(v));
                    i += close + 1;
                    continue;
                }
            }
            i += 1;
            continue;
        }
        if c.is_alphabetic() {
            let start = i;
            while i < chars.len()
                && (chars[i].is_alphanumeric() || matches!(chars[i], '\'' | '’' | '-'))
            {
                i += 1;
            }
            let written: String = chars[start..i]
                .iter()
                .collect::<String>()
                .to_lowercase()
                .replace('’', "'");
            for w in open(&written) {
                push_word(&mut out, &w, known, is_word, corrections);
            }
            continue;
        }
        if matches!(c, ',' | ':') {
            out.push(Token::Comma);
        }
        i += 1;
    }
    out
}

/// A written word as the words it stands for: hyphens split ("one-meter"),
/// contractions open ("there's" → "there is"), a possessive drops its "'s".
fn open(written: &str) -> Vec<String> {
    let mut words = Vec::new();
    for part in written.split('-').filter(|p| !p.is_empty()) {
        let mut w = part.to_string();
        for (short, long) in CONTRACTIONS {
            if let Some(stem) = w.strip_suffix(short) {
                w = if *short == "n't" && stem == "ca" {
                    "can not".into()
                } else {
                    format!("{stem}{long}")
                };
                break;
            }
        }
        if let Some(stem) = w.strip_suffix("'s") {
            w = match stem {
                "there" | "it" | "that" | "here" | "what" | "where" | "who" => format!("{stem} is"),
                "let" => "let us".into(),
                _ => stem.to_string(),
            };
        }
        words.extend(
            w.split_whitespace()
                .map(|x| x.trim_matches('\'').to_string()),
        );
    }
    words.retain(|w| !w.is_empty());
    words
}

fn push_word(
    out: &mut Vec<Token>,
    w: &str,
    known: &dyn Fn(&str) -> bool,
    is_word: &dyn Fn(&str) -> bool,
    corrections: &mut Vec<(String, String)>,
) {
    let mut w = w.to_string();
    for (british, american) in SPELLINGS {
        if w.starts_with(british) {
            w = w.replacen(british, american, 1);
        }
    }
    if w == "centred" {
        w = "centered".into();
    }
    if !known(&w)
        && let Some(fixed) = correction(&w, is_word)
    {
        corrections.push((w.clone(), fixed.clone()));
        w = fixed;
    }
    // "twenty five": one number.
    if let Some(n) =
        units::number_word(&w).filter(|_| !matches!(w.as_str(), "a" | "an" | "half" | "one"))
    {
        if let Some(Token::Number(prev)) = out.last_mut()
            && *prev >= 20.0
            && *prev % 10.0 == 0.0
            && n < 10.0
        {
            *prev += n;
            return;
        }
        out.push(Token::Number(n));
        return;
    }
    out.push(Token::word(&w));
}

/// The one known word an unknown word is most likely a typo of: one edit
/// away, with no other known word as close.
fn correction(word: &str, is_word: &dyn Fn(&str) -> bool) -> Option<String> {
    if word.len() < 4 || word.chars().any(|c| !c.is_ascii_alphabetic()) {
        return None;
    }
    let mut best: Option<((usize, usize), String)> = None;
    let mut tied = false;
    for candidate in candidates(word) {
        if !is_word(&candidate) {
            continue;
        }
        let d = tracer_scene::phrase::edit_distance(word, &candidate);
        if d != 1 || is_changed_letter(word, &candidate) && word.len() < CHANGED_LETTER_MIN {
            continue;
        }
        // People drop letters more often than they add them: of equally
        // close words, one at least as long as the typo wins ("flor" is
        // "floor", not "for").
        let rank = (d, usize::from(candidate.len() < word.len()));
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

/// The shortest word in which one changed letter is taken for a typo: shorter
/// words have too many real neighbors ("some" and "same", "time" and "lime").
const CHANGED_LETTER_MIN: usize = 5;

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

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Vec<Vec<Token>> {
        let known =
            |w: &str| ["spheres", "across", "floor", "checkerboard", "centered"].contains(&w);
        sentences(text, &known, &known)
            .0
            .into_iter()
            .map(|s| s.tokens)
            .collect()
    }

    #[test]
    fn numbers_in_every_written_form() {
        let s = read(
            "A 5x5 grid, twenty-five balls, 1/4 of them, 50% larger, at (3, 0.5, 0). Each 0.4 m wide.",
        );
        let numbers: Vec<f64> = s[0]
            .iter()
            .filter_map(|t| {
                if let Token::Number(n) = t {
                    Some(*n)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(numbers, [5.0, 5.0, 25.0, 0.25, 50.0]);
        assert!(s[0].contains(&Token::Point(vec![3.0, 0.5, 0.0])));
        assert!(s[0].contains(&Token::word("percent")));
        assert_eq!(s[1][1], Token::Number(0.4));
    }

    #[test]
    fn tense_and_voice_compare_alike() {
        assert_eq!(stem("sits"), stem("sat"));
        assert_eq!(stem("sitting"), "sit");
        assert_eq!(stem("was"), stem("are"));
        assert_eq!(stem("centered"), stem("centering"));
        assert_eq!(stem("spheres"), stem("sphere"));
    }

    #[test]
    fn contractions_hyphens_and_british_spellings() {
        let s = read("There's a one-meter cube, centred, colourful.");
        let words: Vec<&str> = s[0].iter().filter_map(Token::text).collect();
        assert_eq!(
            words,
            [
                "there", "is", "a", "one", "meter", "cube", "centered", "colorful"
            ]
        );
        assert_eq!(s[0][3], Token::word("one"));
    }

    #[test]
    fn typos_become_the_one_close_known_word() {
        let known = |w: &str| ["spheres", "across", "floor", "checkerboard"].contains(&w);
        let (s, fixed) = sentences(
            "Five spheers accross a flor like a checkerbord.",
            &known,
            &known,
        );
        let words: Vec<&str> = s[0].tokens.iter().filter_map(Token::text).collect();
        assert_eq!(
            words,
            [
                "spheres",
                "across",
                "a",
                "floor",
                "like",
                "a",
                "checkerboard"
            ]
        );
        assert_eq!(fixed.len(), 4);
    }

    #[test]
    fn a_word_is_only_corrected_into_a_real_word() {
        // "may" is known, but "maybe" must not become a stem-alike like "maye".
        let known = |w: &str| stem(w) == "may";
        let (_, fixed) = sentences("maybe vertically", &known, &|w| w == "may");
        assert!(fixed.is_empty(), "{fixed:?}");
    }

    #[test]
    fn list_lines_are_sentences() {
        let s = read("- floor: white\n- spheres: 5 by 5 grid");
        assert_eq!(s.len(), 2);
        assert!(s[0].contains(&Token::Comma));
    }
}
