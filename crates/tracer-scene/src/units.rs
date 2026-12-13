//! Lengths, points and other quantities with units. Everything becomes meters,
//! degrees, kelvin or millimeters (focal length).

use crate::node::Node;
use tracer_render::Vec3;

pub fn number_word(w: &str) -> Option<f64> {
    Some(match w {
        "zero" => 0.0,
        "half" => 0.5,
        "a" | "an" | "one" => 1.0,
        "two" => 2.0,
        "three" => 3.0,
        "four" => 4.0,
        "five" => 5.0,
        "six" => 6.0,
        "seven" => 7.0,
        "eight" => 8.0,
        "nine" => 9.0,
        "ten" => 10.0,
        "eleven" => 11.0,
        "twelve" => 12.0,
        "dozen" => 12.0,
        "thirteen" => 13.0,
        "fourteen" => 14.0,
        "fifteen" => 15.0,
        "sixteen" => 16.0,
        "seventeen" => 17.0,
        "eighteen" => 18.0,
        "nineteen" => 19.0,
        "twenty" => 20.0,
        "thirty" => 30.0,
        "forty" => 40.0,
        "fifty" => 50.0,
        "sixty" => 60.0,
        "seventy" => 70.0,
        "eighty" => 80.0,
        "ninety" => 90.0,
        "hundred" => 100.0,
        _ => return None,
    })
}

/// "first" → 1, "third" → 3, "3rd" → 3.
pub fn ordinal_word(w: &str) -> Option<usize> {
    const ORDINALS: [&str; 12] = [
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth",
        "tenth", "eleventh", "twelfth",
    ];
    if let Some(i) = ORDINALS.iter().position(|o| *o == w) {
        return Some(i + 1);
    }
    let digits = w
        .strip_suffix("st")
        .or_else(|| w.strip_suffix("nd"))
        .or_else(|| w.strip_suffix("rd"))
        .or_else(|| w.strip_suffix("th"))?;
    digits.parse().ok().filter(|&n| n > 0)
}

fn length_unit(u: &str) -> Option<f64> {
    Some(match u {
        "" | "m" | "meter" | "meters" | "metre" | "metres" => 1.0,
        "cm" | "centimeter" | "centimeters" | "centimetre" | "centimetres" => 0.01,
        "mm" | "millimeter" | "millimeters" | "millimetre" | "millimetres" => 0.001,
        "km" | "kilometer" | "kilometers" | "kilometre" | "kilometres" => 1000.0,
        "ft" | "foot" | "feet" | "'" => 0.3048,
        "in" | "inch" | "inches" | "\"" => 0.0254,
        "yd" | "yard" | "yards" => 0.9144,
        "mi" | "mile" | "miles" => 1609.344,
        _ => return None,
    })
}

/// Splits "3.5ft", "3.5 ft" or "three feet" into a number and the rest.
fn split_number(s: &str) -> Option<(f64, &str)> {
    let s = s.trim();
    let end = s
        .char_indices()
        .find(|&(i, c)| !(c.is_ascii_digit() || c == '.' || ((c == '-' || c == '+') && i == 0)))
        .map_or(s.len(), |(i, _)| i);
    if end > 0 {
        return Some((s[..end].parse().ok()?, s[end..].trim()));
    }
    let (word, rest) = s.split_once(' ').unwrap_or((s, ""));
    Some((number_word(word)?, rest.trim()))
}

pub fn parse_length_str(s: &str) -> Result<f64, String> {
    let lower = s.trim().to_lowercase();
    let (value, unit) = split_number(&lower).ok_or_else(|| format!("'{s}' isn't a length"))?;
    let factor = length_unit(unit).ok_or_else(|| format!("unknown unit '{unit}' in '{s}'"))?;
    Ok(value * factor)
}

/// A bare number is meters.
pub fn parse_length(n: &Node) -> Result<f64, String> {
    match n {
        Node::Num(v) => Ok(*v),
        Node::Str(s) => parse_length_str(s),
        other => Err(format!("expected a length, found {}", other.kind())),
    }
}

/// `[x, y, z]`, `{x:, y:, z:}` (missing axes are 0), or `[x, z]` with `y` left
/// for the caller to fill in (returned as `None`).
pub fn parse_point(n: &Node) -> Result<(f64, Option<f64>, f64), String> {
    match n {
        Node::List(items) if items.len() == 3 => Ok((
            parse_length(&items[0])?,
            Some(parse_length(&items[1])?),
            parse_length(&items[2])?,
        )),
        Node::List(items) if items.len() == 2 => {
            Ok((parse_length(&items[0])?, None, parse_length(&items[1])?))
        }
        Node::Map(_) => {
            let axis = |k: &str| n.get(k).map(parse_length).transpose();
            Ok((
                axis("x")?.unwrap_or(0.0),
                axis("y")?,
                axis("z")?.unwrap_or(0.0),
            ))
        }
        other => Err(format!(
            "expected [x, y, z] or [x, z], found {}",
            other.kind()
        )),
    }
}

pub fn parse_point3(n: &Node) -> Result<Vec3, String> {
    match parse_point(n)? {
        (x, Some(y), z) => Ok(Vec3::new(x, y, z)),
        (x, None, z) => Ok(Vec3::new(x, 0.0, z)),
    }
}

/// One length for all sides, or `[width, height, depth]`.
pub fn parse_size(n: &Node) -> Result<Vec3, String> {
    match n {
        Node::List(items) if items.len() == 3 => Ok(Vec3::new(
            parse_length(&items[0])?,
            parse_length(&items[1])?,
            parse_length(&items[2])?,
        )),
        _ => parse_length(n).map(Vec3::splat),
    }
}

/// Strips a suffix such as "mm" or "k", then reads the number.
fn number_with_suffix(n: &Node, suffixes: &[&str], what: &str) -> Result<f64, String> {
    if let Node::Num(v) = n {
        return Ok(*v);
    }
    let s = n
        .as_str()
        .ok_or_else(|| format!("expected {what}, found {}", n.kind()))?;
    let mut t = s.trim().to_lowercase();
    for suffix in suffixes {
        if let Some(stripped) = t.strip_suffix(suffix) {
            t = stripped.trim().to_string();
            break;
        }
    }
    t.parse().map_err(|_| format!("'{s}' isn't {what}"))
}

pub fn parse_kelvin(n: &Node) -> Result<f64, String> {
    number_with_suffix(n, &["kelvin", "k"], "a color temperature like 2700K")
}

pub fn parse_focal_length(n: &Node) -> Result<f64, String> {
    number_with_suffix(n, &["millimeters", "mm"], "a focal length like 50mm")
}

pub fn parse_degrees(n: &Node) -> Result<f64, String> {
    number_with_suffix(n, &["degrees", "degree", "deg", "°"], "an angle like 5°")
}

pub fn parse_f_stop(n: &Node) -> Result<f64, String> {
    if let Some(s) = n.as_str() {
        let t = s.trim().to_lowercase();
        let t = t
            .strip_prefix("f/")
            .or_else(|| t.strip_prefix('f'))
            .unwrap_or(&t);
        return t
            .trim()
            .parse()
            .map_err(|_| format!("'{s}' isn't an f-stop like f/2.8"));
    }
    n.as_f64()
        .ok_or_else(|| format!("expected an f-stop like f/2.8, found {}", n.kind()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn lengths() {
        assert!(close(parse_length(&Node::Num(2.0)).unwrap(), 2.0));
        assert!(close(parse_length_str("3 ft").unwrap(), 0.9144));
        assert!(close(parse_length_str("3ft").unwrap(), 0.9144));
        assert!(close(parse_length_str("three feet").unwrap(), 0.9144));
        assert!(close(parse_length_str("20cm").unwrap(), 0.2));
        assert!(close(parse_length_str("6 inches").unwrap(), 0.1524));
        assert!(close(parse_length_str("-1.5 m").unwrap(), -1.5));
        assert!(parse_length_str("3 cubits").is_err());
        assert!(parse_length_str("tall").is_err());
    }

    #[test]
    fn points() {
        let p = parse_point(&Node::List(vec![Node::Num(1.0), Node::Str("2 ft".into())])).unwrap();
        assert_eq!(p.1, None);
        assert!(close(p.2, 0.6096));
    }

    #[test]
    fn camera_quantities() {
        assert!(close(
            parse_focal_length(&Node::Str("85mm".into())).unwrap(),
            85.0
        ));
        assert!(close(
            parse_f_stop(&Node::Str("f/1.4".into())).unwrap(),
            1.4
        ));
        assert!(close(parse_f_stop(&Node::Num(8.0)).unwrap(), 8.0));
        assert!(close(
            parse_kelvin(&Node::Str("2700K".into())).unwrap(),
            2700.0
        ));
        assert!(close(parse_degrees(&Node::Str("5°".into())).unwrap(), 5.0));
    }
}
