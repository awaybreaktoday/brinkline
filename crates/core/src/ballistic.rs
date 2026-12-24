//! Two-body flight on a non-rotating, airless Earth: the minimum-energy ellipse between two points.
use crate::fx::*;
use crate::geo::*;

/// sqrt(R^3 / mu) in seconds
fn ts() -> Fx {
    Fx::ratio(80_681, 100)
}

#[derive(Clone, Copy, Debug)]
pub struct Arc {
    pub half: Fx,
    pub a: Fx,
    pub e: Fx,
    pub e0: Fx,
    pub secs: Fx,
}

impl Arc {
    /// `km` is ground range. Lengths inside are in Earth radii.
    pub fn new(km: Fx) -> Arc {
        let half = (km / R_KM / Fx::int(2)).max(Fx::ratio(1, 1000));
        let (s, c) = (half.sin(), half.cos());
        let a = (ONE + s) / Fx::int(2);
        let e = c / (ONE + s);
        let e0 = ((ONE - ONE / a) / e).acos(); // eccentric anomaly at burnout
        let n = ts() * (a * a * a).sqrt();
        Arc { half, a, e, e0, secs: Fx::int(2) * n * (PI - e0 + e * e0.sin()) }
    }
    pub fn apogee_km(&self) -> Fx {
        (self.a * (ONE + self.e) - ONE) * R_KM
    }
    /// ground fraction (0..1) and height in km at flight fraction t
    pub fn at(&self, t: Fx) -> (Fx, Fx) {
        if t.0 <= 0 {
            return (ZERO, ZERO);
        }
        if t >= ONE {
            return (ONE, ZERO);
        }
        let m0 = self.e0 - self.e * self.e0.sin();
        let m = m0 + (PI - m0) * Fx::int(2) * t;
        let mut x = self.e0 + (TAU - self.e0 - self.e0) * t;
        for _ in 0..6 {
            x -= (x - self.e * x.sin() - m) / (ONE - self.e * x.cos());
        }
        let r = self.a * (ONE - self.e * x.cos());
        let nu = Fx::atan2((ONE - self.e * self.e).sqrt() * x.sin(), x.cos() - self.e);
        let nu = if nu.0 < 0 { nu + TAU } else { nu };
        let g = (nu - (PI - self.half)) / (self.half * Fx::int(2));
        (g.clamp(ZERO, ONE), ((r - ONE) * R_KM).max(ZERO))
    }
}
/// Straight-line radar over a round Earth. Heights in metres, answer in km.
pub fn horizon_km(radar_m: Fx, target_m: Fx) -> Fx {
    Fx::ratio(412, 100) * (radar_m.sqrt() + target_m.sqrt())
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn design_table() {
        // range, peak height, minutes, seconds on screen at 15x: straight from the design document
        for (km, h, min, scr) in [
            (500, 123.0, 5.5, 22.0),
            (2000, 459.0, 11.7, 47.0),
            (5500, 1041.0, 21.9, 88.0),
            (8000, 1264.0, 28.0, 112.0),
            (10000, 1319.0, 32.2, 129.0),
            (12000, 1265.0, 35.7, 143.0),
        ] {
            let a = Arc::new(Fx::int(km));
            let m = a.secs.f64() / 60.0;
            println!("{km} {:.0} {:.2} {:.1}", a.apogee_km().f64(), m, m * 4.0);
            assert!((a.apogee_km().f64() - h).abs() < 1.5 && (m - min).abs() < 0.08 && (m * 4.0 - scr).abs() < 0.8);
            let (g, hh) = a.at(Fx::ratio(1, 2));
            assert!((g.f64() - 0.5).abs() < 1e-3 && (hh.f64() - h).abs() < 2.0);
            assert!(a.at(Fx::ratio(1, 100)).1 < a.at(Fx::ratio(1, 4)).1);
        }
    }
    #[test]
    fn horizon_table() {
        for (r, t, km) in [(30, 10000, 435.0), (30, 100, 64.0), (30, 30, 45.0), (9000, 30, 413.0)] {
            assert!((horizon_km(Fx::int(r), Fx::int(t)).f64() - km).abs() < 1.0);
        }
    }
}
