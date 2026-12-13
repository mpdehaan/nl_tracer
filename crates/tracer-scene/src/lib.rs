//! Scene files and the semantic scene graph between language and rendering.
//!
//! `load` reads a scene file into a [`World`] (what the file means) and a
//! [`Report`] (everything not understood, not supported yet, stood in for or
//! invented). `compile` turns a `World` into a render scene.

pub mod appearance;
pub mod build;
pub mod color;
pub mod font;
pub mod load;
pub mod node;
pub mod phrase;
pub mod prose;
pub mod relation;
pub mod repeat;
pub mod report;
pub mod scene_file;
pub mod solids;
pub mod solve;
pub mod units;
pub mod wishlist;
pub mod world;

pub use build::{Compiled, compile};
pub use load::load;
pub use prose::Understanding;
pub use report::{Kind, Report};
pub use world::World;

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// Every example must load: no YAML errors and no field errors. Unknown
    /// words are expected; they are the vocabulary to-do list.
    #[test]
    fn all_examples_load() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        let mut count = 0;
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "yml") {
                let src = std::fs::read_to_string(&path).unwrap();
                let (w, mut r) =
                    load(&src, None).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                compile(&w, &mut r);
                assert!(!r.has_errors(), "{}:\n{r}", path.display());
                count += 1;
            }
        }
        assert!(count >= 17);
    }
}
