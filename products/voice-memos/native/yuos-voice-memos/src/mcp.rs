// SPDX-License-Identifier: GPL-3.0-only

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use async_trait::async_trait;
use serde_json::{Value, json};
use yuos_sdk::mcp::{App, CallContext, Tool, ToolResult};

use crate::fl;

const SAMPLE_RATE: f32 = 16_000.0;

fn memos_dir() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")
        });
    base.join("yuos").join("voice-memos")
}

fn safe_id(id: &str) -> Result<&str, String> {
    let trimmed = id.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed == "."
        || trimmed == ".."
    {
        return Err(format!("invalid voice memo id: {id}"));
    }
    Ok(trimmed)
}

fn wav_duration_secs(path: &Path) -> f32 {
    let Ok(meta) = fs::metadata(path) else {
        return 0.0;
    };
    let len = meta.len();
    if len <= 44 {
        return 0.0;
    }
    ((len - 44) / 2) as f32 / SAMPLE_RATE
}

fn memo_entry(path: &Path) -> Option<Value> {
    let id = path.file_stem()?.to_str()?.to_string();
    let created_secs = fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let title = fs::read_to_string(path.with_extension("title"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| id.clone());
    let transcript = fs::read_to_string(path.with_extension("txt")).unwrap_or_default();
    let preview: String = transcript.trim().chars().take(120).collect();
    Some(json!({
        "id": id,
        "title": title,
        "created_secs": created_secs,
        "duration_secs": (wav_duration_secs(path) * 10.0).round() / 10.0,
        "has_transcript": !transcript.trim().is_empty(),
        "preview": preview,
    }))
}

fn list_all(dir: &Path) -> Vec<Value> {
    let _ = fs::create_dir_all(dir);
    let mut list = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("wav") {
                if let Some(item) = memo_entry(&path) {
                    list.push(item);
                }
            }
        }
    }
    list.sort_by(|a, b| {
        b["created_secs"]
            .as_u64()
            .unwrap_or(0)
            .cmp(&a["created_secs"].as_u64().unwrap_or(0))
    });
    list
}

fn widget_recent(dir: &Path) -> Value {
    let memos = list_all(dir);
    let items = memos.iter().take(8).map(|memo| {
        let id = memo["id"].as_str().unwrap_or_default();
        let seconds = memo["duration_secs"].as_f64().unwrap_or(0.0).round() as u64;
        let mut item = json!({
            "title": memo["title"].as_str().unwrap_or_default().chars().take(120).collect::<String>(),
            "detail": format!("{}:{:02}", seconds / 60, seconds % 60),
            "time": memo["created_secs"],
            "symbol": "play_arrow",
        });
        // Only the names this App gives its recordings fit in a link.
        if id.strip_prefix("memo-").is_some_and(|rest| rest.bytes().all(|byte| byte.is_ascii_digit())) {
            item["link"] = json!(format!("yuos-app://yuos-voice-memos/play/{id}"));
        }
        item
    });
    json!({
        "title": fl!("app-title"),
        "detail": if memos.is_empty() { fl!("widget-empty") } else { fl!("widget-count", count = memos.len()) },
        "symbol": "graphic_eq",
        "tint": "#ff3b5c",
        "items": items.collect::<Vec<_>>(),
        "actions": [{"id": "record", "arguments": {}}],
        "refresh_seconds": 60,
    })
}

async fn handle_tool(name: &str, input: Value) -> Result<Value, String> {
    let dir = memos_dir();
    let _ = fs::create_dir_all(&dir);
    match name {
        "voice_memos.widget_recent" => Ok(widget_recent(&dir)),
        "voice_memos.list" => Ok(json!({"memos": list_all(&dir)})),
        "voice_memos.read" => {
            let id = safe_id(input.get("id").and_then(Value::as_str).ok_or("id is required")?)?;
            let path = dir.join(format!("{id}.wav"));
            if !path.is_file() {
                return Err(format!("voice memo not found: {id}"));
            }
            let title = fs::read_to_string(path.with_extension("title"))
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| id.to_string());
            let transcript = fs::read_to_string(path.with_extension("txt")).unwrap_or_default();
            Ok(json!({
                "id": id,
                "title": title,
                "duration_secs": (wav_duration_secs(&path) * 10.0).round() / 10.0,
                "transcript": transcript,
            }))
        }
        "voice_memos.search" => {
            let query = input.get("query").and_then(Value::as_str).ok_or("query is required")?.trim();
            if query.is_empty() {
                return Err("query must not be empty".into());
            }
            let limit = input.get("limit").and_then(Value::as_u64).unwrap_or(20).clamp(1, 200) as usize;
            let needle = query.to_lowercase();
            let mut matches = Vec::new();
            for item in list_all(&dir) {
                let id = item["id"].as_str().unwrap_or_default();
                let title = item["title"].as_str().unwrap_or_default();
                let transcript = fs::read_to_string(dir.join(format!("{id}.txt"))).unwrap_or_default();
                if title.to_lowercase().contains(&needle) || transcript.to_lowercase().contains(&needle) {
                    matches.push(item);
                    if matches.len() >= limit {
                        break;
                    }
                }
            }
            Ok(json!({"matches": matches}))
        }
        "voice_memos.transcribe" => {
            let id = safe_id(input.get("id").and_then(Value::as_str).ok_or("id is required")?)?;
            let path = dir.join(format!("{id}.wav"));
            if !path.is_file() {
                return Err(format!("voice memo not found: {id}"));
            }
            let output = tokio::process::Command::new("/usr/local/bin/yu")
                .args(["model", "transcribe"])
                .arg(&path)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output()
                .await
                .map_err(|e| format!("transcribe spawn failed: {e}"))?;
            if !output.status.success() {
                let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
                return Err(if err.is_empty() { "Transcription failed".into() } else { err });
            }
            let val: Value = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
            let text = val["text"]
                .as_str()
                .or_else(|| val["transcript"].as_str())
                .unwrap_or_default()
                .trim()
                .to_string();
            let _ = fs::write(path.with_extension("txt"), &text);
            Ok(json!({"id": id, "transcript": text}))
        }
        "voice_memos.delete" => {
            let id = safe_id(input.get("id").and_then(Value::as_str).ok_or("id is required")?)?;
            let wav = dir.join(format!("{id}.wav"));
            if !wav.is_file() {
                return Err(format!("voice memo not found: {id}"));
            }
            fs::remove_file(&wav).map_err(|e| format!("delete wav: {e}"))?;
            let _ = fs::remove_file(wav.with_extension("title"));
            let _ = fs::remove_file(wav.with_extension("txt"));
            Ok(json!({"id": id, "deleted": true}))
        }
        _ => Err(format!("unknown tool: {name}")),
    }
}

struct VoiceMemosTool(&'static str);

#[async_trait]
impl Tool for VoiceMemosTool {
    fn name(&self) -> &'static str {
        self.0
    }

    async fn handle(&self, input: Value, context: CallContext) -> ToolResult {
        if let Err(error) = context.check_cancelled() {
            return ToolResult::error(error.to_string());
        }
        tokio::select! {
            biased;
            _ = context.cancelled() => ToolResult::error("voice_memos call cancelled"),
            res = handle_tool(self.0, input) => match res {
                Ok(val) => ToolResult::structured_with_text(val.clone(), val.to_string())
                    .unwrap_or_else(|e| ToolResult::error(e.to_string())),
                Err(e) => ToolResult::error(e),
            }
        }
    }
}

pub fn run() -> Result<(), String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    rt.block_on(async {
        let mut app = App::from_environment().map_err(|e| e.to_string())?;
        for name in [
            "voice_memos.widget_recent",
            "voice_memos.list",
            "voice_memos.read",
            "voice_memos.search",
            "voice_memos.transcribe",
            "voice_memos.delete",
        ] {
            app.bind(Arc::new(VoiceMemosTool(name))).map_err(|e| e.to_string())?;
        }
        app.serve_stdio().await.map_err(|e| e.to_string())
    })
}
