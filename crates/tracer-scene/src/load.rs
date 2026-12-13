//! Scene file → `World` plus a report. Never fails on content it doesn't
//! understand; only a YAML syntax error stops loading.

use crate::appearance::Appearance;
use crate::color;
use crate::node::{self, Node};
use crate::phrase::{self, Phrase, ShapeWord};
use crate::report::{Kind, Report};
use crate::units;
use crate::world::{CameraDesc, Entity, Focus, Ground, ShapeKind, Sky, Target, World};
use tracer_render::Vec3;

pub fn load(src: &str) -> Result<(World, Report), String> {
    let root = node::parse(src)?;
    let mut w = World::default();
    let mut r = Report::default();
    let entries: &[(String, Node)] = match &root {
        Node::Map(m) => m,
        Node::Null => &[],
        other => {
            r.push(
                Kind::Error,
                "",
                format!(
                    "the file should be keys like scene:, objects:, camera:; found {}",
                    other.kind()
                ),
            );
            return Ok((w, r));
        }
    };

    let mut objects = Vec::new();
    let (mut ground_given, mut sky_given) = (false, false);
    for (key, value) in entries {
        match key.as_str() {
            "scene" | "details" => prose(key, value, &mut w, &mut r),
            "objects" => objects = read_objects(value, &mut r),
            "camera" => w.camera = read_camera(value, &mut w, &mut r),
            "ground" | "floor" => {
                w.ground = read_ground(key, value, &mut r);
                ground_given = true;
            }
            "sky" => {
                w.sky = read_sky(value, &mut r);
                sky_given = true;
            }
            "render" => read_render(value, &mut w, &mut r),
            other => r.push(
                Kind::Unknown,
                other,
                "unknown section (known: scene, details, objects, camera, ground, sky, render)",
            ),
        }
    }
    if !ground_given {
        w.ground = Some(Ground {
            height: 0.0,
            appearance: Appearance::default(),
        });
        r.push(
            Kind::Invented,
            "ground",
            "a matte light-gray floor at height 0 (`ground: none` removes it)",
        );
    }
    if !sky_given {
        r.push(Kind::Invented, "sky", "a clear daytime sky");
    }
    place(&mut w, objects, &mut r);
    Ok((w, r))
}

fn add_prose(at: String, text: &str, w: &mut World, r: &mut Report) {
    if !text.trim().is_empty() {
        let words = text.split_whitespace().count();
        r.push(
            Kind::NotYet,
            at.clone(),
            format!("prose isn't read yet (M2); {words} words skipped"),
        );
        w.prose.push((at, text.trim().to_string()));
    }
}

fn prose(key: &str, value: &Node, w: &mut World, r: &mut Report) {
    match value {
        Node::Str(s) => add_prose(key.to_string(), s, w, r),
        Node::List(items) => {
            for (i, item) in items.iter().enumerate() {
                match item.as_str() {
                    Some(s) => add_prose(format!("{key}[{i}]"), s, w, r),
                    None => r.push(
                        Kind::Error,
                        format!("{key}[{i}]"),
                        format!("expected text, found {}", item.kind()),
                    ),
                }
            }
        }
        Node::Null => {}
        other => r.push(
            Kind::Error,
            key,
            format!("expected text, found {}", other.kind()),
        ),
    }
}

/// An object as read, before placement is resolved.
struct Pending {
    entity: Entity,
    /// `Some(None)`: x and z given, rest on the ground. `None`: no position at all.
    at: Option<(f64, Option<f64>, f64)>,
}

fn report_unknown_words(p: &Phrase, at: &str, r: &mut Report) {
    let noun = p.unknown_noun();
    for word in &p.unknown {
        if Some(word.as_str()) != noun {
            r.push(Kind::Unknown, at, format!("'{word}'"));
        }
    }
}

fn read_objects(value: &Node, r: &mut Report) -> Vec<Pending> {
    let Node::List(items) = value else {
        r.push(
            Kind::Error,
            "objects",
            format!("expected a list of objects, found {}", value.kind()),
        );
        return Vec::new();
    };
    items
        .iter()
        .enumerate()
        .filter_map(|(i, item)| read_object(i, item, r))
        .collect()
}

fn read_object(i: usize, item: &Node, r: &mut Report) -> Option<Pending> {
    let path = format!("objects[{i}]");
    let at_key = |k: &str| format!("{path}.{k}");

    let mut name = None;
    let mut look = Appearance::default();
    let mut shape: Option<ShapeWord> = None;
    let mut noun: Option<String> = None;
    let mut scale: Option<f64> = None;
    let mut size: Option<Vec3> = None;
    let mut at = None;
    let mut overrides = Appearance::default();

    let mut phrase_into = |text: &str, at: &str, r: &mut Report, look: &mut Appearance| {
        let p = phrase::read(text);
        report_unknown_words(&p, at, r);
        look.merge(&p.appearance);
        shape = p.shape.or(shape);
        scale = p.scale.or(scale);
        if let Some(n) = p.unknown_noun() {
            noun = Some(n.to_string());
        }
    };

    let fields: Vec<(String, Node)> = match item {
        Node::Str(s) => vec![("is".into(), Node::Str(s.clone()))],
        Node::Map(m) => m.clone(),
        other => {
            r.push(
                Kind::Error,
                &path,
                format!("expected an object, found {}", other.kind()),
            );
            return None;
        }
    };

    for (key, value) in &fields {
        let here = at_key(key);
        let mut fail = |e: String| r.push(Kind::Error, &here, e);
        match key.as_str() {
            "name" => match value.as_str() {
                Some(s) => name = Some(s.to_string()),
                None => fail(format!("expected text, found {}", value.kind())),
            },
            "is" | "shape" | "material" | "looks" | "finish" => match value.as_str() {
                Some(s) => phrase_into(s, &here, r, &mut look),
                None => fail(format!("expected words, found {}", value.kind())),
            },
            "color" | "colour" => match color::parse_color(value) {
                Ok(c) => {
                    overrides.color = Some(c);
                    overrides.color_name = value.as_str().map(str::to_lowercase);
                }
                Err(e) => fail(e),
            },
            "at" | "center" | "position" => match units::parse_point(value) {
                Ok(p) => at = Some(p),
                Err(e) => fail(e),
            },
            "size" => match units::parse_size(value) {
                Ok(s) => size = Some(s),
                Err(e) => fail(e),
            },
            "radius" | "diameter" => match units::parse_length(value) {
                Ok(d) => size = Some(Vec3::splat(if key == "radius" { 2.0 * d } else { d })),
                Err(e) => fail(e),
            },
            "width" | "height" | "depth" => match units::parse_length(value) {
                Ok(d) => {
                    let mut s = size.unwrap_or(Vec3::splat(d));
                    match key.as_str() {
                        "width" => s.x = d,
                        "height" => s.y = d,
                        _ => s.z = d,
                    }
                    size = Some(s);
                }
                Err(e) => fail(e),
            },
            "roughness" => match value.as_f64() {
                Some(v) => overrides.roughness = Some(v.clamp(0.0, 1.0)),
                None => fail("roughness is a number from 0 (mirror) to 1 (chalk)".into()),
            },
            "glow" | "brightness" => match value.as_f64() {
                Some(v) => overrides.glow = Some(v),
                None => fail("glow is a number (about 1–20)".into()),
            },
            "temperature" => match units::parse_kelvin(value) {
                Ok(k) => overrides.kelvin = Some(k),
                Err(e) => fail(e),
            },
            "facing" | "rotation" | "rotate" | "tilt" => {
                r.push(
                    Kind::NotYet,
                    &here,
                    "rotation and facing arrive with transforms (M4)",
                );
            }
            _ => r.push(Kind::Unknown, &here, "unknown key"),
        }
    }
    look.merge(&overrides);

    let (kind, placeholder_for) = match shape {
        Some(ShapeWord::Sphere) => (ShapeKind::Sphere, None),
        Some(ShapeWord::Box | ShapeWord::Cube) => (ShapeKind::Box, None),
        Some(ShapeWord::Prism) => (ShapeKind::Prism, None),
        Some(ShapeWord::Ground) => {
            r.push(
                Kind::Warning,
                &path,
                "the floor goes in `ground:`, not in objects; skipped",
            );
            return None;
        }
        None => match &noun {
            Some(n) => {
                r.push(
                    Kind::Placeholder,
                    &path,
                    format!("'{n}' isn't known yet; drawn as a box"),
                );
                (ShapeKind::Box, Some(n.clone()))
            }
            None => {
                r.push(Kind::Invented, &path, "no shape given; drawn as a sphere");
                (ShapeKind::Sphere, None)
            }
        },
    };
    if placeholder_for.is_some() && look.color.is_none() && look.surface.is_none() {
        // Unmistakable stand-in color, unless the file said otherwise.
        look.color = Some([0.75, 0.2, 0.55]);
        look.color_name = Some("placeholder pink".into());
    }

    let base = match kind {
        ShapeKind::Prism => Vec3::new(1.0, 0.8, 1.0),
        _ => Vec3::splat(1.0),
    };
    let size = match size {
        Some(s) => s,
        None => {
            let s = base * scale.unwrap_or(1.0);
            r.push(Kind::Invented, at_key("size"), format!("{:.2} m", s.x));
            s
        }
    };
    let name = name
        .or_else(|| placeholder_for.clone())
        .unwrap_or_else(|| format!("object {}", i + 1));
    let entity = Entity {
        name,
        shape: kind,
        center: Vec3::ZERO,
        size,
        appearance: look,
        placeholder_for,
    };
    Some(Pending { entity, at })
}

/// Resolves positions: given, resting on the ground, or laid out in a row.
fn place(w: &mut World, pending: Vec<Pending>, r: &mut Report) {
    let floor = w.ground.as_ref().map_or(0.0, |g| g.height);
    let unplaced: Vec<usize> = pending
        .iter()
        .enumerate()
        .filter(|(_, p)| p.at.is_none())
        .map(|(i, _)| i)
        .collect();
    let spacing = unplaced
        .iter()
        .map(|&i| pending[i].entity.half_extent().x * 2.0)
        .fold(0.0, f64::max)
        + 0.5;
    // Centered on the origin, or to the right of anything already placed.
    let placed_right = pending
        .iter()
        .filter_map(|p| p.at.map(|(x, _, _)| x + p.entity.half_extent().x))
        .fold(f64::NEG_INFINITY, f64::max);
    let row_start = if placed_right.is_finite() {
        placed_right + spacing
    } else {
        -(unplaced.len().saturating_sub(1) as f64) * spacing / 2.0
    };
    for (i, p) in pending.into_iter().enumerate() {
        let mut e = p.entity;
        let rest = floor + e.half_extent().y;
        e.center = match p.at {
            Some((x, Some(y), z)) => Vec3::new(x, y, z),
            Some((x, None, z)) => Vec3::new(x, rest, z),
            None => {
                let slot = unplaced.iter().position(|&u| u == i).unwrap_or(0);
                r.push(
                    Kind::Invented,
                    format!("objects[{i}].at"),
                    "placed in a row on the ground, clear of placed objects",
                );
                Vec3::new(row_start + slot as f64 * spacing, rest, 0.0)
            }
        };
        w.entities.push(e);
    }
}

fn read_target(n: &Node) -> Result<Target, String> {
    match n {
        Node::Str(s) => Ok(Target::Entity(s.clone())),
        _ => units::parse_point3(n).map(Target::Point),
    }
}

fn read_camera(value: &Node, w: &mut World, r: &mut Report) -> CameraDesc {
    let mut c = CameraDesc::default();
    let entries = match value {
        Node::Map(m) => m,
        Node::Str(s) => {
            r.push(
                Kind::NotYet,
                "camera",
                "camera prose isn't read yet (M2); framed automatically",
            );
            w.prose.push(("camera".into(), s.trim().to_string()));
            return c;
        }
        other => {
            r.push(
                Kind::Error,
                "camera",
                format!("expected camera settings, found {}", other.kind()),
            );
            return c;
        }
    };
    for (key, v) in entries {
        let here = format!("camera.{key}");
        let result: Result<(), String> = match key.as_str() {
            "position" | "at" | "from" => units::parse_point3(v).map(|p| c.position = Some(p)),
            "look_at" | "looking_at" | "target" | "aim" => {
                read_target(v).map(|t| c.look_at = Some(t))
            }
            "lens" | "focal_length" | "lens_mm" => {
                units::parse_focal_length(v).map(|f| c.lens_mm = Some(f))
            }
            "f_stop" | "fstop" | "aperture" => units::parse_f_stop(v).map(|f| c.f_stop = Some(f)),
            "focus" | "focus_on" | "focused_on" | "focus_distance" => {
                let focus = match v {
                    Node::Num(d) => Ok(Focus::Distance(*d)),
                    Node::Str(s) => Ok(units::parse_length_str(s)
                        .map(Focus::Distance)
                        .unwrap_or_else(|_| Focus::On(Target::Entity(s.clone())))),
                    _ => read_target(v).map(Focus::On),
                };
                focus.map(|f| c.focus = Some(f))
            }
            "roll" | "tilt" | "dutch" => units::parse_degrees(v).map(|d| c.roll_deg = Some(d)),
            _ => {
                r.push(Kind::Unknown, &here, "unknown camera setting");
                Ok(())
            }
        };
        if let Err(e) = result {
            r.push(Kind::Error, here, e);
        }
    }
    c
}

fn read_ground(key: &str, value: &Node, r: &mut Report) -> Option<Ground> {
    let mut g = Ground {
        height: 0.0,
        appearance: Appearance::default(),
    };
    match value {
        Node::Bool(false) | Node::Null => return None,
        Node::Str(s)
            if matches!(
                s.trim().to_lowercase().as_str(),
                "none" | "no" | "nothing" | "off"
            ) =>
        {
            return None;
        }
        Node::Str(s) => {
            let p = phrase::read(s);
            report_unknown_words(&p, key, r);
            if let Some(n) = p.unknown_noun() {
                r.push(Kind::Unknown, key, format!("'{n}'"));
            }
            g.appearance = p.appearance;
        }
        Node::Map(m) => {
            for (k, v) in m {
                let here = format!("{key}.{k}");
                match k.as_str() {
                    "height" | "at" => match units::parse_length(v) {
                        Ok(h) => g.height = h,
                        Err(e) => r.push(Kind::Error, here, e),
                    },
                    "is" | "material" | "looks" => match v.as_str() {
                        Some(s) => {
                            let p = phrase::read(s);
                            report_unknown_words(&p, &here, r);
                            g.appearance.merge(&p.appearance);
                        }
                        None => r.push(Kind::Error, here, "expected words"),
                    },
                    "color" | "colour" => match color::parse_color(v) {
                        Ok(c) => {
                            g.appearance.color = Some(c);
                            g.appearance.color_name = v.as_str().map(str::to_lowercase);
                        }
                        Err(e) => r.push(Kind::Error, here, e),
                    },
                    "checker" | "checkered" => g.appearance.checker = matches!(v, Node::Bool(true)),
                    _ => r.push(Kind::Unknown, here, "unknown ground setting"),
                }
            }
        }
        other => r.push(
            Kind::Error,
            key,
            format!("expected a description, found {}", other.kind()),
        ),
    }
    Some(g)
}

fn read_sky(value: &Node, r: &mut Report) -> Sky {
    match value {
        Node::Bool(false) | Node::Null => Sky::None,
        Node::Str(s) => {
            let t = s.trim().to_lowercase();
            match t.as_str() {
                "none" | "black" | "dark" | "void" | "night" => Sky::None,
                "clear" | "day" | "blue" | "sunny" | "clear day" => Sky::clear_day(),
                "overcast" | "cloudy" | "gray" | "grey" => Sky::Gradient {
                    name: "overcast".into(),
                    horizon: [0.8, 0.8, 0.82],
                    zenith: [0.62, 0.64, 0.68],
                    brightness: 0.9,
                },
                "sunset" | "dusk" | "dawn" | "sunrise" => Sky::Gradient {
                    name: t.clone(),
                    horizon: [1.0, 0.42, 0.12],
                    zenith: [0.08, 0.1, 0.3],
                    brightness: 0.8,
                },
                _ => {
                    r.push(
                        Kind::Unknown,
                        "sky",
                        format!(
                            "'{s}' (known: clear, overcast, sunset, night, none); using a clear sky"
                        ),
                    );
                    Sky::clear_day()
                }
            }
        }
        Node::Map(m) => {
            let (mut horizon, mut zenith, mut brightness) =
                ([0.95, 0.88, 0.8], [0.3, 0.5, 0.95], 1.0);
            for (k, v) in m {
                let here = format!("sky.{k}");
                let res = match k.as_str() {
                    "horizon" => color::parse_color(v).map(|c| horizon = c),
                    "zenith" | "top" => color::parse_color(v).map(|c| zenith = c),
                    "color" | "colour" => color::parse_color(v).map(|c| {
                        horizon = c;
                        zenith = c;
                    }),
                    "brightness" => v
                        .as_f64()
                        .map(|b| brightness = b)
                        .ok_or_else(|| "expected a number".to_string()),
                    _ => {
                        r.push(Kind::Unknown, &here, "unknown sky setting");
                        Ok(())
                    }
                };
                if let Err(e) = res {
                    r.push(Kind::Error, here, e);
                }
            }
            Sky::Gradient {
                name: "custom".into(),
                horizon,
                zenith,
                brightness,
            }
        }
        other => {
            r.push(
                Kind::Error,
                "sky",
                format!("expected a sky description, found {}", other.kind()),
            );
            Sky::clear_day()
        }
    }
}

fn read_render(value: &Node, w: &mut World, r: &mut Report) {
    let Some(entries) = value.entries() else {
        r.push(
            Kind::Error,
            "render",
            format!("expected render settings, found {}", value.kind()),
        );
        return;
    };
    let o = &mut w.output;
    for (key, v) in entries {
        let here = format!("render.{key}");
        let num = v.as_f64();
        let mut need_number = || r.push(Kind::Error, &here, "expected a number");
        match key.as_str() {
            "width" => num.map_or_else(&mut need_number, |n| o.width = n as u32),
            "height" => num.map_or_else(&mut need_number, |n| o.height = n as u32),
            "seed" => num.map_or_else(&mut need_number, |n| o.seed = n as u64),
            "samples" | "spp" => num.map_or_else(&mut need_number, |n| o.samples = n as u32),
            "bounces" | "max_depth" => {
                num.map_or_else(&mut need_number, |n| o.max_depth = n as u32)
            }
            "exposure" => num.map_or_else(&mut need_number, |n| o.exposure = n),
            "quality" => match v.as_str().map(str::to_lowercase).as_deref() {
                Some("draft") => o.samples = 16,
                Some("preview") => o.samples = 64,
                Some("final") => o.samples = 512,
                _ => r.push(
                    Kind::Unknown,
                    &here,
                    "known qualities: draft, preview, final",
                ),
            },
            "style" => match v.as_str().map(str::to_lowercase).as_deref() {
                Some("realistic") => {}
                Some("stylized") => r.push(
                    Kind::NotYet,
                    &here,
                    "stylized rendering; rendered realistic",
                ),
                _ => r.push(Kind::Unknown, &here, "known styles: realistic, stylized"),
            },
            "variation" => r.push(
                Kind::NotYet,
                &here,
                "variations need interpretation choices (M3)",
            ),
            _ => r.push(Kind::Unknown, &here, "unknown render setting"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(r: &Report, k: Kind) -> Vec<String> {
        r.of(k)
            .map(|e| format!("{}: {}", e.at, e.message))
            .collect()
    }

    #[test]
    fn structured_objects() {
        let (w, r) = load(
            "objects:\n\
             - name: ball\n  is: a polished gold sphere\n  at: [0, 1, 0]\n  diameter: 2 ft\n\
             - name: lamp\n  is: warm glowing orb\n  at: [1, 0.5]\n  radius: 10cm\n\
             camera:\n  position: [0, 1, 5]\n  look_at: ball\n  lens: 85mm\n  f_stop: f/2\n  focus: ball\n",
        )
        .unwrap();
        assert!(!r.has_errors(), "{r}");
        let ball = w.entity("BALL").unwrap();
        assert_eq!(ball.shape, ShapeKind::Sphere);
        assert!((ball.size.x - 0.6096).abs() < 1e-9);
        assert_eq!(ball.appearance.color_name.as_deref(), Some("gold"));
        let lamp = w.entity("lamp").unwrap();
        // [x, z] → resting on the ground.
        assert!((lamp.center.y - 0.1).abs() < 1e-9);
        assert_eq!(w.camera.lens_mm, Some(85.0));
        assert_eq!(
            w.camera.focus,
            Some(Focus::On(Target::Entity("ball".into())))
        );
        assert_eq!(
            kinds(&r, Kind::Invented),
            [
                "ground: a matte light-gray floor at height 0 (`ground: none` removes it)",
                "sky: a clear daytime sky"
            ]
        );
    }

    #[test]
    fn nothing_is_dropped_silently() {
        let (w, r) = load(
            "scene: A boy opens a mailbox.\n\
             wibble: 3\n\
             objects:\n  - a weathered teak bench\n  - name: thing\n    facing: north\n    sparkle: lots\n",
        )
        .unwrap();
        assert_eq!(w.prose.len(), 1);
        assert_eq!(kinds(&r, Kind::NotYet).len(), 2);
        assert_eq!(
            kinds(&r, Kind::Unknown),
            [
                "wibble: unknown section (known: scene, details, objects, camera, ground, sky, render)",
                "objects[0].is: 'weathered'",
                "objects[0].is: 'teak'",
                "objects[1].sparkle: unknown key"
            ]
        );
        assert_eq!(
            kinds(&r, Kind::Placeholder),
            ["objects[0]: 'bench' isn't known yet; drawn as a box"]
        );
        assert_eq!(w.entities[0].name, "bench");
        assert_eq!(w.entities[0].placeholder_for.as_deref(), Some("bench"));
    }

    #[test]
    fn unplaced_objects_form_a_row() {
        let (w, _) = load("objects: [red sphere, blue cube, green sphere]\n").unwrap();
        let xs: Vec<f64> = w.entities.iter().map(|e| e.center.x).collect();
        assert!(xs[0] < xs[1] && xs[1] < xs[2]);
        assert!((xs[0] + xs[2]).abs() < 1e-9);
        assert!(w.entities.iter().all(|e| (e.center.y - 0.5).abs() < 1e-9));
    }

    #[test]
    fn errors_point_at_the_field() {
        let (_, r) =
            load("objects:\n  - is: sphere\n    at: [1, 2, 3, 4]\n    radius: 3 cubits\n").unwrap();
        let errors = kinds(&r, Kind::Error);
        assert_eq!(errors.len(), 2, "{errors:?}");
        assert!(errors[0].starts_with("objects[0].at:"));
        assert!(errors[1].contains("cubits"));
    }
}
