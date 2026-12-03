// SPDX-License-Identifier: AGPL-3.0-or-later
//! Lightweight in-app update checker for `fluxpeer-desktop`.
//! Fetches `meta/releases.json` on GitHub raw (avoiding GitHub API rate limits).

use serde_json::Value;
use std::time::Duration;

const DEFAULT_MANIFEST_URL: &str =
    "https://raw.githubusercontent.com/fluxpeer/fluxpeer/next/releases.json";
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub version: String,
    pub tag: String,
    pub url: String,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
    is_stable: bool,
    pre: Vec<(bool, u64, String)>,
}

fn parse_semver(raw: &str) -> Option<SemVer> {
    let s = raw.trim().strip_prefix('v').unwrap_or(raw.trim());
    let (core, pre) = match s.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (s, None),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    let pre: Vec<(bool, u64, String)> = pre
        .map(|p| {
            p.split('.')
                .map(|seg| match seg.parse::<u64>() {
                    Ok(n) => (false, n, String::new()),
                    Err(_) => (true, 0, seg.to_string()),
                })
                .collect()
        })
        .unwrap_or_default();
    Some(SemVer {
        major,
        minor,
        patch,
        is_stable: pre.is_empty(),
        pre,
    })
}

pub fn is_newer(current: &str, candidate: &str) -> bool {
    parse_semver(candidate) > parse_semver(current)
}

pub async fn check_for_update() -> Option<UpdateInfo> {
    if std::env::var("FLUXPEER_NO_UPDATE_CHECK").as_deref() == Ok("1") {
        return None;
    }
    let url = std::env::var("FLUXPEER_MANIFEST_URL")
        .unwrap_or_else(|_| DEFAULT_MANIFEST_URL.to_string());
    let channel = if CURRENT_VERSION.contains('-') { "beta" } else { "stable" };
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(6))
        .user_agent(format!("fluxpeer-desktop/{CURRENT_VERSION}"))
        .build()
        .ok()?;
    let v: Value = client.get(&url).send().await.ok()?.error_for_status().ok()?.json().await.ok()?;
    let ch = v.get("channels")?.get(channel).or_else(|| v.get("channels")?.get("beta"))?;
    let desk = ch.get("desktop")?;
    let version = desk.get("version")?.as_str()?.to_string();
    if !is_newer(CURRENT_VERSION, &version) {
        return None;
    }
    let tag = desk.get("tag").and_then(|t| t.as_str()).unwrap_or(&version).to_string();
    let release_url = desk
        .get("release_url")
        .and_then(|u| u.as_str())
        .unwrap_or("https://github.com/fluxpeer/fluxpeer-desktop/releases")
        .to_string();
    Some(UpdateInfo {
        version,
        tag,
        url: release_url,
    })
}

pub fn open_url(url: &str) {
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd").args(["/C", "start", "", url]).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}
