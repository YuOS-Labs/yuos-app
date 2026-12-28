// SPDX-License-Identifier: GPL-3.0-only

//! The mail engine: a Python program installed next to this one.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

pub const APP_ID: &str = "yuos-mail";

/// The installed App: this program is its `bin/yuos-mail`.
pub fn app_dir() -> PathBuf {
    if let Some(path) = std::env::var_os("YUOS_APP_DIR") {
        return path.into();
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.ancestors().nth(2).map(PathBuf::from))
        .filter(|path| path.join("app.json").is_file())
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../apps/yuos-mail"))
}

/// The App's own data folder, the same for the window, the Agent, and the command line.
pub fn data_dir() -> PathBuf {
    if let Some(path) = std::env::var_os("YUOS_DATA_DIR") {
        return path.into();
    }
    let home = std::env::var_os("YUOS_OWNER_HOME")
        .or_else(|| std::env::var_os("HOME"))
        .unwrap_or_default();
    PathBuf::from(home)
        .join(".local/share/yuos/apps")
        .join(APP_ID)
}

/// What the window remembers under a name, or the usual when it has nothing yet.
pub fn kept<T: DeserializeOwned + Default>(name: &str) -> T {
    std::fs::read(data_dir().join(name))
        .ok()
        .and_then(|text| serde_json::from_slice(&text).ok())
        .unwrap_or_default()
}

pub fn keep<T: Serialize>(name: &str, value: &T) {
    let saved = serde_json::to_vec(value)
        .map_err(std::io::Error::from)
        .and_then(|text| std::fs::write(data_dir().join(name), text));
    if let Err(error) = saved {
        eprintln!("yuos-mail: {name} was not saved: {error}");
    }
}

/// A new private place for a file that another App opens. Earlier ones go after a day.
pub fn scratch(name: &str) -> std::io::Result<PathBuf> {
    let root = data_dir().join("opened");
    std::fs::create_dir_all(&root)?;
    for earlier in std::fs::read_dir(&root)?.flatten() {
        let age = earlier.metadata()?.modified()?.elapsed();
        if age.is_ok_and(|age| age.as_secs() > 86400) {
            std::fs::remove_dir_all(earlier.path())?;
        }
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |now| now.as_nanos());
    let place = root.join(now.to_string());
    std::fs::create_dir(&place)?;
    let name = name.rsplit('/').next().unwrap_or_default();
    Ok(place.join(match name.trim_start_matches('.') {
        "" => "file",
        name => name,
    }))
}

pub fn manifest_path() -> PathBuf {
    std::env::var_os("YUOS_APP_MANIFEST").map_or_else(|| app_dir().join("app.json"), PathBuf::from)
}

fn manifest() -> Result<Value, String> {
    let content = std::fs::read(manifest_path()).map_err(|error| error.to_string())?;
    serde_json::from_slice(&content).map_err(|error| format!("Invalid Yu Mail manifest: {error}"))
}

fn engine() -> Command {
    let mut command = Command::new("/usr/bin/python3");
    command
        .args(["-I", "-B"])
        .arg(app_dir().join("bridge.py"))
        .env("YUOS_APP_ID", APP_ID)
        .env("YUOS_DATA_DIR", data_dir());
    command
}

fn ask(request: &Value) -> Result<Value, String> {
    let mut child = engine()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("The mail engine did not start: {error}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(request.to_string().as_bytes())
            .map_err(|error| format!("The mail engine took no request: {error}"))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|error| format!("The mail engine failed: {error}"))?;
    serde_json::from_slice(&output.stdout).map_err(|_| {
        String::from_utf8_lossy(&output.stderr)
            .lines()
            .last()
            .unwrap_or("The mail engine gave no answer")
            .to_string()
    })
}

/// Ask the engine and turn its `error` into this call's.
pub fn call(request: &Value) -> Result<Value, String> {
    let answer = ask(request)?;
    match answer.get("error").and_then(Value::as_str) {
        Some(error) => Err(error.to_string()),
        None => Ok(answer),
    }
}

/// Run one of the App's tools with its named arguments.
pub fn tool(name: &str, input: Value) -> Result<Value, String> {
    call(&json!({ "action": "tool", "name": name, "input": input }))
}

/// Run `yu app yuos-mail <name>` with its command line.
pub fn operation(name: &str, arguments: &[String]) -> Value {
    ask(&json!({ "action": "operation", "name": name, "arguments": arguments }))
        .unwrap_or_else(|error| json!({ "error": error }))
}

/// Become the background program that keeps every account in sync.
pub fn run_worker() -> std::io::Error {
    engine().arg("worker").exec()
}

/// Start the background program unless it already runs.
pub fn start_worker() {
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    let started = Command::new(program)
        .arg("--background")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
    if let Ok(mut child) = started {
        std::thread::spawn(move || child.wait());
    }
}

pub fn operation_names() -> Result<Vec<String>, String> {
    Ok(manifest()?["operations"]
        .as_object()
        .ok_or("Yu Mail manifest is missing operations")?
        .keys()
        .cloned()
        .collect())
}

pub fn tool_names() -> Result<Vec<String>, String> {
    manifest()?["mcp"]["tools"]
        .as_array()
        .ok_or("Yu Mail manifest is missing mcp.tools")?
        .iter()
        .map(|tool| {
            tool["name"]
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| "Yu Mail manifest contains a tool without a name".to_string())
        })
        .collect()
}
