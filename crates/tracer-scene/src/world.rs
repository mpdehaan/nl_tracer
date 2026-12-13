//! The semantic scene: what the file means, before any rendering decisions.
//! M1 holds simple shapes; later milestones add composite concepts, relations,
//! figures and media here, never in the renderer.

use crate::appearance::Appearance;
use crate::color::Rgb;
use std::fmt::Write;
use tracer_render::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    Sphere,
    Box,
    /// Triangular prism lying along z.
    Prism,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entity {
    pub name: String,
    pub shape: ShapeKind,
    pub center: Vec3,
    /// Width, height, depth in meters (a sphere uses width as its diameter).
    pub size: Vec3,
    pub appearance: Appearance,
    /// Set when the thing is unknown and drawn as a stand-in.
    pub placeholder_for: Option<String>,
}

impl Entity {
    pub fn half_extent(&self) -> Vec3 {
        match self.shape {
            ShapeKind::Sphere => Vec3::splat(self.size.x / 2.0),
            _ => self.size * 0.5,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ground {
    pub height: f64,
    pub appearance: Appearance,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Sky {
    None,
    Gradient {
        name: String,
        horizon: Rgb,
        zenith: Rgb,
        brightness: f64,
    },
}

impl Sky {
    pub fn clear_day() -> Sky {
        Sky::Gradient {
            name: "clear day".into(),
            horizon: [0.95, 0.88, 0.8],
            zenith: [0.3, 0.5, 0.95],
            brightness: 1.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Point(Vec3),
    /// An object by name.
    Entity(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Focus {
    Distance(f64),
    On(Target),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CameraDesc {
    pub position: Option<Vec3>,
    pub look_at: Option<Target>,
    pub lens_mm: Option<f64>,
    pub f_stop: Option<f64>,
    pub focus: Option<Focus>,
    pub roll_deg: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub width: u32,
    pub height: u32,
    pub samples: u32,
    pub max_depth: u32,
    pub seed: u64,
    pub exposure: f64,
}

impl Default for Output {
    fn default() -> Self {
        Self {
            width: 960,
            height: 540,
            samples: 128,
            max_depth: 24,
            seed: 1,
            exposure: 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct World {
    /// Prose not yet interpreted: (where, text).
    pub prose: Vec<(String, String)>,
    pub entities: Vec<Entity>,
    pub ground: Option<Ground>,
    pub sky: Sky,
    pub camera: CameraDesc,
    pub output: Output,
}

impl Default for World {
    fn default() -> Self {
        Self {
            prose: Vec::new(),
            entities: Vec::new(),
            ground: None,
            sky: Sky::clear_day(),
            camera: CameraDesc::default(),
            output: Output::default(),
        }
    }
}

fn v(p: Vec3) -> String {
    format!("({:.2}, {:.2}, {:.2})", p.x, p.y, p.z)
}

fn target(t: &Target) -> String {
    match t {
        Target::Point(p) => v(*p),
        Target::Entity(n) => format!("\"{n}\""),
    }
}

impl World {
    /// Finds an object by name, ignoring case.
    pub fn entity(&self, name: &str) -> Option<&Entity> {
        self.entities
            .iter()
            .find(|e| e.name.eq_ignore_ascii_case(name))
    }

    /// "What I understood": a plain listing of the interpreted scene.
    pub fn describe(&self) -> String {
        let mut s = String::new();
        let _ = writeln!(s, "objects ({}):", self.entities.len());
        for e in &self.entities {
            let shape = match (e.shape, &e.placeholder_for) {
                (_, Some(noun)) => format!("placeholder box for \"{noun}\""),
                (ShapeKind::Sphere, _) => format!("sphere {:.2} m across", e.size.x),
                (ShapeKind::Box, _) => {
                    format!("box {:.2} × {:.2} × {:.2} m", e.size.x, e.size.y, e.size.z)
                }
                (ShapeKind::Prism, _) => format!(
                    "prism {:.2} × {:.2} × {:.2} m",
                    e.size.x, e.size.y, e.size.z
                ),
            };
            let _ = writeln!(
                s,
                "  - {}: {shape} at {}; {}",
                e.name,
                v(e.center),
                e.appearance.describe()
            );
        }
        match &self.ground {
            Some(g) => {
                let _ = writeln!(
                    s,
                    "ground: at height {:.2} m; {}",
                    g.height,
                    g.appearance.describe()
                );
            }
            None => s.push_str("ground: none\n"),
        }
        match &self.sky {
            Sky::None => s.push_str("sky: none (dark)\n"),
            Sky::Gradient {
                name, brightness, ..
            } => {
                let _ = writeln!(s, "sky: {name}, brightness {brightness}");
            }
        }
        let c = &self.camera;
        let mut cam = Vec::new();
        cam.push(
            c.position
                .map_or("position automatic".into(), |p| format!("at {}", v(p))),
        );
        cam.push(c.look_at.as_ref().map_or("aim automatic".into(), |t| {
            format!("looking at {}", target(t))
        }));
        cam.push(format!("{:.0} mm", c.lens_mm.unwrap_or(50.0)));
        cam.push(
            c.f_stop
                .map_or("everything in focus".into(), |f| format!("f/{f}")),
        );
        match &c.focus {
            Some(Focus::Distance(d)) => cam.push(format!("focused at {d:.2} m")),
            Some(Focus::On(t)) => cam.push(format!("focused on {}", target(t))),
            None => {}
        }
        if let Some(r) = c.roll_deg {
            cam.push(format!("rolled {r}°"));
        }
        let _ = writeln!(s, "camera: {}", cam.join(", "));
        let o = &self.output;
        let _ = writeln!(
            s,
            "render: {}×{}, {} samples, seed {}, exposure {:+}",
            o.width, o.height, o.samples, o.seed, o.exposure
        );
        s
    }
}
