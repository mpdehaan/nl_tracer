//! Relations between objects: one resting on others (`on: base`, `on: [front
//! cradle, back cradle]`, `on: { object: base, at: front }`) or placed beside
//! another (`right_of`, `left_of`, `in_front_of`, `behind`). Each thing keeps
//! its relations; `solve` places things from them.

use crate::node::Node;
use crate::report::{Kind, Report};
use crate::units;
use crate::world::{CameraDesc, Entity, Target};
use tracer_render::Vec3;

/// Space left between loose things beside each other, as a share of the
/// narrower one's width along the side.
const GAP_PER_WIDTH: f64 = 0.25;
/// Steps taken to move a thing clear of others it would cut into.
const CLEARING_STEPS: usize = 8;
/// Where a third's middle sits, as a share of the way from the middle to the edge.
const THIRD: f64 = 2.0 / 3.0;

/// Which side of another thing, as the camera (or the group's own front) sees it.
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
#[derive(Clone, Copy, Debug)]
pub struct View {
    right: Vec3,
    front: Vec3,
}

impl Default for View {
    /// The default camera stands in front (+z) looking toward −z; it is also
    /// every group's own front.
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

/// Whether things are a scene's own or the parts of one thing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Nesting {
    Scene,
    Parts,
}

/// What placing things depends on besides the things: which way is right and
/// front, the floor's height, and whether they are parts of one thing.
#[derive(Clone, Copy, Debug)]
pub struct Context {
    pub view: View,
    pub floor: f64,
    pub nesting: Nesting,
}

impl Context {
    /// Parts of a group or a combination: the group's own front, its own floor.
    pub fn parts() -> Context {
        Context {
            view: View::default(),
            floor: 0.0,
            nesting: Nesting::Parts,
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

fn object_name(n: &Node) -> Option<String> {
    n.as_str().map(|s| s.trim().to_string())
}

impl Beside {
    pub fn from_node(side: Side, value: &Node) -> Result<Beside, String> {
        match value {
            Node::Str(_) => Ok(Beside {
                side,
                object: object_name(value).unwrap_or_default(),
                by: None,
            }),
            _ => {
                let name = value
                    .get("object")
                    .and_then(object_name)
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

    /// The value of its side's key, as `from_node` reads it back.
    pub fn to_node(&self) -> Node {
        match self.by {
            None => Node::Str(self.object.clone()),
            Some(by) => Node::map([("object", self.object.as_str().into()), ("by", by.into())]),
        }
    }
}

/// Where along one direction a thing sits on a support's top.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Spot {
    #[default]
    Middle,
    /// Flush with the edge on this side (+1 toward the direction, −1 away).
    Edge(f64),
    /// Centered on the third on this side.
    Third(f64),
}

/// Where on a support's top a thing sits: across (left and right) and in depth
/// (front and back), as the camera or the group's own front sees it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Region {
    across: Spot,
    depth: Spot,
}

impl Region {
    const fn new(across: Spot, depth: Spot) -> Region {
        Region { across, depth }
    }

    /// Each region's word, as `at:` takes it.
    const WORDS: [(&'static str, Region); 14] = [
        ("middle", Region::new(Spot::Middle, Spot::Middle)),
        ("center", Region::new(Spot::Middle, Spot::Middle)),
        ("front", Region::new(Spot::Middle, Spot::Edge(1.0))),
        ("back", Region::new(Spot::Middle, Spot::Edge(-1.0))),
        ("left", Region::new(Spot::Edge(-1.0), Spot::Middle)),
        ("right", Region::new(Spot::Edge(1.0), Spot::Middle)),
        ("front left", Region::new(Spot::Edge(-1.0), Spot::Edge(1.0))),
        ("front right", Region::new(Spot::Edge(1.0), Spot::Edge(1.0))),
        ("back left", Region::new(Spot::Edge(-1.0), Spot::Edge(-1.0))),
        ("back right", Region::new(Spot::Edge(1.0), Spot::Edge(-1.0))),
        ("front third", Region::new(Spot::Middle, Spot::Third(1.0))),
        ("back third", Region::new(Spot::Middle, Spot::Third(-1.0))),
        ("left third", Region::new(Spot::Third(-1.0), Spot::Middle)),
        ("right third", Region::new(Spot::Third(1.0), Spot::Middle)),
    ];

    pub fn from_word(word: &str) -> Option<Region> {
        let word = word.trim().to_lowercase();
        Self::WORDS.iter().find(|w| w.0 == word).map(|w| w.1)
    }

    pub fn words() -> impl Iterator<Item = &'static str> {
        Self::WORDS.iter().map(|w| w.0)
    }

    /// The first word for this region ("middle" for the middle).
    pub fn word(self) -> &'static str {
        Self::WORDS
            .iter()
            .find(|w| w.1 == self)
            .map_or("middle", |w| w.0)
    }
}

/// What a thing rests on: one or more things, and where on their tops.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Support {
    pub objects: Vec<String>,
    pub at: Region,
}

impl Support {
    /// `on: base`, `on: [front cradle, back cradle]` or `on: { object: base, at: front }`.
    pub fn from_node(value: &Node) -> Result<Support, String> {
        let names = |n: &Node| -> Result<Vec<String>, String> {
            match n {
                Node::List(items) => items
                    .iter()
                    .map(|i| object_name(i).ok_or_else(|| "expected an object's name".to_string()))
                    .collect(),
                _ => object_name(n).map(|s| vec![s]).ok_or_else(|| {
                    "expected an object's name, a list of names, or { object:, at: }".into()
                }),
            }
        };
        let Some(object) = value.get("object") else {
            return Ok(Support {
                objects: names(value)?,
                at: Region::default(),
            });
        };
        let at = match value.get("at") {
            None => Region::default(),
            Some(n) => {
                let word = n.as_str().unwrap_or_default();
                Region::from_word(word).ok_or_else(|| {
                    format!(
                        "'{word}' is not a place on a top; one of: {}",
                        Region::words().collect::<Vec<_>>().join(", ")
                    )
                })?
            }
        };
        Ok(Support {
            objects: names(object)?,
            at,
        })
    }

    /// The shortest form `from_node` reads back.
    pub fn to_node(&self) -> Node {
        let objects = match self.objects.as_slice() {
            [one] => Node::Str(one.clone()),
            many => Node::List(many.iter().cloned().map(Node::Str).collect()),
        };
        if self.at == Region::default() {
            return objects;
        }
        Node::map([("object", objects), ("at", self.at.word().into())])
    }
}

/// Where a thing goes relative to others: on top of some (`on: base`),
/// beside one (`right_of: hood`), or both.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Placement {
    pub on: Option<Support>,
    pub beside: Option<Beside>,
}

impl Placement {
    pub fn is_given(&self) -> bool {
        self.on.is_some() || self.beside.is_some()
    }

    /// The names of the things this placement depends on.
    pub fn neighbors(&self) -> impl Iterator<Item = &str> {
        let on = self.on.iter().flat_map(|s| s.objects.iter());
        on.chain(self.beside.iter().map(|b| &b.object))
            .map(String::as_str)
    }
}

/// Whether `e` answers to `name`: its own name, or a cell of the grid named
/// ("sphere" covers "sphere[1,1]" … "sphere[5,5]").
pub fn answers_to(e: &Entity, name: &str) -> bool {
    let n = &e.name;
    n.eq_ignore_ascii_case(name)
        || n.get(..name.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(name))
            && n[name.len()..]
                .strip_prefix('[')
                .and_then(|cell| cell.strip_suffix(']'))
                .is_some_and(|cell| cell.chars().all(|c| c.is_ascii_digit() || c == ','))
}

/// The bounds of every placed thing answering to `name`, other than `skip`.
fn bounds_of(
    entities: &[Entity],
    placed: &[bool],
    skip: usize,
    name: &str,
) -> Option<(Vec3, Vec3)> {
    entities
        .iter()
        .enumerate()
        .filter(|(j, e)| *j != skip && placed[*j] && answers_to(e, name))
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

/// How far two things may share space and still only touch (rounding).
const TOUCH: f64 = 1e-6;

fn overlaps((a, b): (Vec3, Vec3), (c, d): (Vec3, Vec3)) -> bool {
    let cuts = |l1: f64, h1: f64, l2: f64, h2: f64| l1 < h2 - TOUCH && l2 < h1 - TOUCH;
    cuts(a.x, b.x, c.x, d.x) && cuts(a.y, b.y, c.y, d.y) && cuts(a.z, b.z, c.z, d.z)
}

/// Moves `center` along `d` so a box `(own_lo, own_hi)` there sits at `spot`
/// within the support `(lo, hi)`.
fn set_spot(
    center: Vec3,
    spot: Spot,
    d: Vec3,
    (lo, hi): (Vec3, Vec3),
    (own_lo, own_hi): (Vec3, Vec3),
) -> Vec3 {
    let middle = ((lo + hi) * 0.5).dot(d);
    let along = match spot {
        Spot::Middle => middle,
        Spot::Edge(sign) => {
            let d = d * sign;
            sign * (reach(lo, hi, d).0 - reach(own_lo, own_hi, d).0)
        }
        Spot::Third(sign) => middle + sign * (reach(lo, hi, d * sign).0 - sign * middle) * THIRD,
    };
    center - d * center.dot(d) + d * along
}

/// Puts `entities[i]` where its placement says, among the things already
/// `placed`. On things, it rests on their tops (the highest), at the region
/// given; beside something, it is centered on that thing across the side and
/// `by:` apart. Then it is moved the same way (or to the right, with no side)
/// until it cuts into nothing placed: to the right of a grid's middle sphere
/// means past the grid's right edge. With both, `on` gives the height and
/// `beside` the rest.
pub fn place(
    entities: &mut [Entity],
    placed: &[bool],
    i: usize,
    ctx: &Context,
    at: &str,
    r: &mut Report,
) {
    rest_like_neighbor(entities, i, at, r);
    let placement = entities[i].placement.clone();
    let mut probe = entities[i].clone();
    probe.center = Vec3::ZERO;
    let own = probe.placed_bounds();
    let supports: Vec<(Vec3, Vec3)> = placement
        .on
        .iter()
        .flat_map(|s| s.objects.iter())
        .filter_map(|name| {
            let found = bounds_of(entities, placed, i, name);
            if found.is_none() {
                r.push(
                    Kind::Unknown,
                    format!("{at}.on"),
                    format!("no object named '{name}' to rest on"),
                );
            }
            found
        })
        .collect();
    let support = supports
        .iter()
        .copied()
        .reduce(|(a, b), (c, d)| (a.min(c), b.max(d)));
    let mut center = entities[i].center;
    if let (Some(bounds), Some(on)) = (support, &placement.on) {
        center = set_spot(center, on.at.across, ctx.view.right, bounds, own);
        center = set_spot(center, on.at.depth, ctx.view.front, bounds, own);
    }
    let mut clearing = (ctx.view.right, 0.0, false);
    if let Some(beside) = &placement.beside {
        let here = format!("{at}.{}", beside.side.key());
        let Some((lo, hi)) = bounds_of(entities, placed, i, &beside.object) else {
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
        let d = beside.side.direction(&ctx.view);
        let gap = beside
            .by
            .unwrap_or_else(|| typical_gap(entities, i, beside, (own, (lo, hi)), ctx, &here, r));
        let (_, own_back) = reach(own.0, own.1, d);
        let middle = (lo + hi) * 0.5;
        let (target_far, _) = reach(lo, hi, d);
        center = middle - d * middle.dot(d) + d * (target_far + gap - own_back);
        clearing = (d, gap, true);
    }
    center.y = support.map_or(ctx.floor, |(_, hi)| hi.y) - own.0.y;
    let (d, gap, beside) = clearing;
    let start = center;
    for _ in 0..CLEARING_STEPS {
        let mine = (own.0 + center, own.1 + center);
        let (_, own_back) = reach(own.0, own.1, d);
        let push = entities
            .iter()
            .enumerate()
            .filter(|(j, e)| *j != i && placed[*j] && overlaps(mine, e.placed_bounds()))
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
    if !beside && (center - start).length() > 1e-9 {
        r.push(
            Kind::Invented,
            at,
            "moved to the right, clear of what it would cut into",
        );
    }
    entities[i].center = center;
}

/// A thing beside another, with nothing said about what it rests on, rests
/// on what its neighbor rests on: "a yellow cube on the blue block, and
/// behind it a white cube" puts both on the block.
fn rest_like_neighbor(entities: &mut [Entity], i: usize, at: &str, r: &mut Report) {
    let placement = &entities[i].placement;
    let Some(beside) = placement.beside.as_ref().filter(|_| placement.on.is_none()) else {
        return;
    };
    let Some(support) = entities
        .iter()
        .find(|e| answers_to(e, &beside.object))
        .and_then(|e| e.placement.on.as_ref())
    else {
        return;
    };
    let objects = support.objects.clone();
    r.push(
        Kind::Invented,
        format!("{at}.on"),
        format!(
            "rests on {}, as '{}' beside it does",
            objects.join(" and "),
            beside.object
        ),
    );
    entities[i].placement.on = Some(Support {
        objects,
        at: Region::default(),
    });
}

/// The space between a thing and the one it is beside when none is given:
/// none for the parts of one thing or things resting on the same support;
/// otherwise a share of the narrower one's width.
fn typical_gap(
    entities: &[Entity],
    i: usize,
    beside: &Beside,
    (own, other): ((Vec3, Vec3), (Vec3, Vec3)),
    ctx: &Context,
    here: &str,
    r: &mut Report,
) -> f64 {
    let own_support = entities[i].placement.on.as_ref().map(|s| &s.objects);
    let same_support = own_support.is_some()
        && entities
            .iter()
            .find(|e| answers_to(e, &beside.object))
            .is_some_and(|e| e.placement.on.as_ref().map(|s| &s.objects) == own_support);
    let (gap, why) = if ctx.nesting == Nesting::Parts {
        (0.0, "touching, as parts of one thing".to_string())
    } else if same_support {
        (0.0, "touching, as both rest on the same thing".to_string())
    } else {
        let d = beside.side.direction(&ctx.view);
        let width = |(lo, hi): (Vec3, Vec3)| {
            let (far, near) = reach(lo, hi, d);
            far - near
        };
        let gap = GAP_PER_WIDTH * width(own).min(width(other));
        (gap, format!("{} m apart", (gap * 1000.0).round() / 1000.0))
    };
    r.push(Kind::Invented, format!("{here}.by"), why);
    gap
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene_file::{Camera, Grid, Look, Object, SceneFile};
    use crate::world::Form;

    fn load(scene: SceneFile) -> (Vec<Entity>, Report) {
        let (w, r) = crate::load(&scene.to_yaml()).unwrap();
        (w.entities, r)
    }

    fn loaded(objects: Vec<Object>) -> Vec<Entity> {
        let (es, r) = load(SceneFile::new(objects));
        assert!(!r.has_errors(), "{r}");
        es
    }

    fn center(es: &[Entity], name: &str) -> Vec3 {
        es.iter().find(|e| e.name == name).unwrap().center
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn a_thing_to_the_right_of_another_sits_past_its_right_side() {
        let es = loaded(vec![
            Object::new("ball", "sphere").across(1.0).at(0.0, 0.0),
            Object::new("cube", "cube")
                .across(1.0)
                .beside(Side::Right, "ball", Some(2.0)),
        ]);
        // Ball's right edge at x = 0.5, 2 m gap, the cube's half width 0.5.
        let cube = center(&es, "cube");
        assert!(near(cube.x, 3.0) && near(cube.z, 0.0), "{cube:?}");
        assert!(near(cube.y, 0.5), "rests on the floor");
    }

    #[test]
    fn a_thing_beside_one_on_a_block_rests_on_the_block_too() {
        let (es, r) = load(SceneFile::new(vec![
            Object::new("base", "box").sized(2.0, 0.5, 1.0).at(0.0, 0.0),
            Object::new("yellow", "cube").across(0.4).on("base"),
            Object::new("white", "cube")
                .across(0.4)
                .beside(Side::Behind, "yellow", None),
        ]));
        let white = center(&es, "white");
        assert!(
            near(white.y, 0.7),
            "on the base's top, not the floor: {white:?}"
        );
        assert!(
            r.entries
                .iter()
                .any(|e| e.kind == Kind::Invented && e.message.contains("rests on base")),
            "{r}"
        );
    }

    #[test]
    fn beside_a_grid_cell_means_clear_of_the_whole_grid() {
        let grid = Grid {
            rows: 3,
            columns: 3,
            spacing: Some(1.0),
        };
        let es = loaded(vec![
            Object::grid("sphere", grid, "sphere").across(0.4),
            Object::new("cube", "cube")
                .across(0.4)
                .beside(Side::Right, "sphere[2,2]", Some(0.5)),
        ]);
        // Past the last column (its right edge at x = 1.2), not inside the grid.
        let cube = center(&es, "cube");
        assert!(near(cube.x, 1.9), "{cube:?}");
        assert!(near(cube.z, 0.0), "level with the middle row");
    }

    #[test]
    fn sides_follow_the_camera() {
        // A camera on the right (+x) looking at the origin: its right is −z.
        let scene = SceneFile::new(vec![
            Object::new("ball", "sphere").across(1.0).at(0.0, 0.0),
            Object::new("cube", "cube")
                .across(1.0)
                .beside(Side::Right, "ball", Some(1.0)),
        ])
        .camera(Camera {
            position: Some([8.0, 2.0, 0.0]),
            look_at: Some(Look::Point([0.0, 0.0, 0.0])),
        });
        let (es, _) = load(scene);
        assert!(
            near(center(&es, "cube").z, -2.0),
            "{:?}",
            center(&es, "cube")
        );
    }

    #[test]
    fn a_thing_on_another_rests_on_its_top() {
        let es = loaded(vec![
            Object::new("base", "box").sized(2.0, 0.5, 1.0).at(1.0, 0.0),
            Object::new("cube", "cube").across(0.4).on("base"),
            Object::new("hood", "box").across(0.2).on("base").beside(
                Side::Right,
                "cube",
                Some(0.0),
            ),
        ]);
        let cube = center(&es, "cube");
        assert!(near(cube.y, 0.7), "{cube:?}");
        assert!(near(cube.x, 1.0), "centered on the base");
        let hood = center(&es, "hood");
        assert!(near(hood.y, 0.6), "on the base, not the floor: {hood:?}");
        assert!(near(hood.x, 1.3), "right of the cube: {hood:?}");
    }

    #[test]
    fn a_region_puts_a_thing_flush_with_that_edge_of_the_top() {
        let es = loaded(vec![
            Object::new("base", "box").sized(0.2, 0.2, 0.4).at(0.0, 0.0),
            Object::new("front cube", "cube")
                .across(0.2)
                .on_at("base", "front"),
            Object::new("back cube", "cube")
                .across(0.2)
                .on_at("base", "back"),
        ]);
        let front = center(&es, "front cube");
        assert!(
            near(front.z, 0.1) && near(front.y, 0.3) && near(front.x, 0.0),
            "{front:?}"
        );
        assert!(near(center(&es, "back cube").z, -0.1));
    }

    #[test]
    fn a_third_is_centered_on_that_third_of_the_top() {
        let es = loaded(vec![
            Object::new("base", "box").sized(3.0, 0.5, 1.0).at(0.0, 0.0),
            Object::new("lamp", "cube")
                .across(0.2)
                .on_at("base", "right third"),
        ]);
        assert!(near(center(&es, "lamp").x, 1.0));
    }

    #[test]
    fn a_thing_on_several_rests_across_them_on_the_highest() {
        let es = loaded(vec![
            Object::new("left post", "box")
                .sized(0.2, 1.0, 0.2)
                .at(-1.0, 0.0),
            Object::new("right post", "box")
                .sized(0.2, 1.2, 0.2)
                .at(1.0, 0.0),
            Object::new("beam", "box")
                .sized(2.2, 0.1, 0.2)
                .on_all(&["left post", "right post"]),
        ]);
        let beam = center(&es, "beam");
        assert!(near(beam.x, 0.0) && near(beam.y, 1.25), "{beam:?}");
    }

    #[test]
    fn parts_of_one_thing_beside_each_other_touch() {
        let es = loaded(vec![Object::group(
            "steps",
            vec![
                Object::new("low", "box").sized(0.2, 0.2, 0.4).at(0.0, 0.0),
                Object::new("high", "box")
                    .sized(0.2, 0.4, 0.4)
                    .beside(Side::Right, "low", None),
            ],
        )]);
        let Form::Group(parts) = &es[0].form else {
            panic!("a group")
        };
        let high = center(parts, "high");
        assert!(near(high.x, 0.2) && near(high.y, 0.2), "{high:?}");
    }

    #[test]
    fn loose_things_beside_each_other_keep_a_gap_from_their_size() {
        let es = loaded(vec![
            Object::new("ball", "sphere").across(1.0).at(0.0, 0.0),
            Object::new("cube", "cube")
                .across(0.4)
                .beside(Side::Right, "ball", None),
        ]);
        // A quarter of the narrower width (0.4) past the ball's edge at 0.5.
        assert!(near(center(&es, "cube").x, 0.8));
    }

    #[test]
    fn things_on_the_same_support_touch() {
        let es = loaded(vec![
            Object::new("table", "box")
                .sized(2.0, 0.8, 1.0)
                .at(0.0, 0.0),
            Object::new("book", "box")
                .sized(0.2, 0.05, 0.3)
                .on_at("table", "left"),
            Object::new("box", "cube")
                .across(0.2)
                .on("table")
                .beside(Side::Right, "book", None),
        ]);
        assert!(near(center(&es, "box").x, -0.7));
    }

    #[test]
    fn an_unknown_region_is_an_error_naming_the_choices() {
        let on = Node::map([("object", "base".into()), ("at", "rim".into())]);
        let err = Support::from_node(&on).unwrap_err();
        assert!(err.contains("front left"), "{err}");
    }

    #[test]
    fn a_support_and_a_side_read_back_as_written() {
        let on = Support {
            objects: vec!["blue block".into()],
            at: Region::from_word("back right").unwrap(),
        };
        assert_eq!(Support::from_node(&on.to_node()).unwrap(), on);
        let beside = Beside {
            side: Side::Behind,
            object: "hood".into(),
            by: Some(0.25),
        };
        assert_eq!(
            Beside::from_node(Side::Behind, &beside.to_node()).unwrap(),
            beside
        );
    }

    #[test]
    fn an_unknown_neighbor_is_reported() {
        let (_, r) = load(SceneFile::new(vec![Object::new("cube", "cube").beside(
            Side::Left,
            "teapot",
            None,
        )]));
        assert!(
            r.entries.iter().any(|e| e.message.contains("teapot")),
            "{r}"
        );
    }
}
