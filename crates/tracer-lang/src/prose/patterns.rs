//! What prose says, found by phrasing tables: each kind of fact (a grid's
//! shape, a size, a spacing, a place, colors, which cell, a scale, where the
//! camera looks) lists the ways people say it, and a phrasing matches
//! anywhere in a sentence, in any tense or voice, because words compare by
//! stem and words that carry nothing ("the", "is", "exactly") are skipped.
//!
//! A phrasing is words separated by spaces: `a|b` either word, `[x] [y]` words
//! that may be left out, `{slot}` a value (see `Slot`). Phrasings are written
//! in plain words and stemmed when first used.

use super::words::{Token, stem};
use std::sync::LazyLock;
use tracer_scene::color;
use tracer_scene::relation::Side;
use tracer_scene::units;

/// A place in prose. "the origin" and "x 3, z 1" are on the floor; a point
/// with three numbers is exact.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Floor(f64, f64),
    Exact([f64; 3]),
}

/// A thing's three dimensions, as people name them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Axis {
    Width,
    Height,
    Depth,
}

impl Axis {
    /// Width, height and depth are x, y and z.
    pub fn index(self) -> usize {
        self as usize
    }
}

/// A length as said: in meters, or in units the speaker uses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Length {
    Meters(f64),
    Units(f64),
}

/// Which member of a group: "the middle one", "row 3, column 3".
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cell {
    Center,
    At(usize, usize),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fact {
    Grid(usize, usize),
    /// Across, in meters.
    Size(f64),
    /// One or more dimensions: "20 cm wide", "2 units deep", "a height of
    /// two", "20 cm wide and tall".
    Dim(&'static [Axis], Length),
    /// A place on what the thing rests on ("at the front", "closest to us"),
    /// with that thing when named ("on the front of the blue block").
    Region(&'static str, Option<Named>),
    /// All three in units, width by height by depth: "1 by 2 by 2 units".
    Dims([f64; 3]),
    /// The length one unit stands for: "one unit is 20 centimeters".
    Unit(f64),
    /// One dimension as times another thing's ("twice as tall as the red
    /// one"), or its own other one ("twice as deep as it is wide").
    Ratio(f64, Axis, Option<Named>, Axis),
    /// The same size and shape as another thing, or the one before.
    SameSize(Option<Named>),
    Spacing(f64),
    At(Place),
    /// Colors that alternate over a group.
    Colors(Vec<String>),
    /// Words that only confirm an alternating pattern ("like a checkerboard").
    Alternating,
    Cell(Cell),
    Scale(f64),
    /// A size compared with another thing's ("50% larger than the gold
    /// sphere") or, with no other thing, with its own kind ("larger").
    Relative(Amount, Option<Named>),
    /// The color of a checkerboard's corners: "the one in each corner being red".
    Corners(String),
    /// "No red ball and blue ball are adjacent": taken literally only one color
    /// could be used, so it is read as alternating colors.
    NotAdjacent,
    /// Beside another thing ("to the right of the grid"), or with no thing
    /// named ("off to the right"), beside what came before.
    Beside(Side, Option<Named>),
    /// The space between things beside each other.
    Gap(Gap),
    /// Resting on another thing ("on top of the blue block"), or with no
    /// thing named ("on top"), on what came before.
    On(Option<Named>),
    /// Where the camera looks: a place, or "the grid" (a noun's stem).
    LookAt(Target),
    /// Where the camera is: "from (0, 4, 8)".
    From(Place),
}

impl Fact {
    /// Whether the fact lays out a group: its shape, spacing or colors.
    pub fn is_layout(&self) -> bool {
        matches!(
            self,
            Fact::Grid(..)
                | Fact::Spacing(_)
                | Fact::Colors(_)
                | Fact::Alternating
                | Fact::NotAdjacent
                | Fact::Corners(_)
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Place(Place),
    Thing(String),
}

/// A thing named in a comparison: its noun (singular) and the describing
/// words before it ("the bigger central gold sphere": sphere, [gold]).
#[derive(Clone, Debug, PartialEq)]
pub struct Named {
    pub noun: String,
    pub words: Vec<String>,
}

/// How much, said exactly ("50% larger") or vaguely ("much larger"); a vague
/// amount is a guess, made only when reading with best effort.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Amount {
    Exact(f64),
    Vague(f64),
}

/// Space between two things: a length, or a share of a grid's spacing
/// ("half the distance between the balls").
#[derive(Clone, Debug, PartialEq)]
pub enum Gap {
    Length(f64),
    Spacing(f64, Named),
}

/// Guesses for vague comparisons: times the size of what is compared.
const MUCH_LARGER: f64 = 2.0;
const LARGER: f64 = 1.5;
const SLIGHTLY_LARGER: f64 = 1.2;
const SMALLER: f64 = 0.67;

/// A fact and the tokens it was read from.
pub struct Found {
    pub fact: Fact,
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug)]
enum Slot {
    Len(f64),
    Count(usize),
    Num(f64),
    Place(Place),
    Colors(Vec<String>),
    Mult(f64),
    Ordinal(usize),
    Target(Target),
    Named(Named),
    Color(String),
}

type Make = fn(&[Slot]) -> Option<Fact>;

fn len(s: &[Slot], i: usize) -> Option<f64> {
    match s.get(i)? {
        Slot::Len(v) => Some(*v),
        _ => None,
    }
}

fn count(s: &[Slot], i: usize) -> Option<usize> {
    match s.get(i)? {
        Slot::Count(v) | Slot::Ordinal(v) => Some(*v),
        _ => None,
    }
}

fn mult(s: &[Slot], i: usize) -> Option<f64> {
    match s.get(i)? {
        Slot::Mult(v) => Some(*v),
        Slot::Num(v) => Some(*v),
        _ => None,
    }
}

fn place(s: &[Slot], i: usize) -> Option<Place> {
    match s.get(i)? {
        Slot::Place(p) => Some(p.clone()),
        _ => None,
    }
}

/// The phrasings of each fact.
const PHRASINGS: &[(&str, Make)] = &[
    // A grid's shape.
    (
        "{count} by|x {count} [grid|square|array|arrangement]",
        |s| Some(Fact::Grid(count(s, 0)?, count(s, 1)?)),
    ),
    ("{count} row [and|of|by] {count} [column|each|wide]", |s| {
        Some(Fact::Grid(count(s, 0)?, count(s, 1)?))
    }),
    ("{count} wide and|by {count} deep|long", |s| {
        Some(Fact::Grid(count(s, 1)?, count(s, 0)?))
    }),
    ("{count} on a|each|every side", |s| {
        Some(Fact::Grid(count(s, 0)?, count(s, 0)?))
    }),
    // "five units on a side" lays out a grid; "1 unit on a side" is a size.
    ("{count} unit on a|each|every side", |s| {
        let n = count(s, 0).filter(|&n| n > 1)?;
        Some(Fact::Grid(n, n))
    }),
    ("{num} unit|block|cube on a|each|every side", |s| {
        let n = num(s, 0)?;
        Some(Fact::Dims([n, n, n]))
    }),
    // Size, across.
    ("{len} [in] across|diameter|size|thick", |s| {
        Some(Fact::Size(len(s, 0)?))
    }),
    ("diameter|size [of] {len} [across]", |s| {
        Some(Fact::Size(len(s, 0)?))
    }),
    // One dimension, in lengths or in units ("1 unit wide and three tall").
    ("{len} wide and tall|high", |s| {
        dim(&[Axis::Width, Axis::Height], Length::Meters(len(s, 0)?))
    }),
    ("{len} wide and deep", |s| {
        dim(&[Axis::Width, Axis::Depth], Length::Meters(len(s, 0)?))
    }),
    ("{len} wide", |s| {
        dim(&[Axis::Width], Length::Meters(len(s, 0)?))
    }),
    ("{len} tall|high", |s| {
        dim(&[Axis::Height], Length::Meters(len(s, 0)?))
    }),
    ("{len} deep", |s| {
        dim(&[Axis::Depth], Length::Meters(len(s, 0)?))
    }),
    ("width [of] {len}", |s| {
        dim(&[Axis::Width], Length::Meters(len(s, 0)?))
    }),
    ("height [of] {len}", |s| {
        dim(&[Axis::Height], Length::Meters(len(s, 0)?))
    }),
    ("depth [of] {len}", |s| {
        dim(&[Axis::Depth], Length::Meters(len(s, 0)?))
    }),
    ("{num} [unit|block|cube] wide", |s| {
        dim(&[Axis::Width], Length::Units(num(s, 0)?))
    }),
    ("{num} [unit|block|cube] tall|high", |s| {
        dim(&[Axis::Height], Length::Units(num(s, 0)?))
    }),
    ("{num} [unit|block|cube] deep", |s| {
        dim(&[Axis::Depth], Length::Units(num(s, 0)?))
    }),
    ("width [of] {num} [unit|block|cube]", |s| {
        dim(&[Axis::Width], Length::Units(num(s, 0)?))
    }),
    ("height [of] {num} [unit|block|cube]", |s| {
        dim(&[Axis::Height], Length::Units(num(s, 0)?))
    }),
    ("depth [of] {num} [unit|block|cube]", |s| {
        dim(&[Axis::Depth], Length::Units(num(s, 0)?))
    }),
    ("{num} by {num} by {num} [unit]", |s| {
        Some(Fact::Dims([num(s, 0)?, num(s, 1)?, num(s, 2)?]))
    }),
    ("[one|a] unit is|equals|means {len}", |s| {
        Some(Fact::Unit(len(s, 0)?))
    }),
    // Proportions.
    ("{mult} as tall|high as {thing}", |s| {
        ratio(s, Axis::Height, Axis::Height)
    }),
    ("{mult} as wide as {thing}", |s| {
        ratio(s, Axis::Width, Axis::Width)
    }),
    ("{mult} as deep as {thing}", |s| {
        ratio(s, Axis::Depth, Axis::Depth)
    }),
    ("{mult} as deep as it is wide", |s| {
        own_ratio(s, Axis::Depth, Axis::Width)
    }),
    ("{mult} as tall|high as it is wide", |s| {
        own_ratio(s, Axis::Height, Axis::Width)
    }),
    ("{mult} as wide as it is tall|high", |s| {
        own_ratio(s, Axis::Width, Axis::Height)
    }),
    ("{mult} as deep as it is tall|high", |s| {
        own_ratio(s, Axis::Depth, Axis::Height)
    }),
    ("[of] same size|shape as {thing}", |s| {
        Some(Fact::SameSize(named(s, 0)))
    }),
    ("[of] same size|shape", |_| Some(Fact::SameSize(None))),
    // Places on a top.
    ("on [the] front [half|part|end] of {thing}", |s| {
        region("front", s)
    }),
    ("on [the] back|rear [half|part|end] of {thing}", |s| {
        region("back", s)
    }),
    ("on [the] left [half|part|end] of {thing}", |s| {
        region("left", s)
    }),
    ("on [the] right [half|part|end] of {thing}", |s| {
        region("right", s)
    }),
    ("at|in|toward [the] front", |s| region("front", s)),
    ("at|in|toward [the] back|rear", |s| region("back", s)),
    ("closest|nearest to us|me|viewer|camera", |s| {
        region("front", s)
    }),
    ("farthest|furthest from us|me|viewer|camera", |s| {
        region("back", s)
    }),
    ("radius [of] {len}", |s| Some(Fact::Size(2.0 * len(s, 0)?))),
    ("{len} radius", |s| Some(Fact::Size(2.0 * len(s, 0)?))),
    ("{len} on|to|per a|each|every|one side", |s| {
        Some(Fact::Size(len(s, 0)?))
    }),
    ("side [length] [of] {len}", |s| Some(Fact::Size(len(s, 0)?))),
    // Spacing.
    (
        "space|spacing [between] [them|each] [of] {len} [apart] [from] [center] [to] [center]",
        |s| Some(Fact::Spacing(len(s, 0)?)),
    ),
    ("{len} apart [from] [center] [to] [center]", |s| {
        Some(Fact::Spacing(len(s, 0)?))
    }),
    (
        "{len} between [the] [center] [of] [neighboring|adjacent] [them|neighbor|sphere|ball|one]",
        |s| Some(Fact::Spacing(len(s, 0)?)),
    ),
    ("{len} from each other", |s| Some(Fact::Spacing(len(s, 0)?))),
    ("on a {len} grid", |s| Some(Fact::Spacing(len(s, 0)?))),
    // Place.
    ("center|middle of the grid at|on {place}", |s| {
        Some(Fact::At(place(s, 0)?))
    }),
    ("center at|on {place}", |s| Some(Fact::At(place(s, 0)?))),
    ("position|location [of|at|on] {place}", |s| {
        Some(Fact::At(place(s, 0)?))
    }),
    ("at|on {place}", |s| Some(Fact::At(place(s, 0)?))),
    // Which cell.
    ("row {count} [and] column {count}", |s| {
        Some(Fact::Cell(Cell::At(count(s, 0)?, count(s, 1)?)))
    }),
    ("column {count} [and] row {count}", |s| {
        Some(Fact::Cell(Cell::At(count(s, 1)?, count(s, 0)?)))
    }),
    ("in|at {ordinal} row and [in] [the] {ordinal} column", |s| {
        Some(Fact::Cell(Cell::At(count(s, 0)?, count(s, 1)?)))
    }),
    ("{ordinal} row [and] {ordinal} column", |s| {
        Some(Fact::Cell(Cell::At(count(s, 0)?, count(s, 1)?)))
    }),
    (
        "in|at the [very] center|middle [of] [the] [grid|them]",
        |_| Some(Fact::Cell(Cell::Center)),
    ),
    // Colors.
    (
        "alternate|alternately|alternating [in] [color] [between] {colors}",
        |s| colors(s),
    ),
    ("color [alternately] {colors}", |s| colors(s)),
    ("{colors}", |s| colors(s)),
    (
        "[just] like [the] [square] [on|of] a checkerboard|chessboard",
        |_| Some(Fact::Alternating),
    ),
    ("[as] [if] [they] [be] on a chess board", |_| {
        Some(Fact::Alternating)
    }),
    ("in a checkerboard|chessboard|alternating pattern", |_| {
        Some(Fact::Alternating)
    }),
    ("checkerboard|chessboard [pattern] [of]", |_| {
        Some(Fact::Alternating)
    }),
    ("alternate|alternately|alternating", |_| {
        Some(Fact::Alternating)
    }),
    // Sizes compared.
    (
        "[size] [of] {num} percent larger|bigger than {thing}",
        |s| relative(Amount::Exact(1.0 + num(s, 0)? / 100.0), named(s, 1)),
    ),
    ("{num} percent larger|bigger", |s| {
        relative(Amount::Exact(1.0 + num(s, 0)? / 100.0), None)
    }),
    ("{num} percent smaller than {thing}", |s| {
        relative(Amount::Exact(1.0 - num(s, 0)? / 100.0), named(s, 1))
    }),
    ("{num} percent smaller", |s| {
        relative(Amount::Exact(1.0 - num(s, 0)? / 100.0), None)
    }),
    ("smaller than {thing} by {num}", |s| {
        relative(Amount::Exact(1.0 - num(s, 1)?), named(s, 0))
    }),
    ("{num} to {num} as large|big as {thing}", |s| {
        relative(Amount::Exact((num(s, 0)? + num(s, 1)?) / 2.0), named(s, 2))
    }),
    ("{num} as large|big as {thing}", |s| {
        relative(Amount::Exact(num(s, 0)?), named(s, 1))
    }),
    ("[about] the size of {thing}", |s| {
        relative(Amount::Exact(1.0), named(s, 0))
    }),
    ("much|far larger|bigger than {thing}", |s| {
        relative(Amount::Vague(MUCH_LARGER), named(s, 0))
    }),
    ("much|far larger|bigger", |_| {
        relative(Amount::Vague(MUCH_LARGER), None)
    }),
    ("slightly|little larger|bigger than {thing}", |s| {
        relative(Amount::Vague(SLIGHTLY_LARGER), named(s, 0))
    }),
    ("slightly|little larger|bigger", |_| {
        relative(Amount::Vague(SLIGHTLY_LARGER), None)
    }),
    ("larger|bigger than {thing}", |s| {
        relative(Amount::Vague(LARGER), named(s, 0))
    }),
    ("larger|bigger", |_| relative(Amount::Vague(LARGER), None)),
    ("smaller than {thing}", |s| {
        relative(Amount::Vague(SMALLER), named(s, 0))
    }),
    ("smaller", |_| relative(Amount::Vague(SMALLER), None)),
    // Beside. "the" and "a" are skipped wherever they fall.
    (
        "[off] [over] [out] to right of {thing} [all] [way] [on|to] [right] [side]",
        |s| beside(Side::Right, s),
    ),
    (
        "[off] [over] [out] to left of {thing} [all] [way] [on|to] [left] [side]",
        |s| beside(Side::Left, s),
    ),
    ("[off] [over] [out] to right [side]", |s| {
        beside(Side::Right, s)
    }),
    ("[off] [over] [out] to left [side]", |s| {
        beside(Side::Left, s)
    }),
    ("right of {thing}", |s| beside(Side::Right, s)),
    ("left of {thing}", |s| beside(Side::Left, s)),
    ("in front of {thing}", |s| beside(Side::Front, s)),
    // No side said: to the right, the way a row is read.
    ("next to|beside {thing}", |s| beside(Side::Right, s)),
    ("behind|beyond {thing}", |s| beside(Side::Behind, s)),
    ("in back of {thing}", |s| beside(Side::Behind, s)),
    // Resting on. "on" alone needs a thing after it ("on its end" is not).
    (
        "[resting|sitting|standing|stacked|placed] on top of {thing}",
        on,
    ),
    (
        "[resting|sitting|standing|stacked|placed] atop|onto {thing}",
        on,
    ),
    ("[resting|sitting|standing|stacked|placed] on {thing}", on),
    ("on top", on),
    (
        "by [about] {num} [of] distance|spacing|gap|space between {thing}",
        |s| match (s.first()?, named(s, 1)) {
            (Slot::Num(k), Some(n)) => Some(Fact::Gap(Gap::Spacing(*k, n))),
            _ => None,
        },
    ),
    ("by [about] {len}", |s| match s.first()? {
        Slot::Len(m) => Some(Fact::Gap(Gap::Length(*m))),
        _ => None,
    }),
    // Color rules.
    (
        "in each|every [of] [the] [four] corner [be] {color}",
        |s| match s.first()? {
            Slot::Color(c) => Some(Fact::Corners(c.clone())),
            _ => None,
        },
    ),
    (
        "no {color} {thing} and {color} {thing} [be] adjacent|touching|next [to] [each] [other] [vertically] [or] [horizontally]",
        |_| Some(Fact::NotAdjacent),
    ),
    (
        "no two {thing} [of] [the] same color [be] adjacent|touching|next [to] [each] [other] [vertically] [or] [horizontally]",
        |_| Some(Fact::Alternating),
    ),
    // Scale.
    (
        "{mult} as large|big|wide [as] [the] [rest|other] [one]",
        |s| Some(Fact::Scale(mult(s, 0)?)),
    ),
    (
        "{mult} the|its size|radius|diameter [of] [the] [other|rest]",
        |s| Some(Fact::Scale(mult(s, 0)?)),
    ),
    ("{mult} size", |s| Some(Fact::Scale(mult(s, 0)?))),
    ("scale [to|by] {mult} [its] [size]", |s| {
        Some(Fact::Scale(mult(s, 0)?))
    }),
    ("at double|twice the size", |_| Some(Fact::Scale(2.0))),
    // The camera.
    (
        "look|point|aim|face [it] at|toward|towards|on {target}",
        |s| look(s),
    ),
    ("toward|towards {target}", |s| look(s)),
    ("target [of] {target}", |s| look(s)),
    ("from {place}", |s| Some(Fact::From(place(s, 0)?))),
];

fn named(s: &[Slot], i: usize) -> Option<Named> {
    match s.get(i)? {
        Slot::Named(n) => Some(n.clone()),
        _ => None,
    }
}

fn num(s: &[Slot], i: usize) -> Option<f64> {
    match s.get(i)? {
        Slot::Num(v) | Slot::Mult(v) => Some(*v),
        _ => None,
    }
}

fn beside(side: Side, s: &[Slot]) -> Option<Fact> {
    Some(Fact::Beside(side, named(s, 0)))
}

fn dim(axes: &'static [Axis], length: Length) -> Option<Fact> {
    Some(Fact::Dim(axes, length))
}

fn region(word: &'static str, s: &[Slot]) -> Option<Fact> {
    Some(Fact::Region(word, named(s, 0)))
}

fn ratio(s: &[Slot], mine: Axis, theirs: Axis) -> Option<Fact> {
    Some(Fact::Ratio(mult(s, 0)?, mine, named(s, 1), theirs))
}

fn own_ratio(s: &[Slot], mine: Axis, theirs: Axis) -> Option<Fact> {
    Some(Fact::Ratio(mult(s, 0)?, mine, None, theirs))
}

fn on(s: &[Slot]) -> Option<Fact> {
    Some(Fact::On(named(s, 0)))
}

fn relative(amount: Amount, than: Option<Named>) -> Option<Fact> {
    Some(Fact::Relative(amount, than))
}

fn colors(s: &[Slot]) -> Option<Fact> {
    match s.first()? {
        Slot::Colors(c) => Some(Fact::Colors(c.clone())),
        _ => None,
    }
}

fn look(s: &[Slot]) -> Option<Fact> {
    match s.first()? {
        Slot::Target(t) => Some(Fact::LookAt(t.clone())),
        Slot::Place(p) => Some(Fact::LookAt(Target::Place(p.clone()))),
        _ => None,
    }
}

/// Words skipped between the words of a phrasing: they carry nothing there.
const SKIP: &[&str] = &[
    "a",
    "an",
    "the",
    "be",
    "maybe",
    "perhaps",
    "it",
    "its",
    "their",
    "them",
    "they",
    "each",
    "exactly",
    "about",
    "approximately",
    "roughly",
    "around",
    "just",
    "right",
    "very",
    "will",
    "would",
    "should",
    "can",
    "could",
    "may",
    "might",
    "must",
    "shall",
    "all",
    "so",
    "that",
    "is",
    "and",
];

/// One position of a phrasing: a word (any of its alternatives), a word that
/// may be left out, or a value.
enum Item {
    Words(Vec<String>),
    Optional(Vec<String>),
    Slot(String),
}

struct Phrasing {
    items: Vec<Item>,
    make: Make,
}

static COMPILED: LazyLock<Vec<Phrasing>> = LazyLock::new(|| {
    PHRASINGS
        .iter()
        .map(|(text, make)| Phrasing {
            items: compile(text),
            make: *make,
        })
        .collect()
});

fn alternatives(w: &str) -> Vec<String> {
    w.split('|').map(stem).collect()
}

fn compile(text: &str) -> Vec<Item> {
    text.split_whitespace()
        .map(|w| {
            if let Some(inner) = w.strip_prefix('[').and_then(|w| w.strip_suffix(']')) {
                Item::Optional(alternatives(inner))
            } else if let Some(slot) = w.strip_prefix('{').and_then(|w| w.strip_suffix('}')) {
                Item::Slot(slot.to_string())
            } else {
                Item::Words(alternatives(w))
            }
        })
        .collect()
}

/// Every fact in `tokens`, longest phrasing first at each place, skipping
/// tokens already `used`. Marks the tokens each fact was read from.
pub fn find(tokens: &[Token], used: &mut [bool]) -> Vec<Found> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if used[i] || tokens[i] == Token::Comma {
            i += 1;
            continue;
        }
        // The longest phrasing wins; of equal ones, the first in the table.
        let mut best: Option<(Fact, usize)> = None;
        for p in COMPILED.iter() {
            if let Some((end, slots)) = matches(&p.items, tokens, used, i)
                && let Some(fact) = (p.make)(&slots)
                && best.as_ref().is_none_or(|(_, e)| end > *e)
            {
                best = Some((fact, end));
            }
        }
        match best {
            Some((fact, end)) => {
                used[i..end].iter_mut().for_each(|u| *u = true);
                found.push(Found {
                    fact,
                    start: i,
                    end,
                });
                i = end;
            }
            None => i += 1,
        }
    }
    found
}

/// Where the phrasing `items` ends when it matches at `start`, and its slots.
fn matches(
    items: &[Item],
    tokens: &[Token],
    used: &[bool],
    start: usize,
) -> Option<(usize, Vec<Slot>)> {
    let mut slots = Vec::new();
    let end = match_from(items, tokens, used, start, true, &mut slots)?;
    Some((end, slots))
}

fn is_skippable(t: &Token) -> bool {
    match t {
        Token::Comma => true,
        Token::Word { stem, text } => {
            SKIP.contains(&stem.as_str()) || SKIP.contains(&text.as_str())
        }
        _ => false,
    }
}

fn match_from(
    items: &[Item],
    tokens: &[Token],
    used: &[bool],
    mut i: usize,
    first: bool,
    slots: &mut Vec<Slot>,
) -> Option<usize> {
    let Some((item, rest)) = items.split_first() else {
        return Some(i);
    };
    let next = match item {
        Item::Optional(alts) => {
            let mut with = slots.clone();
            if let Some(after) = match_word(alts, tokens, used, i, first)
                && let Some(end) = match_from(rest, tokens, used, after, false, &mut with)
            {
                *slots = with;
                return Some(end);
            }
            return match_from(rest, tokens, used, i, first, slots);
        }
        Item::Words(alts) => match_word(alts, tokens, used, i, first)?,
        // A value, after words that carry nothing (none before the first).
        Item::Slot(kind) => loop {
            if used.get(i).copied().unwrap_or(true) {
                return None;
            }
            if let Some((slot, end)) = read_slot(kind, tokens, used, i) {
                slots.push(slot);
                break end;
            }
            if first || !is_skippable(&tokens[i]) {
                return None;
            }
            i += 1;
        },
    };
    match_from(rest, tokens, used, next, false, slots)
}

/// A word from `alts` at `i`, after words that carry nothing (none before
/// the first word of a phrasing): where it ends.
fn match_word(
    alts: &[String],
    tokens: &[Token],
    used: &[bool],
    mut i: usize,
    first: bool,
) -> Option<usize> {
    loop {
        let here = tokens.get(i)?;
        if used[i] {
            return None;
        }
        if here.stem().is_some_and(|s| alts.iter().any(|a| a == s)) {
            return Some(i + 1);
        }
        if first || !is_skippable(here) {
            return None;
        }
        i += 1;
    }
}

fn number(t: &Token) -> Option<f64> {
    match t {
        Token::Number(n) => Some(*n),
        Token::Word { text, .. } if text == "one" => Some(1.0),
        _ => None,
    }
}

fn word_is(tokens: &[Token], i: usize, w: &str) -> bool {
    tokens.get(i).and_then(Token::text) == Some(w)
}

/// A value of kind `kind` at `i`, and where it ends.
fn read_slot(kind: &str, tokens: &[Token], used: &[bool], i: usize) -> Option<(Slot, usize)> {
    let free = |k: usize| k < tokens.len() && !used[k];
    match kind {
        "len" => {
            // "0.4 meters", "a meter", "half a meter".
            let (n, at) = match &tokens[i] {
                t if number(t).is_some() => (number(t).unwrap_or(1.0), i + 1),
                t if matches!(t.text(), Some("a" | "an")) => (1.0, i + 1),
                t if t.text() == Some("half") && word_is(tokens, i + 1, "a") => (0.5, i + 2),
                _ => return None,
            };
            let unit = tokens.get(at).and_then(Token::text)?;
            if !free(at) {
                return None;
            }
            let meters = units::parse_length_str(&format!("1 {unit}"))
                .ok()
                .filter(|_| !unit.is_empty())?;
            Some((Slot::Len(n * meters), at + 1))
        }
        "count" => {
            let n = number(&tokens[i])?;
            (n >= 1.0 && n.fract() == 0.0).then_some((Slot::Count(n as usize), i + 1))
        }
        "num" => {
            // "a third", "one quarter", "half": fractions in words.
            let part = |w: Option<&str>| match w {
                Some("third") => Some(1.0 / 3.0),
                Some("quarter" | "fourth") => Some(0.25),
                Some("half") => Some(0.5),
                _ => None,
            };
            if matches!(tokens[i].text(), Some("a" | "one"))
                && let Some(f) =
                    part(tokens.get(i + 1).and_then(Token::text)).filter(|_| free(i + 1))
            {
                return Some((Slot::Num(f), i + 2));
            }
            if let Some(f) = part(tokens[i].text()) {
                return Some((Slot::Num(f), i + 1));
            }
            Some((Slot::Num(number(&tokens[i])?), i + 1))
        }
        "ordinal" => {
            let o = units::ordinal_word(tokens[i].text()?)?;
            Some((Slot::Ordinal(o), i + 1))
        }
        "mult" => {
            let t = tokens[i].text();
            let m = match t {
                Some("twice" | "double") => 2.0,
                Some("triple" | "thrice") => 3.0,
                Some("half") => 0.5,
                _ => {
                    let n = number(&tokens[i])?;
                    return (tokens.get(i + 1).and_then(Token::stem) == Some("time")
                        && free(i + 1))
                    .then_some((Slot::Mult(n), i + 2));
                }
            };
            Some((Slot::Mult(m), i + 1))
        }
        "place" => read_place(tokens, used, i).map(|(p, e)| (Slot::Place(p), e)),
        "target" => {
            let mut k = i;
            while matches!(
                tokens.get(k).and_then(Token::text),
                Some("the" | "this" | "that")
            ) {
                k += 1;
            }
            if k < tokens.len()
                && let Some((p, e)) = read_place(tokens, used, k)
            {
                // The camera looks at the origin itself, not at the floor under it.
                let p = match p {
                    Place::Floor(x, z) => Place::Exact([x, 0.0, z]),
                    exact => exact,
                };
                return Some((Slot::Target(Target::Place(p)), e));
            }
            let noun = tokens.get(k)?.stem()?;
            (free(k) && noun.len() > 1)
                .then(|| (Slot::Target(Target::Thing(noun.to_string())), k + 1))
        }
        "thing" => {
            // "the bigger central gold sphere": the noun and its describing words.
            let mut k = i;
            let mut words = Vec::new();
            while let Some(text) = tokens.get(k).filter(|_| free(k)).and_then(Token::text) {
                if matches!(
                    text,
                    "the"
                        | "this"
                        | "that"
                        | "a"
                        | "an"
                        | "other"
                        | "bigger"
                        | "larger"
                        | "smaller"
                        | "last"
                        | "first"
                ) {
                } else if super::is_look_word(text) || super::MIDDLE.contains(&text) {
                    words.push(text.to_string());
                } else {
                    break;
                }
                k += 1;
            }
            // "behind that there is…": a bare "that" or "this" names the
            // thing last talked about, as "it" does.
            let pointer = words.is_empty()
                && k > i
                && matches!(tokens[k - 1].text(), Some("that" | "this"))
                && tokens
                    .get(k)
                    .and_then(Token::text)
                    .is_none_or(|t| super::noun_kind(t) == super::NounKind::None);
            if pointer {
                return Some((
                    Slot::Named(Named {
                        noun: "it".into(),
                        words,
                    }),
                    k,
                ));
            }
            let text = tokens.get(k).filter(|_| free(k))?.text()?;
            (super::noun_kind(text) != super::NounKind::None).then(|| {
                (
                    Slot::Named(Named {
                        noun: super::singular(text),
                        words,
                    }),
                    k + 1,
                )
            })
        }
        "color" => {
            let text = tokens[i].text().filter(|t| color::is_color_word(t))?;
            Some((Slot::Color(text.to_string()), i + 1))
        }
        "colors" => {
            let mut names = Vec::new();
            let mut k = i;
            while free(k) {
                match &tokens[k] {
                    Token::Word { text, .. } if color::is_color_word(text) => {
                        names.push(text.clone())
                    }
                    Token::Word { text, .. }
                        if matches!(text.as_str(), "and" | "or" | "then") && !names.is_empty() => {}
                    Token::Comma if !names.is_empty() => {}
                    _ => break,
                }
                k += 1;
            }
            // Trailing joiners belong to what follows.
            while k > i
                && !matches!(&tokens[k - 1], Token::Word { text, .. } if color::is_color_word(text))
            {
                k -= 1;
            }
            (names.len() >= 2).then_some((Slot::Colors(names), k))
        }
        _ => None,
    }
}

/// "(3, 0.5, 0)", "the origin", "x 3, y 0.5, z 0", "x 0, z 0".
fn read_place(tokens: &[Token], used: &[bool], i: usize) -> Option<(Place, usize)> {
    match &tokens[i] {
        Token::Point(v) if v.len() == 3 => return Some((Place::Exact([v[0], v[1], v[2]]), i + 1)),
        Token::Point(v) => return Some((Place::Floor(v[0], v[1]), i + 1)),
        _ => {}
    }
    if word_is(tokens, i, "origin") {
        return Some((Place::Floor(0.0, 0.0), i + 1));
    }
    // Axis names followed by numbers, commas allowed between.
    let mut axes = [None; 3];
    let mut k = i;
    loop {
        let axis = match tokens.get(k).and_then(Token::text) {
            Some("x") => 0,
            Some("y") => 1,
            Some("z") => 2,
            _ => break,
        };
        let n = tokens.get(k + 1).and_then(number)?;
        if used[k] || used[k + 1] {
            return None;
        }
        axes[axis] = Some(n);
        k += 2;
        if tokens.get(k) == Some(&Token::Comma)
            && matches!(
                tokens.get(k + 1).and_then(Token::text),
                Some("x" | "y" | "z")
            )
        {
            k += 1;
        }
    }
    match axes {
        [Some(x), Some(y), Some(z)] => Some((Place::Exact([x, y, z]), k)),
        [Some(x), None, Some(z)] => Some((Place::Floor(x, z), k)),
        _ => None,
    }
}

/// A length at `i` ("1 m", "a meter") and where it ends.
pub fn length_at(tokens: &[Token], used: &[bool], i: usize) -> Option<(f64, usize)> {
    match read_slot("len", tokens, used, i)? {
        (Slot::Len(m), end) => Some((m, end)),
        _ => None,
    }
}

/// Every word the phrasings use, for spelling correction.
pub fn words() -> impl Iterator<Item = &'static str> {
    PHRASINGS
        .iter()
        .flat_map(|(text, _)| text.split(|c: char| c.is_whitespace() || "[]|".contains(c)))
        .filter(|w| !w.is_empty() && !w.starts_with('{'))
        .chain(SKIP.iter().copied())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prose::words::sentences;

    fn facts(text: &str) -> Vec<Fact> {
        let (s, _) = sentences(text, &|_| true, &|_| true);
        let tokens = &s[0].tokens;
        let mut used = vec![false; tokens.len()];
        find(tokens, &mut used)
            .into_iter()
            .map(|f| f.fact)
            .collect()
    }

    #[test]
    fn grids_said_many_ways() {
        for text in [
            "a 5 by 5 grid",
            "a 5x5 grid",
            "five rows of five",
            "five rows and five columns",
            "five wide and five deep",
            "five-by-five",
        ] {
            assert_eq!(facts(text), [Fact::Grid(5, 5)], "{text}");
        }
    }

    #[test]
    fn sizes_and_spacings_in_any_wording() {
        for text in [
            "0.4 meters across",
            "a diameter of 0.4 m",
            "with a radius of 20 centimeters",
            "measuring 40 cm across",
        ] {
            assert_eq!(facts(text), [Fact::Size(0.4)], "{text}");
        }
        for text in [
            "spaced 1 meter apart",
            "a meter apart, center to center",
            "the spacing between them is 1 m",
            "100 cm between neighbors",
            "there is a meter between the centers of adjacent spheres",
        ] {
            assert!(
                facts(text).contains(&Fact::Spacing(1.0)),
                "{text}: {:?}",
                facts(text)
            );
        }
    }

    #[test]
    fn places_cells_scales_and_the_camera() {
        assert_eq!(
            facts("centered at x 3, y 0.5, z 0"),
            [Fact::At(Place::Exact([3.0, 0.5, 0.0]))]
        );
        assert_eq!(
            facts("centred on the origin"),
            [Fact::At(Place::Floor(0.0, 0.0))]
        );
        assert_eq!(
            facts("in the third row and third column"),
            [Fact::Cell(Cell::At(3, 3))]
        );
        assert_eq!(
            facts("at the very center of the grid"),
            [Fact::Cell(Cell::Center)]
        );
        assert_eq!(facts("twice the size of the others"), [Fact::Scale(2.0)]);
        assert_eq!(
            facts("aimed at the origin"),
            [Fact::LookAt(Target::Place(Place::Exact([0.0; 3])))]
        );
        assert_eq!(
            facts("seen from (0, 4, 8)"),
            [Fact::From(Place::Exact([0.0, 4.0, 8.0]))]
        );
    }

    #[test]
    fn alternating_colors() {
        let f =
            facts("they alternate between red and blue, just like the squares on a checkerboard");
        assert_eq!(
            f,
            [
                Fact::Colors(vec!["red".into(), "blue".into()]),
                Fact::Alternating
            ]
        );
    }
}
