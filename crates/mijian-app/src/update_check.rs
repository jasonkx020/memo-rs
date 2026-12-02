//! Version update check against commerce-hub latest.json (HTTPS only).
//! No auto-download/install — prompt only and open download page.

use crate::https_client::{https_get_text, require_https};
use std::cmp::Ordering;
use std::sync::Mutex;

/// commerce-hub latest.json（来自 workspace 根 `Cargo.toml` `[workspace.metadata.mijian]`）。
pub const VERSION_JSON_URL: &str = env!("MIJIAN_UPDATE_JSON_URL");
/// Default download page when JSON omits download_url（同上）。
pub const DOWNLOAD_PAGE_URL: &str = env!("MIJIAN_DOWNLOAD_PAGE_URL");

/// Remote latest version payload.
#[derive(Debug, Clone)]
pub struct RemoteLatest {
    pub version: String,
    pub download_url: String,
}

/// Result after comparing with local version.
#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub latest: String,
    pub download_url: String,
    pub newer: bool,
}

type FetchFn = fn() -> Result<RemoteLatest, String>;

static FETCH_OVERRIDE: Mutex<Option<FetchFn>> = Mutex::new(None);

/// Test/debug: inject fake remote; pass None to restore network fetch.
#[allow(dead_code)]
pub fn set_fetch_override(f: Option<FetchFn>) {
    if let Ok(mut g) = FETCH_OVERRIDE.lock() {
        *g = f;
    }
}

/// HTTPS GET 内置 `VERSION_JSON_URL` 并解析 `{version, download_url}`（编进 exe）。
pub fn fetch_remote_latest() -> Result<RemoteLatest, String> {
    if let Ok(g) = FETCH_OVERRIDE.lock() {
        if let Some(f) = *g {
            return f();
        }
    }
    let _ = require_https(VERSION_JSON_URL)?;
    let body = https_get_text(VERSION_JSON_URL)?;
    parse_latest_json(&body)
}

fn parse_latest_json(body: &str) -> Result<RemoteLatest, String> {
    let v = serde_json::from_str::<serde_json::Value>(body)
        .map_err(|e| format!("latest.json 解析失败: {e}"))?;
    let version = v
        .get("version")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if version.is_empty() {
        return Err("latest.json 缺少 version".into());
    }
    let download_url = v
        .get("download_url")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    Ok(RemoteLatest {
        version,
        download_url,
    })
}

/// Dot-separated version compare (non-numeric as 0). Less => local < remote.
pub fn compare_semver(local: &str, remote: &str) -> Ordering {
    let parse = |s: &str| -> Vec<u64> {
        s.trim()
            .trim_start_matches('v')
            .split(|c: char| c == '.' || c == '-' || c == '+')
            .filter(|p| !p.is_empty())
            .map(|p| {
                p.chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse::<u64>()
                    .unwrap_or(0)
            })
            .collect()
    };
    let a = parse(local);
    let b = parse(remote);
    let n = a.len().max(b.len());
    for i in 0..n {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        match x.cmp(&y) {
            Ordering::Equal => {}
            o => return o,
        }
    }
    Ordering::Equal
}

/// Unified check entry: fetch remote and compare with local.
pub fn check_against_local(local: &str) -> Result<UpdateInfo, String> {
    let remote = fetch_remote_latest()?;
    let download_url = if remote.download_url.trim().is_empty() {
        DOWNLOAD_PAGE_URL.to_string()
    } else {
        remote.download_url
    };
    let newer = matches!(compare_semver(local, &remote.version), Ordering::Less);
    Ok(UpdateInfo {
        latest: remote.version,
        download_url,
        newer,
    })
}

/// Open download page in the system browser (**https:// only**).
/// Windows uses ShellExecuteW (no cmd console flash).
pub fn open_download_page(url: &str) {
    let url = match require_https(url) {
        Ok(u) => u,
        Err(_) => return,
    };
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let wide: Vec<u16> = std::ffi::OsStr::new(url)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let open: Vec<u16> = std::ffi::OsStr::new("open")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        // > 32 indicates success; ignore failures (same as previous spawn-and-forget).
        let _ = unsafe {
            ShellExecuteW(
                0,
                open.as_ptr(),
                wide.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_semver_basic() {
        assert_eq!(compare_semver("0.1.0", "0.2.0"), Ordering::Less);
        assert_eq!(compare_semver("0.2.0", "0.1.0"), Ordering::Greater);
        assert_eq!(compare_semver("0.1.0", "0.1.0"), Ordering::Equal);
        assert_eq!(compare_semver("1.0", "1.0.0"), Ordering::Equal);
        assert_eq!(compare_semver("v0.1.0", "0.1.1"), Ordering::Less);
    }

    #[test]
    fn check_against_local_uses_override() {
        set_fetch_override(Some(|| {
            Ok(RemoteLatest {
                version: "9.9.9".into(),
                download_url: "https://example.com/dl".into(),
            })
        }));
        let info = check_against_local("0.1.0").unwrap();
        assert!(info.newer);
        assert_eq!(info.latest, "9.9.9");
        assert_eq!(info.download_url, "https://example.com/dl");
        set_fetch_override(None);
    }

    #[test]
    fn parse_latest_json_ok() {
        let r = parse_latest_json(
            r#"{"version":"0.3.1","download_url":"https://x/dl","notes":"n"}"#,
        )
        .unwrap();
        assert_eq!(r.version, "0.3.1");
        assert_eq!(r.download_url, "https://x/dl");
    }
}
