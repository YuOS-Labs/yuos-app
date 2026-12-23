// SPDX-License-Identifier: GPL-3.0-only

use serde_json::{Value, json};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const BRIDGE: &str = r#"
import json, os, sys
app_dir, engine_dir, tool_name = sys.argv[1:4]
for path in ("/usr/lib/yuos/python", engine_dir, app_dir):
    if path and path not in sys.path:
        sys.path.insert(0, path)
payload = json.load(sys.stdin)["input"]
if tool_name == "email.widget_unread":
    from main import widget_unread
    result = widget_unread()
elif tool_name.startswith("email.") and tool_name.partition(".")[2] in {
    "summarize", "smart_reply", "smart_compose", "translate", "triage", "chat"
}:
    import ai_helpers
    result = getattr(ai_helpers, tool_name.partition(".")[2])(**payload)
else:
    import main
    operation = tool_name.partition(".")[2]
    args = []
    for key, value in payload.items():
        flag = "--" + key.replace("_", "-")
        if value is None or value is False:
            continue
        if value is True:
            args.append(flag)
        elif isinstance(value, list):
            args.extend((flag, ",".join(str(item) for item in value)))
        else:
            text = str(value)
            if text.startswith("--"):
                args.append(flag + "=" + text)
            else:
                args.extend((flag, text))
    result = main.run(operation, args)
print(json.dumps(result, ensure_ascii=False))
"#;

pub fn app_dir() -> PathBuf {
    std::env::var_os("YUOS_APP_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().and_then(|path| path.parent()).map(PathBuf::from))
                .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../apps/yuos-mail"))
        })
}

pub fn manifest_path() -> PathBuf {
    std::env::var_os("YUOS_APP_MANIFEST")
        .map(PathBuf::from)
        .unwrap_or_else(|| app_dir().join("app.json"))
}

pub fn run(tool_name: &str, input: Value) -> Result<Value, String> {
    let app_dir = app_dir();
    let engine_dir = std::env::var_os("YUOS_MAIL_ENGINE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/lib/yuos/apps/email"));
    let data_dir = std::env::var_os("YUOS_OWNER_HOME")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join(".local/share/yuos/apps/email");

    let owner_home = std::env::var_os("YUOS_OWNER_HOME")
        .or_else(|| std::env::var_os("HOME"))
        .unwrap_or_default();
    let mut child = Command::new("/usr/bin/python3")
        .args(["-I", "-B", "-c", BRIDGE])
        .arg(&app_dir)
        .arg(&engine_dir)
        .arg(tool_name)
        .env("YUOS_APP_ID", "yuos-mail")
        .env("YUOS_APP_DIR", &app_dir)
        .env("YUOS_DATA_DIR", data_dir)
        .env("YUOS_OWNER_HOME", owner_home)
        .env("YUOS_MAIL_ENGINE_DIR", &engine_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Failed to start Yu Mail service: {error}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(&json!({"input": input}).to_string().into_bytes())
            .map_err(|error| format!("Failed to send Yu Mail request: {error}"))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|error| format!("Yu Mail service failed: {error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: Value = serde_json::from_str(stdout.trim()).map_err(|_| {
        let stderr = String::from_utf8_lossy(&output.stderr);
        stderr
            .lines()
            .last()
            .unwrap_or("Yu Mail service returned invalid JSON")
            .to_string()
    })?;
    if value.get("error").is_some() {
        return Err(value["error"]
            .as_str()
            .unwrap_or("Yu Mail operation failed")
            .to_string());
    }
    Ok(value)
}

pub fn tool_names() -> Result<Vec<String>, String> {
    let manifest: Value = serde_json::from_slice(
        &std::fs::read(manifest_path()).map_err(|error| error.to_string())?,
    )
    .map_err(|error| format!("Invalid Yu Mail manifest: {error}"))?;
    manifest
        .get("mcp")
        .and_then(|mcp| mcp.get("tools"))
        .and_then(Value::as_array)
        .ok_or_else(|| "Yu Mail manifest is missing mcp.tools".to_string())?
        .iter()
        .map(|tool| {
            tool.get("name")
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| "Yu Mail manifest contains a tool without a name".to_string())
        })
        .collect()
}
