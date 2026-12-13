//! Short descriptive phrases ("a small hollow polished gold dodecahedron") →
//! appearance, shape, construction, orientation and size hints. The first
//! piece of the lexicon; M2–M3 grow it into full sentences.
//!
//! Near misses are handled by closest match: a word one edit away from a known
//! word (and long enough to be a typo rather than a different word) is read as
//! that word and reported; other unknown words get "did you mean" suggestions.

use crate::appearance::{self, Appearance, Surface};
use crate::color::{self, Rgb};
use crate::node::Node;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeWord {
    Sphere,
    Box,
    Cube,
    Prism,
    Ground,
    Cylinder,
    Cone,
    Torus,
    Capsule,
    Disc,
    Pyramid,
    Tetrahedron,
    Octahedron,
    Dodecahedron,
    Icosahedron,
    Hypercube,
    Wall,
    Puddle,
    Spotlight,
    Floodlight,
    Outline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildWord {
    Solid,
    Hollow,
    Wireframe,
}

/// Named materials and objects from the file's `define:` section.
#[derive(Clone, Debug, Default)]
pub struct Definitions {
    pub materials: Vec<(String, Appearance)>,
    pub objects: Vec<(String, Node)>,
}

impl Definitions {
    pub fn object(&self, name: &str) -> Option<&Node> {
        self.objects.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    pub fn material(&self, name: &str) -> Option<&Appearance> {
        self.materials
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Phrase {
    pub appearance: Appearance,
    pub shape: Option<ShapeWord>,
    /// Multiplies the default size: "tiny", "small", "large"…
    pub scale: Option<f64>,
    pub rounded: bool,
    pub build: Option<BuildWord>,
    /// (yaw, pitch, roll) from words like "upside down".
    pub orientation: Option<(f64, f64, f64)>,
    /// A `define:`d object this phrase names ("a stool").
    pub template: Option<String>,
    /// Typos read as known words: (as written, read as).
    pub corrected: Vec<(String, String)>,
    /// Words not in the lexicon, in order.
    pub unknown: Vec<String>,
}

impl Phrase {
    /// The thing being described when no shape word was recognized: by English
    /// word order, the last unknown word ("a weathered teak *bench*").
    pub fn unknown_noun(&self) -> Option<&str> {
        if self.shape.is_some() || self.template.is_some() {
            None
        } else {
            // The last unknown word that doesn't look like a verb, adjective
            // or adverb form ("a mannequin walking", "a bench, weathered").
            let looks_like_noun = |w: &&String| {
                !["ing", "ed", "ly"]
                    .iter()
                    .any(|s| w.len() > s.len() + 2 && w.ends_with(s))
            };
            self.unknown
                .iter()
                .rev()
                .find(looks_like_noun)
                .or(self.unknown.last())
                .map(String::as_str)
        }
    }
}

const FILLER: &[&str] = &[
    "a", "an", "the", "and", "with", "of", "made", "is", "it", "its", "that", "very", "slightly",
    "some", "in", "shaped", "like", "only",
];

/// Whether a word carries nothing in a phrase ("the", "some", "made").
pub fn is_filler(w: &str) -> bool {
    FILLER.contains(&w)
}

/// Every single word the phrase reader knows (besides colors), for closest match.
/// A test checks that each one is actually recognized.
pub const VOCABULARY: &[&str] = &[
    // shapes
    "sphere",
    "spheres",
    "ball",
    "balls",
    "orb",
    "orbs",
    "globe",
    "box",
    "boxes",
    "block",
    "blocks",
    "slab",
    "crate",
    "cube",
    "cubes",
    "prism",
    "prisms",
    "ground",
    "floor",
    "plane",
    "cylinder",
    "cylinders",
    "column",
    "pillar",
    "rod",
    "tube",
    "cone",
    "cones",
    "torus",
    "toruses",
    "tori",
    "donut",
    "doughnut",
    "ring",
    "capsule",
    "pill",
    "disc",
    "disk",
    "circle",
    "pyramid",
    "pyramids",
    "tetrahedron",
    "octahedron",
    "dodecahedron",
    "icosahedron",
    "hypercube",
    "tesseract",
    // sizes and construction
    "tiny",
    "small",
    "little",
    "medium",
    "large",
    "big",
    "huge",
    "giant",
    "enormous",
    "rounded",
    "solid",
    "hollow",
    "wireframe",
    "outline",
    "skeletal",
    "tilted",
    // optical materials
    "glass",
    "crown",
    "bk7",
    "flint",
    "silica",
    "quartz",
    "sapphire",
    "diamond",
    "zirconia",
    "acrylic",
    "plexiglass",
    "lucite",
    "polycarbonate",
    "water",
    "ice",
    "crystal",
    "prismatic",
    "clear",
    "transparent",
    // metals
    "metal",
    "metallic",
    "steel",
    "chrome",
    "mirror",
    "mirrored",
    "silver",
    "gold",
    "golden",
    "copper",
    "brass",
    "bronze",
    "aluminum",
    "aluminium",
    "iron",
    "pewter",
    // finishes and dielectrics
    "plastic",
    "ceramic",
    "porcelain",
    "lacquered",
    "enamel",
    "glazed",
    "paint",
    "painted",
    "glossy",
    "shiny",
    "matte",
    "flat",
    "chalky",
    "clay",
    "plaster",
    "paper",
    "concrete",
    "stone",
    "felt",
    "cloth",
    "fabric",
    "rubber",
    "polished",
    "satin",
    "brushed",
    "dull",
    "rough",
    // light
    "glowing",
    "glow",
    "luminous",
    "emissive",
    "lit",
    "light",
    "lamp",
    "neon",
    "sodium",
    "mercury",
    "argon",
    "warm",
    "candlelit",
    "candle",
    "cool",
    "checker",
    "checkered",
    "checkerboard",
    "brick",
    "bricks",
    "wall",
    "walls",
    "puddle",
    "puddles",
    "rippled",
    "ripply",
    "rippling",
    "ripples",
    "choppy",
    "wavy",
    "windblown",
    "calm",
    "still",
    "glassy",
    "murky",
    "muddy",
    "spotlight",
    "spotlights",
    "spot",
    "floodlight",
    "floodlights",
    "flood",
    "outline",
    "border",
];

pub fn shape_word(w: &str) -> Option<ShapeWord> {
    Some(match w {
        "sphere" | "spheres" | "ball" | "balls" | "orb" | "orbs" | "globe" => ShapeWord::Sphere,
        "box" | "boxes" | "block" | "blocks" | "slab" | "crate" | "rectangle" | "rectangles"
        | "step" | "steps" | "stair" | "stairs" | "tread" | "treads" => ShapeWord::Box,
        "cube" | "cubes" => ShapeWord::Cube,
        "prism" | "prisms" => ShapeWord::Prism,
        "ground" | "floor" | "plane" => ShapeWord::Ground,
        "cylinder" | "cylinders" | "column" | "pillar" | "rod" | "tube" => ShapeWord::Cylinder,
        "cone" | "cones" => ShapeWord::Cone,
        "torus" | "toruses" | "tori" | "donut" | "doughnut" | "ring" => ShapeWord::Torus,
        "capsule" | "pill" => ShapeWord::Capsule,
        "disc" | "disk" | "circle" => ShapeWord::Disc,
        "pyramid" | "pyramids" => ShapeWord::Pyramid,
        "tetrahedron" => ShapeWord::Tetrahedron,
        "octahedron" => ShapeWord::Octahedron,
        "dodecahedron" => ShapeWord::Dodecahedron,
        "icosahedron" => ShapeWord::Icosahedron,
        "hypercube" | "tesseract" => ShapeWord::Hypercube,
        "wall" | "walls" => ShapeWord::Wall,
        "puddle" | "puddles" => ShapeWord::Puddle,
        "spotlight" | "spotlights" | "spot" => ShapeWord::Spotlight,
        "floodlight" | "floodlights" | "flood" => ShapeWord::Floodlight,
        "outline" | "border" => ShapeWord::Outline,
        _ => return None,
    })
}

fn size_word(w: &str) -> Option<f64> {
    Some(match w {
        "tiny" => 0.25,
        "small" | "little" => 0.5,
        "medium" => 1.0,
        "large" | "big" => 2.0,
        "huge" | "giant" | "enormous" => 4.0,
        _ => return None,
    })
}

fn build_word(w: &str) -> Option<BuildWord> {
    Some(match w {
        "solid" => BuildWord::Solid,
        "hollow" => BuildWord::Hollow,
        "wireframe" | "outline" | "skeletal" => BuildWord::Wireframe,
        _ => return None,
    })
}

fn metal(a: &mut Appearance, rgb: Option<Rgb>, name: &str, roughness: Option<f64>) {
    a.surface = Some(Surface::Metal);
    if a.color.is_none()
        && let Some(c) = rgb
    {
        a.color = Some(c);
        a.color_name = Some(name.to_string());
    }
    if a.roughness.is_none() {
        a.roughness = roughness;
    }
}

/// Applies one material or finish word. Returns false if the word isn't known.
fn material_word(w: &str, a: &mut Appearance) -> bool {
    if let Some(optical) = appearance::optical(w) {
        // Generic "glass" keeps a more specific kind already given ("flint glass").
        if w != "glass" || a.ior.is_none() {
            a.ior = Some(optical);
        }
        a.surface = Some(Surface::Clear);
        return true;
    }
    match w {
        "crystal" | "prismatic" => {
            a.surface = Some(Surface::Clear);
            if a.ior.is_none() {
                a.ior = appearance::optical("flint");
            }
        }
        "clear" | "transparent" => a.surface = Some(Surface::Clear),
        "metal" | "metallic" | "steel" => metal(a, None, "", None),
        "chrome" | "mirror" | "mirrored" => metal(a, Some([0.92; 3]), "mirror", Some(0.0)),
        "silver" => metal(a, Some([0.95, 0.93, 0.88]), "silver", None),
        "gold" | "golden" => metal(a, Some([1.0, 0.78, 0.34]), "gold", None),
        "copper" => metal(a, Some([0.95, 0.64, 0.54]), "copper", None),
        "brass" => metal(a, Some([0.91, 0.78, 0.42]), "brass", None),
        "bronze" => metal(a, Some([0.80, 0.50, 0.25]), "bronze", Some(0.15)),
        "aluminum" | "aluminium" => metal(a, Some([0.91, 0.92, 0.92]), "aluminum", Some(0.15)),
        "iron" => metal(a, Some([0.56, 0.57, 0.58]), "iron", Some(0.3)),
        "pewter" => metal(a, Some([0.62, 0.62, 0.6]), "pewter", Some(0.3)),
        "plastic" | "ceramic" | "porcelain" | "lacquered" | "enamel" | "glazed" => {
            a.surface = Some(Surface::Glossy)
        }
        "paint" | "painted" => {
            a.surface = Some(Surface::Glossy);
            a.roughness = a.roughness.or(Some(0.25));
        }
        "glossy" | "shiny" => {
            if a.surface.is_none() {
                a.surface = Some(Surface::Glossy);
            }
            a.roughness = Some(0.03);
        }
        "matte" | "flat" | "chalky" | "clay" | "plaster" | "paper" | "concrete" | "stone"
        | "felt" | "cloth" | "fabric" | "rubber" => a.surface = Some(Surface::Matte),
        "polished" => a.roughness = Some(0.0),
        "satin" => a.roughness = Some(0.2),
        "brushed" => a.roughness = Some(0.3),
        "dull" => a.roughness = Some(0.4),
        "rough" => a.roughness = Some(0.5),
        "glowing" | "glow" | "luminous" | "emissive" | "lit" | "light" | "lamp" => {
            a.surface = Some(Surface::Light);
            a.glow = a.glow.or(Some(4.0));
        }
        "neon" | "sodium" | "mercury" | "argon" => {
            a.surface = Some(Surface::Light);
            a.glow = a.glow.or(Some(4.0));
            a.gas = Some(match w {
                "neon" => "neon",
                "sodium" => "sodium",
                "mercury" => "mercury",
                _ => "argon",
            });
        }
        "warm" => a.kelvin = Some(2700.0),
        "candlelit" | "candle" => a.kelvin = Some(1850.0),
        "cool" => a.kelvin = Some(6500.0),
        "checker" | "checkered" | "checkerboard" => a.checker = true,
        "brick" | "bricks" => a.brick = true,
        "rippled" | "ripply" | "rippling" | "ripples" | "rippled," => {
            a.ripples = Some(appearance::RIPPLE_SLIGHT)
        }
        "choppy" | "wavy" | "windblown" => a.ripples = Some(appearance::RIPPLE_CHOPPY),
        "calm" | "still" | "glassy" => a.ripples = Some(0.0),
        "murky" | "muddy" => a.murk = Some(8.0),
        _ => return false,
    }
    true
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

fn all_known_words() -> impl Iterator<Item = &'static str> {
    VOCABULARY.iter().copied().chain(color::names())
}

/// Known words closest to `word`, nearest first (at most 3, within 2 edits).
pub fn suggestions(word: &str) -> Vec<&'static str> {
    if word.len() < 3 {
        return Vec::new();
    }
    let mut scored: Vec<(usize, &'static str)> = all_known_words()
        .map(|k| (edit_distance(word, k), k))
        .filter(|&(d, k)| d <= 2 && d < k.len().min(word.len()) / 2 + 1)
        .collect();
    scored.sort();
    scored.dedup_by_key(|(_, k)| *k);
    let best = scored.first().map_or(0, |&(d, _)| d);
    scored
        .into_iter()
        .take_while(|&(d, _)| d == best)
        .take(3)
        .map(|(_, k)| k)
        .collect()
}

/// A typo correction: exactly one known word one edit away, and long enough
/// that it's unlikely to be a different word.
fn correction(word: &str) -> Option<&'static str> {
    if word.len() < 5 {
        return None;
    }
    let close: Vec<&'static str> = all_known_words()
        .filter(|k| edit_distance(word, k) == 1)
        .collect();
    match close.as_slice() {
        [only] => Some(only),
        _ => None,
    }
}

/// Multi-word phrases, recognized before single words.
fn multiword(text: &str, p: &mut Phrase) -> String {
    let mut t = format!(" {text} ");
    let mut take = |pat: &str| {
        let pat = format!(" {pat} ");
        let found = t.contains(&pat);
        if found {
            t = t.replacen(&pat, " ", 1);
        }
        found
    };
    if take("upside down") {
        p.orientation = Some((0.0, 0.0, 180.0));
    }
    if take("on its side") {
        p.orientation = Some((0.0, 0.0, 90.0));
    }
    if take("flood light") || take("flood lamp") {
        p.shape = Some(ShapeWord::Floodlight);
    }
    if take("spot light") {
        p.shape = Some(ShapeWord::Spotlight);
    }
    if take("edges only") || take("just the edges") {
        p.build = Some(BuildWord::Wireframe);
    }
    for name in ["fused silica", "cubic zirconia"] {
        if take(name) {
            p.appearance.ior = appearance::optical(name);
            p.appearance.surface = Some(Surface::Clear);
        }
    }
    t
}

/// Removes defined names (longest first, singular or plural) and applies them.
fn definitions(text: &str, defs: &Definitions, p: &mut Phrase) -> String {
    let mut t = format!(" {text} ");
    let mut names: Vec<(&str, bool)> = defs
        .materials
        .iter()
        .map(|(n, _)| (n.as_str(), true))
        .chain(defs.objects.iter().map(|(n, _)| (n.as_str(), false)))
        .collect();
    names.sort_by_key(|(n, _)| std::cmp::Reverse(n.len()));
    for (name, is_material) in names {
        for form in [format!(" {name} "), format!(" {name}s ")] {
            if t.contains(&form) {
                t = t.replacen(&form, " ", 1);
                if is_material {
                    if let Some(a) = defs.material(name) {
                        p.appearance.merge(a);
                    }
                } else {
                    p.template = Some(name.to_string());
                }
                break;
            }
        }
    }
    t
}

pub fn read(text: &str) -> Phrase {
    read_with(text, &Definitions::default())
}

/// Applies one word. Returns false if it isn't known.
fn apply(w: &str, p: &mut Phrase) -> bool {
    if let Some(s) = shape_word(w) {
        p.shape = Some(s);
    } else if let Some(k) = size_word(w) {
        p.scale = Some(k);
    } else if w == "rounded" {
        p.rounded = true;
    } else if let Some(b) = build_word(w) {
        p.build = Some(b);
    } else if w == "tilted" {
        p.orientation = Some((0.0, 0.0, 15.0));
    } else if is_filler(w) || material_word(w, &mut p.appearance) {
        // Understood. Material words come before colors so "gold" means the metal.
    } else if let Some(c) = color::named(w) {
        p.appearance.color = Some(c);
        p.appearance.color_name = Some(w.to_string());
    } else {
        return false;
    }
    true
}

pub fn read_with(text: &str, defs: &Definitions) -> Phrase {
    let mut p = Phrase::default();
    let lower: String = text
        .to_lowercase()
        .chars()
        .map(|c| {
            if matches!(c, ',' | '.' | ';' | '!' | '?') {
                ' '
            } else {
                c
            }
        })
        .collect();
    let lower = definitions(&lower, defs, &mut p);
    let lower = multiword(&lower, &mut p);
    let words: Vec<&str> = lower.split_whitespace().collect();
    let mut i = 0;
    while i < words.len() {
        let w = words[i];
        // Shade modifier + color: "light blue". A lone "light" is a light source.
        if let Some(next) = words.get(i + 1)
            && let Some(c) = color::named(next).and_then(|c| color::modify(w, c))
        {
            p.appearance.color = Some(c);
            p.appearance.color_name = Some(format!("{w} {next}"));
            i += 2;
            continue;
        }
        if !apply(w, &mut p) {
            match correction(w) {
                Some(fixed) => {
                    apply(fixed, &mut p);
                    p.corrected.push((w.to_string(), fixed.to_string()));
                }
                None => p.unknown.push(w.to_string()),
            }
        }
        i += 1;
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vocabulary_is_all_recognized() {
        for w in VOCABULARY {
            let mut p = Phrase::default();
            assert!(
                apply(w, &mut p),
                "'{w}' is in VOCABULARY but not recognized"
            );
        }
    }

    #[test]
    fn polished_gold_sphere() {
        let p = read("a small polished gold sphere");
        assert_eq!(p.shape, Some(ShapeWord::Sphere));
        assert_eq!(p.scale, Some(0.5));
        assert_eq!(p.appearance.resolved_surface(), Surface::Metal);
        assert_eq!(p.appearance.roughness, Some(0.0));
        assert_eq!(p.appearance.color_name.as_deref(), Some("gold"));
        assert!(p.unknown.is_empty());
    }

    #[test]
    fn explicit_color_beats_metal_default() {
        assert_eq!(
            read("red copper ball").appearance.color_name.as_deref(),
            Some("red")
        );
    }

    #[test]
    fn light_as_shade_and_as_source() {
        let p = read("light blue glass cube");
        assert_eq!(p.appearance.color_name.as_deref(), Some("light blue"));
        assert_eq!(p.appearance.resolved_surface(), Surface::Clear);
        assert_eq!(p.shape, Some(ShapeWord::Cube));
        let p = read("a warm glowing orb");
        assert_eq!(p.appearance.resolved_surface(), Surface::Light);
        assert_eq!(p.appearance.kelvin, Some(2700.0));
    }

    #[test]
    fn specific_glass_wins() {
        assert_eq!(
            read("flint glass prism").appearance.ior.map(|(_, n)| n),
            Some("flint glass")
        );
        assert_eq!(
            read("glass").appearance.ior.map(|(_, n)| n),
            Some("crown glass")
        );
        assert_eq!(
            read("a cubic zirconia gem").appearance.ior.map(|(_, n)| n),
            Some("cubic zirconia")
        );
    }

    #[test]
    fn construction_and_orientation() {
        let p = read("a hollow glass dodecahedron, upside down");
        assert_eq!(p.build, Some(BuildWord::Hollow));
        assert_eq!(p.shape, Some(ShapeWord::Dodecahedron));
        assert_eq!(p.orientation, Some((0.0, 0.0, 180.0)));
        assert_eq!(
            read("a hypercube, edges only").build,
            Some(BuildWord::Wireframe)
        );
        let neon = read("blue neon");
        assert_eq!(neon.appearance.gas, Some("neon"));
        assert_eq!(neon.appearance.color_name.as_deref(), Some("blue"));
    }

    #[test]
    fn the_noun_is_not_a_verb_form() {
        assert_eq!(
            read("a stylized mannequin walking").unknown_noun(),
            Some("mannequin")
        );
        assert_eq!(read("a bench, weathered").unknown_noun(), Some("bench"));
        assert_eq!(read("glittering").unknown_noun(), Some("glittering"));
    }

    #[test]
    fn typos_and_suggestions() {
        let p = read("a dodecahedrn of polishd copper");
        assert_eq!(p.shape, Some(ShapeWord::Dodecahedron));
        assert_eq!(p.appearance.roughness, Some(0.0));
        assert_eq!(
            p.corrected,
            [
                ("dodecahedrn".into(), "dodecahedron".into()),
                ("polishd".into(), "polished".into())
            ]
        );
        // Short words aren't "corrected" (cone/bone/tone…), but get suggestions.
        assert_eq!(read("a bone").unknown, ["bone"]);
        assert!(suggestions("bone").contains(&"cone"));
        assert!(suggestions("xyzzy").is_empty());
    }

    #[test]
    fn definitions_are_words_too() {
        let mut defs = Definitions::default();
        defs.materials
            .push(("old brass".into(), read("rough brass").appearance));
        defs.objects.push(("stool".into(), Node::Null));
        let p = read_with("two old brass stools", &defs);
        assert_eq!(p.template.as_deref(), Some("stool"));
        assert_eq!(p.appearance.roughness, Some(0.5));
        assert_eq!(p.unknown, ["two"]);
    }

    #[test]
    fn unknown_words_and_noun() {
        let p = read("a weathered teak bench");
        assert_eq!(p.unknown, ["weathered", "teak", "bench"]);
        assert_eq!(p.unknown_noun(), Some("bench"));
        assert_eq!(read("a weathered sphere").unknown_noun(), None);
    }
}
