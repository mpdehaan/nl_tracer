//! The prose compiler: scene descriptions in words (`scene:`, `details:`)
//! into the exact keys a person could write, so prose and keys reach the
//! scene graph by one path. `compile` reads a scene file; `tracer-scene`
//! loads what it writes.

pub mod compile;
pub mod prose;

pub use compile::{Compiled, compile};
