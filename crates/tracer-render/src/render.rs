//! Spectral path tracing: one wavelength per camera sample, with next-event
//! estimation (direct light sampling) combined with BSDF sampling by multiple
//! importance sampling (power heuristic).

use crate::camera::Camera;
use crate::geometry::Hit;
use crate::material::Spec;
use crate::math::{Ray, Vec3};
use crate::rng::Rng;
use crate::scene::Scene;
use crate::spectrum::{ColorPipeline, LAMBDA_MIN, LAMBDA_RANGE, cie_xyz};
use rayon::prelude::*;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Debug)]
pub struct RenderSettings {
    pub width: u32,
    pub height: u32,
    pub samples_per_pixel: u32,
    pub max_depth: u32,
    pub seed: u64,
    /// Caps each indirect light contribution (per wavelength sample) to cut
    /// fireflies; 0 turns it off. Clamping trades a little energy for less noise.
    pub clamp: f64,
    /// Filter leftover noise after rendering, keeping edges (see [`crate::denoise`]).
    pub denoise: bool,
}

impl Default for RenderSettings {
    fn default() -> Self {
        Self {
            width: 1600,
            height: 900,
            samples_per_pixel: 256,
            max_depth: 24,
            seed: 1,
            clamp: 0.0,
            denoise: true,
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

/// Renders `scene`. When `rows_done` is given, it counts the image rows
/// finished so far, for showing progress.
pub fn render(scene: &Scene, settings: &RenderSettings, rows_done: Option<&AtomicUsize>) -> Image {
    let (w, h) = (settings.width.max(1), settings.height.max(1));
    let camera = Camera::new(&scene.camera, w as f64 / h as f64);
    let color = ColorPipeline::new();
    let rows: Vec<Vec<Vec3>> = (0..h)
        .into_par_iter()
        .map(|y| {
            let row = (0..w)
                .map(|x| render_pixel(scene, &camera, &color, settings, x, y))
                .collect();
            if let Some(done) = rows_done {
                done.fetch_add(1, Ordering::Relaxed);
            }
            row
        })
        .collect();
    let pixels = rows.concat();
    let pixels = if settings.denoise {
        let guides = guides(scene, &camera, settings);
        crate::denoise::denoise(&pixels, w, h, &guides)
    } else {
        pixels
    };
    Image {
        width: w,
        height: h,
        pixels,
    }
}

/// Normal, depth and surface color seen through each pixel (averaged over a
/// few positions in the pixel), looking through mirrors and glass to the
/// first rough surface.
fn guides(scene: &Scene, camera: &Camera, s: &RenderSettings) -> crate::denoise::Guides {
    let (w, h) = (s.width.max(1), s.height.max(1));
    const N: u32 = 4;
    let per_pixel: Vec<(Vec3, f64, Vec3)> = (0..w * h)
        .into_par_iter()
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let mut rng = Rng::new(s.seed ^ 0x6A09_E667, i as u64);
            let (mut n_sum, mut d_sum, mut a_sum) = (Vec3::ZERO, 0.0, Vec3::ZERO);
            for k in 0..N {
                let (jx, jy) = r2(k, (0.5, 0.5));
                let sx = (x as f64 + jx) / w as f64;
                let sy = 1.0 - (y as f64 + jy) / h as f64;
                let (n, d, a) = guide_sample(scene, camera.ray(sx, sy, &mut rng));
                n_sum += n;
                d_sum += d;
                a_sum += a;
            }
            let n = if n_sum.length() > 1e-9 {
                n_sum.normalized()
            } else {
                Vec3::ZERO
            };
            (n, d_sum / N as f64, a_sum / N as f64)
        })
        .collect();
    crate::denoise::Guides {
        normal: per_pixel.iter().map(|g| g.0).collect(),
        depth: per_pixel.iter().map(|g| g.1).collect(),
        albedo: per_pixel.iter().map(|g| g.2).collect(),
    }
}

fn guide_sample(scene: &Scene, mut ray: Ray) -> (Vec3, f64, Vec3) {
    let mut dist = 0.0;
    for _ in 0..8 {
        let Some(mut hit) = scene.intersect(&ray, RAY_EPSILON, f64::INFINITY) else {
            return (Vec3::ZERO, 1e4, Vec3::splat(1.0));
        };
        dist += hit.t;
        let m = &scene.materials[hit.material];
        let wo = -ray.dir.normalized();
        if let Some(n) = m.bump(&hit, wo) {
            hit.normal = n;
        }
        if let Some(a) = m.guide_albedo(&hit) {
            return (hit.normal, dist, a);
        }

        // Mirror or glass: follow whichever way most of the light goes.
        let d = ray.dir.normalized();
        let cos = wo.dot(hit.normal).clamp(0.0, 1.0);
        let through = m.transmittance(cos, hit.front_face, 550.0);
        // On water, the sharp edges are in the reflection; what lies beneath is soft.
        let dir = if through > 0.5 && !m.is_liquid() {
            let n_l = match m {
                crate::material::Material::Dielectric { ior, .. } => ior.at(550.0),
                _ => 1.0,
            };
            let eta = if hit.front_face { 1.0 / n_l } else { n_l };
            crate::math::refract(d, hit.normal, eta)
        } else {
            crate::math::reflect(d, hit.normal)
        };
        ray = Ray::new(hit.point, dir);
    }
    (Vec3::ZERO, dist, Vec3::splat(1.0))
}

/// R2 low-discrepancy sequence (Roberts 2018), shifted per pixel.
fn r2(i: u32, shift: (f64, f64)) -> (f64, f64) {
    const A1: f64 = 0.754_877_666_246_692_7;
    const A2: f64 = 0.569_840_290_998_053_2;
    (
        (shift.0 + A1 * i as f64).fract(),
        (shift.1 + A2 * i as f64).fract(),
    )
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
    let shift = (rng.f64(), rng.f64());
    let lambda_shift = rng.f64();
    // Samples are weighted by 1 / (1 + brightness) and the result rescaled, so
    // a pixel half covered by a very bright neon tube comes out half bright
    // instead of fully saturated: smooth edges on lights, fewer fireflies.
    let mut xyz = Vec3::ZERO;
    let mut weights = 0.0;
    for i in 0..spp {
        // Hero wavelength sampling: four wavelengths evenly spaced across the
        // range, stratified over the pixel's samples; pixel positions spread
        // with a low-discrepancy pattern.
        let u = ((i as f64 + lambda_shift) / spp as f64).fract();
        let l: Spec =
            std::array::from_fn(|k| LAMBDA_MIN + LAMBDA_RANGE * ((u + k as f64 / 4.0).fract()));
        let (jx, jy) = r2(i, shift);
        let sx = (x as f64 + jx) / w;
        let sy = 1.0 - (y as f64 + jy) / h;
        let radiance = trace_with(
            scene,
            camera.ray(sx, sy, &mut rng),
            &l,
            s.max_depth,
            s.clamp,
            &mut rng,
        );
        let mut sample = Vec3::ZERO;
        for k in 0..4 {
            if radiance[k].is_finite() {
                sample += cie_xyz(l[k]) * (radiance[k] / 4.0 * LAMBDA_RANGE);
            }
        }
        let bright = radiance.iter().filter(|r| r.is_finite()).sum::<f64>() / 4.0;
        let wgt = 1.0 / (1.0 + bright.max(0.0));
        xyz += sample * wgt;
        weights += wgt;
    }
    color.to_rgb(xyz / weights.max(1e-12))
}

fn power_heuristic(a: f64, b: f64) -> f64 {
    let (a2, b2) = (a * a, b * b);
    if a2 + b2 > 0.0 { a2 / (a2 + b2) } else { 0.0 }
}

/// Radiance arriving along `ray` at the single wavelength `l` (nm).
pub fn trace(scene: &Scene, ray: Ray, l: f64, max_depth: u32, rng: &mut Rng) -> f64 {
    trace_with(scene, ray, &[l; 4], max_depth, 0.0, rng)[0]
}

fn mul(a: Spec, b: Spec) -> Spec {
    std::array::from_fn(|k| a[k] * b[k])
}

fn scale(a: Spec, s: f64) -> Spec {
    a.map(|x| x * s)
}

fn add_limited(acc: &mut Spec, v: Spec, clamp: f64) {
    for k in 0..4 {
        acc[k] += if clamp > 0.0 { v[k].min(clamp) } else { v[k] };
    }
}

/// Light from one sampled point on a light, or one sky direction, toward
/// `hit`, weighted for MIS against BSDF sampling.
/// What a shadow ray passes through on its way to a light: liquid surfaces
/// (with their Fresnel loss) and the absorbing liquid between them. Returns
/// the fraction that arrives (all zero if anything else is in the way) and
/// whether it crossed a liquid surface.
fn shadow(
    scene: &Scene,
    from: Vec3,
    dir: Vec3,
    dist: f64,
    mut medium: Option<usize>,
    l: &Spec,
) -> (Spec, bool) {
    let mut t_left = if dist.is_finite() {
        dist * (1.0 - 1e-6) - RAY_EPSILON
    } else {
        f64::INFINITY
    };
    let mut origin = from;
    let mut through = [1.0; 4];
    let mut crossed = false;
    for _ in 0..16 {
        let hit = scene.intersect(&Ray::new(origin, dir), RAY_EPSILON, t_left);
        let seg = hit.as_ref().map_or(t_left, |h| h.t);
        if let Some(sigma) = medium.and_then(|m| scene.materials[m].absorption()) {
            if !seg.is_finite() {
                return ([0.0; 4], crossed);
            }
            through = std::array::from_fn(|k| through[k] * (-sigma.eval(l[k]) * seg).exp());
        }
        let Some(hit) = hit else {
            return (through, crossed);
        };
        let m = &scene.materials[hit.material];
        if !m.is_liquid() {
            return ([0.0; 4], crossed);
        }
        let cos = dir.dot(hit.normal).abs();
        through = std::array::from_fn(|k| through[k] * m.transmittance(cos, hit.front_face, l[k]));
        crossed = true;
        medium = if hit.front_face {
            Some(hit.material)
        } else {
            None
        };
        origin = hit.point;
        t_left -= hit.t;
        if through.iter().all(|&t| t <= 0.0) {
            return (through, crossed);
        }
    }
    ([0.0; 4], crossed)
}

fn direct(
    scene: &Scene,
    wo: Vec3,
    hit: &Hit,
    l: &Spec,
    split: bool,
    medium: Option<usize>,
    rng: &mut Rng,
) -> Spec {
    let none = [0.0; 4];
    let Some((chosen, choose)) = scene.lights.choose(hit.point, rng) else {
        return none;
    };
    let mut delta = false;
    let (wi, dist, pdf, emitted) = match chosen {
        None => {
            let (dir, pdf) = scene.sky.sample(rng);
            (
                dir,
                f64::INFINITY,
                pdf,
                std::array::from_fn(|k| scene.sky.radiance(dir, l[k])),
            )
        }
        Some(index) => {
            let light = &scene.lights.lights[index];
            let Some(sample) = light.sample(hit.point, rng) else {
                return none;
            };
            let to = sample.point - hit.point;
            let dist = to.length();
            if dist < 1e-9 {
                return none;
            }
            delta = sample.delta;
            (
                to / dist,
                dist,
                sample.pdf,
                scale(scene.materials[light.material].emitted4(l), sample.scale),
            )
        }
    };
    if emitted.iter().all(|&e| e <= 0.0) || pdf <= 0.0 {
        return none;
    }
    let (f_cos, bsdf_pdf) = scene.materials[hit.material].eval(wo, wi, hit, l, split);
    if f_cos.iter().all(|&f| f <= 0.0) {
        return none;
    }
    // Anything in between (other than the light itself, or liquid surfaces) blocks it.
    let (through, crossed) = shadow(scene, hit.point, wi, dist, medium, l);
    if through.iter().all(|&t| t <= 0.0) {
        return none;
    }
    let f_cos = mul(f_cos, through);
    let light_pdf = choose * pdf;
    // Paths through a liquid surface are only counted here, so no MIS for them.
    let weight = if delta || crossed {
        1.0
    } else {
        power_heuristic(light_pdf, bsdf_pdf)
    };
    scale(mul(f_cos, emitted), weight / light_pdf)
}

/// Radiance at the four wavelengths `l` (hero first). After dispersion only
/// the hero survives, carrying the weight of all four.
pub fn trace_with(
    scene: &Scene,
    mut ray: Ray,
    l: &Spec,
    max_depth: u32,
    clamp: f64,
    rng: &mut Rng,
) -> Spec {
    let mut radiance = [0.0; 4];
    let mut throughput = [1.0; 4];
    // How the current ray was chosen: by a delta lobe (or the camera), or with this density.
    let mut prev_delta = true;
    let mut prev_pdf = 0.0;
    let mut prev_point = ray.origin;
    // The absorbing material the ray is traveling through, if any.
    let mut medium: Option<usize> = None;
    // Since the last diffuse or glossy bounce, the path passed through a liquid
    // surface: lights it reaches were already counted by that bounce's shadow ray.
    let mut crossed = false;
    let mut bounced = false;
    for depth in 0..max_depth {
        let indirect_clamp = if depth > 0 { clamp } else { 0.0 };
        let found = scene.intersect(&ray, RAY_EPSILON, f64::INFINITY);
        if let Some(sigma) = medium.and_then(|m| scene.materials[m].absorption()) {
            let t = found.as_ref().map_or(f64::INFINITY, |h| h.t);
            throughput = std::array::from_fn(|k| throughput[k] * (-sigma.eval(l[k]) * t).exp());
        }
        let counted_already = crossed && bounced;
        let Some(mut hit) = found else {
            if counted_already {
                break;
            }
            let sky = std::array::from_fn(|k| scene.sky.radiance(ray.dir, l[k]));
            let weight = if prev_delta || scene.lights.sky == 0.0 {
                1.0
            } else {
                power_heuristic(prev_pdf, scene.lights.sky * scene.sky.pdf(ray.dir))
            };
            add_limited(
                &mut radiance,
                scale(mul(throughput, sky), weight),
                indirect_clamp,
            );
            break;
        };
        let material = &scene.materials[hit.material];
        if material.is_emissive() && !counted_already {
            let weight = match hit.light {
                Some(i) if !prev_delta && (i as usize) < scene.lights.lights.len() => {
                    let light = &scene.lights.lights[i as usize];
                    let light_pdf = scene.lights.probability(prev_point, i as usize)
                        * light.pdf(prev_point, hit.point, hit.normal);
                    power_heuristic(prev_pdf, light_pdf)
                }
                _ => 1.0,
            };
            add_limited(
                &mut radiance,
                scale(mul(throughput, material.emitted4(l)), weight),
                indirect_clamp,
            );
        }
        let wo = -ray.dir.normalized();
        if let Some(n) = material.bump(&hit, wo) {
            hit.normal = n;
        }
        // Surfaces seen directly trace a smooth coat's reflection as its own
        // path rather than flipping a coin between coat and base.
        let coat = if depth == 0 {
            material.smooth_coat(wo, &hit)
        } else {
            None
        };
        let split = coat.is_some();
        if let Some((dir, fresnel)) = coat {
            let reflected = trace_with(
                scene,
                Ray::new(hit.point, dir),
                l,
                max_depth - 1,
                clamp,
                rng,
            );
            add_limited(
                &mut radiance,
                scale(mul(throughput, reflected), fresnel),
                clamp,
            );
        }
        if material.has_smooth_part() && !scene.lights.is_empty() {
            add_limited(
                &mut radiance,
                mul(throughput, direct(scene, wo, &hit, l, split, medium, rng)),
                clamp,
            );
        }
        let Some(scatter) = material.scatter(ray.dir, &hit, l, split, rng) else {
            break;
        };
        throughput = mul(throughput, scatter.weight);
        if scatter.collapse && throughput[1..].iter().any(|&t| t != 0.0) {
            throughput = [throughput[0] * 4.0, 0.0, 0.0, 0.0];
        }
        let strongest = throughput.iter().cloned().fold(0.0, f64::max);
        if strongest <= 0.0 || !strongest.is_finite() {
            break;
        }
        if depth >= 3 {
            let p = strongest.min(0.95);
            if rng.f64() >= p {
                break;
            }
            throughput = scale(throughput, 1.0 / p);
        }
        if scatter.delta {
            let through_surface = scatter.dir.dot(hit.normal) < 0.0;
            if through_surface && matches!(material, crate::material::Material::Dielectric { .. }) {
                // Into the material, or back out of it.
                medium = if hit.front_face {
                    Some(hit.material)
                } else {
                    None
                };
                crossed |= material.is_liquid();
            }
        } else {
            crossed = false;
            bounced = true;
        }
        prev_delta = scatter.delta;
        prev_pdf = scatter.pdf;
        prev_point = hit.point;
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
        let img = render(&furnace(), &settings, None);
        let mean = img.pixels.iter().fold(Vec3::ZERO, |s, &p| s + p) / img.pixels.len() as f64;
        assert!((mean - Vec3::splat(1.0)).length() < 0.03, "{mean:?}");
    }

    /// A spotlight above a floor covered by 30 cm of water: the floor is still
    /// lit (shadow rays pass liquid surfaces). It is a little brighter than
    /// dry, as it should be: light the floor scatters upward is totally
    /// reflected back down at the water's surface and gets another chance.
    #[test]
    fn lamplight_reaches_a_floor_under_water() {
        let floor_light = |flooded: bool| {
            let mut s = Scene::new(CameraSpec::default(), Sky::Black);
            let floor = s.material(Material::Diffuse {
                albedo: Spectrum::Constant(0.5).into(),
            });
            s.add(
                Shape::Plane {
                    point: Vec3::ZERO,
                    normal: Vec3::Y,
                },
                floor,
            );
            if flooded {
                let water = s.material(Material::Dielectric {
                    ior: crate::spectrum::Ior::Constant(1.333),
                    tint: Spectrum::Constant(1.0),
                    absorption: Some(Spectrum::Constant(0.0)),
                    ripple: 0.0,
                    liquid: true,
                });
                s.add(
                    Shape::Cuboid {
                        min: Vec3::new(-50.0, -0.05, -50.0),
                        max: Vec3::new(50.0, 0.3, 50.0),
                    },
                    water,
                );
            }
            let lamp = s.material(Material::Emissive {
                emission: Spectrum::Constant(1.0),
                intensity: 10.0,
            });
            s.add_spot(Vec3::new(0.0, 3.0, 0.0), -Vec3::Y, 60.0, 40.0, lamp);
            s.build();
            // Look straight down at the floor from just above the water.
            let mut rng = Rng::new(3, 4);
            let ray = Ray::new(Vec3::new(0.0, 1.0, 0.0), -Vec3::Y);
            (0..2000)
                .map(|_| trace(&s, ray, 550.0, 8, &mut rng))
                .sum::<f64>()
                / 2000.0
        };
        let dry = floor_light(false);
        let wet = floor_light(true);
        // Dry: 10 / 3² × 0.5 / π.
        assert!(
            (dry - 10.0 / 9.0 * 0.5 / std::f64::consts::PI).abs() < 0.01,
            "{dry}"
        );
        assert!(wet > 0.9 * dry && wet < 1.5 * dry, "{wet} vs {dry}");
    }

    /// A gray floor under one small spherical light: plain path tracing and
    /// light sampling must agree (light sampling just converges faster).
    #[test]
    fn light_sampling_agrees_with_path_tracing() {
        let build = |sampled: bool| {
            let mut s = Scene::new(CameraSpec::default(), Sky::Black);
            let floor = s.material(Material::Diffuse {
                albedo: Spectrum::Constant(0.5).into(),
            });
            let lamp = s.material(Material::Emissive {
                emission: Spectrum::Constant(1.0),
                intensity: 5.0,
            });
            let rough = s.material(Material::Metal {
                albedo: Spectrum::Constant(0.8),
                roughness: 0.5,
            });
            s.add(
                Shape::Plane {
                    point: Vec3::ZERO,
                    normal: Vec3::Y,
                },
                floor,
            );
            s.add(
                Shape::Sphere {
                    center: Vec3::new(0.0, 1.5, 0.0),
                    radius: 0.4,
                },
                lamp,
            );
            s.add(
                Shape::Sphere {
                    center: Vec3::new(1.0, 0.5, 0.0),
                    radius: 0.5,
                },
                rough,
            );
            s.build();
            if !sampled {
                s.lights = crate::light::LightSet::default();
            }
            s
        };
        let (a, b) = (build(true), build(false));
        let mut rng = Rng::new(7, 7);
        let points = [
            Vec3::new(-0.5, 0.0, 0.3),
            Vec3::new(0.8, 0.0, 0.9),
            Vec3::new(1.0, 0.5, 0.5),
        ];
        for target in points {
            let origin = Vec3::new(0.0, 1.0, 4.0);
            let ray = Ray::new(origin, (target - origin).normalized());
            let n = 60_000;
            let mean = |s: &Scene, rng: &mut Rng| {
                (0..n).map(|_| trace(s, ray, 550.0, 8, rng)).sum::<f64>() / n as f64
            };
            let (with, without) = (mean(&a, &mut rng), mean(&b, &mut rng));
            assert!(
                (with - without).abs() < 0.04 * without.max(0.05),
                "at {target:?}: {with} vs {without}"
            );
        }
    }

    #[test]
    fn same_seed_same_image() {
        let settings = RenderSettings {
            width: 12,
            height: 8,
            samples_per_pixel: 4,
            ..Default::default()
        };
        let a = render(&furnace(), &settings, None);
        let b = render(&furnace(), &settings, None);
        assert_eq!(a.pixels, b.pixels);
        let c = render(
            &furnace(),
            &RenderSettings {
                seed: 2,
                ..settings
            },
            None,
        );
        assert_ne!(a.pixels, c.pixels);
    }
}
