//! Short descriptive phrases ("a small hollow polished gold dodecahedron") →
//! appearance, shape, construction, orientation and size hints. The first
//! piece of the lexicon; M2–M3 grow it into full sentences.
//!
//! Near misses are handled by closest match: a word one edit away from a known
//! word (and long enough to be a typo rather than a different word) is read as
//! that word and reported; other unknown words get "did you mean" suggestions.

use crate::appearance::{self, Appearance, Surface};
use crate::color::{self, Rgb};
use crate::lexicon::{self, WordClass};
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
    /// Words that qualify what is said ("about", "slightly", "not") but
    /// change nothing yet.
    pub noted: Vec<String>,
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

/// Shape words and the shape each names.
const SHAPES: &[(&[&str], ShapeWord)] = &[
    (
        &["sphere", "spheres", "ball", "balls", "orb", "orbs", "globe"],
        ShapeWord::Sphere,
    ),
    (
        &[
            "box",
            "boxes",
            "block",
            "blocks",
            "slab",
            "crate",
            "rectangle",
            "rectangles",
            "step",
            "steps",
            "stair",
            "stairs",
            "tread",
            "treads",
        ],
        ShapeWord::Box,
    ),
    (&["cube", "cubes", "square", "squares"], ShapeWord::Cube),
    (&["prism", "prisms"], ShapeWord::Prism),
    (&["ground", "floor", "plane"], ShapeWord::Ground),
    (
        &["cylinder", "cylinders", "column", "pillar", "rod", "tube"],
        ShapeWord::Cylinder,
    ),
    (&["cone", "cones"], ShapeWord::Cone),
    (
        &["torus", "toruses", "tori", "donut", "doughnut", "ring"],
        ShapeWord::Torus,
    ),
    (&["capsule", "pill"], ShapeWord::Capsule),
    (&["disc", "disk", "circle"], ShapeWord::Disc),
    (&["pyramid", "pyramids"], ShapeWord::Pyramid),
    (&["tetrahedron"], ShapeWord::Tetrahedron),
    (&["octahedron"], ShapeWord::Octahedron),
    (&["dodecahedron"], ShapeWord::Dodecahedron),
    (&["icosahedron"], ShapeWord::Icosahedron),
    (&["hypercube", "tesseract"], ShapeWord::Hypercube),
    (&["wall", "walls"], ShapeWord::Wall),
    (&["puddle", "puddles"], ShapeWord::Puddle),
    (&["spotlight", "spotlights", "spot"], ShapeWord::Spotlight),
    (
        &["floodlight", "floodlights", "flood"],
        ShapeWord::Floodlight,
    ),
    (&["outline", "border"], ShapeWord::Outline),
];

/// Size words and how much each multiplies a thing's typical size.
const SIZES: &[(&[&str], f64)] = &[
    (&["tiny"], 0.25),
    (&["small", "little"], 0.5),
    (&["medium"], 1.0),
    (&["large", "big"], 2.0),
    (&["huge", "giant", "enormous"], 4.0),
];

/// Words for how a thing is built.
const BUILDS: &[(&[&str], BuildWord)] = &[
    (&["solid"], BuildWord::Solid),
    (&["hollow"], BuildWord::Hollow),
    (&["wireframe", "outline", "skeletal"], BuildWord::Wireframe),
];

/// "a rounded box".
const ROUNDED: &str = "rounded";
/// "a tilted cube": tipped a little to one side.
const TILTED: &str = "tilted";
/// How far "tilted" tips a thing, in degrees.
const TILT: f64 = 15.0;

/// The value a word names in a word table.
fn lookup<T: Copy>(table: &[(&[&str], T)], w: &str) -> Option<T> {
    table
        .iter()
        .find(|(words, _)| words.contains(&w))
        .map(|(_, v)| *v)
}

pub fn shape_word(w: &str) -> Option<ShapeWord> {
    lookup(SHAPES, w)
}

fn size_word(w: &str) -> Option<f64> {
    lookup(SIZES, w)
}

fn build_word(w: &str) -> Option<BuildWord> {
    lookup(BUILDS, w)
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

fn glow(a: &mut Appearance) {
    a.surface = Some(Surface::Light);
    a.glow = a.glow.or(Some(4.0));
}

/// Material and finish words and what each does to an appearance. Optical
/// materials ("glass", "diamond") come from `appearance::optical`.
type MaterialWord = (&'static [&'static str], fn(&mut Appearance, &str));
const MATERIALS: &[MaterialWord] = &[
    (&["crystal", "prismatic"], |a, _| {
        a.surface = Some(Surface::Clear);
        if a.ior.is_none() {
            a.ior = appearance::optical("flint");
        }
    }),
    (&["clear", "transparent"], |a, _| {
        a.surface = Some(Surface::Clear)
    }),
    (&["metal", "metallic", "steel"], |a, _| {
        metal(a, None, "", None)
    }),
    (&["chrome", "mirror", "mirrored"], |a, _| {
        metal(a, Some([0.92; 3]), "mirror", Some(0.0))
    }),
    (&["silver"], |a, _| {
        metal(a, Some([0.95, 0.93, 0.88]), "silver", None)
    }),
    (&["gold", "golden"], |a, _| {
        metal(a, Some([1.0, 0.78, 0.34]), "gold", None)
    }),
    (&["copper"], |a, _| {
        metal(a, Some([0.95, 0.64, 0.54]), "copper", None)
    }),
    (&["brass"], |a, _| {
        metal(a, Some([0.91, 0.78, 0.42]), "brass", None)
    }),
    (&["bronze"], |a, _| {
        metal(a, Some([0.80, 0.50, 0.25]), "bronze", Some(0.15))
    }),
    (&["aluminum", "aluminium"], |a, _| {
        metal(a, Some([0.91, 0.92, 0.92]), "aluminum", Some(0.15))
    }),
    (&["iron"], |a, _| {
        metal(a, Some([0.56, 0.57, 0.58]), "iron", Some(0.3))
    }),
    (&["pewter"], |a, _| {
        metal(a, Some([0.62, 0.62, 0.6]), "pewter", Some(0.3))
    }),
    (
        &[
            "plastic",
            "ceramic",
            "porcelain",
            "lacquered",
            "enamel",
            "glazed",
        ],
        |a, _| a.surface = Some(Surface::Glossy),
    ),
    (&["paint", "painted"], |a, _| {
        a.surface = Some(Surface::Glossy);
        a.roughness = a.roughness.or(Some(0.25));
    }),
    (&["glossy", "shiny"], |a, _| {
        if a.surface.is_none() {
            a.surface = Some(Surface::Glossy);
        }
        a.roughness = Some(0.03);
    }),
    (
        &[
            "matte", "flat", "chalky", "clay", "plaster", "paper", "concrete", "stone", "felt",
            "cloth", "fabric", "rubber",
        ],
        |a, _| a.surface = Some(Surface::Matte),
    ),
    (&["polished"], |a, _| a.roughness = Some(0.0)),
    (&["satin"], |a, _| a.roughness = Some(0.2)),
    (&["brushed"], |a, _| a.roughness = Some(0.3)),
    (&["dull"], |a, _| a.roughness = Some(0.4)),
    (&["rough"], |a, _| a.roughness = Some(0.5)),
    (
        &[
            "glowing", "glow", "luminous", "emissive", "lit", "light", "lamp",
        ],
        |a, _| glow(a),
    ),
    (&["neon", "sodium", "mercury", "argon"], |a, w| {
        glow(a);
        a.gas = Some(match w {
            "neon" => "neon",
            "sodium" => "sodium",
            "mercury" => "mercury",
            _ => "argon",
        });
    }),
    (&["warm"], |a, _| a.kelvin = Some(2700.0)),
    (&["candlelit", "candle"], |a, _| a.kelvin = Some(1850.0)),
    (&["cool"], |a, _| a.kelvin = Some(6500.0)),
    (&["checker", "checkered", "checkerboard"], |a, _| {
        a.checker = true
    }),
    (&["brick", "bricks"], |a, _| a.brick = true),
    (&["rippled", "ripply", "rippling", "ripples"], |a, _| {
        a.ripples = Some(appearance::RIPPLE_SLIGHT)
    }),
    (&["choppy", "wavy", "windblown"], |a, _| {
        a.ripples = Some(appearance::RIPPLE_CHOPPY)
    }),
    (&["calm", "still", "glassy"], |a, _| a.ripples = Some(0.0)),
    (&["murky", "muddy"], |a, _| a.murk = Some(8.0)),
];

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
    match MATERIALS.iter().find(|(words, _)| words.contains(&w)) {
        Some((_, apply)) => {
            apply(a, w);
            true
        }
        None => false,
    }
}

/// Every single word the phrase reader knows, colors included.
pub fn words() -> impl Iterator<Item = &'static str> {
    SHAPES
        .iter()
        .flat_map(|(w, _)| w.iter().copied())
        .chain(SIZES.iter().flat_map(|(w, _)| w.iter().copied()))
        .chain(BUILDS.iter().flat_map(|(w, _)| w.iter().copied()))
        .chain(MATERIALS.iter().flat_map(|(w, _)| w.iter().copied()))
        .chain(appearance::optical_names())
        .chain([ROUNDED, TILTED])
        .chain(color::names())
}

/// Known words closest to `word`, nearest first (at most 3, within 2 edits).
pub fn suggestions(word: &str) -> Vec<&'static str> {
    if word.len() < 3 {
        return Vec::new();
    }
    let mut scored: Vec<(usize, &'static str)> = words()
        .map(|k| (lexicon::edit_distance(word, k), k))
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
    } else if w == ROUNDED {
        p.rounded = true;
    } else if let Some(b) = build_word(w) {
        p.build = Some(b);
    } else if w == TILTED {
        p.orientation = Some((0.0, 0.0, TILT));
    } else if lexicon::word_class(w).is_some_and(WordClass::is_filler)
        || material_word(w, &mut p.appearance)
    {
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
    let written: Vec<&str> = lower.split_whitespace().collect();
    let mut i = 0;
    while i < written.len() {
        let w = written[i];
        // Shade modifier + color: "light blue". A lone "light" is a light source.
        if let Some(next) = written.get(i + 1)
            && let Some(c) = color::named(next).and_then(|c| color::modify(w, c))
        {
            p.appearance.color = Some(c);
            p.appearance.color_name = Some(format!("{w} {next}"));
            i += 2;
            continue;
        }
        if lexicon::word_class(w).is_some_and(WordClass::qualifies) {
            p.noted.push(w.to_string());
        } else if !apply(w, &mut p) {
            match lexicon::correction(w, &|k| words().any(|known| known == k)) {
                Some(fixed) => {
                    apply(&fixed, &mut p);
                    p.corrected.push((w.to_string(), fixed));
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
    fn every_listed_word_is_recognized() {
        for w in words().filter(|w| !w.contains(' ')) {
            let mut p = Phrase::default();
            assert!(apply(w, &mut p), "'{w}' is listed but not recognized");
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
    fn qualifying_words_are_noted_not_dropped() {
        let p = read("a slightly rough, not quite red ball");
        assert_eq!(p.noted, ["slightly", "not", "quite"]);
        assert!(p.unknown.is_empty(), "{:?}", p.unknown);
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
