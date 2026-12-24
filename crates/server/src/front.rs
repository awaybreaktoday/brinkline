//! The front door on Kubernetes. It keeps no state: the match code is a label on the game server that runs the match.
use crate::{
    config::{Config, Role},
    room::{fail, random},
    App,
};
use axum::extract::ws::{Message, WebSocket};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::{sync::Arc, time::Duration};
use tokio_tungstenite::tungstenite::Message as Up;

const LABEL: &str = "brinkline.dev/code";
const SA: &str = "/var/run/secrets/kubernetes.io/serviceaccount";
pub struct Front {
    http: reqwest::Client,
    base: String,
    fleet: String,
    token: std::path::PathBuf,
}
impl Front {
    pub fn new(c: &Config) -> Result<Front, String> {
        let mut b = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(5));
        if c.role == Role::Front {
            if let Ok(ca) = std::fs::read(format!("{SA}/ca.crt")) {
                b = b.add_root_certificate(reqwest::Certificate::from_pem(&ca).map_err(|e| e.to_string())?);
            }
        }
        Ok(Front {
            http: b.build().map_err(|e| e.to_string())?,
            base: format!("{}/apis", c.kube.trim_end_matches('/')),
            fleet: format!("{}|{}", c.namespace, c.fleet),
            token: format!("{SA}/token").into(),
        })
    }
    fn ns(&self) -> &str {
        self.fleet.split('|').next().unwrap_or("")
    }
    fn fleet(&self) -> &str {
        self.fleet.split('|').nth(1).unwrap_or("")
    }
    async fn call(&self, r: reqwest::RequestBuilder) -> Result<Value, String> {
        let r = match std::fs::read_to_string(&self.token) {
            Ok(t) => r.bearer_auth(t.trim()),
            Err(_) => r,
        };
        r.send()
            .await
            .and_then(|r| r.error_for_status())
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())
    }
    /// the pod's own address if Agones gives it, so a match never needs a port on its node
    fn place(s: &Value) -> Option<String> {
        let pod = s["addresses"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|a| a["type"] == "PodIP")
            .and_then(|a| a["address"].as_str());
        let host = pod.or(s["address"].as_str())?;
        let port = s["ports"][0]["port"].as_u64()?;
        Some(if host.contains(':') { format!("[{host}]:{port}") } else { format!("{host}:{port}") })
    }
    async fn allocate(&self, code: &str) -> Result<String, String> {
        let b = json!({"apiVersion": "allocation.agones.dev/v1", "kind": "GameServerAllocation", "spec": {"selectors": [{"matchLabels": {"agones.dev/fleet": self.fleet()}}], "metadata": {"labels": {LABEL: code}}}});
        let v = self
            .call(
                self.http
                    .post(format!(
                        "{}/allocation.agones.dev/v1/namespaces/{}/gameserverallocations",
                        self.base,
                        self.ns()
                    ))
                    .json(&b),
            )
            .await?;
        if v["status"]["state"] != "Allocated" {
            return Err(format!("allocation: {}", v["status"]["state"]));
        }
        Self::place(&v["status"]).ok_or("allocation: no address".into())
    }
    async fn find(&self, code: &str) -> Result<Option<String>, String> {
        let v = self
            .call(
                self.http
                    .get(format!("{}/agones.dev/v1/namespaces/{}/gameservers", self.base, self.ns()))
                    .query(&[("labelSelector", format!("{LABEL}={code}"))]),
            )
            .await?;
        Ok(v["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|g| g["status"]["state"] == "Allocated")
            .find_map(|g| Self::place(&g["status"])))
    }
}
pub async fn pass(app: Arc<App>, ws: WebSocket) {
    let (mut out, mut inp) = ws.split();
    let mut hello = match tokio::time::timeout(Duration::from_secs(10), inp.next()).await {
        Ok(Some(Ok(Message::Text(t)))) => serde_json::from_str::<Value>(&t).unwrap_or(Value::Null),
        _ => return,
    };
    if hello["t"] != "hello" {
        return;
    }
    let code: String = hello["code"]
        .as_str()
        .unwrap_or("")
        .chars()
        .filter(|c| c.is_ascii_alphabetic())
        .take(6)
        .collect::<String>()
        .to_uppercase();
    let new = code.is_empty();
    let code = if new { random(5) } else { code };
    let at = if new {
        app.front.allocate(&code).await.map_err(|e| {
            tracing::error!(error = %e, "no match server");
            "No match server is free. Try again in a minute".to_string()
        })
    } else {
        match app.front.find(&code).await {
            Ok(Some(a)) => Ok(a),
            Ok(None) => Err("No match has that code".into()),
            Err(e) => {
                tracing::error!(error = %e, "lookup");
                Err("The lobby is not answering".into())
            }
        }
    };
    let at = match at {
        Ok(a) => a,
        Err(e) => {
            let _ = out.send(Message::Text(fail(&e).into())).await;
            return;
        }
    };
    hello["code"] = json!(code);
    hello["make"] = json!(new);
    let up =
        match tokio::time::timeout(Duration::from_secs(5), tokio_tungstenite::connect_async(format!("ws://{at}/ws")))
            .await
        {
            Ok(Ok((s, _))) => s,
            e => {
                tracing::error!(%at, failed = ?e.is_ok(), "match server unreachable");
                let _ = out.send(Message::Text(fail("The match server did not answer").into())).await;
                return;
            }
        };
    let (mut uo, mut ui) = up.split();
    if uo.send(Up::Text(hello.to_string().into())).await.is_err() {
        return;
    }
    let there = async {
        while let Some(Ok(m)) = inp.next().await {
            let m = match m {
                Message::Text(t) => Up::Text(t.as_str().into()),
                Message::Close(_) => break,
                _ => continue,
            };
            if uo.send(m).await.is_err() {
                break;
            }
        }
        let _ = uo.close().await;
    };
    let back = async {
        while let Some(Ok(m)) = ui.next().await {
            let m = match m {
                Up::Text(t) => Message::Text(t.as_str().into()),
                Up::Close(_) => break,
                Up::Ping(_) => Message::Ping(Default::default()),
                _ => continue,
            };
            if out.send(m).await.is_err() {
                break;
            }
        }
        let _ = out.close().await;
    };
    tokio::select! { _ = there => {} _ = back => {} }
}
