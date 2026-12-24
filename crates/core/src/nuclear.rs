//! The ladder, the two minutes, the Midnight counter and the plume.
use crate::ballistic::*;
use crate::fx::*;
use crate::geo::*;
use crate::pack::*;
use crate::relations::*;
use crate::world::*;

pub const STEPS: [&str; 8] =
    ["Calm", "Show of force", "Blockade", "Limited strike", "Open war", "Nuclear alert", "First use", "Exchange"];
pub const STEP_WILL: [i32; 8] = [0, 5, 10, 20, 30, 25, 60, 0];

impl World {
    /// Will needed to go to step `to` against `t`. Climbing one step at a time is half the price of jumping.
    pub fn climb_cost(&self, i: Nid, to: u8, t: Nid) -> Result<i32, String> {
        let n = self.n(i);
        let from = if n.target != t && n.step >= 2 && t != NONE && to >= 2 { n.step.min(1) } else { n.step };
        if n.exile {
            return Err("A government in exile has no forces to move".into());
        }
        if to > 7 || to <= from {
            return Err("Already there".into());
        }
        if (2..=4).contains(&to) && (t == NONE || t == i) {
            return Err("Choose a country first".into());
        }
        if to >= 5 && self.packages(i) == 0 {
            return Err("You have no nuclear weapons".into());
        }
        if to == 7 && self.detonations == 0 {
            return Err("Nobody has used a nuclear weapon".into());
        }
        let hit_first = t != NONE && {
            let p = self.rel.get(i, t);
            p.hostile >= 2 && p.aggressor == t
        };
        let nuked = self.first_nuke != NONE && self.first_nuke != i;
        let mut c = 0;
        for s in from + 1..=to {
            c += if s == 2 && self.md(i).blockade_free > 0 {
                0
            } else if (3..=4).contains(&s) && hit_first {
                STEP_WILL[s as usize] / 2
            } else if s == 6 && nuked {
                0
            } else if s >= 5 && nuked {
                STEP_WILL[s as usize] / 2
            } else {
                STEP_WILL[s as usize]
            };
        }
        if to - from > 1 && !(hit_first || nuked) {
            c *= 2;
        }
        if to >= 3 && t != NONE && !hit_first && !self.feud(i, t) {
            c += match self.rel.band(i, t) {
                Band::Enemy => 0,
                Band::Rival => 5,
                Band::Neutral => 15,
                Band::Friend => 25,
                Band::Ally => 35,
            };
        }
        Ok(c)
    }
    pub fn climb(&mut self, i: Nid, to: u8, t: Nid) -> Result<(), String> {
        let c = self.climb_cost(i, to, t)?;
        self.spend(i, 0, c)?;
        let from = self.n(i).step;
        let now = self.now;
        if to >= 3 && t != NONE && self.rel.treaty(i, t) {
            self.break_treaty(i, t);
        }
        {
            let n = self.nm(i);
            n.step = to;
            if (2..=4).contains(&to) || (t != NONE && n.target == NONE) {
                n.target = t;
            }
            n.step_t = now;
            n.peak = n.peak.max(to);
            if to == 3 {
                n.strikes_left = 1;
            }
        }
        let me = self.the(i);
        let cap = self.capital(i);
        for s in from + 1..=to {
            match s {
                1 => {
                    for o in self.neighbours(i) {
                        self.entry(i, o, EK::Escalated, i, NONE, Fx::int(-2));
                    }
                }
                2 => {
                    self.act(i, t, EK::Blockade, NONE);
                    let p = self.rel.get_mut(i, t);
                    if p.hostile == 0 {
                        p.hostile = 1;
                        p.aggressor = i;
                    }
                    self.nm(i).blockading = t;
                    self.tension_add(8);
                    let tn = self.the(t);
                    self.alert(
                        t,
                        "red",
                        "Blockade",
                        format!("{me} is stopping ships bound for you"),
                        Some(cap),
                        i,
                        true,
                    );
                    self.news("orange", "Blockade", format!("{me} blockades {tn}"), Some(self.capital(t)), &[t, i], 0);
                    self.log("blockade", format!("{me} blockades {tn}"), Some(self.capital(t)), false, i, t);
                }
                3 => {
                    let tn = self.the(t);
                    self.tension_add(8);
                    self.alert(t, "red", "Threat", format!("{me} has authorised a strike on you"), Some(cap), i, true);
                    self.log("escalate", format!("{me} authorises a limited strike on {tn}"), Some(cap), false, i, t);
                }
                4 => {
                    self.war(i, t);
                }
                5 => {
                    self.tension_add(22);
                    for o in 0..self.count() {
                        if o != i {
                            self.entry(i, o, EK::Escalated, i, NONE, Fx::int(-5));
                        }
                    }
                    let shown = self.md(i).alert_hidden == 0;
                    self.log("alert", format!("{me} goes to nuclear alert"), Some(cap), !shown, i, t);
                    if shown {
                        for h in self.humans() {
                            if h != i {
                                self.alert(
                                    h,
                                    "red",
                                    "Nuclear alert",
                                    format!("{me} is sending bombers up and submarines out"),
                                    Some(cap),
                                    i,
                                    true,
                                );
                            }
                        }
                        self.hold_clock(Mode::Crisis, 20_000, i, "Nuclear alert");
                    }
                    if !self.human(i) {
                        self.disperse(i);
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub fn step_down(&mut self, i: Nid) -> Result<(), String> {
        let (s, t, since) = {
            let n = self.n(i);
            (n.step, n.target, n.step_t)
        };
        if s == 0 {
            return Err("Already calm".into());
        }
        let to = s - 1;
        let now = self.now;
        // coming back from the brink earns trust, once per climb and only if the climb was real
        if s >= 2 && now - since > 3 * HOUR && now - self.n(i).steps_t > 8 * HOUR {
            self.nm(i).steps_t = now;
            let k = Fx::int(if s >= 5 { 6 } else { 3 });
            for o in 0..self.count() {
                if o != i {
                    self.entry(i, o, EK::SteppedDown, i, NONE, k);
                }
            }
        }
        let n = self.nm(i);
        n.step = to;
        n.step_t = now;
        if to < 3 {
            n.strikes_left = 0;
        }
        if to < 2 {
            n.blockading = NONE;
            let me = i;
            if t != NONE {
                let p = self.rel.get_mut(me, t);
                if p.hostile == 1 {
                    p.hostile = 0;
                }
            }
            self.nm(i).target = NONE;
        }
        Ok(())
    }
    pub fn war(&mut self, i: Nid, t: Nid) {
        let now = self.now;
        let was = self.rel.get(i, t).hostile;
        {
            let p = self.rel.get_mut(i, t);
            if p.hostile < 2 {
                p.aggressor = i;
            }
            p.hostile = 3;
            p.truce_until = 0;
            p.last_shot = now;
        }
        // a declared war is a war for both sides
        for (x, o) in [(i, t), (t, i)] {
            let n = self.nm(x);
            if n.step < 4 {
                n.step = 4;
                n.step_t = now;
                n.target = o;
            }
        }
        if was >= 3 {
            return;
        }
        self.act(i, t, EK::War, NONE);
        self.tension_add(18);
        let (a, b) = (self.the(i), self.the(t));
        let c = self.capital(t);
        self.alert(t, "red", "War", format!("{a} is at war with you"), Some(c), i, true);
        self.news("red", "War", format!("{a} and {b} are at war"), Some(c), &[i, t], 15);
        self.log("war", format!("{a} goes to war with {b}"), Some(c), false, i, t);
        self.call_to_arms(t, i);
    }
    pub fn neighbours(&self, i: Nid) -> Vec<Nid> {
        let l = self.label(i);
        (0..self.count())
            .filter(|o| {
                *o != i
                    && (self.region[*o as usize] == self.region[i as usize] || self.label(*o).within(l, Fx::int(1500)))
            })
            .collect()
    }

    // ---------------------------------------------------------------- launch warnings
    /// Somebody launched something ballistic. Tell every human who would see it.
    pub fn launch_seen(&mut self, id: u32) {
        let s = self.salvos.iter().find(|s| s.id == id).unwrap().clone();
        for h in self.humans() {
            if h == s.owner && s.real {
                if s.kind == SK::Nuke {
                    self.hold_clock(Mode::Launch, 8_000, h, "Your weapon is in the air");
                }
                continue;
            }
            if h == s.victim {
                // more than one missile in the air is one decision, not two
                if self.warnings.iter().any(|w| w.to == h && w.choice != 9) && s.kind != SK::Nuke {
                    continue;
                }
                let sat = self.sat_access(h);
                let conf = if sat { self.rng.range(42, 60) } else { self.rng.range(30, 44) } + self.md(h).launch_conf;
                let mut sensors = vec![("Heat satellite".to_string(), if sat { 1 } else { 3 })];
                let mut rs: Vec<(Fx, String)> = self
                    .bases
                    .iter()
                    .filter(|b| b.kind == BaseKind::Radar && b.works() && (b.nation == h || self.sharing(h, b.nation)))
                    .map(|b| (b.pos.km(s.from) + b.pos.km(s.to), b.name.clone()))
                    .collect();
                rs.sort();
                for r in rs.into_iter().take(2) {
                    sensors.push((format!("Radar, {}", r.1), 0));
                }
                let suspect = s.blame;
                let reading = self.rng.range(-6, 6);
                let off = self.rng.unit() * TAU;
                self.warnings.push(Warning {
                    salvo: id,
                    to: h,
                    conf: Fx::int(conf as i64),
                    suspect,
                    suspect_sure: false,
                    sensors,
                    asked: vec![],
                    called: None,
                    choice: 0,
                    intercept: false,
                    fired: false,
                    t0: s.t0,
                    t1: s.t1,
                    radius: Fx::int(900),
                    offset: off,
                    said: vec![],
                    reading,
                });
                self.hold_clock(Mode::Launch, 4_000, NONE, "Launch detected");
                let near = self.target_pos(s.target);
                self.alert(h, "red", "Launch detected", "One launch, origin uncertain".into(), Some(near), NONE, true);
                if self.n(h).away {
                    let _ = self.launch_choice(h, 3, NONE);
                }
            } else if s.kind == SK::Nuke {
                let vn = self.the(s.victim);
                self.alert(h, "red", "Launch detected", format!("Heading for {vn}"), Some(s.to), s.victim, true);
                self.hold_clock(Mode::Launch, 9_000, NONE, "Launch detected");
            } else {
                let (a, b) = (self.the(s.blame), self.the(s.victim));
                if self.cares(h, s.victim) >= 60 {
                    self.alert(
                        h,
                        "orange",
                        "Launch",
                        format!("Missiles from {a} towards {b}"),
                        Some(s.to),
                        s.victim,
                        false,
                    );
                }
            }
        }
    }
    pub fn warnings_step(&mut self, dt: i64) {
        for k in 0..self.warnings.len() {
            let mut w = self.warnings[k].clone();
            let Some(s) = self.salvos.iter().find(|s| s.id == w.salvo).cloned() else { continue };
            let f = Fx::ratio(self.now - s.t0, s.t1 - s.t0);
            let arc = Arc::new(s.from.km(s.to));
            let (g, h) = arc.at(f);
            let p = s.from.slerp(s.to, g);
            let secs = Fx::ratio(dt, 1000);
            let mut pull = Fx::int(0);
            let mut want = w.conf;
            for i in 0..w.sensors.len() {
                let Some(nm) = w.sensors[i].0.strip_prefix("Radar, ") else { continue };
                let Some(b) = self.bases.iter().find(|b| b.name == nm && b.kind == BaseKind::Radar) else { continue };
                let up = b.pos.within(p, horizon_km(Fx::int(30), h * Fx::int(1000))) && f > Fx::ratio(1, 12);
                let old = w.sensors[i].1;
                let new = if !up {
                    0
                } else if s.real {
                    1
                } else {
                    2
                };
                if new != old && !(old > 0 && new == 0) {
                    w.sensors[i].1 = new;
                    w.said.push(format!(
                        "{} {}",
                        w.sensors[i].0,
                        if new == 1 { "sees it" } else { "should see it by now, and does not" }
                    ));
                }
                if w.sensors[i].1 == 1 {
                    want = want.max(Fx::int(84));
                    pull += Fx::ratio(1, 100);
                } else if w.sensors[i].1 == 2 {
                    want = Fx::int(16);
                    pull += Fx::ratio(1, 130);
                }
            }
            for (a, t, st) in w.asked.iter_mut() {
                if *st == 0 && self.now >= *t {
                    let l = &self.n(*a).leader;
                    let lie = l.honesty <= 2
                        && self.rel.s(*a, w.to) < 72
                        && hash(&[*a as u64, s.id as u64]) % 3 == 0
                        && self.md(*a).no_lies == 0;
                    let blind = !self.sat_access(*a);
                    *st = if blind {
                        3
                    } else if s.real != lie {
                        1
                    } else {
                        2
                    };
                    let nm = self.name(*a).to_string();
                    w.said.push(match *st {
                        1 => format!("{nm} sees it too"),
                        2 => format!("{nm} does not see it"),
                        _ => format!("{nm} has no satellite overhead"),
                    });
                    match *st {
                        1 => {
                            w.conf = (w.conf + Fx::int(17)).min(Fx::int(97));
                        }
                        2 => {
                            w.conf = (w.conf - Fx::int(26)).max(Fx::int(4));
                        }
                        _ => {}
                    }
                }
            }
            if let Some((a, t, st)) = &mut w.called {
                if *st == 0 && self.now >= *t {
                    let l = &self.n(*a).leader;
                    let nm = self.name(*a).to_string();
                    *st = if !s.real {
                        1
                    } else if l.honesty >= 6 {
                        2
                    } else {
                        1
                    };
                    w.said.push(if *st == 1 {
                        format!("{nm}: \"We have launched nothing. Do nothing you cannot undo.\"")
                    } else {
                        format!("{nm} does not pick up")
                    });
                    w.conf = (w.conf + Fx::int(if *st == 1 { -5 } else { 12 })).clamp(Fx::int(4), Fx::int(97));
                }
            }
            if pull.0 > 0 {
                w.conf += (want - w.conf) * (pull * secs).min(ONE);
            }
            w.suspect_sure = w.conf > Fx::int(72);
            // the impact circle shrinks as tracking improves
            let left = ONE - f;
            w.radius = (Fx::int(900) * left * (Fx::int(130) - w.conf) / Fx::int(100) + Fx::int(40)).max(Fx::int(40));
            self.warnings[k] = w;
            self.hold_clock(Mode::Launch, 500, NONE, "Launch detected");
        }
    }
    /// 1 hold, 2 scatter, 3 intercept, 4 call, 5 ask an ally, 6 fire back
    pub fn launch_choice(&mut self, h: Nid, c: u8, who: Nid) -> Result<(), String> {
        let k = self.warnings.iter().position(|w| w.to == h && w.choice != 9).ok_or("No launch to answer")?;
        let (suspect, salvo) = (self.warnings[k].suspect, self.warnings[k].salvo);
        match c {
            1 => self.warnings[k].choice = 1,
            2 => {
                self.nm(h).scatter_until = self.now + 6 * HOUR;
                self.scatter(h);
                self.warnings[k].choice = 2;
                self.warnings[k].said.push("Forces are leaving their bases".into());
            }
            3 => {
                if self.n(h).aa <= 0 {
                    return Err("No interceptors left".into());
                }
                self.warnings[k].intercept = true;
                self.warnings[k].choice = 3;
                let n = self.n(h).aa.min(2);
                self.warnings[k].said.push(format!("{n} interceptors standing by"));
            }
            4 => {
                if self.warnings[k].called.is_some() {
                    return Err("Already on the line".into());
                }
                let t = self.now + 9 * 15_000;
                let who = if who == NONE { suspect } else { who };
                self.warnings[k].called = Some((who, t, 0));
            }
            5 => {
                if !self.friend(h, who) {
                    return Err("They are not a friend".into());
                }
                if self.warnings[k].asked.iter().any(|a| a.0 == who) {
                    return Err("Already asked".into());
                }
                let t = self.now + if self.md(who).quiet_channel > 0 { 3 } else { 9 } * 15_000;
                self.warnings[k].asked.push((who, t, 0));
            }
            6 => {
                if self.warnings[k].fired {
                    return Err("Already fired".into());
                }
                self.retaliate(h, suspect)?;
                self.warnings[k].fired = true;
                self.warnings[k].choice = 6;
                let real = self.salvos.iter().any(|s| s.id == salvo && s.real);
                let (a, b) = (self.the(h), self.the(suspect));
                let p = self.capital(h);
                self.log(
                    "fireback",
                    format!("{a} fires back at {b}{}", if real { "" } else { ". Nothing had been launched" }),
                    Some(p),
                    false,
                    h,
                    suspect,
                );
            }
            _ => return Err("Unknown choice".into()),
        }
        Ok(())
    }
    /// everything that can leave a target does
    pub fn scatter(&mut self, i: Nid) {
        let us: Vec<Uid> = self
            .units_of(i)
            .filter(|(_, u)| u.at.is_some() && u.usable() && (u.class == Class::Bomber || u.class.sea()))
            .map(|x| x.0)
            .collect();
        for u in us {
            let p = self.units[u as usize].pos;
            let b = self.rng.unit() * TAU;
            let to = p.dest(b, Fx::int(350));
            let to = if self.units[u as usize].class.sea() { self.geo.sea_near(to).unwrap_or(p) } else { to };
            let _ = self.send(u, to, Task::Patrol(to));
        }
    }
    /// nuclear alert for an AI country: submarines to sea, bombers up
    pub fn disperse(&mut self, i: Nid) {
        self.nm(i).scatter_until = self.now + 12 * HOUR;
        self.scatter(i);
    }

    /// Best answer available: a package if there is one, otherwise every conventional missile that reaches.
    pub fn retaliate(&mut self, i: Nid, t: Nid) -> Result<(), String> {
        let mut ts: Vec<Target> = self
            .bases
            .iter()
            .enumerate()
            .filter(|(_, b)| b.nation == t && b.works() && b.kind != BaseKind::Radar)
            .map(|(k, _)| Target::Base(k as Bid))
            .collect();
        if ts.is_empty() {
            ts = self
                .cities
                .iter()
                .enumerate()
                .filter(|(_, c)| c.nation == t && c.alive)
                .map(|(k, _)| Target::City(k as u16))
                .collect();
        }
        let nuke = self.packages(i) > 0;
        for tg in &ts {
            for nk in if nuke { vec![true, false] } else { vec![false] } {
                let mut best: Option<(i64, Uid)> = None;
                for (u, x) in self.units_of(i) {
                    if x.class == Class::Bomber || x.class == Class::Fighter {
                        continue;
                    }
                    if let Ok(d) = self.time_to(u, *tg, nk) {
                        if best.map_or(true, |b| (d, u) < b) {
                            best = Some((d, u));
                        }
                    }
                }
                if let Some((_, u)) = best {
                    let n = self.nm(i);
                    if nk {
                        n.step = n.step.max(6);
                        n.will = (n.will - Fx::int(60)).max(ZERO);
                    } else {
                        n.step = n.step.max(3);
                    }
                    n.target = t;
                    n.peak = n.peak.max(n.step);
                    self.release(u, *tg, nk);
                    if !nk {
                        self.struck(i, t, 2);
                    }
                    return Ok(());
                }
            }
        }
        Err("Nothing you have can reach them".into())
    }
    pub fn warning_done(&mut self, s: &Salvo) {
        let done: Vec<Warning> = self.warnings.iter().filter(|w| w.salvo == s.id).cloned().collect();
        self.warnings.retain(|w| w.salvo != s.id);
        for w in done {
            let h = w.to;
            let p = self.target_pos(s.target);
            if s.real {
                continue;
            }
            if w.fired {
                self.nm(h).wrong_fire = true;
                let a = self.the(h);
                self.alert(
                    h,
                    "red",
                    "Sensor fault",
                    "Nothing lands. Nothing was ever launched. Your weapons are still flying".into(),
                    Some(p),
                    w.suspect,
                    true,
                );
                for o in 0..self.count() {
                    if o != h {
                        self.entry(h, o, EK::WrongFire, h, NONE, Fx::int(EK::WrongFire.points() as i64));
                    }
                }
                self.log(
                    "false_alarm",
                    format!("A sensor fault shows {a} a launch that never happened. It fires back"),
                    Some(p),
                    true,
                    h,
                    w.suspect,
                );
            } else {
                self.nm(h).held += 1;
                let a = self.the(h);
                for o in 0..self.count() {
                    if o != h {
                        self.entry(h, o, EK::HeldFire, h, NONE, Fx::int(EK::HeldFire.points() as i64));
                    }
                }
                self.gain(h, 0, 10);
                self.alert(
                    h,
                    "blue",
                    "Nothing lands",
                    "It was a sensor fault, and every country saw you hold".into(),
                    Some(p),
                    NONE,
                    true,
                );
                self.log(
                    "false_alarm",
                    format!("A sensor fault shows {a} a launch. It holds fire"),
                    Some(p),
                    false,
                    h,
                    w.suspect,
                );
            }
        }
    }
    /// A warning with nothing behind it.
    pub fn false_alarm(&mut self, h: Nid, suspect: Nid) {
        let t = {
            let v: Vec<u16> = self
                .cities
                .iter()
                .enumerate()
                .filter(|(_, c)| c.nation == h && c.alive)
                .map(|(k, _)| k as u16)
                .collect();
            match self.rng.pick(&v) {
                Some(c) => Target::City(*c),
                None => return,
            }
        };
        let to = self.target_pos(t);
        // plausible origin: open water within submarine range, or the suspect's own silos
        let mut from = None;
        for _ in 0..12 {
            let b = self.rng.unit() * TAU;
            let p = to.dest(b, Fx::int(self.rng.range(1700, 3600) as i64));
            if self.geo.depth(p) == 3 {
                from = Some(p);
                break;
            }
        }
        let from = from.unwrap_or_else(|| {
            let c = self.capital(suspect);
            if c.within(to, Fx::int(700)) {
                to.dest(ZERO, Fx::int(1500))
            } else {
                c
            }
        });
        let id = self.fresh();
        let dur = (Arc::new(from.km(to)).secs * Fx::int(1000)).round();
        self.salvos.push(Salvo {
            id,
            owner: suspect,
            kind: SK::Nuke,
            n: 1,
            from,
            to,
            target: t,
            victim: h,
            t0: self.now,
            t1: self.now + dur,
            real: false,
            blame: suspect,
            seen: vec![],
            shot: false,
            by_unit: NO_UNIT,
        });
        self.launch_seen(id);
        self.tension_add(25);
    }

    // ---------------------------------------------------------------- after the flash
    pub fn first_use(&mut self, by: Nid, on: Nid) {
        self.nm(by).nukes_used += 1;
        if self.n(by).step < 6 {
            self.nm(by).step = 6;
        }
        if self.first_nuke != NONE {
            return;
        }
        self.first_nuke = by;
        self.nm(by).first_use = true;
        let drop = -Fx::int(self.cfg().first_use_drop as i64);
        for o in 0..self.count() {
            if o == by || o == on {
                continue;
            }
            if !self.ally(by, o) {
                self.entry(by, o, EK::FirstUse, by, NONE, drop);
                if self.md(by).nfu > 0 {
                    self.entry(by, o, EK::BrokeWord, by, NONE, drop);
                }
            }
        }
    }
    pub fn detonate(&mut self, s: &Salvo) {
        let (by, v, p) = (s.owner, s.victim, s.to);
        self.first_use(by, v);
        self.detonations += 1;
        let was = self.midnight;
        self.midnight += Fx::ratio(self.cfg().midnight_per_detonation_x10 as i64, 10);
        let tn = self.target_name(s.target);
        self.act(by, v, EK::Nuke, NONE);
        self.struck(by, v, 3);
        {
            let p = self.rel.get_mut(by, v);
            p.hostile = 3;
        }
        self.gain(v, 0, 40);
        let mut dead = vec![];
        for (k, c) in self.cities.iter_mut().enumerate() {
            if c.alive && (c.pos.within(p, Fx::int(35)) || s.target == Target::City(k as u16)) {
                c.alive = false;
                dead.push((c.name.clone(), c.pop, c.nation, c.pos));
            }
        }
        for b in self.bases.iter_mut() {
            if b.pos.within(p, Fx::int(30)) {
                b.gone = true;
                b.hp = 0;
            } else if b.pos.within(p, Fx::int(140)) {
                b.hp = (b.hp - 55).max(0);
            }
        }
        for u in 0..self.units.len() as Uid {
            let x = &self.units[u as usize];
            if !x.alive() || (x.class == Class::Sub && x.at.is_none()) {
                continue;
            }
            if x.pos.within(p, Fx::int(45)) {
                let sc = x.at.is_some() && self.n(x.owner).scatter_until > self.now && u % 3 != 0;
                if !sc {
                    self.hurt(u, 100, by);
                }
            } else if x.pos.within(p, Fx::int(140)) {
                self.hurt(u, 45, by);
            }
        }
        self.plumes.push(Plume { pos: p, t0: self.now, by, touched: vec![by, v], from: p });
        let (a, b) = (self.the(by), self.the(v));
        self.log("detonation", format!("{a} destroys {tn}, {b}"), Some(p), false, by, v);
        for h in self.humans() {
            let t = match dead.first() {
                Some(d) => format!("{}. Population {}", d.0, group(d.1)),
                None => tn.clone(),
            };
            self.alert(h, "red", "Detonation", t, Some(p), v, true);
        }
        self.check_exile(v);
        self.hold_clock(Mode::Launch, 6_000, NONE, "Detonation");
        for (mark, txt) in [
            (25, "Harvests fail. Budgets are down 20% everywhere"),
            (50, "Neutral countries are now rivals of everyone who has launched"),
            (75, "Satellites and long-range communications are failing"),
            (100, "Midnight. Nobody wins"),
        ] {
            let m = Fx::int(mark);
            if was < m && self.midnight >= m {
                self.log("midnight", txt.into(), None, false, NONE, NONE);
                for h in self.humans() {
                    self.alert(h, "red", "Midnight", txt.into(), None, NONE, true);
                }
                if mark == 50 {
                    for i in 0..self.count() {
                        if self.n(i).nukes_used == 0 {
                            continue;
                        }
                        for o in 0..self.count() {
                            if o != i && self.rel.band(i, o) == Band::Neutral {
                                let d = Fx::int(-36) - self.rel.score(i, o);
                                if d.0 < 0 {
                                    self.entry(i, o, EK::FirstUse, i, NONE, d);
                                }
                            }
                        }
                    }
                }
                if mark == 100 {
                    self.finish();
                }
            }
        }
        // the victim's friends with weapons of their own weigh an answer; the victim always does
        if !self.human(v) {
            let c = self.n(v).leader.caution;
            if self.packages(v) > 0 && self.rng.pct(92 - c * 3) {
                let _ = self.retaliate(v, by);
                if self.rng.pct(60 - c * 5) {
                    let _ = self.retaliate(v, by);
                }
            }
        }
    }
    pub fn plumes_step(&mut self, dt: i64) {
        let life = self.cfg().plume_h as i64 * HOUR;
        let hrs = Fx::ratio(dt, HOUR);
        for k in 0..self.plumes.len() {
            let mut p = self.plumes[k].clone();
            // prevailing wind: westerlies in the middle latitudes, trades in the tropics
            let (lat, _) = p.pos.latlon();
            let d = (lat * Fx::int(180) / PI).round().abs();
            let north = lat.0 >= 0;
            let (deg, kmh) = if d < 28 {
                (if north { 255 } else { 285 }, 16)
            } else if d < 65 {
                (if north { 80 } else { 100 }, 32)
            } else {
                (270, 14)
            };
            p.pos = p.pos.dest(Fx::int(deg) * PI / Fx::int(180), Fx::int(kmh) * hrs);
            let o = self.geo.owner_at(p.pos);
            if o != NOBODY && !p.touched.contains(&o) {
                p.touched.push(o);
                let by = p.by;
                if self.md(o).fallout_immune == 0 {
                    self.act(by, o, EK::Fallout, NONE);
                    let (a, b) = (self.the(by), self.the(o));
                    self.alert(
                        by,
                        "orange",
                        "Plume",
                        format!("Fallout has reached {b}. They are filing it against you"),
                        Some(p.pos),
                        o,
                        false,
                    );
                    self.alert(
                        o,
                        "orange",
                        "Plume",
                        format!("Fallout from {a}'s weapon has reached you"),
                        Some(p.pos),
                        by,
                        true,
                    );
                    self.log("fallout", format!("Fallout reaches {b}"), Some(p.pos), false, by, o);
                }
            }
            self.plumes[k] = p;
        }
        let now = self.now;
        self.plumes.retain(|p| now - p.t0 < life);
    }
    /// How many of a rival's packages would survive a first strike. One hidden submarine is enough to answer.
    pub fn survivors(&self, i: Nid, t: Nid) -> i32 {
        self.units_of(t)
            .filter(|(_, u)| u.nukes > 0 && u.alive() && u.st != St::Interned)
            .map(|(k, u)| {
                if u.at.is_none() && u.class == Class::Sub {
                    if self.knows(i, k) >= 60 {
                        0
                    } else {
                        u.nukes as i32
                    }
                } else if u.at.is_none() {
                    u.nukes as i32
                } else {
                    0
                }
            })
            .sum()
    }
}
pub fn group(n: u32) -> String {
    let s = n.to_string();
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push(',');
        }
        o.push(c);
    }
    o
}
