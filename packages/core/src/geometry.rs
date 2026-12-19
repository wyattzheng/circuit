use std::ops::{Add, Mul, Sub};

/// Millimetres in a right-handed frame. Y points up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point(pub f64, pub f64, pub f64);

impl Point {
    pub const ZERO: Self = Self(0., 0., 0.);
    pub fn dot(self, b: Self) -> f64 {
        self.0 * b.0 + self.1 * b.1 + self.2 * b.2
    }
    pub fn cross(self, b: Self) -> Self {
        Self(
            self.1 * b.2 - self.2 * b.1,
            self.2 * b.0 - self.0 * b.2,
            self.0 * b.1 - self.1 * b.0,
        )
    }
    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }
    pub fn finite(self) -> bool {
        self.0.is_finite() && self.1.is_finite() && self.2.is_finite()
    }
}
impl Add for Point {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        Self(self.0 + b.0, self.1 + b.1, self.2 + b.2)
    }
}
impl Sub for Point {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        Self(self.0 - b.0, self.1 - b.1, self.2 - b.2)
    }
}
impl Mul<f64> for Point {
    type Output = Self;
    fn mul(self, v: f64) -> Self {
        Self(self.0 * v, self.1 * v, self.2 * v)
    }
}
