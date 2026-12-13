//! A thing's width, height and depth as people say them: in lengths, in
//! units ("1 unit wide and three tall"), as times another thing's ("twice as
//! tall as the red one") or its own ("twice as deep as it is wide"), or the
//! same as another's. Worked out into meters once everything is read.

use super::patterns::{Axis, Length};
use super::{Draft, Referent};
use tracer_scene::load::TYPICAL_SIZE;
use tracer_scene::phrase::{self, ShapeWord};

/// One dimension as said.
#[derive(Clone, Copy, Debug)]
enum Dim {
    Meters(f64),
    Units(f64),
    /// Times another thing's dimension (by index), or this thing's own.
    Times(f64, Referent, usize),
}

/// What was said about a thing's dimensions.
#[derive(Clone, Copy, Debug, Default)]
pub struct Extent {
    dims: [Option<Dim>; 3],
    /// The same size and shape as another thing.
    same_as: Option<Referent>,
}

impl Extent {
    pub fn set(&mut self, axes: &[Axis], length: Length) {
        for axis in axes {
            self.dims[axis.index()] = Some(match length {
                Length::Meters(m) => Dim::Meters(m),
                Length::Units(u) => Dim::Units(u),
            });
        }
    }

    pub fn set_all(&mut self, units: [f64; 3]) {
        self.dims = units.map(|u| Some(Dim::Units(u)));
    }

    /// `axis` is `times` the `other` thing's `theirs`.
    pub fn set_times(&mut self, axis: Axis, times: f64, other: Referent, theirs: Axis) {
        self.dims[axis.index()] = Some(Dim::Times(times, other, theirs.index()));
    }

    pub fn set_same_as(&mut self, other: Referent) {
        self.same_as = Some(other);
    }

    fn is_said(&self) -> bool {
        self.same_as.is_some() || self.dims.iter().any(Option::is_some)
    }

    /// Joins what another description of the same thing said.
    pub fn merge(&mut self, other: Extent) {
        for (mine, theirs) in self.dims.iter_mut().zip(other.dims) {
            *mine = mine.or(theirs);
        }
        self.same_as = self.same_as.or(other.same_as);
    }
}

/// Each thing's width, height and depth in meters, where any were said.
pub fn boxes(drafts: &[Draft], unit: Option<f64>) -> Vec<Option<[f64; 3]>> {
    let unit = unit.unwrap_or_else(|| cube_size(drafts));
    let mut out: Vec<Option<[f64; 3]>> = vec![None; drafts.len()];
    // Things measured against others are worked out once those are; a pass
    // per thing settles any order.
    for _ in 0..drafts.len() {
        for (d, draft) in drafts.iter().enumerate() {
            if draft.extent.is_said() {
                out[d] = Some(box_of(d, drafts, &out, unit));
            }
        }
    }
    out
}

fn box_of(d: usize, drafts: &[Draft], known: &[Option<[f64; 3]>], unit: f64) -> [f64; 3] {
    let draft = &drafts[d];
    let extent = &draft.extent;
    // Unsaid sides come from the thing it is the same as or measured
    // against ("twice as tall as the red one" is as wide as the red one).
    let measured_against = extent.dims.iter().find_map(|dim| match dim {
        Some(Dim::Times(_, other, _)) if *other != Referent::Draft(d) => Some(*other),
        _ => None,
    });
    let mut b = match extent.same_as.or(measured_against) {
        Some(other) if draft.size.is_none() => dims_of(other, drafts, known, unit),
        _ => [draft.size.unwrap_or(unit); 3],
    };
    // Lengths first, so "twice as deep as it is wide" can use the width.
    for (axis, dim) in extent.dims.iter().enumerate() {
        match dim {
            Some(Dim::Meters(m)) => b[axis] = *m,
            Some(Dim::Units(u)) => b[axis] = u * unit,
            _ => {}
        }
    }
    // Only blocks have three different sides: anything else given one
    // length ("a sphere 40 cm wide", "a cube 20 cm tall") has it on every side.
    let given = extent
        .dims
        .iter()
        .position(|dim| matches!(dim, Some(Dim::Meters(_) | Dim::Units(_))));
    let is_block = matches!(phrase::shape_word(&draft.noun), Some(ShapeWord::Box) | None);
    if let Some(axis) = given
        && !is_block
    {
        b = [b[axis]; 3];
    }
    for (axis, dim) in extent.dims.iter().enumerate() {
        if let Some(Dim::Times(k, other, theirs)) = dim {
            let base = if *other == Referent::Draft(d) {
                b[*theirs]
            } else {
                dims_of(*other, drafts, known, unit)[*theirs]
            };
            b[axis] = k * base;
        }
    }
    b
}

/// Another thing's dimensions: worked out, or its size on every side.
fn dims_of(r: Referent, drafts: &[Draft], known: &[Option<[f64; 3]>], unit: f64) -> [f64; 3] {
    match r {
        Referent::Draft(d) | Referent::Cell(d, _) => {
            known[d].unwrap_or([drafts[d].size.unwrap_or(unit); 3])
        }
        _ => [unit; 3],
    }
}

/// What one unit is when no one said: the size of a cube in the scene, as
/// people measure blocks in cubes; otherwise the typical size.
fn cube_size(drafts: &[Draft]) -> f64 {
    drafts
        .iter()
        .filter(|d| phrase::shape_word(&d.noun) == Some(ShapeWord::Cube))
        .find_map(|d| d.size)
        .unwrap_or(TYPICAL_SIZE)
}
