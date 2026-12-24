use crate::pack::load;
use brinkline_core::{diplomacy::*, game::*, orders::*, pack::*, relations::*, view::Query, world::*};

fn pack() -> Pack {
    load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../worldpack/2026-12")).unwrap()
}
fn game(n: &str, seed: u64) -> (Game, Nid) {
    let g = Game::new(
        pack(),
        Setup { seed, players: vec![Player { nation: n.into(), name: "T".into() }], ..Default::default() },
    )
    .unwrap();
    let h = g.w.humans()[0];
    (g, h)
}
fn run(g: &mut Game, n: usize) {
    for _ in 0..n {
        g.tick();
    }
}

#[test]
fn pack_is_clean() {
    let (e, _) = pack().validate();
    assert!(e.is_empty(), "{e:?}");
}

#[test]
fn unsourced_pair_is_refused() {
    let mut p = pack();
    p.pairs[0].source = " ".into();
    assert!(p.validate().0.iter().any(|e| e.contains("no source")));
    let mut p = pack();
    p.nations[3].forces.ships += 1;
    assert!(p.validate().0.iter().any(|e| e.contains("force total")));
}

#[test]
fn same_orders_same_match() {
    let (mut g, h) = game("GBR", 9);
    let nor = g.w.find("NOR").unwrap();
    let isl = g.w.find("ISL").unwrap();
    let ship = g.w.units_of(h).find(|(_, u)| u.class == Class::Ship).unwrap().0;
    run(&mut g, 40);
    g.order(h, Order::Move { units: vec![ship], lat: 62.0, lon: -8.0, standing: false }).unwrap();
    g.order(h, Order::Aid { to: isl, amt: 40 }).unwrap();
    run(&mut g, 300);
    g.order(h, Order::Call { to: nor }).unwrap();
    g.order(h, Order::Say { text: "Share your radar with us, 20 in aid".into(), heard: None }).unwrap();
    let _ = g.order(h, Order::Aid { to: isl, amt: 9999 });
    run(&mut g, 900);
    let r: Replay = serde_json::from_str(&serde_json::to_string(&g.replay()).unwrap()).unwrap();
    assert_eq!(Game::play(pack(), &r).unwrap().replay().digest, r.digest);
    let mut other = r.clone();
    other.setup.seed += 1;
    assert_ne!(Game::play(pack(), &other).unwrap().replay().digest, r.digest);
}

/// The view is the only thing a client receives, so hidden things must be absent from it, not merely undrawn.
#[test]
fn view_keeps_secrets() {
    let (mut g, h) = game("GBR", 4);
    run(&mut g, 4000);
    let v = g.w.view(h, true);
    let s = v.to_string();
    for w in ["\"truth\"", "\"uid\"", "\"real\"", "\"salvo\"", "hidden", "trace"] {
        assert!(!s.contains(w), "leaked {w}");
    }
    for c in v["contacts"].as_array().unwrap() {
        let conf = c["conf"].as_i64().unwrap();
        if conf < 60 {
            assert!(c.get("o").is_none());
        }
        if conf < 30 {
            assert!(c.get("c").is_none());
        }
        if conf < 85 {
            assert!(c.get("name").is_none());
        }
    }
    assert!(g.query(h, r#"{"q":"reveal"}"#).contains("err"));
    assert!(g.query(h, r#"{"q":"trace"}"#).contains("err"));
    let rus = g.w.find("RUS").unwrap();
    let c = g.w.query(h, &Query::Nation { id: rus });
    assert!(c["agendas"].is_null() && c["goal"].is_null());
    // a real launch and a false alarm look the same to the country they point at
    let run1 = |real: bool| {
        let (mut g, h) = game("GBR", 4);
        let rus = g.w.find("RUS").unwrap();
        g.w.sweep_ms = 0;
        if real {
            let t = Target::City(g.w.cities.iter().position(|c| c.nation == h).unwrap() as u16);
            let from = g.w.capital(rus);
            g.w.fire(rus, SK::Nuke, 1, from, t, NO_UNIT, NONE);
        } else {
            g.w.false_alarm(h, rus);
        }
        let v = g.w.view(h, false);
        let k: Vec<String> = v["warnings"][0].as_object().unwrap().keys().cloned().collect();
        (k, v["salvos"].as_array().unwrap().len(), v["launching"].clone())
    };
    assert_eq!(run1(true), run1(false));
}

#[test]
fn orders_are_checked() {
    let (mut g, h) = game("ISL", 2);
    let gbr = g.w.find("GBR").unwrap();
    let theirs = g.w.units_of(gbr).next().unwrap().0;
    assert!(g.order(h, Order::Move { units: vec![theirs], lat: 60.0, lon: 0.0, standing: false }).is_err());
    assert!(g.order(h, Order::Move { units: vec![60_001], lat: 60.0, lon: 0.0, standing: false }).is_err());
    assert!(g.order(h, Order::Aid { to: 250, amt: 10 }).is_err());
    assert!(g.order(h, Order::Aid { to: gbr, amt: -50 }).is_err());
    assert!(g.order(h, Order::Aid { to: gbr, amt: 500 }).is_err());
    assert!(g.order(h, Order::Step { to: 5, at: None }).is_err());
    assert!(g.order(h, Order::Sandbox { op: Sandbox::Budget { amount: 5000 } }).is_err());
    assert!(g.order(h, Order::Offer { to: gbr, deal: Deal { aid: -100, ..Default::default() } }).is_err());
    assert!(g.order(h, Order::Strike { units: vec![theirs], target: Tgt::Base(60_000), nuke: false }).is_err());
    assert!(g.order_json(h, "{\"do\":\"aid\",\"to\":1,\"amt\":5,\"x\":1}").contains("err"));
    assert!(g.order_json(h, "nonsense").contains("err"));
}

#[test]
fn pivot_changes_the_map() {
    let (mut g, h) = game("GBR", 5);
    let (isl, rus) = (g.w.find("ISL").unwrap(), g.w.find("RUS").unwrap());
    let before = g.w.rel.s(h, isl);
    assert!(before >= 25);
    let b = g.w.port_of(isl);
    g.w.lease(isl, h, b, 4, 10, false);
    let u = g.w.units_of(h).find(|(_, u)| u.class == Class::Sub && !u.stealth).unwrap().0;
    {
        let b = b.unwrap();
        let p = g.w.bases[b as usize].pos;
        let x = &mut g.w.units[u as usize];
        x.home = b;
        x.at = Some(b);
        x.pos = p;
    }
    g.w.start_pivot(isl, rus, None);
    g.w.nm(isl).pivot.as_mut().unwrap().forced = true;
    run(&mut g, 60 * 37);
    assert!(g.w.rel.s(h, isl) < 25, "still {}", g.w.rel.s(h, isl));
    assert_eq!(g.w.units[u as usize].st, St::Interned);
    assert!(!g.w.rel.treaty(h, isl));
    // and money plus an apology buys the boat back
    let d = Deal { aid: 150, apology: true, want: vec![Want::Release], ..Default::default() };
    assert!(
        g.w.weigh(isl, h, &d).pct > g.w.weigh(isl, h, &Deal { want: vec![Want::Release], ..Default::default() }).pct
    );
    g.w.nm(h).budget = brinkline_core::fx::Fx::int(400);
    g.w.do_deal(h, isl, &d).unwrap();
    assert_eq!(g.w.units[u as usize].st, St::Ready);
}

#[test]
fn aid_talks_a_country_round() {
    let (mut g, h) = game("GBR", 5);
    let (isl, rus) = (g.w.find("ISL").unwrap(), g.w.find("RUS").unwrap());
    g.w.start_pivot(isl, rus, None);
    g.order(h, Order::Aid { to: isl, amt: 80 }).unwrap();
    run(&mut g, 60 * 38);
    assert!(g.w.rel.band(h, isl) >= Band::Friend);
    assert!(g.w.hist.iter().any(|x| x.kind == "saved" && x.by == h));
}

#[test]
fn clock_slows_and_is_rationed() {
    let (mut g, h) = game("GBR", 6);
    let rus = g.w.find("RUS").unwrap();
    run(&mut g, 10);
    assert_eq!(g.w.mode, Mode::Calm);
    g.w.hold_clock(Mode::Crisis, 5_000, h, "test");
    run(&mut g, 1);
    assert_eq!(g.w.mode, Mode::Crisis);
    run(&mut g, 60);
    assert_eq!(g.w.mode, Mode::Calm);
    for _ in 0..200 {
        g.w.hold_clock(Mode::Crisis, 60_000, h, "stalling");
        run(&mut g, 100);
    }
    assert!(g.w.n(h).crisis_ms <= 241_000, "{}", g.w.n(h).crisis_ms);
    let (mut g, h) = game("GBR", 6);
    run(&mut g, 10);
    g.w.dir.off = true;
    let held = g.w.n(h).held;
    g.w.false_alarm(h, rus);
    run(&mut g, 2);
    assert_eq!(g.w.mode, Mode::Launch);
    let t = g.w.real;
    while !g.w.warnings.is_empty() {
        g.tick();
    }
    let s = (g.w.real - t) / 1000;
    assert!((25..=110).contains(&s), "decided in {s} s");
    assert_eq!(g.w.n(h).held, held + 1);
}

#[test]
fn a_nuclear_shot_has_consequences() {
    let (mut g, h) = game("GBR", 6);
    let kaz = g.w.find("KAZ").unwrap();
    let c = g.w.cities.iter().position(|c| c.nation == kaz).unwrap() as u16;
    let from = g.w.capital(h);
    let fr = g.w.friend_sum(h);
    g.w.nm(kaz).aa = 0;
    g.w.fire(h, SK::Nuke, 1, from, Target::City(c), NO_UNIT, NONE);
    while g.w.salvos.iter().any(|s| s.kind == SK::Nuke) {
        g.tick();
    }
    assert_eq!(g.w.detonations, 1);
    assert!(!g.w.cities[c as usize].alive && g.w.friend_sum(h) < fr);
    assert_eq!(brinkline_core::agenda::standing(&g.w, h)[3], 0);
    assert_eq!(g.w.plumes.len(), 1);
    g.w.midnight = brinkline_core::fx::Fx::int(100);
    g.w.finish();
    assert!(g.w.result.iter().all(|r| r.1.iter().sum::<i32>() == 0));
}

#[test]
fn every_crisis_starts_and_ends() {
    for s in pack().scenarios {
        let mut g = Game::new(
            pack(),
            Setup {
                seed: s.seed,
                players: vec![Player { nation: s.nation.clone(), name: "T".into() }],
                mode: "crisis".into(),
                scenario: Some(s.id.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        let mut n = 0;
        while !g.w.over {
            g.tick();
            n += 1;
            assert!(n < 40_000, "{} never ends", s.id);
        }
        println!(
            "{}: {:?} after {:.1} real minutes",
            s.id,
            g.w.script.as_ref().unwrap().won,
            g.w.real as f64 / 60_000.0
        );
        assert!(g.w.script.as_ref().unwrap().won.is_some());
    }
}

#[test]
fn iceland_can_be_won() {
    let s = pack().scenarios.into_iter().find(|s| s.id == "iceland").unwrap();
    let mut g = Game::new(
        pack(),
        Setup {
            seed: s.seed,
            players: vec![Player { nation: "ISL".into(), name: "T".into() }],
            mode: "crisis".into(),
            scenario: Some("iceland".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let h = g.w.humans()[0];
    let gbr = g.w.find("GBR").unwrap();
    let ship = g.w.units_of(h).find(|(_, u)| u.class == Class::Ship).unwrap().0;
    run(&mut g, 20);
    g.order(h, Order::Look { at: gbr }).unwrap();
    let mut last = 99;
    while !g.w.over {
        g.tick();
        let st = g.w.script.as_ref().unwrap().step;
        if st != last {
            println!("step {st} at game minute {} real {:.1} min", g.w.now / MIN, g.w.real as f64 / 60_000.0);
            last = st;
        }
        if let Some(p) = g.w.prompts.first().map(|p| p.id) {
            if g.w.tick_no % 50 == 0 {
                let _ = g.order(h, Order::Answer { id: p, opt: if st == 6 { 1 } else { 0 } });
            }
        }
        if st == 5 && g.w.tick_no % 60 == 0 {
            if let Some(c) = g.w.contacts[&h]
                .iter()
                .filter(|c| g.w.units.get(c.uid as usize).map_or(false, |u| u.class == Class::Sub))
                .map(|c| c.no)
                .next()
            {
                let _ = g.order(h, Order::Shadow { unit: ship, contact: c });
                let _ = g.order(h, Order::Ping { unit: ship });
            }
        }
        if st == 7 && g.w.tick_no % 40 == 0 {
            let _ = g.order(h, Order::Call { to: gbr });
            let _ = g.order(h, Order::Say { text: "Thank you for the help".into(), heard: None });
        }
    }
    assert_eq!(g.w.script.as_ref().unwrap().won, Some(true));
    assert!(g.w.real < 13 * 60_000);
}

/// Two people at one table: what one does, the other hears about, and no dice answer for a person.
#[test]
fn people_hear_each_other() {
    let pack = pack();
    let s: brinkline_core::world::Setup = serde_json::from_value(serde_json::json!({"seed": 7, "players": [{"nation": "GBR", "name": "Ada"}, {"nation": "FRA", "name": "Bo"}], "mode": "flashpoint", "difficulty": 1, "live_wars_paused": true, "memory": []})).unwrap();
    let mut g = Game::new(pack, s).unwrap();
    let (a, b) = (g.w.find("GBR").unwrap(), g.w.find("FRA").unwrap());
    let heard = |g: &Game, h: u8, t: &str| g.w.alerts.iter().any(|x| x.to == h && x.title == t);
    g.order(a, Order::Aid { to: b, amt: 20 }).unwrap();
    assert!(heard(&g, b, "Aid") && !heard(&g, a, "Aid"));
    g.order(a, Order::Apologise { to: b }).unwrap();
    assert!(heard(&g, b, "Apology"));
    let budget = g.w.n(b).budget;
    g.order(a, Order::Threaten { to: b }).unwrap();
    let id = g.w.prompts.iter().find(|p| p.to == b && p.from == a).unwrap().id;
    g.order(b, Order::Answer { id, opt: 1 }).unwrap();
    assert!(heard(&g, a, "Ultimatum"));
    assert_eq!(g.w.n(b).budget, budget);
    assert!(!g.w.rel.get(a, b).sanctions, "nobody but the player imposes the player's sanctions");
    g.order(
        a,
        Order::Offer { to: b, deal: serde_json::from_value(serde_json::json!({"aid": 10, "want": []})).unwrap() },
    )
    .unwrap();
    let id = g.w.prompts.iter().find(|p| p.to == b && p.from == a).unwrap().id;
    g.order(b, Order::Answer { id, opt: 0 }).unwrap();
    assert!(heard(&g, a, "Accepted"));
}

fn long_night(answer: bool) -> Option<bool> {
    let mut g = Game::new(
        pack(),
        Setup {
            seed: 24,
            players: vec![Player { nation: "NOR".into(), name: "T".into() }],
            mode: "crisis".into(),
            scenario: Some("long-night".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let h = g.w.humans()[0];
    for k in 0..60_000 {
        if g.w.over {
            break;
        }
        if answer && k % 10 == 0 {
            if let Some(p) = g.w.prompts.first().cloned() {
                let opt = if p.k == PK::Cable { 1 } else { 0 };
                if g.order(h, Order::Answer { id: p.id, opt }).is_err() {
                    let _ = g.order(h, Order::Answer { id: p.id, opt: 2 });
                }
            }
            if g.w.warnings.iter().any(|w| w.choice == 0) {
                let _ = g.order(h, Order::Launch { choice: 1, who: None });
            }
        }
        g.tick();
    }
    g.w.script.as_ref().unwrap().won
}
#[test]
fn the_long_night_wants_an_answer() {
    assert_eq!(long_night(true), Some(true));
    assert_eq!(long_night(false), Some(false));
}

#[test]
fn a_doctored_picture_hides_and_is_found() {
    let (mut g, h) = game("GBR", 5);
    let nor = g.w.find("NOR").unwrap();
    let den = g.w.find("DNK").unwrap();
    let s0 = g.w.rel.score(h, nor);
    g.order(h, Order::Doctor { to: nor, on: true }).unwrap();
    g.w.act(h, den, EK::Strike, NONE);
    assert_eq!(g.w.rel.score(h, nor), s0, "Norway should not have seen that"); // a known liar is looked at harder: about one day in four
    g.w.nm(h).lies = 8;
    g.w.no_ai = true;
    let mut found = false;
    for _ in 0..95 {
        run(&mut g, 200);
        if g.w.n(h).doctored.is_empty() {
            found = true;
            break;
        }
    }
    assert!(found && g.w.rel.score(h, nor) < s0);
}
#[test]
fn the_midnight_threat_is_made_once() {
    let (mut g, h) = game("GBR", 5);
    assert!(g.order(h, Order::Brink).is_err());
    for b in g.w.bases.iter_mut().filter(|b| b.nation == h) {
        b.hp = 40;
    }
    g.w.nm(h).will = brinkline_core::fx::Fx::int(60);
    g.order(h, Order::Brink).unwrap();
    assert!(g.order(h, Order::Brink).is_err());
    let f = g.w.n(h).threats.1;
    run(&mut g, 1800);
    assert_eq!(g.w.n(h).brink, -1);
    assert!(g.w.n(h).helped || g.w.n(h).threats.1 == f + 2);
}
#[test]
fn staff_answer_when_a_player_is_away() {
    let (mut g, h) = game("GBR", 3);
    g.order(h, Order::Away { on: true }).unwrap();
    let rus = g.w.find("RUS").unwrap();
    let c = g.w.capital(h);
    g.w.ask(h, PK::Ultimatum, rus, NONE, 1, 24, Some(c), NONE);
    let b = g.w.n(h).budget;
    run(&mut g, 120);
    assert!(!g.w.prompts.iter().any(|p| p.k == PK::Ultimatum && p.from == rus));
    assert!(g.w.n(h).budget >= b - brinkline_core::fx::Fx::int(1));
    assert_eq!(g.w.n(h).step, 0);
}
#[test]
fn a_leader_remembers_the_last_match() {
    let start = |mem: i32| {
        let mut g = Game::new(
            pack(),
            Setup {
                seed: 9,
                players: vec![Player { nation: "GBR".into(), name: "T".into() }],
                memory: vec![("RUS".into(), mem)],
                ..Default::default()
            },
        )
        .unwrap();
        let h = g.w.humans()[0];
        let r = g.w.find("RUS").unwrap();
        let s = g.w.rel.score(h, r);
        g.order(h, Order::Call { to: r }).unwrap();
        (s, g.w.calls[&h].lines[0].1.clone())
    };
    let (none, bad) = (start(0), start(-20));
    assert!(bad.0 < none.0, "{none:?} {bad:?}");
    let l = bad.1.to_lowercase();
    assert!(["last", "remember", "again"].iter().any(|x| l.contains(x)), "{l}");
    assert_ne!(none.1, bad.1);
}
