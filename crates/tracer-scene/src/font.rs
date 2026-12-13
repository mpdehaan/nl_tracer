//! A single-stroke font written in code, for neon signs, tube lettering and
//! (later) printed text. Glyphs are polylines on a cap height of 1; arcs are
//! approximated by short segments. Also: bending a path's corners into arcs.

use tracer_render::Vec3;

type Stroke = Vec<(f64, f64)>;

/// Points along an elliptical arc, angles in degrees (counter-clockwise from +x).
fn arc(cx: f64, cy: f64, rx: f64, ry: f64, from: f64, to: f64) -> Stroke {
    let steps = (((to - from).abs() / 12.0).ceil() as usize).max(2);
    (0..=steps)
        .map(|i| {
            let a = (from + (to - from) * i as f64 / steps as f64).to_radians();
            (cx + rx * a.cos(), cy + ry * a.sin())
        })
        .collect()
}

fn line(points: &[(f64, f64)]) -> Stroke {
    points.to_vec()
}

/// Joins strokes end to end into one.
fn chain(parts: Vec<Stroke>) -> Stroke {
    let mut out: Stroke = Vec::new();
    for p in parts {
        for q in p {
            if out
                .last()
                .is_none_or(|l| (l.0 - q.0).abs() > 1e-9 || (l.1 - q.1).abs() > 1e-9)
            {
                out.push(q);
            }
        }
    }
    out
}

/// Width and strokes of a glyph, or `None` if the font doesn't have it.
fn glyph(c: char) -> Option<(f64, Vec<Stroke>)> {
    let g = match c.to_ascii_uppercase() {
        ' ' => (0.4, vec![]),
        'A' => (
            0.6,
            vec![
                line(&[(0.0, 0.0), (0.3, 1.0), (0.6, 0.0)]),
                line(&[(0.12, 0.4), (0.48, 0.4)]),
            ],
        ),
        'B' => (
            0.6,
            vec![chain(vec![
                line(&[(0.0, 0.5), (0.0, 1.0), (0.32, 1.0)]),
                arc(0.32, 0.75, 0.24, 0.25, 90.0, -90.0),
                line(&[(0.32, 0.5), (0.0, 0.5), (0.0, 0.0), (0.34, 0.0)]),
                arc(0.34, 0.25, 0.26, 0.25, -90.0, 90.0),
                line(&[(0.34, 0.5), (0.0, 0.5)]),
            ])],
        ),
        'C' => (0.6, vec![arc(0.32, 0.5, 0.32, 0.5, 40.0, 320.0)]),
        'D' => (
            0.6,
            vec![chain(vec![
                line(&[(0.0, 0.0), (0.0, 1.0), (0.22, 1.0)]),
                arc(0.22, 0.5, 0.38, 0.5, 90.0, -90.0),
                line(&[(0.22, 0.0), (0.0, 0.0)]),
            ])],
        ),
        'E' => (
            0.5,
            vec![
                line(&[(0.5, 1.0), (0.0, 1.0), (0.0, 0.0), (0.5, 0.0)]),
                line(&[(0.0, 0.5), (0.4, 0.5)]),
            ],
        ),
        'F' => (
            0.5,
            vec![
                line(&[(0.5, 1.0), (0.0, 1.0), (0.0, 0.0)]),
                line(&[(0.0, 0.5), (0.4, 0.5)]),
            ],
        ),
        'G' => (
            0.62,
            vec![chain(vec![
                arc(0.32, 0.5, 0.32, 0.5, 40.0, 360.0),
                line(&[(0.64, 0.5), (0.36, 0.5)]),
            ])],
        ),
        'H' => (
            0.56,
            vec![
                line(&[(0.0, 0.0), (0.0, 1.0)]),
                line(&[(0.56, 0.0), (0.56, 1.0)]),
                line(&[(0.0, 0.5), (0.56, 0.5)]),
            ],
        ),
        'I' => (0.0, vec![line(&[(0.0, 0.0), (0.0, 1.0)])]),
        'J' => (
            0.46,
            vec![chain(vec![
                line(&[(0.46, 1.0), (0.46, 0.24)]),
                arc(0.23, 0.24, 0.23, 0.24, 0.0, -180.0),
            ])],
        ),
        'K' => (
            0.52,
            vec![
                line(&[(0.0, 0.0), (0.0, 1.0)]),
                line(&[(0.5, 1.0), (0.0, 0.42)]),
                line(&[(0.16, 0.6), (0.52, 0.0)]),
            ],
        ),
        'L' => (0.46, vec![line(&[(0.0, 1.0), (0.0, 0.0), (0.46, 0.0)])]),
        'M' => (
            0.7,
            vec![line(&[
                (0.0, 0.0),
                (0.0, 1.0),
                (0.35, 0.38),
                (0.7, 1.0),
                (0.7, 0.0),
            ])],
        ),
        'N' => (
            0.56,
            vec![line(&[(0.0, 0.0), (0.0, 1.0), (0.56, 0.0), (0.56, 1.0)])],
        ),
        'O' => (0.66, vec![arc(0.33, 0.5, 0.33, 0.5, 90.0, 450.0)]),
        'P' => (
            0.54,
            vec![chain(vec![
                line(&[(0.0, 0.0), (0.0, 1.0), (0.28, 1.0)]),
                arc(0.28, 0.74, 0.26, 0.26, 90.0, -90.0),
                line(&[(0.28, 0.48), (0.0, 0.48)]),
            ])],
        ),
        'Q' => (
            0.66,
            vec![
                arc(0.33, 0.5, 0.33, 0.5, 90.0, 450.0),
                line(&[(0.42, 0.22), (0.7, -0.06)]),
            ],
        ),
        'R' => (
            0.56,
            vec![
                chain(vec![
                    line(&[(0.0, 0.0), (0.0, 1.0), (0.28, 1.0)]),
                    arc(0.28, 0.74, 0.26, 0.26, 90.0, -90.0),
                    line(&[(0.28, 0.48), (0.0, 0.48)]),
                ]),
                line(&[(0.26, 0.48), (0.56, 0.0)]),
            ],
        ),
        'S' => (
            0.56,
            vec![chain(vec![
                arc(0.28, 0.75, 0.27, 0.25, 15.0, 270.0),
                arc(0.28, 0.25, 0.28, 0.25, 90.0, -165.0),
            ])],
        ),
        'T' => (
            0.6,
            vec![
                line(&[(0.0, 1.0), (0.6, 1.0)]),
                line(&[(0.3, 1.0), (0.3, 0.0)]),
            ],
        ),
        'U' => (
            0.56,
            vec![chain(vec![
                line(&[(0.0, 1.0), (0.0, 0.28)]),
                arc(0.28, 0.28, 0.28, 0.28, 180.0, 360.0),
                line(&[(0.56, 0.28), (0.56, 1.0)]),
            ])],
        ),
        'V' => (0.6, vec![line(&[(0.0, 1.0), (0.3, 0.0), (0.6, 1.0)])]),
        'W' => (
            0.84,
            vec![line(&[
                (0.0, 1.0),
                (0.21, 0.0),
                (0.42, 0.7),
                (0.63, 0.0),
                (0.84, 1.0),
            ])],
        ),
        'X' => (
            0.56,
            vec![
                line(&[(0.0, 0.0), (0.56, 1.0)]),
                line(&[(0.0, 1.0), (0.56, 0.0)]),
            ],
        ),
        'Y' => (
            0.6,
            vec![
                line(&[(0.0, 1.0), (0.3, 0.5), (0.6, 1.0)]),
                line(&[(0.3, 0.5), (0.3, 0.0)]),
            ],
        ),
        'Z' => (
            0.56,
            vec![line(&[(0.0, 1.0), (0.56, 1.0), (0.0, 0.0), (0.56, 0.0)])],
        ),
        '0' => (0.6, vec![arc(0.3, 0.5, 0.3, 0.5, 90.0, 450.0)]),
        '1' => (0.26, vec![line(&[(0.0, 0.8), (0.26, 1.0), (0.26, 0.0)])]),
        '2' => (
            0.58,
            vec![chain(vec![
                arc(0.29, 0.71, 0.28, 0.29, 160.0, -35.0),
                line(&[(0.0, 0.0), (0.58, 0.0)]),
            ])],
        ),
        '3' => (
            0.56,
            vec![chain(vec![
                arc(0.28, 0.76, 0.25, 0.24, 155.0, -90.0),
                arc(0.28, 0.26, 0.28, 0.26, 90.0, -155.0),
            ])],
        ),
        '4' => (
            0.6,
            vec![line(&[(0.46, 0.0), (0.46, 1.0), (0.0, 0.3), (0.6, 0.3)])],
        ),
        '5' => (
            0.56,
            vec![chain(vec![
                line(&[(0.52, 1.0), (0.06, 1.0), (0.02, 0.56)]),
                arc(0.27, 0.3, 0.29, 0.3, 120.0, -155.0),
            ])],
        ),
        '6' => (
            0.6,
            vec![
                line(&[(0.48, 1.0), (0.06, 0.42)]),
                arc(0.3, 0.3, 0.3, 0.3, 0.0, 360.0),
            ],
        ),
        '7' => (0.56, vec![line(&[(0.0, 1.0), (0.56, 1.0), (0.18, 0.0)])]),
        '8' => (
            0.56,
            vec![
                arc(0.28, 0.76, 0.24, 0.24, 270.0, 630.0),
                arc(0.28, 0.26, 0.28, 0.26, 90.0, 450.0),
            ],
        ),
        '9' => (
            0.6,
            vec![
                arc(0.3, 0.7, 0.3, 0.3, 0.0, 360.0),
                line(&[(0.6, 0.7), (0.42, 0.0)]),
            ],
        ),
        '-' => (0.36, vec![line(&[(0.0, 0.5), (0.36, 0.5)])]),
        '.' => (0.0, vec![line(&[(0.0, 0.0), (0.0, 0.02)])]),
        '!' => (
            0.0,
            vec![
                line(&[(0.0, 1.0), (0.0, 0.3)]),
                line(&[(0.0, 0.02), (0.0, 0.0)]),
            ],
        ),
        '\'' => (0.0, vec![line(&[(0.0, 1.0), (0.0, 0.78)])]),
        _ => return None,
    };
    Some(g)
}

/// Letters set in a line: polylines in meters on the xy plane (front toward
/// +z), centered on the origin, with capitals `height` tall. Characters the
/// font lacks are returned for the report.
pub fn layout(text: &str, height: f64, tube: f64) -> (Vec<Vec<Vec3>>, Vec<char>) {
    let gap = 0.22 + tube / height.max(1e-9);
    let mut strokes = Vec::new();
    let mut missing = Vec::new();
    let mut x = 0.0;
    let mut first = true;
    for c in text.chars() {
        let Some((width, glyph_strokes)) = glyph(c) else {
            if !missing.contains(&c) {
                missing.push(c);
            }
            continue;
        };
        if !first {
            x += gap;
        }
        first = false;
        for s in glyph_strokes {
            strokes.push(
                s.into_iter()
                    .map(|(gx, gy)| Vec3::new((x + gx) * height, (gy - 0.5) * height, 0.0))
                    .collect::<Vec<_>>(),
            );
        }
        x += width;
    }
    // Center on the drawn extent.
    let (lo, hi) = strokes
        .iter()
        .flatten()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p.x), hi.max(p.x))
        });
    let shift = if lo <= hi { (lo + hi) / 2.0 } else { 0.0 };
    for s in &mut strokes {
        for p in s.iter_mut() {
            p.x -= shift;
        }
    }
    (strokes, missing)
}

/// A path with each corner bent into an arc of `radius` (limited so arcs fit).
pub fn bend_corners(points: &[Vec3], closed: bool, radius: f64) -> Vec<Vec3> {
    let n = points.len();
    if radius <= 0.0 || n < 3 {
        let mut out = points.to_vec();
        if closed && n > 1 {
            out.push(points[0]);
        }
        return out;
    }
    let mut out = Vec::new();
    let corner = |i: usize| -> Vec<Vec3> {
        let p = points[i];
        let (a, b) = (points[(i + n - 1) % n], points[(i + 1) % n]);
        let (d1, d2) = ((a - p).normalized(), (b - p).normalized());
        let cos = d1.dot(d2).clamp(-1.0, 1.0);
        let half = cos.acos() / 2.0;
        // Folding back on itself, or already straight: nothing to bend.
        if half < 1e-3 || half > std::f64::consts::FRAC_PI_2 - 1e-3 {
            return vec![p];
        }
        // Keep the tangent points within half of each neighboring edge.
        let reach = ((a - p).length().min((b - p).length()) * 0.5).min(radius / half.tan());
        let r = reach * half.tan();
        let (t1, t2) = (p + d1 * reach, p + d2 * reach);
        let center = p + (d1 + d2).normalized() * (r / half.sin());
        let (u, v) = (t1 - center, t2 - center);
        let angle = (u.normalized().dot(v.normalized())).clamp(-1.0, 1.0).acos();
        let steps = ((angle.to_degrees() / 12.0).ceil() as usize).max(2);
        (0..=steps)
            .map(|k| {
                let t = k as f64 / steps as f64;
                let (sa, sb) = (((1.0 - t) * angle).sin(), (t * angle).sin());
                center + (u * sa + v * sb) / angle.sin()
            })
            .collect()
    };
    for (i, &p) in points.iter().enumerate() {
        if !closed && (i == 0 || i == n - 1) {
            out.push(p);
        } else {
            out.extend(corner(i));
        }
    }
    if closed {
        out.push(out[0]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_sign_layout() {
        let (strokes, missing) = layout("OPEN", 0.3, 0.012);
        assert!(missing.is_empty());
        assert_eq!(strokes.len(), 1 + 1 + 2 + 1);
        let xs: Vec<f64> = strokes.iter().flatten().map(|p| p.x).collect();
        let (lo, hi) = (
            xs.iter().cloned().fold(f64::INFINITY, f64::min),
            xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
        );
        assert!((lo + hi).abs() < 1e-9, "centered");
        let ys: Vec<f64> = strokes.iter().flatten().map(|p| p.y).collect();
        assert!(ys.iter().all(|y| y.abs() <= 0.15 + 1e-9));
    }

    #[test]
    fn every_letter_and_digit_exists() {
        for c in ('A'..='Z').chain('0'..='9').chain("abc -.!'".chars()) {
            assert!(glyph(c).is_some(), "{c}");
        }
        let (_, missing) = layout("Café ☕", 1.0, 0.0);
        assert_eq!(missing, vec!['é', '☕']);
    }

    #[test]
    fn bent_rectangle_stays_inside_corners() {
        let rect = [
            Vec3::new(-1.0, -0.5, 0.0),
            Vec3::new(1.0, -0.5, 0.0),
            Vec3::new(1.0, 0.5, 0.0),
            Vec3::new(-1.0, 0.5, 0.0),
        ];
        let path = bend_corners(&rect, true, 0.2);
        assert!(path.len() > 12);
        assert!(
            path.iter()
                .all(|p| p.x.abs() <= 1.0 + 1e-9 && p.y.abs() <= 0.5 + 1e-9)
        );
        // The exact corner is cut off.
        assert!(
            path.iter()
                .all(|p| (p.x.abs() - 1.0).abs() > 1e-3 || (p.y.abs() - 0.5).abs() > 1e-3)
        );
        assert_eq!(path.first(), path.last());
    }
}
