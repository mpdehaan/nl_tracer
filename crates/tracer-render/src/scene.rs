//! The render scene: primitives, materials, sky and camera.
//!
//! This is the bottom of the pipeline. The semantic scene graph (M1+) builds
//! one of these; nothing here knows about words.

use crate::bvh::Bvh;
use crate::camera::CameraSpec;
use crate::geometry::{Hit, MaterialId, Primitive, Shape};
use crate::light::{Light, LightSet};
use crate::material::Material;
use crate::math::{Ray, Transform, Vec3};
use crate::spectrum::Spectrum;

#[derive(Clone, Debug)]
pub enum Sky {
    Black,
    /// Blends horizon → zenith by the ray's elevation.
    Gradient {
        horizon: Spectrum,
        zenith: Spectrum,
        intensity: f64,
    },
}

/// Share of sky samples drawn cosine-weighted around straight up; the rest
/// cover the whole sphere so every direction can be sampled.
const SKY_UP_SHARE: f64 = 0.85;

impl Sky {
    pub fn is_black(&self) -> bool {
        matches!(self, Sky::Black)
    }

    /// A direction to sample the sky in, and its solid-angle density.
    pub fn sample(&self, rng: &mut crate::rng::Rng) -> (Vec3, f64) {
        let dir = if rng.f64() < SKY_UP_SHARE {
            rng.cosine_hemisphere(Vec3::Y)
        } else {
            let z = 1.0 - 2.0 * rng.f64();
            let r = (1.0 - z * z).max(0.0).sqrt();
            let phi = std::f64::consts::TAU * rng.f64();
            Vec3::new(r * phi.cos(), z, r * phi.sin())
        };
        (dir, self.pdf(dir))
    }

    pub fn pdf(&self, dir: Vec3) -> f64 {
        let up = dir.normalized().y.max(0.0);
        SKY_UP_SHARE * up * std::f64::consts::FRAC_1_PI
            + (1.0 - SKY_UP_SHARE) / (4.0 * std::f64::consts::PI)
    }

    pub fn radiance(&self, dir: Vec3, l: f64) -> f64 {
        match self {
            Sky::Black => 0.0,
            Sky::Gradient {
                horizon,
                zenith,
                intensity,
            } => {
                let t = dir.normalized().y.clamp(0.0, 1.0).sqrt();
                (horizon.eval(l) * (1.0 - t) + zenith.eval(l) * t) * intensity
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Scene {
    pub camera: CameraSpec,
    pub sky: Sky,
    pub materials: Vec<Material>,
    bounded: Vec<Primitive>,
    unbounded: Vec<Primitive>,
    bvh: Option<Bvh>,
    pub lights: LightSet,
    /// Point lights with no surface (spotlights): (position, direction,
    /// outer and inner beam angles in degrees, material).
    spots: Vec<(Vec3, Vec3, f64, f64, MaterialId)>,
}

impl Scene {
    pub fn new(camera: CameraSpec, sky: Sky) -> Self {
        Self {
            camera,
            sky,
            materials: Vec::new(),
            bounded: Vec::new(),
            unbounded: Vec::new(),
            bvh: None,
            lights: LightSet::default(),
            spots: Vec::new(),
        }
    }

    pub fn material(&mut self, m: Material) -> MaterialId {
        self.materials.push(m);
        self.materials.len() - 1
    }

    pub fn add(&mut self, shape: Shape, material: MaterialId) {
        self.add_transformed(shape, material, None);
    }

    /// Adds a shape placed by `transform` (rotation, scale, translation).
    pub fn add_transformed(
        &mut self,
        shape: Shape,
        material: MaterialId,
        transform: Option<Transform>,
    ) {
        assert!(
            material < self.materials.len(),
            "unknown material id {material}"
        );
        let p = Primitive {
            shape,
            material,
            transform,
            light: None,
        };
        if p.bounds().is_some() {
            self.bounded.push(p);
            self.bvh = None;
        } else {
            self.unbounded.push(p);
        }
    }

    /// Adds a spotlight at `position` shining along `direction`, bright within
    /// `inner_deg` of its axis and fading out by `outer_deg`. `material` must be
    /// emissive; its emission is the beam's intensity.
    pub fn add_spot(
        &mut self,
        position: Vec3,
        direction: Vec3,
        outer_deg: f64,
        inner_deg: f64,
        material: MaterialId,
    ) {
        assert!(
            material < self.materials.len(),
            "unknown material id {material}"
        );
        self.spots
            .push((position, direction, outer_deg, inner_deg, material));
    }

    /// Adds a closed triangle mesh; the winding of each triangle is fixed so its
    /// normal points away from the mesh center (correct for convex meshes).
    pub fn add_convex_mesh(&mut self, triangles: &[[Vec3; 3]], material: MaterialId) {
        let n = (triangles.len() * 3) as f64;
        let center = triangles.iter().flatten().fold(Vec3::ZERO, |s, &p| s + p) / n;
        for &[a, b, c] in triangles {
            let normal = (b - a).cross(c - a);
            let (b, c) = if normal.dot(a - center) < 0.0 {
                (c, b)
            } else {
                (b, c)
            };
            self.add(Shape::Triangle { a, b, c }, material);
        }
    }

    /// Like [`Scene::add_convex_mesh`], with every vertex placed by `transform`.
    pub fn add_convex_mesh_transformed(
        &mut self,
        triangles: &[[Vec3; 3]],
        material: MaterialId,
        transform: &Transform,
    ) {
        let placed: Vec<[Vec3; 3]> = triangles
            .iter()
            .map(|t| t.map(|v| transform.point_to_world(v)))
            .collect();
        self.add_convex_mesh(&placed, material);
    }

    /// Triangular prism lying along the z axis, triangle base on `base_center.y`.
    pub fn add_prism(
        &mut self,
        base_center: Vec3,
        width: f64,
        height: f64,
        depth: f64,
        material: MaterialId,
    ) {
        let hz = depth / 2.0;
        let hw = width / 2.0;
        let corner = |x: f64, y: f64, z: f64| base_center + Vec3::new(x, y, z);
        let (l0, r0, t0) = (
            corner(-hw, 0.0, -hz),
            corner(hw, 0.0, -hz),
            corner(0.0, height, -hz),
        );
        let (l1, r1, t1) = (
            corner(-hw, 0.0, hz),
            corner(hw, 0.0, hz),
            corner(0.0, height, hz),
        );
        self.add_convex_mesh(
            &[
                [l0, r0, t0],
                [l1, r1, t1],
                [l0, r0, r1],
                [l0, r1, l1],
                [r0, t0, t1],
                [r0, t1, r1],
                [t0, l0, l1],
                [t0, l1, t1],
            ],
            material,
        );
    }

    /// Builds the acceleration structure and the list of sampled lights.
    /// Rendering works without it, but slowly and noisily.
    pub fn build(&mut self) {
        let mut lights = Vec::new();
        for p in &mut self.bounded {
            p.light = None;
            if self.materials[p.material].is_emissive()
                && let Some(light) = Light::from_primitive(p)
            {
                p.light = Some(lights.len() as u32);
                lights.push(light);
            }
        }
        for &(position, direction, outer, inner, material) in &self.spots {
            lights.push(Light::spot(position, direction, outer, inner, material));
        }
        self.lights = LightSet::new(lights, &self.materials, !self.sky.is_black());
        self.bvh = Some(Bvh::build(&self.bounded));
    }

    pub fn primitive_count(&self) -> usize {
        self.bounded.len() + self.unbounded.len()
    }

    pub fn intersect(&self, ray: &Ray, tmin: f64, tmax: f64) -> Option<Hit> {
        let mut best = match &self.bvh {
            Some(bvh) => bvh.intersect(&self.bounded, ray, tmin, tmax),
            None => self
                .bounded
                .iter()
                .filter_map(|p| p.hit(ray, tmin, tmax))
                .min_by(|a, b| a.t.total_cmp(&b.t)),
        };
        for p in &self.unbounded {
            let limit = best.map_or(tmax, |h| h.t);
            if let Some(h) = p.hit(ray, tmin, limit) {
                best = Some(h);
            }
        }
        best
    }
}
