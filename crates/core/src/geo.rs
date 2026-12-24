//! The sphere. Positions are unit vectors with Q30 components: no special cases at the poles or the date line.
use crate::fx::*;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::BTreeMap;

pub const R_KM: Fx = Fx::int(6371);
const Q: i64 = 1 << 30;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct V3(pub i32, pub i32, pub i32);

fn q30(f: Fx) -> i32 {
    (f.0 >> 2).clamp(-Q, Q) as i32
}
fn fx(q: i32) -> Fx {
    Fx((q as i64) << 2)
}

impl V3 {
    pub fn deg(lat: f64, lon: f64) -> V3 {
        V3::rad(Fx::from_f64(lat) * PI / Fx::int(180), Fx::from_f64(lon) * PI / Fx::int(180))
    }
    pub fn rad(lat: Fx, lon: Fx) -> V3 {
        let c = lat.cos();
        V3(q30(c * lon.cos()), q30(c * lon.sin()), q30(lat.sin()))
    }
    /// latitude and longitude in radians
    pub fn latlon(self) -> (Fx, Fx) {
        let (x, y, z) = (fx(self.0), fx(self.1), fx(self.2));
        (Fx::atan2(z, (x * x + y * y).sqrt()), Fx::atan2(y, x))
    }
    /// degrees, for views only
    pub fn ll(self) -> (f64, f64) {
        let (a, b) = self.latlon();
        let k = 180.0 / std::f64::consts::PI;
        ((a.f64() * k * 1e4).round() / 1e4, (b.f64() * k * 1e4).round() / 1e4)
    }
    pub fn dot(self, o: V3) -> i64 {
        self.0 as i64 * o.0 as i64 + self.1 as i64 * o.1 as i64 + self.2 as i64 * o.2 as i64
    }
    /// squared chord in Q60: exact, monotonic with distance, no trigonometry
    pub fn chord2(self, o: V3) -> i64 {
        let d = |a: i32, b: i32| {
            let d = a as i64 - b as i64;
            d * d
        };
        d(self.0, o.0) + d(self.1, o.1) + d(self.2, o.2)
    }
    pub fn angle(self, o: V3) -> Fx {
        let c = (self.chord2(o) as u64).isqrt() as i64; // Q30
        Fx(((c << 2) >> 1).min(ONE.0)).asin() * Fx::int(2)
    }
    pub fn km(self, o: V3) -> Fx {
        self.angle(o) * R_KM
    }
    pub fn within(self, o: V3, km: Fx) -> bool {
        self.chord2(o) <= chord2_of(km)
    }
    fn norm(x: Fx, y: Fx, z: Fx) -> V3 {
        let l = (x * x + y * y + z * z).sqrt();
        if l.0 == 0 {
            return V3(Q as i32, 0, 0);
        }
        V3(q30(x / l), q30(y / l), q30(z / l))
    }
    pub fn slerp(self, o: V3, t: Fx) -> V3 {
        if t.0 <= 0 {
            return self;
        }
        if t >= ONE {
            return o;
        }
        let a = self.angle(o);
        let (p, q) = if a < Fx::ratio(1, 50) {
            (ONE - t, t)
        } else {
            let s = a.sin();
            (((ONE - t) * a).sin() / s, (t * a).sin() / s)
        };
        V3::norm(fx(self.0) * p + fx(o.0) * q, fx(self.1) * p + fx(o.1) * q, fx(self.2) * p + fx(o.2) * q)
    }
    pub fn dest(self, bearing: Fx, km: Fx) -> V3 {
        let (lat, lon) = self.latlon();
        let d = km / R_KM;
        let sl = (lat.sin() * d.cos() + lat.cos() * d.sin() * bearing.cos()).clamp(-ONE, ONE);
        let la = sl.asin();
        let lo = lon + Fx::atan2(bearing.sin() * d.sin() * lat.cos(), d.cos() - lat.sin() * sl);
        V3::rad(la, lo)
    }
    pub fn bearing(self, o: V3) -> Fx {
        let ((a, b), (c, d)) = (self.latlon(), o.latlon());
        let l = d - b;
        let r = Fx::atan2(l.sin() * c.cos(), a.cos() * c.sin() - a.sin() * c.cos() * l.cos());
        if r.0 < 0 {
            r + TAU
        } else {
            r
        }
    }
    /// distance to the great-circle segment a-b, good for segments under a few thousand km
    pub fn km_to_segment(self, a: V3, b: V3) -> Fx {
        let l = a.km(b);
        let n = (l.floor() / 25).clamp(1, 60);
        let mut best = Fx::int(99999);
        for i in 0..=n {
            best = best.min(self.km(a.slerp(b, Fx::ratio(i, n))));
        }
        best
    }
}
pub fn chord2_of(km: Fx) -> i64 {
    let h = km / (R_KM * Fx::int(2));
    if h >= HALF_PI {
        return i64::MAX;
    }
    let s = h.sin().0 >> 1; // 2 sin(h) in Q30 is (s << 1)
    let c = s >> 0; // Q31 of sin -> chord Q30 = 2*sin(h) Q30
    c * c
}

// ------------------------------------------------------------------ the sea
pub const W: usize = 1440;
pub const H: usize = 720;
const NW: usize = 720;
const NH: usize = 360;
pub const NOBODY: u8 = 255;

pub struct Geo {
    /// quarter degree: 0 land, 1 shelf, 2 slope, 3 deep
    pub sea: Vec<u8>,
    /// half degree: index into `ids`, or NOBODY
    pub owner: Vec<u8>,
    pub ids: Vec<String>,
    nav: Vec<u8>,
    row: Vec<(i32, i32)>, // Q30 cos, sin of latitude per nav row
    col: Vec<(i32, i32)>, // Q30 cos, sin of longitude per nav column
    cache: RefCell<BTreeMap<(u32, u32, bool), Vec<V3>>>,
    scratch: RefCell<Scratch>,
}
#[derive(Default)]
struct Scratch {
    g: Vec<u32>,
    from: Vec<u32>,
    stamp: Vec<u32>,
    gen: u32,
}

fn unrle(b: &[u8], n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n);
    let mut i = 0;
    while i < b.len() {
        let v = b[i];
        i += 1;
        let (mut k, mut s) = (0usize, 0);
        loop {
            let c = b[i];
            i += 1;
            k |= ((c & 127) as usize) << s;
            s += 7;
            if c < 128 {
                break;
            }
        }
        out.resize(out.len() + k, v);
    }
    assert_eq!(out.len(), n);
    out
}
static DATA: &[u8] = include_bytes!("../data/geo.bin");

impl Geo {
    pub fn load() -> Geo {
        let u = |o: usize| u32::from_le_bytes(DATA[o..o + 4].try_into().unwrap()) as usize;
        assert_eq!(&DATA[..4], b"BGE1");
        let (a, b, c) = (u(4), u(8), u(12));
        let ids = std::str::from_utf8(&DATA[16..16 + a]).unwrap().split(',').map(String::from).collect();
        let sea = unrle(&DATA[16 + a..16 + a + b], W * H);
        let owner = unrle(&DATA[16 + a + b..16 + a + b + c], NW * NH);
        let mut nav = vec![0u8; NW * NH];
        for y in 0..NH {
            for x in 0..NW {
                let s = |dy: usize, dx: usize| sea[(y * 2 + dy) * W + x * 2 + dx] > 0;
                if s(0, 0) || s(0, 1) || s(1, 0) || s(1, 1) {
                    nav[y * NW + x] = 1;
                }
            }
        }
        let rad = |d: i64| Fx::ratio(d, 4) * PI / Fx::int(180); // quarter degrees
        let row: Vec<_> = (0..NH as i64)
            .map(|y| {
                let l = rad(360 - 1 - y * 2);
                (q30(l.cos()), q30(l.sin()))
            })
            .collect();
        let col: Vec<_> = (0..NW as i64)
            .map(|x| {
                let l = rad(x * 2 + 1 - 720);
                (q30(l.cos()), q30(l.sin()))
            })
            .collect();
        for y in 0..NH {
            for x in 0..NW {
                if nav[y * NW + x] == 1 && ice_deg(90 * 2 - y as i64, x as i64 - 360) {
                    nav[y * NW + x] = 2;
                }
            }
        }
        Geo { sea, owner, ids, nav, row, col, cache: Default::default(), scratch: Default::default() }
    }
    fn cell(v: V3, w: usize, h: usize) -> (usize, usize) {
        let (la, lo) = v.latlon();
        let y = ((HALF_PI - la) * Fx::int(h as i64) / PI).floor().clamp(0, h as i64 - 1);
        let x = ((lo + PI) * Fx::int(w as i64) / TAU).floor().rem_euclid(w as i64);
        (x as usize, y as usize)
    }
    pub fn depth(&self, v: V3) -> u8 {
        let (x, y) = Geo::cell(v, W, H);
        self.sea[y * W + x]
    }
    pub fn is_sea(&self, v: V3) -> bool {
        self.depth(v) > 0
    }
    pub fn owner_at(&self, v: V3) -> u8 {
        let (x, y) = Geo::cell(v, NW, NH);
        self.owner[y * NW + x]
    }
    pub fn ice(&self, v: V3) -> bool {
        let (x, y) = Geo::cell(v, NW, NH);
        self.nav[y * NW + x] == 2
    }
    fn center(&self, c: u32) -> V3 {
        let (y, x) = (c as usize / NW, c as usize % NW);
        let (cl, sl) = self.row[y];
        let (co, so) = self.col[x];
        V3(((cl as i64 * co as i64) >> 30) as i32, ((cl as i64 * so as i64) >> 30) as i32, sl)
    }
    /// nearest navigable cell, searched outwards
    fn snap(&self, v: V3, sub: bool) -> Option<u32> {
        let (x, y) = Geo::cell(v, NW, NH);
        let mut best: Option<(i64, u32)> = None;
        for r in 0..14i64 {
            for dy in -r..=r {
                for dx in -r..=r {
                    if dy.abs() != r && dx.abs() != r {
                        continue;
                    }
                    let yy = y as i64 + dy;
                    if yy < 0 || yy >= NH as i64 {
                        continue;
                    }
                    let c = (yy as usize * NW + (x as i64 + dx).rem_euclid(NW as i64) as usize) as u32;
                    let n = self.nav[c as usize];
                    if n == 1 || (sub && n == 2) {
                        let d = self.center(c).chord2(v);
                        if best.map_or(true, |b| (d, c) < b) {
                            best = Some((d, c));
                        }
                    }
                }
            }
            if best.is_some() && r > 0 {
                break;
            }
        }
        best.map(|b| b.1)
    }
    pub fn sea_near(&self, v: V3) -> Option<V3> {
        if self.is_sea(v) && !self.ice(v) {
            Some(v)
        } else {
            self.snap(v, false).map(|c| self.center(c))
        }
    }
    fn clear(&self, a: V3, b: V3, sub: bool) -> bool {
        let l = a.km(b).floor();
        let n = (l / 22).max(1);
        for i in 0..=n {
            let d = l * i / n;
            if d < 45 || l - d < 45 {
                continue;
            } // harbours sit on the coast
            let p = a.slerp(b, Fx::ratio(i, n));
            if !self.is_sea(p) || (!sub && self.ice(p)) {
                return false;
            }
        }
        true
    }
    /// Shortest sea route, as great-circle legs. Pure function of its inputs, so the cache cannot affect results.
    pub fn sea_path(&self, a: V3, b: V3, sub: bool) -> Option<Vec<V3>> {
        if self.clear(a, b, sub) {
            return Some(vec![a, b]);
        }
        let (s, t) = (self.snap(a, sub)?, self.snap(b, sub)?);
        if let Some(p) = self.cache.borrow().get(&(s, t, sub)) {
            return Some(self.pull(a, b, p, sub));
        }
        let cells = self.astar(s, t, sub)?;
        let r = self.pull(a, b, &cells, sub);
        let mut c = self.cache.borrow_mut();
        if c.len() > 4000 {
            c.clear();
        }
        c.insert((s, t, sub), cells);
        Some(r)
    }
    fn astar(&self, s: u32, t: u32, sub: bool) -> Option<Vec<V3>> {
        let mut sc = self.scratch.borrow_mut();
        let n = NW * NH;
        if sc.g.len() != n {
            sc.g = vec![0; n];
            sc.from = vec![0; n];
            sc.stamp = vec![0; n];
        }
        sc.gen += 1;
        let gen = sc.gen;
        let tv = self.center(t);
        // tenths of a km
        let est = |c: u32| -> u32 { (((self.center(c).chord2(tv) as u64).isqrt() as i64 * 63710) >> 30) as u32 };
        let mut open = std::collections::BinaryHeap::new();
        sc.g[s as usize] = 0;
        sc.stamp[s as usize] = gen;
        sc.from[s as usize] = s;
        open.push(std::cmp::Reverse((est(s), s)));
        let mut done = false;
        while let Some(std::cmp::Reverse((f, c))) = open.pop() {
            if c == t {
                done = true;
                break;
            }
            let g = sc.g[c as usize];
            if f > g + est(c) {
                continue;
            }
            let (y, x) = (c as usize / NW, c as usize % NW);
            let dx = ((self.row[y].0 as i64 * 556) >> 30).max(1) as u32;
            for (oy, ox) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1), (-1, -1), (-1, 1), (1, -1), (1, 1)] {
                let yy = y as i64 + oy;
                if yy < 0 || yy >= NH as i64 {
                    continue;
                }
                let d = (yy as usize * NW + (x as i64 + ox).rem_euclid(NW as i64) as usize) as u32;
                let nv = self.nav[d as usize];
                if nv == 0 || (nv == 2 && !sub) {
                    continue;
                }
                let step = if ox == 0 {
                    556
                } else if oy == 0 {
                    dx
                } else {
                    ((dx as u64 * dx as u64 + 556 * 556).isqrt()) as u32
                };
                let ng = g + step;
                if sc.stamp[d as usize] != gen || ng < sc.g[d as usize] {
                    sc.stamp[d as usize] = gen;
                    sc.g[d as usize] = ng;
                    sc.from[d as usize] = c;
                    open.push(std::cmp::Reverse((ng + est(d), d)));
                }
            }
        }
        if !done {
            return None;
        }
        let mut v = vec![self.center(t)];
        let mut c = t;
        while c != s {
            c = sc.from[c as usize];
            v.push(self.center(c));
        }
        v.reverse();
        Some(v)
    }
    /// string pulling: keep only the corners
    fn pull(&self, a: V3, b: V3, cells: &[V3], sub: bool) -> Vec<V3> {
        let mut p = vec![a];
        p.extend_from_slice(cells);
        p.push(b);
        let mut out = vec![a];
        let mut i = 0;
        while i + 1 < p.len() {
            let mut j = p.len() - 1;
            while j > i + 1 && !self.clear(p[i], p[j], sub) {
                j = i + 1 + (j - i - 1) * 3 / 5;
            }
            out.push(p[j]);
            i = j;
        }
        out
    }
}
/// December sea ice edge. Arguments are half degrees.
fn ice_deg(lat2: i64, lon2: i64) -> bool {
    let (lat, lon) = (lat2 / 2, lon2.div_euclid(2));
    let edge = match lon {
        -180..=-121 => 70,
        -120..=-61 => {
            if lat < 66 && lon >= -95 && lon <= -78 {
                56
            } else {
                66
            }
        }
        -60..=-21 => 73,
        -20..=9 => 77,
        10..=44 => 79,
        45..=69 => 76,
        _ => 71,
    };
    lat >= edge
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn distances() {
        let (l, n) = (V3::deg(51.5, -0.12), V3::deg(40.7, -74.0));
        let d = l.km(n).f64();
        assert!((d - 5570.0).abs() < 12.0, "{d}");
        assert!(l.within(n, Fx::int(5600)) && !l.within(n, Fx::int(5500)));
        let p = l.dest(l.bearing(n), l.km(n));
        assert!(p.km(n).f64() < 1.0);
        let (a, b) = (V3::deg(10.0, 179.99), V3::deg(10.0, -179.99));
        assert!(a.km(b).f64() < 3.0);
        assert!((V3::deg(-33.0, 151.0).ll().0 + 33.0).abs() < 1e-3);
    }
    #[test]
    fn sea_routes() {
        let g = Geo::load();
        assert_eq!(g.ids.len(), 197);
        assert!(!g.is_sea(V3::deg(48.8, 2.3)) && g.depth(V3::deg(45.0, -30.0)) == 3);
        let run = |a: (f64, f64), b: (f64, f64)| {
            let (a, b) = (V3::deg(a.0, a.1), V3::deg(b.0, b.1));
            let t = std::time::Instant::now();
            let p = g.sea_path(a, b, false).expect("route");
            let km: f64 = p.windows(2).map(|w| w[0].km(w[1]).f64()).sum();
            println!("{:.0} km, {} legs, {:?}", km, p.len(), t.elapsed());
            km
        };
        assert!(run((50.8, -1.1), (36.6, -6.3)) < 2400.0); // Portsmouth to Rota
        assert!(run((50.8, -1.1), (18.9, 72.8)) < 13000.0); // to Mumbai through Suez
        assert!(run((36.95, -76.3), (32.7, -117.2)) < 9500.0); // Norfolk to San Diego through Panama
        assert!(run((43.1, 131.9), (54.65, 19.9)) < 26000.0); // Vladivostok to Baltiysk
        assert!(run((46.5, 30.7), (31.2, 29.9)) < 2600.0); // Odesa to Alexandria
        run((56.07, -4.8), (64.15, -21.9));
    }
}
