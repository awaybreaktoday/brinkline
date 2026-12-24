//! Prometheus text, by hand: a dozen numbers do not need a client library.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;
#[derive(Default)]
pub struct Metrics {
    pub players: AtomicU64,
    pub started: AtomicU64,
    pub finished: AtomicU64,
    pub orders: AtomicU64,
    pub refused: AtomicU64,
    pub limited: AtomicU64,
    pub ticks: AtomicU64,
    pub late: AtomicU64,
    pub views: AtomicU64,
    pub dropped: AtomicU64,
    pub voice_ok: AtomicU64,
    pub voice_fell: AtomicU64,
    pub voice_tokens: AtomicU64,
    tick: [AtomicU64; 7],
    tick_us: AtomicU64,
}
const EDGE: [u64; 6] = [250, 1000, 5000, 20_000, 50_000, 100_000];
pub fn up(a: &AtomicU64) {
    a.fetch_add(1, Relaxed);
}
impl Metrics {
    pub fn tick(&self, d: Duration) {
        let us = d.as_micros() as u64;
        up(&self.ticks);
        self.tick_us.fetch_add(us, Relaxed);
        up(&self.tick[EDGE.iter().position(|e| us <= *e).unwrap_or(6)]);
    }
    pub fn text(&self, rooms: usize) -> String {
        let mut s = String::new();
        let mut p = |n: &str, k: &str, h: &str, v: u64| {
            s.push_str(&format!("# HELP brinkline_{n} {h}\n# TYPE brinkline_{n} {k}\nbrinkline_{n} {v}\n"))
        };
        p("rooms", "gauge", "Lobbies and matches in memory", rooms as u64);
        p("players", "gauge", "Connected players", self.players.load(Relaxed));
        p("matches_started_total", "counter", "Matches started", self.started.load(Relaxed));
        p("matches_finished_total", "counter", "Matches that reached an end", self.finished.load(Relaxed));
        p("orders_total", "counter", "Orders taken", self.orders.load(Relaxed));
        p("orders_refused_total", "counter", "Orders the rules refused", self.refused.load(Relaxed));
        p("messages_limited_total", "counter", "Messages over the rate limit", self.limited.load(Relaxed));
        p("ticks_late_total", "counter", "Ticks skipped because the server fell behind", self.late.load(Relaxed));
        p("views_total", "counter", "Views sent", self.views.load(Relaxed));
        p("views_dropped_total", "counter", "Views dropped for a slow client", self.dropped.load(Relaxed));
        p("voice_lines_total", "counter", "Lines worded by a model", self.voice_ok.load(Relaxed));
        p("voice_fallbacks_total", "counter", "Lines that fell back to a template", self.voice_fell.load(Relaxed));
        p("voice_tokens_total", "counter", "Model tokens used", self.voice_tokens.load(Relaxed));
        s.push_str("# HELP brinkline_tick_seconds Time to run one tick and build its views\n# TYPE brinkline_tick_seconds histogram\n");
        let mut c = 0;
        for (i, e) in EDGE.iter().enumerate() {
            c += self.tick[i].load(Relaxed);
            s.push_str(&format!("brinkline_tick_seconds_bucket{{le=\"{}\"}} {c}\n", *e as f64 / 1e6));
        }
        c += self.tick[6].load(Relaxed);
        s.push_str(&format!("brinkline_tick_seconds_bucket{{le=\"+Inf\"}} {c}\nbrinkline_tick_seconds_sum {}\nbrinkline_tick_seconds_count {c}\n", self.tick_us.load(Relaxed) as f64 / 1e6));
        s
    }
}
