//! The wishlist: what one or more scene files asked for that the system
//! couldn't do, gathered into a plain-language enhancement request. Hand it
//! to a person or to Claude to grow the vocabulary.

use crate::report::{Kind, Report};
use std::collections::BTreeMap;
use std::fmt::Write;

/// One scene file's results.
pub struct FileResult<'a> {
    pub name: &'a str,
    pub report: &'a Report,
    /// Prose the language layer skipped: (where, text).
    pub prose: &'a [(String, String)],
}

#[derive(Default)]
struct Item {
    /// "file: location" for each place it came up.
    places: Vec<String>,
    /// Extra detail, such as "did you mean …".
    note: String,
}

/// The first `'quoted'` word in a message.
fn quoted(message: &str) -> Option<&str> {
    let start = message.find('\'')? + 1;
    let len = message[start..].find('\'')?;
    Some(&message[start..start + len])
}

fn add(map: &mut BTreeMap<String, Item>, key: String, place: String, note: &str) {
    let item = map.entry(key).or_default();
    item.places.push(place);
    if item.note.is_empty() {
        item.note = note.to_string();
    }
}

fn section(out: &mut String, title: &str, intro: &str, map: &BTreeMap<String, Item>) {
    if map.is_empty() {
        return;
    }
    let mut items: Vec<(&String, &Item)> = map.iter().collect();
    items.sort_by(|a, b| b.1.places.len().cmp(&a.1.places.len()).then(a.0.cmp(b.0)));
    let _ = writeln!(out, "## {title}\n\n{intro}\n");
    for (key, item) in items {
        let n = item.places.len();
        let shown: Vec<&str> = item.places.iter().take(3).map(String::as_str).collect();
        let more = if n > 3 {
            format!(" and {} more", n - 3)
        } else {
            String::new()
        };
        let note = if item.note.is_empty() {
            String::new()
        } else {
            format!(" ({})", item.note)
        };
        let _ = writeln!(out, "- **{key}**{note}: {n}× ({}{more})", shown.join("; "));
    }
    out.push('\n');
}

pub fn wishlist(files: &[FileResult]) -> String {
    let mut unknown_words = BTreeMap::new();
    let mut unknown_keys = BTreeMap::new();
    let mut nouns = BTreeMap::new();
    let mut not_yet = BTreeMap::new();
    let mut typos = BTreeMap::new();
    let mut prose_words = 0;
    let mut prose_samples = Vec::new();

    for f in files {
        for e in &f.report.entries {
            let place = format!("{}: {}", f.name, e.at);
            match e.kind {
                Kind::Unknown => {
                    let word = quoted(&e.message).unwrap_or(&e.message).to_string();
                    let hint = e.message.find("did you mean").map_or("", |i| {
                        let rest = &e.message[i..];
                        &rest[..rest.find('?').map_or(rest.len(), |j| j + 1)]
                    });
                    if e.message.contains("is not a") || e.message.starts_with("no ") {
                        add(
                            &mut unknown_keys,
                            word,
                            place,
                            e.message.split(" (did").next().unwrap_or(""),
                        );
                    } else {
                        add(&mut unknown_words, word, place, hint);
                    }
                }
                Kind::Placeholder => {
                    if let Some(n) = quoted(&e.message) {
                        add(&mut nouns, n.to_string(), place, "");
                    }
                }
                Kind::NotYet => {
                    add(&mut not_yet, e.message.clone(), place, "");
                }
                Kind::Warning if e.message.starts_with("read '") => {
                    add(&mut typos, e.message.clone(), place, "");
                }
                _ => {}
            }
        }
        for (at, text) in f.prose {
            prose_words += text.split_whitespace().count();
            if prose_samples.len() < 6 {
                let short: String = text
                    .split_whitespace()
                    .take(30)
                    .collect::<Vec<_>>()
                    .join(" ");
                prose_samples.push(format!("{}: {at}: \"{short}…\"", f.name));
            }
        }
    }

    let mut out = String::new();
    let _ = writeln!(out, "# tracer wishlist\n");
    let names: Vec<&str> = files.iter().map(|f| f.name).collect();
    let _ = writeln!(out, "Scenes read: {}\n", names.join(", "));
    if unknown_words.is_empty()
        && unknown_keys.is_empty()
        && nouns.is_empty()
        && not_yet.is_empty()
        && prose_words == 0
    {
        out.push_str("Everything in these scenes was understood. Nothing to ask for.\n");
        return out;
    }
    section(
        &mut out,
        "Things to model",
        "Nouns drawn as pink placeholder boxes. Each needs a concept: parts, proportions, default materials.",
        &nouns,
    );
    section(
        &mut out,
        "Words not understood",
        "Adjectives and other words in descriptions. Some may be synonyms of known words; some need new behavior.",
        &unknown_words,
    );
    section(
        &mut out,
        "Settings not understood",
        "Keys that aren't part of the file format, or names that point at nothing.",
        &unknown_keys,
    );
    section(
        &mut out,
        "Understood but not built yet",
        "Recognized, waiting on a milestone.",
        &not_yet,
    );
    section(
        &mut out,
        "Typos auto-corrected",
        "Check these were read as meant.",
        &typos,
    );
    if prose_words > 0 {
        let _ = writeln!(
            out,
            "## Sentences not understood\n\n{prose_words} words of prose were not understood. Samples:\n"
        );
        for s in &prose_samples {
            let _ = writeln!(out, "- {s}");
        }
        out.push('\n');
    }
    out.push_str(
        "## Request\n\n\
         Please extend tracer's vocabulary to cover the items above, following the project's \
         CLAUDE.md growth loop: lexicon data for synonyms and names, Rust code for new behavior, \
         a test for each new word or phrase (input text → expected interpretation), and \
         re-rendered examples. Ask before guessing what an ambiguous word should mean. \
         Things that need research first (DESIGN.md §5a) should get a short research note \
         before code.\n",
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::Node;
    use crate::world::World;

    fn load<'a>(entries: impl IntoIterator<Item = (&'a str, Node)>) -> (World, Report) {
        crate::load::load(&Node::map(entries).to_yaml()).unwrap()
    }

    #[test]
    fn gathers_and_counts_across_files() {
        let (_, ra) = load([(
            "objects",
            Node::List(vec!["a weathered teak bench".into(), "a teak table".into()]),
        )]);
        // Prose not understood comes from compiling; here, as it would arrive.
        let unread = [("scene".to_string(), "a boy waves".to_string())];
        let (_, rb) = load([(
            "objects",
            Node::List(vec![Node::map([
                ("name", "x".into()),
                ("is", "sphere".into()),
                ("sparkle", 3.0.into()),
            ])]),
        )]);
        let text = wishlist(&[
            FileResult {
                name: "a.yml",
                report: &ra,
                prose: &unread,
            },
            FileResult {
                name: "b.yml",
                report: &rb,
                prose: &[],
            },
        ]);
        assert!(
            text.contains("- **teak** (did you mean 'teal'?): 2×"),
            "{text}"
        );
        assert!(text.contains("- **bench**: 1×"));
        assert!(text.contains("- **table**: 1×"));
        assert!(text.contains("**sparkle**"));
        assert!(text.contains("3 words of prose"));
        assert!(text.contains("## Request"));
    }

    #[test]
    fn nothing_to_ask_for() {
        let (_, r) = load([
            ("objects", Node::List(vec!["red sphere".into()])),
            ("sky", "clear".into()),
            ("ground", "matte green".into()),
        ]);
        let text = wishlist(&[FileResult {
            name: "ok.yml",
            report: &r,
            prose: &[],
        }]);
        assert!(text.contains("Nothing to ask for"), "{text}");
    }
}
