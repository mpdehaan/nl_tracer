//! English as a dictionary knows it: whether a word is English at all, whether
//! it names a physical thing, and what broader kinds it belongs to. Read from
//! an index built from Open English WordNet 2026 (CC BY 4.0) by
//! `development/scripts/wordnet_index.py`; see `CREDITS.md`.
//!
//! The index holds base forms ("stair", "tall"), so a word is looked up as
//! written and then with its plain endings taken off, by WordNet's own rules
//! ("tallest" → "tall", "boxes" → "box", "stacked" → "stack").

use std::collections::HashMap;
use std::sync::LazyLock;

const INDEX: &str = include_str!("../data/wordnet/index.txt");

/// Noun classes (WordNet's lexicographer files) of things that can be drawn.
const PHYSICAL: &[&str] = &[
    "artifact",
    "object",
    "animal",
    "plant",
    "body",
    "food",
    "person",
    "substance",
];

/// Endings, what replaces them, and the parts of speech the base must have
/// (WordNet's rules: "-ing" makes verbs, "-est" adjectives), with doubled
/// final consonants undone ("biggest", "stopped").
const ENDINGS: &[(&str, &str, &str)] = &[
    ("ies", "y", "nv"),
    ("ses", "s", "nv"),
    ("xes", "x", "nv"),
    ("zes", "z", "nv"),
    ("ches", "ch", "nv"),
    ("shes", "sh", "nv"),
    ("men", "man", "n"),
    ("es", "e", "v"),
    ("es", "", "v"),
    ("s", "", "nv"),
    ("ed", "e", "v"),
    ("ed", "", "v"),
    ("ing", "e", "v"),
    ("ing", "", "v"),
    ("est", "e", "as"),
    ("est", "", "as"),
    ("er", "e", "as"),
    ("er", "", "as"),
];

/// One word of the index.
struct Entry {
    /// Parts of speech: n, v, a (adjective), s (satellite adjective), r.
    parts: &'static str,
    /// Noun classes of its noun senses ("artifact", "shape").
    classes: Vec<&'static str>,
    /// Its noun senses, most common first, as indexes into `Index::kinds`.
    senses: Vec<usize>,
}

/// One noun sense: a word naming it and its broader kind.
struct Kind {
    head: &'static str,
    parent: Option<usize>,
}

struct Index {
    words: HashMap<&'static str, Entry>,
    kinds: Vec<Kind>,
}

static DICTIONARY: LazyLock<Index> = LazyLock::new(|| {
    let mut words = HashMap::new();
    let mut kinds = Vec::new();
    for line in INDEX.lines().filter(|l| !l.starts_with('#')) {
        let fields: Vec<&str> = line.split('\t').collect();
        match fields.as_slice() {
            ["K", _, head, parent] => kinds.push(Kind {
                head,
                parent: parent.parse().ok(),
            }),
            ["W", word, parts, classes, senses] => {
                let list = |s: &'static str| s.split(',').filter(|c| *c != "-");
                words.insert(
                    *word,
                    Entry {
                        parts,
                        classes: list(classes).collect(),
                        senses: list(senses).filter_map(|s| s.parse().ok()).collect(),
                    },
                );
            }
            _ => {}
        }
    }
    Index { words, kinds }
});

/// The dictionary's entry for a word as written or, failing that, for its
/// base form.
fn entry(word: &str) -> Option<&'static Entry> {
    let words = &DICTIONARY.words;
    if let Some(e) = words.get(word) {
        return Some(e);
    }
    let as_part = |base: &str, parts: &str| {
        words
            .get(base)
            .filter(|e| e.parts.chars().any(|p| parts.contains(p)))
    };
    for (ending, replacement, parts) in ENDINGS {
        let Some(stem) = word.strip_suffix(ending).filter(|s| s.len() >= 2) else {
            continue;
        };
        if let Some(e) = as_part(&format!("{stem}{replacement}"), parts) {
            return Some(e);
        }
        // "biggest" → "bigg" → "big".
        let mut chars = stem.chars().rev();
        if replacement.is_empty()
            && chars.next() == chars.next()
            && let Some(e) = as_part(&stem[..stem.len() - 1], parts)
        {
            return Some(e);
        }
    }
    None
}

/// Whether a word is English (in any of its forms).
pub fn is_english(word: &str) -> bool {
    entry(word).is_some()
}

/// Whether a word names a physical thing in its most common noun sense
/// ("staircase", "kid", "camper"; not "range", whose first sense is an
/// extent, nor "level"). The index lists classes in sense order.
pub fn is_thing(word: &str) -> bool {
    entry(word).is_some_and(|e| e.classes.first().is_some_and(|c| PHYSICAL.contains(c)))
}

/// Whether a word is only ever a noun or verb, never describing: "point",
/// "grid", "layer" (not "square" or "upright").
pub fn is_plain_noun(word: &str) -> bool {
    entry(word).is_some_and(|e| e.parts.contains('n') && !e.parts.contains(['a', 's', 'r']))
}

/// Whether a word can describe something: it can be an adjective or an
/// adverb ("rectangular", "wooden", "longer", "upright").
pub fn can_describe(word: &str) -> bool {
    entry(word).is_some_and(|e| e.parts.contains(['a', 's', 'r']))
}

/// The broader kinds of a word's most common noun sense, nearest first
/// ("staircase" → "way", "artifact", "whole", …).
pub fn kinds(word: &str) -> Vec<&'static str> {
    let index = &*DICTIONARY;
    let mut out = Vec::new();
    let mut at = entry(word)
        .and_then(|e| e.senses.first().copied())
        .and_then(|s| index.kinds[s].parent);
    while let Some(k) = at {
        out.push(index.kinds[k].head);
        at = index.kinds[k].parent;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_words_in_any_form_are_english() {
        for w in [
            "thing",
            "tallest",
            "range",
            "call",
            "staircase",
            "boxes",
            "stacked",
            "biggest",
        ] {
            assert!(is_english(w), "{w}");
        }
        for w in ["talles", "blorf", "xqzt"] {
            assert!(!is_english(w), "{w}");
        }
    }

    #[test]
    fn nouns_for_physical_things_are_things() {
        for w in ["staircase", "kid", "camper", "mailbox", "chairs"] {
            assert!(is_thing(w), "{w}");
        }
        for w in [
            "tallest",
            "quickly",
            "happiness",
            "range",
            "goes",
            "level",
            "bottom",
        ] {
            assert!(!is_thing(w), "{w}");
        }
    }

    #[test]
    fn describing_words_are_known_by_part_of_speech() {
        for w in ["rectangular", "wooden", "longer", "upright", "square"] {
            assert!(can_describe(w), "{w}");
        }
        for w in ["kid", "mailbox", "staircase", "blorf"] {
            assert!(!can_describe(w), "{w}");
        }
        assert!(is_plain_noun("point") && is_plain_noun("layer"));
        assert!(!is_plain_noun("square") && !is_plain_noun("blorf"));
    }

    #[test]
    fn a_thing_has_broader_kinds() {
        let k = kinds("staircase");
        assert!(k.contains(&"artifact"), "{k:?}");
        assert!(
            kinds("dog")
                .iter()
                .any(|k| *k == "animal" || *k == "canine"),
            "{:?}",
            kinds("dog")
        );
    }
}
