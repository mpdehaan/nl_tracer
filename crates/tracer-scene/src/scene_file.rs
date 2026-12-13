//! A scene file as Rust data: what code and tests build instead of writing
//! YAML text, and what `to_node` turns into the exact keys a person would
//! write. Fields are the canonical keys; synonyms are for people only.

use crate::Understanding;
use crate::node::Node;
use crate::relation::{Beside, Placement, Region, Side, Support};

#[derive(Clone, Debug, Default)]
pub struct SceneFile {
    /// Prose describing the scene (`scene:`).
    pub scene: Option<String>,
    pub objects: Vec<Object>,
    pub camera: Option<Camera>,
    pub understanding: Option<Understanding>,
}

impl SceneFile {
    pub fn new(objects: Vec<Object>) -> SceneFile {
        SceneFile {
            objects,
            ..SceneFile::default()
        }
    }

    pub fn from_prose(text: &str) -> SceneFile {
        SceneFile {
            scene: Some(text.to_string()),
            ..SceneFile::default()
        }
    }

    pub fn camera(mut self, camera: Camera) -> SceneFile {
        self.camera = Some(camera);
        self
    }

    pub fn understanding(mut self, understanding: Understanding) -> SceneFile {
        self.understanding = Some(understanding);
        self
    }

    pub fn to_node(&self) -> Node {
        let mut keys = Vec::new();
        if let Some(text) = &self.scene {
            keys.push(("scene".into(), Node::Str(text.clone())));
        }
        if !self.objects.is_empty() {
            keys.push((
                "objects".into(),
                Node::List(self.objects.iter().map(Object::to_node).collect()),
            ));
        }
        if let Some(camera) = &self.camera {
            keys.push(("camera".into(), camera.to_node()));
        }
        if let Some(u) = self.understanding {
            keys.push((
                "render".into(),
                Node::Map(vec![("understanding".into(), Node::Str(u.label().into()))]),
            ));
        }
        Node::Map(keys)
    }

    /// The scene as a YAML file.
    pub fn to_yaml(&self) -> String {
        self.to_node().to_yaml()
    }
}

/// A size: across (a sphere's diameter, a cube's side) or width, height, depth.
#[derive(Clone, Copy, Debug)]
pub enum Size {
    Across(f64),
    Box(f64, f64, f64),
}

/// A position: on the floor at (x, z), or a point (x, y, z).
#[derive(Clone, Copy, Debug)]
pub enum At {
    Floor(f64, f64),
    Point(f64, f64, f64),
}

/// A grid of copies (`grid: { rows, columns, spacing }`).
#[derive(Clone, Copy, Debug)]
pub struct Grid {
    pub rows: usize,
    pub columns: usize,
    /// Meters between neighboring centers.
    pub spacing: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Object {
    pub name: Option<String>,
    pub is: Option<String>,
    pub size: Option<Size>,
    pub at: Option<At>,
    pub placement: Placement,
    pub parts: Vec<Object>,
    pub grid: Option<Grid>,
    /// What a grid is made of.
    pub of: Option<String>,
}

impl Object {
    /// A thing named `name` that is what `is` describes ("a red cube").
    pub fn new(name: &str, is: &str) -> Object {
        Object {
            name: Some(name.into()),
            is: Some(is.into()),
            ..Object::default()
        }
    }

    /// A group of parts.
    pub fn group(name: &str, parts: Vec<Object>) -> Object {
        Object {
            name: Some(name.into()),
            parts,
            ..Object::default()
        }
    }

    /// A grid of `of` (such as "sphere").
    pub fn grid(name: &str, grid: Grid, of: &str) -> Object {
        Object {
            name: Some(name.into()),
            grid: Some(grid),
            of: Some(of.into()),
            ..Object::default()
        }
    }

    pub fn across(mut self, meters: f64) -> Object {
        self.size = Some(Size::Across(meters));
        self
    }

    pub fn sized(mut self, width: f64, height: f64, depth: f64) -> Object {
        self.size = Some(Size::Box(width, height, depth));
        self
    }

    /// On the floor at (x, z).
    pub fn at(mut self, x: f64, z: f64) -> Object {
        self.at = Some(At::Floor(x, z));
        self
    }

    pub fn on(self, object: &str) -> Object {
        self.on_all(&[object])
    }

    pub fn on_all(mut self, objects: &[&str]) -> Object {
        self.placement.on = Some(Support {
            objects: objects.iter().map(|o| o.to_string()).collect(),
            at: Region::default(),
        });
        self
    }

    /// On `object`, at a place on its top named by `region` ("front", "right third").
    pub fn on_at(mut self, object: &str, region: &str) -> Object {
        self.placement.on = Some(Support {
            objects: vec![object.into()],
            at: Region::from_word(region).unwrap_or_default(),
        });
        self
    }

    /// Beside `object` on `side`, `by` meters apart (or the typical gap).
    pub fn beside(mut self, side: Side, object: &str, by: Option<f64>) -> Object {
        self.placement.beside = Some(Beside {
            side,
            object: object.into(),
            by,
        });
        self
    }

    pub fn to_node(&self) -> Node {
        let num = |v: f64| Node::Num(v);
        let mut keys: Vec<(String, Node)> = Vec::new();
        let mut put = |k: &str, v: Node| keys.push((k.into(), v));
        if let Some(name) = &self.name {
            put("name", Node::Str(name.clone()));
        }
        if let Some(is) = &self.is {
            put("is", Node::Str(is.clone()));
        }
        if let Some(grid) = self.grid {
            put(
                "grid",
                Node::Map(vec![
                    ("rows".into(), num(grid.rows as f64)),
                    ("columns".into(), num(grid.columns as f64)),
                    ("spacing".into(), num(grid.spacing)),
                ]),
            );
        }
        if let Some(of) = &self.of {
            put("of", Node::Str(of.clone()));
        }
        match self.size {
            Some(Size::Across(m)) => put("size", num(m)),
            Some(Size::Box(w, h, d)) => put("size", Node::List(vec![num(w), num(h), num(d)])),
            None => {}
        }
        match self.at {
            Some(At::Floor(x, z)) => put("at", Node::List(vec![num(x), num(z)])),
            Some(At::Point(x, y, z)) => put("at", Node::List(vec![num(x), num(y), num(z)])),
            None => {}
        }
        if let Some(on) = &self.placement.on {
            put("on", on.to_node());
        }
        if let Some(b) = &self.placement.beside {
            put(b.side.key(), b.to_node());
        }
        if !self.parts.is_empty() {
            put(
                "parts",
                Node::List(self.parts.iter().map(Object::to_node).collect()),
            );
        }
        Node::Map(keys)
    }
}

/// Where the camera stands and the point it looks at.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub position: [f64; 3],
    pub look_at: [f64; 3],
}

impl Camera {
    fn to_node(self) -> Node {
        let point = |p: [f64; 3]| Node::List(p.iter().map(|&v| Node::Num(v)).collect());
        Node::Map(vec![
            ("position".into(), point(self.position)),
            ("look_at".into(), point(self.look_at)),
        ])
    }
}
