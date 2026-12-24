//! Watches the match, not any country. It opens doors: a wobbling government, an incident at sea, a warning light.
//! It never moves a player's forces and never decides who wins.
use crate::fx::*;
use crate::geo::*;
use crate::pack::*;
use crate::relations::*;
use crate::world::*;

#[derive(Clone, Debug)]
pub struct Director {
    pub pivots: Vec<i64>,
    pub crises: Vec<i64>,
    pub alarms: Vec<(i64, u8)>,
    /// when each running crisis burns out
    pub running: Vec<i64>,
    /// a false flag that will surface: when, who did it, to whom, and who was blamed
    pub exposures: Vec<(i64, Nid, Nid, Nid)>,
    /// leaders do not all lie at once: the earliest the next one will
    pub next_lie: i64,
    /// evidence somebody paid to collect: when, for whom, the truth, and the accused
    pub inquiries: Vec<(i64, Nid, Nid, Nid)>,
    pub off: bool,
    pub nudged: bool,
    pub quiet_until: i64,
}

/// tension the match would like to have, 0..100, at each day: rise, spike, breather
const CURVE: [i32; 15] = [8, 14, 24, 38, 56, 66, 40, 36, 52, 72, 78, 48, 58, 84, 90];

impl Director {
    pub fn new(rng: &mut Rng, cfg: &Config) -> Director {
        let span = cfg.match_days as i64 * DAY;
        // spread over the match with some jitter, none in the first half day or the last day
        let mut spread = |n: i32, lo: i64, hi: i64| -> Vec<i64> {
            (0..n as i64)
                .map(|k| {
                    let slot = (hi - lo) / n as i64;
                    lo + slot * k + rng.below((slot / MIN) as u32) as i64 * MIN
                })
                .collect()
        };
        let pivots = spread(cfg.pivots_per_match, DAY / 2, span - 3 * DAY / 2);
        let crises = spread(cfg.crises_per_match, DAY, span - DAY / 2);
        Director {
            pivots,
            crises,
            alarms: vec![],
            running: vec![],
            exposures: vec![],
            next_lie: 7 * HOUR,
            inquiries: vec![],
            off: false,
            nudged: false,
            quiet_until: 0,
        }
    }
}
pub fn ideal(now: i64) -> i32 {
    let d = (now / DAY).clamp(0, 13) as usize;
    let f = (now % DAY * 100 / DAY) as i32;
    CURVE[d] + (CURVE[d + 1] - CURVE[d]) * f / 100
}

impl World {
    pub fn tension_add(&mut self, k: i32) {
        self.tension = (self.tension + Fx::int(k as i64)).clamp(ZERO, Fx::int(100));
    }

    /// every ten game minutes
    pub fn director_step(&mut self) {
        let now = self.now;
        self.pivots_step();
        self.evidence_step();
        self.dir.running.retain(|t| *t > now);
        if self.dir.off {
            return;
        }
        if self.dir.alarms.is_empty() && now < HOUR {
            // nobody is told how many of these there are, or that there may be none
            for h in self.humans() {
                let s = self.n(h).human.unwrap();
                let k = [0, 1, 1, 1, 1, 1, 2, 2][self.rng.below(8) as usize];
                for _ in 0..k {
                    let t = self.rng.range(4 * 24, 12 * 24) as i64 * HOUR;
                    self.dir.alarms.push((t, s));
                }
            }
            self.dir.alarms.push((i64::MAX, 255));
        }
        if self.mode == Mode::Calm && self.warnings.is_empty() {
            if let Some(k) = self.dir.alarms.iter().position(|a| a.0 <= now) {
                let (_, s) = self.dir.alarms[k];
                if let Some(h) = self.humans().into_iter().find(|h| self.n(*h).human == Some(s) && !self.n(*h).exile) {
                    if let Some(x) = self.worst_enemy(h, true) {
                        self.dir.alarms.remove(k);
                        self.false_alarm(h, x);
                        return;
                    }
                }
                self.dir.alarms[k].0 = now + 4 * HOUR;
            }
        }
        if self.dir.pivots.first().map_or(false, |t| *t <= now) {
            self.dir.pivots.remove(0);
            self.stage_pivot(false);
        }
        // five quiet days and no friendship has turned: lean on whoever is least steady
        if !self.dir.nudged && now > 9 * DAY / 2 {
            self.dir.nudged = true;
            let n = self.major_flips();
            if n == 0 {
                self.stage_pivot(true);
            }
        }
        if self.dir.crises.first().map_or(false, |t| *t <= now) {
            let over = self.tension.round() as i32 - ideal(now);
            if self.dir.running.len() >= 3 || over > 34 {
                self.dir.crises[0] = now + 5 * HOUR;
                self.dir.crises.sort();
            } else {
                self.dir.crises.remove(0);
                self.stage_crisis();
            }
        } else if let Some(t) = self.dir.crises.first().copied() {
            // bring the next one forward when the world is too comfortable
            if self.tension.round() as i32 + 30 < ideal(now) && t - now > 6 * HOUR {
                self.dir.crises[0] = t - 20 * MIN;
            }
        }
    }
    /// friendships between leading powers that have become rivalries, or the reverse
    pub fn major_flips(&self) -> usize {
        let m = self.majors();
        let mut k = 0;
        for (i, a) in m.iter().enumerate() {
            for b in &m[i + 1..] {
                let p = self.rel.get(*a, *b);
                let old = Band::of(p.base.round());
                if (old >= Band::Friend && p.band <= Band::Rival) || (old <= Band::Rival && p.band >= Band::Friend) {
                    k += 1;
                }
            }
        }
        k
    }
    pub fn majors(&self) -> Vec<Nid> {
        (0..self.count()).filter(|i| self.tier(*i) <= 2).take(25).collect()
    }
    pub fn worst_enemy(&self, h: Nid, launcher: bool) -> Option<Nid> {
        (0..self.count())
            .filter(|o| {
                *o != h
                    && !self.n(*o).exile
                    && (!launcher || self.tier(*o) <= 2)
                    && self.rel.band(h, *o) <= Band::Neutral
            })
            .min_by_key(|o| (self.rel.s(h, *o) - if self.nuclear(*o) { 40 } else { 0 }, *o))
    }

    // ---------------------------------------------------------------- pivots
    fn stage_pivot(&mut self, major: bool) {
        let hs = self.humans();
        let near_player = !hs.is_empty() && self.rng.pct(45);
        let mut cand: Vec<Nid> = vec![];
        let mut ws: Vec<i64> = vec![];
        for i in 0..self.count() {
            let n = self.n(i);
            if n.human.is_some() || n.exile || n.pivot.is_some() || n.pivots > 0 || (major && self.tier(i) != 2) {
                continue;
            }
            let care = hs.iter().map(|h| self.cares(*h, i)).max().unwrap_or(0);
            if near_player && care < 38 {
                continue;
            }
            // superpowers do not change sides in an afternoon
            let w = [0, 26, 7, 3, 1][self.tier(i) as usize - 1] * (110 - n.stability) as i64;
            if w > 0 {
                cand.push(i);
                ws.push(w);
            }
        }
        let Some(k) = self.rng.weighted(&ws) else { return };
        let i = cand[k];
        if let Some(p) = self.pivot_partner(i) {
            self.start_pivot(i, p, None);
        }
    }
    pub fn pivot_partner(&mut self, i: Nid) -> Option<Nid> {
        let mut c = vec![];
        let mut ws = vec![];
        for p in 0..self.count() {
            if p == i || self.tier(p) > 2 || self.n(p).exile || self.rel.band(i, p) >= Band::Friend || self.feud(i, p) {
                continue;
            }
            // drama lives where the new friend is the old friends' enemy
            let clash: i64 = self
                .majors()
                .iter()
                .filter(|o| {
                    **o != p
                        && **o != i
                        && self.rel.band(i, **o) >= Band::Friend
                        && self.rel.band(p, **o) <= Band::Rival
                })
                .count() as i64;
            let near = if self.cont[p as usize] == self.cont[i as usize] { 3 } else { 1 };
            let w = (2 + clash * 3) * near * if self.tier(p) == 1 { 5 } else { 2 } * (110 + self.rel.s(i, p)).max(10);
            c.push(p);
            ws.push(w);
        }
        self.rng.weighted(&ws).map(|k| c[k])
    }
    pub fn start_pivot(&mut self, i: Nid, partner: Nid, why: Option<String>) {
        if self.n(i).human.is_some() || i == partner {
            return;
        }
        const WHY: [&str; 8] = [
            "A coalition partner has walked out",
            "An election nobody expected",
            "Bread has doubled in price",
            "The finance minister has resigned",
            "The army will not say whose orders it follows",
            "A leaked recording has the cabinet shouting",
            "Students have filled the main square",
            "Parliament is counting votes tonight",
        ];
        let why = why.unwrap_or_else(|| WHY[self.rng.below(8) as usize].to_string());
        let now = self.now;
        self.nm(i).pivot = Some(Pivot {
            t0: now,
            partner,
            stage: Stage::Rumour,
            saved: ZERO,
            why: why.clone(),
            start_goodwill: Default::default(),
            forced: false,
        });
        let a = self.the(i);
        let c = self.capital(i);
        let b = self.the(partner);
        self.log("rumour", format!("{a} begins to lean towards {b}"), Some(c), true, i, partner);
        for h in self.humans() {
            if self.cares(h, i) >= 26 {
                self.alert(h, "orange", "Rumour", format!("{} is wobbling. {why}", self.name(i)), Some(c), i, false);
            }
        }
    }
    fn pivots_step(&mut self) {
        let now = self.now;
        let (total, warn, save) = (
            self.cfg().pivot_h as i64 * HOUR,
            self.cfg().pivot_warning_h as i64 * HOUR,
            Fx::int(self.cfg().pivot_save_points as i64),
        );
        for i in 0..self.count() {
            let Some(p) = self.n(i).pivot.clone() else { continue };
            let c = self.capital(i);
            let a = self.the(i);
            if p.saved >= save && !p.forced {
                self.nm(i).pivot = None;
                self.nm(i).stability += 15;
                let hero = p.start_goodwill.iter().max_by_key(|x| (*x.1, *x.0)).map_or(NONE, |x| *x.0);
                let hn = self.the(hero);
                self.act(hero, i, EK::PivotSaved, NONE);
                self.log("saved", format!("{a} stays put. {hn} talked it round"), Some(c), true, hero, i);
                for h in self.humans() {
                    if self.cares(h, i) >= 26 {
                        self.alert(
                            h,
                            "blue",
                            self.name(i).to_string().as_str(),
                            "The government has steadied".into(),
                            Some(c),
                            i,
                            h == hero,
                        );
                    }
                }
                continue;
            }
            if p.stage == Stage::Rumour && now - p.t0 >= warn {
                self.nm(i).pivot.as_mut().unwrap().stage = Stage::Warning;
                self.nm(i).radar_to.clear();
                for h in self.humans() {
                    if self.cares(h, i) >= 26 {
                        let shared = self.rel.band(h, i) == Band::Ally;
                        self.alert(
                            h,
                            "orange",
                            "Warning",
                            format!(
                                "The {} embassy has stopped answering{}",
                                self.name(i),
                                if shared { ". Shared radar is off" } else { "" }
                            ),
                            Some(c),
                            i,
                            true,
                        );
                    }
                }
            }
            if now - p.t0 >= total {
                self.flip(i, p.partner);
            }
        }
    }
    /// The country moves as a whole: a new government inherits most of its new partner's friends and enemies.
    pub fn flip(&mut self, i: Nid, p: Nid) {
        let (pct, cap) =
            (Fx::ratio(self.cfg().pivot_inherit_pct as i64, 100), Fx::int(self.cfg().pivot_max_shift as i64));
        let now = self.now;
        let old: Vec<Fx> = (0..self.count()).map(|o| self.rel.score(i, o)).collect();
        for o in 0..self.count() {
            if o == i {
                continue;
            }
            let cur = old[o as usize];
            let want = if o == p {
                cur.max(Fx::int(58))
            } else {
                let t = self.rel.score(p, o);
                let k = if self.tier(o) <= 2 { ONE } else { Fx::ratio(3, 4) };
                cur + (t * pct - cur) * k
            };
            let d = (want - cur).clamp(-cap, cap);
            if d.abs() < Fx::int(4) {
                continue;
            }
            self.entry(i, o, EK::Pivot, i, p, d);
        }
        let l = new_leader(&mut self.rng, now);
        let nm = l.name.clone();
        {
            let n = self.nm(i);
            n.leader = l;
            n.pivot = None;
            n.pivots += 1;
            n.grudge.clear();
            n.stability = 60;
            n.step = n.step.min(1);
            n.target = NONE;
            n.blockading = NONE;
            n.goal = "Settle in with new friends".into();
        }
        self.tension_add(12);
        let (a, b, c) = (self.the(i), self.the(p), self.capital(i));
        self.log("pivot", format!("{a} changes sides. {nm} takes office, close to {b}"), Some(c), false, i, p);
        for h in self.humans() {
            if self.cares(h, i) >= 20 || self.cares(h, p) >= 60 {
                let lost = old[h as usize] >= Fx::int(25) && self.rel.score(h, i) < Fx::int(25);
                self.alert(
                    h,
                    if lost { "red" } else { "orange" },
                    self.name(i).to_string().as_str(),
                    if lost {
                        format!("{} is no longer your friend. A new government leans towards {b}", self.name(i))
                    } else {
                        format!("New government, close to {b}")
                    },
                    Some(c),
                    i,
                    true,
                );
                if lost {
                    self.hold_clock(Mode::Crisis, 16_000, NONE, "A friend has changed sides");
                }
            }
        }
    }

    // ---------------------------------------------------------------- evidence
    fn evidence_step(&mut self) {
        let now = self.now;
        let due: Vec<_> = self.dir.exposures.iter().filter(|x| x.0 <= now).copied().collect();
        self.dir.exposures.retain(|x| x.0 > now);
        for (_, i, v, blame) in due {
            self.caught(i, v, 12, "the cable was theirs");
            let g = Fx::int(-14);
            self.entry(i, blame, EK::Exposed, i, NONE, g);
            self.entry(blame, v, EK::Apology, v, NONE, Fx::int(10));
        }
        let due: Vec<_> = self.dir.inquiries.iter().filter(|x| x.0 <= now).copied().collect();
        self.dir.inquiries.retain(|x| x.0 > now);
        for (_, h, truth, said) in due {
            let c = self.capital(h);
            if truth == NONE {
                continue;
            }
            if truth == said {
                let n = self.the(truth);
                self.alert(
                    h,
                    "orange",
                    "Inquiry",
                    format!("The anchor marks match. It was {n}, as everyone said"),
                    Some(c),
                    truth,
                    true,
                );
                self.act(truth, h, EK::Cable, NONE);
            } else {
                let (n, s) = (self.the(truth), self.the(said));
                self.alert(
                    h,
                    "orange",
                    "Inquiry",
                    format!("It was never {s}. The ship was chartered from {n}"),
                    Some(c),
                    truth,
                    true,
                );
                self.caught(truth, h, 12, "the cable was theirs");
                self.entry(h, said, EK::Hush, h, NONE, Fx::int(6));
            }
        }
    }

    // ---------------------------------------------------------------- incidents
    fn stage_crisis(&mut self) {
        let hs = self.humans();
        let now = self.now;
        let v = if !hs.is_empty() && self.rng.pct(62) {
            let k = *self.rng.pick(&hs).unwrap();
            if self.n(k).exile {
                return;
            }
            k
        } else {
            let ws: Vec<i64> = (0..self.count())
                .map(|i| if self.n(i).exile || self.human(i) { 0 } else { [9, 7, 3, 1, 1][self.tier(i) as usize - 1] })
                .collect();
            match self.rng.weighted(&ws) {
                Some(k) => k as Nid,
                None => return,
            }
        };
        // somebody who is not a friend, and not already shooting
        let mut c = vec![];
        let mut ws = vec![];
        for o in 0..self.count() {
            if o == v || self.human(o) || self.n(o).exile || self.at_war(o, v) || self.tier(o) > 3 {
                continue;
            }
            let s = self.rel.s(o, v);
            if s > 34 {
                continue;
            }
            let near = if self.region[o as usize] == self.region[v as usize] {
                5
            } else if self.cont[o as usize] == self.cont[v as usize] || self.tier(o) == 1 {
                3
            } else {
                1
            };
            c.push(o);
            ws.push((44 - s) * near * [5, 3, 1][self.tier(o) as usize - 1]);
        }
        let Some(k) = self.rng.weighted(&ws) else { return };
        let o = c[k];
        self.dir.running.push(now + self.rng.range(14, 30) as i64 * HOUR);
        self.tension_add(9);
        let kind = *self
            .rng
            .pick(&[
                PK::Cable,
                PK::Cable,
                PK::Pilot,
                PK::Tanker,
                PK::Collision,
                PK::Crew,
                PK::Spy,
                PK::Ultimatum,
                PK::Bombers,
                PK::Bombers,
            ])
            .unwrap();
        self.incident(kind, o, v);
    }
    fn sea_off(&self, i: Nid) -> V3 {
        let c = self.port_of(i).map_or(self.capital(i), |b| self.bases[b as usize].pos);
        self.geo.sea_near(c.dest(Fx::int((i % 6) as i64), Fx::int(160))).unwrap_or(c)
    }
    /// `o` does something to `v`
    pub fn incident(&mut self, k: PK, o: Nid, v: Nid) {
        let sea = self.sea_off(v);
        let (a, b) = (self.the(o), self.the(v));
        let h = self.human(v);
        let day = self.cfg().budget_day[self.tier(v) as usize - 1];
        match k {
            PK::Cable => {
                // the obvious suspect is guilty about half the time
                let mut third: Vec<Nid> = (0..self.count())
                    .filter(|x| {
                        *x != o
                            && *x != v
                            && !self.human(*x)
                            && self.tier(*x) <= 3
                            && self.rel.s(*x, v) < 50
                            && self.rel.s(*x, o) < 20
                    })
                    .collect();
                if self.md(o).never_suspected > 0 {
                    third.clear();
                }
                let truth = if self.rng.pct(52) || third.is_empty() { o } else { *self.rng.pick(&third).unwrap() };
                let t = self.the(truth);
                self.log(
                    "cable",
                    format!(
                        "{t} cuts a cable off {b}{}",
                        if truth == o { String::new() } else { format!(" and lets {a} take the blame") }
                    ),
                    Some(sea),
                    true,
                    truth,
                    v,
                );
                self.news(
                    "orange",
                    "Cable cut",
                    format!("An undersea cable off {b} is cut. Everyone looks at {a}"),
                    Some(sea),
                    &[v, o],
                    15,
                );
                if h {
                    let n = self.place(sea);
                    self.alert(
                        v,
                        "orange",
                        "Cable cut",
                        format!("{n}. Three countries accuse each other"),
                        Some(sea),
                        o,
                        true,
                    );
                    self.ask(v, PK::Cable, o, o, 0, 18, Some(sea), truth);
                } else if self.rng.pct(70) {
                    self.act(o, v, EK::Cable, NONE);
                    if truth != o && self.rng.pct(30) {
                        let t = self.now + self.rng.range(20, 90) as i64 * HOUR;
                        self.dir.exposures.push((t, truth, v, o));
                    }
                }
            }
            PK::Pilot => {
                if h {
                    let amt = (day / 2).max(12);
                    self.ask(v, PK::Pilot, o, NONE, amt, 16, Some(self.capital(o)), NONE);
                } else {
                    let k = if self.rng.pct(50) { Fx::ratio(1, 2) } else { ONE };
                    self.act_x(o, v, EK::Pilot, NONE, k);
                }
                self.log("pilot", format!("{a} captures a pilot from {b}"), Some(self.capital(o)), false, o, v);
                self.news(
                    "orange",
                    "Pilot held",
                    format!("{a} is holding a pilot from {b}"),
                    Some(self.capital(o)),
                    &[o, v],
                    0,
                );
            }
            PK::Tanker => {
                if h {
                    self.ask(v, PK::Tanker, o, NONE, (day / 2).max(10), 14, Some(sea), NONE);
                } else {
                    self.act(o, v, EK::Tanker, NONE);
                    if self.rng.pct(60) {
                        self.sanction(v, o);
                    }
                }
                self.log("tanker", format!("{a} seizes a tanker bound for {b}"), Some(sea), false, o, v);
                self.news(
                    "orange",
                    "Tanker seized",
                    format!("{a} seizes a tanker bound for {b}"),
                    Some(sea),
                    &[o, v],
                    0,
                );
            }
            PK::Collision => {
                if h {
                    self.ask(v, PK::Collision, o, NONE, 0, 12, Some(sea), NONE);
                } else {
                    self.act(o, v, EK::Collision, NONE);
                }
                self.log(
                    "collision",
                    format!("A warship of {a} and a patrol boat of {b} collide"),
                    Some(sea),
                    false,
                    o,
                    v,
                );
                self.news("orange", "Collision", format!("Ships of {a} and {b} collide"), Some(sea), &[o, v], 0);
            }
            PK::Crew => {
                let s = self.sea_off(o);
                if h {
                    self.ask(v, PK::Crew, o, NONE, 0, 10, Some(s), NONE);
                } else if self.rng.pct(self.n(v).leader.caution * 5 + 20) {
                    self.act(v, o, EK::Rescue, NONE);
                }
                self.log(
                    "rescue",
                    format!("A submarine of {a} lies on the seabed, its crew alive"),
                    Some(s),
                    false,
                    o,
                    v,
                );
            }
            PK::Spy => {
                if h {
                    self.ask(v, PK::Spy, o, NONE, 0, 14, Some(self.capital(v)), NONE);
                } else {
                    self.act(o, v, EK::Spy, NONE);
                }
                self.log("spy", format!("{b} arrests a spy from {a}"), Some(self.capital(v)), false, o, v);
            }
            PK::Fishing => {
                if h {
                    self.ask(v, PK::Fishing, o, NONE, 0, 14, Some(sea), NONE);
                } else {
                    self.act(o, v, EK::Fishing, NONE);
                }
            }
            PK::Ultimatum => {
                let fr: Vec<Nid> = (0..self.count())
                    .filter(|x| *x != v && self.n(v).radar_to.contains(x) && self.rel.band(o, *x) <= Band::Rival)
                    .collect();
                let (amt, x) = if let Some(x) = fr.first() {
                    (2, *x)
                } else if self.rng.pct(50) {
                    (1, NONE)
                } else {
                    (0, NONE)
                };
                if h {
                    self.alert(
                        v,
                        "red",
                        "Ultimatum",
                        format!("{a} gives you a day to comply"),
                        Some(self.capital(o)),
                        o,
                        true,
                    );
                    self.ask(v, PK::Ultimatum, o, x, amt, 24, Some(self.capital(o)), NONE);
                } else {
                    let _ = self.threaten(o, v);
                }
                self.log("threat", format!("{a} sends {b} an ultimatum"), Some(self.capital(o)), false, o, v);
            }
            PK::Bombers => {
                let us: Vec<Uid> = self
                    .units_of(o)
                    .filter(|(_, u)| u.class == Class::Bomber && u.usable() && u.at.is_some())
                    .map(|x| x.0)
                    .collect();
                let c = self.capital(v);
                let mut sent = false;
                for u in us {
                    let from = self.units[u as usize].pos;
                    let d = from.km(c);
                    if d < Fx::int(700) || d > Fx::int(7000) {
                        continue;
                    }
                    let at = c.slerp(from, Fx::int(420) / d);
                    if self.send(u, at, Task::Exercise { at, near: v }).is_ok() {
                        sent = true;
                        break;
                    }
                }
                if !sent {
                    self.incident(PK::Collision, o, v);
                }
            }
            _ => {}
        }
        if h {
            self.hold_clock(Mode::Crisis, 22_000, NONE, "Incident");
        }
    }
}
