//! One tick of the world: the clock, movement, money, and the slow work done every game minute or hour.
use crate::fx::*;
use crate::geo::*;
use crate::pack::*;
use crate::relations::*;
use crate::world::*;

fn rank(m: Mode) -> u8 {
    m as u8
}

impl World {
    /// Ask for a slower clock for some real time. Crisis minutes come out of whoever caused them; a launch is never rationed.
    pub fn hold_clock(&mut self, m: Mode, real_ms: i64, by: Nid, why: &str) {
        if m == Mode::Calm || self.over || self.setup.players.is_empty() {
            return;
        }
        let mut real_ms = real_ms;
        if m == Mode::Crisis {
            if self.real < self.calm_until {
                return;
            }
            let (used, cap) = if by != NONE && self.human(by) {
                (self.n(by).crisis_ms, self.cfg().crisis_s_per_player)
            } else {
                (self.crisis_world_ms, self.cfg().crisis_s_world)
            };
            let left = cap as i64 * 1000 - used;
            if left <= 0 {
                return;
            }
            real_ms = real_ms.min(left);
        }
        let live = self.real < self.hold_until;
        if live && rank(self.mode) > rank(m) {
            self.after_launch = self.after_launch.max(self.real + real_ms);
            return;
        }
        if live && self.mode == m {
            self.hold_until = self.hold_until.max(self.real + real_ms);
            return;
        }
        if self.mode != m {
            self.mode_t = self.now;
        }
        self.mode = m;
        self.hold_until = self.real + real_ms;
        self.crisis_by = by;
        self.why_clock = why.into();
    }
    fn clock(&mut self) {
        if self.mode != Mode::Calm && self.real >= self.hold_until {
            // coming down from a launch passes through crisis speed for a moment
            if self.mode == Mode::Launch && self.crisis_world_ms < self.cfg().crisis_s_world as i64 * 1000 {
                self.mode = Mode::Crisis;
                self.crisis_by = NONE;
                self.hold_until = self.after_launch.max(self.real + 4_000);
                self.why_clock = "Taking stock".into();
            } else {
                self.mode = Mode::Calm;
                self.why_clock.clear();
            }
            self.mode_t = self.now;
        }
        if self.mode == Mode::Crisis {
            let by = self.crisis_by;
            if by != NONE && self.human(by) {
                self.nm(by).crisis_ms += TICK_MS;
            } else {
                self.crisis_world_ms += TICK_MS;
            }
        }
    }
    /// 100 real milliseconds
    pub fn tick(&mut self) {
        if self.over {
            return;
        }
        self.clock();
        let dt = TICK_MS * self.mode.x();
        let m0 = self.now / MIN;
        self.now += dt;
        self.real += TICK_MS;
        self.tick_no += 1;
        self.move_units(dt);
        self.run_plans();
        self.salvos_step();
        self.rounds(dt);
        self.warnings_step(dt);
        self.sweep_ms += dt;
        if self.sweep_ms
            >= match self.mode {
                Mode::Calm => 10 * MIN,
                Mode::Crisis => MIN,
                Mode::Launch => 15_000,
            }
        {
            let d = self.sweep_ms;
            self.sweep_ms = 0;
            self.sweep(d);
            self.watch();
        }
        for m in m0 + 1..=self.now / MIN {
            self.minute(m);
        }
        self.flush_bands();
        if self.script.is_some() {
            crate::scenario::step(self);
        }
        if self.now >= self.end {
            self.finish();
        }
    }

    /// Slow work is spread over the minutes of each hour.
    fn minute(&mut self, m: i64) {
        const STRIDE: i64 = 120;
        let cfg = self.pack.config.clone();
        let now = self.now;
        let mut i = (m % STRIDE) as usize;
        while i < self.rel.p.len() {
            if !self.rel.p[i].entries.is_empty() {
                self.rel.refresh(i, now, &cfg);
            }
            i += STRIDE as usize;
        }
        let n = self.count() as i64;
        let mut k = m % 60;
        while k < n {
            self.economy(k as Nid);
            k += 60;
        }
        if m % 10 == 0 {
            self.director_step();
            self.motions_step();
            self.plumes_step(10 * MIN);
            self.expire();
            self.leases_step();
        }
        for i in 0..self.count() {
            if self.n(i).next_think <= now {
                if self.human(i) || self.n(i).exile || self.no_ai {
                    self.nm(i).next_think = now + DAY;
                    continue;
                }
                self.think(i);
            }
        }
        if m % 60 == 0 {
            self.hourly(m / 60);
        }
    }
    fn hourly(&mut self, h: i64) {
        // a ceasefire that runs out either becomes a habit or falls apart
        for k in 0..self.rel.p.len() {
            let (hot, t) = {
                let p = &self.rel.p[k];
                (p.hostile > 0, p.truce_until)
            };
            if !hot || t == 0 || t > self.now {
                continue;
            }
            let (a, b) = self.rel.unix(k);
            let hold = 42 + (self.n(a).leader.caution + self.n(b).leader.caution - self.n(a).leader.pride) * 2;
            let (x, y, c) = (self.the(a), self.the(b), self.capital(b));
            self.rel.p[k].truce_until = 0;
            if self.human(a) || self.human(b) || self.rng.pct(hold) {
                self.rel.p[k].hostile = 0;
                self.log("truce", format!("The ceasefire between {x} and {y} holds"), Some(c), false, a, b);
            } else {
                self.tension_add(6);
                self.log("war", format!("The ceasefire between {x} and {y} collapses"), Some(c), false, a, b);
                self.news("orange", "Ceasefire over", format!("{x} and {y} are fighting again"), Some(c), &[a, b], 5);
                for (i, o) in [(a, b), (b, a)] {
                    let now = self.now;
                    let n = self.nm(i);
                    n.last_strike = now - 10 * HOUR;
                    if n.step < 4 {
                        n.step = 4;
                        n.step_t = now;
                        n.target = o;
                    }
                }
            }
        }
        // tension settles towards what the fighting justifies
        let wars = self.rel.p.iter().filter(|p| p.hostile >= 2 && self.now >= p.truce_until).count() as i64;
        let alerts = self.nations.iter().filter(|n| n.step >= 5).count() as i64;
        let floor = Fx::int((6 + wars * 3 + alerts * 9 + self.detonations as i64 * 6).min(80));
        if self.tension > floor {
            self.tension -= (self.tension - floor) * Fx::ratio(5, 100);
        } else {
            self.tension += (floor - self.tension) * Fx::ratio(1, 4);
        }
        self.tension_log.push((self.now, self.tension.round() as i32));
        // storms: a handful at a time, drifting east
        if self.now >= self.next_storm && self.storms.len() < 7 {
            let lat = Fx::from_f64(0.5) + self.rng.unit() * Fx::ratio(1, 2);
            let lat = if self.rng.pct(50) { lat } else { -lat };
            let lon = self.rng.unit() * TAU;
            let p = V3::rad(lat, lon);
            let km = Fx::int(self.rng.range(280, 620) as i64);
            let life = self.rng.range(20, 60) as i64 * HOUR;
            self.storms.push(Storm {
                pos: p,
                km,
                t0: self.now,
                t1: self.now + life,
                drift: Fx::int(self.rng.range(18, 42) as i64),
            });
            self.next_storm = self.now + self.rng.range(4, 14) as i64 * HOUR;
        }
        let now = self.now;
        self.storms.retain(|s| s.t1 > now);
        for s in self.storms.iter_mut() {
            s.pos = s.pos.dest(PI * Fx::ratio(45, 100), s.drift);
        }
        self.brinks();
        // a doctored picture is looked at again every day
        if h % 24 == 12 {
            for i in 0..self.count() {
                for o in self.n(i).doctored.clone() {
                    let r = self.lie_risk(i, "doctor") / 3;
                    if self.rng.pct(r) {
                        self.nm(i).doctored.retain(|x| *x != o);
                        self.caught(i, o, 8, "the radar picture you sent had been doctored");
                    }
                }
            }
        }
        // the losing side of a nuclear war of nerves
        if !self.no_ai {
            for i in 0..self.count() {
                if self.n(i).brink == 0
                    && !self.human(i)
                    && self.damage(i) >= 40
                    && self.packages(i) > 0
                    && self.n(i).leader.pride >= 5
                    && self.rng.pct(8)
                {
                    let _ = self.brink(i);
                }
            }
        }
        // leaders fear a runaway winner
        if h % 12 == 0 && self.now > 3 * DAY {
            self.coalition();
        }
        if h % 6 == 0 {
            for i in 0..self.count() {
                let g = &mut self.nations[i as usize].grudge;
                g.retain(|_, v| {
                    *v = *v * 9 / 10;
                    *v > 2
                });
            }
        }
        // a long quiet blockade still hurts
        let bl: Vec<(Nid, Nid)> =
            (0..self.count()).filter(|i| self.n(*i).blockading != NONE).map(|i| (i, self.n(i).blockading)).collect();
        if h % 24 == 0 {
            for (i, t) in bl {
                self.act_x(i, t, EK::Blockade, NONE, Fx::ratio(1, 4));
            }
        }
    }
    pub fn income(&self, i: Nid) -> Fx {
        let n = self.n(i);
        let base = Fx::int(self.cfg().budget_day[self.tier(i) as usize - 1] as i64);
        if n.exile {
            return base / Fx::int(10);
        }
        let mut pc = 100i64;
        if self.midnight >= Fx::int(25) {
            pc -= 20;
        }
        let mut cut = 0i64;
        let mut trade = 0i64;
        for o in 0..self.count() {
            if o == i {
                continue;
            }
            let p = self.rel.get(i, o);
            if p.sanctions {
                cut += [6, 3, 1, 0, 0][self.tier(o) as usize - 1];
            } else if p.band >= Band::Friend {
                trade += [4, 1, 0, 0, 0][self.tier(o) as usize - 1];
            }
            if self.n(o).blockading == i {
                cut += 30;
            }
        }
        pc += trade.min(16) - cut.min(55) - self.damage(i) as i64 / 2;
        let mut x = base * Fx::ratio(pc.max(10), 100) + Fx::int(self.md(i).extra_income as i64);
        for l in &self.leases {
            if !l.on {
                continue;
            }
            if l.host == i {
                x += Fx::int(l.fee as i64);
            }
            if l.tenant == i {
                x -= Fx::int(l.fee as i64) * mx(self.md(i).lease_cost_x);
            }
        }
        x
    }
    fn economy(&mut self, i: Nid) {
        let d = self.income(i) / Fx::int(24);
        let w = Fx::ratio(self.cfg().will_day_x10 as i64, 240);
        let pressed = self.now - self.n(i).under_attack_t < DAY;
        let n = self.nm(i);
        n.budget = (n.budget + d).max(Fx::int(-60));
        n.will = (n.will + if pressed { w * Fx::ratio(3, 2) } else { w }).min(Fx::int(100));
        // bases mend slowly by themselves; interceptors are remade
        if (self.now / HOUR + i as i64) % 8 == 0 {
            let rx = mx(self.md(i).repair_speed_x);
            let add = rx.round().max(1) as i32;
            for b in self.bases.iter_mut() {
                if b.nation == i && !b.gone && b.hp < 100 {
                    b.hp = (b.hp + add).min(100);
                }
            }
        }
        if (self.now / HOUR + i as i64) % 24 == 0 {
            let cap = (Fx::int(self.cfg().interceptors[self.tier(i) as usize - 1] as i64)
                * mx(self.md(i).interceptors_x))
            .round() as i32;
            let n = self.nm(i);
            if n.aa < cap {
                n.aa += 1 + cap / 12;
            }
        }
        // America's trait: bases cost Will to keep once the host cools
        if self.md(i).basing_will > 0 && self.now / HOUR % 24 == 6 {
            let cold =
                self.leases.iter().filter(|l| l.on && l.tenant == i && self.rel.s(i, l.host) < 45).count() as i64;
            let n = self.nm(i);
            n.will = (n.will - Fx::int(cold * 2)).max(ZERO);
        }
        // both alliances keep a bid on the table
        if self.md(i).loyalty_bids > 0 && self.human(i) && self.now / HOUR % 60 == 30 {
            let bids: Vec<Nid> = (0..self.count())
                .filter(|o| *o != i && self.tier(*o) == 1 && !self.n(*o).exile && !self.at_war(i, *o))
                .collect();
            if bids.len() >= 2 {
                let k = self.rng.below(bids.len() as u32) as usize;
                let (a, b) = (bids[k], bids[(k + 1) % bids.len()]);
                let amt = self.rng.range(40, 80);
                self.ask(i, PK::Loyalty, a, b, amt, 20, Some(self.capital(a)), NONE);
            }
        }
    }
    fn coalition(&mut self) {
        let mut v: Vec<(Fx, Nid)> = (0..self.count())
            .filter(|i| self.tier(*i) <= 3)
            .map(|i| (self.friend_sum(i) - self.n(i).start_sum + Fx::int(self.n(i).peak as i64 * 12), i))
            .collect();
        v.sort();
        v.reverse();
        let (top, i) = v[0];
        if top < Fx::int(420) {
            return;
        }
        for o in 0..self.count() {
            if o != i && self.rel.band(i, o) < Band::Ally && self.tier(o) <= 3 {
                self.entry(i, o, EK::Runaway, i, NONE, Fx::int(EK::Runaway.points() as i64));
            }
        }
        let a = self.the(i);
        self.alert(
            i,
            "orange",
            "Coalition",
            "Too many friends too fast. Others are closing ranks".into(),
            None,
            NONE,
            false,
        );
        self.log("coalition", format!("Others close ranks against {a}"), Some(self.capital(i)), false, i, NONE);
    }
    fn leases_step(&mut self) {
        let now = self.now;
        for k in 0..self.leases.len() {
            let (on, tenant, until) = {
                let l = &self.leases[k];
                (l.on, l.tenant, l.until)
            };
            if !on {
                continue;
            }
            if until <= now {
                self.end_lease(k, false);
                continue;
            }
            if until == i64::MAX {
                continue;
            }
            // a tenant that cannot pay is asked to leave
            if self.n(tenant).budget < Fx::int(-40) {
                self.end_lease(k, false);
            }
        }
    }

    /// Friendships that crossed a line since the last tick, and what follows from each.
    fn flush_bands(&mut self) {
        if self.rel.pending.is_empty() {
            return;
        }
        let list = std::mem::take(&mut self.rel.pending);
        for (a, b, old, new) in list {
            let now_band = self.rel.band(a, b);
            if now_band != new && now_band == old {
                continue;
            }
            let major = self.tier(a) <= 2 && self.tier(b) <= 2;
            if major || self.human(a) || self.human(b) {
                self.flips.push((self.now, a, b, old, new));
            }
            if old >= Band::Friend && new < Band::Friend {
                if self.rel.treaty(a, b) {
                    self.rel.get_mut(a, b).treaty = 0;
                    self.treaty_breaks += 1;
                    let (x, y) = (self.the(a), self.the(b));
                    self.log(
                        "treaty",
                        format!("The treaty between {x} and {y} lapses"),
                        Some(self.capital(a)),
                        false,
                        a,
                        b,
                    );
                    self.news(
                        "orange",
                        "Treaty",
                        format!("{x} and {y} are no longer treaty partners"),
                        Some(self.capital(a)),
                        &[a, b],
                        0,
                    );
                }
                for k in 0..self.leases.len() {
                    let l = &self.leases[k];
                    if l.on && ((l.host == a && l.tenant == b) || (l.host == b && l.tenant == a)) {
                        self.end_lease(k, true);
                    }
                }
                self.nm(a).radar_to.retain(|x| *x != b);
                self.nm(b).radar_to.retain(|x| *x != a);
                for k in 0..self.vaults.len() {
                    let (h, o, n, locked) = {
                        let v = &self.vaults[k];
                        (v.host, v.owner, v.n, v.locked)
                    };
                    if !locked && ((h == a && o == b) || (h == b && o == a)) {
                        self.vaults[k].locked = true;
                        let hn = self.the(h);
                        self.act(h, o, EK::Vault, NONE);
                        self.alert(
                            o,
                            "red",
                            "Vault",
                            format!("{n} of your packages are behind a locked door in {hn}"),
                            Some(self.capital(h)),
                            h,
                            true,
                        );
                        let on = self.the(o);
                        self.log(
                            "vault",
                            format!("{hn} locks {n} packages of {on} in their vault"),
                            Some(self.capital(h)),
                            false,
                            h,
                            o,
                        );
                    }
                }
            }
            if new >= Band::Friend && old < Band::Friend {
                for v in self.vaults.iter_mut() {
                    if (v.host == a && v.owner == b) || (v.host == b && v.owner == a) {
                        v.locked = false;
                    }
                }
            }
            for (h, o) in [(a, b), (b, a)] {
                if !self.human(h) {
                    continue;
                }
                let up = new > old;
                const WORDS: [&str; 5] = ["an enemy", "a rival", "neutral", "a friend", "an ally"];
                let word = WORDS[new as usize];
                let c = self.capital(o);
                let nm = self.name(o).to_string();
                if self.tier(o) <= 3 || self.cares(h, o) >= 40 {
                    self.alert(
                        h,
                        if up {
                            "blue"
                        } else if new <= Band::Rival {
                            "red"
                        } else {
                            "orange"
                        },
                        &nm,
                        format!(
                            "{} {word}",
                            if up { "Now".to_string() } else { format!("Was {}, now", WORDS[old as usize]) }
                        ),
                        Some(c),
                        o,
                        !up && old >= Band::Friend,
                    );
                }
            }
        }
    }

    /// Things a watch officer would call out: bombers inbound, and forces inside each other's range.
    fn watch(&mut self) {
        for h in self.humans() {
            let c = self.capital(h);
            let lab = self.label(h);
            let mut near: Vec<(Uid, Nid, V3)> = vec![];
            for (k, u) in self.units.iter().enumerate() {
                if u.class != Class::Bomber || !u.out() || u.owner == h {
                    continue;
                }
                let me = match &u.task {
                    Task::Exercise { near, .. } => *near == h,
                    Task::Bomb { target, .. } => self.target_nation(*target) == h,
                    _ => false,
                };
                if !me {
                    continue;
                }
                if (u.pos.within(c, Fx::int(1900)) || u.pos.within(lab, Fx::int(1900)))
                    && !self.prompts.iter().any(|p| p.units.contains(&(k as Uid)))
                    && !self.bombers_told.contains(&(k as Uid, u.launched))
                {
                    near.push((k as Uid, u.owner, u.pos));
                }
            }
            if let Some((_, o, p)) = near.first().copied() {
                let us: Vec<Uid> = near.iter().filter(|x| x.1 == o).map(|x| x.0).collect();
                for (k, _, _) in &near {
                    let l = self.units[*k as usize].launched;
                    self.bombers_told.push((*k, l));
                }
                let id = self.ask(h, PK::Bombers, o, NONE, 0, 2, Some(p), NONE);
                let n = us.len() as i32 * 4;
                if let Some(q) = self.prompts.iter_mut().find(|q| q.id == id) {
                    q.units = us;
                    q.amt = n;
                }
                let pl = self.place(p);
                self.alert(
                    h,
                    "red",
                    "Air defence",
                    format!("{n} bombers heading your way, near {pl}"),
                    Some(p),
                    o,
                    true,
                );
                self.act_x(o, h, EK::Buzzed, NONE, Fx::ratio(1, 2));
                self.hold_clock(Mode::Crisis, 30_000, NONE, "Bombers inbound");
            }
            // weapon range of somebody you are at war with
            let ws = self.wars(h);
            if ws.is_empty() {
                continue;
            }
            let close = self.units_of(h).filter(|(_, u)| u.out()).any(|(_, u)| {
                self.units.iter().any(|e| e.out() && ws.contains(&e.owner) && e.pos.within(u.pos, Fx::int(120)))
            });
            if close {
                self.hold_clock(Mode::Crisis, 1_500, h, "Forces in contact");
            }
        }
        if self.bombers_told.len() > 200 {
            self.bombers_told.drain(..100);
        }
    }

    /// Where everything starts: patrols out, one boat always hidden, bases warm.
    pub fn opening(&mut self) {
        self.next_storm = 0;
        for _ in 0..4 {
            let lat = Fx::from_f64(0.55) + self.rng.unit() * Fx::ratio(1, 2);
            let lat = if self.rng.pct(60) { lat } else { -lat };
            let lon = self.rng.unit() * TAU;
            let km = Fx::int(self.rng.range(280, 620) as i64);
            let life = self.rng.range(20, 70) as i64 * HOUR;
            self.storms.push(Storm { pos: V3::rad(lat, lon), km, t0: 0, t1: life, drift: Fx::int(30) });
        }
        for u in 0..self.units.len() as Uid {
            let (o, c, no, st) = {
                let x = &self.units[u as usize];
                (x.owner, x.class, x.no, x.stealth)
            };
            let t = self.tier(o);
            if !c.sea() {
                continue;
            }
            let go = match c {
                Class::Sub => {
                    st || (!self.human(o)
                        && match t {
                            1 => no % 3 != 0,
                            2 => no % 3 == 1,
                            _ => false,
                        })
                }
                _ => {
                    !self.human(o)
                        && match t {
                            1 => no % 4 == 0,
                            2 => no % 4 == 1,
                            3 => no == 1 && u % 2 == 0,
                            _ => false,
                        }
                }
            };
            if go {
                self.patrol_out(u);
            }
        }
    }
    /// put a ship or submarine on station somewhere that makes sense
    fn patrol_out(&mut self, u: Uid) {
        let (o, c, pos, stealth) = {
            let x = &self.units[u as usize];
            (x.owner, x.class, x.pos, x.stealth)
        };
        let t = self.tier(o);
        let mut spot = None;
        for _ in 0..8 {
            let p = if c == Class::Sub && t <= 2 {
                // big navies listen off other people's coasts
                let ws: Vec<i64> = (0..self.count())
                    .map(|x| {
                        if x != o && self.tier(x) <= 3 && self.rel.band(x, o) <= Band::Rival {
                            60 - self.rel.s(x, o)
                        } else {
                            0
                        }
                    })
                    .collect();
                if self.rng.pct(if t == 1 { 45 } else { 22 }) && !stealth {
                    match self.rng.weighted(&ws) {
                        Some(k) => {
                            let q =
                                self.port_of(k as Nid).map_or(self.capital(k as Nid), |b| self.bases[b as usize].pos);
                            let d = self.rng.range(250, 600);
                            let b = self.rng.unit() * TAU;
                            q.dest(b, Fx::int(d as i64))
                        }
                        None => pos,
                    }
                } else {
                    let d = self.rng.range(500, if t == 1 { 3200 } else { 1500 });
                    let b = self.rng.unit() * TAU;
                    pos.dest(b, Fx::int(d as i64))
                }
            } else {
                let d = self.rng.range(120, if t == 1 { 1800 } else { 500 });
                let b = self.rng.unit() * TAU;
                pos.dest(b, Fx::int(d as i64))
            };
            if !self.geo.is_sea(p) || self.geo.ice(p) || (c == Class::Sub && self.geo.depth(p) < 2) {
                continue;
            }
            let (geo, sub) = (&self.geo, c == Class::Sub);
            if geo.sea_path(pos, p, sub).map_or(false, |q| q.len() < 14) {
                spot = Some(p);
                break;
            }
        }
        let Some(p) = spot else { return };
        let x = &mut self.units[u as usize];
        x.at = None;
        x.pos = p;
        x.task = Task::Patrol(p);
        x.path = None;
        x.deep = true;
        x.knots = 5;
        x.launched = 0;
        // a patrol that has already been out a while
        x.path = Some(Path::new(vec![p, p.dest(ZERO, Fx::ratio(1, 2))]));
    }
}
