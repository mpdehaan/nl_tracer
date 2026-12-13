//! Spectral path tracing: one wavelength per camera sample.

use crate::camera::Camera;
use crate::math::{Ray, Vec3};
use crate::rng::Rng;
use crate::scene::Scene;
use crate::spectrum::{ColorPipeline, LAMBDA_MIN, LAMBDA_RANGE, cie_xyz};
use rayon::prelude::*;

#[derive(Clone, Debug)]
pub struct RenderSettings {
    pub width: u32,
    pub height: u32,
    pub samples_per_pixel: u32,
    pub max_depth: u32,
    pub seed: u64,
}

impl Default for RenderSettings {
    fn default() -> Self {
        Self {
            width: 960,
            height: 540,
            samples_per_pixel: 256,
            max_depth: 24,
            seed: 1,
        }
    }
}

/// Linear, white-balanced sRGB pixels, row-major from the top-left.
#[derive(Clone, Debug)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<Vec3>,
}

const RAY_EPSILON: f64 = 1e-4;

pub fn render(scene: &Scene, settings: &RenderSettings) -> Image {
    let (w, h) = (settings.width.max(1), settings.height.max(1));
    let camera = Camera::new(&scene.camera, w as f64 / h as f64);
    let color = ColorPipeline::new();
    let pixels = (0..h)
        .into_par_iter()
        .flat_map_iter(|y| {
            let (camera, color) = (&camera, &color);
            (0..w).map(move |x| render_pixel(scene, camera, color, settings, x, y))
        })
        .collect();
    Image {
        width: w,
        height: h,
        pixels,
    }
}

fn render_pixel(
    scene: &Scene,
    camera: &Camera,
    color: &ColorPipeline,
    s: &RenderSettings,
    x: u32,
    y: u32,
) -> Vec3 {
    let (w, h) = (s.width.max(1) as f64, s.height.max(1) as f64);
    let mut rng = Rng::new(s.seed, y as u64 * s.width as u64 + x as u64);
    let spp = s.samples_per_pixel.max(1);
    let mut xyz = Vec3::ZERO;
    for i in 0..spp {
        // Stratify wavelengths across a pixel's samples to cut color noise.
        let l = LAMBDA_MIN + LAMBDA_RANGE * (i as f64 + rng.f64()) / spp as f64;
        let sx = (x as f64 + rng.f64()) / w;
        let sy = 1.0 - (y as f64 + rng.f64()) / h;
        let radiance = trace(
            scene,
            camera.ray(sx, sy, &mut rng),
            l,
            s.max_depth,
            &mut rng,
        );
        if radiance.is_finite() {
            xyz += cie_xyz(l) * radiance;
        }
    }
    color.to_rgb(xyz * (LAMBDA_RANGE / spp as f64))
}

/// Radiance arriving along `ray` at wavelength `l` (nm).
pub fn trace(scene: &Scene, mut ray: Ray, l: f64, max_depth: u32, rng: &mut Rng) -> f64 {
    let mut radiance = 0.0;
    let mut throughput = 1.0;
    for depth in 0..max_depth {
        let Some(hit) = scene.intersect(&ray, RAY_EPSILON, f64::INFINITY) else {
            radiance += throughput * scene.sky.radiance(ray.dir, l);
            break;
        };
        let material = &scene.materials[hit.material];
        radiance += throughput * material.emitted(l);
        let Some(scatter) = material.scatter(ray.dir, &hit, l, rng) else {
            break;
        };
        throughput *= scatter.weight;
        if throughput <= 0.0 {
            break;
        }
        if depth >= 3 {
            let p = throughput.min(0.95);
            if rng.f64() >= p {
                break;
            }
            throughput /= p;
        }
        ray = Ray::new(hit.point, scatter.dir);
    }
    radiance
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::CameraSpec;
    use crate::geometry::Shape;
    use crate::material::Material;
    use crate::scene::Sky;
    use crate::spectrum::Spectrum;

    fn furnace() -> Scene {
        let sky = Sky::Gradient {
            horizon: Spectrum::Constant(1.0),
            zenith: Spectrum::Constant(1.0),
            intensity: 1.0,
        };
        let mut s = Scene::new(CameraSpec::default(), sky);
        let white = s.material(Material::Diffuse {
            albedo: Spectrum::Constant(1.0).into(),
        });
        s.add(
            Shape::Sphere {
                center: Vec3::new(0.0, 1.0, 0.0),
                radius: 1.0,
            },
            white,
        );
        s.build();
        s
    }

    #[test]
    fn white_furnace_conserves_energy() {
        let settings = RenderSettings {
            width: 16,
            height: 16,
            samples_per_pixel: 64,
            ..Default::default()
        };
        let img = render(&furnace(), &settings);
        let mean = img.pixels.iter().fold(Vec3::ZERO, |s, &p| s + p) / img.pixels.len() as f64;
        assert!((mean - Vec3::splat(1.0)).length() < 0.03, "{mean:?}");
    }

    #[test]
    fn same_seed_same_image() {
        let settings = RenderSettings {
            width: 12,
            height: 8,
            samples_per_pixel: 4,
            ..Default::default()
        };
        let a = render(&furnace(), &settings);
        let b = render(&furnace(), &settings);
        assert_eq!(a.pixels, b.pixels);
        let c = render(
            &furnace(),
            &RenderSettings {
                seed: 2,
                ..settings
            },
        );
        assert_ne!(a.pixels, c.pixels);
    }
}
