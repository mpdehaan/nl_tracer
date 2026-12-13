//! Spectra, color matching and the spectral → RGB pipeline.

use crate::math::Vec3;

pub const LAMBDA_MIN: f64 = 380.0;
pub const LAMBDA_MAX: f64 = 720.0;
pub const LAMBDA_RANGE: f64 = LAMBDA_MAX - LAMBDA_MIN;

/// A function of wavelength (nm). Reflectances should stay within [0, 1];
/// emission spectra may be any non-negative value.
#[derive(Clone, Debug, PartialEq)]
pub enum Spectrum {
    Constant(f64),
    /// RGB upsampled by a smooth partition-of-unity basis: (1,1,1) is exactly
    /// flat, and any RGB in [0,1] gives a reflectance in [0,1].
    Rgb(f64, f64, f64),
    /// Planck radiator, normalized to 1 at 560 nm so brightness is roughly
    /// independent of temperature.
    Blackbody {
        kelvin: f64,
    },
    /// Narrow band (lasers, sodium lamps, neon).
    Gaussian {
        center_nm: f64,
        width_nm: f64,
    },
    Scaled(Box<Spectrum>, f64),
}

impl Spectrum {
    pub fn eval(&self, l: f64) -> f64 {
        match self {
            Spectrum::Constant(v) => *v,
            Spectrum::Rgb(r, g, b) => {
                let (br, bg, bb) = rgb_basis(l);
                r * br + g * bg + b * bb
            }
            Spectrum::Blackbody { kelvin } => planck(l, *kelvin) / planck(560.0, *kelvin),
            Spectrum::Gaussian {
                center_nm,
                width_nm,
            } => {
                let t = (l - center_nm) / width_nm;
                (-0.5 * t * t).exp()
            }
            Spectrum::Scaled(s, k) => s.eval(l) * k,
        }
    }

    pub fn scaled(self, k: f64) -> Spectrum {
        Spectrum::Scaled(Box::new(self), k)
    }
}

fn smoothstep(e0: f64, e1: f64, x: f64) -> f64 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Red, green and blue basis weights that sum to 1 at every wavelength.
/// A deliberately simple upsampling; Jakob–Hanika coefficients can replace it.
fn rgb_basis(l: f64) -> (f64, f64, f64) {
    let b = 1.0 - smoothstep(470.0, 530.0, l);
    let r = smoothstep(560.0, 610.0, l);
    (r, 1.0 - b - r, b)
}

fn planck(l_nm: f64, t: f64) -> f64 {
    const H: f64 = 6.626_070_15e-34;
    const C: f64 = 2.997_924_58e8;
    const K: f64 = 1.380_649e-23;
    let l = l_nm * 1e-9;
    (2.0 * H * C * C) / (l.powi(5) * ((H * C / (l * K * t)).exp() - 1.0))
}

/// CIE 1931 2° color matching functions, multi-lobe Gaussian fit
/// (Wyman, Sloan & Shirley 2013).
pub fn cie_xyz(l: f64) -> Vec3 {
    fn g(x: f64, mu: f64, s1: f64, s2: f64) -> f64 {
        let t = (x - mu) / if x < mu { s1 } else { s2 };
        (-0.5 * t * t).exp()
    }
    Vec3::new(
        1.056 * g(l, 599.8, 37.9, 31.0) + 0.362 * g(l, 442.0, 16.0, 26.7)
            - 0.065 * g(l, 501.1, 20.4, 26.2),
        0.821 * g(l, 568.8, 46.9, 40.5) + 0.286 * g(l, 530.9, 16.3, 31.1),
        1.217 * g(l, 437.0, 11.8, 36.0) + 0.681 * g(l, 459.0, 26.0, 13.8),
    )
}

pub fn xyz_to_linear_srgb(v: Vec3) -> Vec3 {
    Vec3::new(
        3.2406 * v.x - 1.5372 * v.y - 0.4986 * v.z,
        -0.9689 * v.x + 1.8758 * v.y + 0.0415 * v.z,
        0.0557 * v.x - 0.2040 * v.y + 1.0570 * v.z,
    )
}

/// Turns spectral estimates into white-balanced linear sRGB: a flat spectrum of
/// value 1 maps to RGB (1, 1, 1).
#[derive(Clone, Debug)]
pub struct ColorPipeline {
    y_norm: f64,
    white: Vec3,
}

impl Default for ColorPipeline {
    fn default() -> Self {
        Self::new()
    }
}

impl ColorPipeline {
    pub fn new() -> Self {
        let steps = (LAMBDA_RANGE * 4.0) as usize;
        let dl = LAMBDA_RANGE / steps as f64;
        let mut sum = Vec3::ZERO;
        for i in 0..steps {
            sum += cie_xyz(LAMBDA_MIN + (i as f64 + 0.5) * dl) * dl;
        }
        let white = xyz_to_linear_srgb(sum / sum.y);
        Self {
            y_norm: sum.y,
            white,
        }
    }

    /// `xyz` estimates ∫ L(λ)·cmf(λ) dλ over the sampled range.
    pub fn to_rgb(&self, xyz: Vec3) -> Vec3 {
        let rgb = xyz_to_linear_srgb(xyz / self.y_norm);
        Vec3::new(
            rgb.x / self.white.x,
            rgb.y / self.white.y,
            rgb.z / self.white.z,
        )
    }

    /// Exact (numerically integrated) RGB of a spectrum. Handy for tests and previews.
    pub fn spectrum_to_rgb(&self, s: &Spectrum) -> Vec3 {
        let steps = (LAMBDA_RANGE * 2.0) as usize;
        let dl = LAMBDA_RANGE / steps as f64;
        let mut xyz = Vec3::ZERO;
        for i in 0..steps {
            let l = LAMBDA_MIN + (i as f64 + 0.5) * dl;
            xyz += cie_xyz(l) * (s.eval(l) * dl);
        }
        self.to_rgb(xyz)
    }
}

/// Index of refraction, possibly wavelength-dependent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ior {
    Constant(f64),
    /// n(λ) = a + b / λ², with λ in micrometers.
    Cauchy {
        a: f64,
        b: f64,
    },
}

impl Ior {
    pub const WATER: Ior = Ior::Cauchy {
        a: 1.3199,
        b: 0.004_05,
    };
    pub const ICE: Ior = Ior::Cauchy {
        a: 1.2996,
        b: 0.0033,
    };
    pub const GLASS: Ior = Ior::Cauchy {
        a: 1.5046,
        b: 0.0042,
    };
    /// Heavy flint glass: strong dispersion, good for prisms.
    pub const FLINT: Ior = Ior::Cauchy { a: 1.70, b: 0.0256 };
    pub const DIAMOND: Ior = Ior::Cauchy { a: 2.38, b: 0.0134 };

    pub fn at(&self, l_nm: f64) -> f64 {
        match *self {
            Ior::Constant(n) => n,
            Ior::Cauchy { a, b } => {
                let um = l_nm * 1e-3;
                a + b / (um * um)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec3, b: Vec3, tol: f64) -> bool {
        (a - b).length() < tol
    }

    #[test]
    fn flat_white_is_white() {
        let c = ColorPipeline::new();
        let rgb = c.spectrum_to_rgb(&Spectrum::Constant(1.0));
        assert!(close(rgb, Vec3::splat(1.0), 1e-3), "{rgb:?}");
        let rgb = c.spectrum_to_rgb(&Spectrum::Rgb(1.0, 1.0, 1.0));
        assert!(close(rgb, Vec3::splat(1.0), 1e-3), "{rgb:?}");
    }

    #[test]
    fn primaries_keep_their_hue() {
        let c = ColorPipeline::new();
        let r = c.spectrum_to_rgb(&Spectrum::Rgb(1.0, 0.0, 0.0));
        let g = c.spectrum_to_rgb(&Spectrum::Rgb(0.0, 1.0, 0.0));
        let b = c.spectrum_to_rgb(&Spectrum::Rgb(0.0, 0.0, 1.0));
        assert!(r.x > r.y && r.x > r.z, "{r:?}");
        assert!(g.y > g.x && g.y > g.z, "{g:?}");
        assert!(b.z > b.x && b.z > b.y, "{b:?}");
    }

    #[test]
    fn rgb_reflectance_stays_physical() {
        for i in 0..=340 {
            let l = LAMBDA_MIN + i as f64;
            let v = Spectrum::Rgb(0.9, 0.2, 0.6).eval(l);
            assert!((0.0..=1.0).contains(&v));
        }
    }

    #[test]
    fn blackbody_color_temperature() {
        let c = ColorPipeline::new();
        let warm = c.spectrum_to_rgb(&Spectrum::Blackbody { kelvin: 2000.0 });
        let cool = c.spectrum_to_rgb(&Spectrum::Blackbody { kelvin: 12000.0 });
        assert!(warm.x > warm.z * 2.0, "{warm:?}");
        assert!(cool.z > cool.x, "{cool:?}");
    }

    #[test]
    fn dispersion_bends_blue_more() {
        for ior in [Ior::WATER, Ior::ICE, Ior::GLASS, Ior::FLINT, Ior::DIAMOND] {
            assert!(ior.at(420.0) > ior.at(680.0));
        }
        assert!((Ior::GLASS.at(587.6) - 1.517).abs() < 0.005);
    }
}
