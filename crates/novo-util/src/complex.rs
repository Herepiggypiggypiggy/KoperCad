//! A minimal complex number: field arithmetic and the few functions the circuit solver, the
//! induction motor model and the busbar model need, with no dependency. One home for what
//! `novo-sim`, `novo-drive` and `novo-emc` each used to carry.

use std::fmt;
use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

impl Complex {
    pub const ZERO: Complex = Complex { re: 0.0, im: 0.0 };
    pub const ONE: Complex = Complex { re: 1.0, im: 0.0 };
    pub const J: Complex = Complex { re: 0.0, im: 1.0 };

    pub const fn new(re: f64, im: f64) -> Self {
        Complex { re, im }
    }

    pub const fn real(re: f64) -> Self {
        Complex { re, im: 0.0 }
    }

    /// `magnitude ∠ angle` with the angle in radians.
    pub fn polar(magnitude: f64, angle: f64) -> Self {
        Complex::new(magnitude * angle.cos(), magnitude * angle.sin())
    }

    /// `magnitude ∠ angle` with the angle in degrees.
    pub fn polar_deg(magnitude: f64, degrees: f64) -> Self {
        Complex::polar(magnitude, degrees.to_radians())
    }

    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }

    /// Angle in radians, -π to π.
    pub fn arg(self) -> f64 {
        self.im.atan2(self.re)
    }

    /// Angle in degrees, -180 to 180.
    pub fn deg(self) -> f64 {
        self.arg().to_degrees()
    }

    pub fn conj(self) -> Self {
        Complex::new(self.re, -self.im)
    }

    /// Squared magnitude.
    pub fn norm_sq(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    /// `1 / self`, computed directly.
    pub fn recip(self) -> Self {
        let d = self.norm_sq();
        Complex::new(self.re / d, -self.im / d)
    }
}

impl Add for Complex {
    type Output = Complex;
    fn add(self, o: Complex) -> Complex {
        Complex::new(self.re + o.re, self.im + o.im)
    }
}

impl AddAssign for Complex {
    fn add_assign(&mut self, o: Complex) {
        *self = *self + o;
    }
}

impl Sub for Complex {
    type Output = Complex;
    fn sub(self, o: Complex) -> Complex {
        Complex::new(self.re - o.re, self.im - o.im)
    }
}

impl Mul for Complex {
    type Output = Complex;
    fn mul(self, o: Complex) -> Complex {
        Complex::new(
            self.re * o.re - self.im * o.im,
            self.re * o.im + self.im * o.re,
        )
    }
}

impl Mul<f64> for Complex {
    type Output = Complex;
    fn mul(self, k: f64) -> Complex {
        Complex::new(self.re * k, self.im * k)
    }
}

impl Div for Complex {
    type Output = Complex;
    fn div(self, o: Complex) -> Complex {
        let d = o.re * o.re + o.im * o.im;
        Complex::new(
            (self.re * o.re + self.im * o.im) / d,
            (self.im * o.re - self.re * o.im) / d,
        )
    }
}

impl Neg for Complex {
    type Output = Complex;
    fn neg(self) -> Complex {
        Complex::new(-self.re, -self.im)
    }
}

impl fmt::Display for Complex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.4}{:+.4}j", self.re, self.im)
    }
}
