//! The Agones SDK sidecar speaks plain HTTP on localhost, so four posts are the whole integration.
use crate::App;
use std::{sync::Arc, time::Duration};
#[derive(Clone)]
pub struct Agones {
    base: Option<String>,
    http: reqwest::Client,
}
impl Agones {
    #[cfg(test)]
    pub fn at(base: String) -> Agones {
        Agones { base: Some(base), ..Agones::from_env() }
    }
    pub fn from_env() -> Agones {
        let base = std::env::var("AGONES_SDK_HTTP_PORT")
            .ok()
            .filter(|x| !x.is_empty())
            .map(|p| format!("http://127.0.0.1:{p}"));
        Agones {
            base,
            http: reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(3)).build().expect("http client"),
        }
    }
    async fn post(&self, path: &str) -> bool {
        let Some(b) = &self.base else { return true };
        let r = self.http.post(format!("{b}{path}")).header("content-type", "application/json").body("{}").send().await;
        match r {
            Ok(r) if r.status().is_success() => true,
            Ok(r) => {
                tracing::warn!(path, status = %r.status(), "agones said no");
                false
            }
            Err(e) => {
                tracing::warn!(path, error = %e, "agones did not answer");
                false
            }
        }
    }
    /// ready once, then a heartbeat for as long as we live
    pub fn start(&self, app: Arc<App>) {
        if self.base.is_none() {
            return;
        }
        let a = self.clone();
        tokio::spawn(async move {
            while !a.post("/ready").await {
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
            tracing::info!("agones: ready");
            let mut idle = 0;
            loop {
                a.post("/health").await;
                if app.draining.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                // handed to somebody who never came: give the pod back
                idle = if app.rooms.lock().unwrap().is_empty() && a.is_allocated().await { idle + 1 } else { 0 };
                if idle > 60 {
                    tracing::warn!("allocated but nobody joined");
                    a.shutdown().await;
                    app.done.notify_one();
                    break;
                }
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        });
    }
    async fn is_allocated(&self) -> bool {
        let Some(b) = &self.base else { return false };
        let Ok(r) = self.http.get(format!("{b}/gameserver")).send().await else { return false };
        r.json::<serde_json::Value>().await.is_ok_and(|v| v["status"]["state"] == "Allocated")
    }
    pub async fn allocated(&self) {
        self.post("/allocate").await;
    }
    pub async fn shutdown(&self) {
        self.post("/shutdown").await;
    }
}
