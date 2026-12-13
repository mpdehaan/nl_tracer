//! Spectral path tracer: the light-transport layer of tracer.
//!
//! Conventions: meters, y-up, right-handed. Wavelengths are in nanometers,
//! [`spectrum::LAMBDA_MIN`]..[`spectrum::LAMBDA_MAX`]. Each camera sample
//! carries a single wavelength, so wavelength-dependent effects such as
//! dispersion come out of the transport directly.

pub mod bump;
pub mod bvh;
pub mod camera;
pub mod demo;
pub mod denoise;
pub mod geometry;
pub mod light;
pub mod material;
pub mod math;
pub mod output;
pub mod render;
pub mod rng;
pub mod scene;
pub mod sdf;
pub mod spectrum;

pub use camera::CameraSpec;
pub use geometry::Shape;
pub use material::{Material, Texture};
pub use math::{Mat3, Transform, Vec3};
pub use render::{Image, RenderSettings, render};
pub use scene::{Scene, Sky};
pub use sdf::Sdf;
pub use spectrum::{Ior, Spectrum};
