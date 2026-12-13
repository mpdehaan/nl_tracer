//! The semantic scene: what the file means, before any rendering decisions.
//! Later milestones add concepts, relations, figures and media here, never in
//! the renderer.

use crate::appearance::Appearance;
use crate::color::Rgb;
use crate::relation::Placement;
use crate::solids::Solid;
use std::fmt::Write;
use tracer_render::{Mat3, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CombineOp {
    Union,
    Difference,
    Intersection,
    /// Union with smooth fillets.
    Blend,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    Sphere,
    Box,
    /// Rounded box; corner radius in meters.
    RoundedBox {
        corner: f64,
    },
    /// Vertical; diameter = width.
    Cylinder,
    /// Bottom diameter = width, `top` diameter (0 = pointed).
    Cone {
        top: f64,
    },
    /// Outer diameter = width; `tube` = thickness of the ring.
    Torus {
        tube: f64,
    },
    /// Pill: diameter = width, overall height = height.
    Capsule,
    /// Flat, facing up; diameter = width.
    Disc,
    Polyhedron(Solid),
    /// 4D cube projected to 3D, shown by its edges.
    Hypercube {
        angle: f64,
    },
    /// One shape from several, sharing one material.
    Combine {
        op: CombineOp,
        parts: Vec<Entity>,
        blend: f64,
    },
    /// Objects that move, turn and scale together, each with its own material.
    Group(Vec<Entity>),
    /// Bent tubes (neon lettering, outlines): polylines in the object's own
    /// frame, in meters, swept by a circle of `radius`.
    Tubes {
        label: String,
        strokes: Vec<Vec<Vec3>>,
        radius: f64,
    },
    /// A spotlight or flood light: a small housing and a beam `beam` degrees
    /// wide, aimed at `aim` (straight down when `None`).
    Spot {
        beam: f64,
        aim: Option<Target>,
    },
}

impl Form {
    pub fn label(&self) -> String {
        match self {
            Form::Sphere => "sphere".into(),
            Form::Box => "box".into(),
            Form::RoundedBox { .. } => "rounded box".into(),
            Form::Cylinder => "cylinder".into(),
            Form::Cone { top } if *top > 0.0 => "truncated cone".into(),
            Form::Cone { .. } => "cone".into(),
            Form::Torus { .. } => "torus".into(),
            Form::Capsule => "capsule".into(),
            Form::Disc => "disc".into(),
            Form::Polyhedron(s) => match s {
                Solid::Cube => "cube".into(),
                Solid::Tetrahedron => "tetrahedron".into(),
                Solid::Octahedron => "octahedron".into(),
                Solid::Dodecahedron => "dodecahedron".into(),
                Solid::Icosahedron => "icosahedron".into(),
                Solid::Pyramid { sides } => format!("{sides}-sided pyramid"),
                Solid::Prism { sides } => format!("{sides}-sided prism"),
            },
            Form::Hypercube { .. } => "hypercube".into(),
            Form::Combine { op, parts, .. } => {
                format!("{op:?} of {} shapes", parts.len()).to_lowercase()
            }
            Form::Group(c) => format!("group of {}", c.len()),
            Form::Tubes { label, .. } => label.clone(),
            Form::Spot { beam, .. } => format!("light with a {beam:.0}° beam"),
        }
    }

    pub fn has_corners(&self) -> bool {
        matches!(
            self,
            Form::Box | Form::Polyhedron(_) | Form::Hypercube { .. }
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Construction {
    Solid,
    /// A shell with walls this thick.
    Hollow {
        thickness: f64,
    },
    /// Only the edges (as rods).
    EdgesOnly,
}

/// Rods along a shape's edges.
#[derive(Clone, Debug, PartialEq)]
pub struct Edges {
    pub thickness: f64,
    /// Cycled over the edges; empty means the object's own material.
    pub materials: Vec<Appearance>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Orientation {
    /// Degrees; see `Mat3::yaw_pitch_roll`.
    Euler { yaw: f64, pitch: f64, roll: f64 },
    /// Degrees about world X, then Y, then Z.
    Axes(Vec3),
}

impl Default for Orientation {
    fn default() -> Self {
        Orientation::Euler {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
        }
    }
}

impl Orientation {
    /// The rotation, with yaw replaced when the object is turned to face something.
    pub fn matrix(&self, facing_yaw: Option<f64>) -> Mat3 {
        match *self {
            Orientation::Euler { yaw, pitch, roll } => {
                Mat3::yaw_pitch_roll(facing_yaw.unwrap_or(yaw), pitch, roll)
            }
            Orientation::Axes(a) => {
                facing_yaw.map_or(Mat3::IDENTITY, Mat3::rot_y) * Mat3::xyz_degrees(a)
            }
        }
    }

    pub fn is_identity(&self) -> bool {
        match *self {
            Orientation::Euler { yaw, pitch, roll } => yaw == 0.0 && pitch == 0.0 && roll == 0.0,
            Orientation::Axes(a) => a == Vec3::ZERO,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entity {
    pub name: String,
    pub form: Form,
    /// Position of the object's origin (its center), relative to its parent.
    pub center: Vec3,
    /// Width, height, depth in meters (for groups and combinations, unused).
    pub size: Vec3,
    pub scale: Vec3,
    pub orientation: Orientation,
    pub facing: Option<Target>,
    pub appearance: Appearance,
    pub construction: Construction,
    pub edges: Option<Edges>,
    /// Set when the thing is unknown and drawn as a stand-in.
    pub placeholder_for: Option<String>,
    /// What it rests on or stands beside, as said; `solve` places it from this.
    pub placement: Placement,
}

impl Entity {
    pub fn new(name: impl Into<String>, form: Form, size: Vec3) -> Entity {
        Entity {
            name: name.into(),
            form,
            center: Vec3::ZERO,
            size,
            scale: Vec3::splat(1.0),
            orientation: Orientation::default(),
            facing: None,
            appearance: Appearance::default(),
            construction: Construction::Solid,
            edges: None,
            placeholder_for: None,
            placement: Placement::default(),
        }
    }

    /// Rotation and scale (facing is applied later, when targets are known).
    pub fn linear(&self) -> Mat3 {
        self.orientation.matrix(None) * Mat3::scale(self.scale)
    }

    /// Bounds in the object's own frame, before rotation and scale.
    pub fn local_bounds(&self) -> (Vec3, Vec3) {
        let half = |h: Vec3| (-h, h);
        let s = self.size;
        match &self.form {
            Form::Sphere => half(Vec3::splat(s.x / 2.0)),
            Form::Cylinder | Form::Capsule => half(Vec3::new(s.x / 2.0, s.y / 2.0, s.x / 2.0)),
            Form::Cone { top } => {
                let r = s.x.max(*top) / 2.0;
                half(Vec3::new(r, s.y / 2.0, r))
            }
            Form::Torus { tube } => half(Vec3::new(s.x / 2.0, tube / 2.0, s.x / 2.0)),
            Form::Disc => half(Vec3::new(
                s.x / 2.0,
                0.0,
                if s.z > 0.0 { s.z } else { s.x } / 2.0,
            )),
            Form::Combine {
                op: CombineOp::Difference,
                parts,
                ..
            } => parts
                .first()
                .map_or((Vec3::ZERO, Vec3::ZERO), Entity::placed_bounds),
            Form::Tubes {
                strokes, radius, ..
            } => {
                let (lo, hi) = strokes.iter().flatten().fold(
                    (Vec3::splat(f64::INFINITY), Vec3::splat(f64::NEG_INFINITY)),
                    |(lo, hi), &p| (lo.min(p), hi.max(p)),
                );
                if lo.x > hi.x {
                    (Vec3::ZERO, Vec3::ZERO)
                } else {
                    (lo - Vec3::splat(*radius), hi + Vec3::splat(*radius))
                }
            }
            Form::Combine {
                parts: children, ..
            }
            | Form::Group(children) => children
                .iter()
                .map(Entity::placed_bounds)
                .reduce(|(a, b), (c, d)| (a.min(c), b.max(d)))
                .unwrap_or((Vec3::ZERO, Vec3::ZERO)),
            _ => half(s * 0.5),
        }
    }

    /// Bounds in the parent's frame: rotated, scaled and moved to `center`.
    pub fn placed_bounds(&self) -> (Vec3, Vec3) {
        let (lo, hi) = self.local_bounds();
        let m = self.linear();
        let mut out = (Vec3::splat(f64::INFINITY), Vec3::splat(f64::NEG_INFINITY));
        for i in 0..8 {
            let c = Vec3::new(
                if i & 1 == 0 { lo.x } else { hi.x },
                if i & 2 == 0 { lo.y } else { hi.y },
                if i & 4 == 0 { lo.z } else { hi.z },
            );
            let p = m * c + self.center;
            out = (out.0.min(p), out.1.max(p));
        }
        out
    }

    fn find(&self, name: &str) -> Option<&Entity> {
        if self.name.eq_ignore_ascii_case(name) {
            return Some(self);
        }
        match &self.form {
            Form::Group(children) => children.iter().find_map(|c| c.find(name)),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ground {
    pub height: f64,
    pub appearance: Appearance,
    /// Standing water over the whole ground: its depth in meters and look.
    pub flooded: Option<(f64, Appearance)>,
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
    /// A compass or camera-relative direction.
    Direction(Vec3),
    Camera,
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
    /// Firefly clamp for indirect light; 0 = off.
    pub clamp: f64,
    /// Edge-preserving noise filter after rendering.
    pub denoise: bool,
}

impl Default for Output {
    fn default() -> Self {
        Self {
            width: 1600,
            height: 900,
            samples: 128,
            max_depth: 24,
            seed: 1,
            exposure: 0.0,
            clamp: 0.0,
            denoise: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct World {
    /// Prose not yet interpreted: (where, text).
    /// Sentences of prose that were not understood: (where, text).
    pub prose: Vec<(String, String)>,
    /// What the prose said, in the structured form of `objects:`, `camera:` and
    /// `ground:` (one line each), for `tracer explain`.
    pub read_from_prose: Vec<String>,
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
            read_from_prose: Vec::new(),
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
        Target::Direction(d) => format!("direction {}", v(*d)),
        Target::Camera => "the camera".into(),
    }
}

fn describe_entity(e: &Entity, depth: usize, s: &mut String) {
    let pad = "  ".repeat(depth + 1);
    let dims = match &e.form {
        Form::Group(_) | Form::Combine { .. } => String::new(),
        Form::Sphere | Form::Disc => format!(" {:.2} m across", e.size.x),
        _ => format!(" {:.2} × {:.2} × {:.2} m", e.size.x, e.size.y, e.size.z),
    };
    let shape = match &e.placeholder_for {
        Some(noun) => format!("placeholder box for \"{noun}\""),
        None => e.form.label(),
    };
    let mut extra = Vec::new();
    match e.construction {
        Construction::Solid => {}
        Construction::Hollow { thickness } => extra.push(format!("hollow, walls {thickness:.3} m")),
        Construction::EdgesOnly => extra.push("edges only".into()),
    }
    if let Some(edges) = &e.edges {
        extra.push(format!(
            "{} edge materials, rods {:.3} m",
            edges.materials.len(),
            edges.thickness
        ));
    }
    if !e.orientation.is_identity() {
        extra.push(match e.orientation {
            Orientation::Euler { yaw, pitch, roll } => {
                format!("yaw {yaw}° pitch {pitch}° roll {roll}°")
            }
            Orientation::Axes(a) => format!("rotated {}°", v(a)),
        });
    }
    if let Some(t) = &e.facing {
        extra.push(format!("facing {}", target(t)));
    }
    if e.scale != Vec3::splat(1.0) {
        extra.push(format!("scaled {}", v(e.scale)));
    }
    let extra = if extra.is_empty() {
        String::new()
    } else {
        format!(" [{}]", extra.join(", "))
    };
    let _ = writeln!(
        s,
        "{pad}- {}: {shape}{dims} at {}{extra}; {}",
        e.name,
        v(e.center),
        e.appearance.describe()
    );
    if let Form::Group(children)
    | Form::Combine {
        parts: children, ..
    } = &e.form
    {
        for c in children {
            describe_entity(c, depth + 1, s);
        }
    }
}

impl World {
    /// Finds an object by name (case ignored), including inside groups.
    pub fn entity(&self, name: &str) -> Option<&Entity> {
        self.entities.iter().find_map(|e| e.find(name))
    }

    /// "What I understood": a plain listing of the interpreted scene.
    pub fn describe(&self) -> String {
        let mut s = String::new();
        let _ = writeln!(s, "objects ({}):", self.entities.len());
        for e in &self.entities {
            describe_entity(e, 0, &mut s);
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
