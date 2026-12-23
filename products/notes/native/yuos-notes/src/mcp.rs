// SPDX-License-Identifier: GPL-3.0-only

use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use serde_json::{Value, json};
use yuos_sdk::mcp::{App, CallContext, Tool, ToolResult};

fn notes_root() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")
        });
    base.join("yuos").join("notes")
}

fn safe_segment(value: &str) -> Result<&str, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.contains('/') || trimmed.contains('\\') || trimmed == "." || trimmed == ".." {
        return Err(format!("invalid path segment: {value}"));
    }
    Ok(trimmed)
}

fn resolve_note_id(root: &Path, id: &str) -> Result<(String, PathBuf), String> {
    let mut parts = id.split('/');
    let folder = safe_segment(parts.next().unwrap_or_default())?;
    let file = safe_segment(parts.next().unwrap_or_default())?;
    if parts.next().is_some() || !file.ends_with(".md") {
        return Err("note id must be `<folder>/<filename>.md`".into());
    }
    let path = root.join(folder).join(file);
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err("invalid note path".into());
    }
    Ok((folder.to_string(), path))
}

fn strip_pin(raw: &str) -> (bool, &str) {
    if let Some(rest) = raw.strip_prefix("<!-- pinned -->\n") {
        (true, rest)
    } else if let Some(rest) = raw.strip_prefix("<!-- pinned -->") {
        (true, rest)
    } else {
        (false, raw)
    }
}

fn note_summary(root: &Path, folder: &str, path: &Path) -> Value {
    let raw = fs::read_to_string(path).unwrap_or_default();
    let (pinned, body) = strip_pin(&raw);
    let mut lines = body.lines().map(str::trim).filter(|l| !l.is_empty());
    let first = lines.next().unwrap_or("Untitled");
    let title = first.trim_start_matches('#').trim();
    let preview: String = lines.next().unwrap_or_default().chars().take(80).collect();
    let modified_secs = fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let file = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let _ = root;
    json!({
        "id": format!("{folder}/{file}"),
        "folder": folder,
        "title": if title.is_empty() { "Untitled" } else { title },
        "preview": preview,
        "pinned": pinned,
        "modified_secs": modified_secs,
    })
}

fn handle_tool(name: &str, input: Value) -> Result<Value, String> {
    let root = notes_root();
    let _ = fs::create_dir_all(&root);
    match name {
        "notes.list" => {
            let filter = input.get("folder").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
            let mut folders = BTreeSet::new();
            let mut notes = Vec::new();
            if let Ok(entries) = fs::read_dir(&root) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if !path.is_dir() {
                        continue;
                    }
                    let folder = entry.file_name().to_string_lossy().into_owned();
                    folders.insert(folder.clone());
                    if filter.is_some_and(|want| want != folder) {
                        continue;
                    }
                    if let Ok(files) = fs::read_dir(&path) {
                        for f in files.flatten() {
                            let fp = f.path();
                            if fp.extension().and_then(|e| e.to_str()) == Some("md") {
                                notes.push(note_summary(&root, &folder, &fp));
                            }
                        }
                    }
                }
            }
            notes.sort_by(|a, b| {
                let pa = a["pinned"].as_bool().unwrap_or(false);
                let pb = b["pinned"].as_bool().unwrap_or(false);
                let ma = a["modified_secs"].as_u64().unwrap_or(0);
                let mb = b["modified_secs"].as_u64().unwrap_or(0);
                pb.cmp(&pa).then_with(|| mb.cmp(&ma))
            });
            Ok(json!({"folders": folders.into_iter().collect::<Vec<_>>(), "notes": notes}))
        }
        "notes.read" => {
            let id = input.get("id").and_then(Value::as_str).ok_or("id is required")?;
            let (folder, path) = resolve_note_id(&root, id)?;
            let raw = fs::read_to_string(&path).map_err(|e| format!("read note: {e}"))?;
            let (pinned, body) = strip_pin(&raw);
            Ok(json!({"id": id, "folder": folder, "pinned": pinned, "content": body}))
        }
        "notes.search" => {
            let query = input.get("query").and_then(Value::as_str).ok_or("query is required")?.trim();
            if query.is_empty() {
                return Err("query must not be empty".into());
            }
            let limit = input.get("limit").and_then(Value::as_u64).unwrap_or(20).clamp(1, 200) as usize;
            let needle = query.to_lowercase();
            let mut matches = Vec::new();
            if let Ok(entries) = fs::read_dir(&root) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if !path.is_dir() {
                        continue;
                    }
                    let folder = entry.file_name().to_string_lossy().into_owned();
                    if let Ok(files) = fs::read_dir(&path) {
                        for f in files.flatten() {
                            let fp = f.path();
                            if fp.extension().and_then(|e| e.to_str()) != Some("md") {
                                continue;
                            }
                            let raw = fs::read_to_string(&fp).unwrap_or_default();
                            if raw.to_lowercase().contains(&needle) {
                                matches.push(note_summary(&root, &folder, &fp));
                                if matches.len() >= limit {
                                    return Ok(json!({"matches": matches}));
                                }
                            }
                        }
                    }
                }
            }
            Ok(json!({"matches": matches}))
        }
        "notes.create" => {
            let title = input.get("title").and_then(Value::as_str).ok_or("title is required")?.trim();
            if title.is_empty() {
                return Err("title must not be empty".into());
            }
            let body = input.get("body").and_then(Value::as_str).unwrap_or("");
            let pinned = input.get("pinned").and_then(Value::as_bool).unwrap_or(false);
            let folder = match input.get("folder").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
                Some(f) => safe_segment(f)?.to_string(),
                None => "Notes".to_string(),
            };
            let dir = root.join(&folder);
            fs::create_dir_all(&dir).map_err(|e| format!("create folder: {e}"))?;
            let ts = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
            let filename = format!("note-{ts}.md");
            let path = dir.join(&filename);
            let mut content = String::new();
            if pinned {
                content.push_str("<!-- pinned -->\n");
            }
            content.push_str(&format!("# {title}\n\n{body}"));
            fs::write(&path, content).map_err(|e| format!("write note: {e}"))?;
            Ok(json!({"id": format!("{folder}/{filename}"), "folder": folder, "title": title, "pinned": pinned}))
        }
        "notes.update" => {
            let id = input.get("id").and_then(Value::as_str).ok_or("id is required")?;
            let content = input.get("content").and_then(Value::as_str).ok_or("content is required")?;
            let (folder, path) = resolve_note_id(&root, id)?;
            let existing = fs::read_to_string(&path).map_err(|e| format!("read note: {e}"))?;
            let (was_pinned, _) = strip_pin(&existing);
            let pinned = input.get("pinned").and_then(Value::as_bool).unwrap_or(was_pinned);
            let full = if pinned {
                format!("<!-- pinned -->\n{content}")
            } else {
                content.to_string()
            };
            fs::write(&path, full).map_err(|e| format!("write note: {e}"))?;
            Ok(json!({"id": id, "folder": folder, "pinned": pinned, "updated": true}))
        }
        "notes.delete" => {
            let id = input.get("id").and_then(Value::as_str).ok_or("id is required")?;
            let (_, path) = resolve_note_id(&root, id)?;
            fs::remove_file(&path).map_err(|e| format!("delete note: {e}"))?;
            Ok(json!({"id": id, "deleted": true}))
        }
        _ => Err(format!("unknown tool: {name}")),
    }
}

struct NotesTool(&'static str);

#[async_trait]
impl Tool for NotesTool {
    fn name(&self) -> &'static str {
        self.0
    }

    async fn handle(&self, input: Value, context: CallContext) -> ToolResult {
        if let Err(error) = context.check_cancelled() {
            return ToolResult::error(error.to_string());
        }
        let op = self.0;
        match tokio::task::spawn_blocking(move || handle_tool(op, input)).await {
            Ok(Ok(val)) => ToolResult::structured_with_text(val.clone(), val.to_string())
                .unwrap_or_else(|e| ToolResult::error(e.to_string())),
            Ok(Err(e)) => ToolResult::error(e),
            Err(e) => ToolResult::error(e.to_string()),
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
            "notes.list",
            "notes.read",
            "notes.search",
            "notes.create",
            "notes.update",
            "notes.delete",
        ] {
            app.bind(Arc::new(NotesTool(name))).map_err(|e| e.to_string())?;
        }
        app.serve_stdio().await.map_err(|e| e.to_string())
    })
}
