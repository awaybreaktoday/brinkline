//! The world pack: dated, reviewed data. Nothing in here is code.
use crate::fx::*;
use crate::geo::V3;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Nid = u8;
pub const NONE: Nid = 255;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct City {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    pub pop: u32,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Forces {
    #[serde(default)]
    pub missiles: u8,
    #[serde(default)]
    pub ships: u8,
    #[serde(default)]
    pub subs: u8,
    #[serde(default)]
    pub fighters: u8,
    #[serde(default)]
    pub bombers: u8,
}
impl Forces {
    pub fn arr(&self) -> [u8; 5] {
        [self.missiles, self.ships, self.subs, self.fighters, self.bombers]
    }
}

fn one() -> f64 {
    1.0
}
/// Signature traits are numbers, never scripts.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Mods {
    pub basing_will: u8,
    pub nfu: u8,
    pub refuse_free: u8,
    pub no_side_penalty: u8,
    pub blockade_free: u8,
    pub nukes_hidden: u8,
    pub alert_hidden: u8,
    pub scatter_full: u8,
    pub loyalty_bids: u8,
    pub hidden_sub: u8,
    pub gate: u8,
    pub no_lies: u8,
    pub never_suspected: u8,
    pub double_lease_safe: u8,
    pub apology_free: u8,
    pub quiet_channel: u8,
    pub fallout_immune: u8,
    pub launch_conf: i32,
    pub extra_income: i32,
    pub broker_bonus: i32,
    pub vote_swing: i32,
    #[serde(default = "one")]
    pub ship_rebuild_x: f64,
    #[serde(default = "one")]
    pub repair_speed_x: f64,
    #[serde(default = "one")]
    pub repair_cost_x: f64,
    pub region_trust_x: f64,
    pub distant_trust_x: f64,
    pub radar_x: f64,
    pub noise_x: f64,
    pub sub_noise_x: f64,
    pub interceptors_x: f64,
    pub lease_cost_x: f64,
    pub truce_x: f64,
    pub rearm_x: f64,
    pub aid_x: f64,
    pub attack_trust_x: f64,
    pub sonar_x: f64,
    pub intercept_p: f64,
}
impl Default for Mods {
    fn default() -> Self {
        Mods {
            basing_will: 0,
            nfu: 0,
            refuse_free: 0,
            no_side_penalty: 0,
            blockade_free: 0,
            nukes_hidden: 0,
            alert_hidden: 0,
            scatter_full: 0,
            loyalty_bids: 0,
            hidden_sub: 0,
            gate: 0,
            no_lies: 0,
            never_suspected: 0,
            double_lease_safe: 0,
            apology_free: 0,
            quiet_channel: 0,
            fallout_immune: 0,
            launch_conf: 0,
            extra_income: 0,
            broker_bonus: 0,
            vote_swing: 0,
            ship_rebuild_x: 1.0,
            repair_speed_x: 1.0,
            repair_cost_x: 1.0,
            region_trust_x: 1.0,
            distant_trust_x: 1.0,
            radar_x: 1.0,
            noise_x: 1.0,
            sub_noise_x: 1.0,
            interceptors_x: 1.0,
            lease_cost_x: 1.0,
            truce_x: 1.0,
            rearm_x: 1.0,
            aid_x: 1.0,
            attack_trust_x: 1.0,
            sonar_x: 1.0,
            intercept_p: 0.0,
        }
    }
}
/// value of a multiplier in fixed point
pub fn mx(v: f64) -> Fx {
    Fx::from_f64(v)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Trait {
    pub name: String,
    pub effect: String,
    #[serde(default)]
    pub mods: Mods,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NationDef {
    pub id: String,
    pub name: String,
    pub tier: u8,
    pub region: String,
    pub label: [f64; 2],
    pub align: f64,
    pub forces: Forces,
    #[serde(default)]
    pub nukes: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub navy_host: Option<String>,
    #[serde(default)]
    pub groups: Vec<String>,
    #[serde(default, rename = "trait", skip_serializing_if = "Option::is_none")]
    pub trait_: Option<Trait>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blurb: Option<String>,
    pub cities: Vec<City>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BaseDef {
    pub nation: String,
    pub kind: BaseKind,
    pub name: String,
    pub lat: f64,
    pub lon: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BaseKind {
    Port,
    Air,
    Radar,
    Silo,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TreatyDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub members: Vec<String>,
    pub affinity: i32,
    pub source: String,
    #[serde(default)]
    pub note: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BlocDef {
    pub group: String,
    pub affinity: i32,
    pub source: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PairDef {
    pub between: [String; 2],
    pub score: i32,
    #[serde(default)]
    pub war: bool,
    pub source: String,
    pub reviewed: String,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub treaty: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LeaseDef {
    pub host: String,
    pub tenant: String,
    pub base: String,
    #[serde(default)]
    pub units: Forces,
    pub source: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VaultDef {
    pub host: String,
    pub owner: String,
    pub packages: u8,
    pub source: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SonarDef {
    pub name: String,
    pub owner: String,
    #[serde(default)]
    pub gate: bool,
    pub a: [f64; 2],
    pub b: [f64; 2],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub pivots_per_match: i32,
    pub crises_per_match: i32,
    pub bystander_pct: i32,
    pub bystander_cap: i32,
    pub fade_minor_h: i32,
    pub fade_major_h: i32,
    pub band_margin: i32,
    pub pivot_h: i32,
    pub pivot_warning_h: i32,
    pub pivot_inherit_pct: i32,
    pub pivot_max_shift: i32,
    pub pivot_save_points: i32,
    pub match_days: i32,
    pub crisis_s_per_player: i32,
    pub crisis_s_world: i32,
    pub midnight_per_detonation_x10: i32,
    pub first_use_drop: i32,
    pub plume_h: i32,
    pub intercept_pct: i32,
    pub shots_per_missile: i32,
    pub budget_start: [i32; 5],
    pub budget_day: [i32; 5],
    /// by tier: how many points of warming, summed over the world, count as one point of standing
    pub friends_ruler: [i32; 5],
    pub interceptors: [i32; 5],
    pub will_start: i32,
    pub will_day_x10: i32,
    pub live_wars_start_paused: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pack {
    pub pack: String,
    pub nations: Vec<NationDef>,
    pub bases: Vec<BaseDef>,
    pub treaties: Vec<TreatyDef>,
    pub blocs: Vec<BlocDef>,
    pub pairs: Vec<PairDef>,
    pub leases: Vec<LeaseDef>,
    pub vaults: Vec<VaultDef>,
    pub sonar_lines: Vec<SonarDef>,
    pub config: Config,
    #[serde(default)]
    pub scenarios: Vec<crate::scenario::Scenario>,
}

/// A starting score and where it came from.
#[derive(Clone, Debug)]
pub struct Start {
    pub score: i32,
    pub source: String,
    pub treaty: u32,
    pub war: bool,
}

impl Pack {
    pub fn from_json(s: &str) -> Result<Pack, String> {
        serde_json::from_str(s).map_err(|e| e.to_string())
    }
    pub fn index(&self) -> BTreeMap<&str, usize> {
        self.nations.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect()
    }
    pub fn hash(&self) -> u64 {
        let s = serde_json::to_string(self).unwrap();
        let v: Vec<u64> = s.bytes().map(|b| b as u64).collect();
        hash(&v)
    }

    /// Members of each treaty as nation indices.
    pub fn treaty_members(&self) -> Vec<Vec<usize>> {
        let ix = self.index();
        self.treaties
            .iter()
            .map(|t| {
                let mut m: Vec<usize> = t.members.iter().filter_map(|i| ix.get(i.as_str()).copied()).collect();
                if let Some(g) = &t.group {
                    m.extend(self.nations.iter().enumerate().filter(|(_, n)| n.groups.contains(g)).map(|(i, _)| i));
                }
                m.sort();
                m.dedup();
                m
            })
            .collect()
    }
    /// Every pair's starting score. Generated from treaties, blocs, region and alignment, then overridden by hand-set pairs.
    /// Integer arithmetic only.
    pub fn starts(&self) -> Vec<Start> {
        let n = self.nations.len();
        let ix = self.index();
        let tm = self.treaty_members();
        let al: Vec<i64> = self.nations.iter().map(|x| (x.align * 100.0).round() as i64).collect();
        let lab: Vec<V3> = self.nations.iter().map(|x| V3::deg(x.label[0], x.label[1])).collect();
        let cont = |i: usize| -> &str {
            let r = &self.nations[i].region;
            r.rsplit(' ').next().unwrap_or(r)
        };
        let mut out = Vec::with_capacity(n * (n - 1) / 2);
        for i in 0..n {
            for j in i + 1..n {
                let (a, b) = (&self.nations[i], &self.nations[j]);
                let mut src: Vec<String> = vec![];
                let mut s = 24 * al[i] * al[j] / 10000;
                let mut treaty = 0u32;
                if s.abs() >= 8 {
                    src.push(format!("alignment {:+}", s));
                }
                for (k, m) in tm.iter().enumerate() {
                    if m.binary_search(&i).is_ok() && m.binary_search(&j).is_ok() {
                        treaty |= 1 << k;
                        s += self.treaties[k].affinity as i64;
                        src.push(format!("treaty {} {:+}", self.treaties[k].id, self.treaties[k].affinity));
                    }
                }
                for g in &self.blocs {
                    if a.groups.contains(&g.group) && b.groups.contains(&g.group) {
                        s += g.affinity as i64;
                        src.push(format!("bloc {} {:+}", g.group, g.affinity));
                    }
                }
                if a.region == b.region {
                    s += 6;
                } else if cont(i) == cont(j) {
                    s += 2;
                }
                if lab[i].within(lab[j], Fx::int(900)) {
                    s += 3;
                }
                // stable per-pair texture, so the neutral world is not a flat zero
                let h = hash(&[
                    a.id.bytes().fold(0, |x, c| x * 256 + c as u64),
                    b.id.bytes().fold(0, |x, c| x * 256 + c as u64),
                ]);
                s += (h % 11) as i64 - 5;
                // a landlocked navy only leases from a friend
                if a.navy_host.as_deref() == Some(&b.id) || b.navy_host.as_deref() == Some(&a.id) {
                    if s < 40 {
                        s = 40 + (h % 9) as i64;
                        src.push("navy lease, at least Friend".into());
                    }
                }
                out.push(Start { score: s.clamp(-90, 88) as i32, source: src.join(", "), treaty, war: false });
            }
        }
        for p in &self.pairs {
            if let (Some(&a), Some(&b)) = (ix.get(p.between[0].as_str()), ix.get(p.between[1].as_str())) {
                let st = &mut out[pair_ix(n, a, b)];
                st.score = p.score;
                st.war = p.war;
                st.source = p.source.clone();
            }
        }
        out
    }
    /// The gate the pipeline runs. Errors refuse the pack; warnings are printed.
    pub fn validate(&self) -> (Vec<String>, Vec<String>) {
        let (mut e, mut w) = (vec![], vec![]);
        let ix = self.index();
        if ix.len() != self.nations.len() {
            e.push("duplicate nation id".into());
        }
        if self.nations.len() > 250 {
            e.push("too many nations".into());
        }
        let geo = crate::geo::Geo::load();
        for n in &self.nations {
            if !geo.ids.contains(&n.id) {
                e.push(format!("{}: no map data", n.id));
            }
            let f = n.forces.arr();
            let want = [58, 22, 10, 6, 5][n.tier as usize - 1];
            if f.iter().map(|x| *x as i32).sum::<i32>() != want {
                e.push(format!("{}: force total is not the tier's {want}", n.id));
            }
            if f.iter().any(|x| *x == 0) {
                e.push(format!("{}: every nation starts with one unit of each class", n.id));
            }
            if n.cities.is_empty() {
                e.push(format!("{}: no city", n.id));
            }
            for k in [BaseKind::Air, BaseKind::Radar, BaseKind::Silo] {
                if !self.bases.iter().any(|b| b.nation == n.id && b.kind == k) {
                    e.push(format!("{}: no {k:?} base", n.id));
                }
            }
            let port = self.bases.iter().any(|b| b.nation == n.id && b.kind == BaseKind::Port);
            match &n.navy_host {
                None if !port => e.push(format!("{}: no port and no navy_host", n.id)),
                Some(h) if !ix.contains_key(h.as_str()) => e.push(format!("{}: unknown host {h}", n.id)),
                _ => {}
            }
        }
        let known = |id: &String, what: &str, e: &mut Vec<String>| {
            if !ix.contains_key(id.as_str()) {
                e.push(format!("{what}: unknown nation {id}"));
            }
        };
        for p in &self.pairs {
            known(&p.between[0], "pairs", &mut e);
            known(&p.between[1], "pairs", &mut e);
            if !(-100..=100).contains(&p.score) {
                e.push(format!("{:?}: score out of range", p.between));
            }
            if p.source.trim().is_empty() {
                e.push(format!("{:?}: no source", p.between));
            }
            if p.reviewed.len() != 10 {
                e.push(format!("{:?}: no review date", p.between));
            }
        }
        let ed = self.pairs.iter().filter(|p| p.source == "editorial" && p.score.abs() >= 25).count();
        if ed > 0 {
            w.push(format!(
                "{ed} hand-set pairs outside Neutral cite only `editorial` and need a real source before launch"
            ));
        }
        let n = self.nations.len();
        let st = self.starts();
        let mut k = 0;
        for i in 0..n {
            for j in i + 1..n {
                if st[k].score.abs() >= 25 && st[k].source.is_empty() {
                    e.push(format!("{}-{}: {} has no source", self.nations[i].id, self.nations[j].id, st[k].score));
                }
                k += 1;
            }
        }
        for l in &self.leases {
            known(&l.host, "leases", &mut e);
            known(&l.tenant, "leases", &mut e);
            if !self.bases.iter().any(|b| b.nation == l.host && b.name == l.base) {
                e.push(format!("lease: {} has no base {}", l.host, l.base));
            }
            if let (Some(&a), Some(&b)) = (ix.get(l.host.as_str()), ix.get(l.tenant.as_str())) {
                let s = st[pair_ix(n, a, b)].score;
                if s < 25 {
                    e.push(format!("lease {}-{}: score {s} is below Friend", l.host, l.tenant));
                }
            }
        }
        for v in &self.vaults {
            known(&v.host, "vaults", &mut e);
            known(&v.owner, "vaults", &mut e);
        }
        for s in &self.sonar_lines {
            known(&s.owner, "sonar_lines", &mut e);
        }
        if self.treaties.len() > 32 {
            e.push("at most 32 treaties".into());
        }
        for s in &self.scenarios {
            s.validate(self, &mut e);
        }
        (e, w)
    }
}
pub fn pair_ix(n: usize, a: usize, b: usize) -> usize {
    let (i, j) = if a < b { (a, b) } else { (b, a) };
    i * (2 * n - i - 1) / 2 + j - i - 1
}
