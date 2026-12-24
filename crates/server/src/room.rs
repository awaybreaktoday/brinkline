//! A room is a lobby, then a match, then a reveal. One task owns it, and everything reaches it as a message.
use crate::{config::Role, metrics::up, voice, App};
use axum::extract::ws::{Message, WebSocket};
use brinkline_core::{
    game::Game,
    orders::Order,
    pack::{Nid, NONE},
    world::Setup,
};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        Arc,
    },
    time::{Duration, Instant},
};
use tokio::sync::{mpsc, oneshot};

const SEATS: usize = 8;
pub enum Msg {
    Join { name: String, seat: String, tx: mpsc::Sender<String>, reply: oneshot::Sender<Result<(usize, u64), String>> },
    From { i: usize, c: u64, m: Value },
    Left { i: usize, c: u64 },
    Heard { i: usize, id: Value, text: String, got: Option<(brinkline_core::diplomacy::Intent, i32)> },
    Worded { h: Nid, t0: i64, n: usize, line: Option<String> },
}
struct Seat {
    name: String,
    nation: Option<usize>,
    token: String,
    tx: Option<mpsc::Sender<String>>,
    conn: u64,
    voice: bool,
    fresh: bool,
    lines: u32,
    busy: bool,
    gone: Option<Instant>,
}

pub fn random(n: usize) -> String {
    const A: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
    let mut b = vec![0u8; n * 2];
    getrandom::fill(&mut b).expect("randomness");
    b.iter().filter(|x| (**x as usize) < 240).take(n).map(|x| A[*x as usize % 24] as char).collect::<String>()
}
fn tidy(s: &str, n: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(n).collect::<String>().trim().to_string()
}
fn code_of(v: &Value) -> String {
    v["code"]
        .as_str()
        .unwrap_or("")
        .chars()
        .filter(|c| c.is_ascii_alphabetic())
        .take(6)
        .collect::<String>()
        .to_uppercase()
}
pub fn fail(why: &str) -> String {
    json!({"t": "fail", "why": why}).to_string()
}

/// One player's socket, from hello to goodbye.
pub async fn connect(app: Arc<App>, ws: WebSocket) {
    let (mut out, mut inp) = ws.split();
    let hello = match tokio::time::timeout(Duration::from_secs(10), inp.next()).await {
        Ok(Some(Ok(Message::Text(t)))) => serde_json::from_str::<Value>(&t).unwrap_or(Value::Null),
        _ => return,
    };
    if hello["t"] != "hello" {
        let _ = out.send(Message::Text(fail("That is not a player").into())).await;
        return;
    }
    let (tx, mut rx) = mpsc::channel::<String>(64);
    let (room, i, c) = match join(&app, &hello, tx).await {
        Ok(x) => x,
        Err(e) => {
            let _ = out.send(Message::Text(fail(&e).into())).await;
            let _ = out.close().await;
            return;
        }
    };
    app.m.players.fetch_add(1, Relaxed);
    let writer = tokio::spawn(async move {
        loop {
            tokio::select! { m = rx.recv() => match m { Some(s) => if out.send(Message::Text(s.into())).await.is_err() { break }, None => break }, _ = tokio::time::sleep(Duration::from_secs(20)) => if out.send(Message::Ping(Default::default())).await.is_err() { break } }
        }
        let _ = out.close().await;
    });
    // a hand on a mouse needs a few messages a second. Anything past that waits its turn or is dropped
    let (mut tokens, mut last) = (40.0f64, Instant::now());
    while let Ok(Some(Ok(m))) = tokio::time::timeout(Duration::from_secs(70), inp.next()).await {
        let Message::Text(t) = m else {
            if matches!(m, Message::Close(_)) {
                break;
            }
            continue;
        };
        let now = Instant::now();
        tokens = (tokens + now.duration_since(last).as_secs_f64() * 20.0).min(40.0);
        last = now;
        if tokens < 1.0 {
            up(&app.m.limited);
            continue;
        }
        tokens -= 1.0;
        let Ok(v) = serde_json::from_str::<Value>(&t) else { continue };
        if room.send(Msg::From { i, c, m: v }).await.is_err() {
            break;
        }
    }
    let _ = room.send(Msg::Left { i, c }).await;
    app.m.players.fetch_sub(1, Relaxed);
    writer.abort();
}
async fn join(
    app: &Arc<App>,
    hello: &Value,
    tx: mpsc::Sender<String>,
) -> Result<(mpsc::Sender<Msg>, usize, u64), String> {
    let code = code_of(hello);
    let name = tidy(hello["name"].as_str().unwrap_or(""), 24);
    let name = if name.is_empty() { "Guest".into() } else { name };
    let seat = tidy(hello["seat"].as_str().unwrap_or(""), 40);
    let room = {
        let mut rooms = app.rooms.lock().unwrap();
        let found = if code.is_empty() { None } else { rooms.get(&code).cloned() };
        match found {
            Some(r) => r,
            None => {
                // a match server is told its code by the front that asked for it
                if !code.is_empty() && !(app.cfg.role == Role::Match && hello["make"] == true) {
                    return Err("No match has that code".into());
                }
                if app.draining.load(Relaxed) {
                    return Err("This server is closing. Try again in a moment".into());
                }
                if rooms.len() >= app.cfg.max_matches {
                    return Err("Every seat in the house is taken. Try again soon".into());
                }
                let code = if code.is_empty() {
                    loop {
                        let c = random(5);
                        if !rooms.contains_key(&c) {
                            break c;
                        }
                    }
                } else {
                    code
                };
                let (s, r) = mpsc::channel(256);
                rooms.insert(code.clone(), s.clone());
                tokio::spawn(run(app.clone(), code, s.clone(), r));
                s
            }
        }
    };
    let (rt, rr) = oneshot::channel();
    room.send(Msg::Join { name, seat, tx, reply: rt }).await.map_err(|_| "That match has just ended".to_string())?;
    let (i, c) = rr.await.map_err(|_| "That match has just ended".to_string())??;
    Ok((room, i, c))
}

struct Room {
    app: Arc<App>,
    code: String,
    me: mpsc::Sender<Msg>,
    seats: Vec<Seat>,
    game: Option<Game>,
    conns: u64,
    spent: Arc<AtomicU64>,
    words: HashMap<(Nid, i64, usize), Option<String>>,
    over: Option<Instant>,
    empty: Option<Instant>,
}
async fn run(app: Arc<App>, code: String, me: mpsc::Sender<Msg>, mut rx: mpsc::Receiver<Msg>) {
    let mut r = Room {
        app: app.clone(),
        code: code.clone(),
        me,
        seats: vec![],
        game: None,
        conns: 0,
        spent: Default::default(),
        words: HashMap::new(),
        over: None,
        empty: Some(Instant::now()),
    };
    let mut beat = tokio::time::interval(Duration::from_millis(100));
    beat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut next = Instant::now();
    loop {
        tokio::select! {
            m = rx.recv() => { let Some(m) = m else { break }; r.take(m); }
            _ = beat.tick() => {
                let now = Instant::now(); if r.empty.is_some_and(|t| t.elapsed() > app.cfg.empty) || r.over.is_some_and(|t| t.elapsed() > Duration::from_secs(600)) { break }
                // catch up by at most three ticks, then let it go: a late world is better than a jumping one
                let mut n = 0; while now >= next && n < 3 { r.tick(); next += Duration::from_millis(100); n += 1; } if now > next + Duration::from_millis(300) { up(&app.m.late); next = now; }
            }
        }
    }
    app.rooms.lock().unwrap().remove(&code);
    tracing::info!(room = %code, "closed");
    if app.cfg.role == Role::Match {
        app.agones.shutdown().await;
        app.done.notify_one();
    }
}
impl Room {
    /// replies must arrive. A client that cannot take one is gone
    fn say(&mut self, i: usize, s: String) {
        let Some(tx) = &self.seats[i].tx else { return };
        if tx.try_send(s).is_err() {
            self.seats[i].tx = None;
            self.quiet();
        }
    }
    fn all(&mut self, s: &Value) {
        let s = s.to_string();
        for i in 0..self.seats.len() {
            self.say(i, s.clone());
        }
    }
    fn quiet(&mut self) {
        let any = self.seats.iter().any(|s| s.tx.is_some());
        if any {
            self.empty = None
        } else if self.empty.is_none() {
            self.empty = Some(Instant::now())
        }
    }
    fn lobby(&mut self) {
        let p: Vec<Value> = self.seats.iter().map(|s| json!({"name": s.name, "nation": s.nation.map_or("", |n| &self.app.pack.nations[n].id), "ready": s.nation.is_some(), "here": s.tx.is_some()})).collect();
        let v = self.app.voice.on();
        for i in 0..self.seats.len() {
            let s = json!({"t": "lobby", "l": {"code": self.code, "host": i == 0, "you": i, "started": self.game.is_some(), "players": p, "mode": "flashpoint", "seat": self.seats[i].token, "voice": v, "hosted": self.seats[i].voice}}).to_string();
            self.say(i, s);
        }
    }
    fn take(&mut self, m: Msg) {
        match m {
            Msg::Join { name, seat, tx, reply } => {
                let back = if seat.is_empty() { None } else { self.seats.iter().position(|s| s.token == seat) };
                let i = match back {
                    Some(i) => i,
                    None => {
                        if self.game.is_some() {
                            let _ = reply.send(Err("That match has already started".into()));
                            return;
                        }
                        if self.seats.len() >= SEATS {
                            let _ = reply.send(Err("That match is full".into()));
                            return;
                        }
                        self.seats.push(Seat {
                            name,
                            nation: None,
                            token: random(24),
                            tx: None,
                            conn: 0,
                            voice: false,
                            fresh: true,
                            lines: 0,
                            busy: false,
                            gone: None,
                        });
                        self.seats.len() - 1
                    }
                };
                self.conns += 1;
                let s = &mut self.seats[i];
                s.tx = Some(tx);
                s.conn = self.conns;
                s.fresh = true;
                s.gone = None;
                let c = self.conns;
                self.away(i, false);
                if reply.send(Ok((i, c))).is_err() {
                    self.seats[i].tx = None;
                }
                self.quiet();
                self.lobby();
                if self.game.is_some() {
                    self.say(i, json!({"t": "ready"}).to_string());
                    self.show(i, true);
                }
            }
            Msg::Left { i, c } => {
                if self.seats.get(i).is_some_and(|s| s.conn == c) {
                    self.seats[i].tx = None;
                    self.seats[i].gone = Some(Instant::now());
                    if self.game.is_none() {
                        self.seats.remove(i);
                    }
                    self.quiet();
                    self.lobby();
                }
            }
            // seats move up when somebody leaves the lobby, so the connection number is what counts
            Msg::From { i, c, m } => {
                let Some(i) = self
                    .seats
                    .get(i)
                    .filter(|s| s.conn == c)
                    .map(|_| i)
                    .or_else(|| self.seats.iter().position(|s| s.conn == c))
                else {
                    return;
                };
                self.from(i, m);
            }
            Msg::Heard { i, id, text, got } => {
                if self.seats.get(i).is_none() {
                    return;
                }
                self.seats[i].busy = false;
                self.order(i, id, Order::Say { text, heard: got });
            }
            Msg::Worded { h, t0, n, line } => {
                match line {
                    Some(l) => {
                        self.words.insert((h, t0, n), Some(l));
                    }
                    None => {
                        self.words.remove(&(h, t0, n));
                    }
                }
                if let Some(i) = self.seat_of(h) {
                    self.show(i, false);
                }
            }
        }
    }
    fn nid(&self, i: usize) -> Nid {
        self.seats[i].nation.map_or(NONE, |n| n as Nid)
    }
    fn seat_of(&self, h: Nid) -> Option<usize> {
        self.seats.iter().position(|s| s.nation == Some(h as usize))
    }
    fn from(&mut self, i: usize, m: Value) {
        let id = m["id"].clone();
        let reply = |r: Value| json!({"t": "reply", "id": id, "r": r}).to_string();
        match m["t"].as_str().unwrap_or("") {
            "voice" => {
                self.seats[i].voice = m["on"] == true;
                self.lobby();
            }
            "pick" if self.game.is_none() => {
                let want = m["nation"].as_str().unwrap_or("");
                let n = self.app.pack.nations.iter().position(|n| n.id == want);
                if n.is_some() && self.seats.iter().enumerate().any(|(k, s)| k != i && s.nation == n) {
                    self.say(i, json!({"t": "note", "text": "Somebody already leads that country"}).to_string());
                    return;
                }
                self.seats[i].nation = n;
                self.lobby();
            }
            "start" if self.game.is_none() && i == 0 => self.start(&m),
            "query" => {
                let r = match &self.game {
                    Some(g) => serde_json::from_str(&g.query(self.nid(i), &m["q"].to_string())).unwrap_or(Value::Null),
                    None => json!({"err": "The match has not started"}),
                };
                let s = reply(r);
                self.say(i, s);
            }
            "replay" => {
                let r = match &self.game {
                    Some(g) if self.over.is_some() || self.seats.len() == 1 => {
                        serde_json::to_value(g.replay()).unwrap_or_default()
                    }
                    _ => json!({"err": "The recording opens when the match ends"}),
                };
                let s = reply(r);
                self.say(i, s);
            }
            "order" => {
                if self.game.is_none() {
                    let s = reply(json!({"err": "The match has not started"}));
                    self.say(i, s);
                    return;
                }
                let mut o = match serde_json::from_value::<Order>(m["o"].clone()) {
                    Ok(o) => o,
                    Err(e) => {
                        let s = reply(json!({"err": format!("Bad order: {e}")}));
                        self.say(i, s);
                        return;
                    }
                };
                if matches!(o, Order::Away { .. }) {
                    let s = reply(json!({"err": "Not yours to give"}));
                    self.say(i, s);
                    return;
                }
                if let Order::Say { text, heard } = &mut o {
                    *heard = None;
                    let app = self.app.clone();
                    if self.hosted(i) {
                        if self.seats[i].busy {
                            let s = reply(json!({"err": "They are still answering"}));
                            self.say(i, s);
                            return;
                        }
                        self.seats[i].busy = true;
                        let (me, text, spent) = (self.me.clone(), text.clone(), self.spent.clone());
                        tokio::spawn(async move {
                            let got = app.voice.hear(&text, &spent, &app.m).await;
                            let _ = me.send(Msg::Heard { i, id, text, got }).await;
                        });
                        return;
                    }
                }
                self.order(i, id, o);
            }
            _ => {}
        }
    }
    fn hosted(&self, i: usize) -> bool {
        self.app.voice.on() && self.seats[i].voice && self.seats[i].lines < self.app.cfg.voice_lines_player
    }
    fn order(&mut self, i: usize, id: Value, o: Order) {
        let h = self.nid(i);
        let talk = matches!(o, Order::Say { .. } | Order::Intent { .. } | Order::Offer { .. } | Order::Call { .. });
        let Some(g) = &mut self.game else { return };
        up(&self.app.m.orders);
        let r = match g.order(h, o.clone()) {
            Ok(s) => json!({"ok": s}),
            Err(e) => {
                up(&self.app.m.refused);
                json!({"err": e})
            }
        };
        let ok = r.get("ok").is_some();
        self.say(i, json!({"t": "reply", "id": id, "r": r}).to_string());
        if ok && talk && self.hosted(i) {
            self.reword(i, h, &o);
        }
        self.show(i, true);
    }
    /// the engine has spoken in a template. Ask for the same thing in this leader's own voice
    fn reword(&mut self, i: usize, h: Nid, o: &Order) {
        let Some(g) = &self.game else { return };
        let Some(c) = g.w.calls.get(&h) else { return };
        let n = c.lines.len();
        let Some((false, say)) = c.lines.last() else { return };
        let (key, l) = ((h, c.t0, n - 1), &g.w.n(c.with).leader);
        if self.words.contains_key(&key) {
            return;
        }
        let intent = match o {
            Order::Say { heard: Some((x, _)), .. } => json!(x),
            Order::Intent { intent, .. } => json!(intent),
            Order::Offer { .. } => json!("offer"),
            _ => json!("greet"),
        };
        let b = voice::Brief {
            speaker: g.w.the(c.with),
            title: l.title.into(),
            temper: voice::temper(l),
            player_intent: intent.as_str().unwrap_or("unknown").into(),
            engine_terms: json!(c.counter),
            reasons: c.reasons.clone(),
            say: say.clone(),
        };
        self.words.insert(key, None);
        self.seats[i].lines += 1;
        let (app, me, spent) = (self.app.clone(), self.me.clone(), self.spent.clone());
        tokio::spawn(async move {
            let line = app.voice.word(&b, &spent, &app.m).await;
            let _ = me.send(Msg::Worded { h: key.0, t0: key.1, n: key.2, line }).await;
        });
    }
    fn start(&mut self, m: &Value) {
        if self.seats.iter().any(|s| s.nation.is_none()) {
            self.say(0, json!({"t": "note", "text": "Everyone needs a country"}).to_string());
            return;
        }
        let mut b = [0u8; 8];
        getrandom::fill(&mut b).expect("randomness");
        let mode = if m["mode"] == "sandbox" { "sandbox" } else { "flashpoint" };
        let players: Vec<Value> = self
            .seats
            .iter()
            .map(|s| json!({"nation": self.app.pack.nations[s.nation.unwrap()].id, "name": s.name}))
            .collect();
        let setup = json!({"seed": u64::from_le_bytes(b) >> 12, "players": players, "mode": mode, "difficulty": m["difficulty"].as_u64().unwrap_or(1).min(2), "live_wars_paused": m["live_wars_paused"].as_bool().unwrap_or(true), "memory": []});
        let g = serde_json::from_value::<Setup>(setup)
            .map_err(|e| e.to_string())
            .and_then(|s| Game::new(self.app.pack.clone(), s));
        match g {
            Ok(mut g) => {
                g.w.trace_on = mode == "sandbox";
                self.game = Some(g);
            }
            Err(e) => {
                tracing::error!(error = %e, "match did not start");
                self.all(&json!({"t": "note", "text": "The match could not start"}));
                return;
            }
        }
        up(&self.app.m.started);
        tracing::info!(room = %self.code, players = self.seats.len(), mode, "match started");
        let a = self.app.clone();
        if a.cfg.role == Role::Match {
            tokio::spawn(async move { a.agones.allocated().await });
        }
        self.lobby();
        self.all(&json!({"t": "ready"}));
        for i in 0..self.seats.len() {
            self.show(i, true);
        }
    }
    /// a player who stays gone gets a caretaker, not a new brain: staff answer the mail and start nothing
    fn away(&mut self, i: usize, on: bool) {
        let h = self.nid(i);
        if let Some(g) = &mut self.game {
            if g.w.n(h).away != on {
                let _ = g.order(h, Order::Away { on });
            }
        }
    }
    fn tick(&mut self) {
        for i in 0..self.seats.len() {
            if self.seats[i].gone.is_some_and(|t| t.elapsed() > self.app.cfg.away) {
                self.seats[i].gone = None;
                self.away(i, true);
            }
        }
        if self.over.is_some() {
            return;
        }
        let Some(g) = &mut self.game else { return };
        let t = Instant::now();
        g.tick();
        let (n, over) = (g.w.tick_no, g.w.over);
        // everybody is sent a view on the same beat, whatever happened, so the timing says nothing
        if n % 2 == 0 || over {
            for i in 0..self.seats.len() {
                let full = over || n % 20 == 0 || self.seats[i].fresh;
                self.show(i, full);
            }
        }
        self.app.m.tick(t.elapsed());
        if over {
            self.end();
        }
    }
    fn show(&mut self, i: usize, full: bool) {
        let h = self.nid(i);
        let hosted = self.app.voice.on() && self.seats[i].voice;
        let (Some(g), Some(tx)) = (&self.game, &self.seats[i].tx) else { return };
        if tx.capacity() < 8 {
            self.seats[i].fresh = true;
            up(&self.app.m.dropped);
            return;
        }
        let mut v = g.w.view(h, full);
        if let Some(c) = g.w.calls.get(&h) {
            if v["call"].is_object() {
                v["call"]["hosted"] = json!(hosted);
                for (k, l) in v["call"]["lines"].as_array_mut().into_iter().flatten().enumerate() {
                    if let Some(w) = self.words.get(&(h, c.t0, k)) {
                        l[1] = json!(w.as_deref().unwrap_or("..."));
                    }
                }
            }
        }
        if full {
            self.seats[i].fresh = false;
        }
        up(&self.app.m.views);
        self.say(i, json!({"t": "view", "v": v}).to_string());
    }
    fn end(&mut self) {
        self.over = Some(Instant::now());
        up(&self.app.m.finished);
        let Some(g) = &self.game else { return };
        tracing::info!(room = %self.code, ticks = g.w.tick_no, detonations = g.w.detonations, "match over");
        if let Some(d) = &self.app.cfg.replays {
            let (p, r) = (d.join(format!("{}-{}.json", g.w.setup.seed, self.code)), g.replay());
            tokio::task::spawn_blocking(move || {
                if let Err(e) = serde_json::to_vec(&r)
                    .map_err(|e| e.to_string())
                    .and_then(|b| std::fs::write(&p, b).map_err(|e| e.to_string()))
                {
                    tracing::warn!(error = %e, "replay not saved");
                }
            });
        }
    }
}
