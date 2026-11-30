//! 登录页 / 关于页意见反馈：POST commerce-hub `/api/v1/feedback`。

use crate::commercial::FEEDBACK_URL;
use serde::Serialize;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

/// 反馈类型（与 hub 白名单对齐）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackKind {
    Bug,
    Idea,
    Other,
}

impl FeedbackKind {
    pub fn as_api(self) -> &'static str {
        match self {
            Self::Bug => "bug",
            Self::Idea => "idea",
            Self::Other => "other",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Bug => "Bug",
            Self::Idea => "意见建议",
            Self::Other => "其他",
        }
    }

    pub const ALL: [FeedbackKind; 3] = [Self::Bug, Self::Idea, Self::Other];
}

impl Default for FeedbackKind {
    fn default() -> Self {
        Self::Other
    }
}

#[derive(Debug, Clone, Serialize)]
struct CreateRequest<'a> {
    product: &'a str,
    kind: &'a str,
    os: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    contact: &'a str,
    body: &'a str,
    app_version: &'a str,
}

/// 本机 OS 标签（与 hub `normalizeOS` / 官网表单一致）。
pub fn current_os() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "other"
    }
}

/// 提交反馈；成功返回 hub 返回的 id（若有）。
pub fn submit_feedback(
    kind: FeedbackKind,
    body: &str,
    contact: &str,
    app_version: &str,
) -> Result<(), String> {
    let body = body.trim();
    if body.is_empty() {
        return Err("请填写正文".into());
    }
    if body.chars().count() > 4000 {
        return Err("正文过长（最多 4000 字）".into());
    }
    let contact = contact.trim();
    if contact.chars().count() > 200 {
        return Err("联系方式过长".into());
    }
    let req = CreateRequest {
        product: "memo",
        kind: kind.as_api(),
        os: current_os(),
        contact,
        body,
        app_version,
    };
    let payload = serde_json::to_string(&req).map_err(|e| format!("序列化失败: {e}"))?;
    let (status, resp_body) = http_json_post(FEEDBACK_URL, &payload)?;
    if status != 200 && status != 201 {
        return Err(format_hub_error(status, &resp_body));
    }
    Ok(())
}

fn format_hub_error(status: u16, body: &str) -> String {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(e) = v.get("error").and_then(|x| x.as_str()) {
            if !e.is_empty() {
                return format!("反馈服务 {status}: {e}");
            }
        }
    }
    let snippet: String = body.chars().take(120).collect();
    if snippet.trim().is_empty() {
        format!("反馈服务返回 HTTP {status}")
    } else {
        format!("反馈服务 {status}: {snippet}")
    }
}

fn http_json_post(url: &str, body: &str) -> Result<(u16, String), String> {
    let url = url.trim();
    let rest = url
        .strip_prefix("http://")
        .ok_or_else(|| "仅支持 http:// 反馈地址".to_string())?;
    let (hostport, path) = match rest.split_once('/') {
        Some((h, p)) => (h, format!("/{p}")),
        None => (rest, "/".to_string()),
    };
    let host = hostport.split(':').next().unwrap_or(hostport);
    let mut stream = TcpStream::connect(hostport)
        .map_err(|e| format!("连接反馈服务失败 ({hostport}): {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(12)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(12)));

    let body_bytes = body.as_bytes();
    let req = format!(
        "POST {path} HTTP/1.0\r\nHost: {host}\r\nConnection: close\r\nAccept: application/json\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        body_bytes.len()
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("请求反馈失败: {e}"))?;
    stream
        .write_all(body_bytes)
        .map_err(|e| format!("发送反馈正文失败: {e}"))?;
    let mut buf = Vec::new();
    stream
        .read_to_end(&mut buf)
        .map_err(|e| format!("读取反馈响应失败: {e}"))?;
    let text = String::from_utf8_lossy(&buf);
    let (headers, resp_body) = text
        .split_once("\r\n\r\n")
        .or_else(|| text.split_once("\n\n"))
        .ok_or_else(|| "反馈响应格式无效".to_string())?;
    let status = headers
        .lines()
        .next()
        .and_then(|line| {
            line.split_whitespace()
                .nth(1)
                .and_then(|c| c.parse::<u16>().ok())
        })
        .unwrap_or(0);
    Ok((status, resp_body.trim().to_string()))
}
