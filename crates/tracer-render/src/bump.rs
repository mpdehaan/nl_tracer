//! Small surface relief that changes how light reflects without changing the
//! geometry (bump mapping): water ripples and the faces and mortar joints of
//! brickwork. Each returns a shading normal; the geometry stays flat.

use crate::math::Vec3;

/// A deterministic hash of an integer lattice point, in [0, 1).
pub fn hash3(a: i64, b: i64, c: i64) -> f64 {
    let mut h = (a as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (b as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ (c as u64).wrapping_mul(0x1656_67B1_9E37_79F9);
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// Smooth value noise in [0, 1): random values at lattice points, blended
/// with a smoothstep.
pub fn value_noise(p: Vec3) -> f64 {
    let (fx, fy, fz) = (p.x.floor(), p.y.floor(), p.z.floor());
    let (x, y, z) = (fx as i64, fy as i64, fz as i64);
    let s = |t: f64| t * t * (3.0 - 2.0 * t);
    let (u, v, w) = (s(p.x - fx), s(p.y - fy), s(p.z - fz));
    let lerp = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let c = |i, j, k| hash3(x + i, y + j, z + k);
    lerp(
        lerp(
            lerp(c(0, 0, 0), c(1, 0, 0), u),
            lerp(c(0, 1, 0), c(1, 1, 0), u),
            v,
        ),
        lerp(
            lerp(c(0, 0, 1), c(1, 0, 1), u),
            lerp(c(0, 1, 1), c(1, 1, 1), u),
            v,
        ),
        w,
    )
}

/// Sum of `octaves` noise layers, each twice as fine and half as strong; about [0, 1).
pub fn fbm(p: Vec3, octaves: u32) -> f64 {
    let (mut sum, mut amp, mut freq, mut norm) = (0.0, 0.5, 1.0, 0.0);
    for i in 0..octaves {
        sum += amp * value_noise(p * freq + Vec3::splat(17.3 * i as f64));
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    sum / norm
}

/// Tilts `n` against the height field's gradient `grad` (taken along the surface).
fn tilt(n: Vec3, grad: Vec3) -> Vec3 {
    let along = grad - n * grad.dot(n);
    (n - along).normalized()
}

/// Ripples on water: a few sine waves of different lengths and directions.
/// `slope` is roughly the steepest the surface tilts (0.03 = slight).
pub fn ripple_normal(p: Vec3, n: Vec3, slope: f64) -> Vec3 {
    // Wavelengths in meters, and directions spread by the golden angle.
    const WAVES: [f64; 6] = [0.71, 0.43, 0.27, 0.17, 0.11, 0.07];
    let mut grad = Vec3::ZERO;
    for (i, &wl) in WAVES.iter().enumerate() {
        let a = i as f64 * 2.399_963;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let k = std::f64::consts::TAU / wl;
        let phase = std::f64::consts::TAU * hash3(i as i64, 7, 3);
        // Height a·sin(k d·p + φ), with a·k = slope / waves.
        let amp_k = slope / WAVES.len() as f64 * 1.6;
        grad += d * (amp_k * (k * d.dot(p) + phase).cos());
    }
    tilt(n, grad)
}

/// Where a point falls in running-bond brickwork on the plane facing `n`.
pub struct BrickCell {
    /// Row and column of the brick.
    pub row: i64,
    pub col: i64,
    /// Position inside the brick's cell (joint first), meters.
    pub u: f64,
    pub v: f64,
    /// Horizontal axis along the wall.
    pub axis: Vec3,
}

pub fn brick_cell(p: Vec3, n: Vec3, size: (f64, f64), joint: f64) -> BrickCell {
    let (along, axis) = if n.x.abs() > n.z.abs() {
        (p.z, Vec3::new(0.0, 0.0, 1.0))
    } else {
        (p.x, Vec3::X)
    };
    let (bw, bh) = (size.0 + joint, size.1 + joint);
    let row = (p.y / bh).floor();
    let shift = if (row as i64).rem_euclid(2) == 1 {
        0.5 * bw
    } else {
        0.0
    };
    let col = ((along + shift) / bw).floor();
    BrickCell {
        row: row as i64,
        col: col as i64,
        u: along + shift - col * bw,
        v: p.y - row * bh,
        axis,
    }
}

/// Depth of the brick surface at `(u, v)` within its cell (0 = brick face,
/// negative = recessed). Mortar sits in a shallow concave groove, brick edges
/// are slightly rounded, each brick leans a little, and faces are rough.
fn brick_height(
    c: &BrickCell,
    u: f64,
    v: f64,
    size: (f64, f64),
    joint: f64,
    faces_only: bool,
    p: Vec3,
) -> f64 {
    let rough = 0.0018 * (fbm(p * 70.0, 4) - 0.5) + 0.0005 * (value_noise(p * 400.0) - 0.5);
    if faces_only {
        return rough;
    }
    let (bw, bh) = (size.0 + joint, size.1 + joint);
    let depth = 0.008;
    let bevel = 0.006;
    let half = joint / 2.0;
    let profile = |x: f64| {
        // x: distance from the joint's center line.
        if x < half {
            -depth + 0.35 * depth * (x / half).powi(2)
        } else if x < half + bevel {
            let s = (x - half) / bevel;
            -0.65 * depth * (1.0 - s).powi(2)
        } else {
            0.0
        }
    };
    let du = (u - half).abs().min((u - bw - half).abs());
    let dv = (v - half).abs().min((v - bh - half).abs());
    let groove = profile(du).min(profile(dv));
    if groove <= -0.65 * depth * 0.999 && du.min(dv) < half {
        // In the mortar: sandy texture.
        return groove + 0.0008 * (fbm(p * 250.0, 2) - 0.5);
    }
    // Each brick leans slightly and bulges a little: no two are flush.
    let tu = 0.03 * (hash3(c.row, c.col, 1) - 0.5);
    let tv = 0.03 * (hash3(c.row, c.col, 2) - 0.5);
    let (cu, cv) = (u - bw / 2.0, v - bh / 2.0);
    let bulge = 0.002 * (1.0 - (2.0 * cu / bw).powi(2)) * (1.0 - (2.0 * cv / bh).powi(2));
    groove + tu * cu + tv * cv + bulge + rough
}

/// Shading normal of brickwork at `p` on a surface with normal `n`.
pub fn brick_normal(p: Vec3, n: Vec3, size: (f64, f64), joint: f64) -> Vec3 {
    let c = brick_cell(p, n, size, joint);
    let faces_only = n.y.abs() >= 0.7;
    let e = 0.0004;
    let h = |du: f64, dv: f64| {
        let q = p + c.axis * du + Vec3::new(0.0, dv, 0.0);
        brick_height(&c, c.u + du, c.v + dv, size, joint, faces_only, q)
    };
    let gu = (h(e, 0.0) - h(-e, 0.0)) / (2.0 * e);
    let gv = (h(0.0, e) - h(0.0, -e)) / (2.0 * e);
    let up = if faces_only {
        Vec3::new(0.0, 0.0, 1.0)
    } else {
        Vec3::new(0.0, 1.0, 0.0)
    };
    tilt(n, c.axis * gu + up * gv)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_deterministic_and_bounded() {
        let p = Vec3::new(1.3, -2.7, 0.4);
        assert_eq!(value_noise(p), value_noise(p));
        for i in 0..200 {
            let v = fbm(Vec3::splat(i as f64 * 0.37), 4);
            assert!((0.0..1.0).contains(&v));
        }
    }

    #[test]
    fn ripples_tilt_slightly() {
        let n = Vec3::new(0.0, 1.0, 0.0);
        let mut max_tilt: f64 = 0.0;
        for i in 0..400 {
            let p = Vec3::new(i as f64 * 0.013, 0.0, i as f64 * 0.007);
            let m = ripple_normal(p, n, 0.04);
            assert!((m.length() - 1.0).abs() < 1e-9);
            max_tilt = max_tilt.max(1.0 - m.dot(n));
        }
        assert!(max_tilt > 1e-5 && max_tilt < 0.01, "{max_tilt}");
    }

    #[test]
    fn mortar_tilts_more_than_brick_faces() {
        let n = Vec3::new(0.0, 0.0, 1.0);
        let size = (0.215, 0.065);
        // Middle of a brick vs. the edge of a horizontal joint (joint is 10 mm, v ≈ 7 mm).
        let face = brick_normal(Vec3::new(0.1, 0.04, 0.0), n, size, 0.01);
        let edge = brick_normal(Vec3::new(0.1, 0.0075, 0.0), n, size, 0.01);
        assert!(face.dot(n) > 0.99, "{face:?}");
        assert!(edge.dot(n) < face.dot(n), "{edge:?}");
    }
}
