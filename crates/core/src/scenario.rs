//! Hand-made crises. Data only: a closed list of things that can happen and conditions that can hold. No scripts.
use crate::fx::*;
use crate::geo::*;
use crate::pack::*;
use crate::relations::*;
use crate::world::*;
use serde::{Deserialize, Serialize};

fn yes() -> bool {
    true
}
fn day() -> i64 {
    24
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub id: String,
    pub title: String,
    /// tutorial, crisis or weekly
    pub kind: String,
    pub nation: String,
    pub minutes: u32,
    pub blurb: String,
    #[serde(default)]
    pub brief: Vec<String>,
    #[serde(default)]
    pub seed: u64,
    /// game hours before time runs out
    pub hours: i64,
    #[serde(default)]
    pub director: bool,
    #[serde(default = "yes")]
    pub ai: bool,
    #[serde(default)]
    pub look: Option<[f64; 2]>,
    #[serde(default)]
    pub start: Vec<Do>,
    #[serde(default)]
    pub steps: Vec<Step>,
    #[serde(default)]
    pub events: Vec<Event>,
    pub win: Cond,
    #[serde(default)]
    pub win_text: String,
    #[serde(default)]
    pub lose: Option<Cond>,
    #[serde(default)]
    pub lose_text: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub text: String,
    #[serde(default)]
    pub hint: String,
    #[serde(default)]
    pub look: Option<[f64; 2]>,
    #[serde(default)]
    pub show: Option<String>,
    pub done: Cond,
    #[serde(default)]
    pub then: Vec<Do>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    #[serde(default)]
    pub at_min: i64,
    #[serde(default)]
    pub when: Option<Cond>,
    #[serde(rename = "do")]
    pub run: Vec<Do>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Do {
    Score {
        between: [String; 2],
        score: i32,
    },
    Treaty {
        between: [String; 2],
    },
    War {
        by: String,
        on: String,
    },
    Truce {
        between: [String; 2],
        hours: i64,
    },
    Budget {
        nation: String,
        amount: i32,
    },
    Will {
        nation: String,
        amount: i32,
    },
    Alert {
        title: String,
        text: String,
        #[serde(default)]
        tone: Option<String>,
        #[serde(default)]
        look: Option<[f64; 2]>,
        #[serde(default)]
        nation: Option<String>,
    },
    Ask {
        kind: PK,
        from: String,
        #[serde(default)]
        other: Option<String>,
        #[serde(default)]
        amount: i32,
        #[serde(default = "day")]
        hours: i64,
        #[serde(default)]
        truth: Option<String>,
        #[serde(default)]
        look: Option<[f64; 2]>,
    },
    Pivot {
        nation: String,
        partner: String,
        #[serde(default)]
        why: Option<String>,
    },
    Flip {
        nation: String,
        partner: String,
    },
    /// put one of a country's own units somewhere
    Place {
        nation: String,
        class: Class,
        no: u8,
        at: [f64; 2],
        #[serde(default)]
        to: Option<[f64; 2]>,
        #[serde(default)]
        knots: Option<u8>,
        #[serde(default)]
        deep: Option<bool>,
    },
    Intern {
        nation: String,
        class: Class,
        no: u8,
        host: String,
    },
    Lease {
        host: String,
        tenant: String,
        fee: i32,
        hours: i64,
        #[serde(default)]
        secret: bool,
    },
    Bombers {
        from: String,
        at: String,
    },
    Alarm {
        at: String,
        suspect: String,
    },
    Blockade {
        by: String,
        of: String,
    },
    Calm {
        nation: String,
    },
    Leader {
        nation: String,
        caution: i32,
        loyalty: i32,
        greed: i32,
        pride: i32,
        honesty: i32,
        patience: i32,
    },
    Grudge {
        nation: String,
        against: String,
        points: i32,
    },
    Storm {
        at: [f64; 2],
        km: i64,
        hours: i64,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Cond {
    Ordered(String),
    AtLeast {
        between: [String; 2],
        score: i64,
    },
    AtMost {
        between: [String; 2],
        score: i64,
    },
    Leased {
        host: String,
        tenant: String,
    },
    Contact {
        confidence: i64,
    },
    Interned {
        nation: String,
        at_most: usize,
    },
    Blockaded {
        nation: String,
        by: String,
    },
    AtWar {
        between: [String; 2],
    },
    /// no question of this kind is waiting
    Settled(PK),
    After {
        minutes: i64,
    },
    /// hours since the crisis began
    Clock {
        hours: i64,
    },
    Nuked,
    BudgetOver(i64),
    Fired {
        nation: String,
    },
    Won,
    All(Vec<Cond>),
    Any(Vec<Cond>),
    Not(Box<Cond>),
}
#[derive(Clone, Debug)]
pub struct Run {
    pub def: Scenario,
    pub step: usize,
    pub step_t: i64,
    pub fired: Vec<bool>,
    pub won: Option<bool>,
    pub peak: i32,
    pub nation: Nid,
}

impl Do {
    fn ids(&self) -> Vec<&String> {
        match self {
            Do::Score { between, .. } | Do::Treaty { between } | Do::Truce { between, .. } => between.iter().collect(),
            Do::War { by, on } => vec![by, on],
            Do::Budget { nation, .. }
            | Do::Will { nation, .. }
            | Do::Place { nation, .. }
            | Do::Calm { nation }
            | Do::Leader { nation, .. } => vec![nation],
            Do::Alert { nation, .. } => nation.iter().collect(),
            Do::Ask { from, other, truth, .. } => {
                std::iter::once(from).chain(other.iter()).chain(truth.iter()).collect()
            }
            Do::Pivot { nation, partner, .. } | Do::Flip { nation, partner } => vec![nation, partner],
            Do::Intern { nation, host, .. } => vec![nation, host],
            Do::Lease { host, tenant, .. } => vec![host, tenant],
            Do::Bombers { from, at } => vec![from, at],
            Do::Alarm { at, suspect } => vec![at, suspect],
            Do::Blockade { by, of } => vec![by, of],
            Do::Grudge { nation, against, .. } => vec![nation, against],
            Do::Storm { .. } => vec![],
        }
    }
}
impl Scenario {
    pub fn validate(&self, p: &Pack, e: &mut Vec<String>) {
        let known = |i: &String| p.nations.iter().any(|n| &n.id == i);
        if !known(&self.nation) {
            e.push(format!("scenario {}: unknown nation {}", self.id, self.nation));
        }
        for d in self
            .start
            .iter()
            .chain(self.steps.iter().flat_map(|s| s.then.iter()))
            .chain(self.events.iter().flat_map(|s| s.run.iter()))
        {
            for i in d.ids() {
                if !known(i) {
                    e.push(format!("scenario {}: unknown nation {i}", self.id));
                }
            }
            if let Do::Place { nation, class, no, .. } | Do::Intern { nation, class, no, .. } = d {
                if let Some(n) = p.nations.iter().find(|n| &n.id == nation) {
                    if *no == 0 || *no > n.forces.arr()[*class as usize] {
                        e.push(format!("scenario {}: {nation} has no {class:?} {no}", self.id));
                    }
                }
            }
        }
        if self.hours < 1 || self.hours > 24 * 14 {
            e.push(format!("scenario {}: hours out of range", self.id));
        }
    }
}
pub fn start(w: &mut World, id: &str) -> Result<(), String> {
    let def = w.pack.scenarios.iter().find(|s| s.id == id).cloned().ok_or("No such crisis")?;
    let nation = w.find(&def.nation).ok_or("No such country")?;
    w.end = def.hours * HOUR;
    w.dir.off = !def.director;
    w.no_ai = !def.ai;
    w.dir.pivots.clear();
    w.nm(nation).agendas.clear();
    if !def.director {
        w.dir.crises.clear();
    }
    let acts = def.start.clone();
    let n = def.events.len();
    w.script = Some(Run { def, step: 0, step_t: 0, fired: vec![false; n], won: None, peak: 0, nation });
    for d in &acts {
        run(w, d);
    }
    // the opening is a situation, not news
    w.alerts.retain(|a| a.big);
    w.rel.pending.clear();
    w.nations.iter_mut().for_each(|n| n.last_ask = 0);
    Ok(())
}
fn at(p: [f64; 2]) -> V3 {
    V3::deg(p[0], p[1])
}
fn run(w: &mut World, d: &Do) {
    let me = w.script.as_ref().map_or(NONE, |s| s.nation);
    macro_rules! id {
        ($x:expr) => {
            match w.find($x) {
                Some(v) => v,
                None => return,
            }
        };
    }
    match d {
        Do::Score { between, score } => {
            let (a, b) = (id!(&between[0]), id!(&between[1]));
            let now = w.now;
            let cfg = w.pack.config.clone();
            let p = w.rel.get_mut(a, b);
            p.entries.clear();
            p.base = Fx::int(*score as i64);
            p.score = p.base;
            p.band = Band::of(*score as i64);
            if *score < 25 {
                p.treaty = 0;
            }
            let i = w.rel.ix(a, b);
            w.rel.refresh(i, now, &cfg);
        }
        Do::Treaty { between } => {
            let (a, b) = (id!(&between[0]), id!(&between[1]));
            w.rel.get_mut(a, b).treaty |= 1 << 31;
        }
        Do::War { by, on } => {
            let (a, b) = (id!(by), id!(on));
            let now = w.now;
            let p = w.rel.get_mut(a, b);
            p.hostile = 3;
            p.aggressor = a;
            p.truce_until = 0;
            p.last_shot = now;
            let n = w.nm(a);
            n.step = n.step.max(4);
            n.target = b;
        }
        Do::Truce { between, hours } => {
            let (a, b) = (id!(&between[0]), id!(&between[1]));
            let t = w.now + hours * HOUR;
            w.rel.get_mut(a, b).truce_until = t;
        }
        Do::Budget { nation, amount } => {
            let i = id!(nation);
            w.nm(i).budget = Fx::int(*amount as i64);
        }
        Do::Will { nation, amount } => {
            let i = id!(nation);
            w.nm(i).will = Fx::int(*amount as i64);
        }
        Do::Alert { title, text, tone, look, nation } => {
            let t = match tone.as_deref() {
                Some("red") => "red",
                Some("blue") => "blue",
                Some("orange") => "orange",
                _ => "grey",
            };
            let n = nation.as_ref().and_then(|x| w.find(x)).unwrap_or(NONE);
            w.alert(me, t, title, text.clone(), look.map(at), n, true);
        }
        Do::Ask { kind, from, other, amount, hours, truth, look } => {
            let f = id!(from);
            let o = other.as_ref().and_then(|x| w.find(x)).unwrap_or(NONE);
            let t = truth.as_ref().and_then(|x| w.find(x)).unwrap_or(NONE);
            let l = look.map(at).unwrap_or(w.capital(f));
            w.ask(me, *kind, f, o, *amount, *hours, Some(l), t);
        }
        Do::Pivot { nation, partner, why } => {
            let (a, b) = (id!(nation), id!(partner));
            w.start_pivot(a, b, why.clone());
        }
        Do::Flip { nation, partner } => {
            let (a, b) = (id!(nation), id!(partner));
            w.flip(a, b);
        }
        Do::Place { nation, class, no, at: p, to, knots, deep } => {
            let i = id!(nation);
            let Some(u) = unit(w, i, *class, *no) else { return };
            let p = at(*p);
            {
                let x = &mut w.units[u as usize];
                x.at = None;
                x.pos = p;
                x.path = None;
                x.st = St::Ready;
                x.task = Task::Patrol(p);
                if let Some(k) = knots {
                    x.knots = *k;
                }
                if let Some(k) = deep {
                    x.deep = *k;
                }
            }
            if let Some(t) = to {
                let t = at(*t);
                let _ = w.send(u, t, Task::Move(t));
            }
        }
        Do::Intern { nation, class, no, host } => {
            let (i, h) = (id!(nation), id!(host));
            let Some(u) = unit(w, i, *class, *no) else { return };
            let Some(b) = w.port_of(h) else { return };
            let p = w.bases[b as usize].pos;
            let x = &mut w.units[u as usize];
            x.at = Some(b);
            x.home = b;
            x.pos = p;
            x.path = None;
            x.st = St::Interned;
            x.task = Task::Idle;
        }
        Do::Lease { host, tenant, fee, hours, secret } => {
            let (a, b) = (id!(host), id!(tenant));
            let p = w.port_of(a);
            w.lease(a, b, p, *fee, 1, *secret);
            let t = w.now + hours * HOUR;
            if let Some(l) = w.leases.last_mut() {
                l.until = t;
            }
        }
        Do::Bombers { from, at } => {
            let (a, b) = (id!(from), id!(at));
            w.incident(PK::Bombers, a, b);
        }
        Do::Alarm { at, suspect } => {
            let (a, b) = (id!(at), id!(suspect));
            w.false_alarm(a, b);
        }
        Do::Blockade { by, of } => {
            let (a, b) = (id!(by), id!(of));
            w.nm(a).will = Fx::int(100);
            let _ = w.climb(a, 2, b);
            let c = w.port_of(b).map_or(w.capital(b), |x| w.bases[x as usize].pos);
            if let Some(s) = w.geo.sea_near(c) {
                let us: Vec<Uid> = w
                    .units_of(a)
                    .filter(|(_, u)| u.class == Class::Ship && u.out() && u.pos.within(s, Fx::int(1500)))
                    .map(|x| x.0)
                    .collect();
                for u in us {
                    let _ = w.send(u, s, Task::Blockade(b));
                }
            }
        }
        Do::Calm { nation } => {
            let i = id!(nation);
            while w.n(i).step > 0 {
                if w.step_down(i).is_err() {
                    break;
                }
            }
        }
        Do::Leader { nation, caution, loyalty, greed, pride, honesty, patience } => {
            let i = id!(nation);
            let l = &mut w.nm(i).leader;
            (l.caution, l.loyalty, l.greed, l.pride, l.honesty, l.patience) =
                (*caution, *loyalty, *greed, *pride, *honesty, *patience);
        }
        Do::Grudge { nation, against, points } => {
            let (a, b) = (id!(nation), id!(against));
            w.nm(a).grudge.insert(b, *points);
        }
        Do::Storm { at: p, km, hours } => {
            let now = w.now;
            w.storms.push(Storm { pos: at(*p), km: Fx::int(*km), t0: now, t1: now + hours * HOUR, drift: Fx::int(12) });
        }
    }
}
fn unit(w: &World, i: Nid, c: Class, no: u8) -> Option<Uid> {
    w.units_of(i).find(|(_, u)| u.class == c && u.no == no).map(|x| x.0)
}
pub fn holds(w: &World, c: &Cond) -> bool {
    let r = w.script.as_ref().unwrap();
    let me = r.nation;
    let id = |x: &String| w.find(x).unwrap_or(0);
    match c {
        Cond::Ordered(k) => w.orders_seen.contains(k.as_str()),
        Cond::AtLeast { between, score } => w.rel.s(id(&between[0]), id(&between[1])) >= *score,
        Cond::AtMost { between, score } => w.rel.s(id(&between[0]), id(&between[1])) <= *score,
        Cond::Leased { host, tenant } => w.leases.iter().any(|l| l.on && l.host == id(host) && l.tenant == id(tenant)),
        Cond::Contact { confidence } => w.contacts.get(&me).map_or(false, |v| {
            v.iter().any(|c| {
                c.conf >= Fx::int(*confidence) && w.units.get(c.uid as usize).map_or(false, |u| u.class == Class::Sub)
            })
        }),
        Cond::Interned { nation, at_most } => {
            w.units_of(id(nation)).filter(|(_, u)| u.st == St::Interned).count() <= *at_most
        }
        Cond::Blockaded { nation, by } => w.n(id(by)).blockading == id(nation),
        Cond::AtWar { between } => w.at_war(id(&between[0]), id(&between[1])),
        Cond::Settled(k) => !w.prompts.iter().any(|p| p.to == me && p.k == *k),
        Cond::Clock { hours } => w.now >= hours * HOUR,
        Cond::After { minutes } => w.now - r.step_t >= minutes * MIN,
        Cond::Nuked => w.detonations > 0,
        Cond::BudgetOver(n) => w.n(me).budget >= Fx::int(*n),
        Cond::Fired { nation } => w.n(id(nation)).last_strike >= 0,
        Cond::Won => r.won == Some(true),
        Cond::All(v) => v.iter().all(|x| holds(w, x)),
        Cond::Any(v) => v.iter().any(|x| holds(w, x)),
        Cond::Not(x) => !holds(w, x),
    }
}
pub fn step(w: &mut World) {
    let tn = w.tension.round() as i32;
    {
        let r = w.script.as_mut().unwrap();
        r.peak = r.peak.max(tn);
        if r.won.is_some() {
            return;
        }
    }
    let r = w.script.clone().unwrap();
    let evs: Vec<usize> = (0..r.def.events.len())
        .filter(|k| {
            !r.fired[*k]
                && w.now >= r.def.events[*k].at_min * MIN
                && r.def.events[*k].when.as_ref().map_or(true, |c| holds(w, c))
        })
        .collect();
    for k in evs {
        w.script.as_mut().unwrap().fired[k] = true;
        for d in &r.def.events[k].run {
            run(w, d);
        }
    }
    if let Some(s) = r.def.steps.get(r.step) {
        if holds(w, &s.done) {
            for d in &s.then {
                run(w, d);
            }
            let now = w.now;
            let r = w.script.as_mut().unwrap();
            r.step += 1;
            r.step_t = now;
        }
    }
    let r = w.script.clone().unwrap();
    let steps_done = r.step >= r.def.steps.len();
    let won = if steps_done && holds(w, &r.def.win) {
        Some(true)
    } else if r.def.lose.as_ref().map_or(false, |c| holds(w, c)) || w.now >= w.end {
        Some(false)
    } else {
        None
    };
    if won.is_some() {
        w.script.as_mut().unwrap().won = won;
        w.finish();
    }
}
