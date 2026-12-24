//! What each country can see. Contacts sharpen as evidence builds and blur when it stops.
use crate::ballistic::horizon_km;
use crate::fx::*;
use crate::geo::*;
use crate::pack::*;
use crate::relations::*;
use crate::world::*;

pub const RADAR: u8 = 1;
pub const SONAR: u8 = 2;
pub const SAT: u8 = 4;
pub const EYES: u8 = 8;
pub const FRIENDS: u8 = 16;
pub const PINGED: u8 = 32;

#[derive(Clone)]
pub struct Sensor {
    pub pos: V3,
    pub kind: u8,
    pub owner: Nid,
    pub m: i64,
    pub line: Option<V3>,
    pub x: Fx,
    pub array: bool,
    pub gate: bool,
}

/// how far away a submarine is heard, before the listener's own modifiers
pub fn sub_noise_km(knots: u8) -> i64 {
    if knots <= 5 {
        8
    } else if knots <= 12 {
        30
    } else {
        120
    }
}

impl World {
    pub fn sensors_of(&self, n: Nid, out: &mut Vec<Sensor>) {
        let rx = mx(self.md(n).radar_x);
        let sx = mx(self.md(n).sonar_x);
        for b in &self.bases {
            if b.kind == BaseKind::Radar && b.nation == n && b.works() {
                out.push(Sensor {
                    pos: b.pos,
                    kind: RADAR,
                    owner: n,
                    m: 30,
                    line: None,
                    x: rx,
                    array: false,
                    gate: false,
                });
            }
        }
        for l in &self.sonar {
            if l.owner == n && l.hp > 0 {
                out.push(Sensor {
                    pos: l.a,
                    kind: SONAR,
                    owner: n,
                    m: 0,
                    line: Some(l.b),
                    x: sx,
                    array: true,
                    gate: l.gate && self.md(n).gate > 0,
                });
            }
        }
        for (_, u) in self.units_of(n) {
            if !u.out() {
                continue;
            }
            match u.class {
                Class::Ship => {
                    out.push(Sensor {
                        pos: u.pos,
                        kind: RADAR,
                        owner: n,
                        m: 30,
                        line: None,
                        x: ONE,
                        array: false,
                        gate: false,
                    });
                    out.push(Sensor {
                        pos: u.pos,
                        kind: SONAR,
                        owner: n,
                        m: 0,
                        line: None,
                        x: ONE,
                        array: u.array,
                        gate: false,
                    });
                }
                Class::Sub => out.push(Sensor {
                    pos: u.pos,
                    kind: SONAR,
                    owner: n,
                    m: 0,
                    line: None,
                    x: Fx::ratio(3, 2),
                    array: true,
                    gate: false,
                }),
                _ => out.push(Sensor {
                    pos: u.pos,
                    kind: RADAR,
                    owner: n,
                    m: 9000,
                    line: None,
                    x: ONE,
                    array: false,
                    gate: false,
                }),
            }
        }
    }
    /// ceiling on confidence this sensor can give about that unit right now, 0 if it sees nothing
    pub fn sense(&self, s: &Sensor, u: &Unit) -> i32 {
        // nothing sees past 1400 km: skip the trigonometry for almost every pair
        const FAR: i64 = 55_000_000_000_000_000;
        if s.pos.chord2(u.pos) > FAR {
            return 0;
        }
        match (s.kind, u.class) {
            (RADAR, Class::Sub)
            | (SONAR, Class::Ship)
            | (SONAR, Class::Fighter)
            | (SONAR, Class::Bomber)
            | (_, Class::Missile) => 0,
            (RADAR, c) => {
                let mut km = horizon_km(
                    Fx::int(s.m),
                    Fx::int(if c == Class::Ship {
                        30
                    } else if matches!(u.task, Task::Bomb { .. }) {
                        150
                    } else {
                        10_000
                    }),
                ) * s.x;
                if c == Class::Ship {
                    km = km * mx(self.md(u.owner).noise_x);
                    if self.stormy(u.pos) {
                        km = km / Fx::int(2);
                    }
                }
                if !s.pos.within(u.pos, km) {
                    0
                } else if s.pos.within(u.pos, Fx::int(28)) {
                    95
                } else {
                    74
                }
            }
            _ => {
                let mut km = Fx::int(sub_noise_km(u.knots))
                    * s.x
                    * mx(self.md(u.owner).sub_noise_x)
                    * mx(self.md(u.owner).noise_x);
                let storm = self.stormy(u.pos) || self.stormy(s.pos);
                if storm {
                    km = km / Fx::int(2);
                }
                if let Some(b) = s.line {
                    let d = u.pos.km_to_segment(s.pos, b);
                    if s.gate && d < Fx::int(60) {
                        return 72;
                    }
                    return if d < (km * Fx::ratio(6, 5)).max(Fx::int(25)) { 52 } else { 0 };
                }
                if u.deep && !s.array {
                    km = km * Fx::ratio(3, 10);
                }
                let d = s.pos.km(u.pos);
                if d < km {
                    return if d < Fx::int(12) { 66 } else { 48 };
                }
                // sound bends down and comes back up about 55 km away in deep water
                if d > Fx::int(51)
                    && d < Fx::int(59)
                    && u.knots >= 5
                    && self.geo.depth(u.pos) == 3
                    && self.geo.depth(s.pos) == 3
                    && !storm
                {
                    return 34;
                }
                0
            }
        }
    }
    /// The same fog for AI countries: does n know about this unit from its own sensors?
    pub fn knows(&self, n: Nid, u: Uid) -> i32 {
        let mut v = vec![];
        self.sensors_of(n, &mut v);
        let x = &self.units[u as usize];
        v.iter().map(|s| self.sense(s, x)).max().unwrap_or(0)
    }
    pub fn sharing(&self, h: Nid, a: Nid) -> bool {
        a != h
            && self.rel.band(h, a) == Band::Ally
            && !self.n(a).deaf_to.contains(&h)
            && self.n(a).pivot.as_ref().map_or(true, |p| p.stage == Stage::Rumour || p.partner == h)
            && !self.n(a).exile
            || self.n(a).radar_to.contains(&h)
    }
    /// What n would report about sats: base counts from the last pass it could buy or borrow
    pub fn sat_access(&self, n: Nid) -> bool {
        self.sats() && (self.tier(n) <= 2 || (0..self.count()).any(|a| self.tier(a) <= 2 && self.ally(n, a)))
    }

    pub fn sweep(&mut self, dt: i64) {
        // satellites pass each base every six hours; half the passes are optical and need daylight and clear sky
        if self.sats() {
            for k in 0..self.bases.len() {
                let slot = (k as i64 * 7919 * 1000) % (6 * HOUR);
                if (self.now - slot).div_euclid(6 * HOUR) == (self.now - dt - slot).div_euclid(6 * HOUR) {
                    continue;
                }
                let p = self.bases[k].pos;
                let optical = (self.now / (6 * HOUR)) % 2 == 0;
                if optical && (!self.daylight(p) || self.stormy(p)) {
                    continue;
                }
                let mut c = [0u8; 5];
                for u in &self.units {
                    if u.at == Some(k as Bid) && u.alive() && !u.hidden {
                        c[u.class as usize] += 1;
                    }
                }
                self.bases[k].seen = Some((self.now, c));
            }
        }
        for h in self.humans() {
            self.sweep_for(h, dt);
        }
    }
    fn sweep_for(&mut self, h: Nid, dt: i64) {
        let mut own = vec![];
        self.sensors_of(h, &mut own);
        let n_own = own.len();
        let allies: Vec<Nid> = (0..self.count()).filter(|a| self.sharing(h, *a)).collect();
        for a in &allies {
            self.sensors_of(*a, &mut own);
        }
        let mut cs = self.contacts.remove(&h).unwrap_or_default();
        let mins = Fx::ratio(dt, MIN);
        let sat = self.sat_access(h);
        let rate = ONE - (mins / Fx::int(14)).exp2_neg();
        let fade = (mins / Fx::int(420)).exp2_neg();
        let total = self.units.len();
        for u in 0..total + self.decoys.len() {
            let (cap, src, uid, pos, knots, deep, owner);
            if u < total {
                let x = &self.units[u];
                if x.owner == h || !x.out() || x.hidden {
                    continue;
                }
                // allied units report themselves
                if allies.contains(&x.owner) && x.class != Class::Sub {
                    continue;
                }
                let (mut c, mut s) = (0, 0u8);
                for (k, sn) in own.iter().enumerate() {
                    let v = self.sense(sn, x);
                    if v == 0 {
                        continue;
                    }
                    if k >= n_own {
                        // friends leave out what would embarrass somebody they like more than you
                        if self.rel.score(sn.owner, x.owner) > self.rel.score(sn.owner, h)
                            || self.n(sn.owner).doctored.contains(&h)
                        {
                            continue;
                        }
                        s |= FRIENDS;
                    }
                    s |= sn.kind;
                    c = c.max(v);
                }
                if sat && x.class == Class::Ship {
                    let slot = (u as i64 * 104_729 * 1000) % (9 * HOUR);
                    if (self.now - slot).div_euclid(9 * HOUR) != (self.now - dt - slot).div_euclid(9 * HOUR)
                        && self.daylight(x.pos)
                        && !self.stormy(x.pos)
                    {
                        c = c.max(58);
                        s |= SAT;
                    }
                }
                if s.count_ones() >= 2 && c > 0 {
                    c = (c + 14).min(99);
                }
                if x.stealth {
                    c = c.min(55);
                }
                cap = c;
                src = s;
                uid = u as Uid;
                pos = x.pos;
                knots = x.knots;
                deep = x.deep;
                owner = x.owner;
            } else {
                let d = &self.decoys[u - total];
                if d.by == h || d.until <= self.now {
                    continue;
                }
                let near = own.iter().any(|s| {
                    s.pos.within(d.pos, Fx::int(if d.class == Class::Sub { 130 } else { 400 }))
                        && (s.kind == SONAR) == (d.class == Class::Sub)
                });
                cap = if near { 44 } else { 0 };
                src = if d.class == Class::Sub { SONAR } else { RADAR };
                uid = DECOY0 + (u - total) as Uid;
                pos = d.pos;
                knots = 9;
                deep = false;
                owner = NONE;
            }
            let i = cs.iter().position(|c| c.uid == uid);
            if cap == 0 {
                continue;
            }
            let i = match i {
                Some(i) => i,
                None => {
                    let no = cs.iter().map(|c| c.no).max().unwrap_or(0) + 1;
                    cs.push(Contact {
                        no,
                        uid,
                        conf: Fx::int(9),
                        pos,
                        err: Fx::int(120),
                        t: self.now,
                        first: self.now,
                        src: 0,
                        heading: ZERO,
                        seen: false,
                        knots,
                        deep,
                        track: vec![],
                    });
                    cs.len() - 1
                }
            };
            let was = cs[i].conf;
            {
                let c = &mut cs[i];
                let cap = Fx::int(cap as i64);
                let r = if src & SAT != 0 { Fx::ratio(3, 4) } else { rate };
                if cap > c.conf {
                    c.conf += (cap - c.conf) * r;
                }
                c.t = self.now;
                c.src |= src;
                c.knots = knots;
                c.deep = deep;
                c.seen = true;
                if c.track.last().map_or(true, |p| !p.within(pos, Fx::int(60))) {
                    c.track.push(pos);
                    if c.track.len() > 14 {
                        c.track.remove(0);
                    }
                }
                if c.track.len() >= 2 {
                    let k = c.track.len();
                    c.heading = c.track[k - 2].bearing(pos);
                }
                c.err = ((Fx::int(100) - c.conf) * Fx::ratio(if src & SONAR != 0 { 9 } else { 5 }, 10)).max(Fx::int(4));
                // the reported fix is off by up to half the circle, in a direction that drifts slowly
                let hsh = hash(&[uid as u64, c.no as u64, (self.now / (3 * HOUR)) as u64]);
                c.pos = if c.conf > Fx::int(85) {
                    pos
                } else {
                    pos.dest(Fx((hsh & 0xffff_ffff) as i64) * TAU, c.err * Fx::ratio((hsh >> 40) as i64 & 63, 128))
                };
            }
            let c = &cs[i];
            // tell the player about new submarines, warships near home, and moments of identification
            let (conf, no, cp) = (c.conf, c.no, c.pos);
            let class = if u < total { self.units[u].class } else { self.decoys[u - total].class };
            if was < Fx::int(30) && conf >= Fx::int(30) && class == Class::Sub {
                let nearby = self.place(cp);
                self.alert(h, "red", "Contact", format!("Unknown submarine, {nearby}"), Some(cp), NONE, false);
            }
            if was < Fx::int(60) && conf >= Fx::int(60) && class == Class::Sub && owner != NONE {
                let nm = self.the(owner);
                self.alert(
                    h,
                    "red",
                    "Sonar",
                    format!("Contact {no:02} identified: a submarine of {nm}"),
                    Some(cp),
                    owner,
                    false,
                );
                if !self.n(h).subs_found.contains(&uid) {
                    self.nm(h).subs_found.push(uid);
                }
            }
        }
        for c in cs.iter_mut() {
            if c.t < self.now {
                c.conf = c.conf * fade;
                c.err += Fx::int(c.knots as i64 * 2) * mins / Fx::int(60);
                c.seen = false;
            }
        }
        let now = self.now;
        let units = &self.units;
        cs.retain(|c| {
            c.conf > Fx::int(7)
                && now - c.t < 30 * HOUR
                && c.err < Fx::int(700)
                && (c.uid >= DECOY0 || {
                    let u = &units[c.uid as usize];
                    u.alive() && (u.at.is_none() || now - c.t < 2 * HOUR)
                })
        });
        self.contacts.insert(h, cs);
    }
    /// Active sonar: everything within 45 km, layer or not. Everyone listening hears it too.
    pub fn ping(&mut self, u: Uid) -> Result<String, String> {
        let x = self.units[u as usize].clone();
        if !x.out() || !x.class.sea() {
            return Err("Only a ship or submarine at sea can ping".into());
        }
        let h = x.owner;
        let mut hits = 0;
        let now = self.now;
        for k in 0..self.units.len() {
            let t = &self.units[k];
            if t.owner == h || t.class != Class::Sub || !t.out() || !t.pos.within(x.pos, Fx::int(45)) {
                continue;
            }
            let (pos, stealth, knots, deep) = (t.pos, t.stealth, t.knots, t.deep);
            hits += 1;
            if let Some(cs) = self.contacts.get_mut(&h) {
                let no = cs.iter().map(|c| c.no).max().unwrap_or(0) + 1;
                let i = cs.iter().position(|c| c.uid == k as Uid).unwrap_or_else(|| {
                    cs.push(Contact {
                        no,
                        uid: k as Uid,
                        conf: ZERO,
                        pos,
                        err: ZERO,
                        t: now,
                        first: now,
                        src: 0,
                        heading: ZERO,
                        seen: true,
                        knots,
                        deep,
                        track: vec![pos],
                    });
                    cs.len() - 1
                });
                let c = &mut cs[i];
                c.conf = c.conf.max(Fx::int(if stealth { 55 } else { 86 }));
                c.pos = pos;
                c.err = Fx::int(3);
                c.t = now;
                c.src |= PINGED;
                if !stealth && !self.nations[h as usize].subs_found.contains(&(k as Uid)) {
                    self.nations[h as usize].subs_found.push(k as Uid);
                }
            }
        }
        for o in self.humans() {
            if o != h && self.units_of(o).any(|(_, t)| t.out() && t.class.sea() && t.pos.within(x.pos, Fx::int(110))) {
                if let Some(cs) = self.contacts.get_mut(&o) {
                    let no = cs.iter().map(|c| c.no).max().unwrap_or(0) + 1;
                    if let Some(c) = cs.iter_mut().find(|c| c.uid == u) {
                        c.conf = c.conf.max(Fx::int(80));
                        c.t = now;
                    } else {
                        cs.push(Contact {
                            no,
                            uid: u,
                            conf: Fx::int(80),
                            pos: x.pos,
                            err: Fx::int(4),
                            t: now,
                            first: now,
                            src: SONAR,
                            heading: ZERO,
                            seen: true,
                            knots: x.knots,
                            deep: false,
                            track: vec![x.pos],
                        });
                    }
                }
            }
        }
        Ok(if hits == 0 {
            "Ping: nothing within 45 km".into()
        } else {
            format!("Ping: {hits} echo{}", if hits == 1 { "" } else { "es" })
        })
    }
    /// a short human name for a patch of sea or land
    /// the same place, ready for a sentence
    pub fn whereabouts(&self, p: V3) -> String {
        let sea = self.geo.is_sea(p) || self.geo.owner_at(p) == NOBODY;
        format!("{} {}{}", if sea { "in" } else { "near" }, if sea { "the " } else { "" }, self.place(p))
    }
    pub fn place(&self, p: V3) -> String {
        const SEAS: [(&str, f64, f64); 46] = [
            ("Norwegian Sea", 68.0, 3.0),
            ("Barents Sea", 73.0, 38.0),
            ("Greenland Sea", 76.0, -8.0),
            ("Denmark Strait", 66.5, -28.0),
            ("North Sea", 56.0, 3.0),
            ("Baltic Sea", 57.0, 19.5),
            ("Bay of Biscay", 45.5, -5.0),
            ("English Channel", 50.0, -2.0),
            ("North Atlantic", 50.0, -30.0),
            ("mid-Atlantic", 30.0, -45.0),
            ("Labrador Sea", 57.0, -53.0),
            ("Gulf of Mexico", 25.0, -90.0),
            ("Caribbean", 15.0, -75.0),
            ("western Mediterranean", 39.0, 5.0),
            ("eastern Mediterranean", 34.0, 27.0),
            ("Adriatic", 43.0, 15.0),
            ("Black Sea", 43.3, 34.0),
            ("Red Sea", 20.0, 38.0),
            ("Gulf of Aden", 12.0, 48.0),
            ("Persian Gulf", 26.8, 51.5),
            ("Gulf of Oman", 24.6, 58.8),
            ("Arabian Sea", 15.0, 64.0),
            ("Bay of Bengal", 14.0, 88.0),
            ("Andaman Sea", 11.0, 95.5),
            ("Indian Ocean", -10.0, 78.0),
            ("southern Indian Ocean", -35.0, 75.0),
            ("South China Sea", 13.5, 114.0),
            ("Gulf of Thailand", 9.5, 101.5),
            ("East China Sea", 29.0, 125.0),
            ("Yellow Sea", 36.0, 123.0),
            ("Sea of Japan", 40.0, 135.0),
            ("Sea of Okhotsk", 55.0, 149.0),
            ("Bering Sea", 58.0, -178.0),
            ("Philippine Sea", 19.0, 132.0),
            ("Java Sea", -5.0, 111.0),
            ("Banda Sea", -5.5, 127.0),
            ("Timor Sea", -11.0, 127.0),
            ("Coral Sea", -17.0, 155.0),
            ("Tasman Sea", -38.0, 160.0),
            ("western Pacific", 25.0, 160.0),
            ("central Pacific", 5.0, -160.0),
            ("eastern Pacific", 15.0, -120.0),
            ("Gulf of Alaska", 56.0, -146.0),
            ("South Pacific", -35.0, -120.0),
            ("South Atlantic", -25.0, -15.0),
            ("Gulf of Guinea", 1.0, 3.0),
        ];
        let o = self.geo.owner_at(p);
        if o != NOBODY && !self.geo.is_sea(p) {
            return self.the(o);
        }
        SEAS.iter().min_by_key(|s| V3::deg(s.1, s.2).chord2(p)).unwrap().0.into()
    }
}
