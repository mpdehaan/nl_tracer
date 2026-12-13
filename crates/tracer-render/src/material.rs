//! Materials: how a surface scatters or emits light at one wavelength.
//!
//! Lambert diffuse; GGX microfacet metal (Smith shadowing, visible-normal
//! sampling, Schlick Fresnel); smooth dielectric; "plastic" (a diffuse base under
//! a GGX clear coat); emitters. Each non-delta material can be evaluated for
//! any pair of directions, which next-event estimation needs. Layered
//! materials (wetness, dirt) come in M4.

use crate::geometry::Hit;
use crate::math::{Vec3, onb, reflect, refract};
use crate::rng::Rng;
use crate::spectrum::{Ior, Spectrum};

#[derive(Clone, Debug)]
pub enum Texture {
    Solid(Spectrum),
    /// 3D checkerboard with cells `scale` meters across.
    Checker {
        a: Spectrum,
        b: Spectrum,
        scale: f64,
    },
    /// Running-bond brickwork on the plane the surface mostly faces. `size`
    /// is one brick (length, height); `joint` the mortar width. Each brick's
    /// shade varies a little, deterministically.
    Brick {
        brick: Spectrum,
        mortar: Spectrum,
        size: (f64, f64),
        joint: f64,
    },
}

/// A deterministic hash of a brick's cell, mapped to [0, 1).
fn cell_hash(a: i64, b: i64) -> f64 {
    let mut h = (a as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (b as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    (h >> 11) as f64 / (1u64 << 53) as f64
}

impl Texture {
    /// Value at point `p` on a surface with normal `n`.
    pub fn eval(&self, p: Vec3, n: Vec3, l: f64) -> f64 {
        match self {
            Texture::Solid(s) => s.eval(l),
            Texture::Checker { a, b, scale } => {
                // Nudge so surfaces lying exactly on a cell boundary don't flicker.
                let q = (p + Vec3::splat(1e-4)) / *scale;
                let cell = q.x.floor() as i64 + q.y.floor() as i64 + q.z.floor() as i64;
                if cell.rem_euclid(2) == 0 {
                    a.eval(l)
                } else {
                    b.eval(l)
                }
            }
            Texture::Brick {
                brick,
                mortar,
                size,
                joint,
            } => {
                // Lay bricks along whichever horizontal axis the surface runs.
                let along = if n.x.abs() > n.z.abs() { p.z } else { p.x };
                let (bw, bh) = (size.0 + joint, size.1 + joint);
                let row = (p.y / bh).floor();
                let shift = if (row as i64).rem_euclid(2) == 1 {
                    0.5 * bw
                } else {
                    0.0
                };
                let col = ((along + shift) / bw).floor();
                let (u, v) = (along + shift - col * bw, p.y - row * bh);
                // Horizontal surfaces (tops of walls) show brick faces only.
                let in_joint = n.y.abs() < 0.7 && (u < *joint || v < *joint);
                // Fired clay and mortar are speckled, not flat paint.
                let grain = crate::bump::fbm(p * 60.0, 3);
                if in_joint {
                    mortar.eval(l) * (0.75 + 0.5 * crate::bump::fbm(p * 300.0, 2))
                } else {
                    let speck = crate::bump::value_noise(p * 500.0);
                    brick.eval(l)
                        * (0.78 + 0.4 * cell_hash(row as i64, col as i64))
                        * (0.7 + 0.5 * grain)
                        * (0.85 + 0.25 * speck)
                }
            }
        }
    }
}

impl From<Spectrum> for Texture {
    fn from(s: Spectrum) -> Self {
        Texture::Solid(s)
    }
}

#[derive(Clone, Debug)]
pub enum Material {
    Diffuse {
        albedo: Texture,
    },
    Metal {
        albedo: Spectrum,
        roughness: f64,
    },
    /// Clear, smooth, refractive. `tint` multiplies each transmission and reflection.
    /// `absorption` (per meter) dims light traveling inside, more at some
    /// wavelengths than others. `ripple` is the slope of small surface waves
    /// (0 = still). A `liquid` surface lets light from lamps reach what lies
    /// beneath it directly (an approximation: the bending at the surface and
    /// the focused patterns it would make are ignored).
    Dielectric {
        ior: Ior,
        tint: Spectrum,
        absorption: Option<Spectrum>,
        ripple: f64,
        liquid: bool,
    },
    /// Diffuse base under a glossy clear coat: paint, plastic, varnish.
    Plastic {
        albedo: Spectrum,
        ior: f64,
        roughness: f64,
    },
    /// Light source. Emits on both sides and does not scatter.
    Emissive {
        emission: Spectrum,
        intensity: f64,
    },
}

/// Values at the four wavelengths a path carries (hero wavelength first).
pub type Spec = [f64; 4];

/// A sampled direction. `weight` is f·cos/pdf per wavelength; `pdf` is the
/// solid-angle density (meaningless when `delta`). `collapse` means the
/// direction only holds for the hero wavelength (dispersion), so the others
/// must be dropped.
pub struct Scatter {
    pub dir: Vec3,
    pub weight: Spec,
    pub pdf: f64,
    pub delta: bool,
    pub collapse: bool,
}

fn each(l: &Spec, f: impl Fn(f64) -> f64) -> Spec {
    [f(l[0]), f(l[1]), f(l[2]), f(l[3])]
}

/// Metal smoother than this is followed like a mirror by the denoiser's guides.
const GUIDE_MIRROR_ROUGHNESS: f64 = 0.25;

/// Roughness below this is treated as a perfect mirror.
const SMOOTH: f64 = 1e-3;

fn schlick(cos: f64, eta: f64) -> f64 {
    let r0 = ((1.0 - eta) / (1.0 + eta)).powi(2);
    r0 + (1.0 - r0) * (1.0 - cos).powi(5)
}

fn schlick_f0(cos: f64, f0: f64) -> f64 {
    f0 + (1.0 - f0) * (1.0 - cos.clamp(0.0, 1.0)).powi(5)
}

/// GGX width from perceptual roughness.
fn alpha(roughness: f64) -> f64 {
    (roughness * roughness).max(0.0)
}

/// GGX microfacet distribution and Smith masking in a local frame (normal = z).
mod ggx {
    use crate::math::Vec3;
    use std::f64::consts::{PI, TAU};

    pub fn d(h: Vec3, a: f64) -> f64 {
        let a2 = a * a;
        let c = h.z * h.z * (a2 - 1.0) + 1.0;
        a2 / (PI * c * c)
    }

    pub fn g1(v: Vec3, a: f64) -> f64 {
        let c = v.z.abs();
        2.0 * c / (c + (a * a + (1.0 - a * a) * c * c).sqrt())
    }

    /// Heitz 2018: a microfacet normal drawn from the normals visible from `v`.
    pub fn sample_vndf(v: Vec3, a: f64, u1: f64, u2: f64) -> Vec3 {
        let vh = Vec3::new(a * v.x, a * v.y, v.z).normalized();
        let lensq = vh.x * vh.x + vh.y * vh.y;
        let t1 = if lensq > 0.0 {
            Vec3::new(-vh.y, vh.x, 0.0) / lensq.sqrt()
        } else {
            Vec3::new(1.0, 0.0, 0.0)
        };
        let t2 = vh.cross(t1);
        let r = u1.sqrt();
        let phi = TAU * u2;
        let p1 = r * phi.cos();
        let s = 0.5 * (1.0 + vh.z);
        let p2 = (1.0 - s) * (1.0 - p1 * p1).max(0.0).sqrt() + s * r * phi.sin();
        let nh = t1 * p1 + t2 * p2 + vh * (1.0 - p1 * p1 - p2 * p2).max(0.0).sqrt();
        Vec3::new(a * nh.x, a * nh.y, nh.z.max(1e-9)).normalized()
    }

    /// Density of reflected direction `wi` under VNDF sampling from `wo`.
    pub fn pdf(wo: Vec3, wi: Vec3, a: f64) -> f64 {
        let h = (wo + wi).normalized();
        g1(wo, a) * d(h, a) / (4.0 * wo.z)
    }

    /// f·cos for a reflecting microfacet lobe, without Fresnel.
    pub fn f_cos(wo: Vec3, wi: Vec3, a: f64) -> f64 {
        let h = (wo + wi).normalized();
        d(h, a) * g1(wo, a) * g1(wi, a) / (4.0 * wo.z)
    }
}

/// Local frame around the shading normal.
struct Frame {
    t: Vec3,
    b: Vec3,
    n: Vec3,
}

impl Frame {
    fn new(n: Vec3) -> Self {
        let (t, b) = onb(n);
        Frame { t, b, n }
    }
    fn to_local(&self, v: Vec3) -> Vec3 {
        Vec3::new(v.dot(self.t), v.dot(self.b), v.dot(self.n))
    }
    fn to_world(&self, v: Vec3) -> Vec3 {
        self.t * v.x + self.b * v.y + self.n * v.z
    }
}

fn cosine_sample(rng: &mut Rng) -> Vec3 {
    let (x, y) = rng.in_unit_disk();
    Vec3::new(x, y, (1.0 - x * x - y * y).max(0.0).sqrt())
}

/// Probability of picking the coat lobe of plastic.
fn coat_probability(cos_o: f64, ior: f64) -> f64 {
    schlick(cos_o, 1.0 / ior).clamp(0.08, 0.9)
}

impl Material {
    pub fn emitted(&self, l: f64) -> f64 {
        match self {
            Material::Emissive {
                emission,
                intensity,
            } => emission.eval(l) * intensity,
            _ => 0.0,
        }
    }

    pub fn emitted4(&self, l: &Spec) -> Spec {
        each(l, |x| self.emitted(x))
    }

    pub fn is_emissive(&self) -> bool {
        matches!(self, Material::Emissive { .. })
    }

    /// True when [`Material::eval`] can be non-zero (light sampling is worthwhile).
    /// Shading normal from surface relief (ripples, brickwork), if any. Only
    /// returned when it still faces the side the ray came from.
    pub fn bump(&self, hit: &Hit, wo: Vec3) -> Option<Vec3> {
        let n = match self {
            Material::Dielectric { ripple, .. } if *ripple > 0.0 => {
                crate::bump::ripple_normal(hit.point, hit.normal, *ripple)
            }
            Material::Diffuse {
                albedo: Texture::Brick { size, joint, .. },
            } => crate::bump::brick_normal(hit.point, hit.normal, *size, *joint),
            _ => return None,
        };
        (n.dot(wo) > 0.02).then_some(n)
    }

    /// Surface color for the denoiser's edge finding, as rough RGB; `None`
    /// for mirror-like surfaces the guide should look through.
    pub fn guide_albedo(&self, hit: &Hit) -> Option<Vec3> {
        let rgb = |f: &dyn Fn(f64) -> f64| Vec3::new(f(610.0), f(550.0), f(465.0));
        match self {
            Material::Diffuse { albedo } => Some(rgb(&|l| albedo.eval(hit.point, hit.normal, l))),
            Material::Plastic { albedo, .. } => Some(rgb(&|l| albedo.eval(l))),
            // Polished metal shows sharp reflections: guide through them instead.
            Material::Metal { albedo, roughness } if *roughness >= GUIDE_MIRROR_ROUGHNESS => {
                Some(rgb(&|l| albedo.eval(l)))
            }
            Material::Emissive { .. } => Some(Vec3::splat(1.0)),
            _ => None,
        }
    }

    /// Absorption per meter inside this material, if it has any.
    pub fn absorption(&self) -> Option<&Spectrum> {
        match self {
            Material::Dielectric { absorption, .. } => absorption.as_ref(),
            _ => None,
        }
    }

    /// A liquid surface: shadow rays pass through it (see [`Material::Dielectric`]).
    pub fn is_liquid(&self) -> bool {
        matches!(self, Material::Dielectric { liquid: true, .. })
    }

    /// Fraction of light passing through this surface at `cos` to its normal.
    pub fn transmittance(&self, cos: f64, front_face: bool, l: f64) -> f64 {
        match self {
            Material::Dielectric { ior, tint, .. } => {
                let n_l = ior.at(l);
                let eta = if front_face { 1.0 / n_l } else { n_l };
                let sin = (1.0 - cos * cos).max(0.0).sqrt();
                if eta * sin > 1.0 {
                    0.0
                } else {
                    (1.0 - schlick(cos, eta)) * tint.eval(l)
                }
            }
            _ => 0.0,
        }
    }

    pub fn has_smooth_part(&self) -> bool {
        match self {
            Material::Diffuse { .. } | Material::Plastic { .. } => true,
            Material::Metal { roughness, .. } => alpha(*roughness) >= SMOOTH,
            Material::Dielectric { .. } | Material::Emissive { .. } => false,
        }
    }

    /// f·cos per wavelength and the sampling density, for light leaving toward
    /// `wo` and arriving from `wi` (unit, pointing away), excluding delta lobes.
    pub fn eval(&self, wo: Vec3, wi: Vec3, hit: &Hit, l: &Spec, split: bool) -> (Spec, f64) {
        let f = Frame::new(hit.normal);
        let (o, i) = (f.to_local(wo), f.to_local(wi));
        if o.z <= 0.0 || i.z <= 0.0 {
            return ([0.0; 4], 0.0);
        }
        match self {
            Material::Diffuse { albedo } => (
                each(l, |x| {
                    albedo.eval(hit.point, hit.normal, x) * i.z * FRAC_1_PI
                }),
                i.z * FRAC_1_PI,
            ),
            Material::Metal { albedo, roughness } => {
                let a = alpha(*roughness);
                if a < SMOOTH {
                    return ([0.0; 4], 0.0);
                }
                let h = (o + i).normalized();
                let g = ggx::f_cos(o, i, a);
                let c = o.dot(h);
                (
                    each(l, |x| g * schlick_f0(c, albedo.eval(x))),
                    ggx::pdf(o, i, a),
                )
            }
            Material::Plastic {
                albedo,
                ior,
                roughness,
            } => {
                let a = alpha(*roughness);
                let ps = if split && a < SMOOTH {
                    0.0
                } else {
                    coat_probability(o.z, *ior)
                };
                let through = (1.0 - schlick(o.z, 1.0 / ior))
                    * (1.0 - schlick(i.z, 1.0 / ior))
                    * i.z
                    * FRAC_1_PI;
                let mut pdf = (1.0 - ps) * i.z * FRAC_1_PI;
                let mut coat = 0.0;
                if a >= SMOOTH {
                    let h = (o + i).normalized();
                    coat = ggx::f_cos(o, i, a) * schlick(o.dot(h), 1.0 / ior);
                    pdf += ps * ggx::pdf(o, i, a);
                }
                (each(l, |x| albedo.eval(x) * through + coat), pdf)
            }
            Material::Dielectric { .. } | Material::Emissive { .. } => ([0.0; 4], 0.0),
        }
    }

    /// For a smooth clear coat: the mirror direction and its Fresnel weight,
    /// so the caller can trace the reflection separately ("split") and call
    /// `scatter`/`eval` with `split` for the rest.
    pub fn smooth_coat(&self, wo: Vec3, hit: &Hit) -> Option<(Vec3, f64)> {
        match self {
            Material::Plastic { ior, roughness, .. } if alpha(*roughness) < SMOOTH => {
                let c = wo.dot(hit.normal);
                (c > 0.0).then(|| (reflect(-wo, hit.normal), schlick(c, 1.0 / ior)))
            }
            _ => None,
        }
    }

    /// Picks a direction for light arriving at `hit` and leaving along `-ray_dir`.
    /// Choices are made with the hero wavelength `l[0]`. With `split`, a
    /// smooth coat is left out (the caller traced it).
    pub fn scatter(
        &self,
        ray_dir: Vec3,
        hit: &Hit,
        l: &Spec,
        split: bool,
        rng: &mut Rng,
    ) -> Option<Scatter> {
        let d = ray_dir.normalized();
        let n = hit.normal;
        let wo = -d;
        let frame = Frame::new(n);
        let o = frame.to_local(wo);
        let smooth = |dir: Vec3, weight: Spec, delta: bool, pdf: f64| {
            Some(Scatter {
                dir,
                weight,
                pdf,
                delta,
                collapse: false,
            })
        };
        match self {
            Material::Diffuse { albedo } => {
                let i = cosine_sample(rng);
                smooth(
                    frame.to_world(i),
                    each(l, |x| albedo.eval(hit.point, hit.normal, x)),
                    false,
                    i.z * FRAC_1_PI,
                )
            }
            Material::Metal { albedo, roughness } => {
                let a = alpha(*roughness);
                if a < SMOOTH || o.z <= 0.0 {
                    let c = o.z.abs();
                    return smooth(
                        reflect(d, n),
                        each(l, |x| schlick_f0(c, albedo.eval(x))),
                        true,
                        0.0,
                    );
                }
                let h = ggx::sample_vndf(o, a, rng.f64(), rng.f64());
                let i = reflect(-o, h);
                if i.z <= 0.0 {
                    return None;
                }
                let (c, g) = (o.dot(h), ggx::g1(i, a));
                smooth(
                    frame.to_world(i),
                    each(l, |x| schlick_f0(c, albedo.eval(x)) * g),
                    false,
                    ggx::pdf(o, i, a),
                )
            }
            Material::Dielectric { ior, tint, .. } => {
                let n_l = ior.at(l[0]);
                let eta = if hit.front_face { 1.0 / n_l } else { n_l };
                let cos = wo.dot(n).min(1.0);
                let sin = (1.0 - cos * cos).max(0.0).sqrt();
                let reflected = eta * sin > 1.0 || schlick(cos, eta) > rng.f64();
                let dir = if reflected {
                    reflect(d, n)
                } else {
                    refract(d, n, eta)
                };
                // Refraction (and Fresnel) differ per wavelength when the index does.
                let collapse = ior.is_dispersive();
                Some(Scatter {
                    dir,
                    weight: each(l, |x| tint.eval(x)),
                    pdf: 0.0,
                    delta: true,
                    collapse,
                })
            }
            Material::Plastic {
                albedo,
                ior,
                roughness,
            } => {
                if o.z <= 0.0 {
                    return None;
                }
                let a = alpha(*roughness);
                let ps = if split && a < SMOOTH {
                    0.0
                } else {
                    coat_probability(o.z, *ior)
                };
                if ps > 0.0 && rng.f64() < ps {
                    if a < SMOOTH {
                        return smooth(reflect(d, n), [schlick(o.z, 1.0 / ior) / ps; 4], true, 0.0);
                    }
                    let h = ggx::sample_vndf(o, a, rng.f64(), rng.f64());
                    let i = reflect(-o, h);
                    if i.z <= 0.0 {
                        return None;
                    }
                    let wi = frame.to_world(i);
                    let (f_cos, pdf) = self.eval(wo, wi, hit, l, split);
                    return if pdf > 0.0 {
                        smooth(wi, f_cos.map(|f| f / pdf), false, pdf)
                    } else {
                        None
                    };
                }
                let i = cosine_sample(rng);
                let wi = frame.to_world(i);
                if a < SMOOTH {
                    // Only the diffuse lobe is non-delta.
                    let through = (1.0 - schlick(o.z, 1.0 / ior)) * (1.0 - schlick(i.z, 1.0 / ior))
                        / (1.0 - ps);
                    return smooth(
                        wi,
                        each(l, |x| albedo.eval(x) * through),
                        false,
                        (1.0 - ps) * i.z * FRAC_1_PI,
                    );
                }
                let (f_cos, pdf) = self.eval(wo, wi, hit, l, split);
                if pdf > 0.0 {
                    smooth(wi, f_cos.map(|f| f / pdf), false, pdf)
                } else {
                    None
                }
            }
            Material::Emissive { .. } => None,
        }
    }
}

use std::f64::consts::FRAC_1_PI;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spectrum::Spectrum;

    const L: Spec = [550.0, 600.0, 450.0, 500.0];

    fn hit() -> Hit {
        Hit {
            t: 1.0,
            point: Vec3::ZERO,
            normal: Vec3::new(0.0, 1.0, 0.0),
            front_face: true,
            material: 0,
            light: None,
        }
    }

    /// Albedo estimated two ways must agree: by sampling, and by integrating
    /// `eval` over uniform directions. This checks sample, eval and pdf together.
    fn check(m: &Material, wo: Vec3) {
        let h = hit();
        let mut rng = Rng::new(1, 2);
        let n = 200_000;
        let mut sampled = 0.0;
        for _ in 0..n {
            if let Some(s) = m.scatter(-wo, &h, &L, false, &mut rng) {
                sampled += s.weight[0];
                if !s.delta {
                    let (f_cos, pdf) = m.eval(wo, s.dir, &h, &L, false);
                    assert!(
                        (pdf - s.pdf).abs() <= 1e-6 * pdf.max(1.0),
                        "pdf {pdf} vs {}",
                        s.pdf
                    );
                    assert!((f_cos[0] / pdf - s.weight[0]).abs() <= 1e-6 * s.weight[0].max(1.0));
                }
            }
        }
        sampled /= n as f64;
        assert!(
            sampled <= 1.0 + 1e-2,
            "{m:?} reflects more than it receives: {sampled}"
        );
        if m.has_smooth_part()
            && !matches!(m, Material::Plastic { roughness, .. } if alpha(*roughness) < SMOOTH)
        {
            let mut integrated = 0.0;
            for _ in 0..n {
                let z = rng.f64();
                let phi = std::f64::consts::TAU * rng.f64();
                let r = (1.0 - z * z).sqrt();
                let wi = Vec3::new(r * phi.cos(), z, r * phi.sin());
                integrated += m.eval(wo, wi, &h, &L, false).0[0] * std::f64::consts::TAU;
            }
            integrated /= n as f64;
            assert!(
                (integrated - sampled).abs() < 0.02,
                "{m:?}: sampled {sampled}, integrated {integrated}"
            );
        }
    }

    #[test]
    fn materials_are_consistent_and_conserve_energy() {
        let wo = Vec3::new(0.5, 0.8, 0.2).normalized();
        let grazing = Vec3::new(0.95, 0.12, 0.0).normalized();
        for m in [
            Material::Diffuse {
                albedo: Spectrum::Constant(0.8).into(),
            },
            Material::Metal {
                albedo: Spectrum::Constant(0.9),
                roughness: 0.3,
            },
            Material::Metal {
                albedo: Spectrum::Constant(0.9),
                roughness: 0.8,
            },
            Material::Metal {
                albedo: Spectrum::Constant(0.9),
                roughness: 0.0,
            },
            Material::Plastic {
                albedo: Spectrum::Constant(0.8),
                ior: 1.5,
                roughness: 0.4,
            },
            Material::Plastic {
                albedo: Spectrum::Constant(0.8),
                ior: 1.5,
                roughness: 0.0,
            },
        ] {
            check(&m, wo);
            check(&m, grazing);
        }
    }
}
