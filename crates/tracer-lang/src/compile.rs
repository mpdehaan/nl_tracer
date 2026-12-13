//! A scene file with prose, compiled into one of exact keys: the file's own
//! keys, with the objects, camera and floor the prose describes added.

use crate::prose::{self, Reading};
use tracer_scene::node::{self, Node};
use tracer_scene::report::{Kind, Report};
use tracer_scene::{Understanding, scene_file::Object};

/// The keys that hold prose.
const PROSE_KEYS: [&str; 2] = ["scene", "details"];

/// A compiled scene file and what compiling found.
#[derive(Debug, Default)]
pub struct Compiled {
    /// The scene file as exact keys only.
    pub document: Node,
    /// For each of the document's `objects:` in turn, where it was said
    /// ("objects[0]", "scene, sentence 2"), for the loader's report.
    pub origins: Vec<String>,
    /// What each part of the prose was read as, one line each, for `tracer explain`.
    pub read: Vec<String>,
    /// Sentences not understood at all: (where, text).
    pub unread: Vec<(String, String)>,
    pub report: Report,
}

/// Compiles the scene file `src`. `understanding` (from the command line) wins
/// over the file's `render: { understanding: … }`.
pub fn compile(src: &str, understanding: Option<Understanding>) -> Result<Compiled, String> {
    let root = node::parse(src)?;
    let mut out = Compiled::default();
    let Node::Map(entries) = &root else {
        out.document = root;
        return Ok(out);
    };
    let understanding = understanding.unwrap_or_else(|| {
        root.get("render")
            .and_then(|r| r.get("understanding"))
            .and_then(Node::as_str)
            .and_then(Understanding::from_word)
            .unwrap_or_default()
    });
    let mut said = Reading::default();
    for (key, value) in entries
        .iter()
        .filter(|(k, _)| PROSE_KEYS.contains(&k.as_str()))
    {
        read_prose(key, value, understanding, &mut said, &mut out.report);
    }
    let mut keys: Vec<(String, Node)> = entries
        .iter()
        .filter(|(k, _)| !PROSE_KEYS.contains(&k.as_str()))
        .cloned()
        .collect();
    add_objects(&mut keys, &said.objects, &mut out.origins);
    for (at, object) in &said.objects {
        out.read.push(format!("{at}: {}", object.to_node()));
    }
    // The file's own `camera:` and `ground:` win over the prose.
    if let Some(camera) = &said.camera {
        let camera = camera.to_node();
        out.read.push(format!("camera: {camera}"));
        add_unless_given(
            &mut keys,
            "camera",
            camera,
            "places the camera",
            &mut out.report,
        );
    }
    if let Some(ground) = &said.ground {
        out.read.push(format!("ground: {ground}"));
        let ground = ground.as_str().into();
        add_unless_given(
            &mut keys,
            "ground",
            ground,
            "describes the floor",
            &mut out.report,
        );
    }
    out.unread = said.unread;
    out.document = Node::Map(keys);
    Ok(out)
}

/// Appends the prose's objects after the file's own, noting where each came from.
fn add_objects(
    keys: &mut Vec<(String, Node)>,
    said: &[(String, Object)],
    origins: &mut Vec<String>,
) {
    let own = match keys.iter().position(|(k, _)| k == "objects") {
        Some(i) => i,
        None if said.is_empty() => return,
        None => {
            keys.push(("objects".into(), Node::List(Vec::new())));
            keys.len() - 1
        }
    };
    let Node::List(items) = &mut keys[own].1 else {
        // Not a list: the loader reports it; prose objects are kept out of it.
        return;
    };
    origins.extend((0..items.len()).map(|i| format!("objects[{i}]")));
    for (at, object) in said {
        items.push(object.to_node());
        origins.push(at.clone());
    }
}

fn add_unless_given(
    keys: &mut Vec<(String, Node)>,
    key: &str,
    value: Node,
    what: &str,
    r: &mut Report,
) {
    if keys
        .iter()
        .any(|(k, _)| k == key || (key == "ground" && k == "floor"))
    {
        r.push(
            Kind::Warning,
            key,
            format!("the prose also {what}; `{key}:` wins"),
        );
    } else {
        keys.push((key.into(), value));
    }
}

fn read_prose(
    key: &str,
    value: &Node,
    understanding: Understanding,
    said: &mut Reading,
    r: &mut Report,
) {
    let mut add = |at: String, text: &str, r: &mut Report| {
        let reading = prose::read(&at, text, understanding, r);
        said.objects.extend(reading.objects);
        said.unread.extend(reading.unread);
        if reading.camera.is_some() {
            said.camera = reading.camera;
        }
        if reading.ground.is_some() {
            said.ground = reading.ground;
        }
    };
    match value {
        Node::Str(s) => add(key.to_string(), s, r),
        Node::List(items) => {
            for (i, item) in items.iter().enumerate() {
                match item.as_str() {
                    Some(s) => add(format!("{key}[{i}]"), s, r),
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
