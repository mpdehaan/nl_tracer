//! Signed distance fields, rendered by sphere tracing.
//!
//! Distances follow Inigo Quilez's formulas
//! (<https://iquilezles.org/articles/distfunctions/>). Some operators
//! (intersection, difference, smooth union, non-uniform scale, convex planes
//! outside the corners) give a lower bound instead of an exact distance, so
//! the tracer always under-steps and finishes with a sign-change bisection.
//! All shapes are centered at the origin with y up.

use crate::geometry::Aabb;
use crate::math::{Ray, Transform, Vec3};

#[derive(Clone, Debug)]
pub enum Sdf {
    Sphere {
        radius: f64,
    },
    Box {
        half: Vec3,
    },
    RoundBox {
        half: Vec3,
        radius: f64,
    },
    /// Vertical, capped.
    Cylinder {
        radius: f64,
        half_height: f64,
    },
    /// Vertical, capped; radii at the bottom and top.
    Cone {
        bottom: f64,
        top: f64,
        half_height: f64,
    },
    /// In the xz plane: `major` to the tube's center, `minor` the tube radius.
    Torus {
        major: f64,
        minor: f64,
    },
    /// Rod between two points with rounded ends (edges, tubes, limbs).
    Segment {
        a: Vec3,
        b: Vec3,
        radius: f64,
    },
    /// Convex solid: inside every plane `n · p <= d` (unit `n`). `bounds`
    /// must enclose it (the builder knows the vertices).
    Planes {
        planes: Vec<(Vec3, f64)>,
        bounds: Aabb,
    },
    /// A shell `thickness` thick just inside the surface: hollow objects.
    Shell {
        inner: Box<Sdf>,
        thickness: f64,
    },
    Transformed {
        transform: Transform,
        inner: Box<Sdf>,
    },
    Union(Vec<Sdf>),
    Intersection(Vec<Sdf>),
    /// The first shape minus all the others.
    Difference(Vec<Sdf>),
    /// Union with fillets of size `blend`.
    SmoothUnion {
        parts: Vec<Sdf>,
        blend: f64,
    },
}

fn len2(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}

fn smin(a: f64, b: f64, k: f64) -> f64 {
    if k <= 0.0 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

impl Sdf {
    pub fn transformed(transform: Transform, inner: Sdf) -> Sdf {
        Sdf::Transformed {
            transform,
            inner: Box::new(inner),
        }
    }

    pub fn distance(&self, p: Vec3) -> f64 {
        match self {
            Sdf::Sphere { radius } => p.length() - radius,
            Sdf::Box { half } => {
                let q = Vec3::new(p.x.abs(), p.y.abs(), p.z.abs()) - *half;
                q.max(Vec3::ZERO).length() + q.x.max(q.y).max(q.z).min(0.0)
            }
            Sdf::RoundBox { half, radius } => {
                Sdf::Box {
                    half: *half - Vec3::splat(*radius),
                }
                .distance(p)
                    - radius
            }
            Sdf::Cylinder {
                radius,
                half_height,
            } => {
                let dx = len2(p.x, p.z) - radius;
                let dy = p.y.abs() - half_height;
                dx.max(dy).min(0.0) + len2(dx.max(0.0), dy.max(0.0))
            }
            Sdf::Cone {
                bottom,
                top,
                half_height: h,
            } => {
                let (qx, qy) = (len2(p.x, p.z), p.y);
                let (k1x, k1y) = (*top, *h);
                let (k2x, k2y) = (top - bottom, 2.0 * h);
                let cax = qx - qx.min(if qy < 0.0 { *bottom } else { *top });
                let cay = qy.abs() - h;
                let t = (((k1x - qx) * k2x + (k1y - qy) * k2y) / (k2x * k2x + k2y * k2y))
                    .clamp(0.0, 1.0);
                let (cbx, cby) = (qx - k1x + k2x * t, qy - k1y + k2y * t);
                let s = if cbx < 0.0 && cay < 0.0 { -1.0 } else { 1.0 };
                s * (cax * cax + cay * cay).min(cbx * cbx + cby * cby).sqrt()
            }
            Sdf::Torus { major, minor } => len2(len2(p.x, p.z) - major, p.y) - minor,
            Sdf::Segment { a, b, radius } => {
                let (pa, ba) = (p - *a, *b - *a);
                let h = (pa.dot(ba) / ba.length_squared().max(1e-18)).clamp(0.0, 1.0);
                (pa - ba * h).length() - radius
            }
            Sdf::Planes { planes, .. } => planes
                .iter()
                .map(|&(n, d)| n.dot(p) - d)
                .fold(f64::NEG_INFINITY, f64::max),
            Sdf::Shell { inner, thickness } => {
                let d = inner.distance(p);
                d.max(-(d + thickness))
            }
            Sdf::Transformed { transform, inner } => {
                inner.distance(transform.point_to_local(p)) * transform.min_scale()
            }
            Sdf::Union(parts) => parts
                .iter()
                .map(|s| s.distance(p))
                .fold(f64::INFINITY, f64::min),
            Sdf::Intersection(parts) => parts
                .iter()
                .map(|s| s.distance(p))
                .fold(f64::NEG_INFINITY, f64::max),
            Sdf::Difference(parts) => {
                let mut it = parts.iter();
                let first = it.next().map_or(f64::INFINITY, |s| s.distance(p));
                it.fold(first, |d, s| d.max(-s.distance(p)))
            }
            Sdf::SmoothUnion { parts, blend } => parts
                .iter()
                .map(|s| s.distance(p))
                .fold(f64::INFINITY, |a, b| smin(a, b, *blend)),
        }
    }

    pub fn bounds(&self) -> Aabb {
        let sym = |h: Vec3| Aabb { min: -h, max: h };
        match self {
            Sdf::Sphere { radius } => sym(Vec3::splat(*radius)),
            Sdf::Box { half } | Sdf::RoundBox { half, .. } => sym(*half),
            Sdf::Cylinder {
                radius,
                half_height,
            } => sym(Vec3::new(*radius, *half_height, *radius)),
            Sdf::Cone {
                bottom,
                top,
                half_height,
            } => {
                let r = bottom.max(*top);
                sym(Vec3::new(r, *half_height, r))
            }
            Sdf::Torus { major, minor } => sym(Vec3::new(major + minor, *minor, major + minor)),
            Sdf::Segment { a, b, radius } => {
                let r = Vec3::splat(*radius);
                Aabb {
                    min: a.min(*b) - r,
                    max: a.max(*b) + r,
                }
            }
            Sdf::Planes { bounds, .. } => *bounds,
            Sdf::Shell { inner, .. } => inner.bounds(),
            Sdf::Transformed { transform, inner } => {
                let b = inner.bounds();
                (0..8).fold(Aabb::empty(), |acc, i| {
                    let corner = Vec3::new(
                        if i & 1 == 0 { b.min.x } else { b.max.x },
                        if i & 2 == 0 { b.min.y } else { b.max.y },
                        if i & 4 == 0 { b.min.z } else { b.max.z },
                    );
                    acc.grow(transform.point_to_world(corner))
                })
            }
            Sdf::Union(parts) => parts
                .iter()
                .fold(Aabb::empty(), |a, s| a.union(&s.bounds())),
            Sdf::SmoothUnion { parts, blend } => {
                let b = parts
                    .iter()
                    .fold(Aabb::empty(), |a, s| a.union(&s.bounds()));
                Aabb {
                    min: b.min - Vec3::splat(*blend),
                    max: b.max + Vec3::splat(*blend),
                }
            }
            Sdf::Intersection(parts) => parts
                .iter()
                .map(Sdf::bounds)
                .reduce(|a, b| Aabb {
                    min: a.min.max(b.min),
                    max: a.max.min(b.max),
                })
                .unwrap_or_else(Aabb::empty),
            Sdf::Difference(parts) => parts.first().map_or_else(Aabb::empty, Sdf::bounds),
        }
    }

    /// Outward unit normal from the gradient (tetrahedral differences).
    pub fn normal(&self, p: Vec3) -> Vec3 {
        const H: f64 = 1e-6;
        let ks = [
            Vec3::new(1.0, -1.0, -1.0),
            Vec3::new(-1.0, -1.0, 1.0),
            Vec3::new(-1.0, 1.0, -1.0),
            Vec3::new(1.0, 1.0, 1.0),
        ];
        let n = ks
            .iter()
            .fold(Vec3::ZERO, |acc, &k| acc + k * self.distance(p + k * H));
        if n.length_squared() > 0.0 {
            n.normalized()
        } else {
            Vec3::Y
        }
    }

    /// Sphere-traces `ray` (direction need not be unit length) within (tmin, tmax).
    pub fn intersect(&self, bounds: &Aabb, ray: &Ray, tmin: f64, tmax: f64) -> Option<(f64, Vec3)> {
        const EPS: f64 = 2e-6;
        const STEP: f64 = 0.9;
        const MAX_STEPS: usize = 600;
        let len = ray.dir.length();
        let d = ray.dir / len;
        let inv = Vec3::new(1.0 / d.x, 1.0 / d.y, 1.0 / d.z);
        // Clip to the padded bounds, in unit-length distance along the ray.
        let (mut s0, mut s1) = (tmin * len, tmax * len);
        for a in 0..3 {
            let t0 = (bounds.min[a] - 1e-4 - ray.origin[a]) * inv[a];
            let t1 = (bounds.max[a] + 1e-4 - ray.origin[a]) * inv[a];
            let (t0, t1) = if t0 > t1 { (t1, t0) } else { (t0, t1) };
            s0 = s0.max(t0);
            s1 = s1.min(t1);
            if s1 < s0 {
                return None;
            }
        }
        let at = |s: f64| ray.origin + d * s;
        let mut s = s0;
        let mut dist = self.distance(at(s));
        let sign = dist.signum();
        let mut prev = s;
        for _ in 0..MAX_STEPS {
            if dist.abs() < EPS && s > tmin * len {
                return Some((s / len, self.normal(at(s))));
            }
            if dist * sign < 0.0 {
                // Stepped through the surface: bisect back to it.
                let (mut lo, mut hi) = (prev, s);
                for _ in 0..40 {
                    let mid = 0.5 * (lo + hi);
                    if self.distance(at(mid)) * sign > 0.0 {
                        lo = mid
                    } else {
                        hi = mid
                    }
                }
                return (hi > tmin * len).then(|| (hi / len, self.normal(at(hi))));
            }
            prev = s;
            s += dist.abs().max(EPS * 0.5) * STEP;
            if s > s1 {
                return None;
            }
            dist = self.distance(at(s));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Mat3;

    fn hit(sdf: &Sdf, o: Vec3, d: Vec3) -> Option<(f64, Vec3)> {
        sdf.intersect(&sdf.bounds(), &Ray::new(o, d), 1e-4, f64::INFINITY)
    }

    #[test]
    fn distances() {
        assert!(
            (Sdf::Sphere { radius: 1.0 }.distance(Vec3::new(0.0, 3.0, 0.0)) - 2.0).abs() < 1e-12
        );
        let b = Sdf::Box {
            half: Vec3::splat(1.0),
        };
        assert!((b.distance(Vec3::new(2.0, 0.0, 0.0)) - 1.0).abs() < 1e-12);
        assert!((b.distance(Vec3::ZERO) + 1.0).abs() < 1e-12);
        let c = Sdf::Cylinder {
            radius: 1.0,
            half_height: 2.0,
        };
        assert!((c.distance(Vec3::new(0.0, 3.0, 0.0)) - 1.0).abs() < 1e-12);
        let t = Sdf::Torus {
            major: 2.0,
            minor: 0.5,
        };
        assert!((t.distance(Vec3::new(2.0, 0.0, 0.0)) + 0.5).abs() < 1e-12);
        let cone = Sdf::Cone {
            bottom: 1.0,
            top: 0.0,
            half_height: 1.0,
        };
        assert!(cone.distance(Vec3::new(0.0, 0.0, 0.0)) < 0.0);
        assert!(cone.distance(Vec3::new(0.0, 1.5, 0.0)) > 0.0);
    }

    #[test]
    fn traced_sphere_matches_analytic() {
        let s = Sdf::Sphere { radius: 1.0 };
        let (t, n) = hit(&s, Vec3::new(0.3, 0.2, 5.0), Vec3::new(0.0, 0.0, -1.0)).unwrap();
        let expect = 5.0 - (1.0f64 - 0.13).sqrt();
        assert!((t - expect).abs() < 1e-5, "{t} vs {expect}");
        assert!(n.z > 0.9);
        // From inside, it finds the exit.
        let (t, n) = hit(&s, Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)).unwrap();
        assert!((t - 1.0).abs() < 1e-5 && n.x > 0.99);
        assert!(hit(&s, Vec3::new(3.0, 3.0, 5.0), Vec3::new(0.0, 0.0, -1.0)).is_none());
    }

    #[test]
    fn hollow_and_difference() {
        let shell = Sdf::Shell {
            inner: Box::new(Sdf::Sphere { radius: 1.0 }),
            thickness: 0.1,
        };
        assert!(
            shell.distance(Vec3::ZERO) > 0.0,
            "inside a hollow ball is empty"
        );
        assert!(shell.distance(Vec3::new(0.95, 0.0, 0.0)) < 0.0);
        let bowl = Sdf::Difference(vec![
            Sdf::Sphere { radius: 1.0 },
            Sdf::Sphere { radius: 0.9 },
        ]);
        assert!(bowl.distance(Vec3::ZERO) > 0.0);
    }

    #[test]
    fn transformed_and_scaled() {
        let tr = Transform::new(
            Mat3::scale(Vec3::new(2.0, 1.0, 1.0)),
            Vec3::new(0.0, 0.0, -1.0),
        )
        .unwrap();
        let ellipsoid = Sdf::transformed(tr, Sdf::Sphere { radius: 1.0 });
        let (t, _) = hit(
            &ellipsoid,
            Vec3::new(10.0, 0.0, -1.0),
            Vec3::new(-1.0, 0.0, 0.0),
        )
        .unwrap();
        assert!((t - 8.0).abs() < 1e-4, "{t}");
    }
}
