//! What one player may see. The only way out of the simulation: nothing leaves here that its reader should not know.
use crate::agenda;
use crate::ballistic::Arc;
use crate::diplomacy::*;
use crate::fx::*;
use crate::geo::*;
use crate::nuclear::{group, STEPS};
use crate::pack::*;
use crate::relations::*;
use crate::voice;
use crate::world::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

fn r3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}
fn ll(p: V3) -> Value {
    let (a, b) = p.ll();
    json!([r3(a), r3(b)])
}
fn r1(v: Fx) -> f64 {
    (v.f64() * 10.0).round() / 10.0
}
fn who(n: Nid) -> Value {
    if n == NONE {
        Value::Null
    } else {
        json!(n)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "q", rename_all = "snake_case", deny_unknown_fields)]
pub enum Query {
    Static,
    Nation {
        id: Nid,
    },
    Ledger {
        a: Nid,
        b: Nid,
    },
    Rels {
        id: Nid,
    },
    Offer {
        to: Nid,
        deal: Deal,
    },
    Plan {
        units: Vec<Uid>,
        target: crate::orders::Tgt,
        #[serde(default)]
        nuke: bool,
    },
    Targets {
        of: Nid,
    },
    Costs {
        at: Nid,
    },
    Reveal,
    Trace {
        #[serde(default)]
        text: String,
        #[serde(default)]
        nation: String,
    },
}

fn opt(label: &str, note: &str) -> Value {
    json!({"label": label, "note": note})
}
fn cost(b: i32, w: i32) -> String {
    match (b, w) {
        (0, 0) => String::new(),
        (b, 0) => format!("{b} Budget"),
        (0, w) => format!("{w} Will"),
        (b, w) => format!("{b} Budget, {w} Will"),
    }
}

impl World {
    /// The question as the player reads it.
    pub fn prompt_card(&self, p: &Prompt) -> Value {
        let h = p.to;
        let f = if p.from == NONE { String::new() } else { self.the(p.from) };
        let cf = cap(&f);
        let o = if p.other == NONE { String::new() } else { self.the(p.other) };
        let a = p.amt;
        let free = self.md(h).apology_free > 0;
        let pl = p.loc.map(|l| self.whereabouts(l)).unwrap_or_default();
        let (title, text, opts): (&str, String, Vec<Value>) = match p.k {
            PK::Aid => (
                "Aid request",
                format!("{cf} asks for {a} Budget."),
                vec![
                    opt("Send it", &cost(a, 0)),
                    opt("Say no", "Politely, today"),
                    opt("Leave it", "Silence is remembered longer"),
                ],
            ),
            PK::Drill => (
                "Joint exercise",
                format!("{cf} wants to train with you."),
                vec![opt("Agree", &cost(8, 0)), opt("Decline", "A small snub")],
            ),
            PK::RadarAsk => (
                "Radar",
                format!("{cf} asks to see what your radar sees."),
                vec![opt("Share it", "They will see your gaps too"), opt("Not now", "A small snub")],
            ),
            PK::CallToArms => (
                "Call to arms",
                format!("{cf} is under attack by {o} and invokes your treaty."),
                vec![
                    opt("Stand with them", &format!("Puts you at war with {o}")),
                    opt(
                        "Refuse",
                        &if self.md(h).refuse_free > 0 {
                            "Free, for you".to_string()
                        } else {
                            format!("{}. They will not forget", cost(0, 15))
                        },
                    ),
                    opt("Say nothing", "The same as no, without the courage"),
                ],
            ),
            PK::Truce => (
                "Ceasefire",
                if p.truth != NONE {
                    format!("{} proposes a ceasefire between you and {f}.", cap(&self.the(p.truth)))
                } else {
                    format!("{cf} proposes a ceasefire.")
                },
                vec![
                    opt("Accept", "Two to four days of quiet"),
                    opt("Accept, for a price", "They may walk away"),
                    opt("Fight on", ""),
                ],
            ),
            PK::Cable => (
                "Cable cut",
                format!("A cable is severed {pl}. {cf} had a ship nearby. {cf} says it was not them."),
                vec![
                    opt("Accuse them", "Right or wrong, it stands"),
                    opt("Investigate", &format!("{}. An answer in 20 hours", cost(20, 0))),
                    opt("Let it go", "3 Will. They will notice"),
                ],
            ),
            PK::Pilot => (
                "Captured pilot",
                format!("{cf} is holding one of your pilots."),
                vec![
                    opt("Pay quietly", &cost(a, 0)),
                    opt("Demand the pilot", &format!("{}. Depends on their nerve", cost(0, 5))),
                    opt("Say nothing", "8 Will. The family will talk"),
                ],
            ),
            PK::Spy => (
                "Spy caught",
                format!("Your police have arrested a spy sent by {f}."),
                vec![
                    opt("Expel quietly", &cost(0, 3)),
                    opt("Offer a swap", "If they are honest it helps"),
                    opt("Put them on trial", "+5 Will. It ends the conversation"),
                ],
            ),
            PK::Tanker => (
                "Tanker seized",
                format!("{cf} has boarded a tanker bound for you {pl}."),
                vec![
                    opt("Send ships", "They may let go. They may not"),
                    opt("Sanctions", "Lawful, slow, bitter"),
                    opt("Pay the fee", &cost(a, 0)),
                ],
            ),
            PK::Collision => (
                "Collision",
                format!("A warship of {f} and your patrol boat have collided {pl}. Both sides have video."),
                vec![
                    opt("Hold a joint inquiry", "Nobody loses face"),
                    opt("Apologise", &if free { "Free, for you".into() } else { cost(0, 3) }),
                    opt("Blame them", "+4 Will"),
                ],
            ),
            PK::Crew => (
                "Submarine down",
                format!("A submarine of {f} is on the seabed {pl}. You have the only rescue ship in range."),
                vec![
                    opt("Rescue the crew", &format!("{}. It will shake their government", cost(10, 0))),
                    opt("Rescue and question them", "You learn something. So do they"),
                    opt("Report the position", "And do nothing"),
                ],
            ),
            PK::Fishing => (
                "Fishing dispute",
                format!("Trawlers from {f} are working inside your waters {pl}."),
                vec![
                    opt("Settle it", &cost(8, 0)),
                    opt("Escort them out", "+3 Will"),
                    opt("Ignore it", "They will be back"),
                ],
            ),
            PK::LeaseBid => {
                let rival: Vec<String> = self
                    .leases
                    .iter()
                    .filter(|l| {
                        l.on && l.host == h && l.tenant != p.from && self.rel.band(l.tenant, p.from) <= Band::Rival
                    })
                    .map(|l| self.the(l.tenant))
                    .collect();
                (
                    "Port lease",
                    format!(
                        "{cf} offers {a} Budget a day for your harbour.{}",
                        if rival.is_empty() {
                            String::new()
                        } else {
                            format!(" {} already rents it, and hates them.", cap(&rival[0]))
                        }
                    ),
                    vec![
                        opt("Lease it openly", &format!("+{a} a day")),
                        opt("Lease it in secret", "If it leaks, everyone is angry"),
                        opt("Turn them down", ""),
                    ],
                )
            }
            PK::Vote => (
                "UN Assembly",
                format!("A motion to freeze the war between {f} and {o} for six hours."),
                vec![opt("For", ""), opt("Against", ""), opt("Abstain", "")],
            ),
            PK::Bombers => {
                if a == 1 {
                    (
                        "Weapon doors open",
                        format!("The bombers from {f} are {pl}. This is not an exercise."),
                        vec![
                            opt("Stay alongside", ""),
                            opt("Warn them again", ""),
                            opt("Block them", "Risks a collision"),
                            opt("Shoot them down", ""),
                        ],
                    )
                } else {
                    (
                        "Is it an exercise?",
                        format!("{} bombers from {f} {pl}. It looks the same either way.", a.max(4)),
                        vec![
                            opt("Fly alongside", "Look at their weapon doors"),
                            opt("Warn them off", "Words only"),
                            opt("Block their path", "Risks a collision"),
                            opt("Shoot them down", "If you are wrong, you started it"),
                        ],
                    )
                }
            }
            PK::Treaty => (
                "Treaty",
                format!("{cf} offers a defence treaty."),
                vec![opt("Sign", "An attack on one is a call to both"), opt("Not yet", "")],
            ),
            PK::Ultimatum => (
                "Ultimatum",
                match a {
                    1 => format!("{cf} demands 35 Budget, or else."),
                    2 => format!("{cf} demands you stop sharing radar with {o}, or else."),
                    _ => format!("{cf} demands you pull your forces back from its coast, or else."),
                },
                vec![
                    opt("Comply", if a == 1 { "35 Budget" } else { "6 Will" }),
                    opt("Ignore it", "It may be a bluff"),
                    opt("Threaten back", &cost(0, 4)),
                ],
            ),
            PK::Shelter => (
                "Shelter",
                format!("The government of {f} asks to work from your capital."),
                vec![opt("Take them in", &cost(15, 0)), opt("Turn them away", "")],
            ),
            PK::Loyalty => (
                "A bid for your loyalty",
                format!("{cf} offers {a} Budget to be seen at its side. {} is watching.", cap(&o)),
                vec![opt("Take it", &format!("+{a} Budget, and {o} will notice")), opt("Stay between them", "")],
            ),
            PK::Broker => (
                "Peace talks",
                format!("{cf} and {o} would both sit down if you hosted."),
                vec![opt("Host the talks", &cost(0, 8)), opt("Stay out of it", "")],
            ),
            PK::Deal => {
                let d = p.deal.clone().unwrap_or_default();
                (
                    "Offer",
                    format!("{cf}: \"{}\"", voice::offer_line(self, &d)),
                    vec![opt("Accept", ""), opt("Decline", "")],
                )
            }
        };
        json!({"id": p.id, "k": p.k, "from": who(p.from), "title": title, "text": text, "opts": opts, "t0": p.t0, "until": p.until, "loc": p.loc.map(ll)})
    }
    fn task_text(&self, h: Nid, u: &Unit) -> String {
        match &u.task {
            _ if u.st == St::Interned => format!("Interned in {}", self.name(self.bases[u.home as usize].nation)),
            _ if u.st == St::Rearming && u.at.is_some() => "Rearming".into(),
            _ if u.st == St::Lost => "Destroyed".into(),
            _ if u.st == St::Spent => "Fired".into(),
            Task::Idle => format!("In {}", self.bases[u.home as usize].name),
            Task::Move(_) => "Under way".into(),
            Task::Patrol(_) => "On patrol".into(),
            Task::Shadow(t) => format!("Following {}", self.cname(h, *t)),
            Task::Engage(t) => format!("Attacking {}", self.cname(h, *t)),
            Task::Bomb { target, nuke } => {
                format!("{} to {}", if *nuke { "Nuclear strike" } else { "Strike" }, self.target_name(*target))
            }
            Task::Exercise { near, .. } => format!("Exercise near {}", self.name(*near)),
            Task::Blockade(n) => format!("Blockading {}", self.name(*n)),
            Task::Return => "Returning to base".into(),
        }
    }
    fn cname(&self, h: Nid, u: Uid) -> String {
        self.contacts
            .get(&h)
            .and_then(|v| v.iter().find(|c| c.uid == u))
            .map_or("contact".into(), |c| format!("contact {:02}", c.no))
    }
    fn step_seen(&self, h: Nid, i: Nid) -> Option<u8> {
        if h == i || self.reveal_all || self.md(i).alert_hidden == 0 {
            Some(self.n(i).step)
        } else {
            None
        }
    }
    fn pivot_seen(&self, h: Nid, i: Nid) -> u8 {
        match &self.n(i).pivot {
            None => 0,
            Some(p) => {
                if p.stage == Stage::Warning {
                    2
                } else if self.reveal_all || self.cares(h, i) >= 26 || self.n(h).intel.get(&i).copied().unwrap_or(0) > 0
                {
                    1
                } else {
                    0
                }
            }
        }
    }

    /// The five-times-a-second picture. `full` adds the slow parts: every country's band and state.
    pub fn view(&self, h: Nid, full: bool) -> Value {
        let me = self.n(h);
        let now = self.now;
        let units: Vec<Value> = self.units_of(h).filter(|(_, u)| u.st != St::Lost || now - u.until < 6 * HOUR || full).map(|(k, u)| {
            let mut v = json!({"id": k, "c": u.class, "n": u.no, "p": ll(u.pos), "st": u.st, "at": u.at, "home": u.home, "task": self.task_text(h, u), "hp": u.hp, "am": u.ammo, "nk": u.nukes});
            let m = v.as_object_mut().unwrap();
            if let Some(p) = &u.path { if u.at.is_none() { let i = p.cum.partition_point(|c| *c <= p.km); let mut r = vec![ll(u.pos)]; r.extend(p.pts[i.min(p.pts.len() - 1)..].iter().map(|x| ll(*x))); if p.left() > Fx::int(4) { m.insert("path".into(), json!(r)); m.insert("eta".into(), json!((p.left() * Fx::int(3600) / u.kmh().max(ONE)).round())); } m.insert("hd".into(), json!(r1(u.pos.bearing(*p.pts.last().unwrap()) * Fx::int(180) / PI))); } }
            if u.class == Class::Sub { m.insert("kn".into(), json!(u.knots)); m.insert("deep".into(), json!(u.deep)); m.insert("dp".into(), json!(self.geo.depth(u.pos))); } if u.class == Class::Ship { m.insert("arr".into(), json!(u.array)); m.insert("dp".into(), json!(self.geo.depth(u.pos))); } if u.class == Class::Missile { m.insert("reach".into(), json!(u.reach)); m.insert("bal".into(), json!(u.ballistic)); } if u.standing.is_some() { m.insert("sp".into(), json!(true)); } if u.until > now { m.insert("in".into(), json!(u.until - now)); } v
        }).collect();
        let mut others = vec![];
        for (k, u) in self.units.iter().enumerate() {
            if u.owner == h || !u.out() {
                continue;
            }
            let friend = self.sharing(h, u.owner) && u.class != Class::Sub;
            if friend || self.reveal_all {
                others.push(json!({"id": if self.reveal_all { json!(k) } else { Value::Null }, "o": u.owner, "c": u.class, "p": ll(u.pos)}));
            }
        }
        let contacts: Vec<Value> = self.contacts.get(&h).map_or(vec![], |v| v.iter().map(|c| {
            let real = self.units.get(c.uid as usize); let cf = c.conf.round(); let mut v = json!({"no": c.no, "conf": cf, "p": ll(c.pos), "err": c.err.round(), "t": c.t, "seen": c.seen, "src": c.src});
            let m = v.as_object_mut().unwrap(); let class = real.map(|u| u.class).or_else(|| self.decoys.get(c.uid.wrapping_sub(DECOY0) as usize).map(|d| d.class));
            if cf >= 30 { m.insert("c".into(), json!(class)); if c.track.len() > 1 { m.insert("hd".into(), json!(r1(c.heading * Fx::int(180) / PI))); m.insert("track".into(), json!(c.track.iter().map(|p| ll(*p)).collect::<Vec<_>>())); } if class == Some(Class::Sub) { m.insert("kn".into(), json!(c.knots)); m.insert("deep".into(), json!(c.deep)); } }
            if cf >= 60 { if let Some(u) = real { m.insert("o".into(), json!(u.owner)); if let Task::Exercise { .. } | Task::Bomb { .. } = u.task { m.insert("inbound".into(), json!(true)); } } }
            if cf >= 85 { if let Some(u) = real { m.insert("name".into(), json!(self.uname(c.uid))); m.insert("hp".into(), json!(u.hp)); } } v
        }).collect());
        let salvos: Vec<Value> = self.salvos.iter().filter(|s| s.real && (self.reveal_all || s.owner == h || (s.victim == h && if s.kind == SK::Cruise { s.seen.contains(&h) } else { !self.warnings.iter().any(|w| w.salvo == s.id) }) || (s.victim != h && s.kind == SK::Nuke) || (s.victim != h && s.kind == SK::Ballistic && self.sat_access(h)) || (s.victim != h && s.kind == SK::Cruise && self.friend(h, s.victim)))).map(|s| {
            let f = Fx::ratio(now - s.t0, (s.t1 - s.t0).max(1)); let (p, hh) = if s.kind == SK::Cruise { (s.from.slerp(s.to, f), ZERO) } else { let a = Arc::new(s.from.km(s.to)); let (g, hh) = a.at(f); (s.from.slerp(s.to, g), hh) };
            json!({"id": s.id, "k": s.kind, "n": s.n, "from": ll(s.from), "to": ll(s.to), "p": ll(p), "h": hh.round(), "f": r3(f.f64()), "mine": s.owner == h, "o": who(s.blame), "v": who(s.victim), "left": s.t1 - now, "ap": if s.kind == SK::Cruise { 0 } else { Arc::new(s.from.km(s.to)).apogee_km().round() }})
        }).collect();
        let warnings: Vec<Value> = self.warnings.iter().filter(|w| w.to == h && w.choice != 9).filter_map(|w| self.salvos.iter().find(|s| s.id == w.salvo).map(|s| {
            let f = Fx::ratio(now - s.t0, (s.t1 - s.t0).max(1)); let arc = Arc::new(s.from.km(s.to)); let (g, hh) = arc.at(f); let c = s.to.dest(w.offset, w.radius * Fx::ratio(3, 5)); let sus = self.name(w.suspect).to_string();
            json!({"id": w.salvo, "conf": (w.conf + Fx::int(w.reading as i64 * (now / 20_000 % 3 - 1) / 3)).round().clamp(1, 99), "from": ll(s.from), "to": ll(c), "p": ll(s.from.slerp(c, g)), "h": hh.round(), "ap": arc.apogee_km().round(), "f": r3(f.f64()), "left": w.t1 - now, "radius": w.radius.round(), "origin": self.place(s.from),
                "suspect": w.suspect, "who": if w.suspect_sure { sus } else { format!("Possibly {sus}") }, "sensors": w.sensors.iter().map(|x| json!([x.0, x.1])).collect::<Vec<_>>(), "asked": w.asked.iter().map(|x| json!([x.0, (x.1 - now).max(0), x.2])).collect::<Vec<_>>(), "called": w.called.map(|x| json!([x.0, (x.1 - now).max(0), x.2])), "choice": w.choice, "fired": w.fired, "said": w.said, "aa": me.aa})
        })).collect();
        let prompts: Vec<Value> = self.prompts.iter().filter(|p| p.to == h).map(|p| self.prompt_card(p)).collect();
        let alerts: Vec<&Alert> = {
            let v: Vec<&Alert> = self.alerts.iter().filter(|a| a.to == h).collect();
            v[v.len().saturating_sub(24)..].to_vec()
        };
        let plans: Vec<Value> = self.plans.iter().filter(|p| p.by == h).map(|p| json!({"id": p.id, "name": self.target_name(p.target), "to": ll(self.target_pos(p.target)), "arrive": p.arrive, "nuke": p.nuke, "items": p.items.iter().map(|i| json!([i.0, i.1, i.2])).collect::<Vec<_>>()})).collect();
        let call = self.calls.get(&h).map(|c| { let l = &self.n(c.with).leader; json!({"with": c.with, "leader": l.name, "title": l.title, "look": l.look, "lines": c.lines.iter().map(|x| json!([x.0, x.1])).collect::<Vec<_>>(), "counter": c.counter, "over": c.over, "adviser": c.adviser, "done": c.done, "reads": self.reads(h, c.with)}) });
        let cap_ms = self.cfg().crisis_s_per_player as i64 * 1000;
        let mut v = json!({
            "t": now, "end": self.end, "tick": self.tick_no, "mode": self.mode, "x": self.mode.x(), "why": self.why_clock, "paused": self.paused, "over": self.over, "crisis_left": (cap_ms - me.crisis_ms).max(0), "solo": self.setup.players.len() <= 1, "kind": self.setup.mode,
            "me": h, "budget": me.budget.floor(), "will": me.will.floor(), "midnight": r1(self.midnight), "income": self.income(h).round(), "step": me.step, "target": who(me.target), "strikes": me.strikes_left, "exile": me.exile, "aa": me.aa, "pk": self.packages(h), "scatter": me.scatter_until > now, "launching": self.salvos.iter().any(|s| s.kind == SK::Nuke && s.real) || !warnings.is_empty(),
            "units": units, "others": others, "contacts": contacts, "salvos": salvos, "warnings": warnings, "prompts": prompts, "alerts": alerts, "plans": plans, "call": call,
            "motions": self.motions.iter().map(|m| json!({"id": m.id, "a": m.a, "b": m.b, "by": m.by, "until": m.until, "mine": m.votes.get(&h)})).collect::<Vec<_>>(),
            "plumes": self.plumes.iter().map(|p| json!({"p": ll(p.pos), "from": ll(p.from), "age": now - p.t0})).collect::<Vec<_>>(), "storms": self.storms.iter().filter(|s| now >= s.t0).map(|s| json!({"p": ll(s.pos), "km": s.km.round()})).collect::<Vec<_>>(),
        });
        if full {
            let m = v.as_object_mut().unwrap();
            m.insert(
                "nations".into(),
                json!((0..self.count())
                    .map(|i| {
                        let n = self.n(i);
                        json!([
                            self.rel.band(h, i) as u8,
                            if i == h { 100 } else { self.rel.s(h, i) },
                            self.pivot_seen(h, i),
                            self.step_seen(h, i),
                            n.exile as u8,
                            n.human.is_some() as u8,
                            (i != h && self.at_war(h, i)) as u8
                        ])
                    })
                    .collect::<Vec<_>>()),
            );
            m.insert(
                "bases".into(),
                json!(self
                    .bases
                    .iter()
                    .enumerate()
                    .filter(|(_, b)| b.gone || (b.hp < 97 && (b.nation == h || self.sats())))
                    .map(|(k, b)| json!([k, if b.gone { -1 } else { b.hp }]))
                    .collect::<Vec<_>>()),
            );
            m.insert(
                "dead".into(),
                json!(self.cities.iter().enumerate().filter(|(_, c)| !c.alive).map(|(k, _)| k).collect::<Vec<_>>()),
            );
            m.insert(
                "leases".into(),
                json!(self
                    .leases
                    .iter()
                    .filter(|l| l.on && (l.host == h || l.tenant == h || !l.secret || self.reveal_all))
                    .map(|l| json!([
                        l.host,
                        l.tenant,
                        l.base,
                        l.fee,
                        if l.until == i64::MAX { Value::Null } else { json!(l.until) },
                        l.secret
                    ]))
                    .collect::<Vec<_>>()),
            );
            m.insert("wars".into(), json!(self.hot_wars()));
            m.insert(
                "agendas".into(),
                json!(me
                    .agendas
                    .iter()
                    .map(|a| {
                        let (ok, line) = agenda::check(self, h, *a);
                        json!({"text": agenda::text(self, *a), "ok": ok, "line": line, "about": agenda::names(*a)})
                    })
                    .collect::<Vec<_>>()),
            );
            m.insert("advice".into(), json!(self.advice(h)));
            m.insert(
                "sonar".into(),
                json!(self
                    .sonar
                    .iter()
                    .filter(|s| s.owner == h || self.sharing(h, s.owner))
                    .map(|s| json!([s.name, s.owner, ll(s.a), ll(s.b)]))
                    .collect::<Vec<_>>()),
            );
            m.insert("radar_to".into(), json!(me.radar_to));
            m.insert("eyes".into(), json!((0..self.count()).filter(|a| self.sharing(h, *a)).collect::<Vec<_>>()));
            m.insert("intel".into(), json!(me.intel));
            m.insert("doctored".into(), json!(me.doctored));
            m.insert(
                "brink".into(),
                json!(if me.brink > now {
                    me.brink - now
                } else if me.brink == 0 && self.packages(h) > 0 && self.losing(h) {
                    -1
                } else {
                    0
                }),
            );
            m.insert(
                "vaults".into(),
                json!(self
                    .vaults
                    .iter()
                    .filter(|v| v.host == h || v.owner == h)
                    .map(|v| json!([v.host, v.owner, v.n, v.locked]))
                    .collect::<Vec<_>>()),
            );
            // the timeline: what this player was told, never what really happened
            m.insert(
                "marks".into(),
                json!(self
                    .hist
                    .iter()
                    .filter(|x| !x.hidden
                        && matches!(
                            x.kind,
                            "pivot"
                                | "war"
                                | "truce"
                                | "detonation"
                                | "cable"
                                | "false_alarm"
                                | "intern"
                                | "exile"
                                | "treaty"
                        )
                        && (self.cares(h, x.by) >= 45 || self.cares(h, x.about) >= 45 || x.kind == "detonation"))
                    .map(|x| json!([x.t, x.kind, x.text]))
                    .collect::<Vec<_>>()),
            );
            if let Some(r) = &self.script {
                m.insert("crisis".into(), json!({"id": r.def.id, "title": r.def.title, "brief": r.def.brief, "step": r.step, "steps": r.def.steps.len(), "text": r.def.steps.get(r.step).map(|s| &s.text), "hint": r.def.steps.get(r.step).map(|s| &s.hint), "look": r.def.steps.get(r.step).and_then(|s| s.look), "show": r.def.steps.get(r.step).and_then(|s| s.show.clone()), "won": r.won, "win_text": if r.won == Some(true) { &r.def.win_text } else { &r.def.lose_text }, "peak": r.peak, "real": self.real}));
            }
            if self.over {
                m.insert("result".into(), json!(self.result.iter().map(|(i, s)| json!([i, s])).collect::<Vec<_>>()));
            }
        }
        v
    }
    /// what our people think of this leader, and how sure they are
    fn reads(&self, h: Nid, o: Nid) -> Value {
        let l = &self.n(o).leader;
        let lv = self.n(h).intel.get(&o).copied().unwrap_or(0) as i32 + self.ally(h, o) as i32;
        let sure = [34, 58, 80, 95, 97][lv.min(4) as usize];
        let t = [
            ("Caution", l.caution),
            ("Loyalty", l.loyalty),
            ("Greed", l.greed),
            ("Pride", l.pride),
            ("Honesty", l.honesty),
            ("Patience", l.patience),
        ];
        json!(t
            .iter()
            .enumerate()
            .map(|(k, (n, v))| {
                let off = (hash(&[h as u64, o as u64, k as u64, l.look as u64]) % 9) as i32 - 4;
                let e = (v + off * (100 - sure) / 60).clamp(0, 10);
                json!([n, e, (sure + (hash(&[k as u64, o as u64, 7]) % 9) as i32 - 4).clamp(20, 98)])
            })
            .collect::<Vec<_>>())
    }
    /// A quiet word from the staff: at most three things worth looking at.
    fn advice(&self, h: Nid) -> Vec<Value> {
        let mut v: Vec<(i32, Value)> = vec![];
        let me = self.n(h);
        for a in &me.agendas {
            let (ok, _) = agenda::check(self, h, *a);
            for x in agenda::names(*a) {
                let s = self.rel.s(h, x);
                let n = self.name(x);
                match a {
                    Agenda::KeepAlly(_) if s < 66 => v.push((
                        90 - s as i32 / 4,
                        json!({"n": x, "text": format!("{n} is slipping. {} from losing an ally", (s - 53).max(0))}),
                    )),
                    Agenda::WinFriend(_) if !ok => v.push((
                        40,
                        json!({"n": x, "text": format!("{n} needs {} more to be a friend", (31 - s).max(1))}),
                    )),
                    Agenda::HoldLease(_) if !ok => {
                        v.push((60, json!({"n": x, "text": format!("You hold no lease with {n}")})))
                    }
                    _ => {}
                }
            }
        }
        for i in 0..self.count() {
            let st = self.pivot_seen(h, i);
            if st > 0 && self.rel.band(h, i) >= Band::Friend {
                let p = self.n(i).pivot.as_ref().unwrap();
                let left = (self.cfg().pivot_h as i64 * HOUR - (self.now - p.t0)) / HOUR;
                v.push((96, json!({"n": i, "text": format!("{} is wobbling. About {left} hours to talk it round", self.name(i))})));
            }
        }
        let int = self.units_of(h).filter(|(_, u)| u.st == St::Interned).count();
        if int > 0 {
            let x = self
                .units_of(h)
                .find(|(_, u)| u.st == St::Interned)
                .map(|(_, u)| self.bases[u.home as usize].nation)
                .unwrap();
            v.push((80, json!({"n": x, "text": format!("{int} of your units are held in {}", self.name(x))})));
        }
        if me.under_attack_t > self.now - DAY {
            if let Some(e) = self.wars(h).first() {
                v.push((85, json!({"n": e, "text": format!("You are at war with {}. Call them, or call for help", self.name(*e))})));
            }
        }
        if self.now < 6 * HOUR && self.units_of(h).all(|(_, u)| u.at.is_some() || u.stealth) {
            v.push((
                50,
                json!({"n": Value::Null, "text": "Everything you own is in port. Send something out to look"}),
            ));
        }
        v.sort_by_key(|x| -x.0);
        v.into_iter().take(3).map(|x| x.1).collect()
    }

    pub fn query(&self, h: Nid, q: &Query) -> Value {
        let bad = |x: Nid| x >= self.count();
        let no = json!({"err": "No such country"});
        match q {
            Query::Static => self.statics(h),
            Query::Nation { id } => {
                if bad(*id) {
                    no
                } else {
                    self.nation_card(h, *id)
                }
            }
            Query::Ledger { a, b } => {
                if bad(*a) || bad(*b) || a == b {
                    no
                } else {
                    self.ledger(h, *a, *b)
                }
            }
            Query::Rels { id } => {
                if bad(*id) {
                    no
                } else {
                    json!((0..self.count())
                        .map(|o| json!([self.rel.band(*id, o) as u8, if o == *id { 100 } else { self.rel.s(*id, o) }]))
                        .collect::<Vec<_>>())
                }
            }
            Query::Offer { to, deal } => {
                if bad(*to)
                    || *to == h
                    || !deal.sane()
                    || deal.want.iter().any(|w| matches!(w, Want::Sanction(t) if bad(*t)))
                {
                    no
                } else if self.human(*to) {
                    json!({"pct": Value::Null, "reasons": ["Another player decides"], "line": voice::offer_line(self, deal)})
                } else {
                    let v = self.weigh(*to, h, deal);
                    let lv = self.n(h).intel.get(to).copied().unwrap_or(0) as i32; // without spies the estimate is rough, and says so
                    let fuzz = if lv >= 2 {
                        0
                    } else {
                        (hash(&[h as u64, *to as u64, self.n(*to).leader.look as u64]) % 9) as i32 - 4
                    } * (2 - lv.min(2));
                    json!({"pct": if v.blocker.is_some() { 0 } else { (v.pct + fuzz).clamp(2, 97) }, "sure": 60 + lv * 15, "reasons": v.reasons, "blocker": v.blocker, "line": voice::offer_line(self, deal), "short": self.n(h).budget < Fx::int(deal.aid as i64)})
                }
            }
            Query::Plan { units, target, nuke } => {
                let t: Target = (*target).into();
                match t {
                    Target::Base(b) if b as usize >= self.bases.len() => return no,
                    Target::City(c) if c as usize >= self.cities.len() => return no,
                    _ => {}
                }
                let v = self.target_nation(t);
                let mut items = vec![];
                let mut slow = 0;
                for u in units.iter().take(40) {
                    let Some(x) = self.units.get(*u as usize) else { continue };
                    if x.owner != h {
                        continue;
                    }
                    match self.time_to(*u, t, *nuke) {
                        Ok(d) => {
                            slow = slow.max(d);
                            items.push((*u, Ok(d)));
                        }
                        Err(e) => items.push((*u, Err(e))),
                    }
                }
                let n: i32 = items
                    .iter()
                    .filter(|i| i.1.is_ok())
                    .map(|i| {
                        let x = &self.units[i.0 as usize];
                        if *nuke {
                            1
                        } else if x.class == Class::Missile {
                            4
                        } else {
                            x.ammo as i32
                        }
                    })
                    .sum();
                let need = if *nuke {
                    if self.n(h).step >= 6 {
                        Value::Null
                    } else {
                        json!("First use")
                    }
                } else if self.may_strike(h, v) {
                    Value::Null
                } else {
                    json!("Limited strike")
                };
                json!({"name": self.target_name(t), "to": ll(self.target_pos(t)), "nation": v, "total": slow, "missiles": n, "need": need, "items": items.iter().map(|(u, r)| match r { Ok(d) => json!({"u": u, "fly": d, "wait": slow - d}), Err(e) => json!({"u": u, "err": e}) }).collect::<Vec<_>>(), "seen": match t { Target::Base(b) => json!(self.bases[b as usize].seen.filter(|_| self.sat_access(h)).map(|s| json!({"age": self.now - s.0, "c": s.1}))), _ => Value::Null }})
            }
            Query::Targets { of } => {
                if bad(*of) {
                    no
                } else {
                    json!({"bases": self.bases_of(*of).filter(|(_, b)| !b.gone).map(|(k, b)| json!({"id": k, "k": b.kind, "name": b.name, "p": ll(b.pos), "hp": if self.sats() { json!(b.hp) } else { Value::Null }, "seen": b.seen.filter(|_| self.sat_access(h)).map(|s| json!({"age": self.now - s.0, "c": s.1}))})).collect::<Vec<_>>(), "cities": self.cities.iter().enumerate().filter(|(_, c)| c.nation == *of && c.alive).map(|(k, c)| json!({"id": k, "name": c.name, "pop": c.pop, "p": ll(c.pos)})).collect::<Vec<_>>()})
                }
            }
            Query::Costs { at } => {
                let t = if bad(*at) { NONE } else { *at };
                json!({"steps": (1..=7u8).map(|s| match self.climb_cost(h, s, t) { Ok(c) => json!({"name": STEPS[s as usize], "will": c, "ok": self.n(h).will >= Fx::int(c as i64)}), Err(e) => json!({"name": STEPS[s as usize], "err": e}) }).collect::<Vec<_>>(), "now": self.n(h).step,
                "threat": if t == NONE || t == h { Value::Null } else { json!(self.threat_pct(h, t)) }, "false_flag": self.lie_risk(h, "false_flag"), "decoy": self.lie_risk(h, "decoy"), "leak": self.lie_risk(h, "leak"), "doctor": self.lie_risk(h, "doctor") / 3, "spy": 13 + self.tier(h) as i32, "spy_cost": 14 + self.n(h).intel.get(&t).copied().unwrap_or(0) as i32 * 10})
            }
            Query::Reveal => {
                if self.over {
                    self.reveal()
                } else {
                    json!({"err": "Not until the end"})
                }
            }
            Query::Trace { text, nation } => {
                if self.setup.mode == "sandbox" || self.reveal_all || self.over {
                    let t = text.to_lowercase();
                    json!(self
                        .trace
                        .iter()
                        .rev()
                        .filter(|r| (nation.is_empty() || &r.nation == nation)
                            && (t.is_empty()
                                || r.goal.to_lowercase().contains(&t)
                                || r.reasons.iter().any(|x| x.to_lowercase().contains(&t))))
                        .take(60)
                        .collect::<Vec<_>>())
                } else {
                    json!({"err": "Sandbox only"})
                }
            }
        }
    }
    fn ledger(&self, h: Nid, a: Nid, b: Nid) -> Value {
        let p = self.rel.get(a, b);
        let cfg = self.cfg();
        let ix = self.rel.ix(a, b);
        let st = &self.starts[ix];
        let mut e: Vec<(Fx, Value)> = p.entries.iter().map(|x| (x.now(self.now, cfg), x)).filter(|x| x.0.abs() >= Fx::ratio(3, 5)).map(|(n, x)| (n, json!({"pts": n.round(), "text": self.entry_text(x, a, b, h), "t": x.t0, "forever": x.fade == Fade::Never}))).collect();
        e.sort_by_key(|x| -x.0.abs().0);
        let more = e.len().saturating_sub(12);
        let rest: Fx = e.iter().skip(12).map(|x| x.0).sum();
        let mut rows: Vec<Value> = e.into_iter().take(12).map(|x| x.1).collect();
        if more > 0 {
            rows.push(
                json!({"pts": rest.round(), "text": format!("{more} smaller things"), "t": self.now, "forever": false}),
            );
        }
        json!({"a": a, "b": b, "score": self.rel.s(a, b), "band": p.band as u8, "base": p.base.round(), "source": st, "entries": rows, "treaties": (0..self.pack.treaties.len()).filter(|k| p.treaty & (1 << k) != 0).map(|k| self.pack.treaties[k].name.clone()).chain((p.treaty >> 31 == 1).then(|| "Defence treaty".to_string())).collect::<Vec<_>>(), "sanctions": p.sanctions, "war": self.at_war(a, b), "truce": if p.hostile > 0 && p.truce_until > self.now { json!(p.truce_until) } else { Value::Null }})
    }
    fn nation_card(&self, h: Nid, i: Nid) -> Value {
        let d = &self.pack.nations[i as usize];
        let n = self.n(i);
        let l = &n.leader;
        let lv = if h == i { 3 } else { self.n(h).intel.get(&i).copied().unwrap_or(0) };
        let mut rel: Vec<(i64, Nid)> = (0..self.count()).filter(|o| *o != i).map(|o| (self.rel.s(i, o), o)).collect();
        rel.sort_by_key(|x| (-x.0, self.tier(x.1), x.1));
        let friends: Vec<Value> = rel
            .iter()
            .filter(|x| self.rel.band(i, x.1) >= Band::Friend && self.tier(x.1) <= 3)
            .take(6)
            .map(|x| json!([x.1, x.0]))
            .collect();
        let foes: Vec<Value> = rel
            .iter()
            .rev()
            .filter(|x| self.rel.band(i, x.1) <= Band::Rival && self.tier(x.1) <= 3)
            .take(6)
            .map(|x| json!([x.1, x.0]))
            .collect();
        let nukes = if d.nukes == 0 {
            Value::Null
        } else if h == i {
            json!(self.packages(i).to_string())
        } else if self.md(i).nukes_hidden > 0 {
            json!(format!("{} to {}", d.nukes.saturating_sub(2).max(1), d.nukes + 3))
        } else {
            json!(format!("about {}", d.nukes))
        };
        let f = d.forces.arr();
        json!({"id": i, "tier": d.tier, "region": d.region, "trait": d.trait_.as_ref().map(|t| json!([t.name, t.effect])), "blurb": d.blurb, "forces": if h == i || self.sat_access(h) { json!(CLASSES.iter().map(|c| self.units_of(i).filter(|(_, u)| u.class == *c && u.alive()).count()).collect::<Vec<_>>()) } else { json!(f) }, "nukes": nukes,
            "leader": {"name": l.name, "title": l.title, "look": l.look, "days": (self.now - l.since) / DAY, "reads": if h == i { Value::Null } else { self.reads(h, i) }}, "goal": if lv >= 2 || self.reveal_all { json!(n.goal) } else { Value::Null }, "intel": lv, "agendas": if lv >= 3 || self.reveal_all { json!(n.agendas.iter().map(|a| agenda::text(self, *a)).collect::<Vec<_>>()) } else { Value::Null },
            "pivot": match self.pivot_seen(h, i) { 0 => Value::Null, s => { let p = n.pivot.as_ref().unwrap(); json!({"stage": s, "why": p.why, "left": (self.cfg().pivot_h as i64 * HOUR - (self.now - p.t0)).max(0), "partner": if lv >= 1 || self.reveal_all { who(p.partner) } else { Value::Null }, "need": (Fx::int(self.cfg().pivot_save_points as i64) - p.saved).round().max(0)}) } },
            "step": self.step_seen(h, i).map(|s| STEPS[s as usize]), "target": self.step_seen(h, i).filter(|s| *s >= 2).map(|_| who(n.target)), "exile": n.exile, "shelter": who(n.shelter), "friends": friends, "foes": foes, "counts": (0..5).map(|b| (0..self.count()).filter(|o| *o != i && self.rel.band(i, *o) as usize == b).count()).collect::<Vec<_>>(), "wars": self.wars(i), "damage": self.damage(i),
            "interned": self.interned(i, h), "shares": self.sharing(h, i), "human": n.human.map(|k| self.setup.players[k as usize].name.clone()), "broken": n.promises_broken, "threats": n.threats,
            "forecast": if h != i && self.rel.treaty(h, i) { let s = self.rel.s(h, i) as i32; let mut p = s / 2 + l.loyalty * 4 - l.caution * 4 - self.tier(i) as i32 * 5; p = p.clamp(3, 92); json!(if lv >= 1 || self.ally(h, i) { p / 10 * 10 } else { 50 }) } else { Value::Null }})
    }
    /// things that never change during a match
    fn statics(&self, h: Nid) -> Value {
        json!({"me": h, "pack": self.pack.pack, "names": self.pack.nations.iter().map(|n| json!({"id": n.id, "name": n.name, "tier": n.tier, "region": n.region, "label": n.label, "cap": self.capital(self.find(&n.id).unwrap()).ll()})).collect::<Vec<_>>(),
            "bases": self.bases.iter().map(|b| json!([b.nation, b.kind, b.name, ll(b.pos)])).collect::<Vec<_>>(), "cities": self.cities.iter().map(|c| json!([c.nation, c.name, ll(c.pos), c.pop])).collect::<Vec<_>>(), "steps": STEPS, "players": self.setup.players, "mode": self.setup.mode,
            "lines": self.sonar.iter().map(|s| json!([s.name, s.owner, ll(s.a), ll(s.b)])).collect::<Vec<_>>(), "days": self.cfg().match_days, "treaties": self.pack.treaties.iter().map(|t| &t.name).collect::<Vec<_>>(), "seed": self.setup.seed.to_string()})
    }
    /// The whole match with nothing hidden.
    fn reveal(&self) -> Value {
        let hs = self.humans();
        let of_note: Vec<Nid> = self.result.iter().take(5).map(|x| x.0).chain(hs.iter().copied()).collect();
        let step = (self.tracks.len() / 24_000).max(1);
        let keep: std::collections::BTreeMap<Uid, Vec<Value>> = self
            .tracks
            .iter()
            .enumerate()
            .filter(|(k, t)| {
                let u = &self.units[t.1 as usize];
                u.class != Class::Missile && (self.tier(u.owner) <= 2 || hs.contains(&u.owner)) && k % step == 0
            })
            .fold(Default::default(), |mut m, (_, t)| {
                m.entry(t.1).or_insert_with(Vec::new).push(json!([t.0 / 1000, t.2, t.3]));
                m
            });
        json!({"end": self.now, "hist": self.hist, "tension": self.tension_log, "ideal": (0..=14).map(|d| crate::director::ideal(d * DAY)).collect::<Vec<_>>(), "result": self.result.iter().map(|(i, s)| json!([i, s])).collect::<Vec<_>>(), "humans": hs, "midnight": r1(self.midnight), "detonations": self.detonations,
            "agendas": of_note.iter().map(|i| (i.to_string(), json!(self.n(*i).agendas.iter().map(|a| { let (ok, line) = agenda::check(self, *i, *a); json!({"text": agenda::text(self, *a), "ok": ok, "line": line, "about": agenda::names(*a)}) }).collect::<Vec<_>>()))).collect::<serde_json::Map<_, _>>(), "tracks": keep.iter().map(|(u, v)| json!({"o": self.units[*u as usize].owner, "c": self.units[*u as usize].class, "n": self.uname(*u), "pts": v})).collect::<Vec<_>>(),
            "flips": self.flips.iter().map(|f| json!([f.0, f.1, f.2, f.3 as u8, f.4 as u8])).collect::<Vec<_>>(), "fallen": self.cities.iter().filter(|c| !c.alive).map(|c| json!([c.name, group(c.pop), c.nation])).collect::<Vec<_>>(), "seed": self.setup.seed.to_string()})
    }
}
fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}
