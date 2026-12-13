//! Removes leftover sampling noise while keeping edges: an edge-avoiding
//! à-trous wavelet filter (Dammertz et al., HPG 2010). Each pass blurs with
//! a 5×5 B-spline kernel whose taps spread twice as far as the last, and each
//! tap's weight drops where the surface normal, depth, surface color or
//! (noisy) image color differs. Color is divided by the surface color before
//! filtering and multiplied back afterwards, so textures stay sharp. No
//! learned model: every weight is a fixed formula.

use crate::math::Vec3;
use rayon::prelude::*;

/// What the camera sees at each pixel, besides light: used to find edges.
#[derive(Clone, Debug)]
pub struct Guides {
    pub normal: Vec<Vec3>,
    pub depth: Vec<f64>,
    pub albedo: Vec<Vec3>,
}

const KERNEL: [f64; 5] = [1.0 / 16.0, 1.0 / 4.0, 3.0 / 8.0, 1.0 / 4.0, 1.0 / 16.0];
const PASSES: u32 = 5;
const ALBEDO_FLOOR: f64 = 0.03;

fn div(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x / b.x, a.y / b.y, a.z / b.z)
}

fn mulv(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x * b.x, a.y * b.y, a.z * b.z)
}

fn lum(c: Vec3) -> f64 {
    0.2126 * c.x + 0.7152 * c.y + 0.0722 * c.z
}

/// Filters `pixels` (linear RGB, `width`×`height`) using `guides`.
pub fn denoise(pixels: &[Vec3], width: u32, height: u32, guides: &Guides) -> Vec<Vec3> {
    let (w, h) = (width as i64, height as i64);
    let floor = |a: Vec3| {
        Vec3::new(
            a.x.max(ALBEDO_FLOOR),
            a.y.max(ALBEDO_FLOOR),
            a.z.max(ALBEDO_FLOOR),
        )
    };
    let mut cur: Vec<Vec3> = pixels
        .iter()
        .zip(&guides.albedo)
        .map(|(&c, &a)| div(c, floor(a)))
        .collect();
    let mut sigma_c = 0.6;
    for pass in 0..PASSES {
        let step = 1i64 << pass;
        let src = &cur;
        let next: Vec<Vec3> = (0..w * h)
            .into_par_iter()
            .map(|i| {
                let (x, y) = (i % w, i / w);
                let p = i as usize;
                let (cp, np, dp, ap) =
                    (src[p], guides.normal[p], guides.depth[p], guides.albedo[p]);
                let tp = cp / (1.0 + lum(cp));
                let (mut sum, mut wsum) = (Vec3::ZERO, 0.0);
                for (j, kj) in KERNEL.iter().enumerate() {
                    let qy = y + (j as i64 - 2) * step;
                    if !(0..h).contains(&qy) {
                        continue;
                    }
                    for (k, kk) in KERNEL.iter().enumerate() {
                        let qx = x + (k as i64 - 2) * step;
                        if !(0..w).contains(&qx) {
                            continue;
                        }
                        let q = (qy * w + qx) as usize;
                        let cq = src[q];
                        let tq = cq / (1.0 + lum(cq));
                        let dc = (tp - tq).length_squared() / (sigma_c * sigma_c);
                        let wn = np.dot(guides.normal[q]).max(0.0).powi(32);
                        let dd = (dp - guides.depth[q]).abs() / (0.03 * dp.max(1e-3) * step as f64);
                        let da = (ap - guides.albedo[q]).length_squared() / 0.004;
                        let wgt = kj * kk * wn * (-(dc + dd + da)).exp();
                        sum += cq * wgt;
                        wsum += wgt;
                    }
                }
                if wsum > 0.0 { sum / wsum } else { cp }
            })
            .collect();
        cur = next;
        sigma_c *= 0.5;
    }
    cur.iter()
        .zip(&guides.albedo)
        .map(|(&c, &a)| mulv(c, floor(a)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    #[test]
    fn smooths_noise_and_keeps_an_edge() {
        let (w, h) = (32u32, 16u32);
        let mut rng = Rng::new(1, 2);
        let mut px = Vec::new();
        let mut albedo = Vec::new();
        for _y in 0..h {
            for x in 0..w {
                let base = if x < 16 { 0.2 } else { 0.8 };
                albedo.push(Vec3::splat(base));
                px.push(Vec3::splat(base * (0.5 + rng.f64())));
            }
        }
        let n = (w * h) as usize;
        let g = Guides {
            normal: vec![Vec3::new(0.0, 0.0, 1.0); n],
            depth: vec![1.0; n],
            albedo,
        };
        let out = denoise(&px, w, h, &g);
        let spread = |v: &[Vec3], x0: u32, x1: u32| {
            let vals: Vec<f64> = (0..h)
                .flat_map(|y| (x0..x1).map(move |x| (y * w + x) as usize))
                .map(|i| v[i].x)
                .collect();
            let m = vals.iter().sum::<f64>() / vals.len() as f64;
            (
                m,
                vals.iter().map(|v| (v - m).powi(2)).sum::<f64>() / vals.len() as f64,
            )
        };
        let (_, before) = spread(&px, 2, 14);
        let (left, after) = spread(&out, 2, 14);
        let (right, _) = spread(&out, 18, 30);
        assert!(after < before * 0.2, "{after} vs {before}");
        assert!(
            (left - 0.2).abs() < 0.05 && (right - 0.8).abs() < 0.1,
            "{left} {right}"
        );
    }
}
