//! Weapons in flight, interception, ten-second combat rounds and damage. Hit chances are game values.
use crate::ballistic::Arc;
use crate::fx::*;
use crate::geo::*;
use crate::pack::*;
use crate::relations::*;
use crate::units::*;
use crate::world::*;

impl World {
    pub fn fire(&mut self, owner: Nid, kind: SK, n: u8, from: V3, t: Target, by_unit: Uid, blame: Nid) {
        let to = self.target_pos(t);
        let victim = self.target_nation(t);
        let d = from.km(to);
        let id = self.fresh();
        let dur = if kind == SK::Cruise { ms_for(d, CRUISE_KMH) } else { (Arc::new(d).secs * Fx::int(1000)).round() }
            .max(20_000);
        self.salvos.push(Salvo {
            id,
            owner,
            kind,
            n,
            from,
            to,
            target: t,
            victim,
            t0: self.now,
            t1: self.now + dur,
            real: true,
            blame: if blame == NONE { owner } else { blame },
            seen: vec![],
            shot: false,
            by_unit,
        });
        self.shots += n as u32;
        self.tension_add(if kind == SK::Nuke { 45 } else { 7 });
        if victim != NONE {
            let t = self.now;
            let p = self.rel.get_mut(owner, victim);
            p.last_shot = t;
            self.nm(owner).last_strike = t;
        }
        let (o, v, tn) = (self.the(owner), self.the(victim), self.target_name(t));
        self.log(
            if kind == SK::Nuke { "nuke" } else { "strike" },
            format!(
                "{o} fires {} at {tn}, {v}",
                match kind {
                    SK::Nuke => "a nuclear package".into(),
                    SK::Ballistic => format!("{n} ballistic missiles"),
                    SK::Cruise => format!("{n} cruise missiles"),
                }
            ),
            Some(from),
            blame != NONE,
            owner,
            victim,
        );
        if kind != SK::Cruise {
            self.launch_seen(id);
        }
    }
    pub fn salvos_step(&mut self) {
        let due: Vec<Salvo> = self.salvos.iter().filter(|s| self.now >= s.t1).cloned().collect();
        self.salvos.retain(|s| self.now < s.t1);
        for s in due {
            if s.real {
                self.impact(&s);
            }
            self.warning_done(&s);
        }
        // a player gets to watch their own missiles arrive
        let mine = self
            .salvos
            .iter()
            .filter(|s| s.kind == SK::Cruise && self.human(s.owner) && s.t1 - self.now < 14 * MIN)
            .map(|s| s.owner)
            .next();
        if let Some(h) = mine {
            self.hold_clock(Mode::Crisis, 700, h, "Missiles in the air");
        }
        // cruise missiles that somebody friendly can see are worth an alert
        for k in 0..self.salvos.len() {
            let s = &self.salvos[k];
            if s.kind != SK::Cruise || !self.human(s.victim) || s.seen.contains(&s.victim) {
                continue;
            }
            let (v, id) = (s.victim, s.id);
            let f = Fx::ratio(self.now - s.t0, s.t1 - s.t0);
            let p = s.from.slerp(s.to, f);
            let near = {
                let mut v2 = vec![];
                self.sensors_of(v, &mut v2);
                v2.iter().any(|x| {
                    x.kind == crate::sensors::RADAR
                        && x.pos.within(p, crate::ballistic::horizon_km(Fx::int(x.m), Fx::int(100)))
                })
            } || f > Fx::ratio(17, 20);
            if near {
                let tn = self.target_name(self.salvos[k].target);
                let n = self.salvos[k].n;
                self.salvos[k].seen.push(v);
                let _ = id;
                self.alert(v, "red", "Air defence", format!("{n} cruise missiles inbound, {tn}"), Some(p), NONE, true);
                self.hold_clock(Mode::Crisis, 12_000, NONE, "Missiles inbound");
            }
        }
    }
    /// how many of n missiles get through, spending interceptors
    pub fn intercept(&mut self, v: Nid, by: Nid, n: u8, at: V3, kind: SK, allowed: bool) -> u8 {
        if v == NONE {
            return n;
        }
        let p = {
            let m = self.md(v).intercept_p;
            if m > 0.0 {
                mx(m)
            } else {
                Fx::ratio(self.cfg().intercept_pct as i64, 100)
            }
        };
        // ships shield what is near them, fighters chase cruise missiles
        let mut extra = 0;
        for u in &self.units {
            if u.out() && u.owner != by && (u.owner == v || self.at_war(u.owner, by)) && u.pos.within(at, Fx::int(300))
            {
                if u.class == Class::Ship {
                    extra += 2;
                } else if u.class == Class::Fighter && kind == SK::Cruise {
                    extra += 2;
                }
            }
        }
        let mut through = 0;
        for _ in 0..n {
            let mut shots = 0;
            if allowed {
                let k = self.cfg().shots_per_missile.min(self.n(v).aa);
                self.nm(v).aa -= k;
                shots += k;
            }
            if extra > 0 {
                shots += 1;
                extra -= 1;
            }
            let mut hit = false;
            for _ in 0..shots {
                if self.rng.chance(p) {
                    hit = true;
                }
            }
            if !hit {
                through += 1;
            }
        }
        through
    }
    fn impact(&mut self, s: &Salvo) {
        // a warned human decides whether to spend interceptors on a ballistic launch
        let allowed = if s.kind == SK::Cruise || !self.human(s.victim) {
            true
        } else {
            self.warnings.iter().find(|w| w.salvo == s.id && w.to == s.victim).map_or(true, |w| w.intercept)
        };
        let through = self.intercept(s.victim, s.owner, s.n, s.to, s.kind, allowed);
        let tn = self.target_name(s.target);
        let vn = self.the(s.victim);
        if s.kind == SK::Nuke {
            if through > 0 {
                self.detonate(s);
            } else {
                self.log(
                    "intercept",
                    format!("{vn} shoots down a warhead over {tn}"),
                    Some(s.to),
                    false,
                    s.victim,
                    s.owner,
                );
                self.alert(
                    s.victim,
                    "blue",
                    "Intercepted",
                    format!("The warhead meant for {tn} is down"),
                    Some(s.to),
                    NONE,
                    true,
                );
                self.first_use(s.owner, s.victim);
            }
            return;
        }
        self.struck(s.blame, s.victim, 2);
        self.log("impact", format!("{through} of {} missiles hit {tn}", s.n), Some(s.to), false, s.owner, s.victim);
        self.alert(
            s.victim,
            "red",
            "Impact",
            if through == 0 {
                format!("All {} missiles stopped short of {tn}", s.n)
            } else {
                format!("{through} of {} missiles hit {tn}", s.n)
            },
            Some(s.to),
            s.blame,
            true,
        );
        self.alert(
            s.owner,
            "blue",
            "Strike",
            if through == 0 {
                format!("{vn} stopped all {} missiles at {tn}", s.n)
            } else {
                format!("{through} of {} missiles hit {tn}", s.n)
            },
            Some(s.to),
            s.victim,
            false,
        );
        let (o, b) = (self.the(s.blame), tn.clone());
        let key = (s.blame, s.victim);
        if self.headlines.get(&key).map_or(true, |t| self.now - t > 18 * HOUR) {
            self.headlines.insert(key, self.now);
            self.news("orange", "Strike", format!("{o} hits {b}, {vn}"), Some(s.to), &[s.victim, s.blame], 0);
        }
        if through == 0 {
            return;
        }
        match s.target {
            Target::Base(b) => {
                let x = &mut self.bases[b as usize];
                x.hp = (x.hp - 17 * through as i32).max(0);
                let here: Vec<Uid> = (0..self.units.len() as Uid)
                    .filter(|u| self.units[*u as usize].at == Some(b) && self.units[*u as usize].alive())
                    .collect();
                let scattered = |w: &World, u: Uid| {
                    let o = w.units[u as usize].owner;
                    w.n(o).scatter_until > w.now && (w.md(o).scatter_full > 0 || u % 3 != 0)
                };
                for _ in 0..through {
                    if here.is_empty() {
                        break;
                    }
                    if self.rng.pct(38) {
                        let u = *self.rng.pick(&here).unwrap();
                        if scattered(self, u) {
                            continue;
                        }
                        let dmg = if self.units[u as usize].class == Class::Sub { 100 } else { 55 };
                        self.hurt(u, dmg, s.blame);
                    }
                }
            }
            Target::City(_) => self.act(s.blame, s.victim, EK::CityHit, NONE),
            Target::Unit(u) if (u as usize) < self.units.len() => {
                for _ in 0..through {
                    self.hurt(u, 34, s.blame);
                }
            }
            _ => {}
        }
    }
    /// ledger, treaties and war state after an attack. level 2 strike, 3 war
    pub fn struck(&mut self, by: Nid, v: Nid, level: u8) {
        if by == NONE || v == NONE || by == v {
            return;
        }
        let now = self.now;
        let first = {
            let p = self.rel.get(by, v);
            p.hostile < 2 || now - p.last_shot > 12 * HOUR || p.truce_until > now
        };
        let truce = {
            let p = self.rel.get(by, v);
            p.hostile >= 2 && p.truce_until > now
        };
        {
            let p = self.rel.get_mut(by, v);
            if p.hostile < 2 {
                p.aggressor = by;
            }
            p.hostile = p.hostile.max(level);
            p.truce_until = 0;
            p.last_shot = now;
        }
        if truce {
            self.act(by, v, EK::TruceBroken, NONE);
        }
        let fresh = now - self.n(v).under_attack_t > 6 * HOUR;
        self.nm(v).under_attack_t = now;
        self.act_x(by, v, EK::Strike, NONE, if first { ONE } else { Fx::ratio(2, 5) });
        if fresh {
            self.gain(v, 0, 14);
            // sympathy: falling behind opens doors
            for o in 0..self.count() {
                if o != v && o != by && self.rel.score(o, v) > Fx::int(-20) {
                    self.entry(o, v, EK::Sympathy, v, NONE, Fx::int(EK::Sympathy.points() as i64));
                }
            }
        }
        if first {
            self.call_to_arms(v, by);
        }
        if self.human(v) || self.human(by) {
            let h = if self.human(by) { by } else { v };
            self.hold_clock(Mode::Crisis, 25_000, h, "Shots fired");
        }
        self.check_exile(v);
    }
    pub fn hurt(&mut self, u: Uid, dmg: i32, by: Nid) {
        let x = &mut self.units[u as usize];
        if !x.alive() {
            return;
        }
        x.hp -= dmg;
        if x.hp > 0 {
            return;
        }
        x.hp = 0;
        x.st = St::Lost;
        x.until = self.now;
        x.path = None;
        let (o, c, p, nukes) = (x.owner, x.class, x.pos, x.nukes);
        x.nukes = 0;
        self.mark(u);
        let nm = self.uname(u);
        let on = self.the(o);
        let pl = self.place(p);
        let bn = self.the(by);
        self.log("loss", format!("{on} loses {nm}, {pl}"), Some(p), false, by, o);
        self.alert(o, "red", "Lost", format!("{nm} is gone, {pl}"), Some(p), by, true);
        self.alert(by, "blue", "Hit", format!("A {} of {on} destroyed", c.name().to_lowercase()), Some(p), o, false);
        if by != NONE {
            self.act(by, o, EK::Sank, NONE);
        }
        if nukes > 0 {
            self.log("loss", format!("{nukes} packages went down with it"), Some(p), true, by, o);
        }
        self.tension_add(4);
        let _ = bn;
    }
    /// ten game seconds of fighting wherever two sides at war are close enough
    pub fn rounds(&mut self, dt: i64) {
        self.round_ms += dt;
        if self.round_ms < 10_000 {
            return;
        }
        let n = (self.round_ms / 10_000).min(6);
        self.round_ms %= 10_000;
        let mut hot: Vec<(Nid, Nid)> = vec![];
        for (i, p) in self.rel.p.iter().enumerate() {
            if p.hostile >= 2 && self.now >= p.truce_until {
                hot.push(self.rel.unix(i));
            }
        }
        // units told to engage somebody fight whether or not there is a war
        let eng: Vec<(Uid, Uid)> = self
            .units
            .iter()
            .enumerate()
            .filter_map(|(k, u)| {
                if let Task::Engage(t) = u.task {
                    if u.out() {
                        Some((k as Uid, t))
                    } else {
                        None
                    }
                } else {
                    None
                }
            })
            .collect();
        for _ in 0..n {
            for (a, t) in &eng {
                if (*t as usize) < self.units.len() {
                    self.shoot(*a, *t, true);
                }
            }
            for (a, b) in &hot {
                let pa: Vec<Uid> = self.units_of(*a).filter(|(_, u)| u.out()).map(|x| x.0).collect();
                if pa.is_empty() {
                    continue;
                }
                let pb: Vec<Uid> = self.units_of(*b).filter(|(_, u)| u.out()).map(|x| x.0).collect();
                for x in &pa {
                    for y in &pb {
                        if self.units[*x as usize].pos.chord2(self.units[*y as usize].pos) > 700_000_000_000_000 {
                            continue;
                        }
                        self.shoot(*x, *y, false);
                        self.shoot(*y, *x, false);
                    }
                }
            }
        }
    }
    /// the counter wheel: permille chance to hit per round, and range in km
    fn odds(a: Class, d: Class) -> (i64, i64) {
        use Class::*;
        match (a, d) {
            (Sub, Ship) => (90, 45),
            (Sub, Sub) => (30, 18),
            (Ship, Fighter) => (60, 110),
            (Ship, Bomber) => (55, 120),
            (Ship, Sub) => (45, 30),
            (Ship, Ship) => (28, 110),
            (Fighter, Bomber) => (75, 90),
            (Fighter, Fighter) => (28, 70),
            (Fighter, Ship) => (10, 60),
            (Bomber, Ship) => (12, 150),
            _ => (0, 0),
        }
    }
    fn shoot(&mut self, a: Uid, d: Uid, told: bool) {
        let (x, y) = (&self.units[a as usize], &self.units[d as usize]);
        if !x.out() || !y.out() || x.hp <= 0 || y.hp <= 0 {
            return;
        }
        let (p, km) = World::odds(x.class, y.class);
        if p == 0 || !x.pos.within(y.pos, Fx::int(km)) {
            return;
        }
        let mut p = Fx::ratio(p, 1000);
        if y.class == Class::Sub {
            // a submarine can only be shot at when somebody can hear it; one that hurries is the easiest target on the map
            let d = Fx::int(crate::sensors::sub_noise_km(y.knots));
            let layer = if y.deep && !x.array { Fx::ratio(3, 10) } else { ONE };
            if !x.pos.within(y.pos, d * layer) && !told {
                return;
            }
            if y.knots >= 20 {
                p = p * Fx::int(3);
            }
        }
        if x.class == Class::Sub && matches!(x.task, Task::Return | Task::Move(_)) && !told {
            return;
        }
        if self.rng.chance(p) {
            let (o, v) = (x.owner, y.owner);
            let seen_as = o;
            self.hurt(d, if y.class == Class::Sub { 60 } else { 34 }, seen_as);
            if told || !self.at_war(o, v) {
                self.struck(o, v, 2);
            }
            if told && !self.units[d as usize].alive() {
                let u = &mut self.units[a as usize];
                let p = u.pos;
                u.task = if u.class.air() { Task::Return } else { Task::Patrol(p) };
                u.path = None;
                if u.class.air() {
                    self.go_home(a);
                }
            }
        }
    }
    /// A country whose cities are gone, or that has nothing left to fight from, governs from abroad.
    pub fn check_exile(&mut self, n: Nid) {
        if self.n(n).exile {
            return;
        }
        let cities = self.cities.iter().filter(|c| c.nation == n && c.alive).count();
        let bs: Vec<&Base> = self.bases.iter().filter(|b| b.nation == n).collect();
        let dead = bs.iter().filter(|b| !b.works()).count();
        if cities > 0 && dead * 10 < bs.len() * 8 {
            return;
        }
        self.nm(n).exile = true;
        self.nm(n).step = 0;
        self.nm(n).pivot = None;
        for u in 0..self.units.len() {
            let x = &mut self.units[u];
            if x.owner == n && x.alive() {
                x.st = St::Interned;
                if x.at.is_none() {
                    x.at = Some(x.home);
                    x.path = None;
                }
            }
        }
        for o in 0..self.count() {
            if o != n {
                let p = self.rel.get_mut(n, o);
                p.hostile = 0;
            }
        }
        let host = (0..self.count())
            .filter(|o| *o != n && !self.n(*o).exile)
            .max_by_key(|o| (self.rel.score(n, *o), *o))
            .unwrap_or(NONE);
        self.nm(n).shelter = host;
        let (a, b) = (self.the(n), self.the(host));
        let cap = self.capital(n);
        self.log("exile", format!("The government of {a} flees to {b}"), Some(cap), false, n, host);
        self.alert(
            n,
            "red",
            "Exile",
            format!(
                "Your government now works from {b}. You keep your vote, your spies, your secrets and your agendas"
            ),
            Some(cap),
            host,
            true,
        );
        self.news("red", "Exile", format!("The government of {a} flees to {b}"), Some(cap), &[n, host], 30);
        if host != NONE {
            self.entry(n, host, EK::Shelter, host, NONE, Fx::int(18));
        }
    }
}
