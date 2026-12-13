//! Light sampling for next-event estimation: emissive primitives that can be
//! sampled directly. Shapes that can't (planes, general distance fields,
//! non-uniformly scaled spheres) still light the scene when paths hit them.

use crate::geometry::{MaterialId, Primitive, Shape};
use crate::material::Material;
use crate::math::{Transform, Vec3, onb};
use crate::rng::Rng;
use crate::sdf::Sdf;
use crate::spectrum::{LAMBDA_MIN, LAMBDA_RANGE};
use std::f64::consts::{PI, TAU};

#[derive(Clone, Debug)]
pub enum LightShape {
    /// Sampled by the cone of directions it subtends.
    Sphere {
        center: Vec3,
        radius: f64,
    },
    /// Parallelograms `corner + s·u + t·v`, s, t in [0, 1]; picked by area.
    Faces(Vec<(Vec3, Vec3, Vec3)>),
    /// Ellipse `center + x·u + y·v`, x² + y² ≤ 1.
    Disc {
        center: Vec3,
        u: Vec3,
        v: Vec3,
    },
    Triangle {
        a: Vec3,
        b: Vec3,
        c: Vec3,
    },
    /// The side of a capsule (end caps are hit, not sampled).
    Tube {
        a: Vec3,
        b: Vec3,
        radius: f64,
    },
}

#[derive(Clone, Debug)]
pub struct Light {
    pub shape: LightShape,
    pub material: MaterialId,
    pub area: f64,
}

pub struct LightSample {
    pub point: Vec3,
    /// Solid-angle density at the shading point (light choice excluded).
    pub pdf: f64,
}

/// Uniform scale of a similarity transform, or `None` if it skews or stretches.
fn uniform_scale(t: &Transform) -> Option<f64> {
    let (a, b, c) = (t.linear.col(0), t.linear.col(1), t.linear.col(2));
    let s = a.length();
    let close = |x: f64, y: f64| (x - y).abs() <= 1e-6 * s.max(1.0);
    (close(b.length(), s)
        && close(c.length(), s)
        && a.dot(b).abs() < 1e-6
        && a.dot(c).abs() < 1e-6
        && b.dot(c).abs() < 1e-6)
        .then_some(s)
}

fn face_area(u: Vec3, v: Vec3) -> f64 {
    u.cross(v).length()
}

impl Light {
    /// The light for an emissive primitive, if its shape can be sampled.
    pub fn from_primitive(p: &Primitive) -> Option<Light> {
        let id = Transform::IDENTITY;
        let t = p.transform.as_ref().unwrap_or(&id);
        let pt = |v: Vec3| t.point_to_world(v);
        let shape = match &p.shape {
            Shape::Sphere { center, radius } => LightShape::Sphere {
                center: pt(*center),
                radius: radius * uniform_scale(t)?,
            },
            Shape::Cuboid { min, max } => {
                let c = |x: f64, y: f64, z: f64| pt(Vec3::new(x, y, z));
                let (lo, hi) = (*min, *max);
                let o = c(lo.x, lo.y, lo.z);
                let (ex, ey, ez) = (
                    c(hi.x, lo.y, lo.z) - o,
                    c(lo.x, hi.y, lo.z) - o,
                    c(lo.x, lo.y, hi.z) - o,
                );
                let far = c(hi.x, hi.y, hi.z);
                LightShape::Faces(vec![
                    (o, ex, ey),
                    (o, ey, ez),
                    (o, ez, ex),
                    (far, -ex, -ey),
                    (far, -ey, -ez),
                    (far, -ez, -ex),
                ])
            }
            Shape::Disc { radius } => LightShape::Disc {
                center: pt(Vec3::ZERO),
                u: t.linear * Vec3::new(*radius, 0.0, 0.0),
                v: t.linear * Vec3::new(0.0, 0.0, *radius),
            },
            Shape::Triangle { a, b, c } => LightShape::Triangle {
                a: pt(*a),
                b: pt(*b),
                c: pt(*c),
            },
            Shape::Sdf { sdf, .. } => match sdf.as_ref() {
                Sdf::Segment { a, b, radius } if (*b - *a).length() > 1e-9 => LightShape::Tube {
                    a: pt(*a),
                    b: pt(*b),
                    radius: radius * uniform_scale(t)?,
                },
                Sdf::Sphere { radius } => LightShape::Sphere {
                    center: pt(Vec3::ZERO),
                    radius: radius * uniform_scale(t)?,
                },
                _ => return None,
            },
            Shape::Plane { .. } => return None,
        };
        let area = match &shape {
            LightShape::Sphere { radius, .. } => 4.0 * PI * radius * radius,
            LightShape::Faces(f) => f.iter().map(|&(_, u, v)| face_area(u, v)).sum(),
            LightShape::Disc { u, v, .. } => PI * face_area(*u, *v),
            LightShape::Triangle { a, b, c } => 0.5 * face_area(*b - *a, *c - *a),
            LightShape::Tube { a, b, radius } => TAU * radius * (*b - *a).length(),
        };
        (area > 0.0).then_some(Light {
            shape,
            material: p.material,
            area,
        })
    }

    /// Emitted power proxy, for choosing among lights.
    pub fn power(&self, materials: &[Material]) -> f64 {
        let steps = 35;
        let mean = (0..steps)
            .map(|i| {
                materials[self.material]
                    .emitted(LAMBDA_MIN + LAMBDA_RANGE * (i as f64 + 0.5) / steps as f64)
            })
            .sum::<f64>()
            / steps as f64;
        mean * self.area
    }

    /// Area density → solid-angle density at `from`.
    fn to_solid_angle(&self, from: Vec3, point: Vec3, normal: Vec3) -> f64 {
        let d = point - from;
        let dist2 = d.length_squared();
        let cos = normal.dot(d).abs() / dist2.sqrt();
        if cos < 1e-9 {
            0.0
        } else {
            dist2 / (cos * self.area)
        }
    }

    pub fn sample(&self, from: Vec3, rng: &mut Rng) -> Option<LightSample> {
        let (point, normal) = match &self.shape {
            LightShape::Sphere { center, radius } => {
                let to = *center - from;
                let d2 = to.length_squared();
                let r2 = radius * radius;
                if d2 <= r2 * 1.000001 {
                    let n = uniform_sphere(rng);
                    let p = *center + n * *radius;
                    return Some(LightSample {
                        point: p,
                        pdf: self.to_solid_angle(from, p, n),
                    });
                }
                let cos_max = (1.0 - r2 / d2).max(0.0).sqrt();
                let cos = 1.0 - rng.f64() * (1.0 - cos_max);
                let sin = (1.0 - cos * cos).max(0.0).sqrt();
                let phi = TAU * rng.f64();
                let w = to / d2.sqrt();
                let (t, b) = onb(w);
                let dir = t * (sin * phi.cos()) + b * (sin * phi.sin()) + w * cos;
                // Nearest intersection with the sphere along `dir`.
                let proj = to.dot(dir);
                let disc = (r2 - (d2 - proj * proj)).max(0.0);
                let p = from + dir * (proj - disc.sqrt());
                return Some(LightSample {
                    point: p,
                    pdf: 1.0 / (TAU * (1.0 - cos_max)),
                });
            }
            LightShape::Faces(faces) => {
                let mut pick = rng.f64() * self.area;
                let mut chosen = faces[faces.len() - 1];
                for &f in faces {
                    let a = face_area(f.1, f.2);
                    if pick < a {
                        chosen = f;
                        break;
                    }
                    pick -= a;
                }
                let (o, u, v) = chosen;
                (o + u * rng.f64() + v * rng.f64(), u.cross(v).normalized())
            }
            LightShape::Disc { center, u, v } => {
                let (x, y) = rng.in_unit_disk();
                (*center + *u * x + *v * y, u.cross(*v).normalized())
            }
            LightShape::Triangle { a, b, c } => {
                let (s, t) = (rng.f64(), rng.f64());
                let (s, t) = if s + t > 1.0 {
                    (1.0 - s, 1.0 - t)
                } else {
                    (s, t)
                };
                (
                    *a + (*b - *a) * s + (*c - *a) * t,
                    (*b - *a).cross(*c - *a).normalized(),
                )
            }
            LightShape::Tube { a, b, radius } => {
                let axis = (*b - *a).normalized();
                let (e1, e2) = onb(axis);
                let phi = TAU * rng.f64();
                let n = e1 * phi.cos() + e2 * phi.sin();
                (*a + (*b - *a) * rng.f64() + n * *radius, n)
            }
        };
        let pdf = self.to_solid_angle(from, point, normal);
        (pdf > 0.0).then_some(LightSample { point, pdf })
    }

    /// Solid-angle density with which [`Light::sample`] picks `point` (with
    /// surface `normal`) as seen from `from`; zero for parts never sampled.
    pub fn pdf(&self, from: Vec3, point: Vec3, normal: Vec3) -> f64 {
        match &self.shape {
            LightShape::Sphere { center, radius } => {
                let d2 = (*center - from).length_squared();
                let r2 = radius * radius;
                if d2 <= r2 * 1.000001 {
                    self.to_solid_angle(from, point, normal)
                } else {
                    let cos_max = (1.0 - r2 / d2).max(0.0).sqrt();
                    1.0 / (TAU * (1.0 - cos_max))
                }
            }
            LightShape::Tube { a, b, radius } => {
                let ab = *b - *a;
                let s = (point - *a).dot(ab) / ab.length_squared();
                let radial = (point - (*a + ab * s)).length();
                if s > 0.0 && s < 1.0 && (radial - radius).abs() < radius * 1e-2 + 1e-6 {
                    self.to_solid_angle(from, point, normal)
                } else {
                    0.0
                }
            }
            _ => self.to_solid_angle(from, point, normal),
        }
    }
}

fn uniform_sphere(rng: &mut Rng) -> Vec3 {
    let z = 1.0 - 2.0 * rng.f64();
    let r = (1.0 - z * z).max(0.0).sqrt();
    let phi = TAU * rng.f64();
    Vec3::new(r * phi.cos(), r * phi.sin(), z)
}

/// The scene's sampleable lights and a table for picking one by power.
#[derive(Clone, Debug, Default)]
pub struct LightSet {
    pub lights: Vec<Light>,
    cdf: Vec<f64>,
    /// Probability that a light sample goes to the sky instead.
    pub sky: f64,
}

impl LightSet {
    pub fn new(lights: Vec<Light>, materials: &[Material], sky: bool) -> Self {
        let mut total = 0.0;
        let mut cdf = Vec::with_capacity(lights.len());
        for l in &lights {
            total += l.power(materials).max(1e-12);
            cdf.push(total);
        }
        for c in &mut cdf {
            *c /= total;
        }
        let sky = match (sky, lights.is_empty()) {
            (false, _) => 0.0,
            (true, true) => 1.0,
            (true, false) => 0.5,
        };
        Self { lights, cdf, sky }
    }

    /// Nothing to sample: no lights and no sky.
    pub fn is_empty(&self) -> bool {
        self.lights.is_empty() && self.sky == 0.0
    }

    /// Picks the sky (`None`) or a light: (index, probability). Returns
    /// `Some(None, p)` for the sky.
    pub fn choose(&self, rng: &mut Rng) -> Option<(Option<usize>, f64)> {
        if self.is_empty() {
            return None;
        }
        let u = rng.f64();
        if u < self.sky {
            return Some((None, self.sky));
        }
        let u = (u - self.sky) / (1.0 - self.sky);
        let i = self
            .cdf
            .partition_point(|&c| c <= u)
            .min(self.lights.len() - 1);
        Some((Some(i), self.probability(i)))
    }

    /// Probability of choosing light `i` (sky share included).
    pub fn probability(&self, i: usize) -> f64 {
        (1.0 - self.sky) * (self.cdf[i] - if i == 0 { 0.0 } else { self.cdf[i - 1] })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Monte Carlo check: ∫ pdf over the sampled directions' solid angle ≈ 1,
    /// estimated by sampling and comparing `sample().pdf` with `pdf()`.
    fn consistent(light: &Light, from: Vec3) {
        let mut rng = Rng::new(3, 9);
        for _ in 0..200 {
            let s = light.sample(from, &mut rng).unwrap();
            let n = match &light.shape {
                LightShape::Sphere { center, .. } => (s.point - *center).normalized(),
                LightShape::Tube { a, b, .. } => {
                    let ab = *b - *a;
                    let t = (s.point - *a).dot(ab) / ab.length_squared();
                    (s.point - (*a + ab * t)).normalized()
                }
                LightShape::Faces(_) | LightShape::Disc { .. } | LightShape::Triangle { .. } => {
                    continue;
                }
            };
            let p = light.pdf(from, s.point, n);
            assert!((p - s.pdf).abs() <= 1e-6 * p.max(1.0), "{p} vs {}", s.pdf);
        }
    }

    fn solid_angle_integral(light: &Light, from: Vec3, n: usize) -> f64 {
        // Uniform directions; average of pdf over directions that hit × 4π.
        let mut rng = Rng::new(5, 1);
        let mut sum = 0.0;
        for _ in 0..n {
            let d = uniform_sphere(&mut rng);
            if let Some((p, nrm)) = hit(light, from, d) {
                sum += light.pdf(from, p, nrm);
            }
        }
        sum * 4.0 * PI / n as f64
    }

    fn hit(light: &Light, o: Vec3, d: Vec3) -> Option<(Vec3, Vec3)> {
        match &light.shape {
            LightShape::Sphere { center, radius } => {
                let oc = o - *center;
                let b = oc.dot(d);
                let disc = b * b - (oc.length_squared() - radius * radius);
                if disc < 0.0 {
                    return None;
                }
                let t = -b - disc.sqrt();
                (t > 0.0).then(|| (o + d * t, (o + d * t - *center).normalized()))
            }
            LightShape::Disc { center, u, v } => {
                let n = u.cross(*v).normalized();
                let t = (*center - o).dot(n) / d.dot(n);
                let p = o + d * t;
                let q = p - *center;
                let (x, y) = (
                    q.dot(*u) / u.length_squared(),
                    q.dot(*v) / v.length_squared(),
                );
                (t > 0.0 && x * x + y * y <= 1.0).then_some((p, n))
            }
            _ => None,
        }
    }

    #[test]
    fn sphere_and_disc_densities_integrate_to_one() {
        let sphere = Light {
            shape: LightShape::Sphere {
                center: Vec3::new(0.0, 0.0, -3.0),
                radius: 1.0,
            },
            material: 0,
            area: 4.0 * PI,
        };
        consistent(&sphere, Vec3::ZERO);
        let i = solid_angle_integral(&sphere, Vec3::ZERO, 400_000);
        assert!((i - 1.0).abs() < 0.02, "{i}");

        let disc = Light {
            shape: LightShape::Disc {
                center: Vec3::new(0.0, 2.0, 0.0),
                u: Vec3::new(1.0, 0.0, 0.0),
                v: Vec3::new(0.0, 0.0, 0.5),
            },
            material: 0,
            area: PI * 0.5,
        };
        let i = solid_angle_integral(&disc, Vec3::ZERO, 400_000);
        assert!((i - 1.0).abs() < 0.03, "{i}");
    }

    #[test]
    fn tube_sample_and_pdf_agree() {
        let tube = Light {
            shape: LightShape::Tube {
                a: Vec3::new(-1.0, 1.0, 0.0),
                b: Vec3::new(1.0, 1.0, 0.0),
                radius: 0.05,
            },
            material: 0,
            area: TAU * 0.05 * 2.0,
        };
        consistent(&tube, Vec3::ZERO);
        // A cap point isn't sampled.
        assert_eq!(
            tube.pdf(Vec3::ZERO, Vec3::new(1.05, 1.0, 0.0), Vec3::X),
            0.0
        );
    }

    #[test]
    fn similarity_transforms_only() {
        let rot = Transform::new(
            crate::math::Mat3::yaw_pitch_roll(30.0, 10.0, 0.0)
                * crate::math::Mat3::scale(Vec3::splat(2.0)),
            Vec3::ZERO,
        )
        .unwrap();
        assert!((uniform_scale(&rot).unwrap() - 2.0).abs() < 1e-9);
        let squash = Transform::new(
            crate::math::Mat3::scale(Vec3::new(1.0, 2.0, 1.0)),
            Vec3::ZERO,
        )
        .unwrap();
        assert!(uniform_scale(&squash).is_none());
    }
}
