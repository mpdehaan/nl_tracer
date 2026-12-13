//! Scene files and the semantic scene graph between language and rendering.
//!
//! `load` reads a scene file into a [`World`] (what the file means) and a
//! [`Report`] (everything not understood, not supported yet, stood in for or
//! invented). `build` turns a `World` into a render scene.

pub mod appearance;
pub mod build;
pub mod color;
pub mod dictionary;
pub mod font;
pub mod lexicon;
pub mod load;
pub mod node;
pub mod phrase;
pub mod relation;
pub mod repeat;
pub mod report;
pub mod scene_file;
pub mod solids;
pub mod solve;
pub mod units;
pub mod wishlist;
pub mod world;

pub use build::{Built, build};
pub use load::load;
pub use report::{Kind, Report};
pub use scene_file::Understanding;
pub use world::World;
