//! Noun phrases: where one starts, which words belong to it, and what a word
//! is by its place in it. In "a longer purple block" the words before the
//! noun describe it; in "the top of this piece" the phrase after "of" names
//! the whole the first noun is part of, not a new thing.

use super::words::Token;
use super::{MEMBERS, MIDDLE, ORDINAL, is_look_word};
use tracer_scene::dictionary;
use tracer_scene::lexicon::{self, WordClass};

/// Words that open a phrase naming something already met.
const DEFINITE: &[&str] = &["the", "this", "that", "these", "those", "its", "their"];

/// Words for the top part of a thing: "the top of this piece is an orange
/// block" puts the block on the piece.
pub const TOP_PARTS: &[&str] = &["top", "tread", "lid", "cap", "roof"];

/// A word before a noun that belongs to it: an article, a number, a member
/// word ("each"), "middle", an ordinal, or a describing word, known
/// ("purple") or by its part of speech ("rectangular", "wooden").
pub fn is_modifier(t: &Token) -> bool {
    match t {
        Token::Number(_) => true,
        Token::Word { text, .. } => {
            let w = text.as_str();
            matches!(w, "a" | "an" | "another" | "one")
                || DEFINITE.contains(&w)
                || MEMBERS.contains(&w)
                || MIDDLE.contains(&w)
                || ORDINAL.contains(&w)
                || is_look_word(w)
                || is_unknown_describer(w)
        }
        _ => false,
    }
}

/// A describing word tracer gives no meaning to yet ("wooden"): it belongs
/// to the noun after it, and is reported.
pub fn is_unknown_describer(w: &str) -> bool {
    lexicon::word_class(w).is_none()
        && !is_look_word(w)
        && !super::is_word(w)
        && dictionary::can_describe(w)
}

/// Whether the phrase starting at `start` names a whole that the noun before
/// "of" is part of: "the top *of this piece*", "the base of *the second
/// piece*". It must open with a definite word; "a grid of spheres" and "the
/// width of two cubes" are not wholes.
pub fn is_whole(tokens: &[Token], start: usize) -> bool {
    start >= 2
        && start < tokens.len()
        && tokens[start - 1].text() == Some("of")
        && tokens[start].text().is_some_and(|w| DEFINITE.contains(&w))
        && is_noun_before_of(tokens, start - 2)
}

/// Whether the word at `i`, before "of", can name a thing: not a grammar
/// word, though a generic noun ("piece", "unit") counts.
pub fn is_noun_before_of(tokens: &[Token], i: usize) -> bool {
    tokens[i]
        .text()
        .is_some_and(|w| lexicon::word_class(w).is_none_or(|c| c == WordClass::Generic))
}

/// Whether the word at `i` is a top part with its whole after it: "the
/// *top* of this piece".
pub fn is_top_part(tokens: &[Token], i: usize) -> bool {
    tokens[i].text().is_some_and(|w| TOP_PARTS.contains(&w)) && is_whole(tokens, i + 2)
}

/// Whether an unread word names a physical thing tracer has no word for:
/// a noun for a thing (by the dictionary), standing where a noun stands. A
/// word right before a noun describes it ("a *longer* purple block"), and a
/// describing word with no article before it is not a thing ("turned
/// *upright*").
pub fn is_unknown_thing(tokens: &[Token], i: usize, is_noun: impl Fn(usize) -> bool) -> bool {
    let Some(w) = tokens[i].text() else {
        return false;
    };
    let after_article = i > 0
        && tokens[i - 1]
            .text()
            .is_some_and(|a| lexicon::word_class(a) == Some(WordClass::Article));
    !super::is_word(w)
        && dictionary::is_thing(w)
        && !(i + 1 < tokens.len() && is_noun(i + 1))
        && (after_article || !dictionary::can_describe(w))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prose::words::sentences;

    fn tokens(text: &str) -> Vec<Token> {
        sentences(text, &|_| false).0.remove(0).tokens
    }

    #[test]
    fn a_phrase_after_of_is_a_whole_only_when_definite() {
        let t = tokens("the top of this piece");
        assert!(is_whole(&t, 3));
        assert!(is_top_part(&t, 1));
        let t = tokens("the second piece of the stair");
        assert!(is_whole(&t, 4));
        let t = tokens("a grid of spheres");
        assert!(!is_whole(&t, 3));
        let t = tokens("the width of two cubes");
        assert!(!is_whole(&t, 3));
        // A part word at the end of a sentence has no whole.
        let t = tokens("on its top");
        assert!(!is_top_part(&t, 2));
    }

    #[test]
    fn describing_words_belong_to_the_noun_after_them() {
        let t = tokens("a longer rectangular block");
        assert!(is_modifier(&t[1]) && is_modifier(&t[2]));
    }

    #[test]
    fn a_thing_word_is_a_thing_only_where_a_noun_stands() {
        let t = tokens("a kid turned upright with a longer block");
        let noun = |i: usize| t[i].text() == Some("block");
        assert!(is_unknown_thing(&t, 1, noun));
        assert!(!is_unknown_thing(&t, 3, noun));
        assert!(!is_unknown_thing(&t, 6, noun));
    }
}
