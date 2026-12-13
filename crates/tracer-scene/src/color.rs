//! Color names, modifiers and numeric colors. All results are linear RGB in [0, 1].

use crate::node::Node;

pub type Rgb = [f64; 3];

/// Named colors as sRGB hex. Chosen to look like the word, not CSS's pure primaries.
const NAMED: &[(&str, u32)] = &[
    ("red", 0xb3261e),
    ("crimson", 0xa8102c),
    ("scarlet", 0xd02a14),
    ("maroon", 0x6b1a1a),
    ("orange", 0xe8741c),
    ("amber", 0xe8a01c),
    ("yellow", 0xf2c81f),
    ("mustard", 0xc89a1a),
    ("gold", 0xd4a640),
    ("olive", 0x6b6b24),
    ("lime", 0x8ccc2a),
    ("green", 0x2e7d32),
    ("emerald", 0x1a8c4c),
    ("teal", 0x1f7f7a),
    ("turquoise", 0x30c8b8),
    ("cyan", 0x1fb3c8),
    ("blue", 0x1f4fbf),
    ("navy", 0x1a2a5a),
    ("indigo", 0x3a2a8c),
    ("violet", 0x7f3fbf),
    ("purple", 0x6a2c91),
    ("lavender", 0xb4a0d8),
    ("magenta", 0xc8288c),
    ("pink", 0xe88aa8),
    ("brown", 0x6b4226),
    ("tan", 0xc8a77e),
    ("beige", 0xd9c8a6),
    ("cream", 0xf1e6c8),
    ("ivory", 0xf4f0e0),
    ("white", 0xf2f2f2),
    ("silver", 0xc0c0c0),
    ("gray", 0x808080),
    ("grey", 0x808080),
    ("charcoal", 0x36383a),
    ("black", 0x141414),
];

pub fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn from_hex(v: u32) -> Rgb {
    let ch = |shift: u32| srgb_to_linear(((v >> shift) & 0xff) as f64 / 255.0);
    [ch(16), ch(8), ch(0)]
}

pub fn named(name: &str) -> Option<Rgb> {
    NAMED
        .iter()
        .find(|(n, _)| *n == name)
        .map(|&(_, v)| from_hex(v))
}

pub fn names() -> impl Iterator<Item = &'static str> {
    NAMED.iter().map(|(n, _)| *n)
}

pub fn is_color_word(w: &str) -> bool {
    named(w).is_some()
}

/// Shade modifiers: "light blue", "dark red".
pub fn modify(modifier: &str, c: Rgb) -> Option<Rgb> {
    let mix = |t: f64| c.map(|v| v + (1.0 - v) * t);
    let scale = |k: f64| c.map(|v| v * k);
    Some(match modifier {
        "light" => mix(0.45),
        "pale" => mix(0.6),
        "dark" => scale(0.35),
        "deep" => scale(0.6),
        "bright" | "vivid" => c.map(|v| (v * 1.25).min(1.0)),
        _ => return None,
    })
}

/// "red", "dark blue", "#3366cc".
pub fn parse_color_str(s: &str) -> Result<Rgb, String> {
    let t = s.trim().to_lowercase();
    if let Some(hex) = t.strip_prefix('#') {
        return u32::from_str_radix(hex, 16)
            .ok()
            .filter(|_| hex.len() == 6)
            .map(from_hex)
            .ok_or_else(|| format!("'{s}' isn't a #rrggbb color"));
    }
    let words: Vec<&str> = t.split_whitespace().collect();
    match words.as_slice() {
        [name] => named(name),
        [modifier, name] => named(name).and_then(|c| modify(modifier, c)),
        _ => None,
    }
    .ok_or_else(|| format!("unknown color '{s}'"))
}

/// A color name, `#rrggbb`, or `[r, g, b]` as sRGB in 0–1 (or 0–255).
pub fn parse_color(n: &Node) -> Result<Rgb, String> {
    match n {
        Node::Str(s) => parse_color_str(s),
        Node::List(items) if items.len() == 3 => {
            let v: Vec<f64> = items
                .iter()
                .map(|i| {
                    i.as_f64()
                        .ok_or_else(|| "color components must be numbers".to_string())
                })
                .collect::<Result<_, _>>()?;
            let max = if v.iter().any(|&c| c > 1.0) {
                255.0
            } else {
                1.0
            };
            Ok([v[0], v[1], v[2]].map(|c| srgb_to_linear((c / max).clamp(0.0, 1.0))))
        }
        other => Err(format!("expected a color, found {}", other.kind())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_modifiers_and_numbers() {
        let red = parse_color_str("red").unwrap();
        assert!(red[0] > red[1] * 5.0);
        let dark = parse_color_str("Dark Red").unwrap();
        assert!(dark[0] < red[0]);
        let light = parse_color_str("light blue").unwrap();
        assert!(light[0] > parse_color_str("blue").unwrap()[0]);
        assert_eq!(parse_color_str("#ffffff").unwrap(), [1.0, 1.0, 1.0]);
        let c = parse_color(&Node::List(vec![
            Node::Num(255.0),
            Node::Num(0.0),
            Node::Num(0.0),
        ]))
        .unwrap();
        assert_eq!(c, [1.0, 0.0, 0.0]);
        assert!(parse_color_str("blurple").is_err());
    }
}
