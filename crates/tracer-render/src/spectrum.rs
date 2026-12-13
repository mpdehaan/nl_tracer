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
    /// Emission lines (center nm, relative strength), each a Gaussian
    /// `width_nm` wide. Real lines are far narrower; a few nm keeps noise down.
    Lines {
        lines: Vec<(f64, f64)>,
        width_nm: f64,
    },
    /// Measured values (nm, value), linearly interpolated, held flat past the ends.
    Table(&'static [(f64, f64)]),
}

/// Absorption of pure water, per meter (Pope & Fry 1997 for 380–700 nm;
/// Smith & Baker 1981 beyond). Red is absorbed most, so deep water looks blue-green.
pub const WATER_ABSORPTION: &[(f64, f64)] = &[
    (380.0, 0.0114),
    (400.0, 0.0066),
    (420.0, 0.0045),
    (440.0, 0.0064),
    (460.0, 0.0098),
    (480.0, 0.0150),
    (500.0, 0.0257),
    (520.0, 0.0477),
    (540.0, 0.0507),
    (560.0, 0.0708),
    (580.0, 0.1080),
    (600.0, 0.2224),
    (620.0, 0.2755),
    (640.0, 0.3240),
    (660.0, 0.4100),
    (680.0, 0.4650),
    (700.0, 0.6500),
    (720.0, 1.1690),
];

/// Gas-discharge lamps by name: neon, sodium, mercury (also argon tubes,
/// which glow blue from their mercury content).
pub fn gas(name: &str) -> Option<Spectrum> {
    let lines: &[(f64, f64)] = match name {
        "neon" => &[
            (585.2, 1.0),
            (588.2, 0.5),
            (594.5, 0.5),
            (603.0, 0.3),
            (607.4, 0.5),
            (609.6, 0.5),
            (614.3, 0.6),
            (616.4, 0.4),
            (621.7, 0.4),
            (626.6, 0.5),
            (633.4, 0.6),
            (638.3, 0.6),
            (640.2, 1.0),
            (650.6, 0.8),
            (659.9, 0.5),
            (667.8, 0.4),
            (671.7, 0.4),
            (692.9, 1.0),
            (703.2, 0.9),
        ],
        "sodium" => &[(589.0, 1.0), (589.6, 0.5)],
        "mercury" | "argon" => &[
            (404.7, 0.3),
            (435.8, 0.8),
            (546.1, 1.0),
            (577.0, 0.4),
            (579.1, 0.4),
        ],
        _ => return None,
    };
    // Real discharge lines are far narrower; 8 nm keeps the color while
    // letting random wavelength samples find the light (much less noise).
    // Weights are normalized so the spectrum averages 1 over the visible range,
    // like a constant spectrum, so `glow` means the same power for every lamp.
    let width_nm = 8.0;
    let shape = Spectrum::Lines {
        lines: lines.to_vec(),
        width_nm,
    };
    let steps = 680;
    let mean = (0..steps)
        .map(|i| shape.eval(LAMBDA_MIN + LAMBDA_RANGE * (i as f64 + 0.5) / steps as f64))
        .sum::<f64>()
        / steps as f64;
    Some(Spectrum::Lines {
        lines: lines.iter().map(|&(c, w)| (c, w / mean)).collect(),
        width_nm,
    })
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
            Spectrum::Table(t) => {
                let i = t.partition_point(|&(x, _)| x < l);
                if i == 0 {
                    t[0].1
                } else if i == t.len() {
                    t[t.len() - 1].1
                } else {
                    let ((x0, y0), (x1, y1)) = (t[i - 1], t[i]);
                    y0 + (y1 - y0) * (l - x0) / (x1 - x0)
                }
            }
            Spectrum::Lines { lines, width_nm } => lines
                .iter()
                .map(|&(c, w)| {
                    let t = (l - c) / width_nm;
                    w * (-0.5 * t * t).exp()
                })
                .sum(),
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
    /// True when the index changes with wavelength (so refraction disperses).
    pub fn is_dispersive(&self) -> bool {
        matches!(self, Ior::Cauchy { b, .. } if *b != 0.0)
    }

    /// From the refractive index at 587.6 nm and the Abbe number (lower means
    /// more dispersion), as glass catalogs and OpenPBR specify it.
    pub fn from_abbe(n_d: f64, abbe: f64) -> Ior {
        // n_F − n_C = (n_d − 1) / V, and for Cauchy n_F − n_C = B (1/0.4861² − 1/0.6563²).
        let b = (n_d - 1.0) / (abbe * (1.0 / 0.4861f64.powi(2) - 1.0 / 0.6563f64.powi(2)));
        Ior::Cauchy {
            a: n_d - b / 0.5876f64.powi(2),
            b,
        }
    }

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
    fn gas_lamps_have_their_colors() {
        let c = ColorPipeline::new();
        let neon = c.spectrum_to_rgb(&gas("neon").unwrap());
        assert!(neon.x > neon.y * 2.0 && neon.x > neon.z * 2.0, "{neon:?}");
        let sodium = c.spectrum_to_rgb(&gas("sodium").unwrap());
        assert!(
            sodium.x > sodium.z * 3.0 && sodium.y > sodium.z * 3.0,
            "{sodium:?}"
        );
        assert!(gas("kryptonite").is_none());
    }

    #[test]
    fn dispersion_bends_blue_more() {
        for ior in [Ior::WATER, Ior::ICE, Ior::GLASS, Ior::FLINT, Ior::DIAMOND] {
            assert!(ior.at(420.0) > ior.at(680.0));
        }
        assert!((Ior::GLASS.at(587.6) - 1.517).abs() < 0.005);
        // BK7: n_d 1.5168, Abbe 64.17.
        let crown = Ior::from_abbe(1.5168, 64.17);
        assert!((crown.at(587.6) - 1.5168).abs() < 1e-4);
        let spread = crown.at(486.1) - crown.at(656.3);
        assert!((spread - 0.5168 / 64.17).abs() < 1e-6);
    }
}
