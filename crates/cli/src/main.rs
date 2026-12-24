//! The pipeline's tool: check a world pack, build it, run the nightly simulation, verify replays, search AI traces.
mod pack;
mod sims;
#[cfg(test)]
mod tests;

use brinkline_core::{game::*, world::*};
use std::process::ExitCode;

const HELP: &str = "brinkline <command>

  pack validate <dir>                       check a world pack; errors refuse it
  pack build <dir> <out.json>               write the pack the game loads
  sims <dir> [-n N] [-s SEED] [--gate]      play N matches with no players and compare with the balance targets
  human <dir> [-n N] [--nation ID]          play N matches with an idle player, to measure the clock and the pace
  trace <dir> <text> [-s SEED] [--nation ID]   one match, and every AI decision whose goal or reasons contain the text
  replay <dir> <replay.json>                run a recorded match and compare the final state
  record <dir> <out.json> [-s SEED]         write a replay of an AI match, for the browser to verify";

fn arg(a: &[String], k: &str) -> Option<String> {
    a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned()
}
fn run() -> Result<bool, String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let s = |i: usize| a.get(i).map(|x| x.as_str()).unwrap_or("");
    let num = |k: &str, d: u64| -> Result<u64, String> {
        arg(&a, k).map_or(Ok(d), |v| v.parse().map_err(|_| format!("{k} wants a number")))
    };
    match (s(0), s(1)) {
        ("pack", "validate") | ("pack", "build") => {
            let p = pack::load(s(2))?;
            let (e, w) = p.validate();
            for x in &w {
                println!("warning: {x}");
            }
            for x in &e {
                println!("error: {x}");
            }
            println!(
                "{}: {} nations, {} bases, {} treaties, {} hand-set pairs, {} scenarios, hash {:016x}",
                p.pack,
                p.nations.len(),
                p.bases.len(),
                p.treaties.len(),
                p.pairs.len(),
                p.scenarios.len(),
                p.hash()
            );
            if !e.is_empty() {
                return Err(format!("{} errors, pack refused", e.len()));
            }
            if s(1) == "build" {
                let o = s(3);
                if o.is_empty() {
                    return Err("where to?".into());
                }
                std::fs::write(o, serde_json::to_string(&p).unwrap()).map_err(|e| e.to_string())?;
                println!("wrote {o}");
            }
            Ok(true)
        }
        ("sims", d) => sims::run(pack::load(d)?, num("-n", 200)?, num("-s", 1)?, a.iter().any(|x| x == "--gate")),
        ("human", d) => {
            sims::human(pack::load(d)?, num("-n", 8)?, num("-s", 1)?, arg(&a, "--nation").unwrap_or("GBR".into()))
        }
        ("trace", d) => {
            let mut w = World::new(pack::load(d)?, Setup { seed: num("-s", 1)?, ..Default::default() })?;
            w.trace_on = true;
            while !w.over {
                w.tick();
            }
            let (t, n) = (s(2).to_lowercase(), arg(&a, "--nation").unwrap_or_default());
            let mut k = 0;
            for r in &w.trace {
                if (!n.is_empty() && r.nation != n)
                    || !(r.goal.to_lowercase().contains(&t) || r.reasons.iter().any(|x| x.to_lowercase().contains(&t)))
                {
                    continue;
                }
                k += 1;
                if k <= 60 {
                    println!(
                        "day {:>2} {:02}:{:02}  {}  {}\n    because: {}\n    scores:  {}\n    beliefs: {}",
                        r.t / 86_400_000 + 1,
                        r.t / 3_600_000 % 24,
                        r.t / 60_000 % 60,
                        r.nation,
                        r.goal,
                        r.reasons.join("; "),
                        r.scores.iter().map(|x| format!("{} {}", x.0, x.1)).collect::<Vec<_>>().join(" | "),
                        r.beliefs.join("; ")
                    );
                }
            }
            println!("{k} decisions match, of {}", w.trace.len());
            Ok(true)
        }
        ("record", d) => {
            let mut g = Game::new(pack::load(d)?, Setup { seed: num("-s", 1)?, ..Default::default() })?;
            while !g.w.over {
                g.tick();
            }
            let r = g.replay();
            std::fs::write(s(2), serde_json::to_string(&r).unwrap()).map_err(|e| e.to_string())?;
            println!("{} ticks, digest {}", r.ticks, r.digest);
            Ok(true)
        }
        ("replay", d) => {
            let r: Replay = serde_json::from_str(&std::fs::read_to_string(s(2)).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
            let g = Game::play(pack::load(d)?, &r)?;
            let now = g.replay().digest;
            println!("recorded {}\nreplayed {}", r.digest, now);
            if now == r.digest {
                println!("identical after {} ticks and {} orders", r.ticks, r.orders.len());
                Ok(true)
            } else {
                Err("the replay does not match".into())
            }
        }
        _ => {
            println!("{HELP}");
            Ok(s(0).is_empty() || s(0) == "help")
        }
    }
}
fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}
