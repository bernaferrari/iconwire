//! The single place IconWire talks to the network.
//!
//! Every download goes through [`get`], which honours offline mode, applies timeouts, and
//! retries transient failures. Every cache write goes through [`write_atomic`], so an
//! interrupted download can never leave a truncated font or icon that later runs trust.

use anyhow::{bail, Context, Result};
use reqwest::blocking::{Client, Response};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::core::symbols::USER_AGENT;

static OFFLINE: AtomicBool = AtomicBool::new(false);

const ATTEMPTS: u32 = 3;
const FIRST_BACKOFF: Duration = Duration::from_millis(400);

/// Turn offline mode on for the rest of the process (the global `--offline` flag).
pub fn set_offline(offline: bool) {
    OFFLINE.store(offline, Ordering::Relaxed);
}

/// Offline when `--offline` was passed or `ICONWIRE_OFFLINE` is set to a truthy value.
pub fn is_offline() -> bool {
    OFFLINE.load(Ordering::Relaxed)
        || std::env::var("ICONWIRE_OFFLINE")
            .is_ok_and(|value| !matches!(value.trim(), "" | "0" | "false" | "no"))
}

/// The HTTP client every command shares: identifies IconWire and never hangs forever.
pub fn client() -> Result<Client> {
    Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(120))
        .build()
        .context("Failed to create the HTTP client")
}

/// GET `url`, retrying connection failures, timeouts, 429 and 5xx with backoff.
/// Other statuses (such as 404) are returned for the caller to interpret.
pub fn get(client: &Client, url: &str) -> Result<Response> {
    if is_offline() {
        bail!("Offline mode is on, so IconWire cannot download {url}. Run the command once online to fill the cache, or drop --offline / ICONWIRE_OFFLINE.");
    }
    let mut backoff = FIRST_BACKOFF;
    for attempt in 1..=ATTEMPTS {
        let last = attempt == ATTEMPTS;
        match client.get(url).send() {
            Ok(response) if is_transient_status(response.status()) && !last => {}
            Ok(response) => return Ok(response),
            Err(error) if (error.is_connect() || error.is_timeout()) && !last => {}
            Err(error) => {
                return Err(error).with_context(|| {
                    format!("Failed to fetch {url} after {attempt} attempt(s). Check your connection, or use --offline with a warm cache.")
                })
            }
        }
        std::thread::sleep(backoff);
        backoff *= 2;
    }
    unreachable!("the last attempt always returns")
}

/// GET `url` and return its body, failing on any non-success status.
pub fn download_bytes(client: &Client, url: &str) -> Result<Vec<u8>> {
    let response = get(client, url)?;
    let status = response.status();
    if !status.is_success() {
        bail!("HTTP {status} fetching {url}");
    }
    Ok(response
        .bytes()
        .with_context(|| format!("Failed to read response from {url}"))?
        .to_vec())
}

fn is_transient_status(status: reqwest::StatusCode) -> bool {
    status == reqwest::StatusCode::TOO_MANY_REQUESTS || status.is_server_error()
}

/// Write `bytes` to `path` via a sibling temp file and rename, so readers only ever see
/// the old file or the complete new one.
pub fn write_atomic(path: &Path, bytes: impl AsRef<[u8]>) -> Result<()> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent)
        .with_context(|| format!("Failed to create {}", parent.display()))?;
    let file_name = path
        .file_name()
        .with_context(|| format!("{} has no file name", path.display()))?;
    let temp = parent.join(format!(
        ".{}.{}.tmp",
        file_name.to_string_lossy(),
        std::process::id()
    ));
    std::fs::write(&temp, bytes).with_context(|| format!("Failed to write {}", temp.display()))?;
    std::fs::rename(&temp, path).map_err(|error| {
        let _ = std::fs::remove_file(&temp);
        anyhow::Error::new(error).context(format!("Failed to write {}", path.display()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_replaces_content_and_leaves_no_temp_files() {
        let dir = std::env::temp_dir().join(format!("iconwire-atomic-{}", std::process::id()));
        let path = dir.join("nested/cache.txt");
        write_atomic(&path, "first").unwrap();
        write_atomic(&path, "second").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "second");
        let leftovers: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn offline_mode_refuses_downloads_with_a_hint() {
        set_offline(true);
        let error = get(&client().unwrap(), "https://example.invalid/icon.kt").unwrap_err();
        set_offline(false);
        assert!(error.to_string().contains("Offline mode"));
    }

    #[test]
    fn retries_only_transient_statuses() {
        assert!(is_transient_status(reqwest::StatusCode::BAD_GATEWAY));
        assert!(is_transient_status(reqwest::StatusCode::TOO_MANY_REQUESTS));
        assert!(!is_transient_status(reqwest::StatusCode::NOT_FOUND));
    }
}
