//! Shapes, bounding boxes and ray intersection.

use crate::math::{Ray, Transform, Vec3};
use crate::sdf::Sdf;

pub type MaterialId = usize;

#[derive(Clone, Copy, Debug)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub fn empty() -> Self {
        Self {
            min: Vec3::splat(f64::INFINITY),
            max: Vec3::splat(f64::NEG_INFINITY),
        }
    }

    pub fn union(&self, o: &Aabb) -> Aabb {
        Aabb {
            min: self.min.min(o.min),
            max: self.max.max(o.max),
        }
    }

    pub fn grow(&self, p: Vec3) -> Aabb {
        Aabb {
            min: self.min.min(p),
            max: self.max.max(p),
        }
    }

    pub fn centroid(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }

    pub fn longest_axis(&self) -> (usize, f64) {
        let d = self.max - self.min;
        if d.x >= d.y && d.x >= d.z {
            (0, d.x)
        } else if d.y >= d.z {
            (1, d.y)
        } else {
            (2, d.z)
        }
    }

    pub fn hit(&self, origin: Vec3, inv_dir: Vec3, mut tmin: f64, mut tmax: f64) -> bool {
        for a in 0..3 {
            let t0 = (self.min[a] - origin[a]) * inv_dir[a];
            let t1 = (self.max[a] - origin[a]) * inv_dir[a];
            let (t0, t1) = if t0 > t1 { (t1, t0) } else { (t0, t1) };
            tmin = t0.max(tmin);
            tmax = t1.min(tmax);
            if tmax < tmin {
                return false;
            }
        }
        true
    }
}

#[derive(Clone, Debug)]
pub enum Shape {
    Sphere {
        center: Vec3,
        radius: f64,
    },
    /// Axis-aligned box; rotate it with a primitive transform.
    Cuboid {
        min: Vec3,
        max: Vec3,
    },
    /// Counter-clockwise winding (seen from outside) gives the outward normal.
    Triangle {
        a: Vec3,
        b: Vec3,
        c: Vec3,
    },
    /// Infinite plane; kept outside the BVH.
    Plane {
        point: Vec3,
        normal: Vec3,
    },
    /// Flat disc at the origin facing +y.
    Disc {
        radius: f64,
    },
    /// Signed distance field; build with [`Shape::sdf`] so bounds are cached.
    Sdf {
        sdf: Box<Sdf>,
        bounds: Aabb,
    },
}

impl Shape {
    pub fn sdf(sdf: Sdf) -> Shape {
        let bounds = sdf.bounds();
        Shape::Sdf {
            sdf: Box::new(sdf),
            bounds,
        }
    }

    pub fn bounds(&self) -> Option<Aabb> {
        match *self {
            Shape::Sphere { center, radius } => Some(Aabb {
                min: center - Vec3::splat(radius),
                max: center + Vec3::splat(radius),
            }),
            Shape::Cuboid { min, max } => Some(Aabb { min, max }),
            Shape::Triangle { a, b, c } => {
                let pad = Vec3::splat(1e-6);
                Some(Aabb {
                    min: a.min(b).min(c) - pad,
                    max: a.max(b).max(c) + pad,
                })
            }
            Shape::Plane { .. } => None,
            Shape::Disc { radius } => Some(Aabb {
                min: Vec3::new(-radius, -1e-6, -radius),
                max: Vec3::new(radius, 1e-6, radius),
            }),
            Shape::Sdf { bounds, .. } => Some(bounds),
        }
    }

    /// Nearest hit in (tmin, tmax): distance and outward unit normal.
    pub fn intersect(&self, ray: &Ray, tmin: f64, tmax: f64) -> Option<(f64, Vec3)> {
        match *self {
            Shape::Sphere { center, radius } => {
                let oc = ray.origin - center;
                let a = ray.dir.length_squared();
                let h = oc.dot(ray.dir);
                let c = oc.length_squared() - radius * radius;
                let disc = h * h - a * c;
                if disc < 0.0 {
                    return None;
                }
                let sd = disc.sqrt();
                let mut t = (-h - sd) / a;
                if t <= tmin || t >= tmax {
                    t = (-h + sd) / a;
                    if t <= tmin || t >= tmax {
                        return None;
                    }
                }
                Some((t, (ray.at(t) - center) / radius))
            }
            Shape::Cuboid { min, max } => {
                let (mut t_near, mut t_far) = (f64::NEG_INFINITY, f64::INFINITY);
                let (mut near_axis, mut far_axis) = (0, 0);
                for a in 0..3 {
                    let inv = 1.0 / ray.dir[a];
                    let mut t0 = (min[a] - ray.origin[a]) * inv;
                    let mut t1 = (max[a] - ray.origin[a]) * inv;
                    if t0 > t1 {
                        std::mem::swap(&mut t0, &mut t1);
                    }
                    if t0 > t_near {
                        t_near = t0;
                        near_axis = a;
                    }
                    if t1 < t_far {
                        t_far = t1;
                        far_axis = a;
                    }
                }
                if t_near > t_far {
                    return None;
                }
                let axis_normal = |axis: usize, s: f64| match axis {
                    0 => Vec3::new(s, 0.0, 0.0),
                    1 => Vec3::new(0.0, s, 0.0),
                    _ => Vec3::new(0.0, 0.0, s),
                };
                if t_near > tmin && t_near < tmax {
                    // Entering: outward normal opposes the ray.
                    Some((t_near, axis_normal(near_axis, -ray.dir[near_axis].signum())))
                } else if t_far > tmin && t_far < tmax {
                    // Leaving: outward normal follows the ray.
                    Some((t_far, axis_normal(far_axis, ray.dir[far_axis].signum())))
                } else {
                    None
                }
            }
            Shape::Triangle { a, b, c } => {
                let e1 = b - a;
                let e2 = c - a;
                let p = ray.dir.cross(e2);
                let det = e1.dot(p);
                if det.abs() < 1e-12 {
                    return None;
                }
                let inv = 1.0 / det;
                let s = ray.origin - a;
                let u = s.dot(p) * inv;
                if !(0.0..=1.0).contains(&u) {
                    return None;
                }
                let q = s.cross(e1);
                let v = ray.dir.dot(q) * inv;
                if v < 0.0 || u + v > 1.0 {
                    return None;
                }
                let t = e2.dot(q) * inv;
                (t > tmin && t < tmax).then(|| (t, e1.cross(e2).normalized()))
            }
            Shape::Plane { point, normal } => {
                let denom = normal.dot(ray.dir);
                if denom.abs() < 1e-12 {
                    return None;
                }
                let t = (point - ray.origin).dot(normal) / denom;
                (t > tmin && t < tmax).then_some((t, normal))
            }
            Shape::Disc { radius } => {
                if ray.dir.y.abs() < 1e-12 {
                    return None;
                }
                let t = -ray.origin.y / ray.dir.y;
                let p = ray.at(t);
                (t > tmin && t < tmax && p.x * p.x + p.z * p.z <= radius * radius)
                    .then_some((t, Vec3::Y))
            }
            Shape::Sdf { ref sdf, bounds } => sdf.intersect(&bounds, ray, tmin, tmax),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Primitive {
    pub shape: Shape,
    pub material: MaterialId,
    /// Places the shape: rotation, scale (any), translation.
    pub transform: Option<Transform>,
    /// Set by the scene when this primitive is a sampled light.
    pub light: Option<u32>,
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub t: f64,
    pub point: Vec3,
    /// Unit normal on the side the ray arrived from.
    pub normal: Vec3,
    /// True when the ray hit the outside of the surface.
    pub front_face: bool,
    pub material: MaterialId,
    /// Index into the scene's light set, when this surface is a sampled light.
    pub light: Option<u32>,
}

impl Primitive {
    pub fn new(shape: Shape, material: MaterialId) -> Self {
        Self {
            shape,
            material,
            transform: None,
            light: None,
        }
    }

    pub fn bounds(&self) -> Option<Aabb> {
        let b = self.shape.bounds()?;
        let Some(tr) = &self.transform else {
            return Some(b);
        };
        Some((0..8).fold(Aabb::empty(), |acc, i| {
            let corner = Vec3::new(
                if i & 1 == 0 { b.min.x } else { b.max.x },
                if i & 2 == 0 { b.min.y } else { b.max.y },
                if i & 4 == 0 { b.min.z } else { b.max.z },
            );
            acc.grow(tr.point_to_world(corner))
        }))
    }

    pub fn hit(&self, ray: &Ray, tmin: f64, tmax: f64) -> Option<Hit> {
        // Transformed shapes are hit in their own space. The local direction
        // isn't renormalized, so `t` means the same thing in both spaces.
        let (t, outward) = match &self.transform {
            None => self.shape.intersect(ray, tmin, tmax)?,
            Some(tr) => {
                let local = Ray::new(tr.point_to_local(ray.origin), tr.vector_to_local(ray.dir));
                let (t, n) = self.shape.intersect(&local, tmin, tmax)?;
                (t, tr.normal_to_world(n))
            }
        };
        let front_face = ray.dir.dot(outward) < 0.0;
        Some(Hit {
            t,
            point: ray.at(t),
            normal: if front_face { outward } else { -outward },
            front_face,
            material: self.material,
            light: self.light,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ray(o: [f64; 3], d: [f64; 3]) -> Ray {
        Ray::new(Vec3::new(o[0], o[1], o[2]), Vec3::new(d[0], d[1], d[2]))
    }

    #[test]
    fn sphere_outside_and_inside() {
        let s = Shape::Sphere {
            center: Vec3::ZERO,
            radius: 1.0,
        };
        let (t, n) = s
            .intersect(&ray([0., 0., 5.], [0., 0., -1.]), 1e-4, f64::INFINITY)
            .unwrap();
        assert!((t - 4.0).abs() < 1e-9 && (n.z - 1.0).abs() < 1e-9);
        let (t, n) = s
            .intersect(&ray([0., 0., 0.], [1., 0., 0.]), 1e-4, f64::INFINITY)
            .unwrap();
        assert!((t - 1.0).abs() < 1e-9 && (n.x - 1.0).abs() < 1e-9);
    }

    #[test]
    fn cuboid_normals_are_outward() {
        let b = Shape::Cuboid {
            min: Vec3::splat(-1.0),
            max: Vec3::splat(1.0),
        };
        let (t, n) = b
            .intersect(&ray([0., 5., 0.], [0., -1., 0.]), 1e-4, f64::INFINITY)
            .unwrap();
        assert!((t - 4.0).abs() < 1e-9);
        assert_eq!(n, Vec3::new(0., 1., 0.));
        let (t, n) = b
            .intersect(&ray([0., 0., 0.], [0., 0., -1.]), 1e-4, f64::INFINITY)
            .unwrap();
        assert!((t - 1.0).abs() < 1e-9);
        assert_eq!(n, Vec3::new(0., 0., -1.));
        assert!(
            b.intersect(&ray([5., 5., 5.], [1., 0., 0.]), 1e-4, f64::INFINITY)
                .is_none()
        );
    }

    #[test]
    fn triangle_hit_and_miss() {
        let tri = Shape::Triangle {
            a: Vec3::new(0., 0., 0.),
            b: Vec3::new(1., 0., 0.),
            c: Vec3::new(0., 1., 0.),
        };
        let (t, n) = tri
            .intersect(&ray([0.2, 0.2, 1.], [0., 0., -1.]), 1e-4, 10.0)
            .unwrap();
        assert!((t - 1.0).abs() < 1e-9 && (n.z - 1.0).abs() < 1e-9);
        assert!(
            tri.intersect(&ray([0.9, 0.9, 1.], [0., 0., -1.]), 1e-4, 10.0)
                .is_none()
        );
    }

    #[test]
    fn rotated_box_and_disc() {
        use crate::math::Mat3;
        // A unit cube turned 45° about y: its corner now reaches x = √2/2.
        let p = Primitive {
            shape: Shape::Cuboid {
                min: Vec3::splat(-0.5),
                max: Vec3::splat(0.5),
            },
            material: 0,
            transform: Transform::new(Mat3::rot_y(45.0), Vec3::ZERO),
            light: None,
        };
        let h = p
            .hit(&ray([5., 0., 0.], [-1., 0., 0.]), 1e-4, f64::INFINITY)
            .unwrap();
        assert!((h.point.x - 0.5f64.sqrt()).abs() < 1e-9);
        assert!((p.bounds().unwrap().max.x - 0.5f64.sqrt()).abs() < 1e-9);
        let d = Shape::Disc { radius: 1.0 };
        assert!(
            d.intersect(&ray([0.5, 1., 0.], [0., -1., 0.]), 1e-4, 9.0)
                .is_some()
        );
        assert!(
            d.intersect(&ray([1.5, 1., 0.], [0., -1., 0.]), 1e-4, 9.0)
                .is_none()
        );
    }

    #[test]
    fn hit_normal_faces_the_ray() {
        let p = Primitive::new(
            Shape::Sphere {
                center: Vec3::ZERO,
                radius: 1.0,
            },
            0,
        );
        let h = p
            .hit(&ray([0., 0., 0.], [0., 1., 0.]), 1e-4, f64::INFINITY)
            .unwrap();
        assert!(!h.front_face);
        assert!(h.normal.y < 0.0);
    }
}
