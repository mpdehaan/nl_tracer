//! Short descriptive phrases ("a small polished gold sphere") → appearance, a
//! shape noun and a size hint. The first piece of the lexicon; M2–M3 grow it
//! into full sentences.

use crate::appearance::{Appearance, Surface};
use crate::color::{self, Rgb};
use tracer_render::Ior;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeWord {
    Sphere,
    Box,
    Cube,
    Prism,
    Ground,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Phrase {
    pub appearance: Appearance,
    pub shape: Option<ShapeWord>,
    /// Multiplies the default size: "tiny", "small", "large"…
    pub scale: Option<f64>,
    /// Words not in the lexicon, in order.
    pub unknown: Vec<String>,
}

impl Phrase {
    /// The thing being described when no shape word was recognized: by English
    /// word order, the last unknown word ("a weathered teak *bench*").
    pub fn unknown_noun(&self) -> Option<&str> {
        if self.shape.is_some() {
            None
        } else {
            self.unknown.last().map(String::as_str)
        }
    }
}

const FILLER: &[&str] = &[
    "a", "an", "the", "and", "with", "of", "made", "is", "it", "its", "that", "very", "slightly",
    "some", "in",
];

fn shape_word(w: &str) -> Option<ShapeWord> {
    Some(match w {
        "sphere" | "spheres" | "ball" | "balls" | "orb" | "orbs" | "globe" => ShapeWord::Sphere,
        "box" | "boxes" | "block" | "blocks" | "slab" | "crate" => ShapeWord::Box,
        "cube" | "cubes" => ShapeWord::Cube,
        "prism" | "prisms" => ShapeWord::Prism,
        "ground" | "floor" | "plane" => ShapeWord::Ground,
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

fn clear(a: &mut Appearance, ior: Ior, name: &'static str) {
    a.surface = Some(Surface::Clear);
    a.ior = Some((ior, name));
}

/// Applies one material or finish word. Returns false if the word isn't known.
fn material_word(w: &str, a: &mut Appearance) -> bool {
    match w {
        // Generic: keeps a more specific kind already given ("flint glass").
        "glass" | "crystal" => {
            if a.ior.is_none() {
                clear(a, Ior::GLASS, "glass");
            }
            a.surface = Some(Surface::Clear);
        }
        "ice" | "icy" => clear(a, Ior::ICE, "ice"),
        "water" => clear(a, Ior::WATER, "water"),
        "diamond" => clear(a, Ior::DIAMOND, "diamond"),
        "flint" | "prismatic" => clear(a, Ior::FLINT, "flint glass"),
        "clear" | "transparent" => {
            a.surface = Some(Surface::Clear);
        }
        "metal" | "metallic" | "steel" => metal(a, None, "", None),
        "chrome" | "mirror" | "mirrored" => metal(a, Some([0.92; 3]), "mirror", Some(0.0)),
        "silver" => metal(a, Some([0.95, 0.93, 0.88]), "silver", None),
        "gold" | "golden" => metal(a, Some([1.0, 0.78, 0.34]), "gold", None),
        "copper" => metal(a, Some([0.95, 0.64, 0.54]), "copper", None),
        "brass" => metal(a, Some([0.91, 0.78, 0.42]), "brass", None),
        "bronze" => metal(a, Some([0.80, 0.50, 0.25]), "bronze", Some(0.15)),
        "aluminum" | "aluminium" => metal(a, Some([0.91, 0.92, 0.92]), "aluminum", Some(0.15)),
        "iron" => metal(a, Some([0.56, 0.57, 0.58]), "iron", Some(0.3)),
        "plastic" | "ceramic" | "porcelain" | "lacquered" | "enamel" => {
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
        "warm" => a.kelvin = Some(2700.0),
        "candlelit" | "candle" => a.kelvin = Some(1850.0),
        "cool" => a.kelvin = Some(6500.0),
        "checker" | "checkered" | "checkerboard" => a.checker = true,
        _ => return false,
    }
    true
}

pub fn read(text: &str) -> Phrase {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| c.is_whitespace() || c == ',' || c == '.')
        .filter(|w| !w.is_empty())
        .collect();
    let mut p = Phrase::default();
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
        if let Some(s) = shape_word(w) {
            p.shape = Some(s);
        } else if let Some(k) = size_word(w) {
            p.scale = Some(k);
        } else if FILLER.contains(&w) || material_word(w, &mut p.appearance) {
            // Understood. Material words come before colors so "gold" means the metal.
        } else if let Some(c) = color::named(w) {
            p.appearance.color = Some(c);
            p.appearance.color_name = Some(w.to_string());
        } else {
            p.unknown.push(w.to_string());
        }
        i += 1;
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let p = read("red copper ball");
        assert_eq!(p.appearance.color_name.as_deref(), Some("red"));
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
        assert_eq!(read("glass").appearance.ior.map(|(_, n)| n), Some("glass"));
    }

    #[test]
    fn unknown_words_and_noun() {
        let p = read("a weathered teak bench");
        assert_eq!(p.unknown, ["weathered", "teak", "bench"]);
        assert_eq!(p.unknown_noun(), Some("bench"));
        assert_eq!(read("a weathered sphere").unknown_noun(), None);
    }
}
