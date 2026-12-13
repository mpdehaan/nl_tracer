//! Hand-built scenes that exercise the renderer before the language layer exists.

use crate::camera::CameraSpec;
use crate::geometry::Shape;
use crate::material::{Material, Texture};
use crate::math::Vec3;
use crate::scene::{Scene, Sky};
use crate::spectrum::{Ior, Spectrum};

pub const NAMES: &[&str] = &["showcase", "blackbody"];

pub fn by_name(name: &str) -> Option<Scene> {
    match name {
        "showcase" => Some(showcase()),
        "blackbody" => Some(blackbody()),
        _ => None,
    }
}

fn floor(scene: &mut Scene, a: Spectrum, b: Spectrum) {
    let m = scene.material(Material::Diffuse {
        albedo: Texture::Checker { a, b, scale: 0.5 },
    });
    scene.add(
        Shape::Plane {
            point: Vec3::ZERO,
            normal: Vec3::Y,
        },
        m,
    );
}

/// Every M0 material under an open sky, with shallow depth of field.
pub fn showcase() -> Scene {
    let camera = CameraSpec {
        position: Vec3::new(0.0, 1.4, 6.0),
        look_at: Vec3::new(0.0, 0.7, 0.0),
        focal_length_mm: 35.0,
        f_stop: Some(2.8),
        ..CameraSpec::default()
    };
    let sky = Sky::Gradient {
        horizon: Spectrum::Rgb(0.95, 0.88, 0.8),
        zenith: Spectrum::Rgb(0.3, 0.5, 0.95),
        intensity: 1.0,
    };
    let mut s = Scene::new(camera, sky);
    floor(&mut s, Spectrum::Constant(0.75), Spectrum::Constant(0.25));

    let flint = s.material(Material::Dielectric {
        ior: Ior::FLINT,
        tint: Spectrum::Constant(1.0),
        absorption: None,
        ripple: 0.0,
        liquid: false,
    });
    let gold = s.material(Material::Metal {
        albedo: Spectrum::Rgb(1.0, 0.78, 0.34),
        roughness: 0.04,
    });
    let red = s.material(Material::Plastic {
        albedo: Spectrum::Rgb(0.8, 0.05, 0.04),
        ior: 1.5,
        roughness: 0.08,
    });
    let blue = s.material(Material::Diffuse {
        albedo: Spectrum::Rgb(0.1, 0.2, 0.7).into(),
    });
    let warm = s.material(Material::Emissive {
        emission: Spectrum::Blackbody { kelvin: 2700.0 },
        intensity: 10.0,
    });
    let mirror = s.material(Material::Metal {
        albedo: Spectrum::Constant(0.95),
        roughness: 0.0,
    });

    s.add(
        Shape::Sphere {
            center: Vec3::new(0.0, 0.7, 0.0),
            radius: 0.7,
        },
        flint,
    );
    s.add(
        Shape::Sphere {
            center: Vec3::new(-1.8, 0.6, -0.5),
            radius: 0.6,
        },
        gold,
    );
    s.add(
        Shape::Sphere {
            center: Vec3::new(1.8, 0.6, -0.5),
            radius: 0.6,
        },
        red,
    );
    s.add(
        Shape::Cuboid {
            min: Vec3::new(-0.7, 0.0, -3.2),
            max: Vec3::new(0.7, 1.4, -1.8),
        },
        blue,
    );
    s.add(
        Shape::Sphere {
            center: Vec3::new(-0.9, 0.22, 1.4),
            radius: 0.22,
        },
        warm,
    );
    s.add(
        Shape::Sphere {
            center: Vec3::new(3.2, 1.0, -2.5),
            radius: 1.0,
        },
        mirror,
    );
    s.add_prism(Vec3::new(1.0, 0.0, 1.5), 0.6, 0.5, 0.8, flint);
    s
}

/// A row of glowing spheres from candle-warm to blue-white, by color temperature.
pub fn blackbody() -> Scene {
    let camera = CameraSpec {
        position: Vec3::new(0.0, 2.2, 9.5),
        look_at: Vec3::new(0.0, 0.3, 0.0),
        focal_length_mm: 35.0,
        ..CameraSpec::default()
    };
    let mut s = Scene::new(camera, Sky::Black);
    floor(&mut s, Spectrum::Constant(0.6), Spectrum::Constant(0.5));
    let back = s.material(Material::Diffuse {
        albedo: Spectrum::Constant(0.7).into(),
    });
    s.add(
        Shape::Cuboid {
            min: Vec3::new(-6.0, 0.0, -2.0),
            max: Vec3::new(6.0, 3.0, -1.8),
        },
        back,
    );
    let temps = [
        1500.0, 2000.0, 2700.0, 3500.0, 5000.0, 6500.0, 9000.0, 12000.0,
    ];
    for (i, &kelvin) in temps.iter().enumerate() {
        let m = s.material(Material::Emissive {
            emission: Spectrum::Blackbody { kelvin },
            intensity: 0.9,
        });
        let x = (i as f64 - (temps.len() - 1) as f64 / 2.0) * 1.0;
        s.add(
            Shape::Sphere {
                center: Vec3::new(x, 0.35, 0.0),
                radius: 0.3,
            },
            m,
        );
    }
    s
}
