//! Tone mapping and image files.

use crate::math::Vec3;
use crate::render::Image;
use std::fs::File;
use std::io::{self, BufWriter};
use std::path::Path;

/// ACES filmic curve (Narkowicz fit).
fn aces(x: f64) -> f64 {
    ((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0.0, 1.0)
}

fn srgb_encode(c: f64) -> f64 {
    if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Linear RGB → display sRGB bytes. `exposure` is in stops.
pub fn tonemap(rgb: Vec3, exposure: f64) -> [u8; 3] {
    let k = 2f64.powf(exposure);
    let ch = |c: f64| (srgb_encode(aces(c.max(0.0) * k)) * 255.0 + 0.5) as u8;
    [ch(rgb.x), ch(rgb.y), ch(rgb.z)]
}

pub fn write_png(image: &Image, path: &Path, exposure: f64) -> io::Result<()> {
    let data: Vec<u8> = image
        .pixels
        .iter()
        .flat_map(|&p| tonemap(p, exposure))
        .collect();
    let mut encoder = png::Encoder::new(
        BufWriter::new(File::create(path)?),
        image.width,
        image.height,
    );
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(io::Error::other)?;
    writer.write_image_data(&data).map_err(io::Error::other)?;
    writer.finish().map_err(io::Error::other)
}
