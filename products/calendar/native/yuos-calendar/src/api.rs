//! Everything Calendar can do, by name. The window, the phone, other Apps and Yu all call these.

use std::{fs, path::Path};

use chrono::{Duration, NaiveTime};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use yuos_sdk::i18n::localized;

use crate::{
    apps, assistant,
    events::{self, Edit},
    ics::{self, Component},
    invitations,
    model::{Calendar, Event, Result, new_id, text},
    online,
    store::{Series, Store},
    tasks,
    time::{self, When},
    widgets,
};

type Tool = fn(&Store, Value) -> Result<Value>;

pub const TOOLS: [(&str, Tool); 33] = [
    ("calendar.lists", lists),
    ("calendar.list", list),
    ("calendar.local_event", local_event),
    ("calendar.search", search),
    ("calendar.free", free),
    ("calendar.create", |store, args| Ok(json!({ "event": events::view(&events::create(store, &read(args)?)?) }))),
    ("calendar.update", |store, args| Ok(json!({ "event": events::view(&events::update(store, &read(args)?)?) }))),
    ("calendar.delete", |store, args| {
        let edit: Edit = read(args)?;
        events::delete(store, &edit)?;
        Ok(json!({ "deleted": edit.id }))
    }),
    ("calendar.respond", |store, args| Ok(json!({ "event": events::view(&events::respond(store, &read(args)?)?) }))),
    ("calendar.import_invite", |store, args| invitations::apply(store, read(args)?)),
    ("calendar.tasks", |store, args| {
        let named: Named = read(args)?;
        let all = store.tasks()?;
        let tasks = tasks::list(store, &named.view)?;
        Ok(json!({ "tasks": tasks.iter().map(|task| tasks::view(task, &all)).collect::<Vec<_>>() }))
    }),
    ("calendar.task", |store, args| task(store, store.task(&read::<Named>(args)?.id)?)),
    ("calendar.task_create", |store, args| task(store, tasks::create(store, &read(args)?)?)),
    ("calendar.task_update", |store, args| task(store, tasks::update(store, &read(args)?)?)),
    ("calendar.task_complete", |store, args| {
        let named: Named = read(args)?;
        task(store, tasks::complete(store, &named.id, named.completed.unwrap_or(true))?)
    }),
    ("calendar.task_delete", |store, args| {
        let named: Named = read(args)?;
        tasks::delete(store, &named.id, named.permanent)?;
        Ok(json!({ "deleted": named.id }))
    }),
    ("calendar.task_restore", |store, args| task(store, tasks::restore(store, &read::<Named>(args)?.id)?)),
    ("calendar.list_save", list_save),
    ("calendar.list_delete", list_delete),
    ("calendar.account_add", |store, args| online::add(store, read(args)?)),
    ("calendar.account_remove", |store, args| {
        let id = read::<Named>(args)?.id;
        online::remove(store, &id)?;
        Ok(json!({ "removed": id }))
    }),
    ("calendar.sync", |store, _| {
        online::sync(store)?;
        Ok(json!({ "accounts": store.accounts()?.iter().map(online::view).collect::<Vec<_>>() }))
    }),
    ("calendar.settings", settings),
    ("calendar.import", import),
    ("calendar.export", export),
    ("calendar.workspaces", |_, _| apps::spaces()),
    ("calendar.workspace_create", |_, args| apps::create_space(&read::<Named>(args)?.name)),
    ("calendar.workspace_set", workspace_set),
    ("calendar.note", |store, args| {
        let edit: Edit = read(args)?;
        apps::note(store, &edit.id, edit.occurrence()?)
    }),
    ("calendar.related", |store, args| apps::related(store, &read::<Named>(args)?.id)),
    ("calendar.ask", |_, args| Ok(assistant::ask(read(args)?))),
    ("calendar.widget_agenda", |store, _| widgets::agenda(store)),
    ("calendar.widget_tasks", |store, _| widgets::open_tasks(store)),
];

#[derive(Default, Deserialize)]
#[serde(default)]
struct Named {
    id: String,
    name: String,
    view: String,
    completed: Option<bool>,
    permanent: bool,
}

fn read<T: DeserializeOwned>(args: Value) -> Result<T> {
    serde_json::from_value(args).map_err(text)
}

pub fn call(name: &str, args: Value) -> Result<Value> {
    let (_, tool) = TOOLS.iter().find(|(tool, _)| *tool == name).ok_or("There is no such tool.")?;
    tool(&Store::open()?, args)
}

/// A setting of the system clock, which Calendar follows.
fn clock_setting(name: &str) -> Option<Value> {
    let home = yuos_sdk::gui::owner_home().or_else(std::env::home_dir)?;
    let file = home.join(".config/cosmic/com.yuos.AppletTime/v1").join(name);
    serde_json::from_str(fs::read_to_string(file).ok()?.trim()).ok()
}

fn lists(store: &Store, args: Value) -> Result<Value> {
    let version = store.version()?;
    if args["version"].as_i64() == Some(version) {
        return Ok(json!({ "version": version, "unchanged": true }));
    }
    let accounts = store.accounts()?;
    let settings = store.settings()?;
    let calendars = store.calendars()?;
    let writable = |calendar: &&Calendar| calendar.writable;
    let usual = calendars.iter().filter(writable).min_by_key(|calendar| calendar.id != settings.calendar);
    let lists: Vec<_> = calendars
        .iter()
        .map(|calendar| {
            let account = accounts.iter().find(|account| account.id == calendar.account);
            json!({
                "id": calendar.id,
                "name": calendar.name,
                "color": calendar.color,
                "visible": calendar.visible,
                "writable": calendar.writable,
                "account": calendar.account,
                "provider": account.map_or("local", |account| &account.provider),
            })
        })
        .collect();
    Ok(json!({
        "version": version,
        "lists": lists,
        "accounts": accounts.iter().map(online::view).collect::<Vec<_>>(),
        "sign_in": online::signing_in(store)?,
        "settings": {
            "calendar": usual.map(|calendar| &calendar.id),
            "reminders": settings.reminders,
            // 0 is Monday.
            "week_start": clock_setting("first_day_of_week").and_then(|day| day.as_u64()).unwrap_or(6),
            "clock_24": clock_setting("military_time").is_some_and(|on| on == true),
            "timezone": time::local().name(),
        },
    }))
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Range {
    from: Option<String>,
    to: Option<String>,
    calendar: Option<String>,
    provider: Option<String>,
    ids: String,
    query: String,
    limit: Option<usize>,
    minutes: Option<i64>,
    day_start: Option<String>,
    day_end: Option<String>,
}

impl Range {
    fn read(&self, days: i64) -> Result<(chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>)> {
        let at = |text: &Option<String>| {
            text.as_deref().filter(|at| !at.is_empty()).map(|at| When::parse(at, time::local())).transpose()
        };
        let from = at(&self.from)?.map_or_else(|| time::midnight(time::today()), When::moment);
        // A date as the end counts in full.
        let to = at(&self.to)?.map(|to| if to.is_day() { to.plus(Duration::days(1)) } else { to });
        Ok((from, to.map_or(from + Duration::days(days), When::moment)))
    }
}

fn list(store: &Store, args: Value) -> Result<Value> {
    let range: Range = read(args)?;
    if !range.ids.is_empty() {
        let kept = range.ids.split(',').filter_map(|id| store.event(id.trim()).ok());
        let events = kept.map(|event| events::upcoming(store, event)).collect::<Result<Vec<_>>>()?;
        return Ok(json!({ "events": events.iter().map(events::view).collect::<Vec<_>>() }));
    }
    let (from, to) = range.read(30)?;
    let accounts = store.accounts()?;
    let provider = |calendar: &Calendar| {
        accounts.iter().find(|account| account.id == calendar.account).map_or("local", |account| &account.provider)
    };
    let wanted = |value: &Option<String>, given: &str| value.as_deref().is_none_or(|value| value.is_empty() || value == given);
    let calendars: Vec<_> = store
        .calendars()?
        .into_iter()
        .filter(|calendar| wanted(&range.provider, provider(calendar)))
        .filter(|calendar| wanted(&range.calendar, &calendar.id) || wanted(&range.calendar, &calendar.name))
        .map(|calendar| calendar.id)
        .collect();
    let events = events::between(store, from, to)?;
    let events = events.iter().filter(|event| calendars.contains(&event.calendar)).map(events::view);
    Ok(json!({ "events": events.collect::<Vec<_>>() }))
}

fn local_event(store: &Store, args: Value) -> Result<Value> {
    let edit: Edit = read(args)?;
    let event = match edit.occurrence()? {
        Some(start) => events::one(store, &edit.id, start)?,
        None => events::upcoming(store, store.event(&edit.id)?)?,
    };
    Ok(json!({ "event": events::view(&event) }))
}

fn search(store: &Store, args: Value) -> Result<Value> {
    let range: Range = read(args)?;
    let limit = range.limit.unwrap_or(50);
    let events = events::search(store, &range.query, limit)?;
    let all = store.tasks()?;
    let words = range.query.to_lowercase();
    let tasks = tasks::list(store, "all")?.into_iter().filter(|task| {
        let text = format!("{} {} {}", task.title, task.notes, task.tags.join(" ")).to_lowercase();
        words.split_whitespace().all(|word| text.contains(word))
    });
    Ok(json!({
        "events": events.iter().map(events::view).collect::<Vec<_>>(),
        "tasks": tasks.take(limit).map(|task| tasks::view(&task, &all)).collect::<Vec<_>>(),
    }))
}

fn free(store: &Store, args: Value) -> Result<Value> {
    let range: Range = read(args)?;
    let (from, to) = range.read(7)?;
    let hour = |text: &Option<String>, usual| match text.as_deref().filter(|text| !text.is_empty()) {
        Some(text) => NaiveTime::parse_from_str(text, "%H:%M").map_err(|_| localized!("{text} isn't a time.", text = text)),
        None => Ok(NaiveTime::from_hms_opt(usual, 0, 0).unwrap_or_default()),
    };
    let hours = (hour(&range.day_start, 9)?, hour(&range.day_end, 18)?);
    let gaps = events::free(store, from, to, range.minutes.unwrap_or(30), hours)?;
    let gaps = gaps.into_iter().map(|(start, end)| json!({ "start": time::stamp(start), "end": time::stamp(end) }));
    Ok(json!({ "free": gaps.collect::<Vec<_>>() }))
}

fn task(store: &Store, task: crate::model::Task) -> Result<Value> {
    Ok(json!({ "task": tasks::view(&task, &store.tasks()?) }))
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ListEdit {
    id: String,
    name: Option<String>,
    color: Option<String>,
    visible: Option<bool>,
}

fn list_save(store: &Store, args: Value) -> Result<Value> {
    let edit: ListEdit = read(args)?;
    let mut calendar = if edit.id.is_empty() {
        Calendar { id: new_id(), color: "#4c7dff".into(), visible: true, writable: true, ..Calendar::default() }
    } else {
        store.calendar(&edit.id)?
    };
    if let Some(name) = edit.name {
        calendar.name = name.trim().into();
    }
    calendar.color = edit.color.unwrap_or(calendar.color);
    calendar.visible = edit.visible.unwrap_or(calendar.visible);
    if calendar.name.is_empty() {
        return Err(localized("A calendar needs a name.").into());
    }
    store.change(|store| store.put_calendar(&calendar))?;
    Ok(json!({ "list": calendar }))
}

fn list_delete(store: &Store, args: Value) -> Result<Value> {
    let calendar = store.calendar(&read::<Named>(args)?.id)?;
    if !calendar.account.is_empty() {
        return Err(localized("Remove its account to take away an online calendar.").into());
    }
    if store.calendars()?.iter().filter(|other| other.account.is_empty()).count() == 1 {
        return Err(localized("Calendar needs at least one calendar on this computer.").into());
    }
    store.change(|store| store.remove_calendar(&calendar.id))?;
    Ok(json!({ "deleted": calendar.id }))
}

fn settings(store: &Store, args: Value) -> Result<Value> {
    let mut settings = store.settings()?;
    if let Some(calendar) = args["calendar"].as_str() {
        settings.calendar = store.calendar(calendar)?.id;
    }
    if let Some(reminders) = args["reminders"].as_str() {
        settings.reminders = events::minutes(reminders)?;
    }
    store.change(|store| store.set_state("settings", &settings))?;
    Ok(json!({ "settings": settings }))
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct FileArgs {
    path: String,
    ics: String,
    calendar: String,
    /// Only says what is in the file.
    look: bool,
}

/// Adds what is in a calendar file. An event that was added before is brought up to date instead.
fn import(store: &Store, args: Value) -> Result<Value> {
    let args: FileArgs = read(args)?;
    let source = match args.path.as_str() {
        "" => args.ics,
        path => String::from_utf8_lossy(&fs::read(path).map_err(text)?).into_owned(),
    };
    let found = ics::read_all(&Component::parse(&source)?, "");
    if args.look {
        return Ok(json!({ "events": found.iter().map(|series| events::view(&series.event)).collect::<Vec<_>>() }));
    }
    let home = Edit { calendar: Some(args.calendar), provider: Some("local".into()), ..Edit::default() };
    let calendar = events::home(store, &home)?;
    if !calendar.account.is_empty() {
        return Err(localized("Files can be added to calendars on this computer.").into());
    }
    let mut known = store.calendar_events(&calendar.id)?;
    known.retain(|event| event.series.is_empty());
    let mut added = Vec::new();
    store.change(|store| {
        for Series { event, changed } in found {
            let old = known.iter().find(|old| old.uid == event.uid && !event.uid.is_empty());
            let id = old.map_or_else(new_id, |old| old.id.clone());
            let own = |event: Event| Event { calendar: calendar.id.clone(), source: String::new(), ..event };
            let changed = changed.into_iter().map(|one| Event { id: new_id(), series: id.clone(), ..own(one) });
            let series = Series { event: Event { id: id.clone(), ..own(event) }, changed: changed.collect() };
            store.put_series(&series)?;
            added.push(series.event);
        }
        Ok(())
    })?;
    Ok(json!({ "events": added.iter().map(events::view).collect::<Vec<_>>() }))
}

fn export(store: &Store, args: Value) -> Result<Value> {
    let args: FileArgs = read(args)?;
    let calendar = store.calendar(&args.calendar)?;
    let events = store.calendar_events(&calendar.id)?.into_iter().filter(|event| event.series.is_empty());
    let series = events
        .map(|event| Ok(Series { changed: store.changed(&event.id)?, event }))
        .collect::<Result<Vec<_>>>()?;
    fs::write(Path::new(&args.path), ics::write_all(&calendar.name, &series)).map_err(text)?;
    Ok(json!({ "path": args.path, "events": series.len() }))
}

#[derive(Deserialize)]
struct SpaceArgs {
    id: String,
    workspace: String,
    #[serde(default)]
    task: bool,
    linked: Option<bool>,
}

fn workspace_set(store: &Store, args: Value) -> Result<Value> {
    let args: SpaceArgs = read(args)?;
    let kind = if args.task {
        store.task(&args.id)?;
        "task"
    } else {
        store.event(&args.id)?;
        "local-event"
    };
    apps::set_space(&args.id, kind, &args.workspace, args.linked.unwrap_or(true))
}
