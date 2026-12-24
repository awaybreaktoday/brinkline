//! How a leader decides. score = gain x chance - loss x caution + trust effect + grudge, then a weighted draw from the best three.
//! Everything read here is something that country could know. Every act carries the reasons it was chosen.
use crate::diplomacy::*;
use crate::fx::*;
use crate::pack::*;
use crate::relations::*;
use crate::world::*;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    Wait,
    Aid(Nid),
    Trade(Nid),
    Drill(Nid),
    Arms(Nid),
    AskAid(Nid),
    Radar(Nid),
    Treaty(Nid),
    Rent(Nid),
    Insult(Nid),
    Sanction(Nid),
    Exercise(Nid),
    Waters(Nid),
    Threat(Nid),
    Climb(u8, Nid),
    Strike(Nid),
    Deploy(Nid),
    Truce(Nid),
    StepDown,
    Broker(Nid, Nid),
    Vote(Nid, Nid),
    Repair,
    Build(Class),
    FalseFlag(Nid, Nid),
    Apology(Nid),
    Nuke(Nid),
    Hunt(Uid),
    Plead(Nid),
}
struct Cand {
    act: Act,
    goal: String,
    s: i32,
    why: Vec<(i32, String)>,
}

struct Mind {
    caution: i32,
    c: Vec<Cand>,
}
impl Mind {
    /// gain and loss are 0..100, chance is percent
    fn put(
        &mut self,
        act: Act,
        goal: String,
        gain: i32,
        chance: i32,
        loss: i32,
        trust: i32,
        grudge: i32,
        why: &[(i32, String)],
    ) {
        let s = gain * chance.clamp(0, 100) / 100 - loss * self.caution / 10 + trust + grudge;
        let mut w: Vec<(i32, String)> = why.to_vec();
        if grudge > 6 {
            w.push((grudge, "An old grudge".into()));
        }
        if trust < -6 {
            w.push((trust, "It will cost friends".into()));
        }
        w.sort_by_key(|x| -x.0.abs());
        w.truncate(3);
        self.c.push(Cand { act, goal, s, why: w });
    }
}

impl World {
    pub fn strength(&self, i: Nid) -> i32 {
        self.units_of(i).filter(|(_, u)| u.alive() && u.st != St::Interned).count() as i32
            + if self.packages(i) > 0 { 14 } else { 0 }
    }

    pub fn think(&mut self, i: Nid) {
        let now = self.now;
        let me = self.n(i).clone();
        let l = &me.leader;
        let t = self.tier(i) as i32;
        let hard = self.setup.difficulty as i64;
        let beat = [3, 2, 1][hard.min(2) as usize] + if t >= 4 { 2 } else { 0 };
        self.nm(i).next_think = now + beat * HOUR;
        let day = self.cfg().budget_day[t as usize - 1];
        let purse = me.budget.floor() as i32;
        let will = me.will.floor() as i32;
        let mut m = Mind { caution: l.caution, c: vec![] };
        let my_str = self.strength(i);
        let dmg = self.damage(i);
        let tense = self.tension.round() as i32;

        // one pass over the world: who to court, who to hurt
        let mut court = (i32::MIN, NONE);
        let mut foe = (i32::MIN, NONE);
        let mut sore = (0, NONE);
        let mut rich = (i32::MIN, NONE);
        let mut pal = (i32::MIN, NONE);
        let mut wars: Vec<Nid> = vec![];
        let mut hostile: Vec<Nid> = vec![];
        for o in 0..self.count() {
            if o == i || self.n(o).exile {
                continue;
            }
            let p = self.rel.get(i, o);
            let s = p.score.round() as i32;
            let tw = [22, 14, 8, 4, 2][self.tier(o) as usize - 1];
            let near = if self.region[o as usize] == self.region[i as usize] {
                12
            } else if self.cont[o as usize] == self.cont[i as usize] {
                5
            } else {
                0
            };
            if p.hostile >= 2 {
                hostile.push(o);
                if now >= p.truce_until {
                    wars.push(o);
                }
            }
            let mut want = tw + near + self.rng.range(0, 16);
            let mut hate = -s / 2 + near + self.rng.range(0, 14);
            let g = me.grudge.get(&o).copied().unwrap_or(0);
            for a in &me.agendas {
                match *a {
                    Agenda::KeepAlly(x) if x == o => want += if s < 72 { 34 } else { 6 },
                    Agenda::WinFriend(x) if x == o => want += if s < 34 { 38 } else { 4 },
                    Agenda::HoldLease(x) if x == o && s < 45 => want += 20,
                    Agenda::Humble(x) if x == o => hate += 16,
                    Agenda::StopPivotTo(x) if x == o => hate += 8,
                    Agenda::BreakAlliance(x, y) if x == o || y == o => hate += 6,
                    _ => {}
                }
            }
            // people help a friend who is wobbling
            if self.n(o).pivot.is_some() && s >= 25 {
                want += 9 + l.loyalty;
            }
            if self.n(o).under_attack_t > now - DAY && s >= 25 {
                want += 14;
            }
            if let Some(t) = me.courted.get(&o) {
                let keen =
                    me.agendas.iter().any(|a| matches!(a, Agenda::WinFriend(x) | Agenda::KeepAlly(x) if *x == o));
                want -= if now - t < if keen { DAY / 2 } else { DAY } {
                    40
                } else if now - t < 4 * DAY && !keen {
                    18
                } else {
                    0
                };
            }
            if (-15..72).contains(&s) && want > court.0 {
                court = (want, o);
            }
            if s >= 40 && want > pal.0 {
                pal = (want, o);
            }
            if s <= -20 {
                hate += g;
                if hate > foe.0 {
                    foe = (hate, o);
                }
            }
            if g > sore.0 {
                sore = (g, o);
            }
            if s >= 0 && self.tier(o) <= 3 {
                let r = tw + s / 4 + self.rng.range(0, 20) + if self.human(o) { 12 } else { 0 };
                if r > rich.0 {
                    rich = (r, o);
                }
            }
        }
        let bold = l.pride - l.caution;

        // ---------------- at war
        if let Some(&e) =
            wars.iter().max_by_key(|e| (me.grudge.get(e).copied().unwrap_or(0) - self.rel.s(i, **e) as i32, **e))
        {
            let en = self.the(e);
            let es = self.strength(e);
            let odds = (my_str * 100 / (my_str + es).max(1)).clamp(5, 95);
            let since = (now - me.last_strike) / HOUR;
            let g = me.grudge.get(&e).copied().unwrap_or(0).min(24);
            let full = self.rel.get(i, e).hostile >= 3;
            if since > 9 + l.caution as i64 * 2 - hard * 2 {
                m.put(
                    Act::Strike(e),
                    format!("Hit {en}"),
                    58 + bold * 2,
                    35 + odds / 2,
                    if self.packages(e) > 0 && self.packages(i) == 0 { 30 } else { 16 },
                    -4,
                    g / 2,
                    &[
                        (40, format!("At war with {en}")),
                        (since.min(60) as i32 / 3, "It has been quiet too long".into()),
                    ],
                );
            }
            if !full && will > 40 {
                m.put(
                    Act::Climb(4, e),
                    format!("Go to war with {en}"),
                    34 + bold * 3,
                    odds,
                    28,
                    -10,
                    g / 2,
                    &[(30, format!("{en} struck first"))],
                );
            }
            let tired = dmg + ((now - self.rel.get(i, e).last_shot) / (8 * HOUR)).min(8) as i32 * 3 + (100 - will) / 6;
            let ask = now - me.last_ask > 12 * HOUR;
            if ask {
                m.put(
                    Act::Truce(e),
                    format!("Get out of the war with {en}"),
                    6 + tired + l.caution * 3,
                    80,
                    4,
                    4,
                    -g / 2,
                    &[(tired, "The country is tired".into()), (dmg, "Bases are burning".into())],
                );
            }
            if self.units_of(i).filter(|(_, u)| u.class.sea() && u.out()).count() < 2 + (6 - t as usize) {
                m.put(
                    Act::Deploy(e),
                    format!("Put ships off {en}"),
                    44,
                    75,
                    8,
                    0,
                    0,
                    &[(30, "The fleet is still in port".into())],
                );
            }
            if self.packages(i) > 0 && full {
                let losing = dmg / 2 + if self.cities.iter().any(|c| c.nation == i && !c.alive) { 60 } else { 0 };
                let answer = if self.packages(e) > 0 { self.survivors(i, e) } else { 0 };
                if me.step < 5 {
                    if will >= 25 {
                        m.put(
                            Act::Climb(5, e),
                            "Show that we mean it".into(),
                            32 + losing + bold * 3 + if self.n(e).step >= 5 { 34 } else { 0 },
                            80,
                            12,
                            -6,
                            g / 3,
                            &[
                                (losing.max(12), "The war is going badly".into()),
                                (20, format!("{en} has to believe us")),
                            ],
                        );
                    }
                } else if now - me.step_t > 5 * HOUR && will >= 60 {
                    let nfu = self.md(i).nfu as i32;
                    let first = if self.first_nuke == NONE { 1 } else { 0 };
                    m.put(
                        Act::Nuke(e),
                        format!("End it with {en}"),
                        34 + losing * 3 / 2 + bold * 5,
                        if answer > 0 { 50 } else { 80 },
                        26 + (answer * 10).min(44) + first * 8,
                        -8 * first - nfu * 25,
                        g / 2,
                        &[
                            (losing.max(20), "Nothing else has worked".into()),
                            (
                                if answer > 0 { -answer * 8 } else { 24 },
                                if answer > 0 { format!("{en} can answer") } else { format!("{en} cannot answer") },
                            ),
                            (g, "They did this to us".into()),
                        ],
                    );
                }
            }
        } else if me.step > 0 && hostile.is_empty() && now - me.step_t > (10 + l.pride as i64 * 3) * HOUR {
            m.put(
                Act::StepDown,
                "Step back quietly".into(),
                40 + l.caution * 2,
                95,
                0,
                6,
                0,
                &[(30, "The point has been made".into())],
            );
        }

        // ---------------- climbing
        let (hate, f) = foe;
        if f != NONE && wars.is_empty() {
            let s = self.rel.s(i, f) as i32;
            let g = me.grudge.get(&f).copied().unwrap_or(0).min(40);
            let fnm = self.the(f);
            let fs = self.strength(f);
            let backers: i32 =
                (0..self.count()).filter(|o| *o != f && self.tier(*o) <= 2 && self.rel.treaty(f, *o)).count().min(12)
                    as i32;
            let odds = (my_str * 100 / (my_str + fs + backers * 3).max(1)).clamp(5, 95);
            let near = self.label(i).within(self.label(f), Fx::int(if t <= 2 { 9000 } else { 2500 }));
            let nuke_gap = self.packages(f) > 0 && self.packages(i) == 0;
            let loss = 14 + backers + if nuke_gap { 24 } else { 0 } + if self.packages(f) > 0 { 14 } else { 0 };
            let cost = |w: &World, st: u8| w.climb_cost(i, st, f).unwrap_or(999);
            let settled = now - me.step_t > 7 * HOUR;
            if s <= -30 && near && settled && now > HOUR * 10 {
                let k = 8 + g + hate / 3 + bold * 3 + tense / 5;
                match me.step {
                    0 if will >= 25 => m.put(
                        Act::Climb(1, f),
                        format!("Make {fnm} nervous"),
                        12 + k / 2,
                        80,
                        6,
                        0,
                        0,
                        &[(hate, format!("{fnm} is a rival")), (g, "They have it coming".into())],
                    ),
                    1 if self.fleet(i) > 0 && cost(self, 2) <= will => m.put(
                        Act::Climb(2, f),
                        format!("Blockade {fnm}"),
                        8 + k / 2,
                        odds,
                        loss * 2 / 3,
                        -6,
                        g / 3,
                        &[(g, "They have it coming".into()), (odds / 3, "Their navy is thin".into())],
                    ),
                    2 if cost(self, 3) <= will => m.put(
                        Act::Climb(3, f),
                        format!("Strike {fnm} once"),
                        4 + k / 2,
                        odds,
                        loss,
                        -8,
                        g / 3,
                        &[(g, "They have it coming".into()), (odds / 3, "They cannot hit back hard".into())],
                    ),
                    3 if me.strikes_left == 0 && cost(self, 4) <= will => m.put(
                        Act::Climb(4, f),
                        format!("Go to war with {fnm}"),
                        2 + k / 2,
                        odds,
                        loss * 5 / 4,
                        -12,
                        g / 3,
                        &[(g, "One strike was not enough".into())],
                    ),
                    _ => {}
                }
            }
            if me.step >= 3 && me.strikes_left > 0 && me.target == f {
                m.put(
                    Act::Strike(f),
                    format!("Strike {fnm} once"),
                    52,
                    40 + odds / 2,
                    loss,
                    -4,
                    g / 3,
                    &[(40, "The order has been given".into())],
                );
            }
            // words are cheaper
            let quiet = now - me.last_ask > 14 * HOUR;
            if quiet {
                m.put(
                    Act::Insult(f),
                    format!("Tell {fnm} what we think"),
                    8 + hate / 4 + l.pride,
                    90,
                    4,
                    -3,
                    g / 4,
                    &[(hate / 2, format!("{fnm} is a rival"))],
                );
                if s < -34 && !self.rel.get(i, f).sanctions {
                    m.put(
                        Act::Sanction(f),
                        format!("Squeeze {fnm}"),
                        10 + hate / 3 + g / 2,
                        85,
                        6 + self.tier(f) as i32,
                        -4,
                        0,
                        &[(hate / 2, "Hurt them without shooting".into())],
                    );
                }
                if t <= 3 && near {
                    m.put(
                        Act::Exercise(f),
                        format!("Fly at {fnm} and turn round"),
                        9 + hate / 4 + bold,
                        80,
                        9,
                        -2,
                        g / 4,
                        &[(20, "See how fast they react".into())],
                    );
                    m.put(
                        Act::Waters(f),
                        format!("Sail past {fnm}"),
                        8 + hate / 4 + bold,
                        75,
                        8,
                        -2,
                        g / 4,
                        &[(18, "The sea belongs to everyone".into())],
                    );
                }
                let p = self.threat_pct(i, f);
                if will > 30 && near {
                    m.put(
                        Act::Threat(f),
                        format!("Make {fnm} back down"),
                        26 + l.pride * 2,
                        p,
                        9,
                        -4,
                        g / 5,
                        &[(p / 2, if p > 45 { "They fold under pressure".into() } else { "It might work".into() })],
                    );
                }
            }
            // break up somebody else's alliance and let a third country take the blame
            if l.honesty <= 4
                && self.now >= self.dir.next_lie
                && self.md(i).no_lies == 0
                && me.lies < 2
                && t <= 3
                && purse > 80
                && will > 20
            {
                for a in &me.agendas {
                    if let Agenda::BreakAlliance(x, y) = *a {
                        if self.ally(x, y) && x != i && y != i {
                            let risk = self.lie_risk(i, "false_flag") - hard as i32 * 8;
                            let (xn, yn) = (self.the(x), self.the(y));
                            m.put(
                                Act::FalseFlag(y, x),
                                format!("Turn {yn} against {xn}"),
                                46 + (5 - l.honesty) * 3,
                                100 - risk,
                                26,
                                -6,
                                0,
                                &[
                                    (40, format!("{xn} and {yn} are too close")),
                                    (-risk / 3, "It could come out".into()),
                                ],
                            );
                        }
                    }
                }
            }
        }
        if sore.1 != NONE
            && sore.0 > 18
            && wars.is_empty()
            && !self.rel.get(i, sore.1).sanctions
            && self.rel.band(i, sore.1) <= Band::Neutral
        {
            let n = self.the(sore.1);
            m.put(
                Act::Sanction(sore.1),
                format!("Make {n} pay"),
                14,
                85,
                6,
                -3,
                sore.0 / 2,
                &[(sore.0, format!("{n} humiliated us"))],
            );
        }

        // ---------------- friends
        let calm = now - me.goal_t > 7 * HOUR;
        if court.1 != NONE && calm && wars.is_empty() {
            let (w, o) = court;
            let s = self.rel.s(i, o) as i32;
            let on = self.the(o);
            let ag = w > 44;
            let why = [
                (w, if ag { format!("We need {on}") } else { format!("{on} is worth having") }),
                (l.loyalty * 2, "We look after our own".to_string()),
            ];
            if purse > day * 2 {
                m.put(Act::Aid(o), format!("Win over {on} with aid"), 12 + w / 2, 80, 10 + l.greed, 2, 0, &why);
            }
            m.put(Act::Trade(o), format!("Trade with {on}"), 14 + w / 3 + l.greed / 2, 75, 3, 1, 0, &why);
            if s >= 18 {
                m.put(Act::Drill(o), format!("Train with {on}"), 14 + w / 2, 45 + s / 2, 4, 1, 0, &why);
            }
            if s >= 30 && t <= 3 && purse > 40 {
                m.put(Act::Arms(o), format!("Sell arms to {on}"), 12 + w / 3 + l.greed, 60, 7, -1, 0, &why);
            }
            if s >= 45 && !me.radar_to.contains(&o) {
                m.put(Act::Radar(o), format!("Share radar with {on}"), 12 + w / 2, 80, 6, 1, 0, &why);
            }
            if s >= 62 && !self.rel.treaty(i, o) {
                m.put(Act::Treaty(o), format!("Sign a treaty with {on}"), 24 + w / 2, 40 + s / 3, 8, 2, 0, &why);
            }
            if t <= 2
                && s >= 16
                && self.tier(o) >= 3
                && purse > day * 2
                && !self.leases.iter().any(|x| x.on && x.host == o && x.tenant == i)
            {
                m.put(
                    Act::Rent(o),
                    format!("Rent a port from {on}"),
                    20 + w / 2,
                    45 + s / 2,
                    6,
                    0,
                    0,
                    &[(30, format!("{on} is in the right place"))],
                );
            }
            let g = self.n(o).grudge.get(&i).copied().unwrap_or(0);
            if g > 8 && will > 30 {
                m.put(
                    Act::Apology(o),
                    format!("Make it up to {on}"),
                    18 + w / 3 - l.pride * 2,
                    80,
                    2,
                    2,
                    0,
                    &[(g, format!("{on} is still angry"))],
                );
            }
        }
        if t >= 3 && (purse < day * 3 || (self.human(rich.1) && purse < day * 9)) && rich.1 != NONE && calm {
            let on = self.the(rich.1);
            m.put(
                Act::AskAid(rich.1),
                format!("Ask {on} for help"),
                32 + l.greed * 2 + if self.human(rich.1) { 14 } else { 0 },
                80,
                2,
                0,
                0,
                &[(30, "The treasury is empty".into())],
            );
        }
        if pal.1 != NONE && calm && self.human(pal.1) && t >= 2 {
            let on = self.the(pal.1);
            m.put(
                Act::Plead(pal.1),
                format!("Ask {on} for a sign of friendship"),
                20 + l.loyalty,
                70,
                2,
                0,
                0,
                &[(20, "We want to know where we stand".into())],
            );
        }
        // ---------------- other people's wars
        if t >= 2 && will > 25 && calm && self.rng.pct(30) {
            let ws: Vec<(Nid, Nid)> = self.hot_wars().into_iter().filter(|(a, b)| *a != i && *b != i).collect();
            if let Some(&(a, b)) = self.rng.pick(&ws) {
                let (an, bn) = (self.the(a), self.the(b));
                let want = me.agendas.contains(&Agenda::BrokerPeace) && me.brokered == 0;
                if let Ok(p) = self.broker_pct(i, a, b) {
                    m.put(
                        Act::Broker(a, b),
                        format!("Broker peace between {an} and {bn}"),
                        13 + if want { 40 } else { 0 } + l.patience,
                        p,
                        5,
                        4,
                        0,
                        &[(30, "Both of them still talk to us".into())],
                    );
                }
                if self.now - self.last_motion > 20 * HOUR {
                    m.put(
                        Act::Vote(a, b),
                        format!("Freeze the war between {an} and {bn}"),
                        16 + l.caution * 2,
                        55,
                        2,
                        3,
                        0,
                        &[(20, "Somebody has to stop it".into())],
                    );
                }
            }
        }
        // ---------------- housekeeping
        if dmg > 14 && purse > 45 {
            m.put(
                Act::Repair,
                "Repair what was hit".into(),
                34 + dmg / 2,
                95,
                0,
                0,
                0,
                &[(dmg, "Bases are damaged".into())],
            );
        }
        if purse > 130 {
            if let Some(c) = CLASSES.iter().copied().find(|c| {
                self.units_of(i)
                    .filter(|(_, u)| u.class == *c && matches!(u.st, St::Lost | St::Spent) && u.until < now)
                    .count()
                    > 0
            }) {
                m.put(
                    Act::Build(c),
                    format!("Rebuild a {}", c.name().to_lowercase()),
                    34,
                    95,
                    0,
                    0,
                    0,
                    &[(30, "Losses need replacing".into())],
                );
            }
        }
        if t <= 3 && self.rng.pct(20) {
            if let Some(u) = self.prey(i) {
                let o = self.units[u as usize].owner;
                if self.rel.band(i, o) <= Band::Neutral {
                    m.put(
                        Act::Hunt(u),
                        "Find the submarine off our coast".into(),
                        38,
                        70,
                        4,
                        0,
                        0,
                        &[(30, "Something is out there".into())],
                    );
                }
            }
        }
        m.put(
            Act::Wait,
            "Wait and watch".into(),
            27 + l.patience / 2,
            100,
            0,
            0,
            0,
            &[(20, "Nothing is worth the risk today".into())],
        );

        // ---------------- the best three, weighted
        m.c.sort_by_key(|c| -c.s);
        m.c.truncate(3);
        let top = m.c[0].s;
        let ws: Vec<i64> =
            m.c.iter()
                .map(|c| {
                    let k = (c.s - top + 16).max(0) as i64;
                    if c.s < 12 {
                        0
                    } else {
                        k * k + 1
                    }
                })
                .collect();
        let k = self.rng.weighted(&ws).unwrap_or(0);
        let c = &m.c[k];
        if self.trace_on {
            let rec = TraceRec {
                t: now,
                nation: self.pack.nations[i as usize].id.clone(),
                goal: c.goal.clone(),
                reasons: c.why.iter().map(|x| format!("{} ({:+})", x.1, x.0)).collect(),
                scores: m.c.iter().map(|x| (x.goal.clone(), x.s)).collect(),
                beliefs: vec![format!("budget {purse}, will {will}, damage {dmg}, at war with {}", wars.len())],
            };
            if self.trace.len() > 60_000 {
                self.trace.pop_front();
            }
            self.trace.push_back(rec);
        }
        let (act, goal, why) = (c.act, c.goal.clone(), c.why.first().map(|x| x.1.clone()).unwrap_or_default());
        if act == Act::Wait {
            return;
        }
        {
            let n = self.nm(i);
            n.goal = goal;
            n.goal_t = now;
        }
        if let Act::Aid(o)
        | Act::Trade(o)
        | Act::Drill(o)
        | Act::Arms(o)
        | Act::Radar(o)
        | Act::Treaty(o)
        | Act::Rent(o)
        | Act::Apology(o)
        | Act::AskAid(o)
        | Act::Plead(o) = act
        {
            self.nm(i).courted.insert(o, now);
        }
        self.perform(i, act, &why);
    }
    fn fleet(&self, i: Nid) -> usize {
        self.units_of(i).filter(|(_, u)| u.class == Class::Ship && u.usable()).count()
    }
    pub fn hot_wars(&self) -> Vec<(Nid, Nid)> {
        self.rel
            .p
            .iter()
            .enumerate()
            .filter(|(_, p)| p.hostile >= 2 && self.now >= p.truce_until)
            .map(|(k, _)| self.rel.unix(k))
            .collect()
    }
    /// a submarine this country can actually hear near its own coast
    fn prey(&self, i: Nid) -> Option<Uid> {
        let c = self.port_of(i).map(|b| self.bases[b as usize].pos)?;
        let near: Vec<Uid> = self
            .units
            .iter()
            .enumerate()
            .filter(|(_, u)| {
                u.class == Class::Sub
                    && u.owner != i
                    && u.out()
                    && u.pos.within(c, Fx::int(1200))
                    && !self.friend(i, u.owner)
            })
            .map(|x| x.0 as Uid)
            .take(3)
            .collect();
        near.into_iter().find(|u| self.knows(i, *u) >= 40)
    }
    /// can another question be put in front of this player now?
    fn may_ask(&self, h: Nid) -> bool {
        self.human(h)
            && self.prompts.iter().filter(|p| p.to == h).count() < 3
            && self.now - self.n(h).last_ask > 6 * HOUR
    }

    fn perform(&mut self, i: Nid, act: Act, why: &str) {
        let now = self.now;
        let day = self.cfg().budget_day[self.tier(i) as usize - 1];
        let me = self.the(i);
        let cap = self.capital(i);
        let ok_ask = |w: &mut World, h: Nid| -> bool {
            if w.may_ask(h) {
                w.nm(h).last_ask = w.now;
                true
            } else {
                false
            }
        };
        match act {
            Act::Wait => {}
            Act::Aid(o) => {
                let a = (day * 2 / 3).max(8);
                if self.spend(i, a, 0).is_ok() {
                    self.gain(o, a, 0);
                    let x = self.aid_x(o, a);
                    self.act_x(i, o, EK::AidGiven, NONE, x);
                    self.alert(
                        o,
                        "blue",
                        self.name(i).to_string().as_str(),
                        format!("Sends {a} in aid. {why}"),
                        Some(cap),
                        i,
                        false,
                    );
                }
            }
            Act::Trade(o) => {
                self.act(i, o, EK::Trade, NONE);
                self.gain(i, 4, 0);
                self.gain(o, 4, 0);
            }
            Act::Drill(o) => {
                if self.human(o) {
                    if ok_ask(self, o) {
                        self.ask(o, PK::Drill, i, NONE, 0, 14, Some(cap), NONE);
                    }
                } else if self.rng.pct(45 + self.rel.s(i, o) as i32 / 2) {
                    self.act(i, o, EK::Drill, NONE);
                } else {
                    self.act(o, i, EK::DrillRefused, NONE);
                }
            }
            Act::Arms(o) => {
                self.act(i, o, EK::ArmsSale, NONE);
                self.gain(i, day / 4, 0);
                if let Some(x) = (0..self.count())
                    .filter(|x| *x != i && self.rel.band(*x, o) <= Band::Rival && self.tier(*x) <= 3)
                    .min_by_key(|x| (self.rel.s(*x, o), *x))
                {
                    self.act(i, x, EK::ArmsToRival, o);
                }
            }
            Act::Radar(o) => {
                self.nm(i).radar_to.push(o);
                self.act(i, o, EK::RadarShared, NONE);
                self.alert(
                    o,
                    "blue",
                    self.name(i).to_string().as_str(),
                    "Is now sharing its radar picture".into(),
                    Some(cap),
                    i,
                    false,
                );
            }
            Act::Treaty(o) => {
                if self.human(o) {
                    if ok_ask(self, o) {
                        self.ask(o, PK::Treaty, i, NONE, 0, 24, Some(cap), NONE);
                    }
                } else if self
                    .rng
                    .pct(self.weigh(o, i, &Deal { want: vec![Want::Treaty], aid: day / 2, ..Default::default() }).pct)
                {
                    self.sign(i, o);
                }
            }
            Act::Rent(o) => {
                if self.human(o) {
                    if ok_ask(self, o) {
                        let fee = (day / 5).max(5);
                        self.ask(o, PK::LeaseBid, i, NONE, fee, 22, Some(cap), NONE);
                    }
                } else {
                    let fee = (day / 8).max(3);
                    if self
                        .rng
                        .pct(self.weigh(o, i, &Deal { want: vec![Want::Port], aid: fee * 6, ..Default::default() }).pct)
                    {
                        let b = self.port_of(o);
                        let secret = self.rng.pct(20);
                        self.lease(o, i, b, fee, 10, secret);
                    }
                }
            }
            Act::AskAid(o) => {
                if self.human(o) {
                    if ok_ask(self, o) {
                        let a = (day * 3 / 2).max(15);
                        self.ask(o, PK::Aid, i, NONE, a, 20, Some(cap), NONE);
                    }
                } else {
                    let a = (day / 2).max(8);
                    let want = self.rel.s(i, o) as i32 + self.n(o).leader.loyalty * 3 - self.n(o).leader.greed * 3;
                    if self.n(o).budget > Fx::int(a as i64 * 3) && self.rng.pct(want) {
                        let _ = self.spend(o, a, 0);
                        self.gain(i, a, 0);
                        self.act_x(o, i, EK::AidGiven, NONE, Fx::ratio(1, 2));
                    } else {
                        self.act_x(o, i, EK::AidIgnored, NONE, Fx::ratio(1, 2));
                    }
                }
            }
            Act::Plead(o) => {
                if ok_ask(self, o) {
                    let k = if !self.n(o).radar_to.contains(&i) && self.rng.pct(40) { PK::RadarAsk } else { PK::Drill };
                    self.ask(o, k, i, NONE, 0, 16, Some(cap), NONE);
                }
            }
            Act::Insult(o) => {
                self.nm(i).last_ask = now;
                self.act(i, o, EK::Insult, NONE);
                self.alert(
                    o,
                    "orange",
                    self.name(i).to_string().as_str(),
                    format!("Insults you in public. {why}"),
                    Some(cap),
                    i,
                    false,
                );
            }
            Act::Sanction(o) => {
                self.nm(i).last_ask = now;
                self.sanction(i, o);
            }
            Act::Exercise(o) => {
                self.nm(i).last_ask = now;
                let c = self.capital(o);
                let us: Vec<Uid> = self
                    .units_of(i)
                    .filter(|(_, u)| u.class == Class::Bomber && u.usable() && u.at.is_some() && u.nukes == 0)
                    .map(|x| x.0)
                    .collect();
                for u in us {
                    let from = self.units[u as usize].pos;
                    let d = from.km(c);
                    if d < Fx::int(500) || d > Fx::int(7000) {
                        continue;
                    }
                    let at = c.slerp(from, Fx::int(420).min(d) / d);
                    if self.send(u, at, Task::Exercise { at, near: o }).is_ok() {
                        if !self.human(o) {
                            self.act_x(i, o, EK::Buzzed, NONE, Fx::ratio(1, 2));
                        }
                        break;
                    }
                }
            }
            Act::Waters(o) => {
                self.nm(i).last_ask = now;
                self.show_flag(i, o);
                self.act_x(i, o, EK::Waters, NONE, Fx::ratio(1, 2));
                self.alert(
                    o,
                    "orange",
                    self.name(i).to_string().as_str(),
                    "A warship is sailing through your waters uninvited".into(),
                    Some(self.capital(o)),
                    i,
                    false,
                );
            }
            Act::Threat(o) => {
                self.nm(i).last_ask = now;
                if self.human(o) {
                    if ok_ask(self, o) {
                        self.incident(PK::Ultimatum, i, o);
                    }
                } else {
                    let r = self.threaten(i, o);
                    if r == Ok(false) && self.n(i).leader.pride >= 6 {
                        *self.nm(i).grudge.entry(o).or_insert(0) += 6;
                    }
                }
            }
            Act::Climb(s, o) => {
                if self.climb(i, s, o).is_ok() && s == 2 {
                    let p = self.capital(o);
                    let us: Vec<Uid> = self
                        .units_of(i)
                        .filter(|(_, u)| u.class == Class::Ship && u.usable())
                        .map(|x| x.0)
                        .take(3)
                        .collect();
                    let sea = self.geo.sea_near(p);
                    if let Some(q) = sea {
                        for u in us {
                            let _ = self.send(u, q, Task::Blockade(o));
                        }
                    }
                }
                if s == 4 || s == 3 {
                    self.nm(i).next_think = now + 40 * MIN;
                }
            }
            Act::Strike(o) => {
                self.ai_strike(i, o);
            }
            Act::Deploy(o) => {
                for _ in 0..2 {
                    self.show_flag(i, o);
                }
                let f: Vec<Uid> = self
                    .units_of(i)
                    .filter(|(_, u)| u.class == Class::Fighter && u.usable() && u.at.is_some())
                    .map(|x| x.0)
                    .take(2)
                    .collect();
                for u in f {
                    let p = self.units[u as usize].pos;
                    let to = p.dest(p.bearing(self.capital(o)), Fx::int(250));
                    if self.send(u, to, Task::Patrol(to)).is_ok() {
                        self.units[u as usize].standing = Some(to);
                    }
                }
            }
            Act::Truce(o) => {
                self.nm(i).last_ask = now;
                if self.human(o) {
                    if ok_ask(self, o) {
                        self.ask(o, PK::Truce, i, NONE, 0, 12, Some(cap), NONE);
                    }
                } else if self.rng.pct(
                    self.weigh(o, i, &Deal { want: vec![Want::Truce], aid: day / 2, ..Default::default() }).pct + 14,
                ) {
                    self.truce(i, o, NONE);
                }
            }
            Act::StepDown => {
                let _ = self.step_down(i);
            }
            Act::Broker(a, b) => {
                if self.human(a) || self.human(b) {
                    let (h, x) = if self.human(a) { (a, b) } else { (b, a) };
                    if ok_ask(self, h) {
                        self.ask(h, PK::Truce, x, NONE, 0, 12, Some(cap), i);
                    }
                } else if self.spend(i, 0, 8).is_ok() {
                    if let Ok(p) = self.broker_pct(i, a, b) {
                        if self.rng.pct(p) {
                            self.truce(a, b, i);
                        }
                    }
                }
            }
            Act::Vote(a, b) => {
                let _ = self.motion(i, a, b);
            }
            Act::Repair => {
                let mut v: Vec<(i32, Bid)> = self
                    .bases
                    .iter()
                    .enumerate()
                    .filter(|(_, b)| b.nation == i && !b.gone && b.hp < 85)
                    .map(|(k, b)| (b.hp, k as Bid))
                    .collect();
                v.sort();
                for (_, b) in v.into_iter().take(2) {
                    let _ = self.repair(i, b);
                }
            }
            Act::Build(c) => {
                let _ = self.build(i, c);
            }
            Act::FalseFlag(v, b) => {
                if self.now >= self.dir.next_lie && self.false_flag(i, v, b).is_ok() {
                    self.dir.next_lie = self.now + self.rng.range(8, 22) as i64 * HOUR;
                }
            }
            Act::Apology(o) => {
                if self.spend(i, 0, 5).is_ok() {
                    self.apology(i, o);
                }
            }
            Act::Nuke(o) => self.ai_nuke(i, o),
            Act::Hunt(u) => {
                let p = self.units[u as usize].pos;
                if let Some(s) = self
                    .units_of(i)
                    .filter(|(_, x)| x.class == Class::Ship && x.usable())
                    .min_by_key(|(k, x)| (x.pos.chord2(p), *k))
                    .map(|x| x.0)
                {
                    let _ = self.send(s, p, Task::Shadow(u));
                    let o = self.units[u as usize].owner;
                    let n = self.uname(u);
                    self.alert(
                        o,
                        "red",
                        "Sonar",
                        format!("{n} has company. A ship of {me} is following"),
                        Some(p),
                        i,
                        true,
                    );
                }
            }
        }
    }
    /// a ship or submarine to sea near somebody
    fn show_flag(&mut self, i: Nid, o: Nid) {
        let c = self.port_of(o).map_or(self.capital(o), |b| self.bases[b as usize].pos);
        let b = self.rng.unit() * TAU;
        let d = self.rng.range(180, 700);
        let Some(p) = self.geo.sea_near(c.dest(b, Fx::int(d as i64))) else { return };
        let u = self
            .units_of(i)
            .filter(|(_, u)| {
                u.class.sea() && u.usable() && !u.stealth && u.nukes == 0 && !matches!(u.task, Task::Blockade(_))
            })
            .min_by_key(|(k, u)| (u.at.is_none(), u.pos.chord2(p), *k))
            .map(|x| x.0);
        if let Some(u) = u {
            let _ = self.send(u, p, Task::Move(p));
        }
    }
    fn ai_strike(&mut self, i: Nid, t: Nid) {
        let c = self.capital(i);
        let mut ts: Vec<(i64, Bid)> = self
            .bases
            .iter()
            .enumerate()
            .filter(|(_, b)| b.nation == t && b.hp > 30 && !b.gone)
            .map(|(k, b)| (b.pos.chord2(c) / if b.kind == BaseKind::Radar { 1 } else { 2 }, k as Bid))
            .collect();
        ts.sort();
        let war = self.at_war(i, t) && self.rel.get(i, t).hostile >= 3;
        let want = if war {
            2 + (self.tier(i) <= 2) as usize + self.setup.difficulty as usize
        } else {
            1 + (self.tier(i) <= 2) as usize
        };
        let k = self.rng.below(ts.len().min(4) as u32) as usize;
        ts.truncate(4);
        if ts.is_empty() {
            return;
        }
        ts.swap(0, k);
        for (_, b) in ts {
            let mut us: Vec<(i64, Uid)> = self
                .units_of(i)
                .filter(|(_, u)| u.nukes == 0 && u.usable() && u.class != Class::Fighter)
                .filter_map(|(k, _)| self.time_to(k, Target::Base(b), false).ok().map(|d| (d, k)))
                .collect();
            if us.is_empty() {
                continue;
            }
            us.sort();
            us.truncate(want);
            let ids: Vec<Uid> = us.iter().map(|x| x.1).collect();
            if let Ok(mut p) = self.make_plan(i, &ids, Target::Base(b), false) {
                p.id = self.fresh();
                self.plans.push(p);
                let now = self.now;
                let n = self.nm(i);
                n.last_strike = now;
                if !war {
                    n.strikes_left = 0;
                }
            }
            // harder opponents bring their friends
            if self.setup.difficulty >= 2 {
                let at = self.now + HOUR;
                for o in 0..self.count() {
                    if o != i && self.rel.treaty(i, o) && self.at_war(o, t) && !self.human(o) {
                        self.nm(o).next_think = at;
                    }
                }
            }
            return;
        }
        self.show_flag(i, t);
        self.nm(i).last_strike = self.now - 6 * HOUR;
        if !war {
            self.nm(i).strikes_left = 0;
        }
    }
    fn ai_nuke(&mut self, i: Nid, t: Nid) {
        if self.n(i).step < 6 && self.climb(i, 6, t).is_err() {
            return;
        }
        // counterforce first: silos and ports, then the base that hurts most
        let mut ts: Vec<(i32, Bid)> = self
            .bases
            .iter()
            .enumerate()
            .filter(|(_, b)| b.nation == t && b.hp > 20 && !b.gone)
            .map(|(k, b)| {
                (
                    match b.kind {
                        BaseKind::Silo => 0,
                        BaseKind::Port => 1,
                        BaseKind::Air => 2,
                        _ => 3,
                    },
                    k as Bid,
                )
            })
            .collect();
        ts.sort();
        let n = 1 + (self.n(i).leader.caution <= 3) as usize;
        let mut done = 0;
        for (_, b) in ts {
            let mut us: Vec<(i64, Uid)> = self
                .units_of(i)
                .filter(|(_, u)| u.nukes > 0 && u.usable() && u.class != Class::Bomber)
                .filter_map(|(k, _)| self.time_to(k, Target::Base(b), true).ok().map(|d| (d, k)))
                .collect();
            us.sort();
            if let Some((_, u)) = us.first() {
                self.release(*u, Target::Base(b), true);
                done += 1;
                if done >= n {
                    break;
                }
            }
        }
        if done == 0 {
            let _ = self.retaliate(i, t);
        }
    }
}
