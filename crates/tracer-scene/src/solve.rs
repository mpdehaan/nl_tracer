//! Places things from their relations, each after the things it rests on or
//! stands beside, whatever order the file names them in.

use crate::relation::{self, Context};
use crate::report::{Kind, Report};
use crate::world::Entity;

/// Places every thing with a relation. Things without one are already placed.
/// A thing waits until everything it names is placed; when relations go in a
/// circle, the first waiting thing in file order is placed anyway and the
/// circle is reported.
pub fn solve(entities: &mut [Entity], ctx: &Context, path: &str, r: &mut Report) {
    let mut placed: Vec<bool> = entities.iter().map(|e| !e.placement.is_given()).collect();
    while let Some(waiting) = placed.iter().position(|p| !p) {
        let ready =
            (waiting..entities.len()).find(|&i| !placed[i] && is_ready(entities, &placed, i));
        let i = ready.unwrap_or_else(|| {
            report_circle(entities, &placed, path, r);
            waiting
        });
        relation::place(entities, &placed, i, ctx, &format!("{path}[{i}]"), r);
        placed[i] = true;
    }
}

/// Whether everything `entities[i]` names is placed (names nothing there are
/// count as placed, to be reported when it is placed).
fn is_ready(entities: &[Entity], placed: &[bool], i: usize) -> bool {
    entities[i].placement.neighbors().all(|name| {
        entities
            .iter()
            .enumerate()
            .all(|(j, e)| j == i || placed[j] || !relation::answers_to(e, name))
    })
}

fn report_circle(entities: &[Entity], placed: &[bool], path: &str, r: &mut Report) {
    let names: Vec<&str> = entities
        .iter()
        .zip(placed)
        .filter(|(_, p)| !**p)
        .map(|(e, _)| e.name.as_str())
        .collect();
    r.push(
        Kind::Warning,
        path,
        format!(
            "these rest on or stand beside each other in a circle: {}; placed in file order",
            names.join(", ")
        ),
    );
}

#[cfg(test)]
mod tests {
    use crate::relation::Side;
    use crate::scene_file::{Object, SceneFile};
    use crate::world::Entity;

    fn load(objects: Vec<Object>) -> (Vec<Entity>, crate::Report) {
        let (w, r) = crate::load(&SceneFile::new(objects).to_yaml(), None).unwrap();
        (w.entities, r)
    }

    fn center_x(es: &[Entity], name: &str) -> f64 {
        es.iter().find(|e| e.name == name).unwrap().center.x
    }

    #[test]
    fn a_thing_can_name_one_described_later() {
        let (es, r) = load(vec![
            Object::new("cube", "cube")
                .across(1.0)
                .beside(Side::Right, "box", Some(0.0)),
            Object::new("box", "cube")
                .across(1.0)
                .beside(Side::Right, "ball", Some(0.0)),
            Object::new("ball", "sphere").across(1.0).at(0.0, 0.0),
        ]);
        assert!(!r.has_errors(), "{r}");
        assert!((center_x(&es, "box") - 1.0).abs() < 1e-9);
        assert!((center_x(&es, "cube") - 2.0).abs() < 1e-9);
    }

    #[test]
    fn relations_in_a_circle_are_reported() {
        let (_, r) = load(vec![
            Object::new("a", "cube").beside(Side::Right, "b", None),
            Object::new("b", "cube").beside(Side::Right, "a", None),
        ]);
        assert!(
            r.entries.iter().any(|e| e.message.contains("in a circle")),
            "{r}"
        );
    }
}
