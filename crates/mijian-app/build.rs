//! 从 workspace 根 `Cargo.toml` 的 `[workspace.metadata.mijian]` 注入发布 URL。

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let workspace_toml = manifest_dir
        .join("../..")
        .canonicalize()
        .unwrap_or_else(|_| manifest_dir.join("../.."))
        .join("Cargo.toml");
    println!("cargo:rerun-if-changed={}", workspace_toml.display());

    let text = fs::read_to_string(&workspace_toml).unwrap_or_else(|e| {
        panic!(
            "无法读取 workspace Cargo.toml ({}): {e}",
            workspace_toml.display()
        )
    });
    let urls = parse_mijian_urls(&text).unwrap_or_else(|e| {
        panic!("解析 [workspace.metadata.mijian] 失败: {e}")
    });

    println!("cargo:rustc-env=MIJIAN_UPDATE_JSON_URL={}", urls.update_json);
    println!("cargo:rustc-env=MIJIAN_DOWNLOAD_PAGE_URL={}", urls.download_page);
    println!("cargo:rustc-env=MIJIAN_FEEDBACK_URL={}", urls.feedback);
}

struct MijianUrls {
    update_json: String,
    download_page: String,
    feedback: String,
}

fn parse_mijian_urls(toml: &str) -> Result<MijianUrls, String> {
    let mut in_section = false;
    let mut update_json: Option<String> = None;
    let mut download_page: Option<String> = None;
    let mut feedback: Option<String> = None;

    for line in toml.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_section = line == "[workspace.metadata.mijian]";
            continue;
        }
        if !in_section {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = parse_toml_string(v.trim())?;
            match key {
                "update_json_url" => update_json = Some(val),
                "download_page_url" => download_page = Some(val),
                "feedback_url" => feedback = Some(val),
                _ => {}
            }
        }
    }

    Ok(MijianUrls {
        update_json: update_json.ok_or_else(|| "缺少 update_json_url".to_string())?,
        download_page: download_page.ok_or_else(|| "缺少 download_page_url".to_string())?,
        feedback: feedback.ok_or_else(|| "缺少 feedback_url".to_string())?,
    })
}

fn parse_toml_string(raw: &str) -> Result<String, String> {
    let raw = raw.trim();
    if let Some(inner) = raw.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        return Ok(inner.to_string());
    }
    if let Some(inner) = raw.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
        return Ok(inner.to_string());
    }
    Err(format!("期望带引号的字符串，得到: {raw}"))
}
