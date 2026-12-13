//! Reading prose: sentences become the same object, camera and ground
//! descriptions that exact keys give, so prose and keys can never mean
//! different things. Whatever a sentence says that is not understood goes in
//! the report with the words themselves.
//!
//! Reading works on meaning, not sentence shapes, so word order, tense, voice
//! and wordiness do not matter:
//! 1. words (`words`): tokens, numbers, typos, stems;
//! 2. facts (`patterns`): phrasings of sizes, places, grids, colors, cells,
//!    scales and the camera, found anywhere in a sentence;
//! 3. mentions: the things a sentence names ("a glass cube", "the spheres",
//!    "the middle one", "it"), each resolved to a thing already met or a new
//!    one;
//! 4. each fact, and each describing word left over ("gold"), attaches to
//!    the thing it belongs to: camera facts to the camera, grid facts to a
//!    group, the rest to the nearest thing named before it.

mod noun_phrase;
mod patterns;
mod size;
mod words;

use patterns::{Amount, Cell, Fact, Found, Gap, Named, Place, Target};
use size::Extent;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use tracer_scene::Understanding;
use tracer_scene::color;
use tracer_scene::lexicon::{self, WordClass};
use tracer_scene::load::TYPICAL_SIZE;
use tracer_scene::phrase::{self, ShapeWord};
use tracer_scene::relation::{Beside, Side};
use tracer_scene::report::{Kind, Report};
use tracer_scene::scene_file::{At, Camera, CellChange as CellKeys, Grid, Look, Object, Size};
use words::Token;

/// The grid guessed when no count is given (an odd count, so it has a middle).
const GUESSED_GRID: (usize, usize) = (5, 5);

/// What prose said, as exact keys.
#[derive(Debug, Default)]
pub struct Reading {
    /// Objects: where each was said (for the report) and its exact keys.
    pub objects: Vec<(String, Object)>,
    pub camera: Option<Camera>,
    /// The floor, as a phrase.
    pub ground: Option<String>,
    /// Sentences that were not understood at all: (where, text).
    pub unread: Vec<(String, String)>,
}

/// Each function word's class by its stem, so "sits" and "placed" are
/// classed like "sit" and "place".
static CLASS_BY_STEM: LazyLock<HashMap<String, WordClass>> = LazyLock::new(|| {
    lexicon::function_words()
        .filter_map(|w| Some((words::stem(w), lexicon::word_class(w)?)))
        .collect()
});

/// The class of a word token, as written or by its stem.
fn class_of(t: &Token) -> Option<WordClass> {
    let Token::Word { text, stem } = t else {
        return None;
    };
    lexicon::word_class(text).or_else(|| CLASS_BY_STEM.get(stem).copied())
}

/// Words that name the camera.
const CAMERA: &[&str] = &["camera", "view", "viewer"];

/// Words for a group laid out in rows and columns.
const GROUP: &[&str] = &["grid", "array", "lattice"];

/// Shape words that name a group's outline right after its rows and columns:
/// "a five by five square".
const OUTLINE: &[&str] = &["square", "rectangle"];

/// Words that pick members of a group: "each sphere", "neighboring spheres".
const MEMBERS: &[&str] = &[
    "each",
    "every",
    "all",
    "neighboring",
    "neighbouring",
    "adjacent",
];

/// Words that pick the middle member: "the middle one", "the center sphere".
const MIDDLE: &[&str] = &["middle", "center", "central"];

/// Words that pick one of several things in order: "the first step", "the
/// next piece". Each names a thing of its own.
const ORDINAL: &[&str] = &[
    "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth",
    "next", "last", "lowest", "highest", "tallest", "shortest",
];

/// What a mention refers to.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Referent {
    Draft(usize),
    Cell(usize, Cell),
    Camera,
    Ground,
}

/// A thing a sentence names: its tokens and what it refers to.
struct Mention {
    start: usize,
    end: usize,
    referent: Referent,
}

/// A group's layout and the changes to single members.
#[derive(Default)]
struct Group {
    shape: Option<(usize, usize)>,
    count: Option<usize>,
    spacing: Option<f64>,
    colors: Vec<String>,
    cells: Vec<(Cell, CellChange)>,
}

#[derive(Clone, Default)]
struct CellChange {
    words: Vec<String>,
    scale: Option<f64>,
}

/// An object description being built up across sentences.
struct Draft {
    path: String,
    /// The noun, singular, as written ("sphere"); empty for a grid whose
    /// members are not named yet.
    noun: String,
    words: Vec<String>,
    size: Option<f64>,
    at: Option<Place>,
    scale: Option<f64>,
    /// A size given as times another thing's ("50% larger than the gold
    /// sphere"), worked out once everything is read.
    relative: Option<(f64, Referent)>,
    /// Beside another thing, and how far from it.
    beside: Option<(Side, Referent, Option<By>)>,
    /// Resting on another thing.
    on: Option<Referent>,
    /// Where on that thing's top: "front", "back left".
    region: Option<&'static str>,
    /// Its width, height and depth as said.
    extent: Extent,
    /// The ordinal that named it: "first", "next".
    ordinal: Option<String>,
    /// A place in the description waiting for a thing ("the second piece",
    /// "the top of this piece"): the next new thing named fills it.
    is_position: bool,
    /// The sentence it was named in, counted from 0.
    sentence: usize,
    /// Said of every thing of its kind ("all blocks are glossy", "made of
    /// wooden blocks"), not a thing of its own: its words go to each of them.
    every: bool,
    group: Option<Group>,
}

/// The space between things beside each other: meters, or a share of a
/// grid's spacing (the grid's draft), worked out once everything is read.
#[derive(Clone, Copy)]
enum By {
    Length(f64),
    Spacing(f64, usize),
}

impl Draft {
    fn describe(&mut self, word: &str) {
        if !self.words.iter().any(|w| w == word) {
            self.words.push(word.to_string());
        }
    }

    /// Takes in a thing said to be this one: "the lowest step is a red
    /// rectangle", "the second piece … a green rectangle". A name that only
    /// says where ("piece", "top") gives way to the thing's own.
    fn absorb(&mut self, new: Draft) {
        if self.is_position || noun_kind(&self.noun) == NounKind::Generic || self.noun.is_empty() {
            self.noun = new.noun;
        }
        for w in &new.words {
            self.describe(w);
        }
        self.size = self.size.or(new.size);
        self.scale = self.scale.or(new.scale);
        self.extent.merge(new.extent);
        self.group = self.group.take().or(new.group);
        self.every |= new.every;
        self.beside = self.beside.or(new.beside);
        self.on = self.on.or(new.on);
        self.region = self.region.or(new.region);
        self.relative = self.relative.or(new.relative);
        self.is_position = false;
    }

    /// Whether a thing walking along a row can follow it: on the ground,
    /// one thing, and not placed in front of or behind another.
    fn is_in_the_row(&self) -> bool {
        self.on.is_none()
            && !self.every
            && !self.is_position
            && self
                .beside
                .is_none_or(|(side, ..)| matches!(side, Side::Left | Side::Right))
    }
}

#[derive(Default)]
struct CameraDraft {
    position: Option<Place>,
    look_at: Option<Target>,
}

struct Reader<'r> {
    drafts: Vec<Draft>,
    understanding: Understanding,
    camera: Option<CameraDraft>,
    ground: Vec<String>,
    /// The last thing named, for "it".
    focus: Option<Referent>,
    /// The thing last talked about before the sentence being read.
    earlier_focus: Option<Referent>,
    /// Whether the sentence being read lays things out (a grid's shape,
    /// spacing or colors): its plurals are the grid's members.
    grid_said: bool,
    /// The length one unit stands for, when the speaker says.
    unit: Option<f64>,
    /// The sentence being read, counted from 0.
    sentence: usize,
    unread: Vec<(String, String)>,
    r: &'r mut Report,
}

/// Reads the prose `text` found at `at` (such as `scene`).
pub fn read(at: &str, text: &str, understanding: Understanding, r: &mut Report) -> Reading {
    let (sentences, corrections) = words::sentences(text, &is_word);
    for (written, read_as) in corrections {
        r.push(
            Kind::Warning,
            at,
            format!("read \"{written}\" as \"{read_as}\""),
        );
    }
    let mut reader = Reader {
        drafts: Vec::new(),
        understanding,
        camera: None,
        ground: Vec::new(),
        focus: None,
        earlier_focus: None,
        grid_said: false,
        unit: None,
        sentence: 0,
        unread: Vec::new(),
        r,
    };
    for (n, sentence) in sentences.iter().enumerate() {
        let here = format!("{at}, sentence {}", n + 1);
        reader.sentence = n;
        reader.read_sentence(&here, &sentence.text, &sentence.tokens);
    }
    reader.finish()
}

/// Every word tracer's prose reading knows, as written in its tables.
fn vocabulary() -> impl Iterator<Item = &'static str> {
    let tables = [CAMERA, GROUP, OUTLINE, MEMBERS, MIDDLE, ORDINAL];
    phrase::words()
        .chain(lexicon::function_words())
        .chain(tables.into_iter().flatten().copied())
        .chain(patterns::words())
}

/// Every word tracer's prose reading knows, as written and with the plain
/// endings people add ("space", "spaced", "spaces", "spacing"): what a typo
/// may be corrected into. Stems are not words, so they are never offered.
static KNOWN_FORMS: LazyLock<HashSet<String>> = LazyLock::new(|| {
    let mut forms = HashSet::new();
    for w in vocabulary() {
        let root = w.strip_suffix('e').unwrap_or(w);
        for form in [
            w.to_string(),
            format!("{w}s"),
            format!("{w}es"),
            format!("{root}ed"),
            format!("{root}ing"),
        ] {
            forms.insert(form);
        }
    }
    forms
});

/// Whether `w` is a word of the vocabulary as written (see `KNOWN_FORMS`).
fn is_word(w: &str) -> bool {
    KNOWN_FORMS.contains(w)
}

/// A word that says how something looks: a color, material, finish or size.
fn is_look_word(w: &str) -> bool {
    if lexicon::word_class(w).is_some() || words::stem(w) == "be" {
        return false;
    }
    let p = phrase::read(w);
    p.unknown.is_empty() && p.shape.is_none()
}

/// Whether a token carries no meaning of its own: a comma or a function
/// word ("the", "of", "and"). Words that qualify ("about", "not") are noise
/// for matching but are reported when nothing used them.
fn is_noise(t: &Token) -> bool {
    *t == Token::Comma || class_of(t).is_some()
}

impl Reader<'_> {
    fn read_sentence(&mut self, here: &str, text: &str, tokens: &[Token]) {
        self.earlier_focus = self.focus;
        let mut used = vec![false; tokens.len()];
        let mut facts = patterns::find(tokens, &mut used);
        self.grid_said = facts.iter().any(|f| f.fact.is_layout());
        let mut mentions = self.mentions(here, tokens, &mut used, &mut facts);
        self.identify(tokens, &used, &mut mentions);
        if mentions.is_empty() && facts.is_empty() {
            self.r
                .push(Kind::Unknown, here, format!("not understood: \"{text}\""));
            self.unread.push((here.to_string(), text.to_string()));
            return;
        }
        for f in &facts {
            self.attach(here, f, &mentions, tokens, &used);
        }
        self.attach_leftovers(tokens, &mut used, &mentions);
        let in_mention = |i: usize| mentions.iter().any(|m| (m.start..m.end).contains(&i));
        let unused = |i: usize| !used[i] && !in_mention(i);
        for (i, t) in tokens.iter().enumerate() {
            if unused(i) && class_of(t).is_some_and(WordClass::qualifies) {
                let word = t.text().unwrap_or_default();
                let line = format!("{} in \"{text}\"", lexicon::noted(word));
                self.r.push(Kind::NotYet, here, line);
            }
        }
        let is_noun = |j: usize| {
            in_mention(j)
                || tokens[j].text().is_some_and(|w| {
                    tracer_scene::dictionary::is_thing(w)
                        && !tracer_scene::dictionary::can_describe(w)
                })
        };
        let mut things: Vec<&str> = Vec::new();
        for (i, t) in tokens.iter().enumerate() {
            let Some(w) = t.text() else { continue };
            if unused(i)
                && !things.contains(&w)
                && noun_phrase::is_unknown_thing(tokens, i, is_noun)
            {
                things.push(w);
                let line = format!("'{w}': a thing tracer doesn't know yet, in \"{text}\"");
                self.r.push(Kind::Unknown, here, line);
            }
            // A describing word read as part of a noun phrase, with no
            // meaning yet: "wooden blocks".
            if in_mention(i) && noun_phrase::is_unknown_describer(w) {
                let line = format!("not understood: \"{w}\" describing a thing in \"{text}\"");
                self.r.push(Kind::Unknown, here, line);
            }
        }
        for run in leftover_runs(tokens, &used, &mentions) {
            self.r.push(
                Kind::Unknown,
                here,
                format!("not understood: \"{run}\" in \"{text}\""),
            );
        }
    }

    /// The things the sentence names, in order, each resolved. Cell facts
    /// that pick out one member ("the sphere at row 3, column 3") are used up
    /// by the mention they follow.
    fn mentions(
        &mut self,
        here: &str,
        tokens: &[Token],
        used: &mut [bool],
        facts: &mut Vec<Found>,
    ) -> Vec<Mention> {
        let mut out: Vec<Mention> = Vec::new();
        // Where each clause began: (its comma, things named, mentions made).
        let mut clauses = vec![(0, self.drafts.len(), 0)];
        // A top part waiting for its whole: "the top of this piece".
        let mut part: Option<usize> = None;
        for i in 0..tokens.len() {
            if tokens[i] == Token::Comma {
                clauses.push((i, self.drafts.len(), out.len()));
                continue;
            }
            let Some(text) = tokens[i].text() else {
                continue;
            };
            if used[i] {
                continue;
            }
            if text == "or" {
                self.choose_alternative(here, tokens, i, &clauses, &mut out);
                continue;
            }
            if noun_phrase::is_top_part(tokens, i) {
                let start = i - usize::from(i > 0 && noun_phrase::is_modifier(&tokens[i - 1]));
                let d = self.add(here, text.to_string(), None);
                self.drafts[d].is_position = true;
                part = Some(d);
                used[start..=i].iter_mut().for_each(|u| *u = true);
                out.push(Mention {
                    start,
                    end: i + 1,
                    referent: Referent::Draft(d),
                });
                continue;
            }
            // "just one blue rectangle": "one" counts the noun after it.
            if text == "one" && self.counts_a_noun(tokens, i) {
                continue;
            }
            let outlines_a_grid = OUTLINE.contains(&text)
                && facts
                    .iter()
                    .any(|f| matches!(f.fact, Fact::Grid(..)) && f.end == i);
            let kind = if outlines_a_grid {
                NounKind::Group
            } else {
                noun_kind(text)
            };
            if kind == NounKind::None {
                continue;
            }
            // "stair steps": the last noun names the thing, the one before
            // says what kind.
            let is_thing_noun = |t: &Token| {
                t.text()
                    .is_some_and(|w| matches!(noun_kind(w), NounKind::Shape | NounKind::Generic))
            };
            // "stair steps", "a square grid", "each square point": a noun
            // right before another noun says what kind; the last names it.
            let is_noun_after = tokens.get(i + 1).is_some_and(|t| {
                !used[i + 1]
                    && (is_thing_noun(t)
                        || t.text().is_some_and(|w| {
                            noun_kind(w) == NounKind::Group
                                || class_of(t).is_none()
                                    && !is_word(w)
                                    && tracer_scene::dictionary::is_plain_noun(w)
                        }))
            });
            if is_thing_noun(&tokens[i]) && is_noun_after {
                continue;
            }
            // The words before the noun that belong to it.
            let mut start = i;
            if start > 0 && !used[start - 1] && is_thing_noun(&tokens[start - 1]) {
                start -= 1;
            }
            while start > 0 && !used[start - 1] && noun_phrase::is_modifier(&tokens[start - 1]) {
                start -= 1;
            }
            // "the top of this piece", "the second piece of stair": the
            // whole a part belongs to, met before or not a thing at all.
            let whole = noun_phrase::is_whole(tokens, start)
                || start == i
                    && i >= 2
                    && tokens[i - 1].text() == Some("of")
                    && singular(text) == text
                    && matches!(kind, NounKind::Shape | NounKind::Generic)
                    && noun_phrase::is_noun_before_of(tokens, i - 2);
            let modifiers: Vec<&Token> = tokens[start..i].iter().collect();
            used[start..=i].iter_mut().for_each(|u| *u = true);
            // "sits there like a square": what a thing is like describes it;
            // it is not a second thing in the scene. What carries over from
            // the comparison is not read yet.
            // ("I'd like a white floor" is a wish, not a comparison.)
            let wishes = start >= 2
                && matches!(
                    class_of(&tokens[start - 2]),
                    Some(WordClass::Speaker | WordClass::Modal)
                );
            if start > 0 && class_of(&tokens[start - 1]) == Some(WordClass::Likeness) && !wishes {
                used[start - 1] = true;
                let line = format!(
                    "\"like {}\": a comparison; what carries over from it is not read yet",
                    spoken(&tokens[start..=i])
                );
                self.r.push(Kind::NotYet, here, line);
                continue;
            }
            let next_mention_start = tokens.len();
            // A cell fact after the noun, before the next comma-free noun.
            let is_cell = |f: &Found| matches!(f.fact, Fact::Cell(_));
            let cell = facts
                .iter()
                .position(|f| {
                    is_cell(f)
                        && f.start > i
                        && f.start < next_mention_start
                        && !crosses_noun(tokens, i + 1, f.start)
                })
                .or_else(|| {
                    // "in the middle ... there is a larger gold sphere"
                    facts.iter().rposition(|f| {
                        is_cell(f) && f.end <= start && !crosses_noun(tokens, f.end, start)
                    })
                })
                .filter(|_| kind != NounKind::Ground && kind != NounKind::Camera);
            // "a gold ball in the middle of a grid": the grid is brought in by
            // the words of the cell; it is made here so the ball is its member.
            if kind == NounKind::Shape
                && let Some(k) = cell
                && self.group_of(&singular(text)).is_none()
                && let Some(j) = (facts[k].start + 1..facts[k].end).find(|&j| {
                    tokens[j]
                        .text()
                        .is_some_and(|w| noun_kind(w) == NounKind::Group)
                        && matches!(tokens[j - 1].text(), Some("a" | "an"))
                })
            {
                let g = self.add(here, singular(text), Some(Group::default()));
                out.push(Mention {
                    start: j,
                    end: j + 1,
                    referent: Referent::Draft(g),
                });
            }
            let named = self.drafts.len();
            let mut referent = self.resolve(
                here,
                kind,
                text,
                &modifiers,
                cell.map(|k| &facts[k].fact),
                &out,
            );
            let is_new = self.drafts.len() > named;
            if whole {
                if is_new {
                    self.drafts.truncate(named);
                    continue;
                }
                if let Some(p) = part.take() {
                    self.drafts[p].on = Some(referent);
                }
                out.push(Mention {
                    start,
                    end: i + 1,
                    referent,
                });
                continue;
            }
            if is_new && let Referent::Draft(d) = referent {
                if kind == NounKind::Generic {
                    self.drafts[d].is_position = true;
                } else if let Some(p) = self.fill_position(d) {
                    referent = Referent::Draft(p);
                }
            }
            if let (Some(k), Referent::Cell(..)) = (cell, referent) {
                facts.remove(k);
            }
            if let Referent::Draft(d) = referent {
                for m in &modifiers {
                    if let Some(w) = m.text().filter(|w| is_look_word(w)) {
                        self.drafts[d].describe(w);
                    }
                }
            }
            if let Referent::Cell(d, c) = referent {
                for m in &modifiers {
                    if let Some(w) = m.text().filter(|w| is_look_word(w) && !MIDDLE.contains(w)) {
                        self.cell_change(d, c).words.push(w.to_string());
                    }
                }
            }
            if referent == Referent::Ground {
                for m in &modifiers {
                    if let Some(w) = m
                        .text()
                        .filter(|w| is_look_word(w) && phrase::read(w).scale.is_none())
                    {
                        self.ground.push(w.to_string());
                    }
                }
            }
            // "it" and "they" point back; "the middle one" names a thing "it" can point to.
            if text == "one" || !matches!(kind, NounKind::It | NounKind::They) {
                self.focus = Some(referent);
            }
            out.push(Mention {
                start,
                end: i + 1,
                referent,
            });
        }
        out
    }

    /// "The lowest step is a red rectangle": a thing said to be a newly
    /// introduced one is that one thing; the new one's words join it.
    fn identify(&mut self, tokens: &[Token], used: &[bool], mentions: &mut Vec<Mention>) {
        let mut k = 1;
        while k < mentions.len() {
            let (a, b) = (mentions[k - 1].referent, mentions[k].referent);
            if mentions[k - 1].end > mentions[k].start {
                k += 1;
                continue;
            }
            let between = &tokens[mentions[k - 1].end..mentions[k].start];
            let is_be = |t: &Token| matches!(t, Token::Word { stem, .. } if stem == "be");
            // "the tread, is an orange piece": a comma may set the subject
            // off when nothing else is said between ("a yellow cube, and
            // behind that there is a white cube" is two things); none may
            // follow the verb.
            let set_off = between.contains(&Token::Comma);
            let carries_nothing = |i: usize| {
                if set_off {
                    is_noise(&tokens[i]) && !used[i]
                } else {
                    is_noise(&tokens[i]) || used[i]
                }
            };
            let says_is = between.iter().position(is_be).is_some_and(|v| {
                !between[v..].contains(&Token::Comma)
                    && (mentions[k - 1].end..mentions[k].start).all(carries_nothing)
            });
            let (Referent::Draft(x), Referent::Draft(y)) = (a, b) else {
                k += 1;
                continue;
            };
            let introduced = y == self.drafts.len() - 1
                && y != x
                && self.drafts[y].group.is_none()
                && !self.drafts[y].every
                && self.drafts[x].group.is_none()
                && tokens[mentions[k].start..mentions[k].end]
                    .iter()
                    .any(|t| matches!(t.text(), Some("a" | "an" | "one")));
            if !(says_is && introduced) {
                k += 1;
                continue;
            }
            let new = self.drafts.pop().expect("y is the last draft");
            self.drafts[x].absorb(new);
            mentions.remove(k);
            for m in mentions.iter_mut().filter(|m| m.referent == b) {
                m.referent = a;
            }
            if self.focus == Some(b) {
                self.focus = Some(a);
            }
        }
    }

    /// What a noun refers to: a thing met before, a member of a group, or a
    /// new thing.
    fn resolve(
        &mut self,
        here: &str,
        kind: NounKind,
        text: &str,
        modifiers: &[&Token],
        cell_fact: Option<&Fact>,
        earlier: &[Mention],
    ) -> Referent {
        let words: Vec<&str> = modifiers.iter().filter_map(|t| t.text()).collect();
        // "a cube", "another cube", "twenty-five spheres" bring in something
        // new; "the cube", "the whole grid" or a bare "cube" (in notes) point
        // to one already met, when there is one.
        let ordinal = words
            .iter()
            .find(|w| ORDINAL.contains(w))
            .map(|w| w.to_string());
        let introduces = words
            .iter()
            .any(|w| matches!(*w, "a" | "an" | "another" | "one"))
            || modifiers.iter().any(|t| matches!(t, Token::Number(_)))
            || ordinal.is_some();
        let members = words.iter().any(|w| MEMBERS.contains(w));
        let middle = words.iter().any(|w| MIDDLE.contains(w));
        let count = modifiers.iter().find_map(|t| {
            if let Token::Number(n) = t {
                Some(*n)
            } else {
                None
            }
        });
        let noun = singular(text);
        // "the third step" again: the thing that ordinal named.
        if let Some(o) = &ordinal
            && let Some(d) = self
                .drafts
                .iter()
                .rposition(|d| d.ordinal.as_ref() == Some(o) && same_kind(&d.noun, &noun))
        {
            return Referent::Draft(d);
        }
        let cell = match cell_fact {
            Some(Fact::Cell(c)) => Some(*c),
            _ if middle => Some(Cell::Center),
            _ => None,
        };
        match kind {
            NounKind::Camera => {
                self.camera.get_or_insert_with(CameraDraft::default);
                return Referent::Camera;
            }
            NounKind::Ground => return Referent::Ground,
            NounKind::They => return self.last_group().map_or(Referent::Ground, Referent::Draft),
            NounKind::It if noun == "one" => {
                if let (Some(c), Some(g)) = (cell, self.last_group()) {
                    return Referent::Cell(g, c);
                }
                return self.focus.unwrap_or(Referent::Ground);
            }
            NounKind::It => return self.focus.unwrap_or(Referent::Ground),
            NounKind::Group => {
                let undescribed = |g: &usize| {
                    let d = &self.drafts[*g];
                    d.noun.is_empty()
                        && d.group
                            .as_ref()
                            .is_some_and(|g| g.shape.is_none() && g.count.is_none())
                };
                return Referent::Draft(
                    match self.last_group().filter(|g| !introduces || undescribed(g)) {
                        Some(g) => g,
                        None => self.add(here, String::new(), Some(Group::default())),
                    },
                );
            }
            // "the blue piece": the thing those words describe.
            NounKind::Generic if !introduces => {
                let looks: Vec<String> = words
                    .iter()
                    .filter(|w| is_look_word(w))
                    .map(|w| w.to_string())
                    .collect();
                if let Some(d) = self.described_by(&looks) {
                    return Referent::Draft(d);
                }
                // "this piece", "the stair section": the thing talked about.
                if looks.is_empty()
                    && let Some(focus @ Referent::Draft(_)) = self.focus
                {
                    return focus;
                }
            }
            NounKind::Generic | NounKind::Shape | NounKind::None => {}
        }
        // A group's members: "each sphere", "the spheres", "the middle one".
        let plural = noun != text;
        if let Some(g) = self.group_of(&noun) {
            if let Some(c) = cell {
                return Referent::Cell(g, c);
            }
            if plural || members || !introduces {
                return Referent::Draft(g);
            }
        }
        // A grid whose members are not named yet: named earlier in this
        // sentence ("a grid of spheres", "a grid made up of twenty-five
        // spheres"), or in an earlier one when many are named ("to the right
        // of this grid. This is a grid of rubber balls").
        let unnamed = |r: &Referent| matches!(r, Referent::Draft(d) if self.drafts[*d].group.is_some() && self.drafts[*d].noun.is_empty());
        let many = plural || count.is_some_and(|n| n > 1.0);
        let waiting = earlier
            .iter()
            .rev()
            .map(|m| m.referent)
            .find(unnamed)
            .or(self
                .last_group()
                .map(Referent::Draft)
                .filter(|r| many && unnamed(r)));
        if let Some(Referent::Draft(g)) = waiting {
            self.drafts[g].noun = noun;
            if let (Some(n), Some(group)) = (count, self.drafts[g].group.as_mut()) {
                group.count = Some(n as usize);
            }
            return Referent::Draft(g);
        }
        if !introduces
            && let Some(d) = self
                .drafts
                .iter()
                .rposition(|d| d.noun == noun && (d.every == plural || plural && self.grid_said))
        {
            return Referent::Draft(d);
        }
        // A plural with no number and no grid ("wooden blocks", "all blocks")
        // speaks of every thing of that kind, not of a group of its own.
        let every = plural && count.is_none() && !self.grid_said;
        let group = (!every && (plural || count.is_some_and(|n| n > 1.0))).then(|| Group {
            count: count.map(|n| n as usize),
            ..Group::default()
        });
        let d = self.add(here, noun, group);
        self.drafts[d].every = every;
        self.drafts[d].ordinal = ordinal;
        Referent::Draft(d)
    }

    /// "made from a blue cube and another cube, or from one blue rectangle":
    /// of alternatives, the last one said is taken. The things named in the
    /// clause before "or" are dropped, and the report says so.
    fn choose_alternative(
        &mut self,
        here: &str,
        tokens: &[Token],
        or: usize,
        clauses: &[(usize, usize, usize)],
        out: &mut Vec<Mention>,
    ) {
        let Some(&(_, named, mentioned)) = clauses.iter().rev().find(|c| c.0 + 1 < or) else {
            return;
        };
        let dropped: Vec<String> = (named..self.drafts.len())
            .rev()
            .take_while(|&d| !self.drafts[d].is_position)
            .map(|d| self.drafts[d].noun.clone())
            .collect();
        if dropped.is_empty() {
            return;
        }
        self.drafts.truncate(self.drafts.len() - dropped.len());
        out.truncate(mentioned);
        self.focus = out.last().map(|m| m.referent).or(self.earlier_focus);
        let rest = spoken(&tokens[or + 1..]);
        self.r.push(
            Kind::Invented,
            here,
            format!("of the alternatives joined by \"or\", read the last: \"{rest}\""),
        );
    }

    /// Whether "one" at `i` counts the noun after it ("one blue rectangle")
    /// rather than standing for a thing ("the red one").
    fn counts_a_noun(&self, tokens: &[Token], i: usize) -> bool {
        tokens[i + 1..]
            .iter()
            .find(|t| !t.text().is_some_and(is_look_word))
            .and_then(Token::text)
            .is_some_and(|w| matches!(noun_kind(w), NounKind::Shape | NounKind::Generic))
    }

    /// A new thing `d` fills the place left open just before it: "the next
    /// piece of the stair, where we see a green rectangle". The place must be
    /// named in this sentence or the one before.
    fn fill_position(&mut self, d: usize) -> Option<usize> {
        let new = &self.drafts[d];
        if d + 1 != self.drafts.len() || new.every || new.is_position {
            return None;
        }
        let p = (0..d).rev().find(|&p| {
            let place = &self.drafts[p];
            place.is_position && place.sentence + 1 >= self.sentence
        })?;
        let new = self.drafts.pop().expect("d is the last draft");
        self.drafts[p].absorb(new);
        Some(p)
    }

    fn add(&mut self, here: &str, noun: String, group: Option<Group>) -> usize {
        self.drafts.push(Draft {
            path: here.to_string(),
            noun,
            words: Vec::new(),
            size: None,
            at: None,
            scale: None,
            relative: None,
            beside: None,
            on: None,
            region: None,
            every: false,
            extent: Extent::default(),
            ordinal: None,
            is_position: false,
            sentence: self.sentence,
            group,
        });
        self.drafts.len() - 1
    }

    /// The thing a relation at `start` names: "it", "that" or "this" name
    /// the thing last talked about before it; "the blue piece" the thing
    /// those words describe; otherwise as `find`.
    fn refer(&self, named: &Named, start: usize, mentions: &[Mention]) -> Option<Referent> {
        let is_thing = |r: &Referent| matches!(r, Referent::Draft(_) | Referent::Cell(..));
        match noun_kind(&named.noun) {
            // "the red one": the thing those words describe.
            NounKind::It if !named.words.is_empty() => {
                self.described_by(&named.words).map(Referent::Draft)
            }
            NounKind::It => mentions
                .iter()
                .rev()
                .filter(|m| m.end <= start)
                .map(|m| m.referent)
                .find(is_thing)
                .or(self.earlier_focus.filter(is_thing)),
            NounKind::Generic => self.described_by(&named.words).map(Referent::Draft),
            _ => self.find(named),
        }
    }

    /// The latest single thing all these describing words describe.
    fn described_by(&self, words: &[String]) -> Option<usize> {
        if words.is_empty() {
            return None;
        }
        self.drafts.iter().rposition(|d| {
            d.group.is_none() && !d.every && words.iter().all(|w| d.words.contains(w))
        })
    }

    /// The thing a comparison names: a grid cell described by its words ("the
    /// gold sphere"), else the latest thing of that kind with those words.
    fn find(&self, named: &Named) -> Option<Referent> {
        if noun_kind(&named.noun) == NounKind::Group {
            return self.last_group().map(Referent::Draft);
        }
        let (middle, words): (Vec<&String>, Vec<&String>) = named
            .words
            .iter()
            .partition(|w| MIDDLE.contains(&w.as_str()));
        if !middle.is_empty()
            && let Some(g) = self.group_of(&named.noun)
        {
            return Some(Referent::Cell(g, Cell::Center));
        }
        let has = |of: &[String]| words.iter().all(|w| of.contains(w));
        let cell = self.drafts.iter().enumerate().rev().find_map(|(d, draft)| {
            let g = draft
                .group
                .as_ref()
                .filter(|_| same_kind(&draft.noun, &named.noun))?;
            let (cell, _) = g
                .cells
                .iter()
                .find(|(_, c)| !words.is_empty() && has(&c.words))?;
            Some(Referent::Cell(d, *cell))
        });
        // A grid's colors describe its members: "the last red sphere".
        let described = |d: &Draft| {
            let colors = d.group.as_ref().map_or(&[][..], |g| &g.colors[..]);
            words
                .iter()
                .all(|w| d.words.contains(w) || colors.contains(w))
        };
        cell.or_else(|| {
            self.drafts
                .iter()
                .rposition(|d| same_kind(&d.noun, &named.noun) && described(d))
                .map(Referent::Draft)
        })
    }

    fn last_group(&self) -> Option<usize> {
        self.drafts.iter().rposition(|d| d.group.is_some())
    }

    fn group_of(&self, noun: &str) -> Option<usize> {
        self.drafts
            .iter()
            .rposition(|d| d.group.is_some() && (same_kind(&d.noun, noun) || noun == "one"))
    }

    fn cell_change(&mut self, d: usize, c: Cell) -> &mut CellChange {
        let cells = &mut self.drafts[d]
            .group
            .get_or_insert_with(Group::default)
            .cells;
        let k = match cells.iter().position(|(cell, _)| *cell == c) {
            Some(k) => k,
            None => {
                cells.push((c, CellChange::default()));
                cells.len() - 1
            }
        };
        &mut cells[k].1
    }

    /// The thing a fact at `start` belongs to: the nearest thing named before
    /// it that can take it, else the nearest after it, else the last named.
    fn target(
        &self,
        start: usize,
        mentions: &[Mention],
        can_take: impl Fn(Referent) -> bool,
    ) -> Option<Referent> {
        mentions
            .iter()
            .rev()
            .filter(|m| m.end <= start)
            .chain(mentions.iter().filter(|m| m.start >= start))
            .map(|m| m.referent)
            .find(|r| can_take(*r))
            .or(self.focus.filter(|r| can_take(*r)))
    }

    /// What a fact describes: usually the thing named before it, but the
    /// thing right after it when a comma sets the fact off from what came
    /// before ("…, in the middle at (3,3) there is a larger gold sphere").
    fn target_of(
        &self,
        f: &Found,
        tokens: &[Token],
        used: &[bool],
        mentions: &[Mention],
        can_take: impl Fn(Referent) -> bool,
    ) -> Option<Referent> {
        let set_off = match mentions.iter().rev().find(|m| m.end <= f.start) {
            Some(before) => tokens[before.end..f.start]
                .iter()
                .any(|t| matches!(t, Token::Comma)),
            None => true,
        };
        let after = mentions
            .iter()
            .find(|m| m.start >= f.end && can_take(m.referent))
            .filter(|m| {
                (f.end..m.start).all(|i| {
                    (used[i] || is_noise(&tokens[i])) && !matches!(tokens[i], Token::Comma)
                })
            });
        match after {
            Some(m) if set_off => Some(m.referent),
            _ => self.target(f.start, mentions, can_take),
        }
    }

    fn attach(
        &mut self,
        here: &str,
        f: &Found,
        mentions: &[Mention],
        tokens: &[Token],
        used: &[bool],
    ) {
        let is_group =
            |r: Referent| matches!(r, Referent::Draft(d) if self.drafts[d].group.is_some());
        let is_thing = |r: Referent| matches!(r, Referent::Draft(_) | Referent::Cell(..));
        match &f.fact {
            Fact::LookAt(t) => {
                self.camera.get_or_insert_with(CameraDraft::default).look_at = Some(t.clone())
            }
            Fact::From(p) => {
                self.camera
                    .get_or_insert_with(CameraDraft::default)
                    .position = Some(p.clone())
            }
            Fact::Grid(..)
            | Fact::Spacing(_)
            | Fact::Colors(_)
            | Fact::Alternating
            | Fact::NotAdjacent
            | Fact::Corners(_) => {
                // "a five by five square ... we have a ball": with no grid
                // named, the shape makes the thing a grid of itself.
                let repeated = || match f.fact {
                    Fact::Grid(..) => {
                        self.target(f.start, mentions, |r| matches!(r, Referent::Draft(_)))
                    }
                    _ => None,
                };
                let Some(Referent::Draft(d)) = self
                    .target(f.start, mentions, is_group)
                    .or(self.last_group().map(Referent::Draft))
                    .or_else(repeated)
                else {
                    self.not_understood(here, &tokens[f.start..f.end]);
                    return;
                };
                let g = self.drafts[d].group.get_or_insert_with(Group::default);
                match &f.fact {
                    Fact::Grid(rows, columns) => g.shape = Some((*rows, *columns)),
                    Fact::Spacing(s) => g.spacing = Some(*s),
                    Fact::Colors(c) => g.colors = c.clone(),
                    // Corners take the first color of a checkerboard.
                    Fact::Corners(c) => {
                        g.colors.retain(|x| x != c);
                        g.colors.insert(0, c.clone());
                    }
                    Fact::NotAdjacent => self.r.push(
                        Kind::Warning,
                        here,
                        "taken literally, two colors could never touch; read as alternating colors (a checkerboard)",
                    ),
                    _ => {}
                }
            }
            Fact::At(p) => {
                match self.target_of(f, tokens, used, mentions, |r| {
                    is_thing(r) || r == Referent::Camera
                }) {
                    Some(Referent::Camera) => {
                        self.camera
                            .get_or_insert_with(CameraDraft::default)
                            .position = Some(p.clone())
                    }
                    Some(Referent::Draft(d)) => self.drafts[d].at = Some(p.clone()),
                    // "at position (3,3)" said of a grid cell: row 3, column 3.
                    Some(Referent::Cell(d, c)) => match p {
                        Place::Floor(row, column)
                            if row.fract() == 0.0
                                && column.fract() == 0.0
                                && *row >= 1.0
                                && *column >= 1.0 =>
                        {
                            let at = Cell::At(*row as usize, *column as usize);
                            self.cell_change(d, c);
                            if let Some(entry) = self.drafts[d]
                                .group
                                .as_mut()
                                .and_then(|g| g.cells.iter_mut().find(|(x, _)| *x == c))
                            {
                                entry.0 = at;
                            }
                        }
                        _ => self.not_understood(here, &tokens[f.start..f.end]),
                    },
                    _ => self.not_understood(here, &tokens[f.start..f.end]),
                }
            }
            Fact::Size(s) => match self.target_of(f, tokens, used, mentions, is_thing) {
                Some(Referent::Draft(d)) => self.drafts[d].size = Some(*s),
                _ => self.not_understood(here, &tokens[f.start..f.end]),
            },
            Fact::Scale(k) => match self.target_of(f, tokens, used, mentions, is_thing) {
                Some(Referent::Draft(d)) => self.drafts[d].scale = Some(*k),
                Some(Referent::Cell(d, c)) => self.cell_change(d, c).scale = Some(*k),
                _ => self.not_understood(here, &tokens[f.start..f.end]),
            },
            Fact::Relative(..) => self.compare(here, f, mentions, tokens, used),
            Fact::Beside(side, than) => {
                let other = match than {
                    Some(named) => match self.refer(named, f.start, mentions) {
                        Some(found) => Some(found),
                        // "to the right of this grid", before the grid is described.
                        None if noun_kind(&named.noun) == NounKind::Group => Some(Referent::Draft(
                            self.add(here, String::new(), Some(Group::default())),
                        )),
                        None => return self.not_understood(here, &tokens[f.start..f.end]),
                    },
                    None => None,
                };
                let subject = self.target_of(f, tokens, used, mentions, |r| {
                    matches!(r, Referent::Draft(_)) && Some(r) != other
                });
                let Some(Referent::Draft(d)) = subject else {
                    return self.not_understood(here, &tokens[f.start..f.end]);
                };
                // "off to the right", "to the right again": of the last thing
                // along the row.
                let other = other.or_else(|| {
                    (0..self.drafts.len())
                        .rev()
                        .find(|&e| e != d && self.drafts[e].is_in_the_row())
                        .map(Referent::Draft)
                });
                match other {
                    Some(o) => self.drafts[d].beside = Some((*side, o, None)),
                    None => self.not_understood(here, &tokens[f.start..f.end]),
                }
            }
            Fact::Gap(gap) => {
                let by = match gap {
                    Gap::Length(m) => Some(By::Length(*m)),
                    Gap::Spacing(k, named) => match self.find(named) {
                        Some(Referent::Draft(g)) if self.drafts[g].group.is_some() => {
                            Some(By::Spacing(*k, g))
                        }
                        _ => None,
                    },
                };
                let last = self.drafts.iter().rposition(|d| d.beside.is_some());
                match (by, last) {
                    (Some(by), Some(d)) => {
                        if let Some(b) = self.drafts[d].beside.as_mut() {
                            b.2 = Some(by);
                        }
                    }
                    _ => self.not_understood(here, &tokens[f.start..f.end]),
                }
            }
            // "resting on a white floor": where things rest anyway; the
            // words describe the floor.
            Fact::On(Some(named)) if noun_kind(&named.noun) == NounKind::Ground => {
                for w in &named.words {
                    if is_look_word(w) && phrase::read(w).scale.is_none() {
                        self.ground.push(w.clone());
                    }
                }
            }
            Fact::On(than) => {
                let other = match than {
                    Some(named) => match self.refer(named, f.start, mentions) {
                        Some(found) => Some(found),
                        None => return self.not_understood(here, &tokens[f.start..f.end]),
                    },
                    None => None,
                };
                let subject = self.target_of(f, tokens, used, mentions, |r| {
                    matches!(r, Referent::Draft(_)) && Some(r) != other
                });
                let Some(Referent::Draft(d)) = subject else {
                    return self.not_understood(here, &tokens[f.start..f.end]);
                };
                // "on top": of what came before.
                let other = other.or_else(|| {
                    (0..self.drafts.len())
                        .rev()
                        .find(|&e| e != d)
                        .map(Referent::Draft)
                });
                match other {
                    Some(o) if o != Referent::Draft(d) => self.drafts[d].on = Some(o),
                    _ => self.not_understood(here, &tokens[f.start..f.end]),
                }
            }
            Fact::Unit(m) => self.unit = Some(*m),
            Fact::Region(word, than) => {
                let support = match than {
                    Some(named) => match self.refer(named, f.start, mentions) {
                        Some(found) => Some(found),
                        None => return self.not_understood(here, &tokens[f.start..f.end]),
                    },
                    None => None,
                };
                let subject = self.target_of(f, tokens, used, mentions, |r| {
                    matches!(r, Referent::Draft(_)) && Some(r) != support
                });
                let Some(Referent::Draft(d)) = subject else {
                    return self.not_understood(here, &tokens[f.start..f.end]);
                };
                // "…, and a white cube sits at the back": on what the
                // thing before it rests on.
                let support = support.or_else(|| self.drafts[..d].iter().rev().find_map(|e| e.on));
                self.drafts[d].region = Some(word);
                if self.drafts[d].on.is_none() {
                    self.drafts[d].on = support;
                }
            }
            Fact::Dim(..) | Fact::Dims(_) | Fact::Ratio(..) | Fact::SameSize(_) => {
                self.measure(here, f, mentions, tokens, used)
            }
            // A cell no mention claimed: "in the middle of it is a grid".
            Fact::Cell(_) => self.not_understood(here, &tokens[f.start..f.end]),
        }
    }

    /// Describing words and lengths no fact or mention used: "is gold" goes to
    /// the nearest thing named before it; "1 m" right before a thing is its
    /// size ("a 1 m glass cube"), elsewhere the size of the thing before it.
    fn attach_leftovers(&mut self, tokens: &[Token], used: &mut [bool], mentions: &[Mention]) {
        for i in 0..tokens.len() {
            if used[i] {
                continue;
            }
            if let Some((meters, end)) = patterns::length_at(tokens, used, i) {
                let before = |r: Referent| matches!(r, Referent::Draft(_));
                let target = mentions
                    .iter()
                    .find(|m| m.start == end)
                    .map(|m| m.referent)
                    .or_else(|| self.target(i, mentions, before));
                if let Some(Referent::Draft(d)) = target {
                    self.drafts[d].size = Some(meters);
                    used[i..end].iter_mut().for_each(|u| *u = true);
                }
                continue;
            }
            let Some(w) = tokens[i].text().filter(|w| is_look_word(w)) else {
                continue;
            };
            match self.target(i, mentions, |r| r != Referent::Camera) {
                Some(Referent::Draft(d)) => self.drafts[d].describe(w),
                Some(Referent::Cell(d, c)) => self.cell_change(d, c).words.push(w.to_string()),
                Some(Referent::Ground) if phrase::read(w).scale.is_none() => {
                    self.ground.push(w.to_string())
                }
                _ => continue,
            }
            used[i] = true;
        }
    }

    /// A thing's width, height or depth: as a length, in units, as times
    /// another's or its own, or the same as another's.
    fn measure(
        &mut self,
        here: &str,
        f: &Found,
        mentions: &[Mention],
        tokens: &[Token],
        used: &[bool],
    ) {
        let words = &tokens[f.start..f.end];
        let other = match &f.fact {
            Fact::Ratio(_, _, Some(named), _) | Fact::SameSize(Some(named)) => {
                match self.refer(named, f.start, mentions) {
                    Some(found) => Some(found),
                    None => return self.not_understood(here, words),
                }
            }
            _ => None,
        };
        let Some(Referent::Draft(d)) = self.target_of(f, tokens, used, mentions, |r| {
            matches!(r, Referent::Draft(_)) && Some(r) != other
        }) else {
            return self.not_understood(here, words);
        };
        // "of the same size", with nothing named: as the thing before it.
        let before = (0..d)
            .rev()
            .find(|&e| !self.drafts[e].every)
            .map(Referent::Draft);
        let extent = &mut self.drafts[d].extent;
        match &f.fact {
            Fact::Dim(axes, length) => extent.set(axes, *length),
            Fact::Dims(units) => extent.set_all(*units),
            Fact::Ratio(k, mine, _, theirs) => {
                extent.set_times(*mine, *k, other.unwrap_or(Referent::Draft(d)), *theirs)
            }
            Fact::SameSize(_) => match other.or(before) {
                Some(o) => extent.set_same_as(o),
                None => self.not_understood(here, words),
            },
            _ => {}
        }
    }

    /// A size compared with another thing's, or with the rest of its kind.
    fn compare(
        &mut self,
        here: &str,
        f: &Found,
        mentions: &[Mention],
        tokens: &[Token],
        used: &[bool],
    ) {
        let Fact::Relative(amount, than) = &f.fact else {
            return;
        };
        let words = &tokens[f.start..f.end];
        let factor = match *amount {
            Amount::Exact(k) => k,
            Amount::Vague(k) if self.understanding == Understanding::BestEffort => {
                self.r.push(
                    Kind::Invented,
                    here,
                    format!("\"{}\" read as {k} times the size (guessed)", spoken(words)),
                );
                k
            }
            Amount::Vague(_) => return self.not_understood(here, words),
        };
        let is_thing = |r: Referent| matches!(r, Referent::Draft(_) | Referent::Cell(..));
        let than = match than {
            Some(named) => match self.find(named) {
                Some(found) => Some(found),
                None => return self.not_understood(here, words),
            },
            None => None,
        };
        match (
            self.target_of(f, tokens, used, mentions, |r| {
                is_thing(r) && Some(r) != than
            }),
            than,
        ) {
            // "the center sphere is larger": larger than the rest of its grid.
            (Some(Referent::Cell(d, c)), None) => self.cell_change(d, c).scale = Some(factor),
            (Some(Referent::Cell(d, c)), Some(Referent::Draft(g))) if g == d => {
                self.cell_change(d, c).scale = Some(factor)
            }
            // "the red and blue balls are smaller than the gold ball": the cell
            // is the one that differs.
            (Some(Referent::Draft(d)), Some(Referent::Cell(g, c))) if g == d => {
                self.cell_change(d, c).scale = Some(tidy(1.0 / factor))
            }
            (Some(Referent::Draft(d)), None) => self.drafts[d].scale = Some(factor),
            (Some(Referent::Draft(d)), Some(other)) => {
                self.drafts[d].relative = Some((factor, other))
            }
            _ => self.not_understood(here, words),
        }
    }

    fn not_understood(&mut self, here: &str, tokens: &[Token]) {
        self.r.push(
            Kind::Unknown,
            here,
            format!("not understood: \"{}\"", spoken(tokens)),
        );
    }

    fn finish(self) -> Reading {
        let Reader {
            drafts,
            camera,
            ground,
            unread,
            understanding,
            unit,
            r,
            ..
        } = self;
        let mut drafts = drafts;
        for d in 0..drafts.len() {
            if let Some((factor, other)) = drafts[d].relative {
                drafts[d].size = Some(tidy(factor * size_of(&drafts, other)));
            }
        }
        spread_to_every(&mut drafts, r);
        leave_out_empty_places(&mut drafts, r);
        let boxes = size::boxes(&drafts, unit);
        let names = names(&drafts);
        let objects = drafts
            .iter()
            .zip(&names)
            .zip(&boxes)
            .filter(|((d, _), _)| !d.is_position)
            .filter_map(|((d, name), measured)| {
                let (path, mut object) = draft_object(d, name, understanding, r)?;
                if let Some([w, h, depth]) = *measured {
                    object.size = Some(if w == h && h == depth {
                        Size::Across(tidy(w))
                    } else {
                        Size::Box(tidy(w), tidy(h), tidy(depth))
                    });
                }
                if let Some(word) = d.region {
                    match d.on {
                        Some(support) => {
                            let under = name_of(&drafts, &names, support, understanding);
                            object = object.on_at(&under, word);
                        }
                        None => r.push(
                            Kind::Unknown,
                            &d.path,
                            format!("\"at the {word}\" of what: {name} rests on nothing named"),
                        ),
                    }
                }
                if let Some((side, other, by)) = d.beside {
                    let by = by.map(|by| match by {
                        By::Length(m) => tidy(m),
                        By::Spacing(k, g) => tidy(k * spacing_of(&drafts[g])),
                    });
                    object.placement.beside = Some(Beside {
                        side,
                        object: name_of(&drafts, &names, other, understanding),
                        by,
                    });
                }
                if let (Some(support), None) = (d.on, d.region) {
                    object = object.on(&name_of(&drafts, &names, support, understanding));
                }
                Some((path, object))
            })
            .collect();
        let camera = camera.map(|c| Camera {
            position: c.position.as_ref().map(exact),
            look_at: match &c.look_at {
                Some(Target::Place(p)) => Some(Look::Point(exact(p))),
                Some(Target::Thing(stem)) => match drafts.iter().zip(&names).rev().find(|(d, _)| {
                    words::stem(&d.noun) == *stem
                        || (d.group.is_some() && GROUP.iter().any(|g| words::stem(g) == *stem))
                }) {
                    Some((_, name)) => Some(Look::Thing(name.clone())),
                    None => {
                        r.push(
                            Kind::Unknown,
                            "camera",
                            format!("the camera looks at \"{stem}\", which was not described"),
                        );
                        None
                    }
                },
                None => None,
            },
        });
        Reading {
            objects,
            camera,
            ground: (!ground.is_empty()).then(|| ground.join(" ")),
            unread,
        }
    }
}

/// A place named but never filled ("the second piece", with nothing said
/// to be there) is not drawn; what was placed against it loses that place.
fn leave_out_empty_places(drafts: &mut [Draft], r: &mut Report) {
    let empty =
        |drafts: &[Draft], x: Referent| matches!(x, Referent::Draft(p) if drafts[p].is_position);
    for d in 0..drafts.len() {
        if drafts[d].is_position {
            let line = format!(
                "\"{}\": a place named but never said to hold anything; not drawn",
                drafts[d].noun
            );
            r.push(Kind::Unknown, &drafts[d].path, line);
            continue;
        }
        if drafts[d].on.is_some_and(|x| empty(drafts, x)) {
            drafts[d].on = None;
        }
        if drafts[d].beside.is_some_and(|(_, x, _)| empty(drafts, x)) {
            drafts[d].beside = None;
        }
    }
}

/// What is said of every thing of a kind goes to each of them; a kind said
/// of nothing described is reported.
fn spread_to_every(drafts: &mut [Draft], r: &mut Report) {
    for e in 0..drafts.len() {
        if !drafts[e].every {
            continue;
        }
        let (kind, words, size) = (
            drafts[e].noun.clone(),
            drafts[e].words.clone(),
            drafts[e].size,
        );
        let mut any = false;
        for d in drafts
            .iter_mut()
            .filter(|d| !d.every && is_kind_of(&d.noun, &kind))
        {
            any = true;
            for w in &words {
                d.describe(w);
            }
            d.size = d.size.or(size);
        }
        if !any {
            r.push(
                Kind::Unknown,
                &drafts[e].path,
                format!("\"{kind}s\" with no number: how many to draw"),
            );
        }
    }
}

/// Whether a thing called `noun` is a `kind`: the same kind, or a cube
/// among blocks (a cube is a block with equal sides).
fn is_kind_of(noun: &str, kind: &str) -> bool {
    same_kind(noun, kind)
        || (phrase::shape_word(noun) == Some(ShapeWord::Cube)
            && phrase::shape_word(kind) == Some(ShapeWord::Box))
}

/// Each draft's name: its noun, numbered when nouns repeat ("cube", "cube 2").
/// A name for each thing from the words said of it ("red block"); a number
/// only when two things would share a name ("cube 2").
fn names(drafts: &[Draft]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for d in drafts {
        let noun = if d.noun.is_empty() { "grid" } else { &d.noun };
        let base = match d.words.iter().find(|w| color::is_color_word(w)) {
            Some(color) => format!("{color} {noun}"),
            None => noun.to_string(),
        };
        let mut name = base.clone();
        let mut n = 1;
        while names.contains(&name) {
            n += 1;
            name = format!("{base} {n}");
        }
        names.push(name);
    }
    names
}

/// The name a thing goes by in the keys: a grid cell is "sphere 3,3".
fn name_of(
    drafts: &[Draft],
    names: &[String],
    r: Referent,
    understanding: Understanding,
) -> String {
    match r {
        Referent::Cell(d, cell) => {
            let shape = drafts[d]
                .group
                .as_ref()
                .and_then(|g| grid_shape(g, understanding));
            match (cell, shape) {
                (Cell::At(row, column), _) => format!("{}[{row},{column}]", names[d]),
                (Cell::Center, Some((rows, columns))) => {
                    format!("{}[{},{}]", names[d], rows.div_ceil(2), columns.div_ceil(2))
                }
                (Cell::Center, None) => names[d].clone(),
            }
        }
        Referent::Draft(d) => names[d].clone(),
        _ => String::new(),
    }
}

/// A grid's spacing: as given, or as the grid's reader will choose it.
fn spacing_of(d: &Draft) -> f64 {
    d.group
        .as_ref()
        .and_then(|g| g.spacing)
        .unwrap_or_else(|| tracer_scene::repeat::spacing_for(d.size))
}

/// Rows and columns: said, from a square count ("twenty-five"), or guessed
/// with best effort.
fn grid_shape(g: &Group, understanding: Understanding) -> Option<(usize, usize)> {
    given_shape(g).or((understanding == Understanding::BestEffort).then_some(GUESSED_GRID))
}

/// A group's rows and columns as said: a grid's shape, a square count as a
/// square ("twenty-five spheres"), any other count as one row ("three cubes").
fn given_shape(g: &Group) -> Option<(usize, usize)> {
    g.shape.or_else(|| {
        let n = g.count?;
        let side = (n as f64).sqrt().round() as usize;
        Some(if side * side == n {
            (side, side)
        } else {
            (1, n)
        })
    })
}

/// A place where it is used as an exact point (the camera).
fn exact(p: &Place) -> [f64; 3] {
    match p {
        Place::Floor(x, z) => [*x, 0.0, *z],
        Place::Exact(v) => *v,
    }
}

/// A place where it is used for an object: on the floor, or exact.
fn at(p: &Place) -> At {
    match p {
        Place::Floor(x, z) => At::Floor(*x, *z),
        Place::Exact([x, y, z]) => At::Point(*x, *y, *z),
    }
}

/// A draft as the exact keys of an object; `None`, reported, when it can't be.
fn draft_object(
    d: &Draft,
    name: &str,
    understanding: Understanding,
    r: &mut Report,
) -> Option<(String, Object)> {
    let description = d
        .words
        .iter()
        .map(String::as_str)
        .chain(Some(d.noun.as_str()).filter(|n| !n.is_empty()))
        .collect::<Vec<_>>()
        .join(" ");
    let common = |o: Object| Object {
        size: d.size.map(Size::Across),
        at: d.at.as_ref().map(at),
        scale: d.scale,
        ..o
    };
    let Some(g) = &d.group else {
        return (!d.every).then(|| (d.path.clone(), common(Object::new(name, &description))));
    };
    let shape = match given_shape(g) {
        None if understanding == Understanding::BestEffort => {
            let (rows, columns) = GUESSED_GRID;
            r.push(
                Kind::Invented,
                &d.path,
                format!("a {rows} by {columns} grid (guessed; no count was given)"),
            );
            Some(GUESSED_GRID)
        }
        shape => shape,
    };
    let Some((rows, columns)) = shape else {
        r.push(
            Kind::Unknown,
            &d.path,
            format!("how the {name}s are laid out (such as \"a 5 by 5 grid\")"),
        );
        return None;
    };
    if d.noun.is_empty() {
        r.push(
            Kind::Unknown,
            &d.path,
            "what the grid is made of (such as \"a grid of spheres\")",
        );
        return None;
    }
    // "a grid of red and blue spheres": the colors alternate; no member is
    // red as a whole.
    let of = description
        .split(' ')
        .filter(|w| !g.colors.iter().any(|c| c == w))
        .collect::<Vec<_>>()
        .join(" ");
    let grid = Grid {
        rows,
        columns,
        spacing: g.spacing,
    };
    let mut object = Object::grid(name, grid, &of);
    object.colors = g.colors.clone();
    // "the middle" and "(3,3)" can be the same cell: one entry each.
    for (cell, change) in &g.cells {
        let at = match cell {
            Cell::Center => (rows.div_ceil(2), columns.div_ceil(2)),
            Cell::At(r, c) => (*r, *c),
        };
        let index = object
            .cells
            .iter()
            .position(|(x, _)| *x == at)
            .unwrap_or_else(|| {
                object.cells.push((at, CellKeys::default()));
                object.cells.len() - 1
            });
        let keys = &mut object.cells[index].1;
        let mut words: Vec<&str> = keys
            .is
            .as_deref()
            .map_or(Vec::new(), |w| w.split(' ').collect());
        for w in &change.words {
            if !words.contains(&w.as_str()) {
                words.push(w);
            }
        }
        keys.is = (!words.is_empty()).then(|| words.join(" "));
        keys.scale = change.scale.or(keys.scale);
    }
    Some((d.path.clone(), common(object)))
}

/// A worked-out number to three places, as a person would write it.
fn tidy(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

/// How large a thing is, in meters across: as given, or typical.
fn size_of(drafts: &[Draft], r: Referent) -> f64 {
    let own = |d: &Draft| {
        let typical = match &d.group {
            Some(g) => tracer_scene::repeat::member_size(g.spacing),
            None => TYPICAL_SIZE,
        };
        d.size.unwrap_or(typical) * d.scale.unwrap_or(1.0)
    };
    match r {
        Referent::Draft(d) => own(&drafts[d]),
        Referent::Cell(d, cell) => {
            let scale = drafts[d]
                .group
                .as_ref()
                .and_then(|g| g.cells.iter().find(|(c, _)| *c == cell))
                .and_then(|(_, change)| change.scale)
                .unwrap_or(1.0);
            own(&drafts[d]) * scale
        }
        _ => TYPICAL_SIZE,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum NounKind {
    None,
    Shape,
    Group,
    Camera,
    Ground,
    It,
    They,
    Generic,
}

fn noun_kind(text: &str) -> NounKind {
    if CAMERA.contains(&text) {
        NounKind::Camera
    } else if GROUP.contains(&text) || GROUP.contains(&singular(text).as_str()) {
        NounKind::Group
    } else if let Some(kind) = lexicon::word_class(text)
        .or_else(|| lexicon::word_class(&singular(text)))
        .and_then(|class| match class {
            WordClass::It | WordClass::One => Some(NounKind::It),
            WordClass::They => Some(NounKind::They),
            WordClass::Generic => Some(NounKind::Generic),
            _ => None,
        })
    {
        kind
    } else {
        match phrase::shape_word(text).or_else(|| phrase::shape_word(&singular(text))) {
            Some(ShapeWord::Ground) => NounKind::Ground,
            Some(_) => NounKind::Shape,
            None => NounKind::None,
        }
    }
}

/// Whether a noun stands between two tokens (so a fact after it belongs to it).
/// Two nouns for the same kind of thing: "ball" and "sphere".
fn same_kind(a: &str, b: &str) -> bool {
    a == b || phrase::shape_word(a).is_some_and(|k| phrase::shape_word(b) == Some(k))
}

fn crosses_noun(tokens: &[Token], from: usize, to: usize) -> bool {
    tokens[from..to]
        .iter()
        .any(|t| t.text().is_some_and(|w| noun_kind(w) == NounKind::Shape))
}

/// Runs of words neither a fact nor a mention used, and that carry meaning.
fn leftover_runs(tokens: &[Token], used: &[bool], mentions: &[Mention]) -> Vec<String> {
    let in_mention = |i: usize| mentions.iter().any(|m| (m.start..m.end).contains(&i));
    let mut runs = Vec::new();
    let mut run: Vec<Token> = Vec::new();
    for (i, t) in tokens.iter().enumerate() {
        if !used[i] && !in_mention(i) && !is_noise(t) {
            run.push(t.clone());
        } else if (!is_noise(t) || *t == Token::Comma) && !run.is_empty() {
            runs.push(spoken(&std::mem::take(&mut run)));
        }
    }
    if !run.is_empty() {
        runs.push(spoken(&run));
    }
    runs
}

/// A plural noun's singular, for matching "the spheres" to "spheres".
fn singular(word: &str) -> String {
    if let Some(stem) = word.strip_suffix("ies") {
        format!("{stem}y")
    } else if ["ches", "shes", "xes", "sses"]
        .iter()
        .any(|s| word.ends_with(s))
    {
        word[..word.len() - 2].to_string()
    } else if word.ends_with('s') && !word.ends_with("ss") && word.len() > 3 {
        word[..word.len() - 1].to_string()
    } else {
        word.to_string()
    }
}

/// Tokens back as words, for the report.
fn spoken(tokens: &[Token]) -> String {
    tokens
        .iter()
        .map(|t| match t {
            Token::Word { text, .. } => text.clone(),
            Token::Number(n) => n.to_string(),
            Token::Point(v) => format!(
                "({})",
                v.iter().map(f64::to_string).collect::<Vec<_>>().join(", ")
            ),
            Token::Comma => ",".into(),
        })
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" ,", ",")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracer_scene::node::Node;

    /// A reading as the exact keys it writes, to check key by key.
    struct Keys {
        objects: Vec<(String, Node)>,
        camera: Option<Node>,
        ground: Option<Node>,
        unread: Vec<(String, String)>,
    }

    fn keys(reading: Reading) -> Keys {
        Keys {
            objects: reading
                .objects
                .iter()
                .map(|(at, o)| (at.clone(), o.to_node()))
                .collect(),
            camera: reading.camera.map(|c| c.to_node()),
            ground: reading.ground.map(Node::Str),
            unread: reading.unread,
        }
    }

    fn read_text(text: &str) -> (Keys, Report) {
        let mut r = Report::default();
        (keys(read("scene", text, Understanding::Strict, &mut r)), r)
    }

    fn num(n: f64) -> Node {
        Node::Num(n)
    }

    fn read_loosely(text: &str) -> (Keys, Report) {
        let mut r = Report::default();
        (
            keys(read("scene", text, Understanding::BestEffort, &mut r)),
            r,
        )
    }

    fn center(reading: &Keys) -> Option<&Node> {
        reading.objects[0].1.get("cells").and_then(|c| c.get("3,3"))
    }

    #[test]
    fn a_grid_with_no_count_is_guessed_only_with_best_effort() {
        let text = "A grid of red and blue spheres.";
        let (strict, r) = read_text(text);
        assert!(strict.objects.is_empty(), "{r}");
        let (loose, r) = read_loosely(text);
        let grid = loose.objects[0].1.get("grid").unwrap();
        assert_eq!(grid.get("rows"), Some(&num(5.0)), "{r}");
        assert!(
            r.entries
                .iter()
                .any(|e| e.kind == Kind::Invented && e.message.contains("5 by 5")),
            "{r}"
        );
    }

    #[test]
    fn sizes_compared_exactly_and_vaguely() {
        let (reading, r) =
            read_text("A 5x5 grid of spheres. The center sphere is gold and 50% larger.");
        assert_eq!(
            center(&reading).and_then(|c| c.get("scale")),
            Some(&num(1.5)),
            "{r}"
        );
        // "much larger" is a guess: reported in strict reading, guessed with best effort.
        let text = "A 5x5 grid of spheres. The center sphere is much larger.";
        let (strict, r) = read_text(text);
        assert!(center(&strict).is_none(), "{r}");
        assert!(
            r.entries
                .iter()
                .any(|e| e.kind == Kind::Unknown && e.message.contains("much larger")),
            "{r}"
        );
        let (loose, r) = read_loosely(text);
        assert_eq!(
            center(&loose).and_then(|c| c.get("scale")),
            Some(&num(2.0)),
            "{r}"
        );
        // The rest compared with the one that differs: the middle is 1.5 times them.
        let (reading, r) = read_text(
            "A 5x5 grid of balls with a gold one in the middle. The other balls are smaller than the gold ball by a third.",
        );
        assert_eq!(
            center(&reading).and_then(|c| c.get("scale")),
            Some(&num(1.5)),
            "{r}"
        );
    }

    #[test]
    fn a_size_compared_with_another_thing() {
        let (reading, r) = read_text(
            "A 5x5 grid of spheres, each 0.4 m across. The middle sphere is gold and twice as large. \
             A cube 50% larger than the gold sphere.",
        );
        let cube = reading
            .objects
            .iter()
            .find(|(_, o)| o.get("name") == Some(&Node::Str("cube".into())))
            .unwrap();
        assert_eq!(cube.1.get("size"), Some(&num(1.2)), "{r}");
    }

    #[test]
    fn color_rules_people_say() {
        let (reading, r) =
            read_text("A 5x5 grid of blue and red spheres, the one in each corner being red.");
        let colors = reading.objects[0].1.get("color");
        assert_eq!(
            colors,
            Some(&Node::List(vec![
                Node::Str("red".into()),
                Node::Str("blue".into())
            ])),
            "{r}"
        );
        // Impossible taken literally: read as a checkerboard, with a note.
        let (reading, r) = read_text(
            "A 5x5 grid of red and blue balls. No red ball and blue ball are adjacent vertically or horizontally.",
        );
        assert!(reading.objects[0].1.get("color").is_some(), "{r}");
        assert!(
            r.entries
                .iter()
                .any(|e| e.kind == Kind::Warning && e.message.contains("checkerboard")),
            "{r}"
        );
    }

    #[test]
    fn a_thing_named_before_the_grid_it_is_the_middle_of() {
        let (reading, r) =
            read_loosely("A gold ball exists in the middle of a grid of red and blue spheres.");
        assert_eq!(reading.objects.len(), 1, "{r}");
        assert_eq!(
            center(&reading).and_then(|c| c.get("is")),
            Some(&Node::Str("gold".into())),
            "{r}"
        );
        assert_eq!(
            reading.objects[0].1.get("of"),
            Some(&Node::Str("ball".into())),
            "{r}"
        );
    }

    fn beside(reading: &Keys, name: &str, key: &str) -> Option<Node> {
        reading
            .objects
            .iter()
            .find(|(_, o)| o.get("name") == Some(&Node::Str(name.into())))
            .and_then(|(_, o)| o.get(key).cloned())
    }

    /// A side relation as written: the name alone, or with how far.
    fn to(object: &str, by: Option<f64>) -> Option<Node> {
        Some(match by {
            None => object.into(),
            Some(m) => Node::map([("object", object.into()), ("by", num(m))]),
        })
    }

    #[test]
    fn things_beside_other_things() {
        for (text, key) in [
            (
                "A red sphere. A cube to the right of the sphere.",
                "right_of",
            ),
            (
                "A red sphere. A cube sits off to the left of the red sphere.",
                "left_of",
            ),
            (
                "A red sphere. In front of the sphere is a cube.",
                "in_front_of",
            ),
            ("A red sphere. There is a cube behind the sphere.", "behind"),
        ] {
            let (reading, r) = read_text(text);
            assert_eq!(
                beside(&reading, "cube", key),
                to("red sphere", None),
                "{text}\n{r}"
            );
        }
        // With no thing named, beside what came before.
        let (reading, r) = read_text("A 5x5 grid of spheres. An ice cube stands off to the right.");
        assert_eq!(
            beside(&reading, "cube", "right_of"),
            to("sphere", None),
            "{r}"
        );
    }

    #[test]
    fn how_far_beside() {
        let (reading, r) = read_text("A sphere. A cube to the right of the sphere by 2 meters.");
        assert_eq!(
            beside(&reading, "cube", "right_of"),
            to("sphere", Some(2.0)),
            "{r}"
        );
        // A share of a grid's spacing, beside its middle cell.
        let (reading, r) = read_text(
            "A 5x5 grid of balls, 2 m apart. Over to the right of the center ball by about half the distance between the balls there is an ice cube.",
        );
        assert_eq!(
            beside(&reading, "cube", "right_of"),
            to("ball[3,3]", Some(1.0)),
            "{r}"
        );
    }

    #[test]
    fn a_grid_named_before_it_is_described() {
        let (reading, r) = read_text(
            "There's a block of ice to the right of this grid. This is a five by five grid, composed of rubber balls.",
        );
        assert_eq!(
            beside(&reading, "block", "right_of"),
            to("ball", None),
            "{r}"
        );
        assert_eq!(reading.objects.len(), 2, "{r}");
    }

    #[test]
    fn a_grid_shape_with_no_grid_named_repeats_the_thing() {
        let (reading, r) = read_text(
            "There is a five by five square, at the intersection of each square point we have a ball, and the balls are red and blue.",
        );
        let grid = &reading.objects[0].1;
        assert_eq!(
            grid.get("grid").and_then(|g| g.get("rows")),
            Some(&num(5.0)),
            "{r}"
        );
        assert_eq!(
            grid.get("color")
                .map(|c| matches!(c, Node::List(l) if l.len() == 2)),
            Some(true),
            "{r}"
        );
    }

    #[test]
    fn a_fact_set_off_by_a_comma_describes_the_thing_after_it() {
        let (reading, r) = read_loosely(
            "There is a grid of red and blue spheres, five units on a side, in the middle at position (3,3) there is a larger gold sphere.",
        );
        let cell = center(&reading).unwrap();
        assert_eq!(cell.get("scale"), Some(&num(1.5)), "{r}");
        assert_eq!(reading.objects[0].1.get("at"), None, "{r}");
    }

    #[test]
    fn a_grid_with_spacing_size_center_and_floor() {
        let (reading, r) = read_text(
            "A 5 by 5 grid of spheres, each 0.4 meters across, spaced 1 meter apart,\n\
             centered at the origin and resting on a white floor.",
        );
        assert!(r.entries.is_empty(), "{r}");
        let grid = &reading.objects[0].1;
        let layout = grid.get("grid").unwrap();
        assert_eq!(layout.get("rows"), Some(&num(5.0)));
        assert_eq!(layout.get("spacing"), Some(&num(1.0)));
        assert_eq!(grid.get("of"), Some(&Node::Str("sphere".into())));
        assert_eq!(grid.get("size"), Some(&num(0.4)));
        // The origin is a place on the floor: (x, z).
        assert_eq!(grid.get("at"), Some(&Node::List(vec![num(0.0), num(0.0)])));
        assert_eq!(reading.ground, Some(Node::Str("white".into())));
    }

    #[test]
    fn later_sentences_change_the_grid_and_one_cell() {
        let (reading, r) = read_text(
            "A 3 by 3 grid of spheres. The spheres alternate red and blue like a checkerboard. \
             The sphere at row 2, column 2 is gold and twice as large.",
        );
        assert!(r.entries.is_empty(), "{r}");
        let grid = &reading.objects[0].1;
        assert_eq!(
            grid.get("color"),
            Some(&Node::List(vec![
                Node::Str("red".into()),
                Node::Str("blue".into())
            ]))
        );
        let cell = grid.get("cells").and_then(|c| c.get("2,2")).unwrap();
        assert_eq!(cell.get("is"), Some(&Node::Str("gold".into())));
        assert_eq!(cell.get("scale"), Some(&num(2.0)));
    }

    #[test]
    fn the_same_cell_in_other_words() {
        for text in [
            "The middle one is gold and double the size.",
            "The center sphere is made of gold and is scaled to twice its size.",
            "The one right in the middle of the grid is different: it is made of gold, and it is twice the size of the others.",
            "Make the sphere in the third row and third column gold and twice as big.",
        ] {
            let (reading, r) = read_text(&format!("A 5x5 grid of spheres. {text}"));
            let cell = reading.objects[0].1.get("cells").and_then(|c| c.get("3,3"));
            assert!(
                cell.is_some_and(|c| c.get("scale") == Some(&num(2.0))),
                "{text}\n{r}"
            );
        }
    }

    #[test]
    fn objects_at_points_and_the_camera() {
        let (reading, r) = read_text(
            "A glass cube 1 meter on a side sits at (3, 0.5, 0). \
             The camera is at (0, 4, 8) looking at the origin.",
        );
        assert!(r.entries.is_empty(), "{r}");
        let cube = &reading.objects[0].1;
        assert_eq!(cube.get("name"), Some(&Node::Str("cube".into())));
        assert_eq!(cube.get("is"), Some(&Node::Str("glass cube".into())));
        assert_eq!(cube.get("size"), Some(&num(1.0)));
        assert_eq!(
            cube.get("at"),
            Some(&Node::List(vec![num(3.0), num(0.5), num(0.0)]))
        );
        let camera = reading.camera.unwrap();
        assert_eq!(
            camera.get("position"),
            Some(&Node::List(vec![num(0.0), num(4.0), num(8.0)]))
        );
        assert_eq!(camera.get("look_at"), Some(&Node::List(vec![num(0.0); 3])));
    }

    #[test]
    fn pronouns_name_the_last_thing_and_the_last_group() {
        let (reading, r) = read_text(
            "Make a grid of spheres. It is 5 by 5. They are 0.4 meters across. Next, add a glass cube. \
             It sits at (3, 0.5, 0). Put the camera at (0, 4, 8). It looks at the origin.",
        );
        assert!(r.entries.is_empty(), "{r}");
        assert_eq!(reading.objects[0].1.get("size"), Some(&num(0.4)));
        assert!(reading.objects[1].1.get("at").is_some());
        assert!(reading.camera.unwrap().get("look_at").is_some());
    }

    #[test]
    fn what_is_not_understood_is_reported_with_its_words() {
        let (reading, r) =
            read_text("A red cube, humming softly. The dragon is asleep. A boy opens a mailbox.");
        assert!(
            r.of(Kind::Unknown)
                .any(|e| e.message.contains("\"humming softly\"")),
            "{r}"
        );
        // Sentences naming nothing tracer knows are unread whole.
        assert_eq!(reading.unread.len(), 2, "{:?}", reading.unread);
        assert_eq!(reading.objects.len(), 1);
    }

    #[test]
    fn a_comparison_adds_no_thing_of_its_own_but_a_wish_does() {
        let (reading, r) =
            read_text("A big red cube sits there like a square. I'd like a white floor.");
        assert_eq!(reading.objects.len(), 1, "{r}");
        assert!(
            r.of(Kind::NotYet)
                .any(|e| e.message.contains("a comparison")),
            "{r}"
        );
        assert_eq!(reading.ground, Some(Node::Str("white".into())), "{r}");
    }

    #[test]
    fn unknown_things_and_qualifying_words_are_reported_by_kind() {
        let (_, r) = read_text("A red cube with a staircase behind it. A blue cube, not glossy.");
        assert!(
            r.of(Kind::Unknown).any(|e| e
                .message
                .contains("'staircase': a thing tracer doesn't know yet")),
            "{r}"
        );
        assert!(
            r.of(Kind::NotYet).any(|e| e
                .message
                .contains("'not' (a negation): noted, not used yet")),
            "{r}"
        );
    }

    /// The value of one key of the object named `name`.
    fn key<'a>(reading: &'a Keys, name: &str, key: &str) -> Option<&'a Node> {
        reading
            .objects
            .iter()
            .find(|(_, o)| o.get("name") == Some(&Node::Str(name.into())))
            .and_then(|(_, o)| o.get(key))
    }

    #[test]
    fn things_resting_on_other_things() {
        for text in [
            "A blue block. A yellow cube on top of the blue block.",
            "A blue block. A yellow cube sits atop the block.",
            "A blue block. A yellow cube rests on the block.",
            "A blue block. On top of it is a yellow cube.",
            "A blue block. A yellow cube on top.",
        ] {
            let (reading, r) = read_text(text);
            assert_eq!(
                key(&reading, "yellow cube", "on"),
                Some(&"blue block".into()),
                "{text}\n{r}"
            );
        }
        // Resting on the floor is where things rest anyway; its words describe it.
        let (reading, r) = read_text("A red cube resting on a white floor.");
        assert_eq!(key(&reading, "red cube", "on"), None, "{r}");
        assert_eq!(reading.ground, Some("white".into()), "{r}");
    }

    #[test]
    fn that_in_a_relation_names_the_thing_before_it() {
        let (reading, r) = read_text(
            "A blue block. On top of the blue block is a yellow cube, and behind that there is a white cube.",
        );
        assert_eq!(
            key(&reading, "white cube", "behind"),
            Some(&"yellow cube".into()),
            "{r}"
        );
    }

    #[test]
    fn a_piece_named_by_its_color_is_the_thing_of_that_color() {
        let (reading, r) =
            read_text("A red block and a blue cube. A yellow cube on top of the blue piece.");
        assert_eq!(
            key(&reading, "yellow cube", "on"),
            Some(&"blue cube".into()),
            "{r}"
        );
    }

    #[test]
    fn next_to_means_to_the_right() {
        let (reading, r) = read_text("A red block. Next to that is a blue cube.");
        assert_eq!(
            key(&reading, "blue cube", "right_of"),
            Some(&"red block".into()),
            "{r}"
        );
    }

    #[test]
    fn a_plural_with_no_number_describes_every_thing_of_its_kind() {
        let (reading, r) = read_text("A red block. A blue cube. All blocks are glossy.");
        assert_eq!(reading.objects.len(), 2, "no new things: {r}");
        assert_eq!(
            key(&reading, "red block", "is"),
            Some(&"red glossy block".into()),
            "{r}"
        );
        assert_eq!(
            key(&reading, "blue cube", "is"),
            Some(&"blue glossy cube".into()),
            "a cube is a block: {r}"
        );
        // Said of nothing described: reported, not drawn as a guessed grid.
        let (reading, r) = read_loosely("Some wooden spheres.");
        assert!(reading.objects.is_empty(), "{r}");
        assert!(
            r.entries.iter().any(|e| e.message.contains("how many")),
            "{r}"
        );
    }

    #[test]
    fn a_count_with_no_grid_is_one_row() {
        let (reading, r) = read_loosely("Three red cubes.");
        let grid = key(&reading, "red cube", "grid").expect("a row of cubes");
        assert_eq!(grid.get("rows"), Some(&num(1.0)), "{r}");
        assert_eq!(grid.get("columns"), Some(&num(3.0)), "{r}");
    }

    #[test]
    fn a_noun_before_a_noun_says_what_kind() {
        let (reading, r) = read_text("A red stair step.");
        assert_eq!(reading.objects.len(), 1, "{r}");
        assert_eq!(
            key(&reading, "red step", "is"),
            Some(&"red step".into()),
            "{r}"
        );
    }

    #[test]
    fn a_thing_said_to_be_a_new_one_is_one_thing() {
        let (reading, r) = read_text("The lowest step is a red rectangle.");
        assert_eq!(reading.objects.len(), 1, "{r}");
        assert_eq!(
            key(&reading, "red step", "is"),
            Some(&"red step".into()),
            "{r}"
        );
    }

    #[test]
    fn sizes_along_each_direction() {
        let size = |n: &[f64]| Some(Node::nums(n));
        for (text, want) in [
            (
                "A red block 20 cm wide, 20 cm tall and 40 cm deep.",
                size(&[0.2, 0.2, 0.4]),
            ),
            (
                "A red block 20 cm wide and tall and 40 cm deep.",
                size(&[0.2, 0.2, 0.4]),
            ),
            (
                "One unit is 20 cm. A red block 1 by 2 by 2 units.",
                size(&[0.2, 0.4, 0.4]),
            ),
            (
                "One unit is 20 cm. A red block 1 unit wide and three tall.",
                size(&[0.2, 0.6, 0.2]),
            ),
            (
                "One unit is 20 cm. A red block with a height of two.",
                size(&[0.2, 0.4, 0.2]),
            ),
            (
                "A red block 20 cm wide and tall and twice as deep as it is wide.",
                size(&[0.2, 0.2, 0.4]),
            ),
        ] {
            let (reading, r) = read_text(text);
            assert_eq!(
                key(&reading, "red block", "size"),
                want.as_ref(),
                "{text}\n{r}"
            );
        }
        // Anything but a block given one length has it on every side.
        let (reading, r) = read_text("A sphere 40 cm wide.");
        assert_eq!(key(&reading, "sphere", "size"), Some(&num(0.4)), "{r}");
        // With no unit said, a unit is a cube's size.
        let (reading, r) = read_text("A cube 20 cm on a side. A block 2 units tall.");
        assert_eq!(
            key(&reading, "block", "size"),
            size(&[0.2, 0.4, 0.2]).as_ref(),
            "{r}"
        );
    }

    #[test]
    fn sizes_compared_with_other_things() {
        let (reading, r) = read_text(
            "A red block 20 cm on a side. A green block twice as tall as the red one. A blue block of the same size.",
        );
        assert_eq!(
            key(&reading, "green block", "size"),
            Some(&Node::nums(&[0.2, 0.4, 0.2])),
            "{r}"
        );
        assert_eq!(
            key(&reading, "blue block", "size"),
            Some(&Node::nums(&[0.2, 0.4, 0.2])),
            "same as the one before: {r}"
        );
    }

    #[test]
    fn places_on_a_top() {
        let at = |object: &str, region: &str| {
            Node::map([("object", object.into()), ("at", region.into())])
        };
        let (reading, r) = read_text(
            "A blue block. On top of the blue block, a yellow cube sits at the front, and a white cube sits at the back.",
        );
        assert_eq!(
            key(&reading, "yellow cube", "on"),
            Some(&at("blue block", "front")),
            "{r}"
        );
        assert_eq!(
            key(&reading, "white cube", "on"),
            Some(&at("blue block", "back")),
            "{r}"
        );
        let (reading, r) =
            read_text("A blue block. A yellow cube is on the front of the blue block.");
        assert_eq!(
            key(&reading, "yellow cube", "on"),
            Some(&at("blue block", "front")),
            "{r}"
        );
        let (reading, r) =
            read_text("A blue block. On top of the blue block is a yellow cube closest to us.");
        assert_eq!(
            key(&reading, "yellow cube", "on"),
            Some(&at("blue block", "front")),
            "{r}"
        );
    }

    #[test]
    fn ordinals_name_things_of_their_own() {
        let (reading, r) = read_text(
            "The first step is a red block. The second step is a blue block. The first step is glossy.",
        );
        assert_eq!(reading.objects.len(), 2, "{r}");
        assert_eq!(
            key(&reading, "red step", "is"),
            Some(&"red glossy step".into()),
            "{r}"
        );
        assert_eq!(
            key(&reading, "blue step", "is"),
            Some(&"blue step".into()),
            "{r}"
        );
    }

    #[test]
    fn generic_and_order_words_are_never_corrected() {
        for text in [
            "A red block. The next thing is a blue cube.",
            "A red block. The tallest piece is a blue block.",
        ] {
            let (_, r) = read_text(text);
            assert!(
                !r.entries.iter().any(|e| e.message.contains("read \"")),
                "{text}\n{r}"
            );
        }
    }

    #[test]
    fn plurals_become_singular() {
        assert_eq!(singular("spheres"), "sphere");
        assert_eq!(singular("boxes"), "box");
        assert_eq!(singular("berries"), "berry");
        assert_eq!(singular("glass"), "glass");
    }
}
