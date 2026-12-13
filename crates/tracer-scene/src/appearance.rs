//! What a surface looks like, independent of what it is. Maps to render materials.

use crate::color::Rgb;
use tracer_render::{Ior, Material, Spectrum, Texture};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    /// Diffuse: chalk, cloth, concrete.
    Matte,
    /// Diffuse under a clear coat: paint, plastic, ceramic.
    Glossy,
    Metal,
    /// Transparent: glass, ice, water.
    Clear,
    /// Emits light.
    Light,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Appearance {
    pub surface: Option<Surface>,
    pub color: Option<Rgb>,
    pub color_name: Option<String>,
    pub roughness: Option<f64>,
    pub ior: Option<(Ior, &'static str)>,
    /// Emission strength; implies `Surface::Light`.
    pub glow: Option<f64>,
    pub kelvin: Option<f64>,
    /// Gas-discharge emission: "neon", "sodium", "mercury".
    pub gas: Option<&'static str>,
    pub checker: bool,
}

/// Optical materials: refractive index at 587.6 nm and Abbe number.
pub fn optical(name: &str) -> Option<(Ior, &'static str)> {
    let (n, v, label) = match name {
        "glass" | "crown" | "bk7" => (1.5168, 64.17, "crown glass"),
        "flint" => (1.7847, 25.68, "flint glass"),
        "silica" | "fused silica" => (1.4585, 67.8, "fused silica"),
        "quartz" => (1.5443, 70.0, "quartz"),
        "sapphire" => (1.768, 72.2, "sapphire"),
        "diamond" => (2.417, 55.3, "diamond"),
        "zirconia" | "cubic zirconia" => (2.15, 33.0, "cubic zirconia"),
        "acrylic" | "plexiglass" | "lucite" => (1.491, 57.2, "acrylic"),
        "polycarbonate" => (1.586, 30.0, "polycarbonate"),
        "water" => (1.333, 55.7, "water"),
        "ice" => (1.309, 56.0, "ice"),
        _ => return None,
    };
    Some((Ior::from_abbe(n, v), label))
}

const DEFAULT_ALBEDO: f64 = 0.7;
const DEFAULT_GLOW: f64 = 4.0;

impl Appearance {
    /// Later values win, so details can refine an earlier description.
    pub fn merge(&mut self, o: &Appearance) {
        if o.surface.is_some() {
            self.surface = o.surface;
        }
        if o.color.is_some() {
            self.color = o.color;
            self.color_name.clone_from(&o.color_name);
        }
        self.roughness = o.roughness.or(self.roughness);
        self.ior = o.ior.or(self.ior);
        self.glow = o.glow.or(self.glow);
        self.kelvin = o.kelvin.or(self.kelvin);
        self.gas = o.gas.or(self.gas);
        self.checker |= o.checker;
    }

    pub fn resolved_surface(&self) -> Surface {
        if self.glow.is_some() {
            return Surface::Light;
        }
        match self.surface {
            Some(s) => s,
            None if self.roughness.is_some() => Surface::Glossy,
            None => Surface::Matte,
        }
    }

    fn albedo(&self) -> Spectrum {
        match self.color {
            Some([r, g, b]) => Spectrum::Rgb(r, g, b),
            None => Spectrum::Constant(DEFAULT_ALBEDO),
        }
    }

    pub fn to_material(&self) -> Material {
        match self.resolved_surface() {
            Surface::Matte if self.checker => {
                let [r, g, b] = self.color.unwrap_or([DEFAULT_ALBEDO; 3]);
                Material::Diffuse {
                    albedo: Texture::Checker {
                        a: Spectrum::Rgb(r, g, b),
                        b: Spectrum::Rgb(r * 0.35, g * 0.35, b * 0.35),
                        scale: 0.5,
                    },
                }
            }
            Surface::Matte => Material::Diffuse {
                albedo: self.albedo().into(),
            },
            Surface::Glossy => Material::Plastic {
                albedo: self.albedo(),
                ior: 1.5,
                roughness: self.roughness.unwrap_or(0.05),
            },
            Surface::Metal => Material::Metal {
                albedo: self
                    .color
                    .map_or(Spectrum::Constant(0.8), |[r, g, b]| Spectrum::Rgb(r, g, b)),
                roughness: self.roughness.unwrap_or(0.05),
            },
            Surface::Clear => Material::Dielectric {
                ior: self.ior.map_or(Ior::GLASS, |(i, _)| i),
                tint: self
                    .color
                    .map_or(Spectrum::Constant(1.0), |[r, g, b]| Spectrum::Rgb(r, g, b)),
            },
            Surface::Light => Material::Emissive {
                emission: match (self.kelvin, self.color, self.gas) {
                    (Some(kelvin), _, _) => Spectrum::Blackbody { kelvin },
                    // "Blue neon": the color wins over the gas's own lines.
                    (None, Some([r, g, b]), _) => Spectrum::Rgb(r, g, b),
                    (None, None, Some(gas)) => {
                        tracer_render::spectrum::gas(gas).unwrap_or(Spectrum::Constant(1.0))
                    }
                    (None, None, None) => Spectrum::Constant(1.0),
                },
                intensity: self.glow.unwrap_or(DEFAULT_GLOW),
            },
        }
    }

    /// Plain-language summary for the "what I understood" listing.
    pub fn describe(&self) -> String {
        let mut parts = Vec::new();
        if let Some(name) = &self.color_name {
            parts.push(name.clone());
        } else if self.color.is_some() {
            parts.push("custom color".into());
        }
        let surface = match self.resolved_surface() {
            Surface::Matte => "matte",
            Surface::Glossy => "glossy",
            Surface::Metal => "metal",
            Surface::Clear => "clear",
            Surface::Light => "glowing",
        };
        parts.push(surface.into());
        if let Some((_, name)) = self.ior {
            parts.push(format!("({name})"));
        }
        if let Some(r) = self.roughness {
            parts.push(format!("roughness {r:.2}"));
        }
        if let Some(g) = self.gas {
            parts.push(g.to_string());
        }
        if let Some(k) = self.kelvin {
            parts.push(format!("{k:.0}K"));
        }
        if let Some(g) = self.glow {
            parts.push(format!("glow {g}"));
        }
        if self.checker {
            parts.push("checkered".into());
        }
        parts.join(" ")
    }
}
