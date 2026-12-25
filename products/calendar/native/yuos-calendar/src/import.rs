//! Brings in, once, what the first Calendar kept as JSON files.

use std::{collections::HashMap, fs, path::Path};

use chrono::{DateTime, Duration, NaiveDate, NaiveTime, TimeZone, Utc};
use serde_json::Value;

use crate::{
    model::{Calendar, Event, Priority, Result, Task},
    repeat,
    store::Store,
    time::{self, When},
};

/// Every `<folder>/*.json`, without its version wrapper.
fn read(folder: &Path) -> Vec<Value> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    files
        .filter(|file| file.path().extension().is_some_and(|extension| extension == "json"))
        .filter_map(|file| serde_json::from_slice::<Value>(&fs::read(file.path()).ok()?).ok())
        .map(|mut file| file["data"].take())
        .filter(Value::is_object)
        .collect()
}

fn words(value: &Value) -> String {
    value.as_str().unwrap_or_default().into()
}

fn list<'a>(value: &'a Value) -> &'a [Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

/// Reads `[year, day of the year]`.
fn day(value: &Value) -> Option<NaiveDate> {
    NaiveDate::from_yo_opt(value[0].as_i64()? as i32, value[1].as_u64()? as u32)
}

/// Reads `[year, day of the year, hour, minute, second, nanosecond, offset hour, minute, second]`.
fn moment(value: &Value) -> Option<DateTime<Utc>> {
    let part = |index: usize| value[index].as_i64().unwrap_or(0);
    let clock = NaiveTime::from_hms_opt(part(2) as u32, part(3) as u32, part(4) as u32)?;
    let offset = Duration::seconds(part(6) * 3600 + part(7) * 60 + part(8));
    Some(Utc.from_utc_datetime(&(day(value)?.and_time(clock) - offset)))
}

fn when(value: &Value) -> Option<When> {
    if list(value).len() == 2 { day(value).map(When::Day) } else { moment(value).map(When::At) }
}

pub fn earlier_version(store: &Store, folder: &Path) -> Result<()> {
    let calendars = read(&folder.join("calendars"));
    let only = calendars.len() == 1;
    // Mail knows an event it answered for by the id on the receipt.
    let answered: HashMap<String, String> = fs::read(folder.join("invite-imports.json"))
        .ok()
        .and_then(|receipts| serde_json::from_slice::<HashMap<String, Value>>(&receipts).ok())
        .unwrap_or_default()
        .values()
        .map(|receipt| words(&receipt["event_id"]))
        .map(|id| (id.trim_start_matches("evt-invite-").to_owned(), id))
        .collect();
    let known = |id: String| answered.get(&id.replace('-', "")).cloned().unwrap_or(id);
    for calendar in calendars.iter().filter(|calendar| calendar["archived"] != true) {
        let id = words(&calendar["id"]);
        store.put_calendar(&Calendar {
            id: id.clone(),
            name: words(&calendar["name"]),
            color: calendar["color"].as_str().unwrap_or("#4c7dff").into(),
            visible: only || calendar["visible"] != false,
            writable: true,
            ..Calendar::default()
        })?;
        for item in read(&folder.join("events").join(&id)) {
            if item["kind"]["Task"].is_object() {
                store.put_task(&task(&item, &id))?;
            } else if let Some(event) = event(&item, &id, &known) {
                store.put_event(&event)?;
            }
        }
    }
    Ok(())
}

fn event(item: &Value, calendar: &str, known: &impl Fn(String) -> String) -> Option<Event> {
    let time = item["time"].as_object()?.values().next()?;
    let (start, end) = (when(&time["start"])?, when(&time["end"])?);
    let occurrence = when(&item["recurrence_id"]);
    let mut event = Event {
        id: known(words(&item["id"])),
        calendar: calendar.into(),
        title: words(&item["summary"]),
        start,
        end,
        timezone: item["timezone"].as_str().unwrap_or(time::local().name()).into(),
        description: words(&item["description"]),
        location: words(&item["location"]),
        color: words(&item["color"]),
        skipped: list(&item["exdates"]).iter().filter_map(when).collect(),
        extra: list(&item["rdates"]).iter().filter_map(when).collect(),
        series: occurrence.map(|_| known(words(&item["series_id"]))).unwrap_or_default(),
        occurrence,
        reminders: list(&item["reminders"]).iter().filter_map(|reminder| reminder["minutes_before"].as_i64()).collect(),
        updated: moment(&item["updated_at"]).unwrap_or_else(time::now),
        uid: item["ics_uid"].as_str().map_or_else(|| format!("{}@yuos", words(&item["id"])), Into::into),
        ..Event::default()
    };
    event.repeat = repeat::tidy(&words(&item["rrule"]), event.start, event.zone()).unwrap_or_default();
    Some(event)
}

fn task(item: &Value, list_id: &str) -> Task {
    let details = &item["kind"]["Task"];
    let due = moment(&details["due"]);
    let all_day = item["time"]["AllDay"].is_object();
    Task {
        id: words(&item["id"]),
        list: list_id.into(),
        title: words(&item["summary"]),
        notes: words(&item["description"]),
        due: due.map(|due| if all_day { When::Day(due.with_timezone(&time::local()).date_naive()) } else { When::At(due) }),
        minutes: 0,
        priority: match details["priority"].as_i64().unwrap_or(0) {
            1..=4 => Priority::High,
            6..=9 => Priority::Low,
            _ => Priority::Normal,
        },
        favorite: details["favorite"] == true,
        today: details["today"] == true,
        tags: list(&details["tags"]).iter().map(words).collect(),
        parent: words(&details["parent"]),
        reminders: list(&item["reminders"]).iter().filter_map(|reminder| reminder["minutes_before"].as_i64()).collect(),
        links: Vec::new(),
        created: moment(&item["created_at"]).unwrap_or_else(time::now),
        completed: moment(&details["completed_at"]),
        deleted: moment(&details["deleted_at"]),
    }
}
