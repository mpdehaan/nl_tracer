//! Paraphrase corpora: many ways a person might describe one example scene.
//! Each corpus in `tests/paraphrases/` names its example, whose variations
//! are scene files in `examples/fuzziness/<corpus>/`: every `same-` file (and
//! every scene the corpus's `combine` lists make) should mean exactly what the
//! example means, and every `near-miss-` file must not. `loose-` files are
//! vaguer: they are scored by the facts they share with the example (see
//! `facts`), and the scores are printed. The number understood is a score
//! that must not fall below the corpus's `minimum`.
//!
//! `cargo test -p tracer-lang --test paraphrases -- --nocapture` prints each corpus's score and the first
//! difference of each scene not understood.

mod facts;

use facts::Score;
use std::path::{Path, PathBuf};
use tracer_scene::node::{self, Node};
use tracer_scene::world::{Target, World};

/// How many scenes the `combine` lists make per corpus.
const COMBINATIONS: usize = 64;

/// What a scene means, as comparable lines: each object (shape, place, size,
/// look), the floor and the camera.
fn meaning(src: &str) -> Vec<String> {
    let Some(w) = load(src) else {
        return vec!["(does not load)".into()];
    };
    let mut lines: Vec<String> = facts::leaves(&w).iter().map(object_line).collect();
    lines.sort();
    lines.push(match &w.ground {
        Some(g) => format!(
            "floor: {:?} {:?}",
            g.appearance.surface,
            rounded3(g.appearance.color)
        ),
        None => "floor: none".into(),
    });
    lines.push(camera_line(&w));
    lines
}

fn rounded(v: f64) -> String {
    format!("{:.2}", if v.abs() < 0.005 { 0.0 } else { v })
}

fn rounded3(c: Option<[f64; 3]>) -> String {
    c.map_or("-".into(), |[a, b, d]| {
        format!("({}, {}, {})", rounded(a), rounded(b), rounded(d))
    })
}

fn object_line(leaf: &facts::Leaf) -> String {
    let (e, lo, hi) = (leaf.entity, leaf.lo, leaf.hi);
    let a = &e.appearance;
    format!(
        "{} center ({}, {}, {}) extent ({}, {}, {}) {:?} {} {}",
        e.form.label(),
        rounded(leaf.center.x),
        rounded(leaf.center.y),
        rounded(leaf.center.z),
        rounded(hi.x - lo.x),
        rounded(hi.y - lo.y),
        rounded(hi.z - lo.z),
        a.surface,
        rounded3(a.color),
        a.ior.map_or("-", |(_, name)| name),
    )
}

fn camera_line(w: &World) -> String {
    let point =
        |p: tracer_render::Vec3| format!("({}, {}, {})", rounded(p.x), rounded(p.y), rounded(p.z));
    let look = match &w.camera.look_at {
        Some(Target::Point(p)) => point(*p),
        Some(Target::Entity(name)) => w
            .entity(name)
            .map_or(format!("'{name}'"), |e| point(e.center)),
        Some(other) => format!("{other:?}"),
        None => "-".into(),
    };
    format!(
        "camera: from {} at {look}",
        w.camera.position.map_or("-".into(), point)
    )
}

/// A scene file compiled and loaded, as tracer reads it; `None` when it is
/// not a YAML file.
fn load(src: &str) -> Option<World> {
    let compiled = tracer_lang::compile(src, None).ok()?;
    Some(tracer_scene::load::load_document(&compiled.document, &compiled.origins).0)
}

/// How well a scene's facts match the reference's; a scene that does not
/// load has none.
fn score(reference: &str, src: &str) -> Score {
    let want = load(reference).expect("the reference loads");
    let want_facts = facts::facts(&want, &facts::identities(&want, &want));
    let got_facts = load(src).map_or(Vec::new(), |got| {
        facts::facts(&got, &facts::identities(&want, &got))
    });
    Score::new(&want_facts, &got_facts)
}

/// The first line where two meanings differ, for the printout.
fn first_difference(want: &[String], got: &[String]) -> String {
    for (i, w) in want.iter().enumerate() {
        match got.get(i) {
            Some(g) if g == w => {}
            Some(g) => return format!("wanted  {w}\n          got     {g}"),
            None => return format!("wanted  {w}\n          got     (nothing)"),
        }
    }
    format!(
        "extra   {}",
        got.get(want.len()).cloned().unwrap_or_default()
    )
}

struct Corpus {
    name: String,
    reference: String,
    minimum: usize,
    /// (file name, scene file text) of each `same-` and `near-miss-` file.
    same: Vec<(String, String)>,
    near_misses: Vec<(String, String)>,
    loose: Vec<(String, String)>,
    combine: Vec<Vec<String>>,
}

fn strings(n: Option<&Node>) -> Vec<String> {
    match n {
        Some(Node::List(items)) => items
            .iter()
            .filter_map(|i| i.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

fn read_corpus(path: &Path) -> Corpus {
    let src = std::fs::read_to_string(path).unwrap();
    let root = node::parse(&src).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let name = path.file_stem().unwrap().to_string_lossy().into_owned();
    let mut files: Vec<PathBuf> = std::fs::read_dir(examples.join("fuzziness").join(&name))
        .map(|d| d.map(|e| e.unwrap().path()).collect())
        .unwrap_or_default();
    files.sort();
    let scenes = |prefix: &str| -> Vec<(String, String)> {
        files
            .iter()
            .filter_map(|f| {
                let file = f.file_name()?.to_string_lossy().into_owned();
                file.starts_with(prefix)
                    .then(|| (file, std::fs::read_to_string(f).unwrap()))
            })
            .collect()
    };
    let reference_file = root
        .get("reference")
        .and_then(Node::as_str)
        .expect("reference: <example file>");
    let reference = std::fs::read_to_string(examples.join(reference_file)).unwrap();
    let combine = root
        .get("combine")
        .and_then(Node::entries)
        .map(|e| e.iter().map(|(_, v)| strings(Some(v))).collect())
        .unwrap_or_default();
    Corpus {
        name,
        reference,
        minimum: root.get("minimum").and_then(Node::as_f64).unwrap_or(0.0) as usize,
        same: scenes("same-"),
        near_misses: scenes("near-miss-"),
        loose: scenes("loose-"),
        combine,
    }
}

/// Scenes made by joining one phrasing of each fact; each combination steps
/// through the lists at a different rate, so all phrasings appear.
fn combinations(lists: &[Vec<String>]) -> Vec<String> {
    if lists.iter().any(Vec::is_empty) || lists.is_empty() {
        return Vec::new();
    }
    const STEPS: [usize; 8] = [1, 3, 5, 7, 11, 13, 17, 19];
    (0..COMBINATIONS)
        .map(|k| {
            lists
                .iter()
                .enumerate()
                .map(|(i, l)| l[(k * STEPS[i % STEPS.len()] + i) % l.len()].as_str())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

fn as_scene(prose: &str) -> String {
    tracer_scene::scene_file::SceneFile::from_prose(prose).to_yaml()
}

fn corpora() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/paraphrases");
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "yml"))
        .collect();
    files.sort();
    files
}

#[test]
fn an_example_has_all_its_own_facts() {
    for path in corpora() {
        let c = read_corpus(&path);
        let own = score(&c.reference, &c.reference);
        assert!(own.wanted > 0, "{}: no facts", c.name);
        assert!(own.is_perfect(), "{}", c.name);
    }
}

#[test]
fn paraphrases_mean_the_same_scene() {
    let mut failures = Vec::new();
    for path in corpora() {
        let c = read_corpus(&path);
        let want = meaning(&c.reference);
        let generated = combinations(&c.combine);
        // Every scene as a whole scene file: the folder's files as they are,
        // the combined phrasings as prose.
        let scenes: Vec<(String, String)> = c
            .same
            .iter()
            .cloned()
            .chain(
                generated
                    .iter()
                    .enumerate()
                    .map(|(i, s)| (format!("combined[{i}]"), as_scene(s))),
            )
            .collect();
        let mut understood = 0;
        println!("\n{}: {} scenes", c.name, scenes.len());
        for (label, scene) in &scenes {
            let got = meaning(scene);
            if got == want {
                understood += 1;
            } else {
                let score = score(&c.reference, scene);
                println!("  {label}: {score}\n    {}", first_difference(&want, &got));
            }
        }
        let mut confused = 0;
        for (file, scene) in &c.near_misses {
            if meaning(scene) == want {
                confused += 1;
                println!("  {file}: read as the same scene");
            }
            if score(&c.reference, scene).is_perfect() {
                failures.push(format!("{}: {file} has the example's facts", c.name));
            }
        }
        for (file, scene) in &c.loose {
            println!("  {file}: {}", score(&c.reference, scene));
        }
        println!(
            "{}: {understood} of {} understood (minimum {}); {confused} near misses confused",
            c.name,
            scenes.len(),
            c.minimum
        );
        if understood < c.minimum {
            failures.push(format!(
                "{}: {understood} understood, below the minimum {}",
                c.name, c.minimum
            ));
        }
        if confused > 0 {
            failures.push(format!(
                "{}: {confused} near misses read as the same scene",
                c.name
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
