//! Materials: how a surface scatters or emits light at one wavelength.
//!
//! M0 keeps the models simple (Lambert, fuzzy metal, smooth dielectric with
//! Schlick Fresnel, a coated "plastic"). GGX microfacets and layered materials
//! (wetness, clear coat, dirt) replace them in M4.

use crate::geometry::Hit;
use crate::math::{Vec3, reflect, refract};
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
}

impl Texture {
    pub fn eval(&self, p: Vec3, l: f64) -> f64 {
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
    Dielectric {
        ior: Ior,
        tint: Spectrum,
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

pub struct Scatter {
    pub dir: Vec3,
    pub weight: f64,
}

fn schlick(cos: f64, eta: f64) -> f64 {
    let r0 = ((1.0 - eta) / (1.0 + eta)).powi(2);
    r0 + (1.0 - r0) * (1.0 - cos).powi(5)
}

fn fuzzy_reflect(d: Vec3, n: Vec3, roughness: f64, rng: &mut Rng) -> Option<Vec3> {
    let dir = (reflect(d, n) + rng.in_unit_sphere() * roughness).normalized();
    (dir.dot(n) > 0.0).then_some(dir)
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

    pub fn scatter(&self, ray_dir: Vec3, hit: &Hit, l: f64, rng: &mut Rng) -> Option<Scatter> {
        let d = ray_dir.normalized();
        let n = hit.normal;
        match self {
            Material::Diffuse { albedo } => Some(Scatter {
                dir: rng.cosine_hemisphere(n),
                weight: albedo.eval(hit.point, l),
            }),
            Material::Metal { albedo, roughness } => {
                fuzzy_reflect(d, n, *roughness, rng).map(|dir| Scatter {
                    dir,
                    weight: albedo.eval(l),
                })
            }
            Material::Dielectric { ior, tint } => {
                let n_l = ior.at(l);
                let eta = if hit.front_face { 1.0 / n_l } else { n_l };
                let cos = (-d).dot(n).min(1.0);
                let sin = (1.0 - cos * cos).max(0.0).sqrt();
                let dir = if eta * sin > 1.0 || schlick(cos, eta) > rng.f64() {
                    reflect(d, n)
                } else {
                    refract(d, n, eta)
                };
                Some(Scatter {
                    dir,
                    weight: tint.eval(l),
                })
            }
            Material::Plastic {
                albedo,
                ior,
                roughness,
            } => {
                let cos = (-d).dot(n).clamp(0.0, 1.0);
                if rng.f64() < schlick(cos, 1.0 / ior) {
                    fuzzy_reflect(d, n, *roughness, rng).map(|dir| Scatter { dir, weight: 1.0 })
                } else {
                    Some(Scatter {
                        dir: rng.cosine_hemisphere(n),
                        weight: albedo.eval(l),
                    })
                }
            }
            Material::Emissive { .. } => None,
        }
    }
}
