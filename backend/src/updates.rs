//! Background update checker.
//!
//! Notify-only: it reports newer app releases and curriculum versions, but never downloads or
//! applies anything. Curriculum `test_code` is compiled and executed on the server, so pulling
//! it from the network automatically would turn the upstream repository into remote code
//! execution on every self-hosted instance.

use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::RwLock;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

const DEFAULT_REPO: &str = "leviantech/rustdojo";
const DEFAULT_BRANCH: &str = "main";
const INITIAL_DELAY: Duration = Duration::from_secs(10);
const CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
const HTTP_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_CURRICULUM_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct UpdateConfig {
    pub enabled: bool,
    pub repo: String,
    pub branch: String,
}

impl UpdateConfig {
    /// Reads `RUSTDOJO_UPDATE_CHECK`, `RUSTDOJO_UPDATE_REPO`, and `RUSTDOJO_UPDATE_BRANCH`.
    pub fn from_env() -> Self {
        let enabled = std::env::var("RUSTDOJO_UPDATE_CHECK")
            .map(|v| !is_falsy(&v))
            .unwrap_or(true);
        let repo = std::env::var("RUSTDOJO_UPDATE_REPO")
            .ok()
            .filter(|r| {
                let ok = is_valid_repo(r);
                if !ok {
                    eprintln!("Ignoring invalid RUSTDOJO_UPDATE_REPO={r:?} (expected owner/name)");
                }
                ok
            })
            .unwrap_or_else(|| DEFAULT_REPO.to_string());
        let branch = std::env::var("RUSTDOJO_UPDATE_BRANCH")
            .ok()
            .filter(|b| is_valid_ref(b))
            .unwrap_or_else(|| DEFAULT_BRANCH.to_string());
        Self { enabled, repo, branch }
    }
}

fn is_falsy(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "0" | "false" | "off" | "no"
    )
}

fn is_valid_ref(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('.')
        && !s.contains("..")
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn is_valid_repo(s: &str) -> bool {
    match s.split_once('/') {
        Some((owner, name)) => is_valid_ref(owner) && is_valid_ref(name),
        None => false,
    }
}

#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
pub struct ComponentStatus {
    pub current: String,
    pub latest: Option<String>,
    pub update_available: bool,
    pub url: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct UpdateStatus {
    pub enabled: bool,
    /// Unix seconds of the last completed check, if any.
    pub checked_at: Option<u64>,
    pub app: ComponentStatus,
    pub curriculum: ComponentStatus,
    pub errors: Vec<String>,
}

pub type SharedStatus = Arc<RwLock<UpdateStatus>>;

pub fn initial_status(config: &UpdateConfig, curriculum_version: u32) -> UpdateStatus {
    UpdateStatus {
        enabled: config.enabled,
        checked_at: None,
        app: ComponentStatus {
            current: APP_VERSION.to_string(),
            ..ComponentStatus::default()
        },
        curriculum: ComponentStatus {
            current: curriculum_version.to_string(),
            ..ComponentStatus::default()
        },
        errors: Vec::new(),
    }
}

/// Parses `v1.2.3` / `1.2.3`. Pre-release and build suffixes are rejected so they never
/// trigger an "update available" notice on stable installs.
pub fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
    let s = s.trim();
    let s = s.strip_prefix('v').unwrap_or(s);
    let mut parts = s.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
}

#[derive(Deserialize)]
struct RemoteCurriculum {
    #[serde(default)]
    version: u32,
}

/// Starts the periodic check in the background. Does nothing when disabled.
pub fn spawn(config: UpdateConfig, status: SharedStatus) {
    if !config.enabled {
        println!("Update check disabled (RUSTDOJO_UPDATE_CHECK)");
        return;
    }
    let client = match reqwest::Client::builder()
        .timeout(HTTP_TIMEOUT)
        .user_agent(concat!("rustdojo-update-checker/", env!("CARGO_PKG_VERSION")))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Update check disabled: failed to build HTTP client: {e}");
            return;
        }
    };
    println!(
        "Update check enabled: {} ({}), every {}h",
        config.repo,
        config.branch,
        CHECK_INTERVAL.as_secs() / 3600
    );
    tokio::spawn(async move {
        tokio::time::sleep(INITIAL_DELAY).await;
        let mut interval = tokio::time::interval(CHECK_INTERVAL);
        loop {
            interval.tick().await;
            check_once(&client, &config, &status).await;
        }
    });
}

async fn check_once(client: &reqwest::Client, config: &UpdateConfig, status: &SharedStatus) {
    let (release, remote_curriculum) = tokio::join!(
        fetch_latest_release(client, &config.repo),
        fetch_curriculum_version(client, &config.repo, &config.branch),
    );

    let mut s = status.write().await;
    s.errors.clear();

    match release {
        Ok(Some(r)) => {
            s.app.update_available = is_newer(&r.tag_name, &s.app.current);
            s.app.latest = Some(r.tag_name);
            s.app.url = Some(r.html_url);
        }
        Ok(None) => {
            s.app.latest = None;
            s.app.update_available = false;
            s.app.url = None;
        }
        Err(e) => s.errors.push(format!("app: {e}")),
    }

    match remote_curriculum {
        Ok(remote) => {
            let current: u32 = s.curriculum.current.parse().unwrap_or(0);
            s.curriculum.latest = Some(remote.to_string());
            s.curriculum.update_available = remote > current;
            s.curriculum.url = Some(format!(
                "https://github.com/{}/commits/{}/lessons/curriculum.json",
                config.repo, config.branch
            ));
        }
        Err(e) => s.errors.push(format!("curriculum: {e}")),
    }

    s.checked_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs());

    for e in &s.errors {
        eprintln!("Update check failed: {e}");
    }
}

/// `Ok(None)` means the repository has no published release yet.
async fn fetch_latest_release(
    client: &reqwest::Client,
    repo: &str,
) -> Result<Option<Release>, String> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let resp = client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let resp = resp.error_for_status().map_err(|e| e.to_string())?;
    resp.json::<Release>()
        .await
        .map(Some)
        .map_err(|e| e.to_string())
}

async fn fetch_curriculum_version(
    client: &reqwest::Client,
    repo: &str,
    branch: &str,
) -> Result<u32, String> {
    let url = format!("https://raw.githubusercontent.com/{repo}/{branch}/lessons/curriculum.json");
    let resp = client
        .get(&url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|e| e.to_string())?;
    if resp
        .content_length()
        .is_some_and(|len| len > MAX_CURRICULUM_BYTES as u64)
    {
        return Err("remote curriculum exceeds size limit".into());
    }
    let body = resp.bytes().await.map_err(|e| e.to_string())?;
    if body.len() > MAX_CURRICULUM_BYTES {
        return Err("remote curriculum exceeds size limit".into());
    }
    serde_json::from_slice::<RemoteCurriculum>(&body)
        .map(|c| c.version)
        .map_err(|e| format!("invalid remote curriculum: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_and_v_prefixed_versions() {
        assert_eq!(parse_version("1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_version("v0.10.0"), Some((0, 10, 0)));
        assert_eq!(parse_version(" v2.0.1 "), Some((2, 0, 1)));
    }

    #[test]
    fn rejects_malformed_and_prerelease_versions() {
        for bad in ["", "v", "1", "1.2", "1.2.3.4", "1.2.x", "v1.2.3-beta.1", "1.2.3+build"] {
            assert_eq!(parse_version(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn newer_compares_numerically_not_lexically() {
        assert!(is_newer("v0.10.0", "0.9.0"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1.0"));
        assert!(!is_newer("v1.0.0-rc.1", "0.1.0"));
    }

    #[test]
    fn falsy_env_values() {
        for v in ["0", "false", "FALSE", " off ", "no"] {
            assert!(is_falsy(v), "{v:?}");
        }
        for v in ["1", "true", "yes", ""] {
            assert!(!is_falsy(v), "{v:?}");
        }
    }

    #[test]
    fn repo_validation_blocks_url_injection() {
        assert!(is_valid_repo("leviantech/rustdojo"));
        assert!(is_valid_repo("some-fork/rust_dojo.v2"));
        for bad in ["", "rustdojo", "a/b/c", "../x", "a/..", "a/b?x=1", "a/b#f", "evil.com/@x", "a /b"] {
            assert!(!is_valid_repo(bad), "{bad:?}");
        }
    }

    #[test]
    fn remote_curriculum_without_version_is_zero() {
        let parsed: RemoteCurriculum =
            serde_json::from_str(r#"{"belts":[],"lessons":[]}"#).expect("valid json");
        assert_eq!(parsed.version, 0);
        let parsed: RemoteCurriculum =
            serde_json::from_str(r#"{"version":3,"belts":[]}"#).expect("valid json");
        assert_eq!(parsed.version, 3);
    }
}
