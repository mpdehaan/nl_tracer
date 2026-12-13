//! Reading prose: sentences become the same object, camera and ground
//! descriptions that exact keys give, so prose and keys can never mean
//! different things. Whatever a sentence says that is not understood goes in
//! the report with the words themselves.
//!
//! The grammar is small and grows with the examples: a sentence has a subject
//! (a new thing, "a glass cube", or one already mentioned, "the spheres"), an
//! optional verb ("is", "sits", "alternate") and phrases that place, size or
//! describe it ("at (3, 0.5, 0)", "each 0.4 meters across", "gold").

use crate::node::Node;
use crate::report::{Kind, Report};
use crate::units;

/// What prose said, as descriptions for the ordinary readers.
#[derive(Debug, Default)]
pub struct Reading {
    /// Objects: report path and description (exactly what `objects:` holds).
    pub objects: Vec<(String, Node)>,
    pub camera: Option<Node>,
    pub ground: Option<Node>,
    /// Sentences that were not understood at all: (where, text).
    pub unread: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Word(String),
    Number(f64),
    /// "(3, 0.5, 0)" or "(2, 1)".
    Point(Vec<f64>),
    Comma,
}

/// Verbs that join a subject to what is said about it.
const VERBS: &[&str] = &[
    "is",
    "are",
    "sits",
    "sit",
    "stands",
    "stand",
    "rests",
    "rest",
    "lies",
    "lie",
    "floats",
    "float",
    "hangs",
    "hang",
    "alternate",
    "alternates",
];

/// Words that start a phrase about a thing rather than continuing its name.
const PHRASE_STARTS: &[&str] = &[
    "each", "spaced", "centered", "centred", "resting", "sitting", "standing", "at", "on",
    "looking", "with",
];

/// Words that start a new phrase even without a comma before them.
const SPLIT_BEFORE: &[&str] = &[
    "looking", "facing", "centered", "centred", "spaced", "resting",
];

/// One thing a sentence can refer back to.
struct Thing {
    /// Singular head noun ("sphere").
    noun: String,
    draft: usize,
}

/// An object description being built up across sentences.
struct Draft {
    path: String,
    fields: Vec<(String, Node)>,
    /// Said to rest on the floor: a point given as (x, 0, z) means (x, z) on the floor.
    resting: bool,
}

impl Draft {
    fn set(&mut self, key: &str, value: Node) {
        self.fields.retain(|(k, _)| k != key);
        self.fields.push((key.to_string(), value));
    }

    fn get(&self, key: &str) -> Option<&Node> {
        self.fields.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    fn is_grid(&self) -> bool {
        self.get("grid").is_some()
    }

    /// Adds words to the description (`is`), keeping what was there.
    fn describe(&mut self, words: &str) {
        let is = match self.get("is").and_then(Node::as_str) {
            Some(old) => format!("{words} {old}"),
            None => words.to_string(),
        };
        self.set("is", Node::Str(is));
    }

    fn into_node(mut self) -> (String, Node) {
        if self.resting
            && let Some(Node::List(p)) = self.get("at").cloned()
            && p.len() == 3
            && p[1] == Node::Num(0.0)
        {
            self.set("at", Node::List(vec![p[0].clone(), p[2].clone()]));
        }
        (self.path, Node::Map(self.fields))
    }
}

/// What a sentence's subject is.
enum Subject {
    Object(usize),
    Cell {
        draft: usize,
        row: usize,
        column: usize,
    },
    Camera,
}

struct Reader<'r> {
    drafts: Vec<Draft>,
    things: Vec<Thing>,
    camera: Option<Vec<(String, Node)>>,
    ground: Option<String>,
    unread: Vec<(String, String)>,
    r: &'r mut Report,
}

/// Reads the prose `text` found at `at` (such as `scene`).
pub fn read(at: &str, text: &str, r: &mut Report) -> Reading {
    let mut reader = Reader {
        drafts: Vec::new(),
        things: Vec::new(),
        camera: None,
        ground: None,
        unread: Vec::new(),
        r,
    };
    for (n, (sentence, tokens)) in sentences(text).into_iter().enumerate() {
        let here = format!("{at}, sentence {}", n + 1);
        if !reader.read_sentence(&here, &tokens) {
            reader.r.push(
                Kind::Unknown,
                &here,
                format!("not understood: \"{sentence}\""),
            );
            reader.unread.push((here, sentence));
        }
    }
    Reading {
        objects: reader.drafts.into_iter().map(Draft::into_node).collect(),
        camera: reader.camera.map(Node::Map),
        ground: reader.ground.map(Node::Str),
        unread: reader.unread,
    }
}

impl Reader<'_> {
    /// False when nothing in the sentence was understood.
    fn read_sentence(&mut self, here: &str, tokens: &[Token]) -> bool {
        let verb = tokens
            .iter()
            .enumerate()
            .skip(1)
            .find_map(|(i, t)| match t {
                Token::Word(w) if VERBS.contains(&w.as_str()) => Some((i, w.clone())),
                _ => None,
            });
        let (subject_end, verb_word) = match verb {
            Some((i, ref w)) => (i, Some(w.clone())),
            None => (tokens.len(), None),
        };
        let subject_tokens = &tokens[..subject_end];
        // With no verb tracer knows, the sentence must name a known kind of
        // thing ("A red cube, humming softly."); otherwise its verb is unknown
        // ("A boy opens a mailbox.") and the whole sentence is reported.
        if verb.is_none() && !names_known_thing(subject_tokens) {
            return false;
        }
        let Some(subject) = self.subject(here, subject_tokens) else {
            return false;
        };
        let predicate = verb.map_or(&tokens[0..0], |(i, _)| &tokens[i + 1..]);
        match (verb_word.as_deref(), subject) {
            (_, Subject::Camera) => self.camera_phrases(here, predicate),
            (Some("alternate" | "alternates"), Subject::Object(d)) => {
                self.alternate(here, d, predicate)
            }
            (_, subject) => {
                for chunk in chunks(predicate) {
                    self.predicate_phrase(here, &subject, chunk);
                }
            }
        }
        true
    }

    /// Finds or introduces what the sentence is about.
    fn subject(&mut self, here: &str, tokens: &[Token]) -> Option<Subject> {
        let words = leading_words(tokens);
        match words.first().map(String::as_str) {
            Some("the" | "this" | "these" | "that")
                if words.get(1).map(String::as_str) == Some("camera") =>
            {
                Some(Subject::Camera)
            }
            Some("the" | "this" | "these" | "that") => self.refer(here, tokens),
            Some("a" | "an" | "one") => self.introduce(here, tokens).map(Subject::Object),
            Some(w) if units::number_word(w).is_some() => {
                self.introduce(here, tokens).map(Subject::Object)
            }
            _ => None,
        }
    }

    /// A new thing: "a glass cube 1 meter on a side", "a 5 by 5 grid of spheres, …".
    fn introduce(&mut self, here: &str, tokens: &[Token]) -> Option<usize> {
        let body = strip_determiner(tokens);
        let (draft, rest) = match grid_of(body) {
            Some((rows, columns, of, rest)) => {
                let noun = singular(of.last()?);
                let mut d = self.new_draft(here, &noun);
                let mut grid = vec![
                    ("rows".to_string(), Node::Num(rows as f64)),
                    ("columns".to_string(), Node::Num(columns as f64)),
                ];
                grid.push(("spacing".into(), Node::Num(1.0)));
                d.set("grid", Node::Map(grid));
                let mut of_words = of.to_vec();
                if let Some(last) = of_words.last_mut() {
                    *last = noun.clone();
                }
                d.set("of", Node::Str(of_words.join(" ")));
                d.set("name", Node::Str(noun.clone()));
                (self.add_draft(d, &noun), rest)
            }
            None => {
                let name_end = body
                    .iter()
                    .position(|t| match t {
                        Token::Word(w) => PHRASE_STARTS.contains(&w.as_str()),
                        _ => true,
                    })
                    .unwrap_or(body.len());
                let words = leading_words(&body[..name_end]);
                let noun = singular(words.last()?);
                let mut d = self.new_draft(here, &noun);
                d.set("is", Node::Str(words.join(" ")));
                (self.add_draft(d, &noun), &body[name_end..])
            }
        };
        for chunk in chunks(rest) {
            self.modifier(here, draft, chunk);
        }
        Some(draft)
    }

    fn new_draft(&self, here: &str, noun: &str) -> Draft {
        let taken = self.drafts.iter().filter(|d| {
            d.get("name")
                .and_then(Node::as_str)
                .is_some_and(|n| n == noun || n.starts_with(&format!("{noun} ")))
        });
        let name = match taken.count() {
            0 => noun.to_string(),
            n => format!("{noun} {}", n + 1),
        };
        Draft {
            path: here.to_string(),
            fields: vec![("name".into(), Node::Str(name))],
            resting: false,
        }
    }

    fn add_draft(&mut self, d: Draft, noun: &str) -> usize {
        self.drafts.push(d);
        let i = self.drafts.len() - 1;
        self.things.push(Thing {
            noun: noun.to_string(),
            draft: i,
        });
        i
    }

    /// One already mentioned: "the spheres", "the sphere at row 3, column 3".
    fn refer(&mut self, here: &str, tokens: &[Token]) -> Option<Subject> {
        let body = strip_determiner(tokens);
        let cell_at = body
            .iter()
            .position(|t| matches!(t, Token::Word(w) if w == "at" || w == "in"));
        let (name_part, cell) = match cell_at {
            Some(i) => (&body[..i], row_column(&body[i + 1..])),
            None => (body, None),
        };
        let words = leading_words(name_part);
        let said = words.last()?;
        let noun = singular(said);
        let Some(thing) = self.things.iter().rev().find(|t| t.noun == noun) else {
            self.r.push(
                Kind::Unknown,
                here,
                format!("\"the {}\" was not mentioned before", words.join(" ")),
            );
            return None;
        };
        let draft = thing.draft;
        match cell {
            Some((row, column)) if self.drafts[draft].is_grid() => {
                Some(Subject::Cell { draft, row, column })
            }
            Some(_) => {
                self.r.push(
                    Kind::Unknown,
                    here,
                    format!("the {said} is not a grid, so it has no rows or columns"),
                );
                None
            }
            None => Some(Subject::Object(draft)),
        }
    }

    /// A phrase after a new thing's name: size, spacing, position, support.
    fn modifier(&mut self, here: &str, draft: usize, chunk: &[Token]) {
        let words = leading_words(chunk);
        let w = |i: usize| words.get(i).map(String::as_str);
        let d = &mut self.drafts[draft];
        let understood = match w(0) {
            Some("spaced") => match length(&chunk[1..]) {
                Some((len, _)) => {
                    if let Some(Node::Map(mut grid)) = d.get("grid").cloned() {
                        grid.retain(|(k, _)| k != "spacing");
                        grid.push(("spacing".into(), Node::Num(len)));
                        d.set("grid", Node::Map(grid));
                    }
                    true
                }
                None => false,
            },
            Some("centered" | "centred") if w(1) == Some("at") => match point(&chunk[2..]) {
                Some(p) => {
                    d.set("at", p);
                    true
                }
                None => false,
            },
            Some("at") => match point(&chunk[1..]) {
                Some(p) => {
                    d.set("at", p);
                    true
                }
                None => false,
            },
            Some("resting" | "sitting" | "standing" | "on") => {
                let start = if w(0) == Some("on") { 1 } else { 2 };
                let support = leading_words(strip_determiner(chunk.get(start..).unwrap_or(&[])));
                match support.last().map(String::as_str) {
                    Some("floor" | "ground") => {
                        d.resting = true;
                        let look = support[..support.len() - 1].join(" ");
                        if !look.is_empty() {
                            self.ground = Some(look);
                        }
                        true
                    }
                    _ => false,
                }
            }
            _ => match size_phrase(chunk) {
                Some(size) => {
                    d.set("size", Node::Num(size));
                    true
                }
                None => false,
            },
        };
        if !understood {
            self.not_understood(here, chunk);
        }
    }

    /// A phrase after the verb: a position, a scale, or a description.
    fn predicate_phrase(&mut self, here: &str, subject: &Subject, chunk: &[Token]) {
        let words = leading_words(chunk);
        let scale = scale_phrase(&words);
        let at = match words.first().map(String::as_str) {
            Some("at") => point(&chunk[1..]),
            _ => None,
        };
        let change: (&str, Node) = if let Some(s) = scale {
            ("scale", Node::Num(s))
        } else if let Some(p) = at {
            ("at", p)
        } else if !words.is_empty() && words.len() == chunk.len() {
            ("is", Node::Str(words.join(" ")))
        } else {
            self.not_understood(here, chunk);
            return;
        };
        match *subject {
            Subject::Object(d) if change.0 == "is" => {
                self.drafts[d].describe(change.1.as_str().unwrap_or_default())
            }
            Subject::Object(d) => self.drafts[d].set(change.0, change.1),
            Subject::Cell { draft, row, column } => {
                let d = &mut self.drafts[draft];
                let key = format!("{row},{column}");
                let mut cells = match d.get("cells") {
                    Some(Node::Map(c)) => c.clone(),
                    _ => Vec::new(),
                };
                let mut cell = match cells.iter().find(|(k, _)| *k == key) {
                    Some((_, Node::Map(m))) => m.clone(),
                    _ => Vec::new(),
                };
                cell.retain(|(k, _)| k != change.0);
                cell.push((change.0.to_string(), change.1));
                cells.retain(|(k, _)| *k != key);
                cells.push((key, Node::Map(cell)));
                d.set("cells", Node::Map(cells));
            }
            Subject::Camera => {}
        }
    }

    /// "The spheres alternate red and blue like a checkerboard."
    fn alternate(&mut self, here: &str, draft: usize, predicate: &[Token]) {
        let words = leading_words(predicate);
        let end = words
            .iter()
            .position(|w| w == "like")
            .unwrap_or(words.len());
        let pattern = words[end..].join(" ");
        if !pattern.is_empty()
            && !pattern.ends_with("checkerboard")
            && !pattern.ends_with("checkers")
        {
            self.r.push(
                Kind::Unknown,
                here,
                format!("alternating \"{pattern}\" (known: like a checkerboard)"),
            );
        }
        let colors: Vec<Node> = words[..end]
            .split(|w| w == "and" || w == "or")
            .filter(|c| !c.is_empty())
            .map(|c| Node::Str(c.join(" ")))
            .collect();
        if !self.drafts[draft].is_grid() || colors.len() < 2 {
            self.not_understood(here, predicate);
            return;
        }
        self.drafts[draft].set("color", Node::List(colors));
    }

    /// "is at (0, 4, 8) looking at the origin"
    fn camera_phrases(&mut self, here: &str, predicate: &[Token]) {
        let mut camera = self.camera.take().unwrap_or_default();
        for chunk in chunks(predicate) {
            let words = leading_words(chunk);
            let w = |i: usize| words.get(i).map(String::as_str);
            let read = match (w(0), w(1)) {
                (Some("at"), _) => point(&chunk[1..]).map(|p| ("position", p)),
                (Some("looking" | "pointed" | "aimed"), Some("at" | "toward" | "towards")) => {
                    self.target(&chunk[2..]).map(|t| ("look_at", t))
                }
                _ => None,
            };
            match read {
                Some((k, v)) => {
                    camera.retain(|(key, _)| key != k);
                    camera.push((k.to_string(), v));
                }
                None => self.not_understood(here, chunk),
            }
        }
        self.camera = Some(camera);
    }

    /// A point, or a thing mentioned before (by its name).
    fn target(&self, tokens: &[Token]) -> Option<Node> {
        point(tokens).or_else(|| {
            let words = leading_words(strip_determiner(tokens));
            let noun = singular(words.last()?);
            let thing = self.things.iter().rev().find(|t| t.noun == noun)?;
            self.drafts[thing.draft].get("name").cloned()
        })
    }

    fn not_understood(&mut self, here: &str, chunk: &[Token]) {
        self.r.push(
            Kind::Unknown,
            here,
            format!("not understood: \"{}\"", spoken(chunk)),
        );
    }
}

/// The sentence starts by introducing a grid, or a thing whose name the phrase
/// reader knows.
fn names_known_thing(tokens: &[Token]) -> bool {
    let body = strip_determiner(tokens);
    if grid_of(body).is_some() {
        return true;
    }
    let name_end = body
        .iter()
        .position(|t| !matches!(t, Token::Word(w) if !PHRASE_STARTS.contains(&w.as_str())))
        .unwrap_or(body.len());
    let p = crate::phrase::read(&leading_words(&body[..name_end]).join(" "));
    p.shape.is_some() && p.unknown.is_empty()
}

/// Splits text into sentences, each with its tokens.
fn sentences(text: &str) -> Vec<(String, Vec<Token>)> {
    let mut out = Vec::new();
    let (mut tokens, mut words) = (Vec::new(), String::new());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let mut finish = |tokens: &mut Vec<Token>, words: &mut String| {
        if !tokens.is_empty() {
            out.push((words.trim().to_string(), std::mem::take(tokens)));
        }
        words.clear();
    };
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() || (c == '-' && chars.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let start = i;
            i += 1;
            while i < chars.len()
                && (chars[i].is_ascii_digit()
                    || (chars[i] == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit)))
            {
                i += 1;
            }
            let s: String = chars[start..i].iter().collect();
            tokens.push(Token::Number(s.parse().unwrap_or(0.0)));
            words.push_str(&s);
            continue;
        }
        if c == '(' {
            if let Some(close) = chars[i..].iter().position(|&ch| ch == ')') {
                let inner: String = chars[i + 1..i + close].iter().collect();
                let values: Option<Vec<f64>> =
                    inner.split(',').map(|v| v.trim().parse().ok()).collect();
                if let Some(v) = values.filter(|v| v.len() == 2 || v.len() == 3) {
                    tokens.push(Token::Point(v));
                    words.push_str(&format!("({inner})"));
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
                && (chars[i].is_alphanumeric() || chars[i] == '\'' || chars[i] == '-')
            {
                i += 1;
            }
            let w: String = chars[start..i].iter().collect();
            words.push_str(&w);
            tokens.push(Token::Word(w.to_lowercase()));
            continue;
        }
        match c {
            ',' => tokens.push(Token::Comma),
            '.' | '!' | '?' | ';' => {
                finish(&mut tokens, &mut words);
                i += 1;
                continue;
            }
            _ => {}
        }
        words.push(c);
        i += 1;
    }
    finish(&mut tokens, &mut words);
    out
}

/// Phrases separated by commas or by "and" before a new phrase.
fn chunks(tokens: &[Token]) -> Vec<&[Token]> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, t) in tokens.iter().enumerate() {
        let next_starts = |k: usize| match tokens.get(k) {
            Some(Token::Word(w)) => {
                PHRASE_STARTS.contains(&w.as_str()) || w == "looking" || w == "twice"
            }
            Some(Token::Number(_)) => true,
            _ => false,
        };
        // Participles start a phrase of their own: "at (0, 4, 8) looking at …".
        if matches!(t, Token::Word(w) if SPLIT_BEFORE.contains(&w.as_str())) && i > start {
            out.push(&tokens[start..i]);
            start = i;
            continue;
        }
        let split = match t {
            Token::Comma => true,
            Token::Word(w) if w == "and" => next_starts(i + 1) || is_adjective_list_end(tokens, i),
            _ => false,
        };
        if split {
            if i > start {
                out.push(&tokens[start..i]);
            }
            start = i + 1;
        }
    }
    if start < tokens.len() {
        out.push(&tokens[start..]);
    }
    out
}

/// "gold and twice as large": "and" joins two separate statements when what
/// follows is a scale.
fn is_adjective_list_end(tokens: &[Token], i: usize) -> bool {
    matches!(tokens.get(i + 1), Some(Token::Word(w)) if w == "half" || w == "three" || w == "two")
        && matches!(tokens.get(i + 2), Some(Token::Word(w)) if w == "times" || w == "as")
}

/// The words of `tokens`, as long as they are words.
fn leading_words(tokens: &[Token]) -> Vec<String> {
    tokens
        .iter()
        .map_while(|t| match t {
            Token::Word(w) => Some(w.clone()),
            _ => None,
        })
        .collect()
}

fn strip_determiner(tokens: &[Token]) -> &[Token] {
    match tokens.first() {
        Some(Token::Word(w))
            if matches!(
                w.as_str(),
                "a" | "an" | "the" | "this" | "these" | "that" | "one"
            ) =>
        {
            &tokens[1..]
        }
        _ => tokens,
    }
}

/// "5 by 5 grid of spheres": rows, columns, the words after "of", and what follows.
fn grid_of(tokens: &[Token]) -> Option<(usize, usize, Vec<String>, &[Token])> {
    let count = |t: &Token| match t {
        Token::Number(n) if *n >= 1.0 && n.fract() == 0.0 => Some(*n as usize),
        Token::Word(w) => units::number_word(w)
            .filter(|n| n.fract() == 0.0 && *n >= 1.0)
            .map(|n| n as usize),
        _ => None,
    };
    let word = |i: usize, w: &str| matches!(tokens.get(i), Some(Token::Word(x)) if x == w);
    let rows = count(tokens.first()?)?;
    if !(word(1, "by") || word(1, "x")) || !word(3, "grid") || !word(4, "of") {
        return None;
    }
    let columns = count(tokens.get(2)?)?;
    let rest = &tokens[5..];
    let end = rest
        .iter()
        .position(|t| !matches!(t, Token::Word(w) if !PHRASE_STARTS.contains(&w.as_str())))
        .unwrap_or(rest.len());
    let of = leading_words(&rest[..end]);
    (!of.is_empty()).then_some((rows, columns, of, &rest[end..]))
}

/// "row 3, column 3" (commas already removed by chunking or not).
fn row_column(tokens: &[Token]) -> Option<(usize, usize)> {
    let mut row = None;
    let mut column = None;
    let mut iter = tokens.iter().peekable();
    while let Some(t) = iter.next() {
        if let Token::Word(w) = t {
            let n = match iter.peek() {
                Some(Token::Number(n)) => Some(*n as usize),
                Some(Token::Word(x)) => units::number_word(x).map(|n| n as usize),
                _ => None,
            };
            match w.as_str() {
                "row" => row = n,
                "column" | "col" => column = n,
                _ => {}
            }
        }
    }
    Some((row?, column?))
}

/// A number (or number word) and a length unit: "0.4 meters", "one foot".
fn length(tokens: &[Token]) -> Option<(f64, usize)> {
    let n = match tokens.first()? {
        Token::Number(n) => *n,
        Token::Word(w) => units::number_word(w)?,
        _ => return None,
    };
    let unit = match tokens.get(1) {
        Some(Token::Word(u)) => u.clone(),
        _ => return None,
    };
    units::parse_length_str(&format!("{n} {unit}"))
        .ok()
        .map(|len| (len, 2))
}

/// "0.4 meters across", "each 0.4 meters across", "1 meter on a side", "2 ft wide".
fn size_phrase(tokens: &[Token]) -> Option<f64> {
    let tokens = match tokens.first() {
        Some(Token::Word(w)) if w == "each" => &tokens[1..],
        _ => tokens,
    };
    let (len, used) = length(tokens)?;
    let tail = leading_words(&tokens[used..]).join(" ");
    matches!(
        tail.as_str(),
        "across" | "wide" | "in diameter" | "on a side" | "on each side" | "on every side" | ""
    )
    .then_some(len)
}

/// "twice as large", "three times as big", "half as large".
fn scale_phrase(words: &[String]) -> Option<f64> {
    let w: Vec<&str> = words.iter().map(String::as_str).collect();
    let big = |x: &str| matches!(x, "large" | "big" | "tall" | "wide");
    match w.as_slice() {
        ["twice", "as", b] if big(b) => Some(2.0),
        ["half", "as", b] if big(b) => Some(0.5),
        [n, "times", "as", b] if big(b) => units::number_word(n).or_else(|| n.parse().ok()),
        _ => None,
    }
}

/// A point: "(3, 0.5, 0)" or "the origin".
fn point(tokens: &[Token]) -> Option<Node> {
    match tokens {
        [Token::Point(v)] => Some(Node::List(v.iter().map(|&x| Node::Num(x)).collect())),
        _ => {
            let words = leading_words(strip_determiner(tokens));
            (words == ["origin"] && words.len() == strip_determiner(tokens).len())
                .then(|| Node::List(vec![Node::Num(0.0), Node::Num(0.0), Node::Num(0.0)]))
        }
    }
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
            Token::Word(w) => w.clone(),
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

    fn read_text(text: &str) -> (Reading, Report) {
        let mut r = Report::default();
        (read("scene", text, &mut r), r)
    }

    fn field<'a>(obj: &'a Node, key: &str) -> Option<&'a Node> {
        obj.get(key)
    }

    #[test]
    fn sentences_keep_decimals_and_points() {
        let s = sentences("A cube sits at (3, 0.5, 0). Each 0.4 meters across!");
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].1.last(), Some(&Token::Point(vec![3.0, 0.5, 0.0])));
        assert_eq!(s[1].1[1], Token::Number(0.4));
    }

    #[test]
    fn a_grid_with_spacing_size_center_and_floor() {
        let (reading, r) = read_text(
            "A 5 by 5 grid of spheres, each 0.4 meters across, spaced 1 meter apart,\n\
             centered at the origin and resting on a white floor.",
        );
        assert!(r.entries.is_empty(), "{r}");
        let grid = &reading.objects[0].1;
        let layout = field(grid, "grid").unwrap();
        assert_eq!(layout.get("rows"), Some(&Node::Num(5.0)));
        assert_eq!(layout.get("spacing"), Some(&Node::Num(1.0)));
        assert_eq!(field(grid, "of"), Some(&Node::Str("sphere".into())));
        assert_eq!(field(grid, "size"), Some(&Node::Num(0.4)));
        // Centered at the origin, resting on the floor: (x, z) on the floor.
        assert_eq!(
            field(grid, "at"),
            Some(&Node::List(vec![Node::Num(0.0), Node::Num(0.0)]))
        );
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
            field(grid, "color"),
            Some(&Node::List(vec![
                Node::Str("red".into()),
                Node::Str("blue".into())
            ]))
        );
        let cell = field(grid, "cells").and_then(|c| c.get("2,2")).unwrap();
        assert_eq!(cell.get("is"), Some(&Node::Str("gold".into())));
        assert_eq!(cell.get("scale"), Some(&Node::Num(2.0)));
    }

    #[test]
    fn objects_at_points_and_the_camera() {
        let (reading, r) = read_text(
            "A glass cube 1 meter on a side sits at (3, 0.5, 0). \
             The camera is at (0, 4, 8) looking at the origin.",
        );
        assert!(r.entries.is_empty(), "{r}");
        let cube = &reading.objects[0].1;
        assert_eq!(field(cube, "name"), Some(&Node::Str("cube".into())));
        assert_eq!(field(cube, "is"), Some(&Node::Str("glass cube".into())));
        assert_eq!(field(cube, "size"), Some(&Node::Num(1.0)));
        assert_eq!(
            field(cube, "at"),
            Some(&Node::List(vec![
                Node::Num(3.0),
                Node::Num(0.5),
                Node::Num(0.0)
            ]))
        );
        let camera = reading.camera.unwrap();
        assert_eq!(
            camera.get("position"),
            Some(&Node::List(vec![
                Node::Num(0.0),
                Node::Num(4.0),
                Node::Num(8.0)
            ]))
        );
        assert!(camera.get("look_at").is_some());
    }

    #[test]
    fn what_is_not_understood_is_reported_with_its_words() {
        let (reading, r) =
            read_text("A red cube, humming softly. The dragon is asleep. Sing loudly.");
        assert!(
            r.of(Kind::Unknown)
                .any(|e| e.message.contains("humming softly")),
            "{r}"
        );
        assert!(
            r.of(Kind::Unknown)
                .any(|e| e.message.contains("\"the dragon\" was not mentioned")),
            "{r}"
        );
        // "The dragon is asleep." and "Sing loudly." are unread; only the cube is made.
        assert_eq!(reading.unread.len(), 2, "{:?}", reading.unread);
        assert_eq!(reading.objects.len(), 1);
    }

    #[test]
    fn plurals_become_singular() {
        assert_eq!(singular("spheres"), "sphere");
        assert_eq!(singular("boxes"), "box");
        assert_eq!(singular("berries"), "berry");
        assert_eq!(singular("glass"), "glass");
    }
}
