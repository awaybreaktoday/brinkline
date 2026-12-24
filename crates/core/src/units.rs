//! Movement and intentions. Units handle fuel, spacing and the trip home by themselves.
use crate::ballistic::Arc;
use crate::fx::*;
use crate::geo::*;
use crate::pack::*;
use crate::relations::*;
use crate::world::*;

pub const CRUISE_KM: i64 = 1500;
pub const CRUISE_KMH: i64 = 880;
pub const FIGHTER_KM: i64 = 1200;
pub const BOMBER_KM: i64 = 10_000;
pub const STANDOFF_KM: i64 = 300;
pub const SLBM_KM: i64 = 10_000;

/// game milliseconds to cover km at km/h
pub fn ms_for(km: Fx, kmh: i64) -> i64 {
    (km * Fx::int(3600) / Fx::int(kmh)).floor() * 1000
}

impl World {
    pub fn best_base(&self, i: Nid, c: Class, near: V3) -> Option<Bid> {
        let mut best: Option<(i64, Bid)> = None;
        for (k, b) in self.bases.iter().enumerate() {
            if b.kind != c.base() || !self.can_use(i, k as Bid) || !(b.works() || c.sea()) {
                continue;
            }
            let d = b.pos.chord2(near) + if b.nation == i { 0 } else { 1 << 50 };
            if best.map_or(true, |x| (d, k as Bid) < x) {
                best = Some((d, k as Bid));
            }
        }
        best.map(|b| b.1)
    }
    pub fn route(&self, u: Uid, to: V3) -> Option<Path> {
        let x = &self.units[u as usize];
        if x.class.sea() {
            let to = if self.geo.is_sea(to) { to } else { self.geo.sea_near(to)? };
            self.geo.sea_path(x.pos, to, x.class == Class::Sub).map(Path::new)
        } else {
            Some(Path::new(vec![x.pos, to]))
        }
    }
    /// can this unit leave right now, and if not, why not
    pub fn ready(&self, u: Uid) -> Result<(), String> {
        let x = &self.units[u as usize];
        match x.st {
            St::Lost => return Err("Destroyed".into()),
            St::Spent => return Err("Already fired".into()),
            St::Interned => return Err(format!("Interned in {}", self.the(self.bases[x.home as usize].nation))),
            St::Rearming => return Err("Rearming".into()),
            _ => {}
        }
        if let Some(b) = x.at {
            let b = &self.bases[b as usize];
            if x.class.air() {
                if !b.works() {
                    return Err(format!("{} is out of action", b.name));
                }
                if self.stormy(b.pos) {
                    return Err(format!("Grounded by a storm at {}", b.name));
                }
            }
        }
        Ok(())
    }
    pub fn send(&mut self, u: Uid, to: V3, task: Task) -> Result<(), String> {
        self.ready(u)?;
        let (class, owner) = {
            let x = &self.units[u as usize];
            (x.class, x.owner)
        };
        if class == Class::Missile {
            return Err("Batteries do not move".into());
        }
        if class.air() {
            let home = self.bases[self.units[u as usize].home as usize].pos;
            let reach = if class == Class::Fighter { FIGHTER_KM } else { BOMBER_KM };
            if !home.within(to, Fx::int(reach)) {
                return Err(format!("Out of reach: {} km from base at most", reach));
            }
        }
        let p = self.route(u, to).ok_or("No route by sea")?;
        let now = self.now;
        let x = &mut self.units[u as usize];
        if x.at.take().is_some() {
            x.launched = now;
        }
        x.path = Some(p);
        x.task = task;
        self.mark(u);
        let _ = owner;
        Ok(())
    }
    /// remember a waypoint for the reveal
    pub fn mark(&mut self, u: Uid) {
        if self.tracks.len() > 60_000 {
            return;
        }
        let (la, lo) = self.units[u as usize].pos.ll();
        self.tracks.push((self.now, u, (la * 1e4) as i32, (lo * 1e4) as i32));
    }
    pub fn go_home(&mut self, u: Uid) {
        let (o, c, pos, home) = {
            let x = &self.units[u as usize];
            (x.owner, x.class, x.pos, x.home)
        };
        if self.units[u as usize].at.is_some() || !self.units[u as usize].alive() {
            self.units[u as usize].task = Task::Idle;
            return;
        }
        if !self.can_use(o, home) || !self.bases[home as usize].works() {
            if let Some(b) = self.best_base(o, c, pos) {
                self.units[u as usize].home = b;
            }
        }
        let to = self.bases[self.units[u as usize].home as usize].pos;
        let p = if c.sea() {
            self.geo.sea_path(pos, to, c == Class::Sub).map(Path::new).unwrap_or_else(|| Path::new(vec![pos, to]))
        } else {
            Path::new(vec![pos, to])
        };
        let x = &mut self.units[u as usize];
        x.path = Some(p);
        x.task = Task::Return;
        self.mark(u);
    }
    fn dock(&mut self, u: Uid) {
        let now = self.now;
        let home = self.units[u as usize].home;
        let o = self.units[u as usize].owner;
        let usable = self.can_use(o, home);
        let rx = mx(self.md(o).rearm_x);
        let x = &mut self.units[u as usize];
        x.at = Some(home);
        x.path = None;
        x.task = Task::Idle;
        x.pos = self.bases[home as usize].pos;
        if !usable {
            x.st = St::Interned;
        } else {
            let h = match x.class {
                Class::Fighter => Fx::ratio(3, 2) * rx,
                Class::Bomber => Fx::int(5) * rx,
                _ => Fx::int(3),
            };
            x.st = St::Rearming;
            x.until = now + (h * Fx::int(3600)).round() * 1000;
        }
        self.mark(u);
    }
    pub fn move_units(&mut self, dt: i64) {
        let hrs = Fx::ratio(dt, HOUR);
        for u in 0..self.units.len() as Uid {
            let x = &self.units[u as usize];
            if !x.alive() {
                continue;
            }
            if x.at.is_some() {
                if x.st == St::Rearming && self.now >= x.until {
                    let x = &mut self.units[u as usize];
                    x.st = St::Ready;
                    x.ammo = match x.class {
                        Class::Ship | Class::Bomber => 6,
                        Class::Sub => 4,
                        _ => x.ammo,
                    };
                }
                if self.units[u as usize].st == St::Ready {
                    if let Some(p) = self.units[u as usize].standing {
                        if self.now >= self.units[u as usize].until + 20 * MIN {
                            let _ = self.send(u, p, Task::Patrol(p));
                        }
                    }
                }
                continue;
            }
            if x.class == Class::Missile {
                continue;
            }
            let kmh = x.kmh();
            let mut arrived = false;
            // shadows follow, slowly re-planning
            if let Task::Shadow(t) | Task::Engage(t) = x.task {
                let tp = self.target_pos(Target::Unit(t));
                let gone = (t as usize) < self.units.len()
                    && (!self.units[t as usize].alive() || self.units[t as usize].at.is_some());
                let me = x.pos;
                if gone {
                    let keep = x.pos;
                    let sea = x.class.sea();
                    let x = &mut self.units[u as usize];
                    x.path = None;
                    if sea {
                        x.task = Task::Patrol(keep);
                    } else {
                        self.go_home(u);
                    }
                } else {
                    let far = x.path.as_ref().map_or(true, |p| !p.pts.last().unwrap().within(tp, Fx::int(30)));
                    let close = me.within(tp, Fx::int(12));
                    if far && !close && (self.now / (10 * MIN) != (self.now - dt) / (10 * MIN) || x.path.is_none()) {
                        if let Some(p) = self.route(u, tp) {
                            self.units[u as usize].path = Some(p);
                        }
                    }
                }
            }
            let x = &mut self.units[u as usize];
            if let Some(p) = &mut x.path {
                p.km += kmh * hrs;
                if p.km >= p.len() {
                    p.km = p.len();
                    arrived = true;
                }
                x.pos = p.pos();
            }
            let x = &self.units[u as usize];
            // bombs away at stand-off range
            if let Task::Bomb { target, nuke } = x.task {
                let tp = self.target_pos(target);
                if x.pos.within(tp, Fx::int(STANDOFF_KM)) {
                    self.release(u, target, nuke);
                    self.go_home(u);
                    continue;
                }
            }
            let x = &self.units[u as usize];
            if arrived {
                match x.task {
                    Task::Return => {
                        self.dock(u);
                        continue;
                    }
                    Task::Exercise { near, .. } => {
                        self.exercised(u, near);
                        self.go_home(u);
                    }
                    Task::Move(p) => {
                        let x = &mut self.units[u as usize];
                        x.path = None;
                        x.task = Task::Patrol(p);
                        self.mark(u);
                    }
                    Task::Patrol(c) => self.wander(u, c),
                    Task::Blockade(n) => {
                        let c = self.units[u as usize].pos;
                        self.wander(u, c);
                        self.units[u as usize].task = Task::Blockade(n);
                    }
                    Task::Bomb { .. } => self.go_home(u),
                    _ => {
                        self.units[u as usize].path = None;
                    }
                }
            } else if x.path.is_none() && x.class.air() && !matches!(x.task, Task::Shadow(_) | Task::Engage(_)) {
                if let Task::Patrol(c) = x.task {
                    self.wander(u, c)
                } else {
                    self.go_home(u)
                }
            }
            // fuel
            let x = &self.units[u as usize];
            if x.class.air() && x.at.is_none() && x.task != Task::Return {
                let d = x.pos.km(self.bases[x.home as usize].pos);
                let end = if x.class == Class::Fighter { 200 * MIN } else { 24 * HOUR };
                if self.now - x.launched + ms_for(d, 900) + 8 * MIN >= end {
                    self.go_home(u);
                }
            }
        }
    }
    fn wander(&mut self, u: Uid, c: V3) {
        let x = &self.units[u as usize];
        let sea = x.class.sea();
        let r = if sea { 130 } else { 90 };
        let pos = x.pos;
        for _ in 0..4 {
            let b = self.rng.unit() * TAU;
            let p = c.dest(b, Fx::int(self.rng.range(25, r) as i64));
            if sea && (!self.geo.is_sea(p) || self.geo.ice(p)) {
                continue;
            }
            if let Some(q) = self.route(u, p) {
                if q.pts.len() > 4 {
                    continue;
                }
                let x = &mut self.units[u as usize];
                x.path = Some(q);
                x.task = Task::Patrol(c);
                return;
            }
        }
        let x = &mut self.units[u as usize];
        x.path = Some(Path::new(vec![pos, pos.dest(ZERO, Fx::ratio(1, 2))]));
        x.task = Task::Patrol(c);
    }

    // ---------------------------------------------------------------- arrive together
    /// flight time from this unit to the target, or why it cannot reach
    pub fn time_to(&self, u: Uid, t: Target, nuke: bool) -> Result<i64, String> {
        self.ready(u)?;
        let x = &self.units[u as usize];
        let tp = self.target_pos(t);
        let d = x.pos.km(tp);
        if nuke && x.nukes == 0 {
            return Err("Carries no packages".into());
        }
        let over =
            |lim: i64| if d > Fx::int(lim) { Err(format!("{} km away, reaches {}", d.round(), lim)) } else { Ok(()) };
        match x.class {
            Class::Missile => {
                if let Target::Unit(_) = t {
                    return Err("Fixed targets only".into());
                }
                over(x.reach as i64)?;
                Ok(if x.ballistic { (Arc::new(d).secs * Fx::int(1000)).round() } else { ms_for(d, CRUISE_KMH) })
            }
            Class::Ship | Class::Sub => {
                if nuke {
                    over(SLBM_KM)?;
                    return Ok((Arc::new(d).secs * Fx::int(1000)).round());
                }
                if x.ammo == 0 {
                    return Err("Magazine is empty".into());
                }
                over(CRUISE_KM)?;
                Ok(ms_for(d, CRUISE_KMH))
            }
            Class::Bomber => {
                over(BOMBER_KM)?;
                Ok(ms_for((d - Fx::int(STANDOFF_KM)).max(ZERO), 900) + ms_for(d.min(Fx::int(STANDOFF_KM)), CRUISE_KMH))
            }
            Class::Fighter => Err("Fighters intercept, they do not strike".into()),
        }
    }
    pub fn make_plan(&self, by: Nid, units: &[Uid], t: Target, nuke: bool) -> Result<Plan, String> {
        let mut v = vec![];
        for u in units {
            let x = self.units.get(*u as usize).ok_or("No such unit")?;
            if x.owner != by {
                return Err("Not your unit".into());
            }
            v.push((*u, self.time_to(*u, t, nuke).map_err(|e| format!("{}: {e}", self.uname(*u)))?));
        }
        if v.is_empty() {
            return Err("No units chosen".into());
        }
        let arrive = self.now + v.iter().map(|x| x.1).max().unwrap() + MIN;
        Ok(Plan {
            id: 0,
            by,
            target: t,
            arrive,
            nuke,
            items: v.into_iter().map(|(u, d)| (u, arrive - d, false)).collect(),
            blame: NONE,
        })
    }
    pub fn run_plans(&mut self) {
        let mut plans = std::mem::take(&mut self.plans);
        for p in &mut plans {
            for it in &mut p.items {
                if it.2 || self.now < it.1 {
                    continue;
                }
                it.2 = true;
                let u = it.0;
                if self.ready(u).is_err() {
                    continue;
                }
                if !p.nuke && !self.may_strike(p.by, self.target_nation(p.target)) {
                    continue;
                }
                match self.units[u as usize].class {
                    Class::Bomber => {
                        let tp = self.target_pos(p.target);
                        let _ = self.send(u, tp, Task::Bomb { target: p.target, nuke: p.nuke });
                    }
                    _ => self.release_as(u, p.target, p.nuke, p.blame),
                }
            }
        }
        plans.retain(|p| p.items.iter().any(|i| !i.2));
        plans.append(&mut self.plans);
        self.plans = plans;
    }
    pub fn may_strike(&self, a: Nid, b: Nid) -> bool {
        b != NONE && (self.at_war(a, b) || (self.n(a).step >= 3 && self.n(a).target == b))
    }
    pub fn release(&mut self, u: Uid, t: Target, nuke: bool) {
        self.release_as(u, t, nuke, NONE)
    }
    pub fn release_as(&mut self, u: Uid, t: Target, nuke: bool, blame: Nid) {
        let x = &mut self.units[u as usize];
        let from = x.pos;
        let owner = x.owner;
        let (kind, n) = if nuke {
            if x.nukes == 0 {
                return;
            }
            x.nukes -= 1;
            (SK::Nuke, 1)
        } else if x.class == Class::Missile {
            x.st = St::Spent;
            (if x.ballistic { SK::Ballistic } else { SK::Cruise }, 4)
        } else {
            let n = x.ammo;
            x.ammo = 0;
            (SK::Cruise, n)
        };
        if n == 0 {
            return;
        }
        self.mark(u);
        self.fire(owner, kind, n, from, t, u, blame);
    }
    fn exercised(&mut self, u: Uid, near: Nid) {
        let o = self.units[u as usize].owner;
        let p = self.units[u as usize].pos;
        self.log(
            "exercise",
            format!(
                "{} bombers of {} turned back near {}",
                self.units[u as usize].hp / 34 + 2,
                self.the(o),
                self.the(near)
            ),
            Some(p),
            false,
            o,
            near,
        );
        self.prompts.retain(|q| !(q.k == PK::Bombers && q.units.contains(&u)));
    }
    /// Rebuild a lost or spent unit. Price and time by class.
    pub fn build(&mut self, i: Nid, c: Class) -> Result<(), String> {
        if self.n(i).exile {
            return Err("A government in exile cannot build".into());
        }
        let price = [35, 90, 110, 70, 100][c as usize];
        let u = self
            .units_of(i)
            .find(|(_, u)| u.class == c && matches!(u.st, St::Lost | St::Spent) && u.until < self.now)
            .map(|x| x.0)
            .ok_or("Every unit of that class is still in service")?;
        let home = self.best_base(i, c, self.capital(i)).ok_or("No working base for it")?;
        self.spend(i, price, 0)?;
        let days = [1, 3, 4, 2, 3][c as usize];
        let fast = if c == Class::Ship { mx(self.md(i).ship_rebuild_x) } else { ONE };
        let now = self.now;
        let pos = self.bases[home as usize].pos;
        let x = &mut self.units[u as usize];
        x.st = St::Rearming;
        x.until = now + (Fx::int(days * 86400) / fast).round() * 1000;
        x.home = home;
        x.at = Some(home);
        x.pos = pos;
        x.hp = 100;
        x.task = Task::Idle;
        x.path = None;
        x.standing = None;
        x.nukes = 0;
        x.ammo = 4;
        Ok(())
    }
    pub fn repair(&mut self, i: Nid, b: Bid) -> Result<(), String> {
        let x = &self.bases[b as usize];
        if x.nation != i {
            return Err("Not your base".into());
        }
        if x.gone {
            return Err("There is nothing left to repair".into());
        }
        if x.hp >= 100 {
            return Err("Undamaged".into());
        }
        let price = (Fx::int(((100 - x.hp) / 2) as i64) * mx(self.md(i).repair_cost_x)).round().max(1) as i32;
        self.spend(i, price, 0)?;
        let add = (Fx::int(50) * mx(self.md(i).repair_speed_x)).round() as i32;
        let x = &mut self.bases[b as usize];
        x.hp = (x.hp + add).min(100);
        Ok(())
    }
}
