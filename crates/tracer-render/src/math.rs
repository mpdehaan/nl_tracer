//! Small vector math: just what the renderer needs.

use std::ops::{Add, AddAssign, Div, Index, Mul, MulAssign, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub const ZERO: Vec3 = Vec3::new(0.0, 0.0, 0.0);
    pub const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
    pub const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);

    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub const fn splat(v: f64) -> Self {
        Self::new(v, v, v)
    }

    pub fn dot(self, o: Vec3) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    pub fn cross(self, o: Vec3) -> Vec3 {
        Vec3::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    pub fn length_squared(self) -> f64 {
        self.dot(self)
    }

    pub fn length(self) -> f64 {
        self.length_squared().sqrt()
    }

    pub fn normalized(self) -> Vec3 {
        self / self.length()
    }

    pub fn min(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x.min(o.x), self.y.min(o.y), self.z.min(o.z))
    }

    pub fn max(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x.max(o.x), self.y.max(o.y), self.z.max(o.z))
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
}

impl Index<usize> for Vec3 {
    type Output = f64;
    fn index(&self, i: usize) -> &f64 {
        match i {
            0 => &self.x,
            1 => &self.y,
            _ => &self.z,
        }
    }
}

impl Add for Vec3 {
    type Output = Vec3;
    fn add(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl AddAssign for Vec3 {
    fn add_assign(&mut self, o: Vec3) {
        *self = *self + o;
    }
}

impl Sub for Vec3 {
    type Output = Vec3;
    fn sub(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Mul<f64> for Vec3 {
    type Output = Vec3;
    fn mul(self, k: f64) -> Vec3 {
        Vec3::new(self.x * k, self.y * k, self.z * k)
    }
}

impl Mul<Vec3> for Vec3 {
    type Output = Vec3;
    fn mul(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x * o.x, self.y * o.y, self.z * o.z)
    }
}

impl MulAssign<f64> for Vec3 {
    fn mul_assign(&mut self, k: f64) {
        *self = *self * k;
    }
}

impl Div<f64> for Vec3 {
    type Output = Vec3;
    fn div(self, k: f64) -> Vec3 {
        self * (1.0 / k)
    }
}

impl Neg for Vec3 {
    type Output = Vec3;
    fn neg(self) -> Vec3 {
        Vec3::new(-self.x, -self.y, -self.z)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Ray {
    pub origin: Vec3,
    pub dir: Vec3,
}

impl Ray {
    pub fn new(origin: Vec3, dir: Vec3) -> Self {
        Self { origin, dir }
    }

    pub fn at(&self, t: f64) -> Vec3 {
        self.origin + self.dir * t
    }
}

/// Mirror `v` about the plane with normal `n`.
pub fn reflect(v: Vec3, n: Vec3) -> Vec3 {
    v - n * (2.0 * v.dot(n))
}

/// Refract unit vector `uv` through a surface with unit normal `n` facing `uv`'s
/// origin side. `eta` is incident index over transmitted index.
pub fn refract(uv: Vec3, n: Vec3, eta: f64) -> Vec3 {
    let cos_theta = (-uv).dot(n).min(1.0);
    let r_perp = (uv + n * cos_theta) * eta;
    let r_par = n * -(1.0 - r_perp.length_squared()).abs().sqrt();
    r_perp + r_par
}

/// Two unit vectors that form an orthonormal basis with unit `n`
/// (Duff et al. 2017).
pub fn onb(n: Vec3) -> (Vec3, Vec3) {
    let sign = 1f64.copysign(n.z);
    let a = -1.0 / (sign + n.z);
    let b = n.x * n.y * a;
    (
        Vec3::new(1.0 + sign * n.x * n.x * a, sign * b, -sign * n.x),
        Vec3::new(b, sign + n.y * n.y * a, -n.y),
    )
}

/// 3×3 matrix, row-major.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat3 {
    pub rows: [Vec3; 3],
}

impl Mat3 {
    pub const IDENTITY: Mat3 = Mat3 {
        rows: [
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
        ],
    };

    pub fn from_cols(a: Vec3, b: Vec3, c: Vec3) -> Mat3 {
        Mat3 {
            rows: [
                Vec3::new(a.x, b.x, c.x),
                Vec3::new(a.y, b.y, c.y),
                Vec3::new(a.z, b.z, c.z),
            ],
        }
    }

    pub fn col(&self, i: usize) -> Vec3 {
        Vec3::new(self.rows[0][i], self.rows[1][i], self.rows[2][i])
    }

    pub fn scale(s: Vec3) -> Mat3 {
        Mat3::from_cols(
            Vec3::new(s.x, 0.0, 0.0),
            Vec3::new(0.0, s.y, 0.0),
            Vec3::new(0.0, 0.0, s.z),
        )
    }

    /// Right-handed rotation about +x, in degrees.
    pub fn rot_x(deg: f64) -> Mat3 {
        let (s, c) = deg.to_radians().sin_cos();
        Mat3 {
            rows: [
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(0.0, c, -s),
                Vec3::new(0.0, s, c),
            ],
        }
    }

    pub fn rot_y(deg: f64) -> Mat3 {
        let (s, c) = deg.to_radians().sin_cos();
        Mat3 {
            rows: [
                Vec3::new(c, 0.0, s),
                Vec3::new(0.0, 1.0, 0.0),
                Vec3::new(-s, 0.0, c),
            ],
        }
    }

    pub fn rot_z(deg: f64) -> Mat3 {
        let (s, c) = deg.to_radians().sin_cos();
        Mat3 {
            rows: [
                Vec3::new(c, -s, 0.0),
                Vec3::new(s, c, 0.0),
                Vec3::new(0.0, 0.0, 1.0),
            ],
        }
    }

    /// Orientation of an object whose front is +z and top is +y, in degrees:
    /// yaw turns it left (counter-clockwise seen from above), pitch tips its
    /// front up, roll lowers its right side. Applied roll, then pitch, then yaw.
    pub fn yaw_pitch_roll(yaw: f64, pitch: f64, roll: f64) -> Mat3 {
        Mat3::rot_y(yaw) * Mat3::rot_x(-pitch) * Mat3::rot_z(roll)
    }

    /// Rotations about the world X, then Y, then Z axes (POV-Ray order).
    pub fn xyz_degrees(a: Vec3) -> Mat3 {
        Mat3::rot_z(a.z) * Mat3::rot_y(a.y) * Mat3::rot_x(a.x)
    }

    pub fn transpose(&self) -> Mat3 {
        Mat3::from_cols(self.rows[0], self.rows[1], self.rows[2])
    }

    pub fn determinant(&self) -> f64 {
        self.rows[0].dot(self.rows[1].cross(self.rows[2]))
    }

    pub fn inverse(&self) -> Option<Mat3> {
        let det = self.determinant();
        if det.abs() < 1e-14 {
            return None;
        }
        let [r0, r1, r2] = self.rows;
        let m = Mat3::from_cols(r1.cross(r2), r2.cross(r0), r0.cross(r1));
        Some(Mat3 {
            rows: m.rows.map(|r| r / det),
        })
    }
}

impl Mul<Vec3> for Mat3 {
    type Output = Vec3;
    fn mul(self, v: Vec3) -> Vec3 {
        Vec3::new(
            self.rows[0].dot(v),
            self.rows[1].dot(v),
            self.rows[2].dot(v),
        )
    }
}

impl Mul for Mat3 {
    type Output = Mat3;
    fn mul(self, o: Mat3) -> Mat3 {
        Mat3::from_cols(self * o.col(0), self * o.col(1), self * o.col(2))
    }
}

/// Affine transform: `world = linear * local + translation`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub linear: Mat3,
    pub inverse: Mat3,
    pub translation: Vec3,
}

impl Transform {
    pub const IDENTITY: Transform = Transform {
        linear: Mat3::IDENTITY,
        inverse: Mat3::IDENTITY,
        translation: Vec3::ZERO,
    };

    /// `None` when `linear` can't be inverted (a zero scale).
    pub fn new(linear: Mat3, translation: Vec3) -> Option<Transform> {
        Some(Transform {
            linear,
            inverse: linear.inverse()?,
            translation,
        })
    }

    pub fn translate(t: Vec3) -> Transform {
        Transform {
            translation: t,
            ..Transform::IDENTITY
        }
    }

    pub fn is_translation_only(&self) -> bool {
        self.linear == Mat3::IDENTITY
    }

    pub fn point_to_world(&self, p: Vec3) -> Vec3 {
        self.linear * p + self.translation
    }

    pub fn point_to_local(&self, p: Vec3) -> Vec3 {
        self.inverse * (p - self.translation)
    }

    pub fn vector_to_local(&self, v: Vec3) -> Vec3 {
        self.inverse * v
    }

    pub fn normal_to_world(&self, n: Vec3) -> Vec3 {
        (self.inverse.transpose() * n).normalized()
    }

    /// Applies `self` first, then `outer`.
    pub fn then(&self, outer: &Transform) -> Transform {
        Transform {
            linear: outer.linear * self.linear,
            inverse: self.inverse * outer.inverse,
            translation: outer.linear * self.translation + outer.translation,
        }
    }

    /// Smallest axis stretch; distances shrink by at most this factor.
    pub fn min_scale(&self) -> f64 {
        (0..3)
            .map(|i| self.linear.col(i).length())
            .fold(f64::INFINITY, f64::min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-9
    }

    #[test]
    fn rotation_conventions() {
        let front = Vec3::new(0.0, 0.0, 1.0);
        // Yaw turns the front toward +x (left, for an object facing +z).
        assert!(close(
            Mat3::yaw_pitch_roll(90.0, 0.0, 0.0) * front,
            Vec3::new(1.0, 0.0, 0.0)
        ));
        // Pitch tips the front up.
        assert!(close(
            Mat3::yaw_pitch_roll(0.0, 90.0, 0.0) * front,
            Vec3::new(0.0, 1.0, 0.0)
        ));
        // Roll lowers the right side (-x for an object facing +z).
        let right = Vec3::new(-1.0, 0.0, 0.0);
        assert!(close(
            Mat3::yaw_pitch_roll(0.0, 0.0, 90.0) * right,
            Vec3::new(0.0, -1.0, 0.0)
        ));
    }

    #[test]
    fn inverse_and_compose() {
        let m = Mat3::yaw_pitch_roll(30.0, -20.0, 10.0) * Mat3::scale(Vec3::new(1.0, 2.0, 3.0));
        let inv = m.inverse().unwrap();
        let p = Vec3::new(0.3, -1.2, 2.5);
        assert!(close(inv * (m * p), p));
        let a = Transform::new(m, Vec3::new(1.0, 2.0, 3.0)).unwrap();
        let b = Transform::new(Mat3::rot_z(45.0), Vec3::new(-4.0, 0.0, 1.0)).unwrap();
        let ab = a.then(&b);
        assert!(close(
            ab.point_to_world(p),
            b.point_to_world(a.point_to_world(p))
        ));
        assert!(close(ab.point_to_local(ab.point_to_world(p)), p));
        assert!(Transform::new(Mat3::scale(Vec3::new(1.0, 0.0, 1.0)), Vec3::ZERO).is_none());
    }
}
