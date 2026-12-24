//! Real sockets, real matches, and stand-ins for the things we do not own: Kubernetes, the Agones sidecar and a language model.
use crate::{
    agones::Agones,
    build,
    config::{Config, Role, VoiceKind},
    router, App,
};
use axum::{
    extract::{Path, Query, State},
    routing::{get, post},
    Json, Router,
};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{atomic::Ordering::Relaxed, Arc, Mutex},
    time::Duration,
};
use tokio::net::TcpStream;
use tokio_tungstenite::{
    tungstenite::{client::IntoClientRequest, Message},
    MaybeTlsStream, WebSocketStream,
};

async fn listen(r: Router) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let a = l.local_addr().unwrap().to_string();
    tokio::spawn(async move { axum::serve(l, r).await.unwrap() });
    a
}
async fn up(cfg: Config) -> (Arc<App>, String) {
    let a = build(cfg).unwrap();
    let at = listen(router(a.clone())).await;
    (a, at)
}
struct P {
    ws: WebSocketStream<MaybeTlsStream<TcpStream>>,
    n: u64,
    last: Value,
    code: String,
    seat: String,
}
impl P {
    async fn hello(at: &str, h: Value) -> P {
        let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://{at}/ws")).await.unwrap();
        ws.send(Message::Text(h.to_string().into())).await.unwrap();
        P { ws, n: 0, last: Value::Null, code: String::new(), seat: String::new() }
    }
    async fn new(at: &str, name: &str, code: &str) -> P {
        let mut p = P::hello(at, json!({"t": "hello", "name": name, "code": code})).await;
        let l = p.until("lobby").await;
        p.code = l["l"]["code"].as_str().unwrap().into();
        p.seat = l["l"]["seat"].as_str().unwrap().into();
        p
    }
    async fn send(&mut self, m: Value) {
        self.ws.send(Message::Text(m.to_string().into())).await.unwrap();
    }
    async fn next(&mut self) -> Value {
        loop {
            match tokio::time::timeout(Duration::from_secs(8), self.ws.next()).await.expect("the server went quiet") {
                Some(Ok(Message::Text(t))) => {
                    let v: Value = serde_json::from_str(&t).unwrap();
                    if v["t"] == "view" {
                        self.last = v["v"].clone();
                    }
                    return v;
                }
                Some(Ok(_)) => {}
                x => panic!("closed: {x:?}"),
            }
        }
    }
    async fn until(&mut self, t: &str) -> Value {
        loop {
            let m = self.next().await;
            if m["t"] == t {
                return m;
            }
            assert_ne!(m["t"], "fail", "{m}");
        }
    }
    async fn ask(&mut self, t: &str, k: &str, v: Value) -> Value {
        self.n += 1;
        let id = self.n;
        self.send(json!({"t": t, "id": id, k: v})).await;
        loop {
            let m = self.until("reply").await;
            if m["id"] == id {
                return m["r"].clone();
            }
        }
    }
    async fn order(&mut self, o: Value) -> Value {
        self.ask("order", "o", o).await
    }
    async fn query(&mut self, q: Value) -> Value {
        self.ask("query", "q", q).await
    }
}
/// two players in a running match
async fn two(at: &str) -> (P, P) {
    let mut a = P::new(at, "Ada", "").await;
    let mut b = P::new(at, "Bo", &a.code.clone().to_lowercase()).await;
    a.send(json!({"t": "pick", "nation": "GBR"})).await;
    b.send(json!({"t": "pick", "nation": "RUS"})).await;
    loop {
        let l = a.until("lobby").await;
        if l["l"]["players"].as_array().unwrap().iter().filter(|p| p["ready"] == true).count() == 2 {
            break;
        }
    }
    a.send(json!({"t": "start", "difficulty": 1})).await;
    a.until("ready").await;
    b.until("ready").await;
    (a, b)
}

#[tokio::test]
async fn a_match_for_two() {
    let (app, at) = up(Config::test(Role::Solo)).await;
    let mut a = P::new(&at, "Ada", "").await;
    let mut b = P::new(&at, "Bo\u{7}", &a.code.clone()).await;
    a.send(json!({"t": "pick", "nation": "GBR"})).await;
    a.until("lobby").await;
    b.send(json!({"t": "pick", "nation": "GBR"})).await;
    assert_eq!(b.until("note").await["text"], "Somebody already leads that country");
    a.send(json!({"t": "start"})).await;
    assert_eq!(a.until("note").await["text"], "Everyone needs a country");
    b.send(json!({"t": "pick", "nation": "RUS"})).await;
    b.send(json!({"t": "start"})).await;
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert_eq!(app.m.started.load(Relaxed), 0, "only the host starts");
    a.send(json!({"t": "start", "difficulty": 1})).await;
    a.until("ready").await;
    b.until("ready").await;
    a.until("view").await;
    b.until("view").await;
    assert_ne!(a.last["me"], b.last["me"]);
    // nobody may stop the clock for the other, or read the recording before the end
    assert!(a.order(json!({"do": "pause", "on": true})).await["err"].is_string());
    assert!(a.ask("replay", "x", json!(0)).await["err"].is_string());
    assert!(a.order(json!({"do": "sandbox", "op": {"reveal": true}})).await["err"].is_string());
    let r = a.query(json!({"q": "reveal"})).await;
    assert!(r["agendas"].is_null(), "{r}");
    assert!(a.order(json!({"do": "nonsense"})).await["err"].is_string());
    // no late joiners, and no strangers in somebody's chair
    let mut c = P::hello(&at, json!({"t": "hello", "name": "Cy", "code": a.code, "seat": "AAAA"})).await;
    assert_eq!(c.next().await["why"], "That match has already started");
    let mut c = P::hello(&at, json!({"t": "hello", "code": "ZZZZZ"})).await;
    assert_eq!(c.next().await["why"], "No match has that code");
}
#[tokio::test]
async fn what_you_cannot_see_is_never_sent() {
    let (_app, at) = up(Config::test(Role::Solo)).await;
    let (mut a, mut b) = two(&at).await;
    a.until("view").await;
    b.until("view").await;
    let me = b.last["me"].as_i64().unwrap();
    let mut owned = 0;
    // every unit Bo is sent is Bo's, or is a contact with an uncertainty, and Ada's order leaves no mark on Bo's traffic
    let subs: Vec<Value> = a.last["units"].as_array().unwrap().iter().filter(|u| u["c"] == "sub").cloned().collect();
    assert!(!subs.is_empty());
    a.send(json!({"t": "order", "id": 1, "o": {"do": "move", "units": [subs[0]["id"]], "lat": 58.0, "lon": -20.0}}))
        .await;
    let (mut gaps, mut t, mut full) = (vec![], std::time::Instant::now(), 0);
    for k in 0..24 {
        b.until("view").await;
        if k > 0 {
            gaps.push(t.elapsed().as_millis());
        }
        t = std::time::Instant::now();
        if b.last["nations"].is_array() {
            full += 1;
        }
        for u in b.last["units"].as_array().unwrap() {
            owned += 1;
            assert!(u.get("o").is_none_or(|o| *o == me), "a foreign unit in the units list: {u}");
        }
        let s = b.last.to_string();
        assert!(!s.contains("agendas\":{") && !s.contains("\"seed\""), "{s}");
    }
    assert!(owned > 0);
    gaps.sort();
    let mid = gaps[gaps.len() / 2];
    assert!((150..260).contains(&mid), "five views a second, got one each {mid} ms");
    assert!(full >= 1);
}
#[tokio::test]
async fn a_dropped_line_finds_its_seat() {
    let (_app, at) = up(Config::test(Role::Solo)).await;
    let (mut a, b) = two(&at).await;
    let (code, seat) = (b.code.clone(), b.seat.clone());
    drop(b);
    a.until("lobby").await;
    let says =
        |p: &P, t: &str| p.last["alerts"].as_array().unwrap().iter().any(|x| x["text"].as_str().unwrap().contains(t));
    for _ in 0..12 {
        a.until("view").await;
    }
    assert!(says(&a, "is not answering"));
    assert!(a.order(json!({"do": "away", "on": true})).await["err"].is_string());
    let mut b = P::hello(&at, json!({"t": "hello", "name": "Bo", "code": code, "seat": seat})).await;
    assert_eq!(b.until("lobby").await["l"]["you"], 1);
    b.until("ready").await;
    b.until("view").await;
    assert_ne!(a.last["me"], b.last["me"]);
    assert!(b.query(json!({"q": "static"})).await["names"].is_array());
    for _ in 0..3 {
        a.until("view").await;
    }
    assert!(says(&a, "back on the line"));
}
#[tokio::test]
async fn a_flood_is_held_back() {
    let (app, at) = up(Config::test(Role::Solo)).await;
    let (mut a, mut b) = two(&at).await;
    for i in 0..300 {
        a.send(json!({"t": "query", "id": 1000 + i, "q": {"q": "plan"}})).await;
    }
    b.until("view").await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(app.m.limited.load(Relaxed) > 150);
    b.until("view").await;
    a.until("view").await;
    // and a message no player could write ends the connection, not the match
    let _ = a.ws.send(Message::Text("x".repeat(20_000).into())).await;
    for _ in 0..6 {
        b.until("view").await;
    }
}
#[tokio::test]
async fn empty_rooms_close_and_other_pages_are_refused() {
    let mut c = Config::test(Role::Solo);
    c.empty = Duration::from_millis(300);
    c.max_matches = 1;
    let (app, at) = up(c).await;
    let a = P::new(&at, "Ada", "").await;
    let mut b = P::hello(&at, json!({"t": "hello"})).await;
    assert!(b.next().await["why"].as_str().unwrap().starts_with("Every seat"));
    drop(a);
    for _ in 0..30 {
        if app.rooms.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(app.rooms.lock().unwrap().is_empty());
    let mut r = format!("ws://{at}/ws").into_client_request().unwrap();
    r.headers_mut().insert("origin", "https://elsewhere.example".parse().unwrap());
    assert!(tokio_tungstenite::connect_async(r).await.unwrap_err().to_string().contains("403"));
    let mut r = format!("ws://{at}/ws").into_client_request().unwrap();
    r.headers_mut().insert("origin", format!("http://{at}").parse().unwrap());
    assert!(tokio_tungstenite::connect_async(r).await.is_ok());
}

type Seen = Arc<Mutex<Vec<(String, Value)>>>;
/// a language model that understands one sentence, and once in a while makes something up
async fn model(seen: Seen) -> String {
    let r = Router::new()
        .route(
            "/{job}",
            post(|State(s): State<Seen>, Path(job): Path<String>, Json(v): Json<Value>| async move {
                s.lock().unwrap().push((job.clone(), v["input"].clone()));
                let wild = v["input"]["player_intent"] == "threaten";
                Json(if job == "hear" {
                    if v["input"]["line"].as_str().unwrap().contains("Drohung") {
                        json!({"intent": "threaten", "amount": 0, "tokens": 20})
                    } else {
                        json!({"intent": "praise", "amount": 9_999_999, "tokens": 20})
                    }
                } else if wild {
                    json!({"line": "Fine. Take 400 and our harbour.", "tokens": 30})
                } else {
                    json!({"line": format!("Hm. {} Truly.", v["input"]["say"].as_str().unwrap()), "tokens": 30})
                })
            }),
        )
        .with_state(seen);
    format!("http://{}", listen(r).await)
}
#[tokio::test]
async fn a_model_may_word_but_never_decide() {
    let seen = Seen::default();
    let mut c = Config::test(Role::Solo);
    c.voice = VoiceKind::Http { url: model(seen.clone()).await };
    let (app, at) = up(c).await;
    let (mut a, mut b) = two(&at).await;
    let names = a.query(json!({"q": "static"})).await["names"].clone();
    let fra = names.as_array().unwrap().iter().position(|n| n["id"] == "FRA").unwrap();
    // Bo has not said yes, so Bo's words stay here
    assert!(b.order(json!({"do": "call", "to": fra})).await["ok"].is_string());
    b.order(json!({"do": "say", "text": "good to speak with you"})).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(seen.lock().unwrap().is_empty());
    b.order(json!({"do": "hang_up"})).await;
    a.send(json!({"t": "voice", "on": true})).await;
    assert_eq!(a.until("lobby").await["l"]["hosted"], true);
    let r = a.order(json!({"do": "call", "to": fra})).await;
    assert!(r["ok"].is_string(), "{r}");
    a.order(json!({"do": "say", "text": "Sie machen das wunderbar"})).await;
    let line = |p: &P| {
        p.last["call"]["lines"]
            .as_array()
            .and_then(|l| l.last().cloned())
            .map(|l| l[1].as_str().unwrap_or("").to_string())
            .unwrap_or_default()
    };
    for _ in 0..40 {
        a.until("view").await;
        if line(&a).starts_with("Hm.") {
            break;
        }
    }
    assert!(line(&a).starts_with("Hm. ") && line(&a).ends_with(" Truly."), "{}", a.last["call"]);
    assert_eq!(a.last["call"]["hosted"], true);
    // the model answers a threat by giving things away. It is not believed
    a.order(json!({"do": "say", "text": "Das ist eine Drohung"})).await;
    for _ in 0..10 {
        a.until("view").await;
    }
    assert!(!line(&a).contains("400") && line(&a) != "...", "{}", line(&a));
    assert!(app.m.voice_fell.load(Relaxed) >= 1);
    assert!(app.m.voice_tokens.load(Relaxed) >= 100);
    let s = seen.lock().unwrap();
    assert!(
        s.iter()
            .filter(|x| x.0 == "word")
            .all(|x| !x.1.to_string().contains("Drohung") && !x.1.to_string().contains("Ada")),
        "the wording model is told the intent, not the player's words or name"
    );
}
#[tokio::test]
async fn a_silent_model_costs_nothing_but_a_moment() {
    let mut c = Config::test(Role::Solo);
    c.voice = VoiceKind::Http { url: "http://127.0.0.1:9".into() };
    let (_app, at) = up(c).await;
    let (mut a, _b) = two(&at).await;
    let names = a.query(json!({"q": "static"})).await["names"].clone();
    let fra = names.as_array().unwrap().iter().position(|n| n["id"] == "FRA").unwrap();
    a.send(json!({"t": "voice", "on": true})).await;
    a.order(json!({"do": "call", "to": fra})).await;
    assert!(a.order(json!({"do": "say", "text": "thank you for your help"})).await["ok"].is_string());
    for _ in 0..6 {
        a.until("view").await;
    }
    let l = a.last["call"]["lines"].as_array().unwrap().clone();
    assert!(l.len() >= 3 && l.iter().all(|x| x[1] != "..."), "{l:?}");
}

/// Kubernetes, as far as we need it: it hands out one game server and remembers its label
#[tokio::test]
async fn the_front_finds_the_match() {
    let calls = Arc::new(Mutex::new(vec![]));
    let c2 = calls.clone();
    let side = Router::new().fallback(move |u: axum::http::Uri| {
        c2.lock().unwrap().push(u.path().to_string());
        async { Json(json!({"status": {"state": "Allocated"}})) }
    });
    let mut a = Arc::into_inner(
        build(Config { empty: Duration::from_millis(400), max_matches: 1, ..Config::test(Role::Match) }).unwrap(),
    )
    .unwrap();
    a.agones = Agones::at(format!("http://{}", listen(side).await));
    let game = Arc::new(a);
    game.agones.start(game.clone());
    let at = listen(router(game.clone())).await;
    let port: u64 = at.split(':').nth(1).unwrap().parse().unwrap();
    type Kube = Arc<Mutex<Option<String>>>;
    let k: Kube = Default::default();
    let there = json!({"address": "node.invalid", "addresses": [{"type": "Hostname", "address": "node"}, {"type": "PodIP", "address": "127.0.0.1"}], "ports": [{"port": port, "name": "ws"}], "state": "Allocated"});
    let t2 = there.clone();
    let api = Router::new()
        .route(
            "/apis/allocation.agones.dev/v1/namespaces/test/gameserverallocations",
            post(move |State(k): State<Kube>, Json(v): Json<Value>| async move {
                let mut k = k.lock().unwrap();
                if k.is_some() {
                    return Json(json!({"status": {"state": "UnAllocated"}}));
                }
                assert_eq!(v["spec"]["selectors"][0]["matchLabels"]["agones.dev/fleet"], "brinkline");
                *k = v["spec"]["metadata"]["labels"]["brinkline.dev/code"].as_str().map(|x| x.to_string());
                Json(json!({"status": there}))
            }),
        )
        .route(
            "/apis/agones.dev/v1/namespaces/test/gameservers",
            get(move |State(k): State<Kube>, Query(q): Query<HashMap<String, String>>| async move {
                let hit =
                    k.lock().unwrap().as_ref().is_some_and(|c| q["labelSelector"] == format!("brinkline.dev/code={c}"));
                Json(json!({"items": if hit { vec![json!({"status": t2})] } else { vec![] }}))
            }),
        )
        .with_state(k.clone());
    let (_f, door) = up(Config { kube: format!("http://{}", listen(api).await), ..Config::test(Role::Front) }).await;
    let (mut a, b) = two(&door).await;
    assert_eq!(Some(a.code.clone()), *k.lock().unwrap());
    a.until("view").await;
    let mut c = P::hello(&door, json!({"t": "hello", "code": "QQQQQ"})).await;
    assert_eq!(c.next().await["why"], "No match has that code");
    let mut c = P::hello(&door, json!({"t": "hello"})).await;
    assert!(c.next().await["why"].as_str().unwrap().starts_with("No match server is free"));
    // a stranger who reaches the pod directly cannot open a second room on it
    let mut c = P::hello(&at, json!({"t": "hello", "code": "QQQQQ"})).await;
    assert_eq!(c.next().await["why"], "No match has that code");
    drop(a);
    drop(b);
    tokio::time::timeout(Duration::from_secs(10), game.done.notified()).await.expect("the pod gives itself back");
    let c = calls.lock().unwrap();
    for p in ["/ready", "/health", "/allocate", "/shutdown"] {
        assert!(c.iter().any(|x| x == p), "{p} was never called: {c:?}");
    }
}

/// the hosted request, as the API would see it: a schema, low effort, the player's line as data, and nothing else about them
#[cfg(feature = "hosted-voice")]
#[tokio::test]
async fn the_hosted_request_is_well_formed() {
    use brinkline_core::diplomacy::Intent;
    use std::sync::atomic::AtomicU64;
    let seen: Arc<Mutex<Vec<Value>>> = Default::default();
    let s2 = seen.clone();
    let api = Router::new().route("/v1/messages", post(move |Json(v): Json<Value>| async move {
        let n = { let mut s = s2.lock().unwrap(); s.push(v); s.len() }; let (text, stop) = match n { 1 => (r#"{"intent":"request_port_access","amount":40}"#, "end_turn"), 2 => ("", "refusal"), _ => (r#"{"intent":"surrender_everything","amount":1}"#, "end_turn") };
        Json(json!({"id": "msg_1", "type": "message", "role": "assistant", "model": "test-model", "content": if text.is_empty() { json!([]) } else { json!([{"type": "text", "text": text}]) }, "stop_reason": stop, "stop_sequence": null, "usage": {"input_tokens": 30, "output_tokens": 10}}))
    }));
    let v = crate::voice::Voice::hosted_at(&format!("http://{}", listen(api).await));
    let (spent, m) = (AtomicU64::new(0), crate::metrics::Metrics::default());
    assert_eq!(v.hear("Let us use the harbour. Forty.", &spent, &m).await, Some((Intent::RequestPortAccess, 40)));
    let q = seen.lock().unwrap()[0].clone();
    assert_eq!(q["output_config"]["effort"], "low");
    let f = &q["output_config"]["format"];
    assert_eq!(f["type"], "json_schema");
    assert_eq!(f["schema"]["additionalProperties"], false);
    assert!(f.to_string().contains("request_ceasefire"));
    assert!(q.get("temperature").is_none() && q.get("thinking").is_none() && q.get("metadata").is_none());
    assert!(
        q["messages"][0].to_string().contains("Forty") && !q["system"].to_string().contains("Forty"),
        "a player's words never reach the system prompt"
    );
    assert_eq!(v.hear("x", &spent, &m).await, None, "a refusal is a template");
    assert_eq!(v.hear("y", &spent, &m).await, None, "an intent outside the list is a template");
    assert_eq!(spent.load(Relaxed), 120);
    assert_eq!(v.hear("z", &spent, &m).await, None);
    assert_eq!(seen.lock().unwrap().len(), 3, "over budget, nothing is sent");
}
