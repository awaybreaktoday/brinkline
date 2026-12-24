//! Three secret agendas each, and the Standing that decides the match.
use crate::fx::*;
use crate::pack::*;
use crate::relations::*;
use crate::world::*;

/// countries an agenda is about
pub fn names(a: Agenda) -> Vec<Nid> {
    use Agenda::*;
    match a {
        KeepAlly(x) | Outfriend(x) | WinFriend(x) | HoldLease(x) | Humble(x) | StopPivotTo(x) => vec![x],
        BreakAlliance(x, y) => vec![x, y],
        _ => vec![],
    }
}

pub fn text(w: &World, a: Agenda) -> String {
    use Agenda::*;
    match a {
        KeepAlly(x) => format!("Keep {} an ally", w.the(x)),
        Outfriend(x) => format!("Finish with more friends than {}", w.the(x)),
        NeverNuke => "Never fire a nuclear weapon, and never have one fired at you".into(),
        BreakAlliance(x, y) => format!("End the alliance between {} and {}", w.the(x), w.the(y)),
        WinFriend(x) => format!("Turn {} into a friend", w.the(x)),
        HoldLease(x) => format!("Hold a base lease with {} at the end", w.the(x)),
        NoInterned => "Finish with none of your forces interned or lost".into(),
        BrokerPeace => "Broker a ceasefire between two other countries".into(),
        Humble(x) => format!("See {} finish with fewer friends than it started with", w.the(x)),
        StayLow => "Never go past a show of force".into(),
        FindSubs(n) => format!("Identify {n} foreign submarines"),
        SaveBudget(n) => format!("Finish with {n} Budget in the bank"),
        StopPivotTo(x) => format!("See that nobody new becomes an ally of {}", w.the(x)),
        KeepFleet => "Finish without losing a ship group or submarine".into(),
    }
}

fn friends_at_start(w: &World, i: Nid) -> usize {
    (0..w.count()).filter(|o| *o != i && Band::of(w.rel.get(i, *o).base.round()) >= Band::Friend).count()
}
fn allies_at_start(w: &World, i: Nid) -> usize {
    (0..w.count()).filter(|o| *o != i && Band::of(w.rel.get(i, *o).base.round()) == Band::Ally).count()
}

/// is it true right now? (score, a line for the player)
pub fn check(w: &World, i: Nid, a: Agenda) -> (bool, String) {
    use Agenda::*;
    let me = w.n(i);
    match a {
        KeepAlly(x) => (w.rel.band(i, x) == Band::Ally, format!("{} at {:+}", w.rel.band(i, x).name(), w.rel.s(i, x))),
        Outfriend(x) => {
            let (p, q) = (w.friends(i), w.friends(x));
            (p > q, format!("{p} against {q}"))
        }
        NeverNuke => {
            let hit = w.salvos.iter().any(|s| s.real && s.kind == SK::Nuke && s.victim == i)
                || w.hist.iter().any(|h| h.kind == "detonation" && h.about == i);
            (me.nukes_used == 0 && !hit, if me.nukes_used > 0 { "Broken".into() } else { "So far".into() })
        }
        BreakAlliance(x, y) => (w.rel.band(x, y) != Band::Ally, format!("They are at {:+}", w.rel.s(x, y))),
        WinFriend(x) => {
            (w.rel.band(i, x) >= Band::Friend, format!("{} at {:+}", w.rel.band(i, x).name(), w.rel.s(i, x)))
        }
        HoldLease(x) => {
            let n = w
                .leases
                .iter()
                .filter(|l| l.on && ((l.host == x && l.tenant == i) || (l.host == i && l.tenant == x)))
                .count();
            (n > 0, if n > 0 { "In force".into() } else { "No lease".into() })
        }
        NoInterned => {
            let k = w.units_of(i).filter(|(_, u)| matches!(u.st, St::Interned | St::Lost)).count();
            (k == 0, if k == 0 { "So far".into() } else { format!("{k} interned or lost") })
        }
        BrokerPeace => (me.brokered > 0, format!("{} brokered", me.brokered)),
        Humble(x) => {
            let (p, q) = (w.friends(x), friends_at_start(w, x));
            (p < q, format!("{p}, started with {q}"))
        }
        StayLow => (me.peak <= 1, if me.peak <= 1 { "So far".into() } else { "Broken".into() }),
        FindSubs(n) => (me.subs_found.len() >= n as usize, format!("{} of {n}", me.subs_found.len())),
        SaveBudget(n) => (me.budget >= Fx::int(n as i64), format!("{} of {n}", me.budget.floor())),
        StopPivotTo(x) => {
            let (p, q) = ((0..w.count()).filter(|o| *o != x && w.ally(x, *o)).count(), allies_at_start(w, x));
            (p <= q, format!("{p} allies, started with {q}"))
        }
        KeepFleet => {
            let k = w.units_of(i).filter(|(_, u)| u.class.sea() && u.st == St::Lost).count();
            (k == 0, if k == 0 { "So far".into() } else { format!("{k} lost") })
        }
    }
}

/// Dealt from what is reachable for this country, so a small state never draws a superpower's job.
pub fn deal(w: &mut World) {
    for i in 0..w.count() {
        let a = draw(w, i);
        w.nm(i).agendas = a;
    }
}

fn draw(w: &mut World, i: Nid) -> Vec<Agenda> {
    let mut c: Vec<(Agenda, i64)> = vec![];
    let n = w.count();
    let t = w.tier(i);
    let human = w.human(i);
    let others = |f: &dyn Fn(Nid) -> bool| -> Vec<Nid> { (0..n).filter(|o| *o != i && f(*o)).collect() };
    let near = |o: Nid| {
        w.region[o as usize] == w.region[i as usize] || w.cont[o as usize] == w.cont[i as usize] || w.tier(o) <= 2
    };
    // an ally whose loyalty is not a foregone conclusion
    let al = others(&|o| w.rel.band(i, o) == Band::Ally && w.rel.s(i, o) < 80 && w.tier(o) <= t.min(3));
    let mf = w.friends(i);
    let rivals = others(&|o| {
        let f = w.friends(o);
        near(o)
            && {
                let d = f as i32 - mf as i32;
                let k = (mf as i32 / 8).max(3);
                d >= -k && d <= if t >= 3 { 0 } else { k }
            }
            && w.tier(o) <= t.saturating_add(1)
            && w.tier(o) + 1 >= t
    });
    let court = others(&|o| {
        near(o) && (if t <= 2 { 6 } else { 15 }..=24).contains(&w.rel.s(i, o)) && w.tier(o) <= t.saturating_add(1)
    });
    let hosts = others(&|o| {
        w.leases.iter().any(|l| {
            l.on && l.until == i64::MAX
                && ((l.host == i && l.tenant == o)
                    || (l.host == o && l.tenant == i && w.pack.nations[i as usize].navy_host.is_none()))
        }) && w.rel.s(i, o) < 80
    });
    let foes = others(&|o| w.rel.band(i, o) <= Band::Rival && w.friends(o) > 8 && near(o));
    let mut pairs: Vec<(Nid, Nid)> = vec![];
    for a in &foes {
        for b in 0..n {
            if b != i && b != *a && w.tier(b) <= 3 && w.rel.band(*a, b) == Band::Ally && w.rel.s(*a, b) < 76 {
                pairs.push((*a, b));
            }
        }
    }
    if pairs.is_empty() {
        for a in 0..n {
            if a == i || w.tier(a) > 2 || w.rel.band(i, a) == Band::Ally {
                continue;
            }
            for b in a + 1..n {
                if b != i && w.tier(b) <= 3 && w.rel.band(a, b) == Band::Ally && w.rel.s(a, b) < 70 && near(b) {
                    pairs.push((a, b));
                }
            }
        }
    }
    let day = w.cfg().budget_day[t as usize - 1];
    let st = w.cfg().budget_start[t as usize - 1];
    let has_nukes = w.nuclear(i);
    let r = &mut w.rng;
    if let Some(x) = r.pick(&al) {
        c.push((Agenda::KeepAlly(*x), 12));
    }
    if let Some(x) = r.pick(&rivals) {
        c.push((Agenda::Outfriend(*x), 12));
    }
    if let Some(x) = r.pick(&court) {
        c.push((Agenda::WinFriend(*x), 13));
    }
    if let Some(x) = r.pick(&hosts) {
        c.push((Agenda::HoldLease(*x), 7));
    }
    if let Some(x) = r.pick(&foes) {
        c.push((Agenda::Humble(*x), 9));
    }
    if let Some((x, y)) = r.pick(&pairs) {
        c.push((Agenda::BreakAlliance(*x, *y), 8));
    }
    if let Some(x) = r.pick(&foes) {
        c.push((Agenda::StopPivotTo(*x), 5));
    }
    if has_nukes {
        c.push((Agenda::NeverNuke, 7));
    }
    c.push((Agenda::BrokerPeace, if t >= 4 { 4 } else { 7 }));
    c.push((Agenda::NoInterned, if t >= 4 { 5 } else { 4 }));
    if t <= 3 {
        c.push((Agenda::KeepFleet, 4));
    }
    if human {
        let k = if t <= 2 { 4 } else { 2 };
        c.push((Agenda::FindSubs(k), 9));
    }
    c.push((Agenda::StayLow, if t >= 4 { 5 } else { 3 }));
    c.push((Agenda::SaveBudget(((st + day * 14) * 7 / 10 / 10) * 10), 7));
    let mut out = vec![];
    while out.len() < 3 {
        let ws: Vec<i64> = c.iter().map(|x| x.1).collect();
        let k = w.rng.weighted(&ws).unwrap();
        out.push(c.swap_remove(k).0);
    }
    out
}

/// how far the world has warmed to a country since the start, on a ruler that fits its size
fn warmth(w: &World, i: Nid) -> Fx {
    (w.friend_sum(i) - w.n(i).start_sum) / Fx::int(w.cfg().friends_ruler[w.tier(i) as usize - 1].max(1) as i64)
}
/// agendas, survival, friends, restraint
pub fn standing(w: &World, i: Nid) -> [i32; 4] {
    if w.midnight >= Fx::int(100) {
        return [0; 4];
    }
    let me = w.n(i);
    let ag = me.agendas.iter().filter(|a| check(w, i, **a).0).count() as i32 * 150;
    let cs: Vec<&CityS> = w.cities.iter().filter(|c| c.nation == i).collect();
    let alive = cs.iter().filter(|c| c.alive).count() as i32;
    let mut sv = 250 * alive / cs.len().max(1) as i32;
    if me.exile {
        sv = sv * 3 / 5;
    }
    // change against its own start. The world reacts more to large countries, so theirs is measured on a longer ruler
    let fr = (Fx::int(100) + warmth(w, i)).clamp(ZERO, Fx::int(200)).round() as i32;
    [ag, sv, fr, if me.first_use { 0 } else { 100 }]
}
impl World {
    pub fn finish(&mut self) {
        if self.over {
            return;
        }
        self.over = true;
        self.paused = false;
        let mut r: Vec<(Nid, [i32; 4])> = (0..self.count()).map(|i| (i, standing(self, i))).collect();
        // several can reach the top score, so a tie goes to whoever the world warmed to most
        r.sort_by_key(|(i, s)| (-s.iter().sum::<i32>(), -warmth(self, *i).0, *i));
        self.result = r;
        self.log(
            "end",
            if self.midnight >= Fx::int(100) {
                "Midnight. Everyone scores zero".into()
            } else {
                "The two weeks are over".into()
            },
            None,
            false,
            NONE,
            NONE,
        );
    }
}
