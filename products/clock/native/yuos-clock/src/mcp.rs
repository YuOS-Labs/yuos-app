// SPDX-License-Identifier: GPL-3.0-only

use std::process::Command;
use std::sync::Arc;

use async_trait::async_trait;
use serde_json::{Value, json};
use yuos_sdk::mcp::{App, CallContext, Tool, ToolResult};

use crate::fl;
use crate::state::{self, Alarm};

fn widget_alarms() -> Result<Value, String> {
    let state = state::load().unwrap_or_default();
    let now = Command::new("/usr/bin/date")
        .arg("+%H:%M")
        .output()
        .map_err(|e| format!("date failed: {e}"))?;
    let now = String::from_utf8_lossy(&now.stdout).trim().to_string();
    let on = || state.alarms.iter().filter(|alarm| alarm.enabled);
    let next = on().find(|alarm| alarm.time() > now).or_else(|| on().next());
    Ok(json!({
        "title": next.map_or_else(|| fl!("alarms"), Alarm::time),
        "detail": next.map_or_else(|| fl!("widget-no-alarms"), Alarm::name),
        "symbol": "alarm",
        "tint": "#ff9f0a",
        "items": state.alarms.iter().take(12).map(|alarm| json!({
            "title": alarm.time(),
            "detail": alarm.name(),
            "toggle": {
                "id": "toggle",
                "arguments": {"id": alarm.id, "enabled": !alarm.enabled},
                "on": alarm.enabled,
            },
        })).collect::<Vec<_>>(),
        "refresh_seconds": 60,
    }))
}

fn handle_tool(name: &str, input: Value) -> Result<Value, String> {
    match name {
        "clock.widget_alarms" => widget_alarms(),
        "clock.alarms_list" => {
            let state = state::load().unwrap_or_default();
            Ok(json!({"alarms": state.alarms, "cities": state.cities}))
        }
        "clock.alarm_add" => {
            let hour = input.get("hour").and_then(Value::as_u64).ok_or("hour is required")?;
            let minute = input.get("minute").and_then(Value::as_u64).ok_or("minute is required")?;
            if hour > 23 || minute > 59 {
                return Err("hour must be 0..23 and minute must be 0..59".into());
            }
            let label = input.get("label").and_then(Value::as_str).unwrap_or("Alarm").trim();
            let enabled = input.get("enabled").and_then(Value::as_bool).unwrap_or(true);
            let mut state = state::load().unwrap_or_default();
            let id = state.alarms.iter().map(|a| a.id).max().unwrap_or(0) + 1;
            let alarm = Alarm {
                id,
                hour: hour as u8,
                minute: minute as u8,
                label: if label.is_empty() { "Alarm".into() } else { label.to_string() },
                enabled,
            };
            state.alarms.push(alarm.clone());
            state.alarms.sort_by_key(|a| (a.hour, a.minute, a.id));
            state.save()?;
            Ok(json!({"alarm": alarm}))
        }
        "clock.alarm_toggle" => {
            let id = input.get("id").and_then(Value::as_u64).ok_or("id is required")?;
            let enabled = input.get("enabled").and_then(Value::as_bool).unwrap_or(true);
            let mut state = state::load().unwrap_or_default();
            let Some(alarm) = state.alarms.iter_mut().find(|a| a.id == id) else {
                return Err(format!("alarm {id} not found"));
            };
            alarm.enabled = enabled;
            let updated = alarm.clone();
            state.save()?;
            Ok(json!({"alarm": updated}))
        }
        "clock.alarm_delete" => {
            let id = input.get("id").and_then(Value::as_u64).ok_or("id is required")?;
            let mut state = state::load().unwrap_or_default();
            let before = state.alarms.len();
            state.alarms.retain(|a| a.id != id);
            if state.alarms.len() == before {
                return Err(format!("alarm {id} not found"));
            }
            state.save()?;
            Ok(json!({"id": id, "deleted": true}))
        }
        "clock.world_time" => {
            let tz = input.get("timezone").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
            let mut cmd = Command::new("/usr/bin/date");
            cmd.arg("+%Y-%m-%dT%H:%M:%S%z|%Z");
            if let Some(zone) = tz {
                cmd.env("TZ", zone);
            }
            let out = cmd.output().map_err(|e| format!("date failed: {e}"))?;
            if !out.status.success() {
                return Err("failed to resolve timezone".into());
            }
            let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let (iso, abbr) = text.split_once('|').unwrap_or((&text, ""));
            Ok(json!({"timezone": tz.unwrap_or("local"), "iso": iso, "abbr": abbr}))
        }
        _ => Err(format!("unknown tool: {name}")),
    }
}

struct ClockTool(&'static str);

#[async_trait]
impl Tool for ClockTool {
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
    crate::ringer::start();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    rt.block_on(async {
        let mut app = App::from_environment().map_err(|e| e.to_string())?;
        for name in [
            "clock.widget_alarms",
            "clock.alarms_list",
            "clock.alarm_add",
            "clock.alarm_toggle",
            "clock.alarm_delete",
            "clock.world_time",
        ] {
            app.bind(Arc::new(ClockTool(name))).map_err(|e| e.to_string())?;
        }
        app.serve_stdio().await.map_err(|e| e.to_string())
    })
}
