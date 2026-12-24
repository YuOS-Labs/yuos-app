// SPDX-License-Identifier: GPL-3.0-only

//! MCP tools; `app.json` declares their arguments and effects.

use std::collections::BTreeSet;
use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Datelike, Days, Duration, Local, Months, NaiveDate, NaiveTime, SecondsFormat, TimeZone, Utc};
use serde_json::{json, Value};
use yuos_sdk::mcp::{App, CallContext, Tool, ToolResult};

use crate::{fl, service};

struct Operation {
    name: String,
    operation: &'static str,
}

fn result(value: Value) -> ToolResult {
    let failed = value.get("error").is_some() || value.get("ok") == Some(&Value::Bool(false));
    if failed {
        return ToolResult::error(match value.get("error") {
            Some(Value::String(message)) => message.clone(),
            _ => value.to_string(),
        });
    }
    ToolResult::structured(value).unwrap_or_else(|error| ToolResult::error(error.to_string()))
}

/// Service times are UTC instants, or bare dates for whole days.
fn local_time(value: &Value) -> Option<DateTime<Local>> {
    let text = value.as_str()?;
    match NaiveDate::parse_from_str(text, "%Y-%m-%d") {
        Ok(day) => midnight(day),
        Err(_) => Some(DateTime::parse_from_rfc3339(text).ok()?.with_timezone(&Local)),
    }
}

fn midnight(day: NaiveDate) -> Option<DateTime<Local>> {
    Local.from_local_datetime(&day.and_time(NaiveTime::MIN)).earliest()
}

fn utc(at: DateTime<Local>) -> String {
    at.with_timezone(&Utc).to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn rows<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key].as_array().map_or(&[], Vec::as_slice)
}

fn title(row: &Value, untitled: String) -> String {
    match row["title"].as_str() {
        Some(title) if !title.is_empty() => title.chars().take(120).collect(),
        _ => untitled,
    }
}

/// This month's busy days and what comes up within a week.
fn agenda() -> Value {
    let now = Local::now();
    let today = now.date_naive();
    let month = |day: NaiveDate| (day.year(), day.month());
    let first = today.with_day(1).unwrap_or(today);
    let week = today + Days::new(7);
    let (Some(from), Some(to)) = (midnight(first), midnight(week.max(first + Months::new(1)))) else {
        return json!({"error": "no local time"});
    };
    let options = service::Options::from([
        ("provider".into(), "local".into()),
        ("from".into(), utc(from)),
        ("to".into(), utc(to)),
    ]);
    let value = service::run("list", options);
    if value.get("error").is_some() {
        return value;
    }
    let events: Vec<_> = rows(&value, "events")
        .iter()
        .filter_map(|event| Some((event, local_time(&event["start"])?, local_time(&event["end"])?)))
        .collect();
    // An event that ends at midnight doesn't reach into the next day.
    let last = |start: DateTime<Local>, end: DateTime<Local>| (end - Duration::seconds(1)).max(start).date_naive();
    let days: BTreeSet<_> = events
        .iter()
        .flat_map(|(_, start, end)| start.date_naive().iter_days().take_while(|day| *day <= last(*start, *end)))
        .filter(|day| month(*day) == month(today))
        .map(|day| day.day())
        .collect();
    let count = events
        .iter()
        .filter(|(_, start, end)| start.date_naive() <= today && today <= last(*start, *end))
        .count();
    let items: Vec<_> = events
        .iter()
        .filter(|(_, start, end)| *end > now && start.date_naive() < week)
        .take(8)
        .map(|(event, start, end)| {
            json!({
                "title": title(event, fl!("notification-untitled-event")),
                "time": start.timestamp(),
                "until": end.timestamp(),
                "link": event["object"],
            })
        })
        .collect();
    json!({
        "title": fl!("widget-agenda"),
        "detail": if count == 0 { fl!("widget-agenda-empty") } else { fl!("widget-agenda-count", count = count) },
        "symbol": "calendar_today",
        "tint": "#ff453a",
        "days": days,
        "items": items,
        "actions": [{"id": "new-event", "arguments": {}}],
        "refresh_seconds": 120,
    })
}

fn open_tasks() -> Value {
    let value = service::run("tasks", service::Options::from([("view".into(), "today".into())]));
    if value.get("error").is_some() {
        return value;
    }
    let tasks = rows(&value, "tasks");
    let items: Vec<_> = tasks
        .iter()
        .take(12)
        .map(|task| {
            let mut item = json!({
                "title": title(task, fl!("widget-untitled-task")),
                "link": task["object"],
                "toggle": {"id": "complete", "arguments": {"id": task["id"]}, "on": false, "check": true},
            });
            if let Some(due) = local_time(&task["due"]) {
                item["time"] = json!(due.timestamp());
            }
            item
        })
        .collect();
    json!({
        "title": fl!("widget-tasks"),
        "detail": if tasks.is_empty() { fl!("widget-tasks-empty") } else { fl!("widget-tasks-count", count = tasks.len()) },
        "symbol": "check_circle",
        "tint": "#ff9f0a",
        "items": items,
        "actions": [{"id": "new-task", "arguments": {}}],
        "refresh_seconds": 120,
    })
}

struct Widget {
    name: &'static str,
    snapshot: fn() -> Value,
}

#[async_trait]
impl Tool for Widget {
    fn name(&self) -> &str {
        self.name
    }

    async fn handle(&self, _input: Value, context: CallContext) -> ToolResult {
        if let Err(error) = context.check_cancelled() {
            return ToolResult::error(error.to_string());
        }
        match tokio::task::spawn_blocking(self.snapshot).await {
            Ok(value) => result(value),
            Err(error) => ToolResult::error(error.to_string()),
        }
    }
}

#[async_trait]
impl Tool for Operation {
    fn name(&self) -> &str {
        &self.name
    }

    async fn handle(&self, input: Value, context: CallContext) -> ToolResult {
        if let Err(error) = context.check_cancelled() {
            return ToolResult::error(error.to_string());
        }
        let options = match service::options_from_json(&input) {
            Ok(options) => options,
            Err(error) => return ToolResult::error(error),
        };
        let operation = self.operation;
        match tokio::task::spawn_blocking(move || service::run(operation, options)).await {
            Ok(value) => result(value),
            Err(error) => ToolResult::error(error.to_string()),
        }
    }
}

struct ImportInvite;

#[async_trait]
impl Tool for ImportInvite {
    fn name(&self) -> &str {
        "calendar.import_invite"
    }

    async fn handle(&self, input: Value, context: CallContext) -> ToolResult {
        if let Err(error) = context.check_cancelled() {
            return ToolResult::error(error.to_string());
        }
        let caller = context.caller();
        if caller.kind != "app" || caller.id != "email" {
            return ToolResult::error("invite_not_applicable: only Email may import invitations");
        }
        let (Some(source), Some(organizer)) = (
            context
                .assertion("source_mailbox")
                .filter(|value| !value.is_empty()),
            context
                .assertion("organizer")
                .filter(|value| !value.is_empty()),
        ) else {
            return ToolResult::error(
                "invite_not_applicable: source_mailbox and organizer assertions are required",
            );
        };
        let Some(ics) = input.get("ics").and_then(Value::as_str).map(str::to_owned) else {
            return ToolResult::error("invalid_invitation: ics is required");
        };
        let response = input
            .get("response")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let (source, organizer) = (source.to_owned(), organizer.to_owned());
        let outcome = tokio::task::spawn_blocking(move || {
            service::import_invite(&ics, response.as_deref(), &source, &organizer)
        })
        .await;
        match outcome {
            Ok(Ok(value)) => result(value),
            Ok(Err(error)) => ToolResult::error(error),
            Err(error) => ToolResult::error(error.to_string()),
        }
    }
}

pub fn run() -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    runtime
        .block_on(async {
            let mut app = App::from_environment()?;
            tokio::spawn(crate::features::event::notifications::watch());
            for operation in service::OPERATIONS {
                app.bind(Arc::new(Operation {
                    name: format!("calendar.{operation}"),
                    operation,
                }))?;
            }
            app.bind(Arc::new(Widget { name: "calendar.widget_agenda", snapshot: agenda }))?;
            app.bind(Arc::new(Widget { name: "calendar.widget_tasks", snapshot: open_tasks }))?;
            app.bind(Arc::new(ImportInvite))?;
            app.serve_stdio().await
        })
        .map_err(|error| format!("calendar MCP server exited: {error}"))
}
