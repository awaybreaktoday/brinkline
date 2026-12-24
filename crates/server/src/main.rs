//! The match server. It runs the only copy of the world that counts and tells each player what they could know, no more.
//!
//! One binary, three roles (`BRINKLINE_ROLE`):
//!   `solo`   serve the page and host many matches in one process: a laptop, a VM, a small deployment
//!   `match`  one match, then exit: a pod in an Agones fleet
//!   `front`  serve the page, ask Agones for a match server, and pass the player's socket through to it
mod agones;
mod config;
mod front;
mod metrics;
mod room;
#[cfg(test)]
mod tests;
mod voice;

use axum::{
    extract::{ws::WebSocketUpgrade, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use brinkline_core::pack::Pack;
use config::{Config, Role};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};
use tokio::sync::{mpsc, Notify};
use tower_http::{compression::CompressionLayer, services::ServeDir, set_header::SetResponseHeaderLayer};

pub struct App {
    pub cfg: Config,
    pub pack: Pack,
    pub m: metrics::Metrics,
    pub rooms: Mutex<HashMap<String, mpsc::Sender<room::Msg>>>,
    pub voice: voice::Voice,
    pub agones: agones::Agones,
    pub front: front::Front,
    /// no new matches: we are on our way out
    pub draining: AtomicBool,
    pub done: Notify,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();
    let cfg = match Config::from_env() {
        Ok(c) => c,
        Err(e) => {
            tracing::error!(error = %e, "bad configuration");
            std::process::exit(2)
        }
    };
    let addr = cfg.addr.clone();
    let app = match build(cfg) {
        Ok(a) => a,
        Err(e) => {
            tracing::error!(error = %e, "cannot start");
            std::process::exit(2)
        }
    };
    let l = match tokio::net::TcpListener::bind(&addr).await {
        Ok(l) => l,
        Err(e) => {
            tracing::error!(%addr, error = %e, "cannot listen");
            std::process::exit(2)
        }
    };
    tracing::info!(%addr, role = ?app.cfg.role, pack = %app.pack.pack, voice = app.voice.on(), "listening");
    if app.cfg.metrics_addr != "off" {
        let l = match tokio::net::TcpListener::bind(&app.cfg.metrics_addr).await {
            Ok(l) => l,
            Err(e) => {
                tracing::error!(addr = %app.cfg.metrics_addr, error = %e, "cannot listen for metrics");
                std::process::exit(2)
            }
        };
        let n = numbers(app.clone());
        tokio::spawn(async move {
            let _ = axum::serve(l, n).await;
        });
    }
    if app.cfg.role == Role::Match {
        app.agones.start(app.clone());
    }
    let stop = app.clone();
    let r = axum::serve(l, router(app.clone()))
        .with_graceful_shutdown(async move {
            let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("signals");
            tokio::select! { _ = term.recv() => {} _ = tokio::signal::ctrl_c() => {} _ = stop.done.notified() => {} }
            stop.draining.store(true, Ordering::Relaxed);
            let grace = std::time::Instant::now();
            // running matches get to finish, up to the configured grace
            while !stop.rooms.lock().unwrap().is_empty() && grace.elapsed() < stop.cfg.grace {
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            }
        })
        .await;
    if let Err(e) = r {
        tracing::error!(error = %e, "stopped");
        std::process::exit(1)
    }
}

pub fn build(cfg: Config) -> Result<Arc<App>, String> {
    let text = std::fs::read_to_string(&cfg.pack).map_err(|e| format!("{}: {e}", cfg.pack.display()))?;
    let pack = Pack::from_json(&text)?;
    let voice = voice::Voice::new(&cfg)?;
    let front = front::Front::new(&cfg)?;
    Ok(Arc::new(App {
        pack,
        m: Default::default(),
        rooms: Default::default(),
        voice,
        agones: agones::Agones::from_env(),
        front,
        draining: false.into(),
        done: Notify::new(),
        cfg,
    }))
}

pub fn router(app: Arc<App>) -> Router {
    let mut r = Router::new()
        .route("/ws", get(ws))
        .route("/api/hello", get(hello))
        .route("/healthz", get(|| async { "ok" }))
        .route("/readyz", get(ready));
    if app.cfg.role != Role::Match {
        r = r.fallback_service(ServeDir::new(&app.cfg.web).append_index_html_on_directories(true));
    }
    let h = |k: &'static str, v: &'static str| {
        SetResponseHeaderLayer::if_not_present(header::HeaderName::from_static(k), HeaderValue::from_static(v))
    };
    r.layer(CompressionLayer::new()).layer(h("content-security-policy", "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self' blob:; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' blob:; connect-src 'self' ws: wss: blob:; frame-ancestors 'none'; base-uri 'self'"))
        .layer(h("x-content-type-options", "nosniff")).layer(h("referrer-policy", "no-referrer")).layer(h("cache-control", "no-cache")).with_state(app)
}
pub fn numbers(app: Arc<App>) -> Router {
    Router::new()
        .route("/metrics", get(|State(a): State<Arc<App>>| async move { a.m.text(a.rooms.lock().unwrap().len()) }))
        .with_state(app)
}
async fn hello(State(a): State<Arc<App>>) -> impl IntoResponse {
    axum::Json(
        serde_json::json!({"brinkline": true, "version": env!("CARGO_PKG_VERSION"), "pack": a.pack.pack, "voice": a.cfg.voice_known()}),
    )
}
async fn ready(State(a): State<Arc<App>>) -> StatusCode {
    if a.draining.load(Ordering::Relaxed) {
        StatusCode::SERVICE_UNAVAILABLE
    } else {
        StatusCode::OK
    }
}

/// Browsers send an Origin. It has to be ours, or somebody else's page is driving a player's socket.
fn same_origin(a: &App, h: &HeaderMap) -> bool {
    let Some(o) = h.get(header::ORIGIN).and_then(|x| x.to_str().ok()) else { return true };
    if a.cfg.origins.iter().any(|x| x == o) {
        return true;
    }
    let host = h.get(header::HOST).and_then(|x| x.to_str().ok()).unwrap_or("");
    o.split("://").nth(1).is_some_and(|x| x == host)
}
async fn ws(State(a): State<Arc<App>>, h: HeaderMap, up: WebSocketUpgrade) -> Response {
    if !same_origin(&a, &h) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let up = up.max_message_size(16 * 1024).max_frame_size(16 * 1024);
    if a.cfg.role == Role::Front {
        up.on_upgrade(move |s| front::pass(a, s))
    } else {
        up.on_upgrade(move |s| room::connect(a, s))
    }
}
