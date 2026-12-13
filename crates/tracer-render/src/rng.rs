//! Deterministic random numbers (PCG32) and sampling helpers.
//!
//! Every pixel gets its own stream derived from the render seed, so images are
//! identical run to run regardless of thread scheduling.

use crate::math::{Vec3, onb};
use std::f64::consts::TAU;

#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
    inc: u64,
}

impl Rng {
    pub fn new(seed: u64, stream: u64) -> Self {
        let mut r = Rng {
            state: 0,
            inc: (stream << 1) | 1,
        };
        r.next_u32();
        r.state = r.state.wrapping_add(seed);
        r.next_u32();
        r
    }

    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(6364136223846793005).wrapping_add(self.inc);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        xorshifted.rotate_right((old >> 59) as u32)
    }

    /// Uniform in [0, 1).
    pub fn f64(&mut self) -> f64 {
        let hi = self.next_u32() as u64;
        let lo = self.next_u32() as u64;
        (((hi << 32) | lo) >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    /// Cosine-weighted direction in the hemisphere around unit `n`.
    pub fn cosine_hemisphere(&mut self, n: Vec3) -> Vec3 {
        let u1 = self.f64();
        let phi = TAU * self.f64();
        let r = u1.sqrt();
        let (t, b) = onb(n);
        (t * (r * phi.cos()) + b * (r * phi.sin()) + n * (1.0 - u1).max(0.0).sqrt()).normalized()
    }

    pub fn in_unit_sphere(&mut self) -> Vec3 {
        loop {
            let p = Vec3::new(self.f64(), self.f64(), self.f64()) * 2.0 - Vec3::splat(1.0);
            if p.length_squared() < 1.0 {
                return p;
            }
        }
    }

    /// Uniform point in the unit disk.
    pub fn in_unit_disk(&mut self) -> (f64, f64) {
        let r = self.f64().sqrt();
        let phi = TAU * self.f64();
        (r * phi.cos(), r * phi.sin())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_and_in_range() {
        let mut a = Rng::new(42, 7);
        let mut b = Rng::new(42, 7);
        for _ in 0..1000 {
            let x = a.f64();
            assert_eq!(x, b.f64());
            assert!((0.0..1.0).contains(&x));
        }
        assert_ne!(Rng::new(42, 7).next_u32(), Rng::new(42, 8).next_u32());
    }

    #[test]
    fn hemisphere_is_above_normal() {
        let mut r = Rng::new(1, 1);
        let n = Vec3::new(0.3, -0.5, 0.8).normalized();
        for _ in 0..1000 {
            let d = r.cosine_hemisphere(n);
            assert!(d.dot(n) >= -1e-9);
            assert!((d.length() - 1.0).abs() < 1e-9);
        }
    }
}
