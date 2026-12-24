//! Q32.32 fixed point. Every number that can affect the simulation goes through this type,
//! so server, browser and replay agree to the last bit.
use serde::{Deserialize, Serialize};
use std::ops::*;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Debug, Serialize, Deserialize)]
pub struct Fx(pub i64);

pub const ONE: Fx = Fx(1 << 32);
pub const ZERO: Fx = Fx(0);
pub const PI: Fx = Fx(13493037705);
pub const HALF_PI: Fx = Fx(6746518852);
pub const TAU: Fx = Fx(26986075409);
const LN2: Fx = Fx(2977044472);

impl Fx {
    pub const fn int(v: i64) -> Fx {
        Fx(v << 32)
    }
    pub const fn ratio(a: i64, b: i64) -> Fx {
        Fx(((a as i128) << 32).wrapping_div(b as i128) as i64)
    }
    /// Only for loading pack data. f64 multiply and truncate are exact IEEE operations on every target.
    pub fn from_f64(v: f64) -> Fx {
        Fx((v * 4294967296.0) as i64)
    }
    /// Only for views. Never feed the result back into the simulation.
    pub fn f64(self) -> f64 {
        self.0 as f64 / 4294967296.0
    }
    pub const fn floor(self) -> i64 {
        self.0 >> 32
    }
    pub const fn round(self) -> i64 {
        (self.0 + (1 << 31)) >> 32
    }
    pub fn abs(self) -> Fx {
        Fx(self.0.abs())
    }
    pub fn clamp(self, lo: Fx, hi: Fx) -> Fx {
        Fx(self.0.clamp(lo.0, hi.0))
    }
    pub fn min(self, o: Fx) -> Fx {
        Fx(self.0.min(o.0))
    }
    pub fn max(self, o: Fx) -> Fx {
        Fx(self.0.max(o.0))
    }
    pub fn sqrt(self) -> Fx {
        if self.0 <= 0 {
            return ZERO;
        }
        Fx(((self.0 as u128) << 32).isqrt() as i64)
    }
    pub fn sin(self) -> Fx {
        let mut x = self.0 % TAU.0;
        if x > PI.0 {
            x -= TAU.0
        }
        if x < -PI.0 {
            x += TAU.0
        }
        if x > HALF_PI.0 {
            x = PI.0 - x
        }
        if x < -HALF_PI.0 {
            x = -PI.0 - x
        }
        let x = Fx(x);
        let x2 = x * x;
        // Taylor to x^15, Horner form
        let mut r = ONE;
        for k in [14i64, 12, 10, 8, 6, 4, 2] {
            r = ONE - x2 * r / Fx::int(k * (k + 1));
        }
        x * r
    }
    pub fn cos(self) -> Fx {
        (self + HALF_PI).sin()
    }
    pub fn atan(self) -> Fx {
        // two half-angle steps bring any argument under 0.2, then a short series
        if self.0 < 0 {
            return -(-self).atan();
        }
        if self > ONE {
            return HALF_PI - (ONE / self).atan();
        }
        let h = |v: Fx| v / (ONE + (ONE + v * v).sqrt());
        let y = h(h(self));
        let y2 = y * y;
        let mut r = ZERO;
        for k in [15i64, 13, 11, 9, 7, 5, 3, 1] {
            r = ONE / Fx::int(k) - y2 * r;
        }
        y * r * Fx::int(4)
    }
    pub fn atan2(y: Fx, x: Fx) -> Fx {
        if x.0 == 0 && y.0 == 0 {
            return ZERO;
        }
        if x.0.abs() >= y.0.abs() {
            let a = (y / x).atan();
            if x.0 > 0 {
                a
            } else if y.0 >= 0 {
                a + PI
            } else {
                a - PI
            }
        } else {
            let a = (x / y).atan();
            if y.0 > 0 {
                HALF_PI - a
            } else {
                -HALF_PI - a
            }
        }
    }
    pub fn asin(self) -> Fx {
        let s = self.clamp(-ONE, ONE);
        Fx::atan2(s, (ONE - s * s).sqrt())
    }
    pub fn acos(self) -> Fx {
        HALF_PI - self.asin()
    }
    /// 2^-x for x >= 0
    pub fn exp2_neg(self) -> Fx {
        if self.0 <= 0 {
            return ONE;
        }
        let n = self.floor();
        if n >= 40 {
            return ZERO;
        }
        let f = Fx(self.0 & 0xffff_ffff) * LN2;
        let mut r = ONE;
        for k in [9i64, 8, 7, 6, 5, 4, 3, 2, 1] {
            r = ONE - f * r / Fx::int(k);
        }
        Fx(r.0 >> n)
    }
}
impl From<i32> for Fx {
    fn from(v: i32) -> Fx {
        Fx::int(v as i64)
    }
}
impl Add for Fx {
    type Output = Fx;
    fn add(self, o: Fx) -> Fx {
        Fx(self.0 + o.0)
    }
}
impl Sub for Fx {
    type Output = Fx;
    fn sub(self, o: Fx) -> Fx {
        Fx(self.0 - o.0)
    }
}
impl Neg for Fx {
    type Output = Fx;
    fn neg(self) -> Fx {
        Fx(-self.0)
    }
}
impl Mul for Fx {
    type Output = Fx;
    fn mul(self, o: Fx) -> Fx {
        Fx(((self.0 as i128 * o.0 as i128) >> 32) as i64)
    }
}
impl Div for Fx {
    type Output = Fx;
    fn div(self, o: Fx) -> Fx {
        if o.0 == 0 {
            ZERO
        } else {
            Fx((((self.0 as i128) << 32) / o.0 as i128) as i64)
        }
    }
}
impl AddAssign for Fx {
    fn add_assign(&mut self, o: Fx) {
        self.0 += o.0
    }
}
impl SubAssign for Fx {
    fn sub_assign(&mut self, o: Fx) {
        self.0 -= o.0
    }
}
impl std::iter::Sum for Fx {
    fn sum<I: Iterator<Item = Fx>>(i: I) -> Fx {
        i.fold(ZERO, |a, b| a + b)
    }
}

/// PCG32. One stream per match, seeded from the match record.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rng {
    s: u64,
    inc: u64,
}
impl Rng {
    pub fn new(seed: u64) -> Rng {
        let mut r = Rng { s: 0, inc: 0xda3e39cb94b95bdb };
        r.next();
        r.s = r.s.wrapping_add(seed);
        r.next();
        r
    }
    pub fn next(&mut self) -> u32 {
        let o = self.s;
        self.s = o.wrapping_mul(6364136223846793005).wrapping_add(self.inc);
        let x = (((o >> 18) ^ o) >> 27) as u32;
        x.rotate_right((o >> 59) as u32)
    }
    /// uniform in 0..n
    pub fn below(&mut self, n: u32) -> u32 {
        if n == 0 {
            0
        } else {
            ((self.next() as u64 * n as u64) >> 32) as u32
        }
    }
    pub fn range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + self.below((hi - lo + 1).max(1) as u32) as i32
    }
    /// true with probability p percent
    pub fn pct(&mut self, p: i32) -> bool {
        (self.below(10000) as i32) < p * 100
    }
    pub fn chance(&mut self, p: Fx) -> bool {
        (self.next() as i64) < p.0
    }
    pub fn unit(&mut self) -> Fx {
        Fx(self.next() as i64)
    }
    pub fn pick<'a, T>(&mut self, v: &'a [T]) -> Option<&'a T> {
        if v.is_empty() {
            None
        } else {
            Some(&v[self.below(v.len() as u32) as usize])
        }
    }
    /// index weighted by non-negative weights
    pub fn weighted(&mut self, w: &[i64]) -> Option<usize> {
        let t: i64 = w.iter().map(|x| (*x).max(0)).sum();
        if t <= 0 {
            return None;
        }
        let mut r = ((self.next() as u128 * t as u128) >> 32) as i64;
        for (i, x) in w.iter().enumerate() {
            let x = (*x).max(0);
            if r < x {
                return Some(i);
            }
            r -= x;
        }
        None
    }
}
pub fn hash(parts: &[u64]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for p in parts {
        for b in p.to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    h ^ (h >> 29)
}

#[cfg(test)]
mod t {
    use super::*;
    fn near(a: Fx, b: f64, e: f64) {
        assert!((a.f64() - b).abs() < e, "{} vs {}", a.f64(), b)
    }
    #[test]
    fn trig() {
        for i in -100..100 {
            let x = i as f64 * 0.0731;
            let f = Fx::from_f64(x);
            near(f.sin(), x.sin(), 2e-8);
            near(f.cos(), x.cos(), 2e-8);
            near(f.atan(), x.atan(), 2e-8);
            near(Fx::atan2(f, Fx::from_f64(0.7)), x.atan2(0.7), 2e-8);
            near(Fx::atan2(f, Fx::from_f64(-0.7)), x.atan2(-0.7), 2e-8);
        }
        for i in -50..=50 {
            let x = i as f64 / 50.0;
            near(Fx::from_f64(x).acos(), x.acos(), 1e-4);
        }
        for i in 0..60 {
            let x = i as f64 * 0.21;
            near(Fx::from_f64(x).exp2_neg(), (-x).exp2(), 1e-8);
            near(Fx::from_f64(x).sqrt(), x.sqrt(), 1e-8);
        }
    }
}
