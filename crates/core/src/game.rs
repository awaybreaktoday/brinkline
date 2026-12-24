//! A match and its order book. Browser, server and replay all drive this same type.
use crate::orders::Order;
use crate::pack::*;
use crate::view::Query;
use crate::world::*;
use serde::{Deserialize, Serialize};

pub struct Game {
    pub w: World,
    pub log: Vec<(u64, Nid, Order)>,
    pack_hash: u64,
}
/// Enough to play a match again exactly.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Replay {
    pub pack: String,
    pub pack_hash: String,
    pub setup: Setup,
    pub orders: Vec<(u64, Nid, Order)>,
    pub ticks: u64,
    pub digest: String,
}

impl Game {
    pub fn new(pack: Pack, setup: Setup) -> Result<Game, String> {
        let pack_hash = pack.hash();
        Ok(Game { w: World::new(pack, setup)?, log: vec![], pack_hash })
    }
    pub fn tick(&mut self) {
        if !self.w.paused {
            self.w.tick();
        }
    }
    pub fn order(&mut self, h: Nid, o: Order) -> Result<String, String> {
        // every order is recorded, refused ones too: a refusal can still have rolled the dice
        self.log.push((self.w.tick_no, h, o.clone()));
        self.w.order(h, &o)
    }
    pub fn order_json(&mut self, h: Nid, s: &str) -> String {
        let r = if s.len() > 4000 {
            Err("Order too long".to_string())
        } else {
            serde_json::from_str::<Order>(s).map_err(|e| format!("Bad order: {e}")).and_then(|o| self.order(h, o))
        };
        match r {
            Ok(t) => serde_json::json!({"ok": t}),
            Err(e) => serde_json::json!({"err": e}),
        }
        .to_string()
    }
    pub fn view(&self, h: Nid, full: bool) -> String {
        self.w.view(h, full).to_string()
    }
    pub fn query(&self, h: Nid, s: &str) -> String {
        match serde_json::from_str::<Query>(s) {
            Ok(q) => self.w.query(h, &q).to_string(),
            Err(e) => serde_json::json!({"err": format!("Bad query: {e}")}).to_string(),
        }
    }
    pub fn replay(&self) -> Replay {
        Replay {
            pack: self.w.pack.pack.clone(),
            pack_hash: format!("{:016x}", self.pack_hash),
            setup: self.w.setup.clone(),
            orders: self.log.clone(),
            ticks: self.w.tick_no,
            digest: format!("{:016x}", self.w.digest()),
        }
    }
    /// Run a recorded match from the start.
    pub fn play(pack: Pack, r: &Replay) -> Result<Game, String> {
        let mut g = Game::new(pack, r.setup.clone())?;
        if format!("{:016x}", g.pack_hash) != r.pack_hash {
            return Err(format!("recorded with a different build of pack {}", r.pack));
        }
        let mut k = 0;
        loop {
            while k < r.orders.len() && r.orders[k].0 == g.w.tick_no {
                let _ = g.order(r.orders[k].1, r.orders[k].2.clone());
                k += 1;
            }
            if g.w.tick_no >= r.ticks || g.w.over {
                break;
            }
            g.w.tick();
        }
        Ok(g)
    }
}
