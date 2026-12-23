//! MCP tool surface for the kernel agent.
//!
//! When spawned with `YUOS_MCP_SERVER=1`, `yuos-screenshot` flips
//! into a tiny MCP stdio server that exposes one tool —
//! `screenshot.capture` — backed by the same non-interactive grim
//! capture as the CLI. Interactive destination/clipboard selection
//! remains a human portal action.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use yuos_sdk::mcp::{App, AppError, CallContext, Tool, ToolResult};
use serde_json::{Value, json};

use crate::noninteractive;

fn options(input: Value) -> Result<PathBuf, String> {
    let input = input
        .as_object()
        .ok_or("capture arguments must be an object")?;
    if input
        .keys()
        .any(|key| !matches!(key.as_str(), "interactive" | "save_dir"))
    {
        return Err("unknown capture argument".into());
    }
    match input.get("interactive") {
        None | Some(Value::Bool(false)) => {}
        Some(Value::Bool(true)) => {
            return Err("interactive capture is human-only; use the native portal UI".into());
        }
        _ => return Err("interactive must be a boolean".into()),
    }
    let path = input
        .get("save_dir")
        .and_then(Value::as_str)
        .ok_or("App Host must supply the owner's resolved save_dir")?;
    if path.is_empty()
        || path.len() > 4096
        || path.contains('\0')
        || !std::path::Path::new(path).is_absolute()
    {
        return Err("save_dir must be an owner-resolved absolute path without NUL".into());
    }
    Ok(PathBuf::from(path))
}

pub(crate) struct CaptureTool;

#[async_trait]
impl Tool for CaptureTool {
    fn name(&self) -> &'static str {
        "screenshot.capture"
    }

    async fn handle(&self, input: Value, context: CallContext) -> ToolResult {
        if let Err(error) = context.check_cancelled() {
            return ToolResult::error(error.to_string());
        }
        let directory = match options(input) {
            Ok(directory) => directory,
            Err(error) => return ToolResult::error(error),
        };

        match noninteractive(&directory).await {
            Ok(outcome) => ToolResult::text(json!({"path": outcome.path}).to_string()),
            Err(err) => ToolResult::error(format!("screenshot capture failed: {err}")),
        }
    }
}

pub(crate) async fn run() -> Result<(), AppError> {
    let mut app = App::from_environment()?;
    if app.id() != "yuos-screenshot" {
        return Err(AppError::Manifest(
            "Capture requires the yuos-screenshot identity".into(),
        ));
    }
    app.bind(Arc::new(CaptureTool))?;
    app.serve_stdio().await
}

#[cfg(test)]
mod tests {
    include!(concat!(env!("CARGO_MANIFEST_DIR"), "/test/unit/mcp.rs"));
}
