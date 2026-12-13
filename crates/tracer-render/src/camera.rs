//! Physical thin-lens camera on a 36×24 mm (full-frame) sensor.
//!
//! The parameters are the ones photographers use, so phrases like
//! "50mm at f/1.8, focused on the mug" map onto them directly.

use crate::math::{Ray, Vec3};
use crate::rng::Rng;

/// Full-frame sensor width in millimeters.
pub const SENSOR_WIDTH_MM: f64 = 36.0;

#[derive(Clone, Debug)]
pub struct CameraSpec {
    pub position: Vec3,
    pub look_at: Vec3,
    pub up: Vec3,
    /// Focal length in millimeters (24 wide, 50 normal, 135 telephoto).
    pub focal_length_mm: f64,
    /// f-number; `None` is a pinhole with everything in focus.
    pub f_stop: Option<f64>,
    /// Distance to the plane of sharp focus in meters; `None` focuses on `look_at`.
    pub focus_distance: Option<f64>,
    /// Rotation about the view direction in degrees ("dutch angle").
    pub roll_deg: f64,
}

impl Default for CameraSpec {
    fn default() -> Self {
        Self {
            position: Vec3::new(0.0, 1.6, 5.0),
            look_at: Vec3::new(0.0, 1.0, 0.0),
            up: Vec3::Y,
            focal_length_mm: 50.0,
            f_stop: None,
            focus_distance: None,
            roll_deg: 0.0,
        }
    }
}

impl CameraSpec {
    /// Horizontal field of view in degrees.
    pub fn horizontal_fov_deg(&self) -> f64 {
        2.0 * (SENSOR_WIDTH_MM / (2.0 * self.focal_length_mm))
            .atan()
            .to_degrees()
    }
}

#[derive(Clone, Debug)]
pub struct Camera {
    origin: Vec3,
    /// Corner of the focus-plane rectangle at (s, t) = (0, 0), bottom left.
    corner: Vec3,
    horizontal: Vec3,
    vertical: Vec3,
    u: Vec3,
    v: Vec3,
    lens_radius: f64,
}

impl Camera {
    pub fn new(spec: &CameraSpec, aspect: f64) -> Self {
        let w = (spec.position - spec.look_at).normalized();
        let u0 = spec.up.cross(w).normalized();
        let v0 = w.cross(u0);
        let (sr, cr) = spec.roll_deg.to_radians().sin_cos();
        let u = u0 * cr + v0 * sr;
        let v = v0 * cr - u0 * sr;

        let focus = spec
            .focus_distance
            .unwrap_or_else(|| (spec.look_at - spec.position).length());
        let half_w = (spec.horizontal_fov_deg().to_radians() / 2.0).tan() * focus;
        let half_h = half_w / aspect;
        let horizontal = u * (2.0 * half_w);
        let vertical = v * (2.0 * half_h);
        let corner = spec.position - w * focus - horizontal * 0.5 - vertical * 0.5;
        let lens_radius = spec
            .f_stop
            .map_or(0.0, |f| spec.focal_length_mm * 1e-3 / f / 2.0);
        Self {
            origin: spec.position,
            corner,
            horizontal,
            vertical,
            u,
            v,
            lens_radius,
        }
    }

    /// `s` runs left→right and `t` bottom→top, both in [0, 1].
    pub fn ray(&self, s: f64, t: f64, rng: &mut Rng) -> Ray {
        let origin = if self.lens_radius > 0.0 {
            let (dx, dy) = rng.in_unit_disk();
            self.origin + self.u * (dx * self.lens_radius) + self.v * (dy * self.lens_radius)
        } else {
            self.origin
        };
        let target = self.corner + self.horizontal * s + self.vertical * t;
        Ray::new(origin, (target - origin).normalized())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fifty_mm_field_of_view() {
        let spec = CameraSpec::default();
        assert!((spec.horizontal_fov_deg() - 39.6).abs() < 0.1);
    }

    #[test]
    fn center_ray_hits_look_at() {
        let spec = CameraSpec {
            f_stop: Some(1.4),
            ..CameraSpec::default()
        };
        let cam = Camera::new(&spec, 1.5);
        let mut rng = Rng::new(0, 0);
        for _ in 0..100 {
            let r = cam.ray(0.5, 0.5, &mut rng);
            let dist = (spec.look_at - spec.position).length();
            let t = (spec.look_at - r.origin).length();
            assert!((r.at(t) - spec.look_at).length() < 1e-3 * dist);
        }
    }
}
