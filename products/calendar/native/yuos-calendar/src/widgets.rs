//! What the desktop widgets show.

use std::collections::BTreeSet;

use chrono::{DateTime, Datelike, Days, Months, NaiveDate, Utc};
use serde_json::{Value, json};
use yuos_sdk::i18n::localized;

use crate::{
    events,
    model::{Event, Result, reference},
    store::Store,
    tasks,
    time::{self, When},
};

fn short(title: &str, untitled: &str) -> String {
    if title.is_empty() { localized(untitled).into() } else { title.chars().take(120).collect() }
}

/// The days an event is on; one that ends at midnight doesn't reach into the next.
fn days(event: &Event) -> impl Iterator<Item = NaiveDate> {
    let day = |at: DateTime<Utc>| at.with_timezone(&time::local()).date_naive();
    let first = day(event.start.moment());
    let last = day(event.end.moment() - chrono::Duration::seconds(1)).max(first);
    first.iter_days().take_while(move |day| *day <= last)
}

/// This month's busy days and what comes up within a week.
pub fn agenda(store: &Store) -> Result<Value> {
    let (now, today) = (time::now(), time::today());
    let first = today - Days::new(today.day0().into());
    let week = today + Days::new(7);
    let shown: Vec<_> =
        store.calendars()?.into_iter().filter(|calendar| calendar.visible).map(|calendar| calendar.id).collect();
    let events: Vec<_> =
        events::between(store, time::midnight(first), time::midnight(week.max(first + Months::new(1))))?
            .into_iter()
            .filter(|event| shown.contains(&event.calendar) && !event.declined())
            .collect();
    let busy: BTreeSet<_> = events
        .iter()
        .flat_map(days)
        .filter(|day| (day.year(), day.month()) == (today.year(), today.month()))
        .map(|day| day.day())
        .collect();
    let count = events.iter().filter(|event| days(event).any(|day| day == today)).count();
    let items: Vec<_> = events
        .iter()
        .filter(|event| event.end.moment() > now && event.start.moment() < time::midnight(week))
        .take(8)
        .map(|event| {
            let id = if event.series.is_empty() { &event.id } else { &event.series };
            json!({
                "title": short(&event.title, "Untitled event"),
                "time": event.start.moment().timestamp(),
                "until": event.end.moment().timestamp(),
                "link": reference("local-event", id),
            })
        })
        .collect();
    let detail = match count {
        0 => localized("No events today").into(),
        1 => localized("1 event today").into(),
        _ => localized!("{count} events today", count = count),
    };
    Ok(json!({
        "title": localized("Today's agenda"),
        "detail": detail,
        "symbol": "calendar_today",
        "tint": "#ff453a",
        "days": busy,
        "items": items,
        "actions": [{ "id": "new-event", "arguments": {} }],
        "refresh_seconds": 120,
    }))
}

pub fn open_tasks(store: &Store) -> Result<Value> {
    let tasks = tasks::list(store, "today")?;
    let items: Vec<_> = tasks
        .iter()
        .take(12)
        .map(|task| {
            let mut item = json!({
                "title": short(&task.title, "Untitled task"),
                "link": reference("task", &task.id),
                "toggle": {
                    "id": "complete",
                    "arguments": { "id": task.id, "completed": true },
                    "on": false,
                    "check": true,
                },
            });
            if let Some(due) = task.due.map(When::moment) {
                item["time"] = json!(due.timestamp());
            }
            item
        })
        .collect();
    let detail = match tasks.len() {
        0 => localized("Nothing left to do").into(),
        1 => localized("1 open task").into(),
        count => localized!("{count} open tasks", count = count),
    };
    Ok(json!({
        "title": localized("Today's tasks"),
        "detail": detail,
        "symbol": "check_circle",
        "tint": "#ff9f0a",
        "items": items,
        "actions": [{ "id": "new-task", "arguments": {} }],
        "refresh_seconds": 120,
    }))
}
