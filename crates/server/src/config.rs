//! Everything comes from the environment. Nothing here has a secret in it except by name.
use std::{path::PathBuf, time::Duration};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Solo,
    Match,
    Front,
}
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum VoiceKind {
    Off,
    Hosted { model: String },
    Http { url: String },
}

#[derive(Clone, Debug)]
pub struct Config {
    pub role: Role,
    pub addr: String,
    /// numbers for Prometheus, on their own port so an ingress cannot publish them by accident
    pub metrics_addr: String,
    pub pack: PathBuf,
    pub web: PathBuf,
    pub replays: Option<PathBuf>,
    pub max_matches: usize,
    pub origins: Vec<String>,
    pub grace: Duration,
    /// how long a match waits with nobody in it
    pub empty: Duration,
    /// how long a dropped player has before staff take over the mail
    pub away: Duration,
    pub voice: VoiceKind,
    pub voice_told: bool,
    pub voice_tokens_match: u64,
    pub voice_tokens_day: u64,
    pub voice_lines_player: u32,
    /// front only: which fleet, and where its API lives
    pub namespace: String,
    pub fleet: String,
    pub kube: String,
}
fn var(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|x| !x.trim().is_empty())
}
fn num<T: std::str::FromStr>(k: &str, d: T) -> Result<T, String> {
    match var(k) {
        Some(x) => x.trim().parse().map_err(|_| format!("{k}: {x} is not a number")),
        None => Ok(d),
    }
}
impl Config {
    pub fn from_env() -> Result<Config, String> {
        let role = match var("BRINKLINE_ROLE").as_deref() {
            None | Some("solo") => Role::Solo,
            Some("match") => Role::Match,
            Some("front") => Role::Front,
            Some(x) => return Err(format!("BRINKLINE_ROLE: {x} is not solo, match or front")),
        };
        let voice = match var("BRINKLINE_VOICE").as_deref() {
            None | Some("off") => VoiceKind::Off,
            Some("hosted") => VoiceKind::Hosted {
                model: var("BRINKLINE_VOICE_MODEL").ok_or("BRINKLINE_VOICE=hosted needs BRINKLINE_VOICE_MODEL")?,
            },
            Some("http") => VoiceKind::Http {
                url: var("BRINKLINE_VOICE_URL").ok_or("BRINKLINE_VOICE=http needs BRINKLINE_VOICE_URL")?,
            },
            Some(x) => return Err(format!("BRINKLINE_VOICE: {x} is not off, hosted or http")),
        };
        Ok(Config {
            role,
            addr: var("BRINKLINE_ADDR").unwrap_or("0.0.0.0:7350".into()),
            metrics_addr: var("BRINKLINE_METRICS_ADDR").unwrap_or("0.0.0.0:9350".into()),
            pack: var("BRINKLINE_PACK").unwrap_or("client/dist/pack.json".into()).into(),
            web: var("BRINKLINE_WEB").unwrap_or("client/dist".into()).into(),
            replays: var("BRINKLINE_REPLAYS").map(Into::into),
            max_matches: num("BRINKLINE_MAX_MATCHES", if role == Role::Match { 1 } else { 40 })?,
            origins: var("BRINKLINE_ORIGINS")
                .map(|x| x.split(',').map(|s| s.trim().to_string()).collect())
                .unwrap_or_default(),
            grace: Duration::from_secs(num("BRINKLINE_GRACE_S", 20)?),
            empty: Duration::from_secs(num("BRINKLINE_EMPTY_S", 180)?),
            away: Duration::from_secs(num("BRINKLINE_AWAY_S", 45)?),
            voice,
            voice_told: var("BRINKLINE_VOICE_TOLD").as_deref() == Some("true"),
            voice_tokens_match: num("BRINKLINE_VOICE_TOKENS_PER_MATCH", 60_000)?,
            voice_tokens_day: num("BRINKLINE_VOICE_TOKENS_PER_DAY", 2_000_000)?,
            voice_lines_player: num("BRINKLINE_VOICE_LINES_PER_PLAYER", 40)?,
            namespace: var("BRINKLINE_NAMESPACE")
                .or_else(|| std::fs::read_to_string("/var/run/secrets/kubernetes.io/serviceaccount/namespace").ok())
                .unwrap_or("brinkline".into())
                .trim()
                .into(),
            fleet: var("BRINKLINE_FLEET").unwrap_or("brinkline".into()),
            kube: var("BRINKLINE_KUBE").unwrap_or("https://kubernetes.default.svc".into()),
        })
    }
    /// a front has no voice of its own, but the page still has to tell players about the one behind it
    pub fn voice_known(&self) -> bool {
        self.voice != VoiceKind::Off || self.voice_told
    }
}
#[cfg(test)]
impl Config {
    pub fn test(role: Role) -> Config {
        Config {
            role,
            addr: String::new(),
            metrics_addr: String::new(),
            pack: "../../client/public/pack.json".into(),
            web: "../../client/dist".into(),
            replays: None,
            max_matches: 4,
            origins: vec![],
            grace: Duration::ZERO,
            empty: Duration::from_secs(5),
            away: Duration::from_millis(200),
            voice: VoiceKind::Off,
            voice_told: false,
            voice_tokens_match: 10_000,
            voice_tokens_day: 100_000,
            voice_lines_player: 5,
            namespace: "test".into(),
            fleet: "brinkline".into(),
            kube: String::new(),
        }
    }
}
