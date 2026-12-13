//! Scene file → `World` plus a report. Never fails on content it doesn't
//! understand; only a YAML syntax error stops loading.

use crate::appearance::{self, Appearance, Surface};
use crate::color;
use crate::node::{self, Node};
use crate::phrase::{self, BuildWord, Definitions, Phrase, ShapeWord};
use crate::report::{Kind, Report};
use crate::solids::Solid;
use crate::units;
use crate::world::{
    CameraDesc, CombineOp, Construction, Edges, Entity, Focus, Form, Ground, Orientation, Sky,
    Target, World,
};
use tracer_render::{Ior, Vec3};

const SECTIONS: &[&str] = &[
    "scene", "details", "define", "include", "units", "objects", "camera", "ground", "sky",
    "render",
];

const OBJECT_KEYS: &[&str] = &[
    "name",
    "is",
    "shape",
    "looks",
    "material",
    "finish",
    "use",
    "color",
    "colour",
    "roughness",
    "glow",
    "brightness",
    "temperature",
    "at",
    "center",
    "position",
    "size",
    "radius",
    "diameter",
    "width",
    "height",
    "depth",
    "scale",
    "rotate",
    "rotation",
    "yaw",
    "pitch",
    "roll",
    "facing",
    "top_diameter",
    "top_radius",
    "tube",
    "corner_radius",
    "rounding",
    "sides",
    "hollow",
    "thickness",
    "wall",
    "wireframe",
    "edges_only",
    "edges",
    "union",
    "difference",
    "intersection",
    "blend",
    "merge",
    "blend_radius",
    "group",
    "parts",
    "angle_4d",
    "transform",
];

const MATERIAL_KEYS: &[&str] = &[
    "base",
    "color",
    "colour",
    "roughness",
    "metallic",
    "transmission",
    "ior",
    "dispersion",
    "glow",
    "strength",
    "temperature",
    "emission",
    "checker",
    "clearcoat",
    "specular",
    "sheen",
    "subsurface",
    "thin_film",
    "anisotropy",
    "bump",
    "layers",
    "absorption",
];

const MAX_TEMPLATE_DEPTH: usize = 8;

/// "'xyz' (did you mean 'abc'?)", or just "'xyz'". With no candidates given,
/// the phrase vocabulary is searched.
fn unknown_word(word: &str, candidates: &[&str]) -> String {
    let near: Vec<&str> = if candidates.is_empty() {
        phrase::suggestions(word)
    } else {
        let mut v: Vec<(usize, &str)> = candidates
            .iter()
            .map(|c| (phrase::edit_distance(word, c), *c))
            .filter(|&(d, c)| d <= 2 && d < c.len().min(word.len()) / 2 + 1)
            .collect();
        v.sort();
        let best = v.first().map_or(0, |&(d, _)| d);
        v.into_iter()
            .take_while(|&(d, _)| d == best)
            .take(3)
            .map(|(_, c)| c)
            .collect()
    };
    match near.as_slice() {
        [] => format!("'{word}'"),
        _ => format!(
            "'{word}' (did you mean {}?)",
            near.iter()
                .map(|n| format!("'{n}'"))
                .collect::<Vec<_>>()
                .join(" or ")
        ),
    }
}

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

    // Definitions first, so they can be used anywhere in the file.
    let defs = entries
        .iter()
        .find(|(k, _)| k == "define")
        .map(|(_, v)| read_definitions(v, &mut r))
        .unwrap_or_default();

    let mut objects = Vec::new();
    let (mut ground_given, mut sky_given) = (false, false);
    for (key, value) in entries {
        match key.as_str() {
            "define" => {}
            "scene" | "details" => prose(key, value, &mut w, &mut r),
            "objects" => objects = read_objects(value, "objects", &defs, &mut r, 0),
            "camera" => w.camera = read_camera(value, &mut w, &mut r),
            "ground" | "floor" => {
                w.ground = read_ground(key, value, &defs, &mut r);
                ground_given = true;
            }
            "sky" => {
                w.sky = read_sky(value, &mut r);
                sky_given = true;
            }
            "render" => read_render(value, &mut w, &mut r),
            "include" => r.push(
                Kind::NotYet,
                "include",
                "including other files arrives with the concept library (M6)",
            ),
            "units" => r.push(
                Kind::NotYet,
                "units",
                "file-wide units (lengths can carry units today: \"3 ft\")",
            ),
            other => r.push(
                Kind::Unknown,
                other,
                format!(
                    "{} is not a section (known: {})",
                    unknown_word(other, SECTIONS),
                    SECTIONS.join(", ")
                ),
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
    let floor = w.ground.as_ref().map_or(0.0, |g| g.height);
    w.entities = place(objects, floor, "objects", true, &mut r);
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

fn read_definitions(value: &Node, r: &mut Report) -> Definitions {
    let mut defs = Definitions::default();
    let Some(entries) = value.entries() else {
        r.push(
            Kind::Error,
            "define",
            "expected `materials:` and/or `objects:`",
        );
        return defs;
    };
    for (key, v) in entries {
        match (key.as_str(), v.entries()) {
            ("materials", Some(m)) => {
                for (name, def) in m {
                    let a = read_material(def, &format!("define.materials.{name}"), &defs, r);
                    defs.materials.push((name.to_lowercase(), a));
                }
            }
            ("objects", Some(m)) => {
                for (name, def) in m {
                    match def {
                        Node::Map(_) | Node::Str(_) => {
                            defs.objects.push((name.to_lowercase(), def.clone()))
                        }
                        other => r.push(
                            Kind::Error,
                            format!("define.objects.{name}"),
                            format!("expected an object, found {}", other.kind()),
                        ),
                    }
                }
            }
            (other, _) => r.push(
                Kind::Unknown,
                format!("define.{other}"),
                "known: materials, objects",
            ),
        }
    }
    defs
}

/// Reports what a phrase didn't understand. With `skip_noun`, the unknown
/// noun is left for the caller (it becomes a placeholder).
fn report_phrase(p: &Phrase, at: &str, r: &mut Report, skip_noun: bool) {
    for (written, read) in &p.corrected {
        r.push(Kind::Warning, at, format!("read '{written}' as '{read}'"));
    }
    let noun = if skip_noun { p.unknown_noun() } else { None };
    for word in &p.unknown {
        if Some(word.as_str()) != noun {
            r.push(Kind::Unknown, at, unknown_word(word, &[]));
        }
    }
}

fn read_ior(v: &Node) -> Result<(Ior, &'static str), String> {
    match v {
        Node::Num(n) => Ok((Ior::Constant(*n), "custom")),
        Node::Str(s) => appearance::optical(&s.trim().to_lowercase()).ok_or_else(|| {
            format!("unknown optical material '{s}' (known: glass, flint, quartz, sapphire, diamond, acrylic, water, ice…)")
        }),
        other => Err(format!("expected a number or a material name, found {}", other.kind())),
    }
}

/// A material: a phrase ("brushed copper") or keys.
pub fn read_material(v: &Node, at: &str, defs: &Definitions, r: &mut Report) -> Appearance {
    match v {
        Node::Str(s) => {
            let p = phrase::read_with(s, defs);
            report_phrase(&p, at, r, false);
            p.appearance
        }
        Node::Map(m) => {
            let mut a = Appearance::default();
            let mut abbe = None;
            for (key, val) in m {
                let here = format!("{at}.{key}");
                let res: Result<(), String> = match key.as_str() {
                    "base" => {
                        let mut merged = read_material(val, &here, defs, r);
                        merged.merge(&a);
                        a = merged;
                        Ok(())
                    }
                    "color" | "colour" => color::parse_color(val).map(|c| {
                        a.color = Some(c);
                        a.color_name = val.as_str().map(str::to_lowercase);
                    }),
                    "roughness" => val
                        .as_f64()
                        .map(|x| a.roughness = Some(x.clamp(0.0, 1.0)))
                        .ok_or_else(|| "expected 0–1".into()),
                    "metallic" => val
                        .as_f64()
                        .map(|x| {
                            if x >= 0.5 {
                                a.surface = Some(Surface::Metal)
                            }
                        })
                        .ok_or_else(|| "expected 0–1".into()),
                    "transmission" => val
                        .as_f64()
                        .map(|x| {
                            if x >= 0.5 {
                                a.surface = Some(Surface::Clear)
                            }
                        })
                        .ok_or_else(|| "expected 0–1".into()),
                    "clearcoat" | "specular" => {
                        a.surface = Some(Surface::Glossy);
                        Ok(())
                    }
                    "ior" => read_ior(val).map(|i| {
                        a.ior = Some(i);
                        a.surface = a.surface.or(Some(Surface::Clear));
                    }),
                    "dispersion" => val
                        .as_f64()
                        .map(|x| abbe = Some(x))
                        .ok_or_else(|| "expected an Abbe number (lower = more rainbow)".into()),
                    "glow" | "strength" => val
                        .as_f64()
                        .map(|x| a.glow = Some(x))
                        .ok_or_else(|| "expected a number".into()),
                    "temperature" => units::parse_kelvin(val).map(|k| {
                        a.kelvin = Some(k);
                        a.glow = a.glow.or(Some(4.0));
                    }),
                    "emission" => {
                        let e = read_material(val, &here, defs, r);
                        a.merge(&e);
                        a.surface = Some(Surface::Light);
                        a.glow = a.glow.or(Some(4.0));
                        Ok(())
                    }
                    "checker" => {
                        a.checker = matches!(val, Node::Bool(true));
                        Ok(())
                    }
                    "sheen" | "subsurface" | "thin_film" | "anisotropy" | "bump" | "layers"
                    | "absorption" => {
                        r.push(Kind::NotYet, &here, "arrives with layered materials (M4)");
                        Ok(())
                    }
                    other => {
                        r.push(
                            Kind::Unknown,
                            &here,
                            format!(
                                "{} is not a material setting",
                                unknown_word(other, MATERIAL_KEYS)
                            ),
                        );
                        Ok(())
                    }
                };
                if let Err(e) = res {
                    r.push(Kind::Error, here, e);
                }
            }
            if let Some(v) = abbe {
                let n_d = a.ior.map_or(1.5168, |(i, _)| i.at(587.6));
                a.ior = Some((Ior::from_abbe(n_d, v), a.ior.map_or("glass", |(_, n)| n)));
                a.surface = a.surface.or(Some(Surface::Clear));
            }
            a
        }
        other => {
            r.push(
                Kind::Error,
                at,
                format!("expected a material, found {}", other.kind()),
            );
            Appearance::default()
        }
    }
}

/// An object as read, before placement is resolved.
struct Pending {
    entity: Entity,
    /// `Some((x, None, z))`: rest on the floor. `None`: no position given.
    at: Option<(f64, Option<f64>, f64)>,
}

fn read_objects(
    value: &Node,
    path: &str,
    defs: &Definitions,
    r: &mut Report,
    depth: usize,
) -> Vec<Pending> {
    let Node::List(items) = value else {
        r.push(
            Kind::Error,
            path,
            format!("expected a list of objects, found {}", value.kind()),
        );
        return Vec::new();
    };
    items
        .iter()
        .enumerate()
        .filter_map(|(i, item)| read_object(&format!("{path}[{i}]"), i, item, defs, r, depth))
        .collect()
}

fn as_fields(item: &Node) -> Option<Vec<(String, Node)>> {
    match item {
        Node::Str(s) => Some(vec![("is".into(), Node::Str(s.clone()))]),
        Node::Map(m) => Some(m.clone()),
        _ => None,
    }
}

/// Puts the fields of a `define:`d object (named by `use:` or in `is:`) first,
/// so the object's own fields override them.
fn expand_template(
    fields: Vec<(String, Node)>,
    defs: &Definitions,
    path: &str,
    r: &mut Report,
    depth: usize,
) -> Vec<(String, Node)> {
    let named = fields.iter().find_map(|(k, v)| match k.as_str() {
        "use" => v.as_str().map(|s| s.trim().to_lowercase()),
        "is" => v.as_str().and_then(|s| phrase::read_with(s, defs).template),
        _ => None,
    });
    let Some(name) = named else { return fields };
    let Some(template) = defs.object(&name).and_then(as_fields) else {
        r.push(
            Kind::Unknown,
            path,
            format!("no defined object named '{name}'"),
        );
        return fields;
    };
    if depth >= MAX_TEMPLATE_DEPTH {
        r.push(
            Kind::Error,
            path,
            format!("'{name}' refers to itself through other definitions"),
        );
        return fields;
    }
    let mut out: Vec<(String, Node)> = expand_template(template, defs, path, r, depth + 1)
        .into_iter()
        .filter(|(k, _)| k != "name")
        .collect();
    out.extend(fields.into_iter().filter(|(k, _)| k != "use"));
    if !out.iter().any(|(k, _)| k == "name") {
        out.insert(0, ("name".into(), Node::Str(name)));
    }
    out
}

fn read_rotation(v: &Node, euler: &mut (f64, f64, f64)) -> Result<Option<Orientation>, String> {
    match v {
        Node::Map(m) => {
            for (k, x) in m {
                let deg = units::parse_degrees(x)?;
                match k.as_str() {
                    "yaw" | "turn" => euler.0 = deg,
                    "pitch" => euler.1 = deg,
                    "roll" | "tilt" => euler.2 = deg,
                    other => {
                        return Err(format!(
                            "{} (known: yaw, pitch, roll)",
                            unknown_word(other, &["yaw", "pitch", "roll"])
                        ));
                    }
                }
            }
            Ok(None)
        }
        Node::List(items) if items.len() == 3 => {
            let a: Vec<f64> = items
                .iter()
                .map(units::parse_degrees)
                .collect::<Result<_, _>>()?;
            Ok(Some(Orientation::Axes(Vec3::new(a[0], a[1], a[2]))))
        }
        _ => {
            euler.0 = units::parse_degrees(v)?;
            Ok(None)
        }
    }
}

fn read_facing(v: &Node) -> Result<Target, String> {
    match v {
        Node::Str(s) => {
            let t = s.trim().to_lowercase();
            let t = t.strip_prefix("the ").unwrap_or(&t);
            Ok(match t {
                "camera" | "viewer" | "us" | "toward camera" | "towards camera" => Target::Camera,
                "north" => Target::Direction(Vec3::new(0.0, 0.0, -1.0)),
                "south" => Target::Direction(Vec3::new(0.0, 0.0, 1.0)),
                "east" => Target::Direction(Vec3::new(1.0, 0.0, 0.0)),
                "west" => Target::Direction(Vec3::new(-1.0, 0.0, 0.0)),
                _ => Target::Entity(s.trim().to_string()),
            })
        }
        _ => units::parse_point3(v).map(Target::Point),
    }
}

fn read_scale(v: &Node) -> Result<Vec3, String> {
    match v {
        Node::List(items) if items.len() == 3 => {
            let s: Vec<f64> = items
                .iter()
                .map(|i| i.as_f64().ok_or("scale factors are numbers"))
                .collect::<Result<_, _>>()?;
            Ok(Vec3::new(s[0], s[1], s[2]))
        }
        _ => v
            .as_f64()
            .map(Vec3::splat)
            .ok_or_else(|| "scale is a number or [x, y, z]".into()),
    }
}

type EdgeSpec = (Option<f64>, Vec<Appearance>);

fn read_edges(v: &Node, at: &str, defs: &Definitions, r: &mut Report) -> Option<EdgeSpec> {
    match v {
        Node::Bool(false) | Node::Null => None,
        Node::Bool(true) => Some((None, Vec::new())),
        Node::Str(_) => Some((None, vec![read_material(v, at, defs, r)])),
        Node::Map(m) => {
            let (mut thickness, mut mats) = (None, Vec::new());
            for (k, x) in m {
                let here = format!("{at}.{k}");
                match k.as_str() {
                    "thickness" | "width" => match units::parse_length(x) {
                        Ok(t) => thickness = Some(t),
                        Err(e) => r.push(Kind::Error, here, e),
                    },
                    "material" | "is" => mats.push(read_material(x, &here, defs, r)),
                    "materials" | "colors" => match x {
                        Node::List(items) => {
                            for (i, item) in items.iter().enumerate() {
                                mats.push(read_material(item, &format!("{here}[{i}]"), defs, r));
                            }
                        }
                        _ => r.push(Kind::Error, here, "expected a list"),
                    },
                    other => r.push(
                        Kind::Unknown,
                        here,
                        unknown_word(other, &["thickness", "material", "materials"]),
                    ),
                }
            }
            Some((thickness, mats))
        }
        other => {
            r.push(
                Kind::Error,
                at,
                format!("expected edge settings, found {}", other.kind()),
            );
            None
        }
    }
}

fn read_object(
    path: &str,
    i: usize,
    item: &Node,
    defs: &Definitions,
    r: &mut Report,
    depth: usize,
) -> Option<Pending> {
    let Some(fields) = as_fields(item) else {
        r.push(
            Kind::Error,
            path,
            format!("expected an object, found {}", item.kind()),
        );
        return None;
    };
    let fields = expand_template(fields, defs, path, r, depth);
    let at_key = |k: &str| format!("{path}.{k}");

    let mut name = None;
    let mut look = Appearance::default();
    let mut overrides = Appearance::default();
    let mut shape: Option<ShapeWord> = None;
    let mut noun: Option<String> = None;
    let mut size_word: Option<f64> = None;
    let mut rounded = false;
    let mut build: Option<BuildWord> = None;
    let mut word_orientation: Option<(f64, f64, f64)> = None;
    let mut size: Option<Vec3> = None;
    let mut at = None;
    let mut euler = (0.0, 0.0, 0.0);
    let mut axes: Option<Orientation> = None;
    let mut facing = None;
    let mut scale = Vec3::splat(1.0);
    let (mut top, mut tube, mut corner, mut thickness, mut sides, mut angle4d) =
        (None, None, None, None, None, None);
    let mut edges: Option<EdgeSpec> = None;
    let mut combine: Option<(CombineOp, Vec<Entity>)> = None;
    let mut group: Option<Vec<Entity>> = None;
    let mut blend = 0.1;

    for (key, value) in &fields {
        let here = at_key(key);
        let res: Result<(), String> = match key.as_str() {
            "name" => value
                .as_str()
                .map(|s| name = Some(s.to_string()))
                .ok_or_else(|| "expected text".into()),
            "use" => Ok(()),
            "is" | "shape" | "looks" => match value.as_str() {
                Some(s) => {
                    let p = phrase::read_with(s, defs);
                    report_phrase(&p, &here, r, true);
                    look.merge(&p.appearance);
                    shape = p.shape.or(shape);
                    size_word = p.scale.or(size_word);
                    rounded |= p.rounded;
                    build = p.build.or(build);
                    word_orientation = p.orientation.or(word_orientation);
                    if let Some(n) = p.unknown_noun() {
                        noun = Some(n.to_string());
                    }
                    Ok(())
                }
                None => Err(format!("expected words, found {}", value.kind())),
            },
            "material" | "finish" => {
                let m = read_material(value, &here, defs, r);
                look.merge(&m);
                Ok(())
            }
            "color" | "colour" => color::parse_color(value).map(|c| {
                overrides.color = Some(c);
                overrides.color_name = value.as_str().map(str::to_lowercase);
            }),
            "roughness" => value
                .as_f64()
                .map(|v| overrides.roughness = Some(v.clamp(0.0, 1.0)))
                .ok_or_else(|| "roughness is a number from 0 (mirror) to 1 (chalk)".into()),
            "glow" | "brightness" => value
                .as_f64()
                .map(|v| overrides.glow = Some(v))
                .ok_or_else(|| "glow is a number (about 1–20)".into()),
            "temperature" => units::parse_kelvin(value).map(|k| overrides.kelvin = Some(k)),
            "at" | "center" | "position" => units::parse_point(value).map(|p| at = Some(p)),
            "size" => units::parse_size(value).map(|s| size = Some(s)),
            "radius" | "diameter" => units::parse_length(value).map(|d| {
                let d = if key == "radius" { 2.0 * d } else { d };
                let mut s = size.unwrap_or(Vec3::splat(d));
                s.x = d;
                s.z = d;
                size = Some(s);
            }),
            "width" | "height" | "depth" => units::parse_length(value).map(|d| {
                let mut s = size.unwrap_or(Vec3::splat(d));
                match key.as_str() {
                    "width" => s.x = d,
                    "height" => s.y = d,
                    _ => s.z = d,
                }
                size = Some(s);
            }),
            "scale" => read_scale(value).map(|s| scale = s),
            "rotate" | "rotation" => read_rotation(value, &mut euler).map(|o| axes = o.or(axes)),
            "yaw" => units::parse_degrees(value).map(|d| euler.0 = d),
            "pitch" => units::parse_degrees(value).map(|d| euler.1 = d),
            "roll" => units::parse_degrees(value).map(|d| euler.2 = d),
            "facing" => read_facing(value).map(|t| facing = Some(t)),
            "top_diameter" => units::parse_length(value).map(|d| top = Some(d)),
            "top_radius" => units::parse_length(value).map(|d| top = Some(2.0 * d)),
            "tube" => units::parse_length(value).map(|d| tube = Some(d)),
            "corner_radius" | "rounding" => units::parse_length(value).map(|d| {
                corner = Some(d);
                rounded = true;
            }),
            "sides" => value
                .as_f64()
                .filter(|n| *n >= 3.0)
                .map(|n| sides = Some(n as u32))
                .ok_or_else(|| "sides is a whole number, 3 or more".into()),
            "hollow" => match value {
                Node::Bool(b) => {
                    build = Some(if *b {
                        BuildWord::Hollow
                    } else {
                        BuildWord::Solid
                    });
                    Ok(())
                }
                _ => units::parse_length(value).map(|t| {
                    build = Some(BuildWord::Hollow);
                    thickness = Some(t);
                }),
            },
            "thickness" | "wall" => units::parse_length(value).map(|t| thickness = Some(t)),
            "wireframe" | "edges_only" => {
                if matches!(value, Node::Bool(true)) {
                    build = Some(BuildWord::Wireframe);
                }
                Ok(())
            }
            "edges" => {
                edges = read_edges(value, &here, defs, r);
                Ok(())
            }
            "union" | "merge" | "difference" | "intersection" | "blend" => {
                let op = match key.as_str() {
                    "difference" => CombineOp::Difference,
                    "intersection" => CombineOp::Intersection,
                    "blend" => CombineOp::Blend,
                    _ => CombineOp::Union,
                };
                let parts = read_objects(value, &here, defs, r, depth + 1);
                combine = Some((op, place(parts, 0.0, &here, false, r)));
                Ok(())
            }
            "blend_radius" => units::parse_length(value).map(|b| blend = b),
            "group" | "parts" => {
                let children = read_objects(value, &here, defs, r, depth + 1);
                group = Some(place(children, 0.0, &here, true, r));
                Ok(())
            }
            "angle_4d" => units::parse_degrees(value).map(|a| angle4d = Some(a)),
            "transform" => {
                r.push(
                    Kind::NotYet,
                    &here,
                    "ordered transform lists; use rotate, scale and at for now",
                );
                Ok(())
            }
            other => {
                r.push(
                    Kind::Unknown,
                    &here,
                    format!(
                        "{} is not an object setting",
                        unknown_word(other, OBJECT_KEYS)
                    ),
                );
                Ok(())
            }
        };
        if let Err(e) = res {
            r.push(Kind::Error, here, e);
        }
    }
    look.merge(&overrides);

    let mut placeholder_for = None;
    let form = match (combine, group) {
        (Some(_), Some(_)) => {
            r.push(
                Kind::Error,
                path,
                "an object can combine shapes or group objects, not both",
            );
            return None;
        }
        (Some((op, parts)), None) => Form::Combine { op, parts, blend },
        (None, Some(children)) => Form::Group(children),
        (None, None) => match shape {
            Some(ShapeWord::Sphere) => Form::Sphere,
            Some(ShapeWord::Box | ShapeWord::Cube) if rounded => Form::RoundedBox {
                corner: corner.unwrap_or(0.0),
            },
            Some(ShapeWord::Box | ShapeWord::Cube) => Form::Box,
            Some(ShapeWord::Prism) => Form::Polyhedron(Solid::Prism {
                sides: sides.unwrap_or(3),
            }),
            Some(ShapeWord::Cylinder) => Form::Cylinder,
            Some(ShapeWord::Cone) => Form::Cone {
                top: top.unwrap_or(0.0),
            },
            Some(ShapeWord::Torus) => Form::Torus {
                tube: tube.unwrap_or(0.0),
            },
            Some(ShapeWord::Capsule) => Form::Capsule,
            Some(ShapeWord::Disc) => Form::Disc,
            Some(ShapeWord::Pyramid) => Form::Polyhedron(Solid::Pyramid {
                sides: sides.unwrap_or(4),
            }),
            Some(ShapeWord::Tetrahedron) => Form::Polyhedron(Solid::Tetrahedron),
            Some(ShapeWord::Octahedron) => Form::Polyhedron(Solid::Octahedron),
            Some(ShapeWord::Dodecahedron) => Form::Polyhedron(Solid::Dodecahedron),
            Some(ShapeWord::Icosahedron) => Form::Polyhedron(Solid::Icosahedron),
            Some(ShapeWord::Hypercube) => Form::Hypercube {
                angle: angle4d.unwrap_or(10.0),
            },
            Some(ShapeWord::Ground) => {
                r.push(
                    Kind::Warning,
                    path,
                    "the floor goes in `ground:`, not in objects; skipped",
                );
                return None;
            }
            None => match &noun {
                Some(n) => {
                    r.push(
                        Kind::Placeholder,
                        path,
                        format!("'{n}' isn't known yet; drawn as a box"),
                    );
                    placeholder_for = Some(n.clone());
                    Form::Box
                }
                None => {
                    r.push(Kind::Invented, path, "no shape given; drawn as a sphere");
                    Form::Sphere
                }
            },
        },
    };
    if placeholder_for.is_some() && look.color.is_none() && look.surface.is_none() {
        look.color = Some([0.75, 0.2, 0.55]);
        look.color_name = Some("placeholder pink".into());
    }

    let is_container = matches!(form, Form::Group(_) | Form::Combine { .. });
    let base = match &form {
        Form::Polyhedron(Solid::Prism { .. } | Solid::Pyramid { .. }) => Vec3::new(1.0, 0.8, 1.0),
        Form::Capsule => Vec3::new(0.4, 1.0, 0.4),
        Form::Disc => Vec3::new(1.0, 0.0, 1.0),
        _ => Vec3::splat(1.0),
    };
    let size = match size {
        Some(s) => s,
        None => {
            let s = base * size_word.unwrap_or(1.0);
            if !is_container {
                r.push(Kind::Invented, at_key("size"), format!("{:.2} m", s.x));
            }
            s
        }
    };
    let min_dim = [size.x, size.y, size.z]
        .into_iter()
        .filter(|d| *d > 0.0)
        .fold(f64::INFINITY, f64::min);
    let form = match form {
        Form::Torus { tube } if tube <= 0.0 => Form::Torus {
            tube: size.x * 0.25,
        },
        Form::RoundedBox { corner } if corner <= 0.0 => Form::RoundedBox {
            corner: min_dim * 0.1,
        },
        f => f,
    };

    let mut construction = match build {
        Some(BuildWord::Hollow) => {
            let t = thickness.unwrap_or_else(|| {
                let t = (min_dim * 0.05).max(0.002);
                r.push(
                    Kind::Invented,
                    at_key("thickness"),
                    format!("walls {t:.3} m thick"),
                );
                t
            });
            Construction::Hollow { thickness: t }
        }
        Some(BuildWord::Wireframe) => Construction::EdgesOnly,
        _ => Construction::Solid,
    };
    if matches!(form, Form::Hypercube { .. }) {
        construction = Construction::EdgesOnly;
    }
    if construction == Construction::EdgesOnly && !form.has_corners() {
        r.push(
            Kind::Warning,
            path,
            format!("a {} has no edges to draw; drawn solid", form.label()),
        );
        construction = Construction::Solid;
    }
    if matches!(construction, Construction::Hollow { .. })
        && matches!(form, Form::Disc | Form::Group(_))
    {
        r.push(
            Kind::Warning,
            path,
            format!("a {} can't be hollow; drawn solid", form.label()),
        );
        construction = Construction::Solid;
    }
    let default_rod = size.x.max(size.y) * 0.02;
    let edges = if !form.has_corners() {
        if edges.is_some() {
            r.push(
                Kind::Warning,
                at_key("edges"),
                format!("a {} has no edges; ignored", form.label()),
            );
        }
        None
    } else {
        match (edges, construction) {
            (Some((t, materials)), _) => Some(Edges {
                thickness: t.unwrap_or(default_rod),
                materials,
            }),
            (None, Construction::EdgesOnly) => Some(Edges {
                thickness: default_rod,
                materials: Vec::new(),
            }),
            (None, _) => None,
        }
    };

    let orientation = match (axes, word_orientation) {
        (Some(a), _) => a,
        (None, Some((y, p, ro))) if euler == (0.0, 0.0, 0.0) => Orientation::Euler {
            yaw: y,
            pitch: p,
            roll: ro,
        },
        _ => Orientation::Euler {
            yaw: euler.0,
            pitch: euler.1,
            roll: euler.2,
        },
    };

    let name = name
        .or_else(|| placeholder_for.clone())
        .unwrap_or_else(|| format!("object {}", i + 1));
    let mut entity = Entity::new(name, form, size);
    entity.scale = scale;
    entity.orientation = orientation;
    entity.facing = facing;
    entity.appearance = look;
    entity.construction = construction;
    entity.edges = edges;
    entity.placeholder_for = placeholder_for;
    Some(Pending { entity, at })
}

/// Resolves positions relative to the parent: given, resting on `floor`, or
/// (when `row`) laid out in a row clear of placed objects; otherwise at the origin.
fn place(pending: Vec<Pending>, floor: f64, path: &str, row: bool, r: &mut Report) -> Vec<Entity> {
    let extent = |e: &Entity| {
        let mut probe = e.clone();
        probe.center = Vec3::ZERO;
        probe.placed_bounds()
    };
    let unplaced: Vec<usize> = pending
        .iter()
        .enumerate()
        .filter(|(_, p)| p.at.is_none())
        .map(|(i, _)| i)
        .collect();
    let spacing = unplaced
        .iter()
        .map(|&i| {
            let (lo, hi) = extent(&pending[i].entity);
            hi.x - lo.x
        })
        .fold(0.0, f64::max)
        + 0.5;
    let placed_right = pending
        .iter()
        .filter_map(|p| p.at.map(|(x, _, _)| x + extent(&p.entity).1.x))
        .fold(f64::NEG_INFINITY, f64::max);
    let row_start = if placed_right.is_finite() {
        placed_right + spacing
    } else {
        -(unplaced.len().saturating_sub(1) as f64) * spacing / 2.0
    };
    pending
        .into_iter()
        .enumerate()
        .map(|(i, p)| {
            let mut e = p.entity;
            let rest = floor - extent(&e).0.y;
            e.center = match p.at {
                Some((x, Some(y), z)) => Vec3::new(x, y, z),
                Some((x, None, z)) => Vec3::new(x, rest, z),
                None if row => {
                    let slot = unplaced.iter().position(|&u| u == i).unwrap_or(0);
                    r.push(
                        Kind::Invented,
                        format!("{path}[{i}].at"),
                        "placed in a row on the ground, clear of placed objects",
                    );
                    Vec3::new(row_start + slot as f64 * spacing, rest, 0.0)
                }
                None => Vec3::ZERO,
            };
            e
        })
        .collect()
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
    const KEYS: &[&str] = &["position", "look_at", "lens", "f_stop", "focus", "roll"];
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
            other => {
                r.push(
                    Kind::Unknown,
                    &here,
                    format!("{} is not a camera setting", unknown_word(other, KEYS)),
                );
                Ok(())
            }
        };
        if let Err(e) = result {
            r.push(Kind::Error, here, e);
        }
    }
    c
}

fn read_ground(key: &str, value: &Node, defs: &Definitions, r: &mut Report) -> Option<Ground> {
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
            let p = phrase::read_with(s, defs);
            report_phrase(&p, key, r, false);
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
                    "is" | "material" | "looks" => {
                        let a = read_material(v, &here, defs, r);
                        g.appearance.merge(&a);
                    }
                    "color" | "colour" => match color::parse_color(v) {
                        Ok(c) => {
                            g.appearance.color = Some(c);
                            g.appearance.color_name = v.as_str().map(str::to_lowercase);
                        }
                        Err(e) => r.push(Kind::Error, here, e),
                    },
                    "checker" | "checkered" => g.appearance.checker = matches!(v, Node::Bool(true)),
                    other => r.push(
                        Kind::Unknown,
                        here,
                        format!(
                            "{} is not a ground setting",
                            unknown_word(other, &["height", "material", "color", "checker"])
                        ),
                    ),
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
                    let known = ["clear", "overcast", "sunset", "night", "none"];
                    r.push(
                        Kind::Unknown,
                        "sky",
                        format!(
                            "{} (known: {}); using a clear sky",
                            unknown_word(&t, &known),
                            known.join(", ")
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
                    other => {
                        r.push(
                            Kind::Unknown,
                            &here,
                            unknown_word(other, &["horizon", "zenith", "color", "brightness"]),
                        );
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
    const KEYS: &[&str] = &[
        "width",
        "height",
        "seed",
        "samples",
        "bounces",
        "exposure",
        "quality",
        "style",
        "variation",
    ];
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
            "clamp" | "firefly_clamp" => num.map_or_else(&mut need_number, |n| o.clamp = n.max(0.0)),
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
                Some(st @ ("stylized" | "painterly" | "impressionist" | "pointillist" | "lithograph" | "sketch" | "voxel")) => r.push(
                    Kind::NotYet,
                    &here,
                    format!("{st} rendering; rendered realistic"),
                ),
                _ => r.push(
                    Kind::Unknown,
                    &here,
                    "known styles: realistic, stylized, painterly, impressionist, pointillist, lithograph, sketch, voxel",
                ),
            },
            "variation" => r.push(
                Kind::NotYet,
                &here,
                "variations need interpretation choices (M3)",
            ),
            other => r.push(
                Kind::Unknown,
                &here,
                format!("{} is not a render setting", unknown_word(other, KEYS)),
            ),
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
        assert_eq!(ball.form, Form::Sphere);
        assert!((ball.size.x - 0.6096).abs() < 1e-9);
        assert_eq!(ball.appearance.color_name.as_deref(), Some("gold"));
        let lamp = w.entity("lamp").unwrap();
        assert!(
            (lamp.center.y - 0.1).abs() < 1e-9,
            "[x, z] rests on the ground"
        );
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
             objects:\n  - a weathered teak bench\n  - name: thing\n    sparkle: lots\n    colr: red\n",
        )
        .unwrap();
        assert_eq!(w.prose.len(), 1);
        assert_eq!(kinds(&r, Kind::NotYet).len(), 1);
        let unknown = kinds(&r, Kind::Unknown);
        assert!(
            unknown[0].starts_with("wibble: 'wibble' is not a section"),
            "{unknown:?}"
        );
        assert_eq!(unknown[1], "objects[0].is: 'weathered'");
        assert_eq!(unknown[2], "objects[0].is: 'teak' (did you mean 'teal'?)");
        assert_eq!(
            unknown[3],
            "objects[1].sparkle: 'sparkle' is not an object setting"
        );
        assert_eq!(
            unknown[4],
            "objects[1].colr: 'colr' (did you mean 'color'?) is not an object setting"
        );
        assert_eq!(
            kinds(&r, Kind::Placeholder),
            ["objects[0]: 'bench' isn't known yet; drawn as a box"]
        );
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

    #[test]
    fn rotation_scale_and_facing() {
        let (w, r) = load(
            "objects:\n\
             - name: a\n  is: box\n  rotate: {yaw: 30, pitch: -10}\n  scale: [1, 2, 1]\n  at: [0, 0]\n\
             - name: b\n  is: cube\n  rotate: [0, 45, 0]\n  facing: camera\n\
             - name: c\n  is: a cone upside down\n",
        )
        .unwrap();
        assert!(!r.has_errors(), "{r}");
        let a = w.entity("a").unwrap();
        assert_eq!(
            a.orientation,
            Orientation::Euler {
                yaw: 30.0,
                pitch: -10.0,
                roll: 0.0
            }
        );
        assert_eq!(a.scale, Vec3::new(1.0, 2.0, 1.0));
        let b = w.entity("b").unwrap();
        assert_eq!(b.orientation, Orientation::Axes(Vec3::new(0.0, 45.0, 0.0)));
        assert_eq!(b.facing, Some(Target::Camera));
        assert_eq!(
            w.entity("c").unwrap().orientation,
            Orientation::Euler {
                yaw: 0.0,
                pitch: 0.0,
                roll: 180.0
            }
        );
    }

    #[test]
    fn scaled_objects_rest_on_the_ground() {
        let (w, _) = load("objects:\n  - is: box\n    scale: [1, 2, 1]\n    at: [0, 0]\n").unwrap();
        assert!((w.entities[0].center.y - 1.0).abs() < 1e-9);
    }

    #[test]
    fn shapes_construction_and_edges() {
        let (w, r) = load(
            "objects:\n\
             - name: neon cube\n  is: a hollow glass cube\n  thickness: 1 cm\n  edges: {thickness: 2 cm, materials: [red neon, green neon, blue neon]}\n\
             - name: d\n  is: a wireframe brass dodecahedron\n\
             - name: h\n  is: a glowing hypercube\n\
             - name: p\n  is: a hexagonal pyramid\n  sides: 6\n\
             - name: s\n  is: a wireframe sphere\n",
        )
        .unwrap();
        let cube = w.entity("neon cube").unwrap();
        assert_eq!(cube.construction, Construction::Hollow { thickness: 0.01 });
        assert_eq!(cube.edges.as_ref().unwrap().materials.len(), 3);
        assert_eq!(w.entity("d").unwrap().construction, Construction::EdgesOnly);
        assert_eq!(w.entity("h").unwrap().form, Form::Hypercube { angle: 10.0 });
        assert_eq!(
            w.entity("p").unwrap().form,
            Form::Polyhedron(Solid::Pyramid { sides: 6 })
        );
        assert_eq!(w.entity("s").unwrap().construction, Construction::Solid);
        assert!(
            r.of(Kind::Warning)
                .any(|e| e.message.contains("sphere has no edges"))
        );
        assert!(
            r.of(Kind::Unknown)
                .any(|e| e.message.contains("'hexagonal'"))
        );
    }

    #[test]
    fn combine_group_and_define() {
        let (w, r) = load(
            "define:\n\
             \x20 materials:\n    old brass: { base: brass, roughness: 0.45 }\n\
             \x20 objects:\n    stool:\n      group:\n        - { name: seat, is: oak cylinder, at: [0, 0.7, 0], size: [0.36, 0.03, 0.36] }\n        - { name: leg, is: old brass cylinder, at: [0, 0.35, 0], size: [0.03, 0.7, 0.03] }\n\
             objects:\n\
             - name: bowl\n  is: glazed blue ceramic\n  difference:\n    - sphere\n    - { is: sphere, diameter: 0.9, at: [0, 0.05, 0] }\n\
             - name: left stool\n  is: a stool\n  at: [-2, 0]\n",
        )
        .unwrap();
        assert!(!r.has_errors(), "{r}");
        let bowl = w.entity("bowl").unwrap();
        assert!(
            matches!(&bowl.form, Form::Combine { op: CombineOp::Difference, parts, .. } if parts.len() == 2)
        );
        let stool = w.entity("left stool").unwrap();
        assert!(matches!(&stool.form, Form::Group(c) if c.len() == 2));
        assert_eq!(w.entity("leg").unwrap().appearance.roughness, Some(0.45));
        assert!(
            stool.center.y.abs() < 1e-9,
            "the stool's lowest point rests on the floor: {}",
            stool.center.y
        );
        assert!(r.of(Kind::Unknown).any(|e| e.message.contains("'oak'")));
    }

    #[test]
    fn material_maps_and_dispersion() {
        let (w, r) =
            load("objects:\n  - is: prism\n    material: { ior: flint, dispersion: 20 }\n  - is: cube\n    material: { metalic: 1 }\n")
                .unwrap();
        let (ior, _) = w.entities[0].appearance.ior.unwrap();
        assert!(ior.at(420.0) - ior.at(680.0) > 0.03);
        assert!(
            r.of(Kind::Unknown)
                .any(|e| e.message.contains("did you mean 'metallic'"))
        );
    }

    #[test]
    fn typo_corrections_are_reported() {
        let (w, r) = load("objects:\n  - a polishd copper dodecahedrn\n").unwrap();
        assert!(matches!(
            w.entities[0].form,
            Form::Polyhedron(Solid::Dodecahedron)
        ));
        assert_eq!(r.of(Kind::Warning).count(), 2);
    }
}
