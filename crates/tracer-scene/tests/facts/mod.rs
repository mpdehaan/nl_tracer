//! What is true in a scene, as facts a description can match without giving
//! exact places: what rests on what, each thing's nearest neighbor to the
//! right and in front and how far (0 when touching),
//! each thing's proportions in units of the smallest size, and how many of
//! each kind there are. Things are known by color and shape, since a person's
//! names for them differ from the file's. Groups count by their parts.

use tracer_render::{Mat3, Vec3};
use tracer_scene::world::{Entity, Form, World};

/// How close two faces must be to touch, in meters.
const TOUCHING: f64 = 0.01;
/// Proportions are rounded to this share of a unit.
const UNIT_STEP: f64 = 0.5;

/// One drawn thing, placed in the scene's own frame.
pub struct Leaf<'a> {
    pub entity: &'a Entity,
    pub center: Vec3,
    pub lo: Vec3,
    pub hi: Vec3,
}

/// Every drawn thing, with groups opened up into their parts.
pub fn leaves(w: &World) -> Vec<Leaf<'_>> {
    fn walk<'a>(e: &'a Entity, m: Mat3, t: Vec3, out: &mut Vec<Leaf<'a>>) {
        let center = m * e.center + t;
        let linear = m * e.linear();
        if let Form::Group(children) = &e.form {
            for c in children {
                walk(c, linear, center, out);
            }
            return;
        }
        let (lo, hi) = e.local_bounds();
        let mut bounds = (Vec3::splat(f64::INFINITY), Vec3::splat(f64::NEG_INFINITY));
        for i in 0..8 {
            let corner = Vec3::new(
                if i & 1 == 0 { lo.x } else { hi.x },
                if i & 2 == 0 { lo.y } else { hi.y },
                if i & 4 == 0 { lo.z } else { hi.z },
            );
            let p = linear * corner + center;
            bounds = (bounds.0.min(p), bounds.1.max(p));
        }
        out.push(Leaf {
            entity: e,
            center,
            lo: bounds.0,
            hi: bounds.1,
        });
    }
    let mut out = Vec::new();
    for e in &w.entities {
        walk(e, Mat3::IDENTITY, Vec3::ZERO, &mut out);
    }
    out
}

/// A thing's color and shape: "yellow cube", "red box".
fn label(leaf: &Leaf) -> String {
    let e = leaf.entity;
    let s = leaf.hi - leaf.lo;
    let shape = match e.form {
        Form::Box if (s.x - s.y).abs() < TOUCHING && (s.y - s.z).abs() < TOUCHING => "cube".into(),
        _ => e.form.label(),
    };
    match &e.appearance.color_name {
        Some(color) => format!("{color} {shape}"),
        None => shape,
    }
}

fn overlap(a_lo: f64, a_hi: f64, b_lo: f64, b_hi: f64) -> bool {
    a_lo < b_hi - TOUCHING && b_lo < a_hi - TOUCHING
}

/// The facts true in a scene, sorted.
pub fn facts(w: &World) -> Vec<String> {
    let things = leaves(w);
    let floor = w.ground.as_ref().map_or(0.0, |g| g.height);
    let labels: Vec<String> = things.iter().map(label).collect();
    let unit = things
        .iter()
        .flat_map(|t| {
            let s = t.hi - t.lo;
            [s.x, s.y, s.z]
        })
        .filter(|&d| d > TOUCHING)
        .fold(f64::INFINITY, f64::min);
    let units = |d: f64| ((d / unit) / UNIT_STEP).round() * UNIT_STEP;
    let mut out = Vec::new();
    let mut counts: Vec<(String, usize)> = Vec::new();
    for (a, la) in things.iter().zip(&labels) {
        match counts.iter_mut().find(|(l, _)| l == la) {
            Some((_, n)) => *n += 1,
            None => counts.push((la.clone(), 1)),
        }
        let s = a.hi - a.lo;
        out.push(format!(
            "{la} is {} by {} by {} units",
            units(s.x),
            units(s.y),
            units(s.z)
        ));
        if (a.lo.y - floor).abs() < TOUCHING {
            out.push(format!("{la} rests on the floor"));
        }
        for (b, lb) in things.iter().zip(&labels) {
            if std::ptr::eq(a, b) {
                continue;
            }
            let across_x = overlap(a.lo.x, a.hi.x, b.lo.x, b.hi.x);
            let across_z = overlap(a.lo.z, a.hi.z, b.lo.z, b.hi.z);
            if (a.lo.y - b.hi.y).abs() < TOUCHING && across_x && across_z {
                out.push(format!("{la} rests on {lb}"));
            }
        }
        let nearest = |gap: &dyn Fn(&Leaf) -> Option<f64>| {
            things
                .iter()
                .zip(&labels)
                .filter(|(b, _)| !std::ptr::eq(a, *b))
                .filter_map(|(b, lb)| gap(b).map(|g| (g, lb)))
                .min_by(|x, y| x.0.total_cmp(&y.0))
        };
        let right = nearest(&|b: &Leaf| {
            let across =
                overlap(a.lo.y, a.hi.y, b.lo.y, b.hi.y) && overlap(a.lo.z, a.hi.z, b.lo.z, b.hi.z);
            (across && b.lo.x > a.hi.x - TOUCHING).then(|| (b.lo.x - a.hi.x).max(0.0))
        });
        if let Some((gap, lb)) = right {
            out.push(format!("{lb} is {} units right of {la}", units(gap)));
        }
        let front = nearest(&|b: &Leaf| {
            let across =
                overlap(a.lo.x, a.hi.x, b.lo.x, b.hi.x) && overlap(a.lo.y, a.hi.y, b.lo.y, b.hi.y);
            (across && b.lo.z > a.hi.z - TOUCHING).then(|| (b.lo.z - a.hi.z).max(0.0))
        });
        if let Some((gap, lb)) = front {
            out.push(format!("{lb} is {} units in front of {la}", units(gap)));
        }
    }
    out.extend(counts.into_iter().map(|(l, n)| format!("{n} {l}")));
    out.sort();
    out
}

/// How well one scene's facts match another's.
pub struct Score {
    pub matched: usize,
    pub wanted: usize,
    pub found: usize,
}

impl Score {
    /// Facts in common, counting repeated facts as often as both have them.
    pub fn new(want: &[String], got: &[String]) -> Score {
        let mut left: Vec<&String> = got.iter().collect();
        let matched = want
            .iter()
            .filter(|w| {
                left.iter()
                    .position(|g| g == w)
                    .map(|i| left.swap_remove(i))
                    .is_some()
            })
            .count();
        Score {
            matched,
            wanted: want.len(),
            found: got.len(),
        }
    }

    pub fn is_perfect(&self) -> bool {
        self.matched == self.wanted && self.matched == self.found
    }
}

impl std::fmt::Display for Score {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "{} of {} facts found, {} of {} said facts right",
            self.matched, self.wanted, self.matched, self.found
        )
    }
}
