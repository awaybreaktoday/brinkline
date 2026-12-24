//! World state and the helpers every system uses.
use crate::fx::*;
use crate::geo::*;
use crate::pack::*;
use crate::relations::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Uid = u16;
pub type Bid = u16;
pub const MIN: i64 = 60_000;
/// real milliseconds per tick
pub const TICK_MS: i64 = 100;
pub const NO_UNIT: Uid = u16::MAX;
/// contacts with ids from here up are decoys, not units
pub const DECOY0: Uid = 60_000;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Class {
    Missile,
    Ship,
    Sub,
    Fighter,
    Bomber,
}
pub const CLASSES: [Class; 5] = [Class::Missile, Class::Ship, Class::Sub, Class::Fighter, Class::Bomber];
impl Class {
    pub fn air(self) -> bool {
        matches!(self, Class::Fighter | Class::Bomber)
    }
    pub fn sea(self) -> bool {
        matches!(self, Class::Ship | Class::Sub)
    }
    pub fn name(self) -> &'static str {
        ["Missile battery", "Ship group", "Submarine", "Fighter wing", "Bomber wing"][self as usize]
    }
    pub fn base(self) -> BaseKind {
        match self {
            Class::Missile => BaseKind::Silo,
            Class::Ship | Class::Sub => BaseKind::Port,
            _ => BaseKind::Air,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Calm,
    Crisis,
    Launch,
}
impl Mode {
    pub fn x(self) -> i64 {
        match self {
            Mode::Calm => 600,
            Mode::Crisis => 60,
            Mode::Launch => 15,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Target {
    Base(Bid),
    City(u16),
    Unit(Uid),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Task {
    Idle,
    Move(V3),
    Patrol(V3),
    Shadow(Uid),
    /// attack a contact with the unit's own weapons
    Engage(Uid),
    /// carry weapons to a target; bombers release at stand-off range
    Bomb {
        target: Target,
        nuke: bool,
    },
    /// fly at somebody and turn round
    Exercise {
        at: V3,
        near: Nid,
    },
    Blockade(Nid),
    Return,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum St {
    Ready,
    Rearming,
    Interned,
    Lost,
    Spent,
}

#[derive(Clone, Debug)]
pub struct Path {
    pub pts: Vec<V3>,
    pub cum: Vec<Fx>,
    pub km: Fx,
}
impl Path {
    pub fn new(pts: Vec<V3>) -> Path {
        let mut cum = vec![ZERO];
        for w in pts.windows(2) {
            cum.push(*cum.last().unwrap() + w[0].km(w[1]));
        }
        Path { pts, cum, km: ZERO }
    }
    pub fn len(&self) -> Fx {
        *self.cum.last().unwrap()
    }
    pub fn left(&self) -> Fx {
        self.len() - self.km
    }
    pub fn pos(&self) -> V3 {
        let i = self.cum.partition_point(|c| *c <= self.km).clamp(1, self.pts.len() - 1);
        let l = self.cum[i] - self.cum[i - 1];
        if l.0 == 0 {
            self.pts[i]
        } else {
            self.pts[i - 1].slerp(self.pts[i], (self.km - self.cum[i - 1]) / l)
        }
    }
}
#[derive(Clone, Debug)]
pub struct Unit {
    pub owner: Nid,
    pub class: Class,
    pub no: u8,
    pub home: Bid,
    /// base it is sitting in, if any
    pub at: Option<Bid>,
    pub pos: V3,
    pub path: Option<Path>,
    pub task: Task,
    pub standing: Option<V3>,
    pub st: St,
    pub until: i64,
    pub hp: i32,
    /// submarines: 5, 12 or 20 knots
    pub knots: u8,
    pub deep: bool,
    /// ships: towed array out
    pub array: bool,
    pub ammo: u8,
    pub nukes: u8,
    pub launched: i64,
    pub hidden: bool,
    pub stealth: bool,
    /// ballistic batteries reach further but everyone sees them go
    pub ballistic: bool,
    pub reach: u16,
}
impl Unit {
    pub fn alive(&self) -> bool {
        !matches!(self.st, St::Lost | St::Spent)
    }
    pub fn out(&self) -> bool {
        self.alive() && self.at.is_none() && self.class != Class::Missile
    }
    pub fn kmh(&self) -> Fx {
        match self.class {
            Class::Missile => ZERO,
            Class::Ship => Fx::ratio(5556, 100),
            Class::Sub => Fx::ratio(self.knots as i64 * 1852, 1000),
            _ => Fx::int(900),
        }
    }
    pub fn usable(&self) -> bool {
        self.st == St::Ready && self.alive()
    }
}
#[derive(Clone, Debug)]
pub struct Base {
    pub nation: Nid,
    pub kind: BaseKind,
    pub name: String,
    pub pos: V3,
    pub hp: i32,
    pub gone: bool,
    /// what the last satellite pass saw
    pub seen: Option<(i64, [u8; 5])>,
}
impl Base {
    pub fn works(&self) -> bool {
        self.hp > 25 && !self.gone
    }
}
#[derive(Clone, Debug)]
pub struct CityS {
    pub nation: Nid,
    pub name: String,
    pub pos: V3,
    pub pop: u32,
    pub alive: bool,
}
#[derive(Clone, Debug)]
pub struct Lease {
    pub host: Nid,
    pub tenant: Nid,
    pub base: Bid,
    pub fee: i32,
    pub until: i64,
    pub secret: bool,
    pub on: bool,
}
#[derive(Clone, Debug)]
pub struct VaultS {
    pub host: Nid,
    pub owner: Nid,
    pub n: u8,
    pub locked: bool,
}
#[derive(Clone, Debug)]
pub struct SonarLine {
    pub name: String,
    pub owner: Nid,
    pub gate: bool,
    pub a: V3,
    pub b: V3,
    pub hp: i32,
}

#[derive(Clone, Debug)]
pub struct Leader {
    pub name: String,
    pub title: &'static str,
    pub since: i64,
    pub caution: i32,
    pub loyalty: i32,
    pub greed: i32,
    pub pride: i32,
    pub honesty: i32,
    pub patience: i32,
    pub look: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    Rumour,
    Warning,
}
#[derive(Clone, Debug)]
pub struct Pivot {
    pub t0: i64,
    pub partner: Nid,
    pub stage: Stage,
    pub saved: Fx,
    pub why: String,
    pub start_goodwill: BTreeMap<Nid, Fx>,
    pub forced: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Agenda {
    KeepAlly(Nid),
    Outfriend(Nid),
    NeverNuke,
    BreakAlliance(Nid, Nid),
    WinFriend(Nid),
    HoldLease(Nid),
    NoInterned,
    BrokerPeace,
    Humble(Nid),
    StayLow,
    FindSubs(u8),
    SaveBudget(i32),
    StopPivotTo(Nid),
    KeepFleet,
}

#[derive(Clone, Debug)]
pub struct NationS {
    pub budget: Fx,
    pub will: Fx,
    pub step: u8,
    pub target: Nid,
    pub step_t: i64,
    pub peak: u8,
    pub strikes_left: u8,
    pub human: Option<u8>,
    pub leader: Leader,
    pub agendas: Vec<Agenda>,
    pub exile: bool,
    pub shelter: Nid,
    pub stability: i32,
    pub pivot: Option<Pivot>,
    pub pivots: u8,
    pub aa: i32,
    pub nukes_used: u32,
    pub first_use: bool,
    pub scatter_until: i64,
    pub deaf_to: Vec<Nid>,
    pub radar_to: Vec<Nid>,
    pub doctored: Vec<Nid>,
    /// how the world reads this country's threats: made, and folded on
    pub threats: (u16, u16),
    pub promises_broken: u16,
    pub start_sum: Fx,
    pub crisis_ms: i64,
    pub next_think: i64,
    pub brokered: u16,
    pub subs_found: Vec<Uid>,
    pub intel: BTreeMap<Nid, u8>,
    pub grudge: BTreeMap<Nid, i32>,
    pub goal: String,
    pub goal_t: i64,
    pub blockading: Nid,
    pub under_attack_t: i64,
    pub last_ask: i64,
    pub lies: u16,
    pub votes_cast: u16,
    pub leases_let: u16,
    pub wrong_fire: bool,
    pub held: u16,
    pub lease_income: Fx,
    pub steps_t: i64,
    pub last_strike: i64,
    pub calls: u16,
    /// when each country was last courted, so attention gets spread around
    pub courted: BTreeMap<Nid, i64>,
    /// the player's line is down: staff answer the mail, and start nothing
    pub away: bool,
    /// "help me or it ends for everyone": when the offer runs out (0 never made, -1 spent), and whether anybody came
    pub brink: i64,
    pub helped: bool,
}
#[derive(Clone, Debug)]
pub struct Contact {
    pub no: u32,
    pub uid: Uid,
    pub conf: Fx,
    pub pos: V3,
    pub err: Fx,
    pub t: i64,
    pub first: i64,
    pub src: u8,
    pub heading: Fx,
    pub seen: bool,
    pub knots: u8,
    pub deep: bool,
    pub track: Vec<V3>,
}
#[derive(Clone, Debug)]
pub struct Decoy {
    pub by: Nid,
    pub class: Class,
    pub pos: V3,
    pub until: i64,
    pub from: V3,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SK {
    Cruise,
    Ballistic,
    Nuke,
}
#[derive(Clone, Debug)]
pub struct Salvo {
    pub id: u32,
    pub owner: Nid,
    pub kind: SK,
    pub n: u8,
    pub from: V3,
    pub to: V3,
    pub target: Target,
    pub victim: Nid,
    pub t0: i64,
    pub t1: i64,
    pub real: bool,
    pub blame: Nid,
    pub seen: Vec<Nid>,
    pub shot: bool,
    pub by_unit: Uid,
}

/// One launch warning as one human sees it.
#[derive(Clone, Debug)]
pub struct Warning {
    pub salvo: u32,
    pub to: Nid,
    pub conf: Fx,
    pub suspect: Nid,
    pub suspect_sure: bool,
    pub sensors: Vec<(String, u8)>,
    pub asked: Vec<(Nid, i64, u8)>,
    pub called: Option<(Nid, i64, u8)>,
    pub choice: u8,
    pub intercept: bool,
    pub fired: bool,
    pub t0: i64,
    pub t1: i64,
    pub radius: Fx,
    pub offset: Fx,
    pub said: Vec<String>,
    pub reading: i32,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PK {
    Aid,
    Drill,
    CallToArms,
    Truce,
    Cable,
    Pilot,
    Spy,
    Tanker,
    Collision,
    Crew,
    Fishing,
    LeaseBid,
    Vote,
    Bombers,
    Treaty,
    Ultimatum,
    Shelter,
    Loyalty,
    Deal,
    RadarAsk,
    Broker,
}
#[derive(Clone, Debug)]
pub struct Prompt {
    pub id: u32,
    pub to: Nid,
    pub k: PK,
    pub from: Nid,
    pub other: Nid,
    pub amt: i32,
    pub units: Vec<Uid>,
    pub t0: i64,
    pub until: i64,
    pub loc: Option<V3>,
    pub deal: Option<crate::diplomacy::Deal>,
    pub truth: Nid,
}
#[derive(Clone, Debug, Serialize)]
pub struct Alert {
    pub id: u32,
    #[serde(skip)]
    pub to: Nid,
    pub t: i64,
    pub tone: &'static str,
    pub title: String,
    pub text: String,
    pub loc: Option<(f64, f64)>,
    pub nation: Option<Nid>,
    pub big: bool,
}
#[derive(Clone, Debug)]
pub struct Motion {
    pub id: u32,
    pub a: Nid,
    pub b: Nid,
    pub by: Nid,
    pub until: i64,
    pub votes: BTreeMap<Nid, bool>,
}
#[derive(Clone, Debug)]
pub struct Plume {
    pub pos: V3,
    pub t0: i64,
    pub by: Nid,
    pub touched: Vec<Nid>,
    pub from: V3,
}
#[derive(Clone, Debug)]
pub struct Storm {
    pub pos: V3,
    pub km: Fx,
    pub t0: i64,
    pub t1: i64,
    pub drift: Fx,
}
#[derive(Clone, Debug)]
pub struct Plan {
    pub id: u32,
    pub by: Nid,
    pub target: Target,
    pub arrive: i64,
    pub nuke: bool,
    pub items: Vec<(Uid, i64, bool)>,
    pub blame: Nid,
}
/// What really happened, for the reveal.
#[derive(Clone, Debug, Serialize)]
pub struct Hist {
    pub t: i64,
    pub kind: &'static str,
    pub text: String,
    pub loc: Option<(f64, f64)>,
    pub hidden: bool,
    pub by: Nid,
    pub about: Nid,
}
#[derive(Clone, Debug, Serialize)]
pub struct TraceRec {
    pub t: i64,
    pub nation: String,
    pub goal: String,
    pub reasons: Vec<String>,
    pub scores: Vec<(String, i32)>,
    pub beliefs: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Player {
    pub nation: String,
    pub name: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Setup {
    pub seed: u64,
    pub players: Vec<Player>,
    /// flashpoint, crisis, sandbox
    pub mode: String,
    pub scenario: Option<String>,
    /// 0 easy, 1 normal, 2 hard
    pub difficulty: u8,
    pub live_wars_paused: Option<bool>,
    /// carried over from earlier matches: (nation, points)
    pub memory: Vec<(String, i32)>,
}
impl Default for Setup {
    fn default() -> Self {
        Setup {
            seed: 1,
            players: vec![],
            mode: "flashpoint".into(),
            scenario: None,
            difficulty: 1,
            live_wars_paused: None,
            memory: vec![],
        }
    }
}

pub struct World {
    pub pack: Pack,
    pub setup: Setup,
    pub geo: Geo,
    pub rng: Rng,
    pub now: i64,
    pub real: i64,
    pub tick_no: u64,
    pub mode: Mode,
    pub mode_t: i64,
    pub hold_until: i64,
    pub crisis_by: Nid,
    pub crisis_world_ms: i64,
    pub why_clock: String,
    pub paused: bool,
    pub over: bool,
    pub end: i64,
    pub midnight: Fx,
    pub detonations: u32,
    pub rel: Relations,
    pub nations: Vec<NationS>,
    pub units: Vec<Unit>,
    pub bases: Vec<Base>,
    pub cities: Vec<CityS>,
    pub leases: Vec<Lease>,
    pub vaults: Vec<VaultS>,
    pub sonar: Vec<SonarLine>,
    pub salvos: Vec<Salvo>,
    pub warnings: Vec<Warning>,
    pub prompts: Vec<Prompt>,
    pub alerts: Vec<Alert>,
    pub motions: Vec<Motion>,
    pub plumes: Vec<Plume>,
    pub storms: Vec<Storm>,
    pub plans: Vec<Plan>,
    pub decoys: Vec<Decoy>,
    pub contacts: BTreeMap<Nid, Vec<Contact>>,
    pub hist: Vec<Hist>,
    pub tracks: Vec<(i64, Uid, i32, i32)>,
    pub trace: std::collections::VecDeque<TraceRec>,
    pub trace_on: bool,
    pub next_id: u32,
    pub tension: Fx,
    pub tension_log: Vec<(i64, i32)>,
    pub dir: crate::director::Director,
    pub next_sweep: i64,
    pub next_hour: i64,
    pub round_ms: i64,
    pub calls: BTreeMap<Nid, crate::diplomacy::Call>,
    pub members: Vec<Vec<usize>>,
    pub flips: Vec<(i64, Nid, Nid, Band, Band)>,
    pub treaty_breaks: u32,
    pub script: Option<crate::scenario::Run>,
    pub mods: Vec<Mods>,
    pub first_nuke: Nid,
    pub reveal_all: bool,
    pub next_storm: i64,
    pub shots: u32,
    pub tidx: Vec<u8>,
    pub result: Vec<(Nid, [i32; 4])>,
    pub cont: Vec<u8>,
    pub region: Vec<u8>,
    pub orders_seen: std::collections::BTreeSet<&'static str>,
    pub sweep_ms: i64,
    pub calm_until: i64,
    pub after_launch: i64,
    pub no_ai: bool,
    pub bombers_told: Vec<(Uid, i64)>,
    pub urange: Vec<(usize, usize)>,
    pub brange: Vec<(usize, usize)>,
    pub caps: Vec<V3>,
    pub labs: Vec<V3>,
    pub starts: Vec<String>,
    pub last_motion: i64,
    pub headlines: BTreeMap<(Nid, Nid), i64>,
}

const GIVEN: [&str; 60] = [
    "Adel", "Aino", "Amara", "Anton", "Asel", "Ayla", "Beno", "Carla", "Chidi", "Dana", "Darya", "Edda", "Elio",
    "Emre", "Esra", "Farid", "Femi", "Gita", "Hana", "Hugo", "Ida", "Imani", "Ines", "Ivo", "Jana", "Joon", "Kaya",
    "Kofi", "Lena", "Leo", "Lina", "Luca", "Malik", "Mara", "Mei", "Mila", "Naoki", "Nadia", "Nils", "Noor", "Oksana",
    "Omar", "Pilar", "Priya", "Rafael", "Rania", "Rosa", "Sami", "Sana", "Selma", "Sofia", "Tarek", "Tomas", "Uma",
    "Vera", "Viktor", "Wanda", "Yara", "Yusuf", "Zora",
];
const FAMILY: [&str; 60] = [
    "Abara",
    "Adler",
    "Alto",
    "Amsel",
    "Arden",
    "Barros",
    "Bek",
    "Brandt",
    "Calder",
    "Castell",
    "Corvo",
    "Dahl",
    "Darr",
    "Dembe",
    "Ekwall",
    "Elm",
    "Farrow",
    "Fonta",
    "Garan",
    "Halden",
    "Haro",
    "Ilves",
    "Irani",
    "Jansa",
    "Kade",
    "Kessler",
    "Kirova",
    "Kovan",
    "Laine",
    "Lark",
    "Lund",
    "Maren",
    "Mbeki-Rowe",
    "Merrow",
    "Moss",
    "Nasser-Lind",
    "Nemec",
    "Novak",
    "Okoro",
    "Orlov-Hart",
    "Osei",
    "Pell",
    "Quill",
    "Rahal",
    "Rask",
    "Reyes",
    "Rook",
    "Sable",
    "Sato-Berg",
    "Sharma-Cole",
    "Solano",
    "Stroud",
    "Tamm",
    "Thorne",
    "Ueda",
    "Vance",
    "Voss",
    "Weir",
    "Yilmaz-Ray",
    "Zeller",
];
const TITLES: [&str; 4] = ["Prime Minister", "President", "Head of Government", "First Minister"];

pub fn new_leader(rng: &mut Rng, now: i64) -> Leader {
    // invented, and dealt at random: nothing here depends on the country
    let mut d = || rng.range(0, 10);
    let (caution, loyalty, greed, pride, honesty, patience) = (d(), d(), d(), d(), d(), d());
    let name = format!("{} {}", GIVEN[rng.below(60) as usize], FAMILY[rng.below(60) as usize]);
    Leader {
        name,
        title: TITLES[rng.below(4) as usize],
        since: now,
        caution,
        loyalty,
        greed,
        pride,
        honesty,
        patience,
        look: rng.next(),
    }
}

impl World {
    pub fn new(pack: Pack, setup: Setup) -> Result<World, String> {
        let n = pack.nations.len();
        let ix: BTreeMap<String, usize> = pack.nations.iter().enumerate().map(|(i, x)| (x.id.clone(), i)).collect();
        let mut geo = Geo::load();
        // the map file has its own nation order
        let remap: Vec<u8> = geo.ids.iter().map(|i| ix.get(i).map_or(NOBODY, |x| *x as u8)).collect();
        for o in geo.owner.iter_mut() {
            if *o != NOBODY {
                *o = remap[*o as usize];
            }
        }
        let mut rng = Rng::new(setup.seed);
        let mut rel = Relations::new(&pack);
        let cfg = pack.config.clone();
        let mods: Vec<Mods> =
            pack.nations.iter().map(|x| x.trait_.as_ref().map(|t| t.mods.clone()).unwrap_or_default()).collect();
        let mut bases: Vec<Base> = pack
            .bases
            .iter()
            .filter_map(|b| {
                ix.get(&b.nation).map(|i| Base {
                    nation: *i as Nid,
                    kind: b.kind,
                    name: b.name.clone(),
                    pos: V3::deg(b.lat, b.lon),
                    hp: 100,
                    gone: false,
                    seen: None,
                })
            })
            .collect();
        bases.sort_by_key(|b| b.nation);
        let cities: Vec<CityS> = pack
            .nations
            .iter()
            .enumerate()
            .flat_map(|(i, x)| {
                x.cities.iter().map(move |c| CityS {
                    nation: i as Nid,
                    name: c.name.clone(),
                    pos: V3::deg(c.lat, c.lon),
                    pop: c.pop,
                    alive: true,
                })
            })
            .collect();
        let find = |bases: &Vec<Base>, i: usize, k: BaseKind| -> Vec<Bid> {
            bases
                .iter()
                .enumerate()
                .filter(|(_, b)| b.nation as usize == i && b.kind == k)
                .map(|(j, _)| j as Bid)
                .collect()
        };
        let mut units: Vec<Unit> = vec![];
        let mut leases = vec![];
        const OCEAN: [&str; 7] = ["USA", "RUS", "CHN", "FRA", "GBR", "IND", "PRK"];
        for (i, d) in pack.nations.iter().enumerate() {
            let t = d.tier as usize;
            let host = d.navy_host.as_ref().map(|h| ix[h]);
            if let Some(h) = host {
                let p = find(&bases, h, BaseKind::Port)[0];
                leases.push(Lease {
                    host: h as Nid,
                    tenant: i as Nid,
                    base: p,
                    fee: 2,
                    until: i64::MAX,
                    secret: false,
                    on: true,
                });
            }
            for (c, k) in CLASSES.iter().zip(d.forces.arr()) {
                let bs = match (host, c.base()) {
                    (Some(h), BaseKind::Port) => vec![find(&bases, h, BaseKind::Port)[0]],
                    (_, k) => find(&bases, i, k),
                };
                for no in 0..k {
                    let b = bs[no as usize % bs.len()];
                    let ocean = OCEAN.contains(&d.id.as_str());
                    let ballistic = *c == Class::Missile && (no % 5 < 3 || ocean);
                    let reach = if *c != Class::Missile {
                        0
                    } else if ocean && no % 2 == 0 {
                        12000
                    } else if ballistic {
                        [5500, 3000, 1500, 800, 500][t - 1]
                    } else {
                        1500
                    };
                    units.push(Unit {
                        owner: i as Nid,
                        class: *c,
                        no: no + 1,
                        home: b,
                        at: Some(b),
                        pos: bases[b as usize].pos,
                        path: None,
                        task: Task::Idle,
                        standing: None,
                        st: St::Ready,
                        until: 0,
                        hp: 100,
                        knots: 5,
                        deep: true,
                        array: true,
                        ammo: match c {
                            Class::Ship => 6,
                            Class::Sub => 4,
                            Class::Bomber => 6,
                            Class::Missile => 4,
                            _ => 0,
                        },
                        nukes: 0,
                        launched: 0,
                        hidden: false,
                        stealth: false,
                        ballistic,
                        reach,
                    });
                }
            }
        }
        // spread packages over silos, submarines and bombers. Britain's are all at sea.
        let mut vaults = vec![];
        for v in &pack.vaults {
            vaults.push(VaultS { host: ix[&v.host] as Nid, owner: ix[&v.owner] as Nid, n: v.packages, locked: false });
        }
        for (i, d) in pack.nations.iter().enumerate() {
            let mut left =
                d.nukes as i32 - vaults.iter().filter(|v| v.owner as usize == i).map(|v| v.n as i32).sum::<i32>();
            if left <= 0 {
                continue;
            }
            let sea = mods[i].hidden_sub > 0;
            let slots: Vec<usize> = units
                .iter()
                .enumerate()
                .filter(|(_, u)| {
                    u.owner as usize == i
                        && match u.class {
                            Class::Sub => u.no % 2 == 1 || sea,
                            Class::Missile => !sea && u.reach == 12000 || (!sea && d.tier == 2 && u.ballistic),
                            Class::Bomber => !sea && u.no == 1,
                            _ => false,
                        }
                })
                .map(|(j, _)| j)
                .collect();
            let mut k = 0;
            while left > 0 {
                units[slots[k % slots.len()]].nukes += 1;
                left -= 1;
                k += 1;
            }
            if sea {
                let u = units.iter_mut().find(|u| u.owner as usize == i && u.class == Class::Sub).unwrap();
                u.stealth = true;
            }
        }
        for l in &pack.leases {
            let (h, t) = (ix[&l.host], ix[&l.tenant]);
            let b = bases.iter().position(|b| b.nation as usize == h && b.name == l.base).unwrap() as Bid;
            leases.push(Lease {
                host: h as Nid,
                tenant: t as Nid,
                base: b,
                fee: 4,
                until: i64::MAX,
                secret: false,
                on: true,
            });
            for (c, k) in CLASSES.iter().zip(l.units.arr()) {
                for u in units
                    .iter_mut()
                    .rev()
                    .filter(|u| {
                        u.owner as usize == t
                            && u.class == *c
                            && u.nukes == 0
                            && !u.stealth
                            && bases[u.home as usize].nation == u.owner
                    })
                    .take(k as usize)
                {
                    u.home = b;
                    u.at = Some(b);
                    u.pos = bases[b as usize].pos;
                }
            }
        }
        let sonar = pack
            .sonar_lines
            .iter()
            .map(|s| SonarLine {
                name: s.name.clone(),
                owner: ix[&s.owner] as Nid,
                gate: s.gate,
                a: V3::deg(s.a[0], s.a[1]),
                b: V3::deg(s.b[0], s.b[1]),
                hp: 100,
            })
            .collect();
        let mut nations = vec![];
        for (i, d) in pack.nations.iter().enumerate() {
            let t = d.tier as usize - 1;
            let human = setup.players.iter().position(|p| p.nation == d.id).map(|x| x as u8);
            nations.push(NationS {
                budget: Fx::int(cfg.budget_start[t] as i64),
                will: Fx::int(cfg.will_start as i64),
                step: 0,
                target: NONE,
                step_t: 0,
                peak: 0,
                strikes_left: 0,
                human,
                leader: new_leader(&mut rng, -(DAY * 400)),
                agendas: vec![],
                exile: false,
                shelter: NONE,
                stability: 45 + rng.range(0, 45),
                pivot: None,
                pivots: 0,
                aa: (Fx::int(cfg.interceptors[t] as i64) * mx(mods[i].interceptors_x)).round() as i32,
                nukes_used: 0,
                first_use: false,
                scatter_until: 0,
                deaf_to: vec![],
                radar_to: vec![],
                doctored: vec![],
                threats: (0, 0),
                promises_broken: 0,
                start_sum: ZERO,
                crisis_ms: 0,
                next_think: (i as i64 * HOUR) / n as i64,
                brokered: 0,
                subs_found: vec![],
                intel: BTreeMap::new(),
                grudge: BTreeMap::new(),
                goal: "Settle in".into(),
                goal_t: 0,
                blockading: NONE,
                under_attack_t: -DAY * 9,
                last_ask: 0,
                lies: 0,
                votes_cast: 0,
                leases_let: 0,
                wrong_fire: false,
                held: 0,
                lease_income: ZERO,
                steps_t: -DAY,
                last_strike: -DAY,
                calls: 0,
                courted: BTreeMap::new(),
                away: false,
                brink: 0,
                helped: false,
            });
        }
        let paused = setup.live_wars_paused.unwrap_or(cfg.live_wars_start_paused);
        let starts = pack.starts();
        for (k, s) in starts.iter().enumerate() {
            if s.war {
                let p = &mut rel.p[k];
                p.hostile = 3;
                p.truce_until = if paused { DAY * 3 / 2 + rng.range(0, 72) as i64 * HOUR } else { 0 };
            }
        }
        for (id, pts) in &setup.memory {
            if let Some(&m) = ix.get(id) {
                for p in &setup.players {
                    if let Some(&h) = ix.get(&p.nation) {
                        if h != m {
                            rel.add(
                                h as Nid,
                                m as Nid,
                                Entry {
                                    k: EK::Memory,
                                    by: NONE,
                                    about: NONE,
                                    pts: Fx::int((*pts).clamp(-30, 20) as i64),
                                    t0: 0,
                                    fade: Fade::Never,
                                    n: 1,
                                },
                                &cfg,
                            );
                        }
                    }
                }
            }
        }
        rel.pending.clear();
        let members = pack.treaty_members();
        let conts = ["Africa", "America", "Asia", "Europe"];
        let mut regs: Vec<&str> = pack.nations.iter().map(|x| x.region.as_str()).collect();
        regs.sort();
        regs.dedup();
        let cont = pack
            .nations
            .iter()
            .map(|x| {
                conts.iter().position(|c| x.region.contains(c)).unwrap_or(if x.region == "Caribbean" { 1 } else { 4 })
                    as u8
            })
            .collect();
        let region = pack.nations.iter().map(|x| regs.iter().position(|r| *r == x.region).unwrap() as u8).collect();
        let tidx = pack.nations.iter().map(|x| x.tier).collect();
        // units, bases and cities are stored nation by nation
        let span = |v: &mut dyn Iterator<Item = Nid>| -> Vec<(usize, usize)> {
            let mut r = vec![(0, 0); n];
            for (k, o) in v.enumerate() {
                let e = &mut r[o as usize];
                if e.1 == 0 {
                    e.0 = k;
                }
                e.1 = k + 1;
            }
            r
        };
        let urange = span(&mut units.iter().map(|u| u.owner));
        let brange = span(&mut bases.iter().map(|b| b.nation));
        let labs: Vec<V3> = pack.nations.iter().map(|x| V3::deg(x.label[0], x.label[1])).collect();
        let caps = (0..n).map(|i| cities.iter().find(|c| c.nation as usize == i).map_or(labs[i], |c| c.pos)).collect();
        let end = cfg.match_days as i64 * DAY;
        let dir = crate::director::Director::new(&mut rng, &cfg);
        let mut w = World {
            geo,
            rng,
            now: 0,
            real: 0,
            tick_no: 0,
            mode: Mode::Calm,
            mode_t: 0,
            hold_until: 0,
            crisis_by: NONE,
            crisis_world_ms: 0,
            why_clock: String::new(),
            paused: false,
            over: false,
            end,
            midnight: ZERO,
            detonations: 0,
            rel,
            nations,
            units,
            bases,
            cities,
            leases,
            vaults,
            sonar,
            salvos: vec![],
            warnings: vec![],
            prompts: vec![],
            alerts: vec![],
            motions: vec![],
            plumes: vec![],
            storms: vec![],
            plans: vec![],
            decoys: vec![],
            contacts: BTreeMap::new(),
            hist: vec![],
            tracks: vec![],
            trace: Default::default(),
            trace_on: false,
            next_id: 1,
            tension: Fx::int(8),
            tension_log: vec![],
            dir,
            next_sweep: 0,
            next_hour: HOUR,
            round_ms: 0,
            calls: BTreeMap::new(),
            members,
            flips: vec![],
            treaty_breaks: 0,
            script: None,
            mods,
            first_nuke: NONE,
            reveal_all: false,
            next_storm: 0,
            shots: 0,
            tidx,
            result: vec![],
            cont,
            region,
            orders_seen: Default::default(),
            sweep_ms: 0,
            calm_until: 0,
            after_launch: 0,
            no_ai: false,
            bombers_told: vec![],
            last_motion: -DAY,
            headlines: BTreeMap::new(),
            urange,
            brange,
            caps,
            labs,
            starts: starts.iter().map(|s| s.source.clone()).collect(),
            pack,
            setup,
        };
        for h in w.humans() {
            w.contacts.insert(h, vec![]);
        }
        for i in 0..n as Nid {
            w.nations[i as usize].start_sum = w.friend_sum(i);
        }
        crate::agenda::deal(&mut w);
        w.opening();
        if let Some(id) = w.setup.scenario.clone() {
            crate::scenario::start(&mut w, &id)?;
        }
        Ok(w)
    }

    // ---------------------------------------------------------------- small helpers
    pub fn cfg(&self) -> &Config {
        &self.pack.config
    }
    pub fn count(&self) -> Nid {
        self.nations.len() as Nid
    }
    pub fn id(&self) -> u32 {
        self.next_id
    }
    pub fn fresh(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }
    pub fn name(&self, i: Nid) -> &str {
        if i == NONE {
            "Nobody"
        } else {
            &self.pack.nations[i as usize].name
        }
    }
    /// "the United States", for the middle of a sentence
    pub fn the(&self, i: Nid) -> String {
        let n = self.name(i);
        let the = [
            "United",
            "Philippines",
            "Netherlands",
            "Bahamas",
            "Gambia",
            "Maldives",
            "Comoros",
            "Seychelles",
            "Marshall",
            "Solomon",
            "Central African",
            "Dominican Rep",
            "DR Congo",
        ]
        .iter()
        .any(|p| n.starts_with(p));
        if the {
            format!("the {n}")
        } else {
            n.to_string()
        }
    }
    pub fn tier(&self, i: Nid) -> u8 {
        self.tidx[i as usize]
    }
    pub fn n(&self, i: Nid) -> &NationS {
        &self.nations[i as usize]
    }
    pub fn nm(&mut self, i: Nid) -> &mut NationS {
        &mut self.nations[i as usize]
    }
    pub fn md(&self, i: Nid) -> &Mods {
        &self.mods[i as usize]
    }
    pub fn human(&self, i: Nid) -> bool {
        self.nations[i as usize].human.is_some()
    }
    pub fn humans(&self) -> Vec<Nid> {
        (0..self.count()).filter(|i| self.human(*i)).collect()
    }
    pub fn find(&self, id: &str) -> Option<Nid> {
        self.pack.nations.iter().position(|n| n.id == id).map(|x| x as Nid)
    }
    pub fn label(&self, i: Nid) -> V3 {
        self.labs[i as usize]
    }
    pub fn capital(&self, i: Nid) -> V3 {
        self.caps[i as usize]
    }
    pub fn nuclear(&self, i: Nid) -> bool {
        self.pack.nations[i as usize].nukes > 0
    }
    pub fn packages(&self, i: Nid) -> i32 {
        self.units_of(i).filter(|(_, u)| u.alive() && u.st != St::Interned).map(|(_, u)| u.nukes as i32).sum::<i32>()
            + self.vaults.iter().filter(|v| v.owner == i && !v.locked).map(|v| v.n as i32).sum::<i32>()
    }
    pub fn friend_sum(&self, i: Nid) -> Fx {
        (0..self.count())
            .filter(|j| *j != i)
            .map(|j| self.rel.score(i, j) * Fx::int([5, 3, 2, 1, 1][self.tier(j) as usize - 1]))
            .sum()
    }
    pub fn at_war(&self, a: Nid, b: Nid) -> bool {
        a != b && {
            let p = self.rel.get(a, b);
            p.hostile >= 2 && self.now >= p.truce_until
        }
    }
    pub fn feud(&self, a: Nid, b: Nid) -> bool {
        a != b && self.rel.get(a, b).hostile >= 2
    }
    pub fn wars(&self, a: Nid) -> Vec<Nid> {
        (0..self.count()).filter(|b| self.at_war(a, *b)).collect()
    }
    pub fn friends(&self, a: Nid) -> usize {
        (0..self.count()).filter(|b| *b != a && self.rel.band(a, *b) >= Band::Friend).count()
    }
    pub fn ally(&self, a: Nid, b: Nid) -> bool {
        a == b || self.rel.band(a, b) == Band::Ally
    }
    pub fn friend(&self, a: Nid, b: Nid) -> bool {
        a == b || self.rel.band(a, b) >= Band::Friend
    }
    pub fn uname(&self, u: Uid) -> String {
        let x = &self.units[u as usize];
        format!("{} {}", x.class.name(), x.no)
    }
    pub fn units_of(&self, i: Nid) -> impl Iterator<Item = (Uid, &Unit)> {
        let (a, b) = self.urange[i as usize];
        self.units[a..b].iter().enumerate().map(move |(k, u)| ((a + k) as Uid, u))
    }
    pub fn bases_of(&self, i: Nid) -> impl Iterator<Item = (Bid, &Base)> {
        let (a, b) = self.brange[i as usize];
        self.bases[a..b].iter().enumerate().map(move |(k, x)| ((a + k) as Bid, x))
    }
    pub fn target_pos(&self, t: Target) -> V3 {
        match t {
            Target::Base(b) => self.bases[b as usize].pos,
            Target::City(c) => self.cities[c as usize].pos,
            Target::Unit(u) => {
                if (u as usize) < self.units.len() {
                    self.units[u as usize].pos
                } else {
                    self.decoys.get((u - DECOY0) as usize).map_or(V3(1 << 30, 0, 0), |d| d.pos)
                }
            }
        }
    }
    pub fn target_nation(&self, t: Target) -> Nid {
        match t {
            Target::Base(b) => self.bases[b as usize].nation,
            Target::City(c) => self.cities[c as usize].nation,
            Target::Unit(u) => self.units.get(u as usize).map_or(NONE, |x| x.owner),
        }
    }
    pub fn target_name(&self, t: Target) -> String {
        match t {
            Target::Base(b) => self.bases[b as usize].name.clone(),
            Target::City(c) => self.cities[c as usize].name.clone(),
            Target::Unit(u) => {
                if (u as usize) < self.units.len() {
                    self.uname(u)
                } else {
                    "Contact".into()
                }
            }
        }
    }
    pub fn can_use(&self, i: Nid, b: Bid) -> bool {
        let x = &self.bases[b as usize];
        !x.gone && (x.nation == i || self.leases.iter().any(|l| l.on && l.tenant == i && l.base == b))
    }
    /// local solar elevation is above the horizon
    pub fn daylight(&self, p: V3) -> bool {
        // 24 December: the sun stands over 23.4 S
        let h = Fx::ratio(self.now.rem_euclid(DAY), DAY) * TAU;
        let sun = V3::rad(-Fx::ratio(234, 10) * PI / Fx::int(180), PI - h);
        p.dot(sun) > 0
    }
    pub fn stormy(&self, p: V3) -> bool {
        self.storms.iter().any(|s| self.now >= s.t0 && self.now < s.t1 && s.pos.within(p, s.km))
    }
    pub fn sats(&self) -> bool {
        self.midnight < Fx::int(75)
    }

    pub fn log(&mut self, kind: &'static str, text: String, loc: Option<V3>, hidden: bool, by: Nid, about: Nid) {
        if self.hist.len() < 6000 {
            self.hist.push(Hist { t: self.now, kind, text, loc: loc.map(|p| p.ll()), hidden, by, about });
        }
    }
    pub fn alert(
        &mut self,
        to: Nid,
        tone: &'static str,
        title: &str,
        text: String,
        loc: Option<V3>,
        nation: Nid,
        big: bool,
    ) {
        if to == NONE || !self.human(to) {
            return;
        }
        // "the United Kingdom ..." at the start of a line
        let text = {
            let mut c = text.chars();
            c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
        };
        let id = self.fresh();
        self.alerts.push(Alert {
            id,
            to,
            t: self.now,
            tone,
            title: title.into(),
            text,
            loc: loc.map(|p| p.ll()),
            nation: if nation == NONE { None } else { Some(nation) },
            big,
        });
        if self.alerts.len() > 400 {
            self.alerts.drain(..100);
        }
    }
    /// does this player care about that country?
    pub fn cares(&self, h: Nid, x: Nid) -> i32 {
        if x == NONE {
            return 0;
        }
        if h == x {
            return 100;
        }
        let s = self.rel.s(h, x).abs() as i32;
        let mut v = s / 2 + [30, 15, 5, 0, 0][self.tier(x) as usize - 1];
        if self.rel.treaty(h, x) {
            v += 20;
        }
        if self.nuclear(x) {
            v += 10;
        }
        if self.region[h as usize] == self.region[x as usize] {
            v += 12;
        }
        if self.leases.iter().any(|l| l.on && ((l.host == h && l.tenant == x) || (l.host == x && l.tenant == h))) {
            v += 35;
        }
        if self.n(h).agendas.iter().any(|a| crate::agenda::names(*a).contains(&x)) {
            v += 40;
        }
        v
    }
    /// a headline for every human who would care. `weight` adds to interest; 60 is the bar.
    pub fn news(&mut self, tone: &'static str, title: &str, text: String, loc: Option<V3>, who: &[Nid], weight: i32) {
        for h in self.humans() {
            let c = who.iter().map(|x| self.cares(h, *x)).max().unwrap_or(0);
            if c + weight >= 60 && !who.contains(&h) {
                self.alert(h, tone, title, text.clone(), loc, who.first().copied().unwrap_or(NONE), false);
            }
        }
    }

    // ---------------------------------------------------------------- the ledger's front door
    pub fn entry(&mut self, a: Nid, b: Nid, k: EK, by: Nid, about: Nid, pts: Fx) {
        if a == b || a == NONE || b == NONE {
            return;
        }
        let fade = k.fade();
        let t = self.now;
        let cfg = self.pack.config.clone();
        // goodwill towards a wavering country counts towards talking it round
        // (deeds only: gossip does not steady a government, and neither does the country it is leaving for)
        if pts.0 > 0 && by != NONE && k.deed() {
            let own = self.human(by);
            for (x, o) in [(a, b), (b, a)] {
                if o == by {
                    if let Some(p) = &mut self.nations[x as usize].pivot {
                        if p.partner != by {
                            let v = if own { pts } else { pts / Fx::int(8) };
                            p.saved += v;
                            *p.start_goodwill.entry(by).or_insert(ZERO) += v;
                        }
                    }
                }
            }
        }
        self.rel.add(a, b, Entry { k, by, about, pts, t0: t, fade, n: 1 }, &cfg);
    }
    /// `by` does something to `to`: the pair moves, and everyone who cares about `to` reacts.
    pub fn act(&mut self, by: Nid, to: Nid, k: EK, about: Nid) {
        self.act_x(by, to, k, about, ONE)
    }
    pub fn act_x(&mut self, by: Nid, to: Nid, k: EK, about: Nid, x: Fx) {
        if by == to || by == NONE || to == NONE {
            return;
        }
        let mut pts = Fx::int(k.points() as i64) * x;
        if pts.0 > 0 {
            for (m, o) in [(by, to), (to, by)] {
                let md = self.md(m);
                let k = if self.region[m as usize] == self.region[o as usize]
                    || self.cont[m as usize] == self.cont[o as usize]
                {
                    md.region_trust_x
                } else {
                    md.distant_trust_x
                };
                if k != 1.0 {
                    pts = pts * mx(k);
                }
            }
            if k == EK::AidGiven {
                pts = pts * mx(self.md(by).aid_x);
                if self.n(to).brink > self.now {
                    self.nm(to).helped = true;
                }
            }
        }
        let hard = matches!(k, EK::Strike | EK::CityHit | EK::Sank | EK::War | EK::Nuke);
        if hard {
            pts = pts * mx(self.md(to).attack_trust_x);
        }
        if pts.0 < 0 {
            let g = (-pts.round()) as i32 * (4 + self.n(to).leader.pride) / 10;
            *self.nm(to).grudge.entry(by).or_insert(0) += g;
        }
        self.entry(by, to, k, by, if about == NONE { to } else { about }, pts);
        self.ripple(by, to, k, pts, hard);
    }
    /// Friends of friends: 30% of the blow, scaled by how much each onlooker likes the victim, capped at 12.
    pub fn ripple(&mut self, by: Nid, to: Nid, k: EK, pts: Fx, hard: bool) {
        if pts.abs() < Fx::int(5) {
            return;
        }
        let cfg = self.cfg();
        let (pct, cap) = (Fx::ratio(cfg.bystander_pct as i64, 100), Fx::int(cfg.bystander_cap as i64));
        let xs = if hard { mx(self.md(to).attack_trust_x) } else { ONE };
        let major = k.fade() != Fade::Minor;
        for o in 0..self.count() {
            if o == by || o == to {
                continue;
            }
            // what is missing from their screens, they do not hold against us
            if pts.0 < 0 && k != EK::Exposed && self.n(by).doctored.contains(&o) {
                continue;
            }
            let like = self.rel.score(o, to) / Fx::int(100);
            let mut d = pts * pct * like;
            let kind = if pts.0 < 0 {
                if like.0 > 0 {
                    if major {
                        EK::Bystander
                    } else {
                        EK::BystanderMinor
                    }
                } else {
                    d = d / Fx::int(3);
                    EK::HurtRival
                }
            } else if like.0 < 0 {
                if self.md(by).no_side_penalty > 0 {
                    continue;
                }
                EK::HelpedRival
            } else {
                d = d / Fx::int(2);
                EK::HelpedFriend
            };
            d = d.clamp(-cap, cap) * if pts.0 < 0 && like.0 > 0 { xs } else { ONE };
            if d.abs() < Fx::ratio(3, 5) {
                continue;
            }
            self.entry(by, o, kind, by, to, d);
        }
    }
    pub fn spend(&mut self, i: Nid, budget: i32, will: i32) -> Result<(), String> {
        let n = self.nm(i);
        if n.budget < Fx::int(budget as i64) {
            return Err(format!("Needs {budget} Budget"));
        }
        if n.will < Fx::int(will as i64) {
            return Err(format!("Needs {will} Will"));
        }
        n.budget -= Fx::int(budget as i64);
        n.will -= Fx::int(will as i64);
        Ok(())
    }
    pub fn gain(&mut self, i: Nid, budget: i32, will: i32) {
        let n = self.nm(i);
        n.budget += Fx::int(budget as i64);
        n.will = (n.will + Fx::int(will as i64)).clamp(ZERO, Fx::int(100));
    }

    /// Folds everything that matters into one number, to compare server, browser and replay.
    pub fn digest(&self) -> u64 {
        let mut v = vec![self.now as u64, self.detonations as u64, self.midnight.0 as u64, self.units.len() as u64];
        for p in &self.rel.p {
            v.push(p.score.0 as u64);
        }
        for n in &self.nations {
            v.push(n.budget.0 as u64);
            v.push(n.will.0 as u64);
            v.push(n.step as u64);
        }
        for u in &self.units {
            v.push(u.pos.0 as u64);
            v.push(u.pos.1 as u64);
            v.push(u.pos.2 as u64);
            v.push(u.hp as u64);
        }
        hash(&v)
    }
}
