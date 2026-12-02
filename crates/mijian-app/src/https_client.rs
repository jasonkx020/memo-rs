//! HTTPS-only helpers for update check / feedback (no plain HTTP).

use std::time::Duration;

/// Reject non-https URLs with a clear error.
pub fn require_https(url: &str) -> Result<&str, String> {
    let url = url.trim();
    if url.starts_with("https://") {
        Ok(url)
    } else {
        Err("仅支持 https:// 地址".into())
    }
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout_read(Duration::from_secs(12))
        .build()
}

/// HTTPS GET; returns response body text.
pub fn https_get_text(url: &str) -> Result<String, String> {
    let url = require_https(url)?;
    let resp = agent()
        .get(url)
        .set("Accept", "application/json")
        .call()
        .map_err(|e| format!("HTTPS 请求失败: {e}"))?;
    let status = resp.status();
    let body = resp
        .into_string()
        .map_err(|e| format!("读取 HTTPS 响应失败: {e}"))?;
    if !(200..300).contains(&status) {
        return Err(format!("HTTPS 返回 HTTP {status}"));
    }
    Ok(body)
}

/// HTTPS POST JSON; returns (status, body).
pub fn https_json_post(url: &str, json_body: &str) -> Result<(u16, String), String> {
    let url = require_https(url)?;
    match agent()
        .post(url)
        .set("Accept", "application/json")
        .set("Content-Type", "application/json")
        .send_string(json_body)
    {
        Ok(resp) => {
            let status = resp.status();
            let body = resp
                .into_string()
                .map_err(|e| format!("读取 HTTPS 响应失败: {e}"))?;
            Ok((status, body))
        }
        Err(ureq::Error::Status(code, resp)) => {
            let body = resp.into_string().unwrap_or_default();
            Ok((code, body))
        }
        Err(e) => Err(format!("HTTPS 请求失败: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn require_https_ok() {
        assert!(require_https("https://example.com/a").is_ok());
        assert!(require_https(" http://example.com ").is_err());
        assert!(require_https("ftp://x").is_err());
    }
}
