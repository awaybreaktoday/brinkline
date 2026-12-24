//! The nightly gate: hundreds of matches with nobody playing, compared with the targets in the design document.
use brinkline_core::{pack::*, relations::*, world::*};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

#[derive(Default, Clone)]
struct Out {
    flips: usize,
    moved: usize,
    pivots: usize,
    saved: usize,
    breaks: u32,
    nuke: bool,
    dets: u32,
    midnight: f64,
    wars: usize,
    new_wars: usize,
    losses: usize,
    exiles: usize,
    win_tier: u8,
    avg: [f64; 5],
    zero: bool,
    tension: Vec<i32>,
    ms: u128,
    ag: [f64; 5],
    fr: [f64; 5],
    seed: u64,
    winner: String,
    acts: std::collections::BTreeMap<String, usize>,
    agendas: std::collections::BTreeMap<(String, u8), (usize, usize)>,
    alert: usize,
    war_steps: usize,
}

fn one(pack: &Pack, seed: u64) -> Result<Out, String> {
    let t = std::time::Instant::now();
    let mut w = World::new(pack.clone(), Setup { seed, ..Default::default() })?;
    w.trace_on = true;
    let live = w.rel.p.iter().filter(|p| p.hostile >= 2).count();
    while !w.over {
        w.tick();
    }
    let m = w.majors();
    let mut o = Out {
        seed,
        ms: t.elapsed().as_millis(),
        breaks: w.treaty_breaks,
        nuke: w.first_nuke != NONE,
        dets: w.detonations,
        midnight: w.midnight.f64(),
        ..Default::default()
    };
    o.flips = w.major_flips();
    for (i, a) in m.iter().enumerate() {
        for b in &m[i + 1..] {
            let p = w.rel.get(*a, *b);
            if Band::of(p.base.round()) != p.band {
                o.moved += 1;
            }
        }
    }
    for h in &w.hist {
        match h.kind {
            "pivot" => o.pivots += 1,
            "saved" => o.saved += 1,
            "war" => o.wars += 1,
            "loss" => o.losses += 1,
            "exile" => o.exiles += 1,
            _ => {}
        }
    }
    o.new_wars = o.wars;
    let _ = live;
    let mut cnt = [0.0; 5];
    for (i, s) in &w.result {
        let t = w.tier(*i) as usize - 1;
        cnt[t] += 1.0;
        o.avg[t] += s.iter().sum::<i32>() as f64;
        o.ag[t] += s[0] as f64;
        o.fr[t] += s[2] as f64;
    }
    for k in 0..5 {
        o.avg[k] /= cnt[k];
        o.ag[k] /= cnt[k];
        o.fr[k] /= cnt[k];
    }
    o.zero = w.result[0].1.iter().sum::<i32>() == 0;
    o.win_tier = w.tier(w.result[0].0);
    o.winner = w.name(w.result[0].0).to_string();
    o.tension = w.tension_log.iter().step_by(24).map(|x| x.1).collect();
    for i in 0..w.count() {
        for a in &w.n(i).agendas {
            let k = format!("{a:?}").split('(').next().unwrap().to_string();
            let e = o.agendas.entry((k, w.tier(i))).or_insert((0, 0));
            e.1 += 1;
            if brinkline_core::agenda::check(&w, i, *a).0 {
                e.0 += 1;
            }
        }
        if w.n(i).peak >= 5 {
            o.alert += 1;
        }
        if w.n(i).peak >= 4 {
            o.war_steps += 1;
        }
    }
    for r in &w.trace {
        let k = r.goal.split(' ').next().unwrap_or("").to_string()
            + if r.goal.starts_with("Go to war") { " to war" } else { "" };
        *o.acts.entry(k).or_insert(0) += 1;
    }
    Ok(o)
}
fn many(pack: &Pack, n: u64, seed: u64) -> Result<Vec<Out>, String> {
    let next = AtomicU64::new(0);
    let out = Mutex::new(vec![]);
    let err = Mutex::new(None);
    let cpus = std::thread::available_parallelism().map_or(2, |x| x.get());
    std::thread::scope(|s| {
        for _ in 0..cpus.min(n as usize) {
            s.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                if k >= n {
                    break;
                }
                match one(pack, seed + k) {
                    Ok(o) => out.lock().unwrap().push(o),
                    Err(e) => {
                        *err.lock().unwrap() = Some(e);
                        break;
                    }
                }
            });
        }
    });
    if let Some(e) = err.into_inner().unwrap() {
        return Err(e);
    }
    let mut v = out.into_inner().unwrap();
    v.sort_by_key(|o| o.seed);
    Ok(v)
}
fn med(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

pub fn run(pack: Pack, n: u64, seed: u64, gate: bool) -> Result<bool, String> {
    let t = std::time::Instant::now();
    let v = many(&pack, n, seed)?;
    let nf = v.len() as f64;
    let mean = |f: &dyn Fn(&Out) -> f64| v.iter().map(|o| f(o)).sum::<f64>() / nf;
    println!("{} matches in {:.1} s, {:.0} ms each", v.len(), t.elapsed().as_secs_f64(), mean(&|o| o.ms as f64));
    println!("pivots {:.1}, talked round {:.1}, new wars {:.1}, losses {:.1}, exiles {:.2}, treaties lost {:.1}, detonations {:.2}, worst Midnight {:.0}", mean(&|o| o.pivots as f64), mean(&|o| o.saved as f64), mean(&|o| o.wars as f64), mean(&|o| o.losses as f64), mean(&|o| o.exiles as f64), mean(&|o| o.breaks as f64), mean(&|o| o.dets as f64), v.iter().map(|o| o.midnight).fold(0.0, f64::max));
    let days = v[0].tension.len();
    println!(
        "tension by day: {}",
        (0..days)
            .map(|d| format!(
                "{:.0}",
                v.iter().map(|o| o.tension.get(d).copied().unwrap_or(0) as f64).sum::<f64>() / nf
            ))
            .collect::<Vec<_>>()
            .join(" ")
    );
    println!("tier  standing  agendas  friends  wins");
    let live: Vec<&Out> = v.iter().filter(|o| !o.zero).collect();
    let share = |t: u8| live.iter().filter(|o| o.win_tier == t).count() as f64 / live.len().max(1) as f64;
    let cnt: Vec<f64> = (1..=5)
        .map(|t| pack.nations.iter().filter(|x| x.tier == t).count() as f64 / pack.nations.len() as f64)
        .collect();
    for k in 0..5 {
        println!(
            "  {}   {:6.0}   {:6.0}   {:6.0}   {:.0}% of wins, {:.0}% of countries",
            k + 1,
            mean(&|o| o.avg[k]),
            mean(&|o| o.ag[k]),
            mean(&|o| o.fr[k]),
            share(k as u8 + 1) * 100.0,
            cnt[k] * 100.0
        );
    }
    let mut acts = std::collections::BTreeMap::new();
    for o in &v {
        for (k, c) in &o.acts {
            *acts.entry(k.clone()).or_insert(0) += c;
        }
    }
    let mut a: Vec<_> = acts.into_iter().collect();
    a.sort_by_key(|x| std::cmp::Reverse(x.1));
    println!(
        "decisions per match: {}",
        a.iter().take(26).map(|(k, c)| format!("{k} {:.0}", *c as f64 / nf)).collect::<Vec<_>>().join(", ")
    );
    let mut ag: std::collections::BTreeMap<String, [(usize, usize); 5]> = Default::default();
    for o in &v {
        for ((k, t), (a, b)) in &o.agendas {
            let e = &mut ag.entry(k.clone()).or_default()[*t as usize - 1];
            e.0 += a;
            e.1 += b;
        }
    }
    println!("agendas met, by tier:");
    for (k, r) in &ag {
        println!(
            "  {k:<14}{}",
            r.iter()
                .map(|x| if x.1 == 0 { "     -".into() } else { format!("{:>5.0}%", x.0 as f64 * 100.0 / x.1 as f64) })
                .collect::<String>()
        );
    }
    println!(
        "countries reaching open war {:.1}, nuclear alert {:.1}",
        mean(&|o| o.war_steps as f64),
        mean(&|o| o.alert as f64)
    );
    let flips = med(v.iter().map(|o| o.flips as f64).collect());
    let some = v.iter().filter(|o| o.flips > 0).count() as f64 / nf * 100.0;
    let moved = mean(&|o| o.moved as f64);
    let nuke = v.iter().filter(|o| o.nuke).count() as f64 / nf * 100.0;
    let small = (share(4) + share(5)) / (cnt[3] + cnt[4]);
    let end = v.iter().filter(|o| o.zero).count() as f64 / nf * 100.0;
    let checks = [
        ("median flips among the top 25", flips, 3.0, 9.0, "6"),
        ("matches with at least one flip, %", some, 85.0, 100.0, "90"),
        ("top-25 pairs that changed band, of 300", moved, 35.0, 85.0, "55"),
        ("matches with a nuclear weapon used, %", nuke, 10.0, 30.0, "20"),
        ("tier 4-5 wins against fair share", (small * 100.0).round() / 100.0, 0.8, 1.2, "1.0"),
        ("matches ending at Midnight 100, %", end, 0.0, 3.0, "rare"),
    ];
    println!("\n{:<44}{:>8}{:>10}{:>14}", "gate", "result", "target", "allowed");
    let mut ok = true;
    for (nm, x, lo, hi, want) in checks {
        let good = x >= lo && x <= hi;
        ok &= good;
        println!(
            "{:<44}{:>8.1}{:>10}{:>14}  {}",
            nm,
            x,
            want,
            format!("{lo}..{hi}"),
            if good { "ok" } else { "OUTSIDE" }
        );
    }
    if gate && !ok {
        return Err("the pack fails the balance gate".into());
    }
    Ok(true)
}

/// A player who never does anything, to see how the clock and the inbox behave.
pub fn human(pack: Pack, n: u64, seed: u64, nation: String) -> Result<bool, String> {
    for k in 0..n {
        let t = std::time::Instant::now();
        let mut w = World::new(
            pack.clone(),
            Setup {
                seed: seed + k,
                players: vec![Player { nation: nation.clone(), name: "Idle".into() }],
                ..Default::default()
            },
        )?;
        let h = w.humans()[0];
        let (mut real, mut asked, mut last) =
            ([0i64; 3], std::collections::BTreeMap::<String, i32>::new(), std::collections::BTreeSet::new());
        let mut views = 0usize;
        let mut vb = 0;
        let mut slowest = 0u128;
        let mut alerts = std::collections::BTreeMap::<String, i32>::new();
        let mut aid = 0u32;
        while !w.over {
            let t1 = std::time::Instant::now();
            w.tick();
            slowest = slowest.max(t1.elapsed().as_micros());
            real[w.mode as usize] += TICK_MS;
            for p in &w.prompts {
                if last.insert(p.id) {
                    *asked.entry(format!("{:?}", p.k)).or_insert(0) += 1;
                }
            }
            if w.tick_no % 200 == 0 {
                for a in &w.alerts {
                    if a.id > aid {
                        *alerts.entry(a.title.clone()).or_insert(0) += 1;
                        aid = a.id;
                    }
                }
            }
            if w.tick_no % 50 == 0 {
                vb += w.view(h, w.tick_no % 100 == 0).to_string().len();
                views += 1;
            }
        }
        println!(
            "seed {}: {:.1} real minutes (calm {:.1}, crisis {:.1}, launch {:.1}); {} questions {:?}",
            seed + k,
            w.real as f64 / 60_000.0,
            real[0] as f64 / 60_000.0,
            real[1] as f64 / 60_000.0,
            real[2] as f64 / 60_000.0,
            last.len(),
            asked
        );
        let al: Vec<String> = alerts.iter().filter(|a| *a.1 > 2).map(|a| format!("{} {}", a.0, a.1)).collect();
        println!("   alerts {}: {}", alerts.values().sum::<i32>(), al.join(", "));
        let r = w.result.iter().position(|x| x.0 == h).unwrap();
        println!(
            "   place {} with {:?}; view {} kB; slowest tick {:.1} ms; run took {:.1} s; midnight {:.0}",
            r + 1,
            w.result[r].1,
            vb / views / 1024,
            slowest as f64 / 1000.0,
            t.elapsed().as_secs_f64(),
            w.midnight.f64()
        );
    }
    Ok(true)
}
