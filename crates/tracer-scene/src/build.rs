//! `World` → render scene. Fills in the camera when the file leaves it out.

use crate::report::{Kind, Report};
use crate::world::{Focus, ShapeKind, Sky, Target, World};
use tracer_render::camera::SENSOR_WIDTH_MM;
use tracer_render::{CameraSpec, RenderSettings, Scene, Shape, Spectrum, Vec3};

pub struct Compiled {
    pub scene: Scene,
    pub settings: RenderSettings,
    pub exposure: f64,
}

pub fn compile(w: &World, r: &mut Report) -> Compiled {
    let o = &w.output;
    let aspect = o.width.max(1) as f64 / o.height.max(1) as f64;
    let sky = match &w.sky {
        Sky::None => tracer_render::Sky::Black,
        Sky::Gradient {
            horizon: [hr, hg, hb],
            zenith: [zr, zg, zb],
            brightness,
            ..
        } => tracer_render::Sky::Gradient {
            horizon: Spectrum::Rgb(*hr, *hg, *hb),
            zenith: Spectrum::Rgb(*zr, *zg, *zb),
            intensity: *brightness,
        },
    };
    let mut scene = Scene::new(camera(w, aspect, r), sky);

    if let Some(g) = &w.ground {
        let m = scene.material(g.appearance.to_material());
        scene.add(
            Shape::Plane {
                point: Vec3::new(0.0, g.height, 0.0),
                normal: Vec3::Y,
            },
            m,
        );
    }
    for e in &w.entities {
        let m = scene.material(e.appearance.to_material());
        match e.shape {
            ShapeKind::Sphere => scene.add(
                Shape::Sphere {
                    center: e.center,
                    radius: e.size.x / 2.0,
                },
                m,
            ),
            ShapeKind::Box => {
                let h = e.size * 0.5;
                scene.add(
                    Shape::Cuboid {
                        min: e.center - h,
                        max: e.center + h,
                    },
                    m,
                );
            }
            ShapeKind::Prism => {
                let base = e.center - Vec3::new(0.0, e.size.y / 2.0, 0.0);
                scene.add_prism(base, e.size.x, e.size.y, e.size.z, m);
            }
        }
    }
    scene.build();

    let settings = RenderSettings {
        width: o.width,
        height: o.height,
        samples_per_pixel: o.samples,
        max_depth: o.max_depth,
        seed: o.seed,
    };
    Compiled {
        scene,
        settings,
        exposure: o.exposure,
    }
}

fn resolve(t: &Target, w: &World, at: &str, r: &mut Report) -> Option<Vec3> {
    match t {
        Target::Point(p) => Some(*p),
        Target::Entity(name) => {
            let found = w.entity(name).map(|e| e.center);
            if found.is_none() {
                r.push(Kind::Unknown, at, format!("no object named '{name}'"));
            }
            found
        }
    }
}

/// Center and radius of a sphere around every object (ground excluded).
fn bounds(w: &World) -> (Vec3, f64) {
    if w.entities.is_empty() {
        return (Vec3::new(0.0, 0.5, 0.0), 1.0);
    }
    let (mut lo, mut hi) = (Vec3::splat(f64::INFINITY), Vec3::splat(f64::NEG_INFINITY));
    for e in &w.entities {
        let h = e.half_extent();
        lo = lo.min(e.center - h);
        hi = hi.max(e.center + h);
    }
    ((lo + hi) * 0.5, ((hi - lo) * 0.5).length().max(0.25))
}

fn camera(w: &World, aspect: f64, r: &mut Report) -> CameraSpec {
    let c = &w.camera;
    let lens = c.lens_mm.unwrap_or_else(|| {
        r.push(Kind::Invented, "camera.lens", "50mm (normal)");
        50.0
    });
    let (center, radius) = bounds(w);
    let look_at = c
        .look_at
        .as_ref()
        .and_then(|t| resolve(t, w, "camera.look_at", r))
        .unwrap_or_else(|| {
            r.push(Kind::Invented, "camera.look_at", "the middle of the scene");
            center
        });
    let position = c.position.unwrap_or_else(|| {
        r.push(
            Kind::Invented,
            "camera.position",
            "in front, a little above, framing everything",
        );
        let half_h = (SENSOR_WIDTH_MM / (2.0 * lens)).atan();
        let half_v = (half_h.tan() / aspect).atan();
        let distance = radius / half_h.min(half_v).sin() * 1.1;
        look_at + Vec3::new(0.0, 0.35, 1.0).normalized() * distance
    });
    let focus_distance = match &c.focus {
        Some(Focus::Distance(d)) => Some(*d),
        Some(Focus::On(t)) => resolve(t, w, "camera.focus", r).map(|p| (p - position).length()),
        None => None,
    };
    CameraSpec {
        position,
        look_at,
        up: Vec3::Y,
        focal_length_mm: lens,
        f_stop: c.f_stop,
        focus_distance,
        roll_deg: c.roll_deg.unwrap_or(0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::load::load;

    #[test]
    fn compiles_and_frames() {
        let (w, mut r) =
            load("objects: [red sphere, blue cube]\nsky: none\nground: none\n").unwrap();
        let c = compile(&w, &mut r);
        assert_eq!(c.scene.primitive_count(), 2);
        assert!(c.scene.camera.position.z > 1.0);
        assert!(r.of(Kind::Invented).any(|e| e.at == "camera.position"));
    }

    #[test]
    fn unknown_camera_target_is_reported() {
        let (w, mut r) = load("objects: [red sphere]\ncamera:\n  look_at: teapot\n").unwrap();
        compile(&w, &mut r);
        assert!(r.of(Kind::Unknown).any(|e| e.message.contains("teapot")));
    }
}
