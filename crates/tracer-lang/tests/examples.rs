//! Every example compiles, loads and builds without errors, and its compiled
//! file means the same as the example: written out as YAML and read back, it
//! gives the same scene.

use std::path::{Path, PathBuf};
use tracer_scene::load::{load, load_document};

/// At least this many examples exist; fewer means the folder was not found.
const FEWEST_EXAMPLES: usize = 17;

fn examples() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "yml"))
        .collect();
    files.sort();
    assert!(files.len() >= FEWEST_EXAMPLES, "{} examples", files.len());
    files
}

#[test]
fn every_example_compiles_loads_and_builds() {
    for path in examples() {
        let src = std::fs::read_to_string(&path).unwrap();
        let compiled =
            tracer_lang::compile(&src, None).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let (w, mut r) = load_document(&compiled.document, &compiled.origins);
        tracer_scene::build(&w, &mut r);
        assert!(
            !compiled.report.has_errors(),
            "{}:\n{}",
            path.display(),
            compiled.report
        );
        assert!(!r.has_errors(), "{}:\n{r}", path.display());
    }
}

#[test]
fn a_compiled_example_means_the_same_written_out() {
    for path in examples() {
        let src = std::fs::read_to_string(&path).unwrap();
        let compiled = tracer_lang::compile(&src, None).unwrap();
        let (direct, _) = load_document(&compiled.document, &compiled.origins);
        let written = compiled.document.to_yaml();
        let (read_back, _) =
            load(&written).unwrap_or_else(|e| panic!("{}: {e}\n{written}", path.display()));
        assert_eq!(
            direct.describe(),
            read_back.describe(),
            "{}:\n{written}",
            path.display()
        );
    }
}
