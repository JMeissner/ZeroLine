//! Numbers for the simulation. `Scalar` is `f32`.
//!
//! The basic IEEE 754 operations (+ − × ÷ √) give identical results on native and WASM.
//! Everything else (trig, exp, …) is called **only here**, through `libm`, so it is
//! identical too. Clippy rejects the `std` versions everywhere in `sim` (see clippy.toml).

use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

use serde::{Deserialize, Serialize};

/// Declared for TypeScript too (`type Scalar = number`), since shared types use it.
#[cfg_attr(feature = "ts", tsify::declare)]
pub type Scalar = f32;

pub const TAU: Scalar = std::f32::consts::TAU;

pub fn sin(x: Scalar) -> Scalar {
    libm::sinf(x)
}

pub fn cos(x: Scalar) -> Scalar {
    libm::cosf(x)
}

pub fn atan2(y: Scalar, x: Scalar) -> Scalar {
    libm::atan2f(y, x)
}

pub fn acos(x: Scalar) -> Scalar {
    libm::acosf(x)
}

pub fn exp(x: Scalar) -> Scalar {
    libm::expf(x)
}

pub const PI: Scalar = std::f32::consts::PI;

/// `angle` wrapped into `[0, τ)`. Meant for angles that drift by small steps; it avoids
/// float `%`, which lowers to a platform `fmodf` call.
pub fn wrap_angle(mut angle: Scalar) -> Scalar {
    while angle >= TAU {
        angle -= TAU;
    }
    while angle < 0.0 {
        angle += TAU;
    }
    angle
}

/// The signed difference `to − from`, in `[−π, π)`: how far to turn, and which way.
pub fn angle_diff(from: Scalar, to: Scalar) -> Scalar {
    wrap_angle(to - from + PI) - PI
}

/// A 2D vector in world space (meters).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Vec2 {
    pub x: Scalar,
    pub y: Scalar,
}

pub const fn vec2(x: Scalar, y: Scalar) -> Vec2 {
    Vec2 { x, y }
}

impl Vec2 {
    pub const ZERO: Vec2 = vec2(0.0, 0.0);

    /// The unit vector pointing at `angle` radians (0 = +x, counter-clockwise).
    pub fn from_angle(angle: Scalar) -> Vec2 {
        vec2(cos(angle), sin(angle))
    }

    pub fn dot(self, o: Vec2) -> Scalar {
        self.x * o.x + self.y * o.y
    }

    pub fn length_squared(self) -> Scalar {
        self.dot(self)
    }

    pub fn length(self) -> Scalar {
        self.length_squared().sqrt()
    }

    /// The unit vector in this direction, or zero for a (near-)zero vector.
    #[must_use]
    pub fn normalize_or_zero(self) -> Vec2 {
        let len = self.length();
        if len > 1e-6 { self / len } else { Vec2::ZERO }
    }

    /// The angle of this vector, in radians.
    pub fn angle(self) -> Scalar {
        atan2(self.y, self.x)
    }

    #[must_use]
    pub fn lerp(self, to: Vec2, t: Scalar) -> Vec2 {
        self + (to - self) * t
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

impl Add for Vec2 {
    type Output = Vec2;
    fn add(self, o: Vec2) -> Vec2 {
        vec2(self.x + o.x, self.y + o.y)
    }
}

impl AddAssign for Vec2 {
    fn add_assign(&mut self, o: Vec2) {
        *self = *self + o;
    }
}

impl Sub for Vec2 {
    type Output = Vec2;
    fn sub(self, o: Vec2) -> Vec2 {
        vec2(self.x - o.x, self.y - o.y)
    }
}

impl SubAssign for Vec2 {
    fn sub_assign(&mut self, o: Vec2) {
        *self = *self - o;
    }
}

impl Mul<Scalar> for Vec2 {
    type Output = Vec2;
    fn mul(self, s: Scalar) -> Vec2 {
        vec2(self.x * s, self.y * s)
    }
}

impl Div<Scalar> for Vec2 {
    type Output = Vec2;
    fn div(self, s: Scalar) -> Vec2 {
        vec2(self.x / s, self.y / s)
    }
}

impl Neg for Vec2 {
    type Output = Vec2;
    fn neg(self) -> Vec2 {
        vec2(-self.x, -self.y)
    }
}

/// The size of the battlefield, in meters. Its corner is at the origin.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Bounds {
    pub width: Scalar,
    pub height: Scalar,
}

impl Bounds {
    pub fn center(self) -> Vec2 {
        vec2(self.width * 0.5, self.height * 0.5)
    }

    pub fn contains(self, p: Vec2) -> bool {
        (0.0..=self.width).contains(&p.x) && (0.0..=self.height).contains(&p.y)
    }

    /// The closest point inside the bounds.
    pub fn clamp(self, p: Vec2) -> Vec2 {
        vec2(p.x.clamp(0.0, self.width), p.y.clamp(0.0, self.height))
    }

    /// Distance from `p` to the nearest edge (negative outside).
    pub fn distance_to_edge(self, p: Vec2) -> Scalar {
        p.x.min(p.y).min(self.width - p.x).min(self.height - p.y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Scalar, b: Scalar) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn vector_arithmetic() {
        let a = vec2(1.0, 2.0);
        let b = vec2(3.0, -1.0);
        assert_eq!(a + b, vec2(4.0, 1.0));
        assert_eq!(a - b, vec2(-2.0, 3.0));
        assert_eq!(a * 2.0, vec2(2.0, 4.0));
        assert_eq!(b / 2.0, vec2(1.5, -0.5));
        assert_eq!(-a, vec2(-1.0, -2.0));
        assert!(close(a.dot(b), 1.0));
        assert!(close(vec2(3.0, 4.0).length(), 5.0));
    }

    #[test]
    fn normalize_handles_zero() {
        assert_eq!(Vec2::ZERO.normalize_or_zero(), Vec2::ZERO);
        let n = vec2(10.0, 0.0).normalize_or_zero();
        assert_eq!(n, vec2(1.0, 0.0));
    }

    #[test]
    fn angles_round_trip() {
        for i in 0..16u8 {
            let angle = Scalar::from(i) * 0.39 - 3.0;
            let v = Vec2::from_angle(angle);
            assert!(close(v.length(), 1.0));
            assert!(close(v.angle(), angle));
        }
    }

    #[test]
    fn libm_gives_known_values() {
        // Bit-exact values: these must never change, or replays break.
        assert_eq!(sin(1.0).to_bits(), 0x3f57_6aa4);
        assert_eq!(cos(1.0).to_bits(), 0x3f0a_5140);
        assert_eq!(exp(1.0).to_bits(), 0x402d_f854);
    }

    #[test]
    fn angles_wrap() {
        assert!(close(wrap_angle(-0.5), TAU - 0.5));
        assert!(close(wrap_angle(TAU + 0.25), 0.25));
        assert!(close(angle_diff(0.1, TAU - 0.1), -0.2));
        assert!(close(angle_diff(TAU - 0.1, 0.1), 0.2));
        assert!(close(angle_diff(0.0, 3.0), 3.0));
    }

    #[test]
    fn lerp_interpolates() {
        let a = vec2(0.0, 10.0);
        let b = vec2(10.0, 20.0);
        assert_eq!(a.lerp(b, 0.0), a);
        assert_eq!(a.lerp(b, 1.0), b);
        assert_eq!(a.lerp(b, 0.5), vec2(5.0, 15.0));
    }

    #[test]
    fn bounds_clamp_and_edges() {
        let b = Bounds {
            width: 100.0,
            height: 50.0,
        };
        assert_eq!(b.clamp(vec2(-5.0, 70.0)), vec2(0.0, 50.0));
        assert!(b.contains(vec2(100.0, 0.0)));
        assert!(!b.contains(vec2(100.1, 0.0)));
        assert!(close(b.distance_to_edge(vec2(10.0, 45.0)), 5.0));
        assert_eq!(b.center(), vec2(50.0, 25.0));
    }
}
