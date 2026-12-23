// SPDX-License-Identifier: GPL-3.0-only

//! Live Yu OS desktop shell configuration (`~/.config/caelestia/shell.json`).
//! The shell watches this file and applies changes immediately.

use std::path::PathBuf;
use std::process::Command;

use serde_json::{Map, Value};

fn path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_default()
        .join(".config/caelestia/shell.json")
}

fn read() -> Value {
    std::fs::read_to_string(path())
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| Value::Object(Map::new()))
}

pub fn get(key: &str) -> Option<Value> {
    let mut node = read();
    for part in key.split('.') {
        node = node.get(part)?.clone();
    }
    Some(node)
}

pub fn get_bool(key: &str, default: bool) -> bool {
    get(key).and_then(|v| v.as_bool()).unwrap_or(default)
}

pub fn get_f64(key: &str, default: f64) -> f64 {
    get(key).and_then(|v| v.as_f64()).unwrap_or(default)
}

pub fn get_str(key: &str, default: &str) -> String {
    get(key)
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_else(|| default.to_owned())
}

pub fn set(key: &str, value: Value) -> Result<(), String> {
    let mut root = read();
    let mut node = &mut root;
    let parts: Vec<&str> = key.split('.').collect();
    for part in &parts[..parts.len() - 1] {
        let object = node.as_object_mut().ok_or_else(|| fl!("error-shell-config"))?;
        let child = object
            .entry(*part)
            .or_insert_with(|| Value::Object(Map::new()));
        if !child.is_object() {
            *child = Value::Object(Map::new());
        }
        node = child;
    }
    node.as_object_mut()
        .ok_or_else(|| fl!("error-shell-config"))?
        .insert(parts[parts.len() - 1].to_owned(), value);
    let path = path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string(&root).map_err(|e| e.to_string())?;
    std::fs::write(path, format!("{text}\n")).map_err(|e| e.to_string())
}

/// Apply `com.yuos.Idle` to the shell's idle monitors. The display turns off
/// after `screen_off_time` and the screen locks `lock_delay` later; no delay
/// locks it immediately and `None` never locks it.
pub fn sync_idle() -> Result<(), String> {
    use crate::owner_config::{Config, ConfigGet};
    use cosmic::cosmic_config::CosmicConfigEntry;
    use cosmic_idle_config::CosmicIdleConfig;

    let config = Config::new("com.yuos.Idle", 1).map_err(|e| e.to_string())?;
    let idle = CosmicIdleConfig::get_entry(&config).unwrap_or_else(|(_, idle)| idle);
    let lock_delay = config.get::<Option<u32>>("lock_delay").unwrap_or(Some(0));

    let seconds = |ms: Option<u32>| {
        ms.filter(|&ms| ms > 0)
            .map(|ms| u64::from(ms / 1000).max(60))
    };
    let monitor = |secs: Option<u64>, action: &str| {
        serde_json::json!({
            "enabled": secs.is_some(),
            "timeout": secs.unwrap_or(86_400),
            "idleAction": action,
        })
    };
    let screen_off = seconds(idle.screen_off_time);
    let lock = screen_off
        .zip(lock_delay)
        .map(|(secs, delay)| secs + u64::from(delay / 1000));
    let mut display = monitor(screen_off, "dpms off");
    display["returnAction"] = "dpms on".into();
    set(
        "general.idle.timeouts",
        serde_json::json!([
            monitor(lock, "lock"),
            display,
            monitor(seconds(idle.suspend_on_ac_time), "suspend-ac"),
            monitor(seconds(idle.suspend_on_battery_time), "suspend-battery"),
        ]),
    )
}

/// Clocks on the desktop follow the locale until the 24-hour setting changes.
pub fn set_twenty_four_hour_clock(enable: bool) -> Result<(), String> {
    let format = if enable { "TwentyFourHour" } else { "TwelveHour" };
    set("services.clockFormat", format.into())
}

/// Run a command as root once an administrator enters their password. Closing
/// the prompt changes nothing and is not an error.
pub fn run_as_root(args: &[&str]) -> Result<(), String> {
    let output = Command::new("pkexec")
        .args(args)
        .output()
        .map_err(|e| format!("pkexec: {e}"))?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    match output.status.code() {
        Some(0 | 126) => Ok(()),
        Some(127) if stderr.contains("Not authorized") => Ok(()),
        _ => Err(stderr.trim().to_owned()),
    }
}

/// Run a command and return trimmed stdout, or the error output on failure.
pub fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("{program}: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if output.status.success() {
        Ok(stdout)
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        Err(if stderr.is_empty() { stdout } else { stderr })
    }
}
