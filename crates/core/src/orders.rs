//! Everything a player can do, as data. A match is its pack, its seed and a list of these.
use crate::diplomacy::*;
use crate::fx::*;
use crate::geo::*;
use crate::pack::*;
use crate::relations::*;
use crate::world::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Tgt {
    Base(Bid),
    City(u16),
}
impl From<Tgt> for Target {
    fn from(t: Tgt) -> Target {
        match t {
            Tgt::Base(b) => Target::Base(b),
            Tgt::City(c) => Target::City(c),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum Order {
    // answers
    Answer {
        id: u32,
        opt: i32,
    },
    Vote {
        id: u32,
        yes: bool,
    },
    Launch {
        choice: u8,
        #[serde(default)]
        who: Option<Nid>,
    },
    // words
    Aid {
        to: Nid,
        amt: i32,
    },
    Apologise {
        to: Nid,
    },
    Drill {
        to: Nid,
    },
    Threaten {
        to: Nid,
    },
    Sanction {
        to: Nid,
        on: bool,
    },
    Treaty {
        to: Nid,
    },
    BreakTreaty {
        to: Nid,
    },
    Radar {
        to: Nid,
        on: bool,
    },
    Shelter {
        to: Nid,
    },
    LeaseOut {
        to: Nid,
        #[serde(default)]
        secret: bool,
    },
    LeaseAsk {
        to: Nid,
    },
    EndLease {
        host: Nid,
        tenant: Nid,
    },
    Broker {
        a: Nid,
        b: Nid,
    },
    CallVote {
        a: Nid,
        b: Nid,
    },
    // whispers
    Spy {
        on: Nid,
    },
    Leak {
        to: Nid,
        about: Nid,
    },
    Doctor {
        to: Nid,
        on: bool,
    },
    FalseFlag {
        victim: Nid,
        blame: Nid,
    },
    Decoy {
        class: Class,
        lat: f64,
        lon: f64,
    },
    // the ladder
    Step {
        to: u8,
        #[serde(default)]
        at: Option<Nid>,
    },
    StepDown,
    Brink,
    // the server, on behalf of a player whose line is down
    Away {
        on: bool,
    },
    // forces
    Move {
        units: Vec<Uid>,
        lat: f64,
        lon: f64,
        #[serde(default)]
        standing: bool,
    },
    Home {
        units: Vec<Uid>,
    },
    Rebase {
        unit: Uid,
        base: Bid,
    },
    Shadow {
        unit: Uid,
        contact: u32,
    },
    Engage {
        unit: Uid,
        contact: u32,
    },
    Exercise {
        unit: Uid,
        near: Nid,
    },
    Blockade {
        units: Vec<Uid>,
        of: Nid,
    },
    Sub {
        unit: Uid,
        knots: u8,
        deep: bool,
    },
    Array {
        unit: Uid,
        out: bool,
    },
    Ping {
        unit: Uid,
    },
    Strike {
        units: Vec<Uid>,
        target: Tgt,
        #[serde(default)]
        nuke: bool,
    },
    Cancel {
        plan: u32,
    },
    Build {
        class: Class,
    },
    Repair {
        base: Bid,
    },
    // hotline
    Call {
        to: Nid,
    },
    /// `heard` is what a language model made of the text. The server fills it in, and it is only ever an intent from the closed list
    Say {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        heard: Option<(Intent, i32)>,
    },
    Intent {
        intent: Intent,
        #[serde(default)]
        amt: i32,
    },
    Offer {
        to: Nid,
        deal: Deal,
    },
    HangUp,
    /// opened a country's page; only the lessons care
    Look {
        at: Nid,
    },
    // the clock, solo only
    Pause {
        on: bool,
    },
    Calm,
    // sandbox only
    Sandbox {
        op: Sandbox,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Sandbox {
    Score { a: Nid, b: Nid, score: i32 },
    War { a: Nid, b: Nid },
    Peace { a: Nid, b: Nid },
    Pivot { nation: Nid, partner: Nid },
    Alarm { suspect: Nid },
    Budget { amount: i32 },
    Reveal { on: bool },
    End,
}

impl Order {
    pub fn kind(&self) -> &'static str {
        use Order::*;
        match self {
            Answer { .. } => "answer",
            Brink => "brink",
            Away { .. } => "away",
            Vote { .. } => "vote",
            Launch { .. } => "launch",
            Aid { .. } => "aid",
            Apologise { .. } => "apologise",
            Drill { .. } => "drill",
            Threaten { .. } => "threaten",
            Sanction { .. } => "sanction",
            Treaty { .. } => "treaty",
            BreakTreaty { .. } => "break_treaty",
            Radar { .. } => "radar",
            Shelter { .. } => "shelter",
            LeaseOut { .. } => "lease_out",
            LeaseAsk { .. } => "lease_ask",
            EndLease { .. } => "end_lease",
            Broker { .. } => "broker",
            CallVote { .. } => "call_vote",
            Spy { .. } => "spy",
            Leak { .. } => "leak",
            Doctor { .. } => "doctor",
            FalseFlag { .. } => "false_flag",
            Decoy { .. } => "decoy",
            Step { .. } => "step",
            StepDown => "step_down",
            Move { .. } => "move",
            Home { .. } => "home",
            Rebase { .. } => "rebase",
            Shadow { .. } => "shadow",
            Engage { .. } => "engage",
            Exercise { .. } => "exercise",
            Blockade { .. } => "blockade",
            Sub { .. } => "sub",
            Array { .. } => "array",
            Ping { .. } => "ping",
            Strike { .. } => "strike",
            Cancel { .. } => "cancel",
            Build { .. } => "build",
            Repair { .. } => "repair",
            Call { .. } => "call",
            Say { .. } => "say",
            Intent { .. } => "say",
            Offer { .. } => "offer",
            HangUp => "hang_up",
            Look { .. } => "look",
            Pause { .. } => "pause",
            Calm => "calm",
            Sandbox { .. } => "sandbox",
        }
    }
    fn nations(&self) -> Vec<Nid> {
        use Order::*;
        match self {
            Aid { to, .. }
            | Apologise { to }
            | Drill { to }
            | Threaten { to }
            | Sanction { to, .. }
            | Treaty { to }
            | BreakTreaty { to }
            | Radar { to, .. }
            | Shelter { to }
            | LeaseOut { to, .. }
            | LeaseAsk { to }
            | Doctor { to, .. }
            | Call { to }
            | Offer { to, .. } => vec![*to],
            EndLease { host, tenant } => vec![*host, *tenant],
            Broker { a, b } | CallVote { a, b } => vec![*a, *b],
            Spy { on } => vec![*on],
            Leak { to, about } => vec![*to, *about],
            FalseFlag { victim, blame } => vec![*victim, *blame],
            Step { at: Some(t), .. } => vec![*t],
            Launch { who: Some(t), .. } => vec![*t],
            Exercise { near, .. } => vec![*near],
            Blockade { of, .. } => vec![*of],
            Sandbox { op } => match op {
                self::Sandbox::Score { a, b, .. } | self::Sandbox::War { a, b } | self::Sandbox::Peace { a, b } => {
                    vec![*a, *b]
                }
                self::Sandbox::Pivot { nation, partner } => vec![*nation, *partner],
                self::Sandbox::Alarm { suspect } => vec![*suspect],
                _ => vec![],
            },
            _ => vec![],
        }
    }
}
const OK: &str = "";

impl World {
    fn mine(&self, h: Nid, u: Uid) -> Result<(), String> {
        let x = self.units.get(u as usize).ok_or("No such unit")?;
        if x.owner != h {
            return Err("Not your unit".into());
        }
        if !x.alive() {
            return Err("That unit is gone".into());
        }
        Ok(())
    }
    fn contact(&self, h: Nid, no: u32) -> Result<Uid, String> {
        self.contacts.get(&h).and_then(|c| c.iter().find(|c| c.no == no)).map(|c| c.uid).ok_or("Contact lost".into())
    }
    fn spot(lat: f64, lon: f64) -> Result<V3, String> {
        if lat.is_finite() && lon.is_finite() && lat.abs() <= 90.0 && lon.abs() <= 540.0 {
            Ok(V3::deg(lat, lon))
        } else {
            Err("Nowhere".into())
        }
    }

    /// Orders are checked here, whoever sends them. The reply is a line for the player.
    pub fn order(&mut self, h: Nid, o: &Order) -> Result<String, String> {
        let r = self.carry_out(h, o);
        if r.is_ok() {
            self.tell(h, o);
        }
        r
    }
    /// The other end may be a person. They hear about it the way a leader would
    fn tell(&mut self, h: Nid, o: &Order) {
        let me = self.the(h);
        let at = Some(self.capital(h));
        let (to, tone, title, text) = match o {
            Order::Aid { to, amt } => (*to, "blue", "Aid", format!("{me} sends you {amt} Budget")),
            Order::Apologise { to } => (*to, "blue", "Apology", format!("{me} apologises to you in public")),
            Order::Radar { to, on: true } => (*to, "blue", "Radar", format!("{me} shares its radar picture with you")),
            Order::Radar { to, .. } => (*to, "orange", "Radar", format!("{me} has cut you off from its radar")),
            Order::Sanction { to, on: false } => (*to, "blue", "Sanctions", format!("{me} lifts its sanctions on you")),
            Order::Shelter { to } => (*to, "blue", "Shelter", format!("{me} takes your government in")),
            Order::EndLease { host, .. } if *host != h => {
                (*host, "orange", "Lease", format!("{me} has ended the lease between you"))
            }
            _ => return,
        };
        self.alert(to, tone, title, text, at, h, false);
    }
    fn carry_out(&mut self, h: Nid, o: &Order) -> Result<String, String> {
        if self.over {
            return Err("The match is over".into());
        }
        if o.nations().iter().any(|x| *x >= self.count()) {
            return Err("No such country".into());
        }
        let solo = self.setup.players.len() <= 1;
        let exile = self.n(h).exile;
        if exile
            && matches!(
                o,
                Order::Move { .. }
                    | Order::Strike { .. }
                    | Order::Step { .. }
                    | Order::Build { .. }
                    | Order::LeaseOut { .. }
                    | Order::Repair { .. }
            )
        {
            return Err("A government in exile has no forces to move".into());
        }
        let r = self.obey(h, o, solo)?;
        self.orders_seen.insert(o.kind());
        Ok(r)
    }
    fn obey(&mut self, h: Nid, o: &Order, solo: bool) -> Result<String, String> {
        use Order::*;
        let ok = |s: &str| Ok(s.to_string());
        let now = self.now;
        // buttons for diplomacy cannot be mashed: repeats of the same act fade, and some have a cooldown
        match o {
            Answer { id, opt } => {
                if !(0..6).contains(opt) {
                    return Err("No such answer".into());
                }
                self.answer(h, *id, *opt)?;
                ok(OK)
            }
            Vote { id, yes } => {
                let m = self.motions.iter_mut().find(|m| m.id == *id).ok_or("That vote is over")?;
                m.votes.insert(h, *yes);
                self.nm(h).votes_cast += 1;
                ok("Vote cast")
            }
            Launch { choice, who } => {
                self.launch_choice(h, *choice, who.unwrap_or(NONE))?;
                ok(OK)
            }
            Aid { to, amt } => {
                self.other(h, *to)?;
                if !(5..=500).contains(amt) {
                    return Err("Between 5 and 500".into());
                }
                self.spend(h, *amt, 0)?;
                self.gain(*to, *amt, 0);
                let x = self.aid_x(*to, *amt);
                self.act_x(h, *to, EK::AidGiven, NONE, x);
                let (a, b) = (self.the(h), self.the(*to));
                self.log("aid", format!("{a} sends {amt} in aid to {b}"), Some(self.capital(*to)), false, h, *to);
                Ok(format!("{amt} on its way to {b}"))
            }
            Apologise { to } => {
                self.other(h, *to)?;
                let c = if self.md(h).apology_free > 0 { 0 } else { 5 };
                self.spend(h, 0, c)?;
                self.apology(h, *to);
                ok("The apology is on every front page")
            }
            Drill { to } => {
                self.other(h, *to)?;
                if self.rel.get(h, *to).entries.iter().any(|e| e.k == EK::Drill && now - e.t0 < DAY) {
                    return Err("You held one with them today".into());
                }
                if self.rel.s(h, *to) < 10 {
                    return Err("They will not train with you yet".into());
                }
                self.spend(h, 10, 0)?;
                if self.human(*to) {
                    self.ask(*to, PK::Drill, h, NONE, 0, 14, Some(self.capital(h)), NONE);
                    return ok("Invitation sent");
                }
                if self.rng.pct(45 + self.rel.s(h, *to) as i32 / 2) {
                    self.act(h, *to, EK::Drill, NONE);
                    ok("The exercise is under way")
                } else {
                    self.act(*to, h, EK::DrillRefused, NONE);
                    ok("They found a reason not to come")
                }
            }
            Threaten { to } => {
                self.other(h, *to)?;
                if self.human(*to) {
                    self.spend(h, 0, 3)?;
                    self.act(h, *to, EK::Threat, NONE);
                    self.ask(*to, PK::Ultimatum, h, NONE, 1, 12, Some(self.capital(h)), NONE);
                    return ok("Ultimatum sent");
                }
                let y = self.threaten(h, *to)?;
                Ok(if y {
                    format!("{} backs down", self.name(*to))
                } else {
                    format!("{} calls your bluff", self.name(*to))
                })
            }
            Sanction { to, on } => {
                self.other(h, *to)?;
                if *on {
                    if self.rel.get(h, *to).sanctions {
                        return Err("Already in force".into());
                    }
                    self.sanction(h, *to);
                    ok("Sanctions in force")
                } else {
                    self.rel.get_mut(h, *to).sanctions = false;
                    self.entry(h, *to, EK::Hush, h, NONE, Fx::int(5));
                    ok("Sanctions lifted")
                }
            }
            Treaty { to } => {
                self.other(h, *to)?;
                if self.rel.treaty(h, *to) {
                    return Err("You already have one".into());
                }
                if self.human(*to) {
                    self.ask(*to, PK::Treaty, h, NONE, 0, 24, Some(self.capital(h)), NONE);
                    return ok("Draft sent");
                }
                let v = self.weigh(*to, h, &Deal { want: vec![Want::Treaty], ..Default::default() });
                if self.rng.pct(v.pct) {
                    self.sign(h, *to);
                    ok("Signed")
                } else {
                    self.entry(h, *to, EK::DrillRefused, *to, NONE, Fx::int(-1));
                    Err(v.blocker.unwrap_or("They are not ready to sign".into()))
                }
            }
            BreakTreaty { to } => {
                self.other(h, *to)?;
                if !self.rel.treaty(h, *to) {
                    return Err("There is no treaty".into());
                }
                self.spend(h, 0, 20)?;
                self.break_treaty(h, *to);
                ok("The treaty is void")
            }
            Radar { to, on } => {
                self.other(h, *to)?;
                if *on {
                    if self.n(h).radar_to.contains(to) {
                        return Err("Already shared".into());
                    }
                    self.nm(h).radar_to.push(*to);
                    self.nm(h).deaf_to.retain(|x| x != to);
                    if !self
                        .rel
                        .get(h, *to)
                        .entries
                        .iter()
                        .any(|e| e.k == EK::RadarShared && e.by == h && now - e.t0 < 2 * DAY)
                    {
                        self.act(h, *to, EK::RadarShared, NONE);
                    }
                    ok("They see what you see")
                } else {
                    self.nm(h).radar_to.retain(|x| x != to);
                    if !self.n(h).deaf_to.contains(to) {
                        self.nm(h).deaf_to.push(*to);
                    }
                    self.act(h, *to, EK::RadarOff, NONE);
                    ok("Their screens go dark")
                }
            }
            Shelter { to } => {
                self.other(h, *to)?;
                if !self.n(*to).exile {
                    return Err("Their government is still at home".into());
                }
                if self.n(*to).shelter == h {
                    return Err("They are already your guests".into());
                }
                self.spend(h, 15, 0)?;
                self.nm(*to).shelter = h;
                self.act(h, *to, EK::Shelter, NONE);
                ok("They are your guests now")
            }
            LeaseOut { to, secret } => {
                self.other(h, *to)?;
                let b = self.port_of(h).ok_or("You have nothing to rent")?;
                if self.leases.iter().any(|l| l.on && l.host == h && l.tenant == *to && l.base == b) {
                    return Err("They already have it".into());
                }
                if self.human(*to) {
                    return Err("Send it as an offer from the hotline panel".into());
                }
                if self.rel.s(h, *to) < -24 {
                    return Err("They do not trust your harbour".into());
                }
                let fee = (self.cfg().budget_day[self.tier(*to) as usize - 1] / 8).max(3);
                let want = 40 + self.rel.s(h, *to) as i32 / 2 + if self.tier(*to) <= 2 { 20 } else { 0 };
                if self.rng.pct(want) {
                    self.lease(h, *to, Some(b), fee, 10, *secret);
                    Ok(format!("{} pays {fee} a day", self.name(*to)))
                } else {
                    Err("They do not need it today".into())
                }
            }
            LeaseAsk { to } => {
                self.other(h, *to)?;
                let fee = 6;
                let d = Deal { want: vec![Want::Port], aid: 0, ..Default::default() };
                let v = self.weigh(*to, h, &d);
                if let Some(b) = v.blocker {
                    return Err(b);
                }
                if self.human(*to) {
                    self.ask(*to, PK::LeaseBid, h, NONE, fee, 22, Some(self.capital(h)), NONE);
                    return ok("Asked");
                }
                if self.rng.pct(v.pct) {
                    let b = self.port_of(*to);
                    self.lease(*to, h, b, fee, 10, false);
                    ok("You have a port")
                } else {
                    self.entry(h, *to, EK::Insult, h, NONE, Fx::int(-1));
                    Err(v.reasons.first().map_or("Not for that".into(), |r| format!("Not for nothing. {r}")))
                }
            }
            EndLease { host, tenant } => {
                if *host != h && *tenant != h {
                    return Err("Not your lease".into());
                }
                let k = self
                    .leases
                    .iter()
                    .position(|l| l.on && l.host == *host && l.tenant == *tenant)
                    .ok_or("No such lease")?;
                if *host == h {
                    self.act(h, *tenant, EK::LeaseEnded, NONE);
                }
                self.end_lease(k, false);
                ok("The lease is over")
            }
            Broker { a, b } => {
                let p = self.broker_pct(h, *a, *b)?;
                self.spend(h, 0, 8)?;
                if self.human(*a) || self.human(*b) {
                    for (x, y) in [(*a, *b), (*b, *a)] {
                        if self.human(x) {
                            self.ask(x, PK::Truce, y, NONE, 0, 8, Some(self.capital(h)), h);
                        }
                    }
                    return ok("Terms sent to both sides");
                }
                if self.rng.pct(p) {
                    self.truce(*a, *b, h);
                    ok("The guns stop")
                } else {
                    ok("Both delegations left by different doors")
                }
            }
            CallVote { a, b } => {
                self.motion(h, *a, *b)?;
                ok("The Assembly votes in three hours")
            }
            Spy { on } => {
                self.other(h, *on)?;
                let lv = self.n(h).intel.get(on).copied().unwrap_or(0);
                if lv >= 3 {
                    return Err("You already know all there is to know".into());
                }
                self.spend(h, 14 + lv as i32 * 10, 0)?;
                let caught = self.rng.pct(if self.md(h).never_suspected > 0 { 2 } else { 13 + self.tier(h) as i32 });
                if caught {
                    self.act(h, *on, EK::Spy, NONE);
                    self.nm(h).lies += 1;
                    ok("Your agent has been arrested")
                } else {
                    self.nm(h).intel.insert(*on, lv + 1);
                    if let Some(p) = &self.n(*on).pivot {
                        let b = self.the(p.partner);
                        let c = self.capital(*on);
                        let nm = self.name(*on).to_string();
                        self.alert(
                            h,
                            "orange",
                            "Intelligence",
                            format!("{nm}'s government is talking to {b}"),
                            Some(c),
                            *on,
                            true,
                        );
                    }
                    ok("Your people are in place")
                }
            }
            Leak { to, about } => {
                self.other(h, *to)?;
                if about == to || *about == h {
                    return Err("Leak about somebody else".into());
                }
                let lv = self.n(h).intel.get(about).copied().unwrap_or(0);
                if lv == 0 {
                    return Err("You know nothing worth leaking. Spy on them first".into());
                }
                self.spend(h, 0, 4)?;
                self.nm(h).intel.insert(*about, lv - 1);
                self.act(h, *to, EK::Leaked, NONE);
                let pts = Fx::int(if self.rel.s(*about, *to) > 24 { -16 } else { -9 });
                self.entry(*about, *to, EK::Spy, *about, NONE, pts);
                let risk = self.lie_risk(h, "leak");
                if self.rng.pct(risk) {
                    self.caught(h, *about, 5, "the leak came from you");
                    return ok("It worked. They know it was you");
                }
                ok("Nobody will ever know who told them")
            }
            Doctor { to, on } => {
                self.other(h, *to)?;
                if *on {
                    if !self.friend(h, *to) && !self.n(h).radar_to.contains(to) {
                        return Err("You do not share a picture with them".into());
                    }
                    if self.n(h).doctored.contains(to) {
                        return Err("Already doctored".into());
                    }
                    self.spend(h, 10, 0)?;
                    self.nm(h).doctored.push(*to);
                    self.nm(h).lies += 1;
                    ok("Something is missing from their screens")
                } else {
                    self.nm(h).doctored.retain(|x| x != to);
                    ok("Their picture is honest again")
                }
            }
            FalseFlag { victim, blame } => {
                self.false_flag(h, *victim, *blame)?;
                ok("It is done. Nobody saw")
            }
            Decoy { class, lat, lon } => self.decoy(h, *class, World::spot(*lat, *lon)?),
            Step { to, at } => {
                let t = at.unwrap_or(NONE);
                self.climb(h, *to, t)?;
                ok(OK)
            }
            StepDown => {
                self.step_down(h)?;
                ok("A step back")
            }
            Brink => {
                self.brink(h)?;
                ok("The whole world heard that")
            }
            Away { on } => {
                if self.n(h).away != *on {
                    self.nm(h).away = *on;
                    let me = self.the(h);
                    for o in self.humans() {
                        if o != h {
                            self.alert(
                                o,
                                "grey",
                                "Line down",
                                if *on {
                                    format!("{me} is not answering. Its staff will keep the lights on")
                                } else {
                                    format!("{me} is back on the line")
                                },
                                None,
                                h,
                                false,
                            );
                        }
                    }
                }
                ok(OK)
            }
            Move { units, lat, lon, standing } => {
                let p = World::spot(*lat, *lon)?;
                if units.is_empty() || units.len() > 60 {
                    return Err("Choose some units".into());
                }
                let mut err = None;
                let mut n = 0;
                for u in units {
                    self.mine(h, *u)?;
                    if *standing && self.units[*u as usize].class.air() {
                        self.units[*u as usize].standing = Some(p);
                    }
                    match self.send(*u, p, Task::Move(p)) {
                        Ok(()) => n += 1,
                        Err(e) => {
                            err = Some(e);
                        }
                    }
                }
                if n == 0 {
                    Err(err.unwrap_or_default())
                } else {
                    ok(OK)
                }
            }
            Home { units } => {
                for u in units.iter().take(60) {
                    self.mine(h, *u)?;
                    self.units[*u as usize].standing = None;
                    self.go_home(*u);
                }
                ok(OK)
            }
            Rebase { unit, base } => {
                self.mine(h, *unit)?;
                if *base as usize >= self.bases.len() || !self.can_use(h, *base) {
                    return Err("You have no right to use that base".into());
                }
                if self.bases[*base as usize].kind != self.units[*unit as usize].class.base() {
                    return Err("Wrong kind of base".into());
                }
                self.ready(*unit)?;
                let old = self.units[*unit as usize].home;
                self.units[*unit as usize].home = *base;
                let x = &self.units[*unit as usize];
                if x.class.air()
                    && !x.pos.within(
                        self.bases[*base as usize].pos,
                        Fx::int(if x.class == Class::Fighter { 2400 } else { 12_000 }),
                    )
                {
                    self.units[*unit as usize].home = old;
                    return Err("Too far to ferry".into());
                }
                if self.units[*unit as usize].class == Class::Missile {
                    self.units[*unit as usize].home = old;
                    return Err("Batteries do not move".into());
                }
                let u = &mut self.units[*unit as usize];
                if u.at.take().is_some() {
                    u.launched = now;
                }
                self.go_home(*unit);
                ok(OK)
            }
            Shadow { unit, contact } | Engage { unit, contact } => {
                self.mine(h, *unit)?;
                let c = self.contact(h, *contact)?;
                let hot = matches!(o, Engage { .. });
                let cls = self.units[*unit as usize].class;
                if cls == Class::Missile {
                    return Err("Batteries do not move".into());
                }
                let p = self.contacts[&h].iter().find(|x| x.uid == c).unwrap().pos;
                if hot {
                    let own = self.units.get(c as usize).map_or(NONE, |u| u.owner);
                    let known = self.contacts[&h].iter().find(|x| x.uid == c).map_or(false, |x| x.conf >= Fx::int(60));
                    if known && own != NONE && self.friend(h, own) {
                        return Err("That is a friend".into());
                    }
                }
                self.send(*unit, p, if hot { Task::Engage(c) } else { Task::Shadow(c) })?;
                ok(if hot { "Weapons free" } else { "Following" })
            }
            Exercise { unit, near } => {
                self.other(h, *near)?;
                self.mine(h, *unit)?;
                let x = &self.units[*unit as usize];
                if x.class != Class::Bomber {
                    return Err("Bombers only".into());
                }
                let c = self.capital(*near);
                let d = x.pos.km(c);
                if d < Fx::int(300) {
                    return Err("Too close to make a show of it".into());
                }
                let at = c.slerp(x.pos, Fx::int(420).min(d) / d);
                self.send(*unit, at, Task::Exercise { at, near: *near })?;
                if !self.human(*near) {
                    self.act_x(h, *near, EK::Buzzed, NONE, Fx::ratio(1, 2));
                }
                self.tension_add(4);
                ok("Nobody can tell it from an attack")
            }
            Blockade { units, of } => {
                self.other(h, *of)?;
                if self.n(h).step < 2 || self.n(h).target != *of {
                    return Err("Climb to Blockade against them first".into());
                }
                let p = self.port_of(*of).map_or(self.capital(*of), |b| self.bases[b as usize].pos);
                let p = self.geo.sea_near(p).ok_or("They have no coast")?;
                for u in units.iter().take(40) {
                    self.mine(h, *u)?;
                    if self.units[*u as usize].class == Class::Ship {
                        self.send(*u, p, Task::Blockade(*of))?;
                    }
                }
                ok(OK)
            }
            Sub { unit, knots, deep } => {
                self.mine(h, *unit)?;
                if self.units[*unit as usize].class != Class::Sub || ![5, 12, 20].contains(knots) {
                    return Err("Submarines run at 5, 12 or 20 knots".into());
                }
                let x = &mut self.units[*unit as usize];
                x.knots = *knots;
                x.deep = *deep;
                ok(OK)
            }
            Array { unit, out } => {
                self.mine(h, *unit)?;
                if self.units[*unit as usize].class != Class::Ship {
                    return Err("Ships only".into());
                }
                self.units[*unit as usize].array = *out;
                ok(OK)
            }
            Ping { unit } => {
                self.mine(h, *unit)?;
                self.ping(*unit)
            }
            Strike { units, target, nuke } => self.strike(h, units, (*target).into(), *nuke),
            Cancel { plan } => {
                let k = self.plans.iter().position(|p| p.id == *plan && p.by == h).ok_or("Too late")?;
                if self.plans[k].items.iter().any(|i| i.2) {
                    self.plans[k].items.retain(|i| i.2);
                    return ok("The rest are recalled");
                }
                self.plans.remove(k);
                ok("Stood down")
            }
            Build { class } => {
                self.build(h, *class)?;
                ok("Ordered")
            }
            Repair { base } => {
                if *base as usize >= self.bases.len() {
                    return Err("No such base".into());
                }
                self.repair(h, *base)?;
                ok("Crews are on the way")
            }
            Call { to } => {
                self.other(h, *to)?;
                self.call(h, *to)?;
                ok(OK)
            }
            Say { text, heard } => {
                let (i, a) = heard.map(|(i, a)| (i, a.clamp(0, 500))).unwrap_or_else(|| crate::voice::parse(text));
                self.say(h, i, a, text)?;
                ok(OK)
            }
            Intent { intent, amt } => {
                self.say(h, *intent, (*amt).clamp(0, 500), "")?;
                ok(OK)
            }
            Offer { to, deal } => {
                self.other(h, *to)?;
                if deal.want.iter().any(|w| matches!(w, Want::Sanction(t) if *t >= self.count())) {
                    return Err("No such country".into());
                }
                self.offer(h, *to, deal.clone())?;
                ok(OK)
            }
            HangUp => {
                self.calls.remove(&h);
                ok(OK)
            }
            Look { .. } => ok(OK),
            Pause { on } => {
                if !solo {
                    return Err("Nobody can pause a shared match".into());
                }
                self.paused = *on;
                ok(OK)
            }
            Calm => {
                if !solo {
                    return Err("The clock belongs to everyone".into());
                }
                if !self.warnings.is_empty() || self.salvos.iter().any(|s| s.victim == h && s.real) {
                    return Err("Something is in the air".into());
                }
                self.mode = Mode::Calm;
                self.why_clock.clear();
                self.hold_until = self.real;
                self.calm_until = self.real + 25_000;
                ok("Back to calm")
            }
            Sandbox { op } => {
                if self.setup.mode != "sandbox" {
                    return Err("Sandbox only".into());
                }
                self.sandbox(h, op)
            }
        }
    }
    fn other(&self, h: Nid, o: Nid) -> Result<(), String> {
        if h == o {
            Err("That is you".into())
        } else {
            Ok(())
        }
    }
    /// Weapons at a base or city. Needs the political step first, and says so.
    fn strike(&mut self, h: Nid, us: &[Uid], t: Target, nuke: bool) -> Result<String, String> {
        match t {
            Target::Base(b) if b as usize >= self.bases.len() => return Err("No such base".into()),
            Target::City(c) if c as usize >= self.cities.len() => return Err("No such city".into()),
            _ => {}
        }
        let v = self.target_nation(t);
        self.other(h, v)?;
        if us.len() > 40 {
            return Err("Too many units".into());
        }
        if nuke {
            if self.n(h).step < 6 || (self.n(h).step == 6 && self.detonations == 0 && self.n(h).nukes_used > 3) {
                return Err("Climb to First use before a nuclear order".into());
            }
        } else if !self.may_strike(h, v) {
            return Err(format!("Needs a limited strike or open war against {}", self.the(v)));
        }
        let war = self.at_war(h, v) && (self.rel.get(h, v).hostile >= 3 || self.rel.get(h, v).aggressor == v);
        if !nuke && !war && self.n(h).strikes_left == 0 {
            return Err("That was your one strike. Open war is the next step".into());
        }
        let mut p = self.make_plan(h, us, t, nuke)?;
        p.id = self.fresh();
        let eta = (p.arrive - self.now) / MIN;
        self.plans.push(p);
        if !nuke && !war {
            self.nm(h).strikes_left -= 1;
        }
        Ok(format!("Everything lands together in {} h {:02} min", eta / 60, eta % 60))
    }
    fn decoy(&mut self, h: Nid, c: Class, p: V3) -> Result<String, String> {
        if !(c.sea() || c == Class::Bomber) {
            return Err("Decoys look like ships, submarines or bombers".into());
        }
        if c.sea() && !self.geo.is_sea(p) {
            return Err("That is dry land".into());
        }
        if self.decoys.iter().filter(|d| d.by == h && d.until > self.now).count() >= 3 {
            return Err("Three at a time".into());
        }
        self.spend(h, 9, 0)?;
        let risk = self.lie_risk(h, "decoy");
        self.nm(h).lies += 1;
        let id = DECOY0 + self.decoys.len() as Uid;
        self.decoys.push(Decoy { by: h, class: c, pos: p, until: self.now + 30 * HOUR, from: p });
        let me = self.the(h);
        let pl = self.whereabouts(p);
        self.log("decoy", format!("{me} drops a decoy {pl}"), Some(p), true, h, NONE);
        // whoever is close and unfriendly comes to look
        let t = (0..self.count())
            .filter(|o| {
                *o != h
                    && !self.human(*o)
                    && !self.n(*o).exile
                    && self.rel.band(h, *o) <= Band::Neutral
                    && self.fleet_near(*o, p)
            })
            .min_by_key(|o| (self.rel.s(h, *o), *o));
        let Some(t) = t else { return Ok("Nobody close enough to be fooled".into()) };
        let tn = self.the(t);
        if self.rng.pct(risk) {
            self.caught(h, t, 5, "the contact was a decoy");
            return Ok(format!("{tn} was not fooled"));
        }
        let us: Vec<Uid> = self
            .units_of(t)
            .filter(|(_, u)| u.class == Class::Ship && u.usable() && u.pos.within(p, Fx::int(2500)))
            .map(|x| x.0)
            .take(2)
            .collect();
        let n = us.len();
        for u in us {
            let _ = self.send(u, p, Task::Shadow(id));
        }
        Ok(format!("{tn} sends {n} ship group{} to look", if n == 1 { "" } else { "s" }))
    }
    fn fleet_near(&self, o: Nid, p: V3) -> bool {
        self.units_of(o).any(|(_, u)| u.class == Class::Ship && u.usable() && u.pos.within(p, Fx::int(2500)))
    }
    fn sandbox(&mut self, h: Nid, op: &Sandbox) -> Result<String, String> {
        match op {
            self::Sandbox::Score { a, b, score } => {
                self.other(*a, *b)?;
                let d = Fx::int((*score).clamp(-100, 100) as i64) - self.rel.score(*a, *b);
                self.entry(*a, *b, EK::Edited, NONE, NONE, d);
            }
            self::Sandbox::War { a, b } => {
                self.other(*a, *b)?;
                if self.rel.treaty(*a, *b) {
                    self.break_treaty(*a, *b);
                }
                self.nm(*a).step = 4;
                self.nm(*a).target = *b;
                self.war(*a, *b);
            }
            self::Sandbox::Peace { a, b } => {
                self.other(*a, *b)?;
                self.truce(*a, *b, NONE);
                self.rel.get_mut(*a, *b).hostile = 0;
            }
            self::Sandbox::Pivot { nation, partner } => {
                self.other(*nation, *partner)?;
                if self.human(*nation) {
                    return Err("Your own government is steady".into());
                }
                self.start_pivot(*nation, *partner, None);
            }
            self::Sandbox::Alarm { suspect } => {
                self.other(h, *suspect)?;
                self.false_alarm(h, *suspect);
            }
            self::Sandbox::Budget { amount } => {
                let a = (*amount).clamp(0, 5000);
                let n = self.nm(h);
                n.budget += Fx::int(a as i64);
                n.will = Fx::int(100);
            }
            self::Sandbox::Reveal { on } => {
                self.reveal_all = *on;
            }
            self::Sandbox::End => {
                self.finish();
            }
        }
        Ok(String::new())
    }
}
