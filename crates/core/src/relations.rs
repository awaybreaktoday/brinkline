//! Friends and enemies. Every score is the sum of ledger entries a player can read.
use crate::fx::*;
use crate::pack::*;
use serde::{Deserialize, Serialize};

pub const HOUR: i64 = 3_600_000;
pub const DAY: i64 = 24 * HOUR;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Band {
    Enemy,
    Rival,
    Neutral,
    Friend,
    Ally,
}
impl Band {
    pub fn of(s: i64) -> Band {
        if s >= 60 {
            Band::Ally
        } else if s >= 25 {
            Band::Friend
        } else if s > -25 {
            Band::Neutral
        } else if s > -60 {
            Band::Rival
        } else {
            Band::Enemy
        }
    }
    /// A score must pass a boundary by `m` before the band moves.
    pub fn next(self, s: Fx, m: i64) -> Band {
        let raw = Band::of(s.round());
        if raw == self {
            return self;
        }
        if raw > self {
            let r = Band::of((s - Fx::int(m)).round());
            if r > self {
                r
            } else {
                self
            }
        } else {
            let r = Band::of((s + Fx::int(m)).round());
            if r < self {
                r
            } else {
                self
            }
        }
    }
    pub fn name(self) -> &'static str {
        ["Enemy", "Rival", "Neutral", "Friend", "Ally"][self as usize]
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Fade {
    Minor,
    Major,
    Never,
}

/// Everything that can appear in a ledger. `{S}` is who did it, `{O}` the other side of the page, `{A}` a third country.
macro_rules! kinds { ($($k:ident $p:expr, $f:ident, $t:expr;)*) => {
    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
    pub enum EK { $($k),* }
    impl EK {
        pub fn points(self) -> i32 { match self { $(EK::$k => $p),* } }
        pub fn fade(self) -> Fade { match self { $(EK::$k => Fade::$f),* } }
        pub fn text(self) -> &'static str { match self { $(EK::$k => $t),* } }
    }
} }
impl EK {
    /// something one government did for another, rather than how onlookers felt about it
    pub fn deed(self) -> bool {
        matches!(
            self,
            EK::AidGiven
                | EK::Trade
                | EK::Drill
                | EK::RadarShared
                | EK::ArmsSale
                | EK::Apology
                | EK::PilotFreed
                | EK::Rescue
                | EK::AnsweredCall
                | EK::TreatySigned
                | EK::LeaseGood
                | EK::Released
                | EK::Peace
                | EK::Leaked
                | EK::Hush
                | EK::Gift
                | EK::Shelter
                | EK::Brokered
        )
    }
}
kinds! {
    AidGiven 10, Major, "{S} sent aid";
    AidIgnored -8, Minor, "{S} never answered an aid request";
    AidRefused -4, Minor, "{S} turned down an aid request";
    Trade 3, Minor, "{S} signed a trade deal";
    Drill 7, Major, "{S} proposed a joint exercise and held it";
    DrillRefused -3, Minor, "{S} turned down a joint exercise";
    RadarShared 5, Major, "{S} shared a radar picture";
    RadarOff -4, Minor, "{S} switched off shared radar";
    ArmsSale 7, Major, "{S} agreed an arms sale";
    ArmsToRival -5, Minor, "{S} armed {A}";
    Insult -6, Minor, "{S} insulted {O} in public";
    Fishing -6, Minor, "Fishing dispute";
    Border -7, Minor, "Border incident";
    Waters -12, Major, "{S} patrolled {O}'s waters uninvited";
    Buzzed -10, Major, "{S} flew bombers at {O}'s airspace";
    NearDrill -8, Minor, "{S} exercised close to {O}";
    Threat -9, Minor, "{S} made a threat";
    Defied -5, Minor, "{S} ignored a threat";
    GaveWay 8, Minor, "{S} backed down when asked";
    Sanctions -15, Major, "{S} imposed sanctions";
    Blockade -25, Major, "{S} blockaded {O}";
    Strike -34, Major, "{S} struck {O}";
    CityHit -12, Major, "{S} hit a city";
    Sank -14, Major, "{S} destroyed {O}'s forces";
    War -30, Major, "{S} went to open war with {O}";
    Nuke -60, Never, "{S} used a nuclear weapon on {O}";
    FirstUse -40, Never, "{S} was first to use a nuclear weapon";
    BrokeWord -20, Never, "{S} broke a promise never to go first";
    Fallout -28, Major, "Fallout from {S}'s weapon reached {O}";
    Cable -24, Major, "{S} blamed for cutting a cable";
    Pilot -18, Major, "{S} held {O}'s pilot";
    PilotFreed 14, Major, "{S} sent a captured pilot home";
    Spy -16, Major, "{S} was caught spying";
    Collision -12, Major, "Ships collided";
    Tanker -18, Major, "{S} seized a tanker";
    Accused -14, Major, "{S} accused {O} without proof";
    Rescue 20, Major, "{S} rescued a stranded crew";
    Bystander -5, Major, "{S} hurt {A}";
    BystanderMinor -3, Minor, "{A} complained about {S}";
    HurtRival 4, Minor, "{S} stood up to {A}";
    HelpedRival -3, Minor, "{S} helped {A}";
    HelpedFriend 3, Minor, "{S} helped {A}";
    Company -2, Major, "{S} keeps company with {A}";
    AnsweredCall 24, Major, "{S} answered a call to arms";
    RefusedCall -34, Major, "{S} refused a call to arms";
    TreatySigned 14, Major, "Treaty signed";
    TreatyBroken -45, Never, "{S} broke a treaty";
    Apology 12, Major, "{S} apologised in public";
    LeaseGood 6, Major, "{S} leased out a base";
    LeaseEnded -8, Major, "{S} ended a lease";
    DoubleLease -22, Major, "{S} rented the same base to {A}";
    Interned -10, Major, "{S} interned {O}'s forces";
    Released 12, Major, "{S} released interned forces";
    HeldFire 8, Major, "{S} held fire during a false alarm";
    WrongFire -40, Never, "{S} retaliated against a launch that never happened";
    SteppedDown 4, Major, "{S} stepped back from the brink";
    Escalated -3, Minor, "{S} raised its alert level";
    Brokered 16, Major, "{S} brokered a ceasefire";
    Peace 10, Major, "Ceasefire signed";
    TruceBroken -20, Major, "{S} broke a ceasefire";
    VotedFor 4, Minor, "{S} backed {O} at the UN";
    VotedAgainst -4, Minor, "{S} voted against {O} at the UN";
    Shelter 18, Major, "{S} sheltered {O}'s government";
    Leaked 7, Major, "{S} shared a secret";
    Exposed -20, Never, "{S} was caught lying";
    Sympathy 5, Minor, "Sympathy for {S} under attack";
    Runaway -4, Minor, "{S} is getting too strong";
    Pivot 0, Never, "New government of {S} leans towards {A}";
    PivotAway 0, Never, "New government of {S} leans away from alliances";
    PivotSaved 12, Major, "{S} stood by {O} through a crisis";
    Hush 6, Minor, "{S} handled a dispute quietly";
    Memory 0, Never, "Last time still counts";
    Edited 0, Never, "Set by hand";
    Vault -12, Major, "Weapons locked in a vault";
    Gift 0, Major, "{S} made a good offer";
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub k: EK,
    pub by: Nid,
    pub about: Nid,
    pub pts: Fx,
    pub t0: i64,
    pub fade: Fade,
    pub n: u8,
}
impl Entry {
    pub fn now(&self, t: i64, cfg: &Config) -> Fx {
        let hl = match self.fade {
            Fade::Never => return self.pts,
            Fade::Minor => cfg.fade_minor_h,
            Fade::Major => cfg.fade_major_h,
        } as i64
            * HOUR;
        self.pts * Fx::ratio(t - self.t0, hl).exp2_neg()
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pair {
    pub base: Fx,
    pub score: Fx,
    pub band: Band,
    pub entries: Vec<Entry>,
    /// defence treaties both belong to
    pub treaty: u32,
    /// 0 none, 1 blockade, 2 limited strikes, 3 open war
    pub hostile: u8,
    pub aggressor: Nid,
    pub truce_until: i64,
    pub last_shot: i64,
    pub sanctions: bool,
}
pub struct Relations {
    pub n: usize,
    pub p: Vec<Pair>,
    pub pending: Vec<(Nid, Nid, Band, Band)>,
}

impl Relations {
    pub fn new(pack: &Pack) -> Relations {
        let p = pack
            .starts()
            .into_iter()
            .map(|s| Pair {
                base: Fx::int(s.score as i64),
                score: Fx::int(s.score as i64),
                band: Band::of(s.score as i64),
                entries: vec![],
                treaty: if s.score >= 25 { s.treaty } else { 0 },
                hostile: 0,
                aggressor: NONE,
                truce_until: 0,
                last_shot: -DAY,
                sanctions: false,
            })
            .collect();
        Relations { n: pack.nations.len(), p, pending: vec![] }
    }
    pub fn ix(&self, a: Nid, b: Nid) -> usize {
        pair_ix(self.n, a as usize, b as usize)
    }
    pub fn get(&self, a: Nid, b: Nid) -> &Pair {
        &self.p[self.ix(a, b)]
    }
    pub fn get_mut(&mut self, a: Nid, b: Nid) -> &mut Pair {
        let i = self.ix(a, b);
        &mut self.p[i]
    }
    pub fn score(&self, a: Nid, b: Nid) -> Fx {
        if a == b {
            Fx::int(100)
        } else {
            self.get(a, b).score
        }
    }
    pub fn s(&self, a: Nid, b: Nid) -> i64 {
        self.score(a, b).round()
    }
    pub fn band(&self, a: Nid, b: Nid) -> Band {
        if a == b {
            Band::Ally
        } else {
            self.get(a, b).band
        }
    }
    pub fn treaty(&self, a: Nid, b: Nid) -> bool {
        a != b && self.get(a, b).treaty != 0
    }

    /// Append to the ledger without any of the ripple effects. `World::act` is the usual way in.
    pub fn add(&mut self, a: Nid, b: Nid, e: Entry, cfg: &Config) {
        let t = e.t0;
        let i = self.ix(a, b);
        let p = &mut self.p[i];
        if let Some(x) =
            p.entries.iter_mut().find(|x| x.k == e.k && x.by == e.by && x.about == e.about && e.fade != Fade::Never)
        {
            // the same thing again: it piles up, but each repeat counts for less
            let v = x.now(t, cfg);
            let k = Fx::ratio(100, 100 + 35 * x.n as i64);
            x.pts = v + e.pts * k;
            x.t0 = t;
            x.n = x.n.saturating_add(1);
        } else {
            p.entries.push(e);
        }
        self.refresh(i, t, cfg);
    }
    pub fn refresh(&mut self, i: usize, t: i64, cfg: &Config) {
        let p = &mut self.p[i];
        let mut s = p.base;
        p.entries.retain(|e| e.fade == Fade::Never || e.now(t, cfg).abs().0 > ONE.0 * 2 / 5);
        for e in &p.entries {
            s += e.now(t, cfg);
        }
        p.score = s.clamp(Fx::int(-100), Fx::int(100));
        let nb = p.band.next(p.score, cfg.band_margin as i64);
        if nb != p.band {
            let old = p.band;
            p.band = nb;
            let (a, b) = self.unix(i);
            self.pending.push((a, b, old, nb));
        }
    }
    pub fn unix(&self, mut i: usize) -> (Nid, Nid) {
        for a in 0..self.n {
            let k = self.n - 1 - a;
            if i < k {
                return (a as Nid, (a + 1 + i) as Nid);
            }
            i -= k;
        }
        unreachable!()
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn hysteresis() {
        assert_eq!(Band::Ally.next(Fx::int(55), 6), Band::Ally);
        assert_eq!(Band::Ally.next(Fx::int(53), 6), Band::Friend);
        assert_eq!(Band::Friend.next(Fx::int(64), 6), Band::Friend);
        assert_eq!(Band::Friend.next(Fx::int(66), 6), Band::Ally);
        assert_eq!(Band::Ally.next(Fx::int(-17), 6), Band::Neutral);
        assert_eq!(Band::Friend.next(Fx::int(-70), 6), Band::Enemy);
        assert_eq!(Band::Neutral.next(Fx::int(-28), 6), Band::Neutral);
        assert_eq!(Band::Neutral.next(Fx::int(-32), 6), Band::Rival);
    }
}
