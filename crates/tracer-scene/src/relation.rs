//! Relations between objects: one placed beside another ("a cube to the right
//! of the grid"), as `right_of`, `left_of`, `in_front_of` and `behind`.

use crate::node::Node;
use crate::report::{Kind, Report};
use crate::units;
use crate::world::{CameraDesc, Entity, Target};
use tracer_render::Vec3;

/// Space left between two things beside each other when none is given.
const TYPICAL_GAP: f64 = 0.5;
/// Steps taken to move a thing clear of others it would cut into.
const CLEARING_STEPS: usize = 8;

/// Which side of another thing, as the camera sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Right,
    Left,
    Front,
    Behind,
}

impl Side {
    /// Each side's key and the word prose uses for it.
    const WORDS: [(Side, &'static str, &'static str); 4] = [
        (Side::Right, "right_of", "right"),
        (Side::Left, "left_of", "left"),
        (Side::Front, "in_front_of", "front"),
        (Side::Behind, "behind", "behind"),
    ];

    pub fn from_key(key: &str) -> Option<Side> {
        Self::WORDS.iter().find(|w| w.1 == key).map(|w| w.0)
    }

    pub fn key(self) -> &'static str {
        Self::WORDS.iter().find(|w| w.0 == self).map_or("", |w| w.1)
    }

    pub fn word(self) -> &'static str {
        Self::WORDS.iter().find(|w| w.0 == self).map_or("", |w| w.2)
    }

    fn direction(self, view: &View) -> Vec3 {
        match self {
            Side::Right => view.right,
            Side::Left => view.right * -1.0,
            Side::Front => view.front,
            Side::Behind => view.front * -1.0,
        }
    }
}

/// The camera's right and the direction toward it, level with the floor.
pub struct View {
    right: Vec3,
    front: Vec3,
}

impl Default for View {
    /// The default camera stands in front (+z) looking toward −z.
    fn default() -> Self {
        Self {
            right: Vec3::new(1.0, 0.0, 0.0),
            front: Vec3::new(0.0, 0.0, 1.0),
        }
    }
}

impl View {
    /// From a camera with a position; it looks at a point or else the origin.
    pub fn from_camera(camera: &CameraDesc) -> View {
        let Some(position) = camera.position else {
            return View::default();
        };
        let look = match &camera.look_at {
            Some(Target::Point(p)) => *p,
            _ => Vec3::ZERO,
        };
        let toward = Vec3::new(position.x - look.x, 0.0, position.z - look.z);
        if toward.length() < 1e-9 {
            return View::default();
        }
        let front = toward.normalized();
        View {
            right: Vec3::Y.cross(front),
            front,
        }
    }
}

/// One thing beside another: `right_of: grid` or `right_of: { object: grid, by: 1 m }`.
#[derive(Clone, Debug, PartialEq)]
pub struct Beside {
    pub side: Side,
    pub object: String,
    /// Space between the two, in meters.
    pub by: Option<f64>,
}

impl Beside {
    pub fn from_node(side: Side, value: &Node) -> Result<Beside, String> {
        let object = |n: &Node| n.as_str().map(|s| s.trim().to_string());
        match value {
            Node::Str(_) => Ok(Beside {
                side,
                object: object(value).unwrap_or_default(),
                by: None,
            }),
            _ => {
                let name = value
                    .get("object")
                    .and_then(object)
                    .ok_or("expected an object's name, or { object:, by: }")?;
                let by = value.get("by").map(units::parse_length).transpose()?;
                Ok(Beside {
                    side,
                    object: name,
                    by,
                })
            }
        }
    }
}

/// The bounds of the object named, or of every cell of the grid named
/// ("sphere" covers "sphere 1,1" … "sphere 5,5").
fn bounds_of(entities: &[Entity], skip: usize, name: &str) -> Option<(Vec3, Vec3)> {
    let is_cell = |n: &str| {
        n.len() > name.len()
            && n[..name.len()].eq_ignore_ascii_case(name)
            && n[name.len()..].starts_with(' ')
            && n[name.len() + 1..]
                .chars()
                .all(|c| c.is_ascii_digit() || c == ',')
    };
    entities
        .iter()
        .enumerate()
        .filter(|(j, e)| *j != skip && (e.name.eq_ignore_ascii_case(name) || is_cell(&e.name)))
        .map(|(_, e)| e.placed_bounds())
        .reduce(|(a, b), (c, d)| (a.min(c), b.max(d)))
}

/// How far a box reaches along `d` (its farthest point), and back (its nearest).
fn reach(lo: Vec3, hi: Vec3, d: Vec3) -> (f64, f64) {
    let pick = |k: f64, l: f64, h: f64| {
        if k >= 0.0 {
            (h * k, l * k)
        } else {
            (l * k, h * k)
        }
    };
    let (x, y, z) = (
        pick(d.x, lo.x, hi.x),
        pick(d.y, lo.y, hi.y),
        pick(d.z, lo.z, hi.z),
    );
    (x.0 + y.0 + z.0, x.1 + y.1 + z.1)
}

fn overlaps((a, b): (Vec3, Vec3), (c, d): (Vec3, Vec3)) -> bool {
    a.x < d.x && c.x < b.x && a.y < d.y && c.y < b.y && a.z < d.z && c.z < b.z
}

/// Where a thing goes relative to others: on top of one (`on: base`),
/// beside one (`right_of: hood`), or both.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Placement {
    pub on: Option<String>,
    pub beside: Option<Beside>,
}

impl Placement {
    pub fn is_given(&self) -> bool {
        self.on.is_some() || self.beside.is_some()
    }
}

/// Puts `entities[i]` where its placement says. On something, it rests on
/// that thing's top, centered on it; beside something, it is centered on
/// that thing across the side and `by:` apart, then moved farther the same
/// way until it cuts into nothing else (to the right of a grid's middle
/// sphere means past the grid's right edge). With both, `on` gives the
/// height and `beside` the rest.
pub fn place(
    entities: &mut [Entity],
    i: usize,
    placement: &Placement,
    (view, floor): (&View, f64),
    at: &str,
    r: &mut Report,
) {
    let mut probe = entities[i].clone();
    probe.center = Vec3::ZERO;
    let (own_lo, own_hi) = probe.placed_bounds();
    let support = placement.on.as_ref().and_then(|name| {
        let found = bounds_of(entities, i, name);
        if found.is_none() {
            r.push(
                Kind::Unknown,
                format!("{at}.on"),
                format!("no object named '{name}' to rest on"),
            );
        }
        found
    });
    let mut center = support.map_or(entities[i].center, |(lo, hi)| (lo + hi) * 0.5);
    if let Some(beside) = &placement.beside {
        let here = format!("{at}.{}", beside.side.key());
        let Some((lo, hi)) = bounds_of(entities, i, &beside.object) else {
            r.push(
                Kind::Unknown,
                here,
                format!(
                    "no object named '{}' to be {} of",
                    beside.object,
                    beside.side.word()
                ),
            );
            return;
        };
        let gap = beside.by.unwrap_or_else(|| {
            r.push(
                Kind::Invented,
                format!("{here}.by"),
                format!("{TYPICAL_GAP} m apart"),
            );
            TYPICAL_GAP
        });
        let d = beside.side.direction(view);
        let (_, own_back) = reach(own_lo, own_hi, d);
        let middle = (lo + hi) * 0.5;
        let (target_far, _) = reach(lo, hi, d);
        center = middle - d * middle.dot(d) + d * (target_far + gap - own_back);
        center.y = support.map_or(floor, |(_, hi)| hi.y) - own_lo.y;
        for _ in 0..CLEARING_STEPS {
            let mine = (own_lo + center, own_hi + center);
            let push = entities
                .iter()
                .enumerate()
                .filter(|(j, e)| *j != i && overlaps(mine, e.placed_bounds()))
                .map(|(_, e)| {
                    let (b_lo, b_hi) = e.placed_bounds();
                    reach(b_lo, b_hi, d).0 + gap - (center.dot(d) + own_back)
                })
                .fold(0.0, f64::max);
            if push <= 0.0 {
                break;
            }
            center += d * push;
        }
    }
    center.y = support.map_or(floor, |(_, hi)| hi.y) - own_lo.y;
    entities[i].center = center;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loaded(src: &str) -> Vec<Entity> {
        let (w, r) = crate::load(src, None).unwrap();
        assert!(!r.has_errors(), "{r}");
        w.entities
    }

    fn named<'a>(es: &'a [Entity], name: &str) -> &'a Entity {
        es.iter().find(|e| e.name == name).unwrap()
    }

    #[test]
    fn a_thing_to_the_right_of_another_sits_past_its_right_side() {
        let es = loaded(
            "objects:\n  - name: ball\n    is: sphere\n    size: 1\n    at: [0, 0]\n  \
             - name: cube\n    is: cube\n    size: 1\n    right_of: { object: ball, by: 2 m }\n",
        );
        let cube = named(&es, "cube");
        // Ball's right edge at x = 0.5, 2 m gap, the cube's half width 0.5.
        assert!((cube.center.x - 3.0).abs() < 1e-9, "{:?}", cube.center);
        assert!((cube.center.z).abs() < 1e-9);
        assert!((cube.center.y - 0.5).abs() < 1e-9, "rests on the floor");
    }

    #[test]
    fn beside_a_grid_cell_means_clear_of_the_whole_grid() {
        let es = loaded(
            "objects:\n  - name: sphere\n    grid: { rows: 3, columns: 3, spacing: 1 m }\n    of: sphere\n    size: 0.4\n  \
             - name: cube\n    is: cube\n    size: 0.4\n    right_of: { object: \"sphere 2,2\", by: 0.5 m }\n",
        );
        let cube = named(&es, "cube");
        // Past the last column (its right edge at x = 1.2), not inside the grid.
        assert!((cube.center.x - 1.9).abs() < 1e-9, "{:?}", cube.center);
        assert!(cube.center.z.abs() < 1e-9, "level with the middle row");
    }

    #[test]
    fn sides_follow_the_camera() {
        // A camera on the right (+x) looking at the origin: its right is −z.
        let es = loaded(
            "camera: { position: [8, 2, 0], look_at: [0, 0, 0] }\nobjects:\n  - name: ball\n    is: sphere\n    size: 1\n    at: [0, 0]\n  \
             - name: cube\n    is: cube\n    size: 1\n    right_of: { object: ball, by: 1 m }\n",
        );
        let cube = named(&es, "cube");
        assert!((cube.center.z + 2.0).abs() < 1e-9, "{:?}", cube.center);
    }

    #[test]
    fn a_thing_on_another_rests_on_its_top() {
        let es = loaded(
            "objects:\n  - name: base\n    is: box\n    size: [2, 0.5, 1]\n    at: [1, 0]\n  \
             - name: cube\n    is: cube\n    size: 0.4\n    on: base\n  \
             - name: hood\n    is: box\n    size: 0.2\n    on: base\n    right_of: { object: cube, by: 0 }\n",
        );
        let cube = named(&es, "cube");
        assert!((cube.center.y - 0.7).abs() < 1e-9, "{:?}", cube.center);
        assert!((cube.center.x - 1.0).abs() < 1e-9, "centered on the base");
        let hood = named(&es, "hood");
        assert!(
            (hood.center.y - 0.6).abs() < 1e-9,
            "on the base, not the floor: {:?}",
            hood.center
        );
        assert!(
            (hood.center.x - 1.3).abs() < 1e-9,
            "right of the cube: {:?}",
            hood.center
        );
    }

    #[test]
    fn an_unknown_neighbor_is_reported() {
        let (_, r) = crate::load(
            "objects:\n  - name: cube\n    is: cube\n    left_of: teapot\n",
            None,
        )
        .unwrap();
        assert!(
            r.entries.iter().any(|e| e.message.contains("teapot")),
            "{r}"
        );
    }
}
