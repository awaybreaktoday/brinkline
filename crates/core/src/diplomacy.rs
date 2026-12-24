//! Offers, threats, promises, leases, votes and lies. Rules decide here; words live in `voice`.
use crate::fx::*;
use crate::geo::*;
use crate::pack::*;
use crate::relations::*;
use crate::voice;
use crate::world::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "k", content = "v")]
pub enum Want {
    Port,
    Release,
    Truce,
    Treaty,
    Radar,
    Aid(i32),
    Sanction(Nid),
    Recall,
}
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Deal {
    pub aid: i32,
    pub apology: bool,
    pub radar: bool,
    pub intel: bool,
    pub let_base: bool,
    pub want: Vec<Want>,
}
impl Deal {
    pub fn sane(&self) -> bool {
        (0..=500).contains(&self.aid)
            && self.want.len() <= 6
            && self.want.iter().all(|w| !matches!(w, Want::Aid(x) if !(0..=500).contains(x)))
    }
}

/// The closed list. Whatever a player types becomes one of these or nothing.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Intent {
    Greet,
    RequestPortAccess,
    RequestRelease,
    RequestCeasefire,
    RequestSupport,
    RequestRadar,
    RequestTreaty,
    OfferAid,
    Apologise,
    Threaten,
    AskIntentions,
    AskLaunch,
    Accept,
    Refuse,
    Praise,
    Insult,
    Goodbye,
    Unknown,
}

#[derive(Clone, Debug)]
pub struct Call {
    pub with: Nid,
    pub t0: i64,
    pub lines: Vec<(bool, String)>,
    pub counter: Option<Deal>,
    pub tries: i32,
    pub over: bool,
    pub adviser: String,
    pub reasons: Vec<String>,
    pub done: bool,
}

pub struct Verdict {
    pub pct: i32,
    pub reasons: Vec<String>,
    pub blocker: Option<String>,
}

impl World {
    // ---------------------------------------------------------------- what an AI leader makes of an offer
    pub fn weigh(&self, a: Nid, from: Nid, d: &Deal) -> Verdict {
        let l = &self.n(a).leader;
        let s = self.rel.s(a, from) as i32;
        let day = self.cfg().budget_day[self.tier(a) as usize - 1];
        let mut rs: Vec<(i32, String)> = vec![];
        let mut v = s / 3;
        if self.md(from).quiet_channel > 0 && s < 0 {
            v = 0;
        }
        let mut worst: Vec<(i32, String)> = self
            .rel
            .get(a, from)
            .entries
            .iter()
            .filter(|e| e.pts.0 < 0)
            .map(|e| (e.now(self.now, self.cfg()).round() as i32, self.entry_text(e, a, from, a)))
            .collect();
        worst.sort();
        for w in worst.iter().take(2) {
            rs.push((-w.0, w.1.clone()));
        }
        if d.aid > 0 {
            let k = d.aid * 9 * (7 + l.greed) / (day * 10);
            v += k.min(70);
            rs.push((k, "They need the Budget".into()));
        }
        if d.apology {
            v += if worst.is_empty() { 1 } else { 5 + l.pride };
        }
        if d.radar {
            v += 6;
        }
        if d.intel {
            v += 7;
        }
        if d.let_base {
            v += 11;
        }
        let mut cost = 0;
        let mut block = None;
        for w in &d.want {
            cost += match w {
                Want::Port => {
                    if !self.bases.iter().any(|b| b.nation == a && b.kind == BaseKind::Port && !b.gone) {
                        block = Some("They have no port".into());
                    }
                    let fr = (0..self.count())
                        .filter(|o| *o != from && self.rel.band(a, *o) == Band::Ally && self.rel.s(*o, from) < -30)
                        .count() as i32;
                    if s < 15 {
                        cost += 15 - s;
                    }
                    20 - l.greed / 2 + (fr * 3).min(24)
                }
                Want::Release => 13 + l.pride,
                Want::Truce => {
                    let tired = ((self.now - self.rel.get(a, from).last_shot) / (6 * HOUR)).min(4) as i32;
                    16 + l.pride - l.caution - tired * 2 - self.damage(a) / 6
                }
                Want::Treaty => {
                    if self.rel.treaty(a, from) {
                        block = Some("You already have one".into());
                    }
                    if s < 45 {
                        cost += 45 - s;
                    }
                    38 - l.loyalty
                }
                Want::Radar => {
                    if s < 25 {
                        cost += 25 - s;
                    }
                    10
                }
                Want::Aid(x) => x * 11 / day.max(1) + 4,
                Want::Sanction(t) => {
                    let k = self.rel.s(a, *t) as i32;
                    10 + k * 2 / 3
                }
                Want::Recall => 8 + l.pride,
            };
        }
        if d.want.is_empty() && d.aid == 0 && !d.apology && !d.radar && !d.intel && !d.let_base {
            block = Some("There is nothing in the offer".into());
        }
        // a third threat after two bluffs is only noise, and so are promises from someone who breaks them
        let pb = self.n(from).promises_broken as i32;
        v -= pb * 6;
        if pb > 0 {
            rs.push((pb * 6, format!("{} breaks promises", self.the(from))));
        }
        if self.n(a).pivot.as_ref().map_or(false, |p| p.partner != from && p.stage == Stage::Warning) {
            cost += 10;
            rs.push((10, "The government is wobbling".into()));
        }
        if self.now - l.since < 5 * DAY {
            rs.push((6, "A new government".into()));
        }
        let pct = if block.is_some() { 0 } else { (50 + (v - cost) * 11 / 5).clamp(2, 97) };
        rs.sort_by_key(|r| -r.0);
        rs.dedup_by(|a, b| a.1 == b.1);
        Verdict { pct, reasons: rs.into_iter().take(3).map(|r| r.1).collect(), blocker: block }
    }
    /// The cheapest version of the offer this leader would probably take.
    pub fn counter(&self, a: Nid, from: Nid, d: &Deal) -> Option<Deal> {
        let mut c = d.clone();
        if self.n(a).leader.pride >= 6 && self.rel.get(a, from).entries.iter().any(|e| e.pts.0 < 0) {
            c.apology = true;
        }
        for _ in 0..14 {
            if self.weigh(a, from, &c).pct >= 74 {
                return if c == *d { None } else { Some(c) };
            }
            c.aid += 20;
            if c.aid > 300 {
                break;
            }
        }
        None
    }
    pub fn damage(&self, i: Nid) -> i32 {
        let (mut s, mut k) = (0, 0);
        for (_, b) in self.bases_of(i) {
            s += 100 - b.hp;
            k += 1;
        }
        if k == 0 {
            0
        } else {
            s / k
        }
    }

    pub fn do_deal(&mut self, from: Nid, to: Nid, d: &Deal) -> Result<(), String> {
        let will = if d.apology && self.md(from).apology_free == 0 { 5 } else { 0 };
        self.spend(from, d.aid, will)?;
        if d.aid > 0 {
            self.gain(to, d.aid, 0);
            let k = self.aid_x(to, d.aid);
            self.act_x(from, to, EK::AidGiven, NONE, k);
        }
        if d.apology {
            self.apology(from, to);
        }
        if d.radar {
            if !self.n(from).radar_to.contains(&to) {
                self.nm(from).radar_to.push(to);
            }
            self.act(from, to, EK::RadarShared, NONE);
        }
        if d.intel {
            self.act(from, to, EK::Leaked, NONE);
        }
        if d.let_base {
            self.lease(from, to, self.port_of(from), 5, 10, false);
        }
        for w in &d.want {
            match *w {
                Want::Port => {
                    if let Some(b) = self.port_of(to) {
                        self.lease(to, from, Some(b), 4, 10, false);
                    }
                }
                Want::Release => self.release_units(to, from),
                Want::Truce => self.truce(to, from, NONE),
                Want::Treaty => self.sign(to, from),
                Want::Radar => {
                    if !self.n(to).radar_to.contains(&from) {
                        self.nm(to).radar_to.push(from);
                    }
                    self.act(to, from, EK::RadarShared, NONE);
                }
                Want::Aid(x) => {
                    let x = Fx::int(x as i64).min(self.n(to).budget.max(ZERO));
                    self.nm(to).budget -= x;
                    self.nm(from).budget += x;
                }
                Want::Sanction(t) => self.sanction(to, t),
                Want::Recall => {
                    let c = self.capital(from);
                    let us: Vec<Uid> = self
                        .units_of(to)
                        .filter(|(_, u)| u.out() && u.pos.within(c, Fx::int(2500)))
                        .map(|x| x.0)
                        .collect();
                    for u in us {
                        self.go_home(u);
                    }
                }
            }
        }
        self.entry(from, to, EK::Gift, from, NONE, Fx::int(4));
        Ok(())
    }
    pub fn aid_x(&self, to: Nid, amt: i32) -> Fx {
        Fx::ratio(amt as i64, (self.cfg().budget_day[self.tier(to) as usize - 1] as i64 * 2).max(20))
            .clamp(Fx::ratio(1, 4), Fx::ratio(9, 4))
    }
    pub fn apology(&mut self, a: Nid, b: Nid) {
        let k = Fx::ratio(6 + self.n(b).leader.pride as i64, 10);
        self.act_x(a, b, EK::Apology, NONE, k);
        if let Some(g) = self.nm(b).grudge.get_mut(&a) {
            *g /= 2;
        }
        let (x, y) = (self.the(a), self.the(b));
        self.log("apology", format!("{x} apologises to {y} in public"), Some(self.capital(b)), false, a, b);
    }
    pub fn sanction(&mut self, a: Nid, b: Nid) {
        if a == b || self.rel.get(a, b).sanctions {
            return;
        }
        self.rel.get_mut(a, b).sanctions = true;
        self.act(a, b, EK::Sanctions, NONE);
        let (x, y) = (self.the(a), self.the(b));
        self.alert(b, "orange", "Sanctions", format!("{x} has imposed sanctions on you"), None, a, false);
        self.news("orange", "Sanctions", format!("{x} sanctions {y}"), Some(self.capital(b)), &[a, b], -35);
    }

    // ---------------------------------------------------------------- treaties
    pub fn sign(&mut self, a: Nid, b: Nid) {
        self.rel.get_mut(a, b).treaty |= 1 << 31;
        self.act(a, b, EK::TreatySigned, NONE);
        let (x, y) = (self.the(a), self.the(b));
        self.news("blue", "Treaty", format!("{x} and {y} sign a defence treaty"), Some(self.capital(b)), &[a, b], 10);
        self.log("treaty", format!("{x} and {y} sign a defence treaty"), Some(self.capital(b)), false, a, b);
    }
    pub fn break_treaty(&mut self, a: Nid, b: Nid) {
        if !self.rel.treaty(a, b) {
            return;
        }
        self.rel.get_mut(a, b).treaty = 0;
        self.treaty_breaks += 1;
        self.nm(a).promises_broken += 1;
        self.act(a, b, EK::TreatyBroken, NONE);
        self.tension_add(8);
        let (x, y) = (self.the(a), self.the(b));
        self.log("treaty", format!("{x} breaks its treaty with {y}"), Some(self.capital(b)), false, a, b);
        self.alert(b, "red", "Treaty", format!("{x} has torn up your treaty"), Some(self.capital(a)), a, true);
        self.news("orange", "Treaty", format!("{x} breaks its treaty with {y}"), Some(self.capital(b)), &[a, b], 10);
    }
    /// Treaty partners of the victim choose. At a limited strike most send help; at open war most fight.
    pub fn call_to_arms(&mut self, v: Nid, by: Nid) {
        let level = self.rel.get(v, by).hostile;
        let now = self.now;
        let ps: Vec<Nid> = (0..self.count())
            .filter(|o| {
                *o != v
                    && *o != by
                    && self.rel.treaty(v, *o)
                    && self.rel.band(v, *o) >= Band::Friend
                    && !self.at_war(*o, by)
                    && !self.n(*o).exile
            })
            .collect();
        for o in ps {
            if self.human(o) {
                if !self.prompts.iter().any(|p| p.to == o && p.k == PK::CallToArms && p.other == by) {
                    let c = self.capital(v);
                    self.ask(o, PK::CallToArms, v, by, 0, 14, Some(c), NONE);
                }
                continue;
            }
            let l = self.n(o).leader.clone();
            let s = self.rel.s(o, v) as i32;
            let t = self.tier(o) as i32;
            let near = self.label(o).within(self.label(by), Fx::int(3500));
            let nuke = self.nuclear(by) && !self.nuclear(o);
            let mut p = s / 2 + l.loyalty * 4 - l.caution * 4 - if nuke { 22 } else { 0 } - t * 5
                + if near { 6 } else { -12 }
                - self.rel.s(o, by).max(0) as i32;
            if level < 3 {
                p -= 25;
            }
            if self.rng.pct(p.clamp(0, 92)) {
                {
                    let q = self.rel.get_mut(o, by);
                    q.hostile = q.hostile.max(if level >= 3 { 3 } else { 2 });
                    if q.aggressor == NONE {
                        q.aggressor = by;
                    }
                    q.truce_until = 0;
                    q.last_shot = now;
                }
                self.act(o, v, EK::AnsweredCall, NONE);
                let (a, b, c) = (self.the(o), self.the(v), self.the(by));
                self.alert(v, "blue", "Ally", format!("{a} has answered your call"), Some(self.capital(o)), o, false);
                self.alert(by, "red", "War", format!("{a} joins {b} against you"), Some(self.capital(o)), o, true);
                self.log("call", format!("{a} stands with {b} against {c}"), Some(self.capital(o)), false, o, v);
                self.tension_add(5);
            } else if l.loyalty >= 4 {
                self.sanction(o, by);
                self.entry(o, v, EK::Sympathy, o, NONE, Fx::int(4));
            } else {
                self.act(o, v, EK::RefusedCall, by);
                self.nm(o).promises_broken += 1;
                let a = self.the(o);
                self.alert(v, "orange", "Ally", format!("{a} will not fight for you"), Some(self.capital(o)), o, true);
            }
        }
    }
    pub fn truce(&mut self, a: Nid, b: Nid, broker: Nid) {
        for i in [a, b] {
            if self.n(i).brink > self.now {
                self.nm(i).helped = true;
            }
        }
        let x = if broker == NONE { 1.0 } else { self.md(broker).truce_x };
        let d = (Fx::int(self.rng.range(60, 96) as i64) * mx(x)).round() * HOUR;
        let now = self.now;
        {
            let p = self.rel.get_mut(a, b);
            p.truce_until = now + d;
            if p.hostile > 0 && p.hostile < 2 {
                p.hostile = 0;
            }
        }
        self.act(a, b, EK::Peace, NONE);
        for i in [a, b] {
            let o = if i == a { b } else { a };
            if self.n(i).target == o {
                let n = self.nm(i);
                n.step = n.step.min(1);
                n.target = NONE;
                n.strikes_left = 0;
                n.blockading = NONE;
            }
        }
        let (x, y) = (self.the(a), self.the(b));
        let c = self.capital(b);
        for (h, o) in [(a, b), (b, a)] {
            let nm = self.the(o);
            self.alert(h, "blue", "Ceasefire", format!("The guns stop between you and {nm}"), Some(c), o, true);
        }
        self.news("blue", "Ceasefire", format!("{x} and {y} stop shooting"), Some(c), &[a, b], 10);
        self.log(
            "truce",
            format!(
                "Ceasefire between {x} and {y}{}",
                if broker == NONE { String::new() } else { format!(", brokered by {}", self.the(broker)) }
            ),
            Some(c),
            false,
            a,
            b,
        );
        self.tension_add(-10);
        if broker != NONE {
            self.nm(broker).brokered += 1;
            self.entry(broker, a, EK::Brokered, broker, NONE, Fx::int(16));
            self.entry(broker, b, EK::Brokered, broker, NONE, Fx::int(16));
            for o in 0..self.count() {
                if o != a && o != b && o != broker {
                    self.entry(broker, o, EK::Brokered, broker, NONE, Fx::int(2));
                }
            }
        }
    }
    /// chance both sides accept this broker, or why they never will
    pub fn broker_pct(&self, i: Nid, a: Nid, b: Nid) -> Result<i32, String> {
        if !self.at_war(a, b) && self.rel.get(a, b).hostile == 0 {
            return Err("They are not fighting".into());
        }
        for x in [a, b] {
            if x == i {
                return Err("You are one of the sides".into());
            }
            if self.rel.band(i, x) < Band::Neutral {
                return Err(format!("{} does not accept you as neutral", self.name(x)));
            }
        }
        let mut p = 38 + self.md(i).broker_bonus;
        for x in [a, b] {
            let l = &self.n(x).leader;
            p += l.caution - l.pride + (self.rel.s(i, x) as i32) / 5 + self.damage(x) / 5 + l.patience / 2;
        }
        Ok(p.clamp(5, 92))
    }

    // ---------------------------------------------------------------- bases for rent
    pub fn port_of(&self, i: Nid) -> Option<Bid> {
        self.bases_of(i)
            .find(|(_, b)| b.kind == BaseKind::Port && !b.gone)
            .or_else(|| self.bases_of(i).find(|(_, b)| b.kind == BaseKind::Air && !b.gone))
            .map(|x| x.0)
    }
    pub fn lease(&mut self, host: Nid, tenant: Nid, base: Option<Bid>, fee: i32, days: i64, secret: bool) {
        let Some(base) = base else { return };
        if let Some(l) = self.leases.iter_mut().find(|l| l.on && l.host == host && l.tenant == tenant && l.base == base)
        {
            l.until = l.until.max(self.now + days * DAY);
            return;
        }
        self.leases.push(Lease { host, tenant, base, fee, until: self.now + days * DAY, secret, on: true });
        self.nm(host).leases_let += 1;
        self.act(host, tenant, EK::LeaseGood, NONE);
        let bn = self.bases[base as usize].name.clone();
        let p = self.bases[base as usize].pos;
        let (a, b) = (self.the(host), self.the(tenant));
        self.log(
            "lease",
            format!("{a} leases {bn} to {b}{}", if secret { ", in secret" } else { "" }),
            Some(p),
            secret,
            host,
            tenant,
        );
        self.alert(tenant, "blue", "Lease", format!("{bn} is open to your forces"), Some(p), host, false);
        // two rivals in one harbour is a story waiting to happen
        if self.md(host).double_lease_safe == 0 {
            let others: Vec<Nid> =
                self.leases.iter().filter(|l| l.on && l.base == base && l.tenant != tenant).map(|l| l.tenant).collect();
            for o in others {
                if self.rel.band(o, tenant) <= Band::Rival && (!secret || self.rng.pct(45)) {
                    self.act(host, o, EK::DoubleLease, tenant);
                    self.alert(
                        o,
                        "orange",
                        "Lease",
                        format!("{a} has rented {bn} to {b} as well"),
                        Some(p),
                        host,
                        true,
                    );
                    self.alert(
                        host,
                        "orange",
                        "Lease",
                        format!("{} knows you rented {bn} twice", self.name(o)),
                        Some(p),
                        o,
                        true,
                    );
                }
            }
        }
    }
    pub fn end_lease(&mut self, k: usize, intern: bool) {
        let (host, tenant, base) = {
            let l = &mut self.leases[k];
            if !l.on {
                return;
            }
            l.on = false;
            (l.host, l.tenant, l.base)
        };
        let bn = self.bases[base as usize].name.clone();
        let p = self.bases[base as usize].pos;
        let mut held = vec![];
        for u in 0..self.units.len() {
            let x = &mut self.units[u];
            if x.owner == tenant && x.home == base {
                if x.at == Some(base) && x.alive() {
                    if intern {
                        x.st = St::Interned;
                        held.push(u as Uid);
                    }
                }
            }
        }
        let us: Vec<Uid> = self
            .units_of(tenant)
            .filter(|(_, x)| x.home == base && !held.contains(&0) && x.st != St::Interned)
            .map(|x| x.0)
            .collect();
        for u in us {
            let (c, pos, out) = {
                let x = &self.units[u as usize];
                (x.class, x.pos, x.at.is_none())
            };
            if let Some(b) = self.best_base(tenant, c, pos) {
                self.units[u as usize].home = b;
                if out {
                    if self.units[u as usize].task == Task::Return {
                        self.go_home(u);
                    }
                } else {
                    self.go_home_from(u);
                }
            }
        }
        let (a, b) = (self.the(host), self.the(tenant));
        if !held.is_empty() {
            self.act(host, tenant, EK::Interned, NONE);
            let what = if held.len() == 1 {
                format!("One {} interned", self.units[held[0] as usize].class.name().to_lowercase())
            } else {
                format!("{} units interned", held.len())
            };
            self.alert(
                tenant,
                "orange",
                self.name(host).to_string().as_str(),
                format!("Port lease ended. {what}"),
                Some(p),
                host,
                true,
            );
            self.log(
                "intern",
                format!(
                    "{a} interns {} of {b} in {bn}",
                    if held.len() == 1 { "a unit".into() } else { format!("{} units", held.len()) }
                ),
                Some(p),
                false,
                host,
                tenant,
            );
        } else {
            self.alert(
                tenant,
                "orange",
                self.name(host).to_string().as_str(),
                format!("The lease on {bn} is over"),
                Some(p),
                host,
                false,
            );
        }
    }
    fn go_home_from(&mut self, u: Uid) {
        let x = &mut self.units[u as usize];
        if x.at.is_some() && x.usable() {
            x.at = None;
            x.launched = self.now;
            self.go_home(u);
        }
    }
    pub fn release_units(&mut self, host: Nid, owner: Nid) {
        let mut n = 0;
        for u in 0..self.units.len() {
            if self.units[u].owner == owner
                && self.units[u].st == St::Interned
                && self.bases[self.units[u].home as usize].nation == host
            {
                self.units[u].st = St::Ready;
                n += 1;
                let c = self.units[u].class;
                let pos = self.units[u].pos;
                let h = self.units[u].home;
                if !self.can_use(owner, h) {
                    if let Some(b) = self.best_base(owner, c, pos) {
                        self.units[u].home = b;
                        self.go_home_from(u as Uid);
                    }
                }
            }
        }
        if n > 0 {
            self.act(host, owner, EK::Released, NONE);
            let a = self.the(host);
            self.alert(owner, "blue", "Released", format!("{a} has let your forces go"), None, host, true);
            let b = self.the(owner);
            self.log("intern", format!("{a} releases {n} of {b}'s units"), None, false, host, owner);
        }
    }
    pub fn interned(&self, host: Nid, owner: Nid) -> usize {
        self.units
            .iter()
            .filter(|u| u.owner == owner && u.st == St::Interned && self.bases[u.home as usize].nation == host)
            .count()
    }

    // ---------------------------------------------------------------- lies
    /// chance of being found out, shown before you commit
    pub fn lie_risk(&self, i: Nid, kind: &str) -> i32 {
        if self.md(i).never_suspected > 0 {
            return 3;
        }
        (match kind {
            "false_flag" => 34,
            "decoy" => 14,
            "doctor" => 22,
            _ => 25,
        } + self.n(i).lies as i32 * 7)
            .min(85)
    }
    pub fn caught(&mut self, i: Nid, by: Nid, gained: i32, what: &str) {
        let pts = Fx::int(-(gained * 3).max(18) as i64);
        self.entry(i, by, EK::Exposed, i, NONE, pts);
        self.ripple(i, by, EK::Exposed, pts, false);
        self.nm(i).promises_broken += 1;
        let (a, b) = (self.the(i), self.the(by));
        self.alert(
            i,
            "red",
            "Exposed",
            format!("{b} has found out: {what}. The entry never fades"),
            Some(self.capital(by)),
            by,
            true,
        );
        self.alert(by, "orange", "Exposed", format!("{a} lied to you: {what}"), Some(self.capital(i)), i, true);
        self.log("exposed", format!("{b} catches {a}: {what}"), Some(self.capital(by)), false, i, by);
    }
    pub fn false_flag(&mut self, i: Nid, v: Nid, blame: Nid) -> Result<(), String> {
        if v == i || blame == i || v == blame {
            return Err("Pick a victim and somebody else to blame".into());
        }
        self.spend(i, 40, 8)?;
        let risk = self.lie_risk(i, "false_flag");
        self.nm(i).lies += 1;
        let p = self.capital(v);
        self.act(blame, v, EK::Cable, NONE);
        let (a, b, c) = (self.the(i), self.the(v), self.the(blame));
        self.log("cable", format!("{a} cuts a cable off {b} to make it blame {c}"), Some(p), true, i, v);
        self.tension_add(9);
        let wet = self.bases_of(v).any(|(_, x)| x.kind == BaseKind::Port && x.nation == v);
        self.news(
            "orange",
            if wet { "Cable cut" } else { "Pipeline blown" },
            if wet {
                format!("An undersea cable off {b} is cut. {b} blames {c}")
            } else {
                format!("A gas pipeline into {b} is blown up. {b} blames {c}")
            },
            Some(p),
            &[v, blame],
            10,
        );
        if self.human(v) {
            self.ask(v, PK::Cable, blame, blame, 0, 16, Some(p), i);
        } else if self.human(blame) {
            self.alert(blame, "red", "Accused", format!("{b} says you cut its cable"), Some(p), v, true);
        }
        // the evidence builds slowly and can surface days later
        if self.rng.pct(risk) {
            let t = self.now + self.rng.range(20, 96) as i64 * HOUR;
            self.dir.exposures.push((t, i, v, blame));
        }
        Ok(())
    }

    // ---------------------------------------------------------------- the UN
    pub fn motion(&mut self, by: Nid, a: Nid, b: Nid) -> Result<(), String> {
        if !self.at_war(a, b) {
            return Err("They are not fighting".into());
        }
        if !self.motions.is_empty() {
            return Err("The Assembly is already voting".into());
        }
        self.last_motion = self.now;
        let id = self.fresh();
        let mut votes = BTreeMap::new();
        for o in 0..self.count() {
            if self.human(o) {
                continue;
            }
            let l = self.n(o).leader.clone();
            let k = (self.rel.s(o, a) + self.rel.s(o, b)) as i32;
            let win = (self.rel.s(o, a) - self.rel.s(o, b)).abs() as i32;
            let v = 14 + l.caution * 3 + k / 5 + self.rel.s(o, by) as i32 / 4 - win / 5 + self.rng.range(-16, 16)
                - if o == a || o == b { l.pride * 4 } else { 0 };
            if v.abs() > 4 {
                votes.insert(o, v > 0);
            }
        }
        votes.insert(by, true);
        self.nm(by).votes_cast += 1;
        let until = self.now + 3 * HOUR;
        self.motions.push(Motion { id, a, b, by, until, votes });
        let (x, y, z) = (self.the(by), self.the(a), self.the(b));
        let c = self.capital(a);
        for h in self.humans() {
            if h != by {
                self.ask(h, PK::Vote, a, b, id as i32, 3, Some(c), by);
            }
        }
        self.log("vote", format!("{x} calls a UN vote to freeze the war between {y} and {z}"), Some(c), false, by, a);
        Ok(())
    }
    pub fn motions_step(&mut self) {
        let due: Vec<Motion> = self.motions.iter().filter(|m| self.now >= m.until).cloned().collect();
        self.motions.retain(|m| self.now < m.until);
        for m in due {
            let yes = m.votes.values().filter(|v| **v).count() as i32
                + if self.md(m.by).vote_swing > 0 { self.md(m.by).vote_swing } else { 0 };
            let no = m.votes.values().filter(|v| !**v).count() as i32;
            let (x, y) = (self.the(m.a), self.the(m.b));
            let pass = yes > no;
            let c = self.capital(m.a);
            for h in self.humans() {
                self.alert(
                    h,
                    if pass { "blue" } else { "grey" },
                    "UN Assembly",
                    format!(
                        "{yes} to {no}. {}",
                        if pass {
                            format!("The war between {x} and {y} is frozen for six hours")
                        } else {
                            format!("The war between {x} and {y} goes on")
                        }
                    ),
                    Some(c),
                    m.a,
                    false,
                );
            }
            if pass {
                let t = self.now + 6 * HOUR;
                let p = self.rel.get_mut(m.a, m.b);
                p.truce_until = p.truce_until.max(t);
                self.entry(m.by, m.a, EK::VotedFor, m.by, NONE, Fx::int(3));
                self.entry(m.by, m.b, EK::VotedFor, m.by, NONE, Fx::int(3));
            }
            self.log("vote", format!("UN vote on {x} and {y}: {yes} to {no}"), Some(c), false, m.by, m.a);
        }
    }

    // ---------------------------------------------------------------- questions put to a player
    pub fn ask(
        &mut self,
        to: Nid,
        k: PK,
        from: Nid,
        other: Nid,
        amt: i32,
        hours: i64,
        loc: Option<V3>,
        truth: Nid,
    ) -> u32 {
        let id = self.fresh();
        let t0 = self.now;
        self.prompts.push(Prompt {
            id,
            to,
            k,
            from,
            other,
            amt,
            units: vec![],
            t0,
            until: t0 + hours * HOUR,
            loc,
            deal: None,
            truth,
        });
        id
    }
    pub fn answer(&mut self, h: Nid, id: u32, opt: i32) -> Result<(), String> {
        let i = self.prompts.iter().position(|p| p.id == id && p.to == h).ok_or("That moment has passed")?;
        let p = self.prompts[i].clone();
        // costs are checked before the question is taken off the table
        self.settle(&p, opt)?;
        self.orders_seen.insert(match p.k {
            PK::Cable => "answer_cable",
            PK::Bombers => "answer_bombers",
            PK::Pilot => "answer_pilot",
            PK::Ultimatum => "answer_ultimatum",
            _ => "answer_other",
        });
        self.prompts.retain(|q| q.id != id);
        self.hear_back(&p, opt);
        Ok(())
    }
    /// While a player is away their staff answer after an hour. They are polite, they pay small bills, and they never start a fight.
    fn staff(&mut self) {
        let due: Vec<Prompt> = self
            .prompts
            .iter()
            .filter(|p| self.n(p.to).away && self.now >= p.t0 + HOUR.min((p.until - p.t0) / 2))
            .cloned()
            .collect();
        for p in due {
            let friend = self.rel.s(p.to, p.from) >= 25;
            let rich = self.n(p.to).budget >= Fx::int(p.amt as i64 * 3);
            let opts: &[i32] = match p.k {
                PK::Aid if friend && rich => &[0],
                PK::Aid => &[1],
                PK::Drill | PK::Shelter if friend => &[0, 1],
                PK::Truce | PK::Spy | PK::Collision | PK::Fishing | PK::Vote => &[0],
                PK::Cable => &[1, 2],
                PK::Pilot => &[0, 1, 2],
                PK::Bombers => &[0, 1],
                PK::Tanker | PK::Crew | PK::LeaseBid => &[2],
                _ => &[1],
            };
            for o in opts.iter().chain([&-1]) {
                if self.settle(&p, *o).is_ok() {
                    self.prompts.retain(|q| q.id != p.id);
                    self.hear_back(&p, *o);
                    break;
                }
            }
        }
    }
    /// A losing nuclear power offers to end the world unless somebody helps. Once, and everybody hears it.
    pub fn losing(&self, i: Nid) -> bool {
        self.n(i).exile || self.damage(i) >= 25
    }
    pub fn brink(&mut self, i: Nid) -> Result<(), String> {
        if self.packages(i) <= 0 {
            return Err("Nobody fears an empty hand".into());
        }
        if self.n(i).brink != 0 {
            return Err("You can only say it once".into());
        }
        if !self.losing(i) {
            return Err("You are not losing badly enough to be believed".into());
        }
        self.spend(i, 0, 10)?;
        let (me, cap, now) = (self.the(i), self.capital(i), self.now);
        {
            let n = self.nm(i);
            n.brink = now + DAY;
            n.helped = false;
        }
        self.tension_add(22);
        if self.human(i) {
            self.hold_clock(Mode::Crisis, 12_000, i, "The Midnight threat");
        }
        self.log("brink", format!("{me} offers to end the world unless somebody helps"), Some(cap), false, i, NONE);
        for h in self.humans() {
            if h != i {
                self.alert(
                    h,
                    "red",
                    "The Midnight threat",
                    format!("{me} will end the world within a day unless somebody helps"),
                    Some(cap),
                    i,
                    true,
                );
                let a = (self.cfg().budget_day[self.tier(h) as usize - 1] / 2).max(10);
                self.ask(h, PK::Aid, i, NONE, a, 23, Some(cap), NONE);
            }
        }
        let mut k = 0;
        for o in 0..self.count() {
            if o == i || self.human(o) || self.n(o).exile || self.tier(o) > 3 {
                continue;
            }
            self.act_x(i, o, EK::Threat, NONE, Fx::ratio(1, 2));
            if k >= 4 {
                continue;
            }
            let l = self.n(o).leader.clone();
            let s = self.rel.s(o, i) as i32;
            let war = self.at_war(o, i);
            let p = 4 + l.caution * 4 + s / 5 - l.pride * 3
                + if self.nuclear(o) { 0 } else { 6 }
                + if war { 10 } else { 0 };
            if !self.rng.pct(p.clamp(1, 80)) {
                continue;
            }
            k += 1;
            if war {
                self.truce(o, i, NONE);
                self.nm(i).helped = true;
            } else {
                let a = (self.cfg().budget_day[self.tier(o) as usize - 1] / 2)
                    .max(10)
                    .min(self.n(o).budget.floor().max(0) as i32);
                if a > 0 && self.spend(o, a, 0).is_ok() {
                    self.gain(i, a, 0);
                    self.act(o, i, EK::AidGiven, NONE);
                    let on = self.the(o);
                    self.alert(
                        i,
                        "blue",
                        "Aid",
                        format!("{on} sends {a} Budget and asks you to put the key away"),
                        Some(self.capital(o)),
                        o,
                        false,
                    );
                    self.log("aid", format!("{on} pays {me} to stand down"), Some(self.capital(o)), false, o, i);
                }
            }
        }
        Ok(())
    }
    /// the day is up
    pub fn brinks(&mut self) {
        for i in 0..self.count() {
            let n = self.n(i);
            if n.brink <= 0 || self.now < n.brink {
                continue;
            }
            let ok = n.helped;
            let (me, cap) = (self.the(i), self.capital(i));
            self.nm(i).brink = -1;
            if ok {
                self.tension_add(-14);
                self.alert(
                    i,
                    "blue",
                    "The Midnight threat",
                    "Somebody came. The threat is withdrawn".into(),
                    None,
                    NONE,
                    true,
                );
                self.log("brink", format!("{me} puts the key away"), Some(cap), false, i, NONE);
            } else {
                let t = &mut self.nm(i).threats;
                t.0 += 2;
                t.1 += 2;
                self.gain(i, 0, -15);
                self.alert(
                    i,
                    "red",
                    "The Midnight threat",
                    "Nobody came, and the world is still here. Nobody will believe the next one".into(),
                    None,
                    NONE,
                    true,
                );
                for h in self.humans() {
                    if h != i {
                        self.alert(
                            h,
                            "grey",
                            "The Midnight threat",
                            format!("The day is up. {me} did nothing"),
                            Some(cap),
                            i,
                            false,
                        );
                    }
                }
                self.log("brink", format!("{me} did not mean it"), Some(cap), false, i, NONE);
            }
        }
    }
    pub fn expire(&mut self) {
        if self.nations.iter().any(|n| n.away) {
            self.staff();
        }
        let due: Vec<Prompt> = self.prompts.iter().filter(|p| self.now >= p.until).cloned().collect();
        self.prompts.retain(|p| self.now < p.until);
        for p in due {
            let _ = self.settle(&p, -1);
            self.hear_back(&p, -1);
        }
    }
    /// the player who asked another player learns the answer
    fn hear_back(&mut self, p: &Prompt, opt: i32) {
        if !self.human(p.from) {
            return;
        }
        let a = self.the(p.to);
        let yes = opt == 0;
        let (title, text) = match p.k {
            PK::Drill => (
                "Exercise",
                if yes { format!("{a} will train with you") } else { format!("{a} found a reason not to come") },
            ),
            PK::Treaty => (
                "Treaty",
                if yes {
                    format!("{a} signs. An attack on one is an attack on both")
                } else {
                    format!("{a} will not sign")
                },
            ),
            PK::LeaseBid => (
                "Port",
                if yes || opt == 1 { format!("{a} rents you a port") } else { format!("{a} will not rent you a port") },
            ),
            PK::Ultimatum => (
                "Ultimatum",
                match opt {
                    0 => format!("{a} gives way"),
                    2 => format!("{a} threatens you back"),
                    _ => format!("{a} ignores your ultimatum"),
                },
            ),
            PK::CallToArms => (
                "Ally",
                if yes { format!("{a} has answered your call") } else { format!("{a} will not fight for you") },
            ),
            PK::Truce if !yes => ("Hotline", format!("{a} will not stop yet")),
            _ => return,
        };
        let c = Some(self.capital(p.to));
        self.alert(p.from, if yes { "blue" } else { "orange" }, title, text, c, p.to, p.k == PK::CallToArms);
    }

    /// opt -1 means nobody answered
    pub fn settle(&mut self, p: &Prompt, opt: i32) -> Result<(), String> {
        let (h, f, o) = (p.to, p.from, p.other);
        let fname = if f == NONE { String::new() } else { self.the(f) };
        match (p.k, opt) {
            (PK::Aid, 0) => {
                self.spend(h, p.amt, 0)?;
                self.gain(f, p.amt, 0);
                let x = self.aid_x(f, p.amt);
                self.act_x(h, f, EK::AidGiven, NONE, x);
            }
            (PK::Aid, 1) => self.act(h, f, EK::AidRefused, NONE),
            (PK::Aid, _) => self.act(h, f, EK::AidIgnored, NONE),
            (PK::Drill, 0) => {
                self.spend(h, 8, 0)?;
                self.act(f, h, EK::Drill, NONE);
            }
            (PK::Drill, _) => self.act(h, f, EK::DrillRefused, NONE),
            (PK::RadarAsk, 0) => {
                if !self.n(h).radar_to.contains(&f) {
                    self.nm(h).radar_to.push(f);
                }
                self.act(h, f, EK::RadarShared, NONE);
            }
            (PK::RadarAsk, _) => self.entry(h, f, EK::RadarOff, h, NONE, Fx::int(-2)),
            (PK::CallToArms, 0) => {
                let now = self.now;
                {
                    let q = self.rel.get_mut(h, o);
                    q.hostile = q.hostile.max(3);
                    if q.aggressor == NONE {
                        q.aggressor = o;
                    }
                    q.truce_until = 0;
                    q.last_shot = now;
                }
                self.act(h, f, EK::AnsweredCall, NONE);
                let n = self.nm(h);
                n.step = n.step.max(3);
                n.target = o;
                n.strikes_left = n.strikes_left.max(1);
                let on = self.the(o);
                self.log(
                    "call",
                    format!("{} stands with {fname} against {on}", self.the(h)),
                    Some(self.capital(h)),
                    false,
                    h,
                    f,
                );
            }
            (PK::CallToArms, x) => {
                if x == 1 && self.md(h).refuse_free == 0 {
                    self.spend(h, 0, 15)?;
                }
                self.act(h, f, EK::RefusedCall, o);
                self.nm(h).promises_broken += 1;
                let q = self.rel.score(h, f);
                if q < Fx::int(40) {
                    self.rel.get_mut(h, f).treaty = 0;
                }
            }
            (PK::Truce, 0) => self.truce(h, f, NONE),
            (PK::Truce, 1) => {
                if self.rng.pct(35 + self.n(f).leader.caution * 4 + self.damage(f) / 3) {
                    let x = Fx::int(40).min(self.n(f).budget.max(ZERO));
                    self.nm(f).budget -= x;
                    self.nm(h).budget += x;
                    self.truce(h, f, NONE);
                } else {
                    self.alert(h, "orange", "Hotline", format!("{fname} will not pay for a ceasefire"), None, f, false);
                }
            }
            (PK::Truce, _) => {}
            (PK::Cable, 0) => {
                let right = p.truth == o;
                self.act(h, o, EK::Accused, NONE);
                self.act(o, h, EK::Cable, NONE);
                if right {
                    self.gain(h, 0, 6);
                    self.log(
                        "cable",
                        format!("{} accuses {} and is right", self.the(h), self.the(o)),
                        p.loc,
                        true,
                        h,
                        o,
                    );
                } else {
                    self.log(
                        "cable",
                        format!("{} accuses {}. It was {}", self.the(h), self.the(o), self.the(p.truth)),
                        p.loc,
                        true,
                        h,
                        p.truth,
                    );
                }
            }
            (PK::Cable, 1) => {
                self.spend(h, 20, 0)?;
                let t = self.now + 20 * HOUR;
                self.dir.inquiries.push((t, h, p.truth, o));
            }
            (PK::Cable, _) => {
                self.gain(h, 0, -3);
            }
            (PK::Pilot, 0) => {
                self.spend(h, p.amt, 0)?;
                self.gain(f, p.amt, 0);
                self.entry(h, f, EK::PilotFreed, f, NONE, Fx::int(8));
                self.alert(h, "blue", "Pilot home", "Nobody will ever say what it cost".into(), p.loc, f, false);
            }
            (PK::Pilot, 1) => {
                self.spend(h, 0, 5)?;
                if self.rng.pct(30 + self.n(f).leader.caution * 5 - self.n(f).leader.pride * 2) {
                    self.entry(h, f, EK::PilotFreed, f, NONE, Fx::int(5));
                    self.gain(h, 0, 8);
                    self.alert(h, "blue", "Pilot home", format!("{fname} gives way"), p.loc, f, false);
                } else {
                    self.act(f, h, EK::Pilot, NONE);
                    self.alert(h, "orange", "Pilot", format!("{fname} puts your pilot on television"), p.loc, f, true);
                }
            }
            (PK::Pilot, _) => {
                self.gain(h, 0, -8);
                self.act_x(f, h, EK::Pilot, NONE, Fx::ratio(1, 2));
            }
            (PK::Spy, 0) => {
                self.spend(h, 0, if self.md(h).apology_free > 0 { 0 } else { 3 })?;
                self.act_x(h, f, EK::Spy, NONE, Fx::ratio(2, 5));
            }
            (PK::Spy, 1) => {
                let k = if self.rng.pct(35 + self.n(h).leader.honesty * 2) { Fx::ratio(1, 2) } else { Fx::ratio(3, 2) };
                self.act_x(h, f, EK::Spy, NONE, k);
            }
            (PK::Spy, 2) => {
                self.act(h, f, EK::Spy, NONE);
                self.entry(h, f, EK::Accused, h, NONE, Fx::int(-8));
                self.gain(h, 0, 5);
            }
            (PK::Spy, _) => self.act(h, f, EK::Spy, NONE),
            (PK::Tanker, 0) => {
                let u = self
                    .units_of(h)
                    .find(|(_, u)| u.class == Class::Ship && u.usable())
                    .map(|x| x.0)
                    .ok_or("No ship group is ready")?;
                let l = p.loc.unwrap_or(self.capital(f));
                if let Some(s) = self.geo.sea_near(l) {
                    self.send(u, s, Task::Move(s))?;
                }
                if self.rng.pct(45 + self.n(f).leader.caution * 4) {
                    self.gain(h, 0, 6);
                    self.alert(
                        h,
                        "blue",
                        "Tanker freed",
                        format!("{fname} lets it go before your ships arrive"),
                        p.loc,
                        f,
                        false,
                    );
                    self.entry(h, f, EK::Threat, h, NONE, Fx::int(-5));
                } else {
                    self.act(f, h, EK::Tanker, NONE);
                }
            }
            (PK::Tanker, 1) => {
                self.act(f, h, EK::Tanker, NONE);
                self.sanction(h, f);
            }
            (PK::Tanker, 2) => {
                self.spend(h, p.amt, 0)?;
                self.gain(f, p.amt, 0);
                self.entry(h, f, EK::Hush, h, NONE, Fx::int(5));
            }
            (PK::Tanker, _) => {
                self.act(f, h, EK::Tanker, NONE);
                self.gain(h, -20.min(self.n(h).budget.floor() as i32), -4);
            }
            (PK::Collision, 0) => self.entry(h, f, EK::Hush, h, NONE, Fx::int(3)),
            (PK::Collision, 1) => {
                self.spend(h, 0, if self.md(h).apology_free > 0 { 0 } else { 3 })?;
                self.apology(h, f);
            }
            (PK::Collision, _) => {
                self.act(h, f, EK::Collision, NONE);
                if opt == 2 {
                    self.gain(h, 0, 4);
                }
            }
            (PK::Crew, 0) => {
                self.spend(h, 10, 0)?;
                self.act(h, f, EK::Rescue, NONE);
                self.nm(f).stability -= 6;
                self.alert(
                    h,
                    "blue",
                    "Rescue",
                    format!("The crew is home. {fname} is not used to owing you something"),
                    p.loc,
                    f,
                    false,
                );
            }
            (PK::Crew, 1) => {
                self.act(h, f, EK::Pilot, NONE);
                *self.nm(h).intel.entry(f).or_insert(0) += 1;
            }
            (PK::Crew, _) => {}
            (PK::Fishing, 0) => {
                self.spend(h, 8, 0)?;
                self.entry(h, f, EK::Hush, h, NONE, Fx::int(5));
            }
            (PK::Fishing, 1) => {
                self.act(h, f, EK::Waters, NONE);
                self.gain(h, 0, 3);
            }
            (PK::Fishing, _) => self.act(f, h, EK::Fishing, NONE),
            (PK::LeaseBid, 0) | (PK::LeaseBid, 1) => {
                let b = self.port_of(h);
                self.lease(h, f, b, p.amt, 10, opt == 1);
            }
            (PK::LeaseBid, _) => {
                self.entry(h, f, EK::AidRefused, h, NONE, Fx::int(-3));
            }
            (PK::Vote, 0) | (PK::Vote, 1) => {
                let yes = opt == 0;
                if let Some(m) = self.motions.iter_mut().find(|m| m.id as i32 == p.amt) {
                    m.votes.insert(h, yes);
                }
                self.nm(h).votes_cast += 1;
                self.entry(
                    h,
                    p.truth,
                    if yes { EK::VotedFor } else { EK::VotedAgainst },
                    h,
                    NONE,
                    Fx::int(if yes { 4 } else { -4 }),
                );
            }
            (PK::Vote, _) => {}
            (PK::Bombers, x) => return self.bombers_choice(p, x),
            (PK::Treaty, 0) => self.sign(h, f),
            (PK::Treaty, _) => self.entry(h, f, EK::DrillRefused, h, NONE, Fx::int(-3)),
            (PK::Ultimatum, 0) => {
                if p.amt == 1 {
                    self.spend(h, 35, 0)?;
                    self.gain(f, 35, 0);
                } else if p.amt == 2 {
                    self.act(h, o, EK::RadarOff, NONE);
                    self.nm(h).radar_to.retain(|x| *x != o);
                } else {
                    let c = self.capital(f);
                    let us: Vec<Uid> = self
                        .units_of(h)
                        .filter(|(_, u)| u.out() && u.pos.within(c, Fx::int(1500)))
                        .map(|x| x.0)
                        .collect();
                    for u in us {
                        self.go_home(u);
                    }
                }
                self.act(h, f, EK::GaveWay, NONE);
                self.nm(f).threats.0 += 1;
                self.gain(h, 0, -6);
            }
            (PK::Ultimatum, x) => {
                self.act(h, f, EK::Defied, NONE);
                if x == 2 {
                    self.spend(h, 0, 4)?;
                    self.act(h, f, EK::Threat, NONE);
                    self.nm(h).threats.0 += 1;
                }
                // a person does not need dice to decide whether they meant it
                if self.human(f) {
                    self.nm(f).threats.0 += 1;
                    return Ok(());
                }
                let l = self.n(f).leader.clone();
                let back = self.rng.pct(
                    38 + l.caution * 5 - l.pride * 4
                        + if x == 2 { 10 } else { 0 }
                        + if self.packages(h) > 0 { 12 } else { 0 },
                );
                self.nm(f).threats.0 += 1;
                if back {
                    self.nm(f).threats.1 += 1;
                    self.gain(h, 0, 8);
                    self.alert(h, "blue", "Bluff", format!("{fname} does nothing. It was a bluff"), None, f, false);
                } else {
                    *self.nm(f).grudge.entry(h).or_insert(0) += 14;
                    self.sanction(f, h);
                }
            }
            (PK::Shelter, 0) => {
                self.spend(h, 15, 0)?;
                self.nm(f).shelter = h;
                self.act(h, f, EK::Shelter, NONE);
            }
            (PK::Shelter, _) => self.entry(h, f, EK::AidRefused, h, NONE, Fx::int(-4)),
            (PK::Loyalty, 0) => {
                self.gain(h, p.amt, 0);
                self.act(f, h, EK::AidGiven, NONE);
                self.entry(h, o, EK::Company, h, f, Fx::int(-9));
            }
            (PK::Loyalty, _) => self.entry(h, f, EK::AidRefused, h, NONE, Fx::int(-3)),
            (PK::Deal, 0) => {
                let d = p.deal.clone().unwrap_or_default();
                self.do_deal(f, h, &d)?;
                let nm = self.the(h);
                self.alert(f, "blue", "Accepted", format!("{nm} accepts your offer"), None, h, false);
            }
            (PK::Deal, _) => {
                let nm = self.the(h);
                self.alert(f, "orange", "Refused", format!("{nm} turns down your offer"), None, h, false);
            }
            (PK::Broker, 0) => {
                self.spend(h, 0, 8)?;
                let pct = self.broker_pct(h, f, o)?;
                if self.rng.pct(pct) {
                    self.truce(f, o, h);
                } else {
                    self.alert(
                        h,
                        "orange",
                        "Talks fail",
                        "Both delegations left by different doors".into(),
                        p.loc,
                        f,
                        false,
                    );
                }
            }
            (PK::Broker, _) => {}
        }
        Ok(())
    }
    /// 0 fly alongside, 1 warn, 2 block, 3 shoot
    fn bombers_choice(&mut self, p: &Prompt, opt: i32) -> Result<(), String> {
        let (h, f) = (p.to, p.from);
        let us: Vec<Uid> = p.units.iter().copied().filter(|u| self.units[*u as usize].out()).collect();
        let Some(&u0) = us.first() else { return Ok(()) };
        let pos = self.units[u0 as usize].pos;
        let l = self.n(f).leader.clone();
        let attack = matches!(self.units[u0 as usize].task, Task::Bomb { .. });
        let fname = self.the(f);
        let fighter = self
            .units_of(h)
            .filter(|(_, u)| {
                u.class == Class::Fighter
                    && (u.usable() || u.out())
                    && self.bases[u.home as usize].pos.within(pos, Fx::int(1300))
            })
            .min_by_key(|(k, u)| (u.pos.chord2(pos), *k))
            .map(|x| x.0);
        if opt == 0 || opt >= 2 {
            let Some(u) = fighter else { return Err("No fighter wing can reach them".into()) };
            if self.units[u as usize].at.is_some() {
                let _ = self.send(u, pos, Task::Shadow(u0));
            } else {
                self.units[u as usize].task = Task::Shadow(u0);
            }
        }
        match opt {
            0 => {
                self.tension_add(-3);
                self.gain(h, 0, 4);
                self.alert(
                    h,
                    "blue",
                    "Air defence",
                    if attack {
                        "Your pilots report open weapon doors".into()
                    } else {
                        "Your pilots report weapon doors closed. They are flying alongside".into()
                    },
                    Some(pos),
                    f,
                    attack,
                );
                self.log(
                    "escort",
                    format!("{} fighters fly alongside bombers of {fname}", self.name(h)),
                    Some(pos),
                    false,
                    h,
                    f,
                );
                if attack {
                    let id = self.ask(h, PK::Bombers, f, NONE, 1, 1, Some(pos), NONE);
                    if let Some(q) = self.prompts.iter_mut().find(|q| q.id == id) {
                        q.units = us;
                    }
                }
            }
            1 => {
                if !attack && self.rng.pct(35 + l.caution * 5) {
                    for u in &us {
                        self.go_home(*u);
                    }
                    self.alert(
                        h,
                        "blue",
                        "Air defence",
                        format!("{fname}'s bombers turn back early"),
                        Some(pos),
                        f,
                        false,
                    );
                } else {
                    self.act_x(h, f, EK::Threat, NONE, Fx::ratio(1, 2));
                    self.alert(
                        h,
                        "orange",
                        "Air defence",
                        "No answer. They are holding course".into(),
                        Some(pos),
                        f,
                        false,
                    );
                    if attack {
                        let id = self.ask(h, PK::Bombers, f, NONE, 0, 1, Some(pos), NONE);
                        if let Some(q) = self.prompts.iter_mut().find(|q| q.id == id) {
                            q.units = us;
                        }
                    }
                }
            }
            2 => {
                if self.rng.pct(9) {
                    self.act(h, f, EK::Collision, NONE);
                    self.act(f, h, EK::Collision, NONE);
                    let u = fighter.unwrap();
                    self.hurt(u, 60, f);
                    self.hurt(u0, 40, h);
                    self.alert(
                        h,
                        "red",
                        "Collision",
                        "Two aircraft touched. Both sides are shouting".into(),
                        Some(pos),
                        f,
                        true,
                    );
                } else if !attack || self.rng.pct(30) {
                    for u in &us {
                        self.go_home(*u);
                    }
                    self.act_x(h, f, EK::Threat, NONE, Fx::ratio(3, 5));
                    self.gain(h, 0, 5);
                    self.alert(h, "blue", "Air defence", "Blocked. They turn for home".into(), Some(pos), f, false);
                } else {
                    self.alert(h, "red", "Air defence", "They broke through".into(), Some(pos), f, true);
                }
            }
            3 => {
                let a = self.the(h);
                for u in &us {
                    if self.rng.pct(78) {
                        self.hurt(*u, 100, h);
                    }
                }
                if !attack {
                    self.struck(h, f, 2);
                    self.alert(
                        h,
                        "red",
                        "Air defence",
                        "Down. Their weapon doors were closed".into(),
                        Some(pos),
                        f,
                        true,
                    );
                    self.log(
                        "shootdown",
                        format!("{a} shoots down bombers of {fname} on an exercise"),
                        Some(pos),
                        false,
                        h,
                        f,
                    );
                } else {
                    self.gain(h, 0, 10);
                    self.alert(
                        h,
                        "blue",
                        "Air defence",
                        "Down. Their weapon doors were open".into(),
                        Some(pos),
                        f,
                        true,
                    );
                    self.struck(f, h, 2);
                    self.log("shootdown", format!("{a} shoots down an attack by {fname}"), Some(pos), false, h, f);
                }
            }
            _ => {}
        }
        Ok(())
    }

    // ---------------------------------------------------------------- the hotline
    pub fn call(&mut self, h: Nid, to: Nid) -> Result<(), String> {
        if to == h || to == NONE {
            return Err("Nobody to call".into());
        }
        if self.calls.get(&h).map_or(false, |c| !c.over && c.with == to) {
            return Ok(());
        }
        if self.human(to) {
            return Err("Players answer offers, not calls. Send one from the offer panel".into());
        }
        let line = voice::greet(self, to, h);
        let adviser = self.adviser(h, to);
        self.nm(h).calls += 1;
        self.calls.insert(
            h,
            Call {
                with: to,
                t0: self.now,
                lines: vec![(false, line)],
                counter: None,
                tries: 0,
                over: false,
                adviser,
                reasons: vec![],
                done: false,
            },
        );
        if self.md(to).quiet_channel == 0 && self.mode == Mode::Calm {
            self.hold_clock(Mode::Crisis, 3_000, h, "On the hotline");
        }
        Ok(())
    }
    pub fn adviser(&self, h: Nid, to: Nid) -> String {
        let l = &self.n(to).leader;
        let lv = self.n(h).intel.get(&to).copied().unwrap_or(0);
        let worst = self
            .rel
            .get(h, to)
            .entries
            .iter()
            .filter(|e| e.pts.0 < 0)
            .min_by_key(|e| e.now(self.now, self.cfg()))
            .map(|e| self.entry_text(e, h, to, h));
        let base = if self.now - l.since < 3 * DAY {
            "New in office. They need a win they can show at home, more than they need you.".to_string()
        } else if l.pride >= 7 {
            "Proud. An apology in public will buy more than Budget.".into()
        } else if l.greed >= 7 {
            "They are counting every coin. Lead with aid.".into()
        } else if l.caution >= 7 {
            "Nervous. They will take a safe deal over a good one.".into()
        } else if l.patience <= 2 {
            "Short fuse. Make one serious offer, not three small ones.".into()
        } else {
            "Hard to read. Keep it simple.".into()
        };
        match worst {
            Some(w) if lv < 2 => format!("{base} They have not forgotten: {}.", w.to_lowercase()),
            _ => base,
        }
    }
    /// A sentence has already been reduced to an intent. The rules answer; the voice only phrases it.
    pub fn say(&mut self, h: Nid, it: Intent, amt: i32, text: &str) -> Result<(), String> {
        let Some(mut c) = self.calls.remove(&h) else { return Err("Nobody is on the line".into()) };
        let a = c.with;
        if c.over {
            self.calls.insert(h, c);
            return Err("They have hung up".into());
        }
        let t: String = text.chars().filter(|x| !x.is_control()).take(220).collect();
        c.lines.push((true, if t.is_empty() { voice::mine(it, amt) } else { t }));
        let ask = |w: Want| Deal { want: vec![w], ..Default::default() };
        let l = self.n(a).leader.clone();
        let offer = |w: &World, mut d: Deal, c: &mut Call| -> String {
            if amt > 0 {
                d.aid = amt;
            }
            let v = w.weigh(a, h, &d);
            c.reasons = v.reasons.clone();
            if v.blocker.is_some() {
                return voice::say(w, a, h, "no");
            }
            if v.pct >= 70 {
                c.counter = Some(d);
                voice::say(w, a, h, "yes_if")
            } else if let Some(k) = w.counter(a, h, &d) {
                let s = voice::terms(w, a, h, &k);
                c.counter = Some(k);
                s
            } else {
                voice::say(w, a, h, "no")
            }
        };
        let reply = match it {
            Intent::Greet | Intent::Praise => voice::say(self, a, h, "warm"),
            Intent::RequestPortAccess => {
                let d = if self.interned(a, h) > 0 {
                    Deal { want: vec![Want::Port, Want::Release], ..Default::default() }
                } else {
                    ask(Want::Port)
                };
                offer(self, d, &mut c)
            }
            Intent::RequestRelease => offer(self, ask(Want::Release), &mut c),
            Intent::RequestCeasefire => offer(self, ask(Want::Truce), &mut c),
            Intent::RequestRadar => offer(self, ask(Want::Radar), &mut c),
            Intent::RequestTreaty => offer(self, ask(Want::Treaty), &mut c),
            Intent::RequestSupport => {
                let t = self.n(h).target;
                if t == NONE || t == a {
                    voice::say(self, a, h, "vague")
                } else {
                    offer(self, ask(Want::Sanction(t)), &mut c)
                }
            }
            Intent::OfferAid => {
                let mut d = c.counter.clone().unwrap_or_default();
                if amt > 0 {
                    d.aid = amt;
                } else {
                    d.aid = d.aid.max(30);
                }
                let v = self.weigh(a, h, &d);
                if v.pct >= 60 {
                    c.counter = Some(d);
                    voice::say(self, a, h, "yes_if")
                } else if let Some(k) = self.counter(a, h, &d) {
                    let s = voice::terms(self, a, h, &k);
                    c.counter = Some(k);
                    s
                } else {
                    voice::say(self, a, h, "no")
                }
            }
            Intent::Apologise => {
                let mut d = c.counter.clone().unwrap_or_default();
                d.apology = true;
                c.counter = Some(d);
                voice::say(self, a, h, "sorry")
            }
            Intent::Threaten => {
                let s = self.threaten(h, a)?;
                if s {
                    voice::say(self, a, h, "scared")
                } else {
                    voice::say(self, a, h, "defiant")
                }
            }
            Intent::AskLaunch => {
                let real = self.salvos.iter().any(|s| s.owner == a && s.real && s.kind != SK::Cruise && s.victim == h);
                if real && l.honesty >= 6 {
                    voice::say(self, a, h, "silence")
                } else {
                    voice::say(self, a, h, "not_ours")
                }
            }
            Intent::AskIntentions => {
                let g = self.n(a).goal.clone();
                if l.honesty >= 6 || self.md(a).no_lies > 0 {
                    voice::frank(self, a, h, &g)
                } else {
                    voice::say(self, a, h, "vague")
                }
            }
            Intent::Accept => match c.counter.clone() {
                Some(d) => match self.do_deal(h, a, &d) {
                    Ok(()) => {
                        c.counter = None;
                        c.done = true;
                        voice::say(self, a, h, "done")
                    }
                    Err(e) => {
                        self.calls.insert(h, c);
                        return Err(e);
                    }
                },
                None => voice::say(self, a, h, "vague"),
            },
            Intent::Refuse => {
                c.counter = None;
                voice::say(self, a, h, "pity")
            }
            Intent::Insult => {
                self.act(h, a, EK::Insult, NONE);
                c.tries += 3;
                voice::say(self, a, h, "defiant")
            }
            Intent::Goodbye => {
                c.over = true;
                voice::say(self, a, h, "bye")
            }
            Intent::Unknown => voice::say(self, a, h, "unclear"),
        };
        c.lines.push((false, reply));
        c.tries += 1;
        if c.tries > 5 + l.patience && !c.over {
            c.lines.push((false, voice::say(self, a, h, "bye")));
            c.over = true;
        }
        if c.lines.len() > 24 {
            let k = c.lines.len() - 24;
            c.lines.drain(..k);
        }
        self.calls.insert(h, c);
        Ok(())
    }
    pub fn offer(&mut self, h: Nid, to: Nid, d: Deal) -> Result<(), String> {
        if !d.sane() {
            return Err("Offer out of range".into());
        }
        if to == h || to == NONE {
            return Err("Nobody to offer it to".into());
        }
        if self.human(to) {
            let id = self.ask(to, PK::Deal, h, NONE, 0, 12, None, NONE);
            if let Some(p) = self.prompts.iter_mut().find(|p| p.id == id) {
                p.deal = Some(d);
            }
            return Ok(());
        }
        if !self.calls.get(&h).map_or(false, |c| c.with == to && !c.over) {
            self.call(h, to)?;
        }
        let v = self.weigh(to, h, &d);
        if let Some(b) = v.blocker {
            return Err(b);
        }
        if self.n(h).budget < Fx::int(d.aid as i64) {
            return Err(format!("Needs {} Budget", d.aid));
        }
        let mut c = self.calls.remove(&h).unwrap();
        c.reasons = v.reasons.clone();
        c.lines.push((true, voice::offer_line(self, &d)));
        let ok = self.rng.pct(v.pct);
        if ok {
            if let Err(e) = self.do_deal(h, to, &d) {
                c.lines.pop();
                self.calls.insert(h, c);
                return Err(e);
            }
            c.counter = None;
            c.done = true;
            c.lines.push((false, voice::say(self, to, h, "done")));
            let n = self.the(to);
            self.alert(h, "blue", "Accepted", format!("{n} accepts your offer"), None, to, false);
        } else {
            c.tries += 2;
            match self.counter(to, h, &d) {
                Some(k) if v.pct > 8 => {
                    c.lines.push((false, voice::terms(self, to, h, &k)));
                    c.counter = Some(k);
                }
                _ => c.lines.push((false, voice::say(self, to, h, "no"))),
            }
            if c.tries > 5 + self.n(to).leader.patience {
                c.lines.push((false, voice::say(self, to, h, "bye")));
                c.over = true;
            }
        }
        self.calls.insert(h, c);
        Ok(())
    }
    /// A threat. True if they give way. Bluff twice and fold twice, and nobody listens to the third.
    pub fn threaten(&mut self, i: Nid, t: Nid) -> Result<bool, String> {
        self.spend(i, 0, 3)?;
        let p = self.threat_pct(i, t);
        self.act(i, t, EK::Threat, NONE);
        self.nm(i).threats.0 += 1;
        self.tension_add(3);
        if self.rng.pct(p) {
            self.entry(i, t, EK::GaveWay, t, NONE, Fx::int(3));
            let us: Vec<Uid> = self
                .units_of(t)
                .filter(|(_, u)| {
                    u.out() && matches!(u.task, Task::Exercise { near, .. } if near == i)
                        || matches!(u.task, Task::Blockade(n) if n == i)
                })
                .map(|x| x.0)
                .collect();
            for u in us {
                self.go_home(u);
            }
            if self.n(t).target == i {
                let _ = self.step_down(t);
            }
            self.gain(i, 0, 7);
            Ok(true)
        } else {
            self.nm(i).threats.1 += 1;
            *self.nm(t).grudge.entry(i).or_insert(0) += self.n(t).leader.pride;
            Ok(false)
        }
    }
    pub fn threat_pct(&self, i: Nid, t: Nid) -> i32 {
        let (made, folded) = self.n(i).threats;
        let l = &self.n(t).leader;
        let cred = if made == 0 {
            50
        } else {
            62 - 26 * folded as i32 / (made as i32).max(1) - if folded >= 2 { 24 } else { 0 }
        };
        let pow = |x: Nid| self.units_of(x).filter(|(_, u)| u.alive()).count() as i32 + self.packages(x) * 3;
        let r = (pow(i) * 20 / (pow(t) + 1)).min(40);
        (cred / 2 + r / 2 + self.n(i).step as i32 * 6 + l.caution * 3 - l.pride * 4).clamp(3, 88)
    }
    pub fn entry_text(&self, e: &Entry, a: Nid, b: Nid, viewer: Nid) -> String {
        let nm = |i: Nid, cap: bool| -> String {
            if i == viewer {
                if cap {
                    "You".into()
                } else {
                    "you".into()
                }
            } else if i == NONE {
                "Somebody".into()
            } else {
                let s = self.the(i);
                if cap {
                    let mut c = s.chars();
                    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
                } else {
                    s
                }
            }
        };
        let other = if e.by == a { b } else { a };
        let t = e.k.text();
        let t = t
            .replace("{S}'s", &(if e.by == viewer { "your".to_string() } else { format!("{}'s", nm(e.by, false)) }))
            .replace("{O}'s", &(if other == viewer { "your".to_string() } else { format!("{}'s", nm(other, false)) }));
        let t = if t.starts_with("{S}") { t.replacen("{S}", &nm(e.by, true), 1) } else { t };
        let t = t.replace("You was", "You were").replace("You is", "You are").replace("You keeps", "You keep");
        let mut s = t
            .replace("{S}", &nm(e.by, false))
            .replace("{O}", &nm(other, false))
            .replace("{A}", &nm(e.about, false))
            .replace("New government of you", "Your new government");
        if e.n > 1 {
            s += &format!(", {} times", e.n);
        }
        let mut c = s.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    }
}
