//! Reading and changing events.

use std::collections::BTreeSet;

use chrono::{DateTime, Days, Duration, NaiveDate, NaiveTime, Utc};
use chrono_tz::Tz;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use yuos_sdk::i18n::localized;

use crate::{
    apps::publish,
    model::{Calendar, Event, Guest, Result, known_id, new_id, reference},
    online::{self, Act},
    repeat,
    store::{Series, Store},
    time::{self, When},
};

/// What a caller asks of an event. An empty text clears that part.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Edit {
    pub id: String,
    /// Which occurrence of a repeating event: when it would have started.
    pub occurrence: Option<String>,
    pub scope: Option<String>,
    pub calendar: Option<String>,
    pub provider: Option<String>,
    pub title: Option<String>,
    pub start: Option<String>,
    pub end: Option<String>,
    pub timezone: Option<String>,
    pub description: Option<String>,
    pub location: Option<String>,
    pub url: Option<String>,
    pub color: Option<String>,
    pub repeat: Option<String>,
    pub reminders: Option<String>,
    pub guests: Option<String>,
    pub email_guests: bool,
    pub response: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Scope {
    This,
    Following,
    All,
}

impl Edit {
    pub fn occurrence(&self) -> Result<Option<When>> {
        self.occurrence.as_deref().filter(|at| !at.is_empty()).map(|at| When::parse(at, time::local())).transpose()
    }

    fn occurrence_of(&self, series: &Series) -> Result<When> {
        Ok(self.occurrence()?.unwrap_or(series.event.start))
    }

    fn scope(&self, repeats: bool) -> Result<Scope> {
        Ok(match self.scope.as_deref().unwrap_or_default() {
            _ if !repeats => Scope::All,
            "this" => Scope::This,
            "following" => Scope::Following,
            "all" => Scope::All,
            _ if self.occurrence()?.is_some() => Scope::This,
            _ => Scope::All,
        })
    }

    /// Changes everything it names on `event`.
    fn apply(&self, event: &mut Event) -> Result<()> {
        let texts = [
            (&self.title, &mut event.title),
            (&self.description, &mut event.description),
            (&self.location, &mut event.location),
            (&self.url, &mut event.url),
            (&self.color, &mut event.color),
        ];
        for (new, old) in texts {
            if let Some(new) = new {
                *old = new.trim().into();
            }
        }
        if let Some(reminders) = &self.reminders {
            event.reminders = minutes(reminders)?;
        }
        if let Some(guests) = &self.guests {
            event.guests = invited(guests, &event.guests);
        }
        self.apply_time(event)?;
        if let Some(rule) = &self.repeat {
            event.repeat = repeat::tidy(rule, event.start, event.zone())?;
        }
        event.updated = time::now();
        Ok(())
    }

    fn apply_time(&self, event: &mut Event) -> Result<()> {
        let zone: Option<Tz> = match self.timezone.as_deref().filter(|name| !name.is_empty()) {
            Some(name) => Some(name.parse().map_err(|_| localized!("{name} isn't a time zone.", name = name))?),
            None => None,
        };
        let clock = zone.unwrap_or_else(time::local);
        let (length, was_day) = (event.length(), event.start.is_day());
        if let Some(zone) = zone {
            event.timezone = zone.name().into();
        }
        if let Some(start) = self.start.as_deref().filter(|start| !start.is_empty()) {
            event.start = When::parse(start, clock)?;
        }
        event.end = match self.end.as_deref().filter(|end| !end.is_empty()) {
            Some(end) => When::parse(end, clock)?,
            None if event.start.is_day() == was_day => event.start.plus(length),
            None if event.start.is_day() => event.start.plus(Duration::days(1)),
            None => event.start.plus(Duration::hours(1)),
        };
        if event.start.is_day() != event.end.is_day() {
            event.start = When::At(event.start.moment());
            event.end = When::At(event.end.moment());
        }
        if event.end.moment() < event.start.moment() {
            return Err(localized("The end must be after the start.").into());
        }
        if event.start.is_day() && event.end == event.start {
            event.end = event.start.plus(Duration::days(1));
        }
        Ok(())
    }
}

/// Reads `10, 60` as minutes.
pub fn minutes(text: &str) -> Result<Vec<i64>> {
    let minutes: BTreeSet<i64> = text
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| part.parse().map_err(|_| localized!("{text} isn't a number of minutes.", text = part)))
        .collect::<Result<_>>()?;
    Ok(minutes.into_iter().collect())
}

/// Reads `Ada <ada@example.com>, bob@example.com`, keeping what is known about each.
fn invited(text: &str, known: &[Guest]) -> Vec<Guest> {
    let mut guests: Vec<Guest> = Vec::new();
    for part in text.split([',', ';', '\n']).map(str::trim).filter(|part| !part.is_empty()) {
        let (name, email) = match part.trim_end_matches('>').rsplit_once('<') {
            Some((name, email)) => (name.trim().trim_matches('"'), email.trim()),
            None => ("", part),
        };
        if guests.iter().any(|guest| guest.email.eq_ignore_ascii_case(email)) {
            continue;
        }
        let known = known.iter().find(|guest| guest.email.eq_ignore_ascii_case(email)).cloned();
        guests.push(known.unwrap_or_else(|| Guest { email: email.into(), name: name.into(), ..Guest::default() }));
    }
    guests
}

pub fn repeats(event: &Event) -> bool {
    !event.repeat.is_empty() || !event.extra.is_empty()
}

/// Whether an online calendar lists each occurrence of its series as an event of its own.
fn listed(event: &Event) -> bool {
    !event.remote_series.is_empty()
}

/// One occurrence of a repeating event.
fn at(event: &Event, start: When) -> Event {
    Event { start, end: start.plus(event.length()), occurrence: Some(start), ..event.clone() }
}

fn occurrence(series: &Series, start: When) -> Event {
    let changed = series.changed.iter().find(|event| event.occurrence == Some(start));
    changed.cloned().unwrap_or_else(|| at(&series.event, start))
}

/// Everything that takes place between two moments, each occurrence on its own, in order.
pub fn between(store: &Store, from: DateTime<Utc>, to: DateTime<Utc>) -> Result<Vec<Event>> {
    let mut found = Vec::new();
    for event in store.events_between(from, to)? {
        if !event.takes_place() {
            continue;
        }
        if event.series.is_empty() && repeats(&event) {
            let changed = store.changed(&event.id)?;
            found.extend(
                repeat::starts(&event, from, to)
                    .into_iter()
                    .filter(|start| !changed.iter().any(|event| event.occurrence == Some(*start)))
                    .map(|start| at(&event, start)),
            );
        } else if event.overlaps(from, to) {
            found.push(event);
        }
    }
    found.sort_by(|a, b| {
        (a.start.moment(), !a.start.is_day(), &a.title).cmp(&(b.start.moment(), !b.start.is_day(), &b.title))
    });
    Ok(found)
}

/// The event itself, or for a repeating one its next occurrence, or its last.
pub fn upcoming(store: &Store, event: Event) -> Result<Event> {
    if !repeats(&event) {
        return Ok(event);
    }
    let series = store.series(&event.id)?;
    let now = time::now();
    let next = repeat::starts(&event, now, now + Duration::days(366 * 5)).into_iter().next();
    let start = next.or_else(|| repeat::starts(&event, event.start.moment(), now).pop());
    Ok(occurrence(&series, start.unwrap_or(event.start)))
}

/// The occurrence of a repeating event that would have started then.
pub fn one(store: &Store, id: &str, start: When) -> Result<Event> {
    let series = store.series(id)?;
    Ok(if repeats(&series.event) { occurrence(&series, start) } else { series.event })
}

/// An event as other Apps, the window and the phone see it.
pub fn view(event: &Event) -> Value {
    let id = if event.series.is_empty() { &event.id } else { &event.series };
    let me = event.guests.iter().find(|guest| guest.me);
    let response = me.map(|me| if me.response.is_empty() { "unanswered" } else { &me.response });
    let status = if event.status == "confirmed" { "" } else { &event.status };
    let parts = [
        ("id", json!(id)),
        ("title", json!(event.title)),
        ("start", json!(event.start)),
        ("end", json!(event.end)),
        ("calendar", json!(event.calendar)),
        ("description", json!(event.description)),
        ("location", json!(event.location)),
        ("url", json!(event.url)),
        ("color", json!(event.color)),
        ("repeat", json!(event.repeat)),
        ("occurrence", json!(event.occurrence)),
        ("series", json!(listed(event))),
        ("timezone", json!(event.timezone)),
        ("reminders", json!(event.reminders)),
        ("guests", json!(event.guests)),
        ("response", json!(response)),
        ("status", json!(status)),
        ("links", json!(event.links)),
        ("join", json!(meeting_link(event))),
        ("object", json!(reference("local-event", id))),
    ];
    let said = |value: &Value| match value {
        Value::Null | Value::Bool(false) => false,
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        _ => true,
    };
    let mut view: Map<String, Value> =
        parts.into_iter().filter(|(_, value)| said(value)).map(|(name, value)| (name.into(), value)).collect();
    view.entry("title").or_insert_with(|| "".into());
    Value::Object(view)
}

/// Where its video call is.
fn meeting_link(event: &Event) -> Option<&str> {
    const HOSTS: [&str; 12] = [
        "meet.google.com",
        "zoom.us",
        "zoom.com",
        "zoom.com.cn",
        "teams.microsoft.com",
        "teams.live.com",
        "webex.com",
        "meeting.tencent.com",
        "voovmeeting.com",
        "vc.feishu.cn",
        "meetings.dingtalk.com",
        "facetime.apple.com",
    ];
    [&event.url, &event.location, &event.description]
        .into_iter()
        .flat_map(|text| text.split(|letter: char| letter.is_whitespace() || "<>\"'()".contains(letter)))
        .find(|word| {
            let host = word.strip_prefix("https://").and_then(|rest| rest.split(['/', '?']).next());
            host.is_some_and(|host| {
                HOSTS.iter().any(|known| host.strip_suffix(known).is_some_and(|rest| rest.is_empty() || rest.ends_with('.')))
            })
        })
}

/// The calendar a new event belongs in.
pub fn home(store: &Store, edit: &Edit) -> Result<Calendar> {
    let calendars: Vec<_> = store.calendars()?.into_iter().filter(|calendar| calendar.writable).collect();
    if let Some(wanted) = edit.calendar.as_deref().filter(|wanted| !wanted.is_empty()) {
        return calendars
            .iter()
            .find(|calendar| calendar.id == wanted)
            .or_else(|| calendars.iter().find(|calendar| calendar.name.eq_ignore_ascii_case(wanted)))
            .cloned()
            .ok_or_else(|| localized!("There is no calendar named {name}.", name = wanted));
    }
    let accounts = store.accounts()?;
    let provider = |calendar: &Calendar| {
        accounts.iter().find(|account| account.id == calendar.account).map_or("local", |account| &account.provider)
    };
    let wanted = edit.provider.as_deref().unwrap_or_default();
    let usual = store.settings()?.calendar;
    calendars
        .iter()
        .filter(|calendar| wanted.is_empty() || provider(calendar) == wanted)
        .min_by_key(|calendar| calendar.id != usual)
        .cloned()
        .ok_or_else(|| localized("There is no calendar to add this to.").into())
}

fn writable(store: &Store, event: &Event) -> Result<Calendar> {
    let calendar = store.calendar(&event.calendar)?;
    if calendar.writable { Ok(calendar) } else { Err(localized("This calendar can only be read.").into()) }
}

/// A new event as it would be, without adding it.
pub fn sketch(store: &Store, edit: &Edit) -> Result<Event> {
    let calendar = home(store, edit)?;
    if edit.start.as_deref().unwrap_or_default().is_empty() {
        return Err(localized("An event needs a start.").into());
    }
    let now = time::now();
    let id = new_id();
    let mut event = Event {
        uid: format!("{id}@yuos"),
        id,
        calendar: calendar.id,
        start: When::At(now),
        end: When::At(now + Duration::hours(1)),
        timezone: time::local().name().into(),
        ..Event::default()
    };
    edit.apply(&mut event)?;
    if edit.reminders.is_none() && !event.start.is_day() {
        event.reminders = store.settings()?.reminders;
    }
    Ok(event)
}

/// The event an edit is about before and after it, without changing it.
pub fn preview(store: &Store, edit: &Edit) -> Result<(Event, Event)> {
    let series = store.series(&edit.id)?;
    writable(store, &series.event)?;
    let before = match edit.occurrence()? {
        Some(start) if repeats(&series.event) => occurrence(&series, start),
        _ => upcoming(store, series.event)?,
    };
    let mut after = before.clone();
    edit.apply(&mut after)?;
    Ok((before, after))
}

pub fn create(store: &Store, edit: &Edit) -> Result<Event> {
    let event = sketch(store, edit)?;
    let calendar = store.calendar(&event.calendar)?;
    let mut series = Series { event, changed: Vec::new() };
    online::push(store, &calendar, &Act::Save, &mut series, edit.email_guests)?;
    store.change(|store| store.put_series(&series))?;
    online::read_back(store, &calendar, &series.event)?;
    publish("calendar.event.created", "local-event", &series.event.id);
    Ok(series.event)
}

pub fn update(store: &Store, edit: &Edit) -> Result<Event> {
    let mut series = store.series(&edit.id)?;
    let calendar = writable(store, &series.event)?;
    let listed = listed(&series.event);
    // How such a series repeats is only known online.
    let edit = &Edit { repeat: edit.repeat.clone().filter(|_| !listed), ..edit.clone() };
    let scope = edit.scope(listed || repeats(&series.event))?;
    if (scope != Scope::All || listed) && edit.calendar.as_ref().is_some_and(|id| !id.is_empty()) && home(store, edit)?.id != calendar.id {
        return Err(localized(if listed {
            "This series can only move to another calendar in Outlook."
        } else {
            "Only the whole series can move to another calendar."
        })
        .into());
    }
    let event = match scope {
        Scope::All if listed => {
            let mut event = series.event.clone();
            edit.apply(&mut event)?;
            online::push_listed(store, &calendar, &Act::Save, &series.event, &event)?;
            event
        }
        Scope::This if !listed => {
            let start = edit.occurrence_of(&series)?;
            let edit = Edit { repeat: None, ..edit.clone() };
            save_occurrence(store, &calendar, &mut series, start, edit.email_guests, |event| edit.apply(event))?
        }
        Scope::Following if edit.occurrence_of(&series)? != series.event.start => {
            save_following(store, &calendar, &mut series, edit)?
        }
        _ => save(store, &calendar, &mut series, edit)?,
    };
    publish("calendar.event.updated", "local-event", &event.id);
    Ok(event)
}

/// Changes one occurrence of a repeating event.
fn save_occurrence(
    store: &Store,
    calendar: &Calendar,
    series: &mut Series,
    start: When,
    email_guests: bool,
    change: impl FnOnce(&mut Event) -> Result<()>,
) -> Result<Event> {
    let mut event = occurrence(series, start);
    if event.series.is_empty() {
        event = Event {
            id: known_id(&series.event.id, &start.to_string()),
            series: series.event.id.clone(),
            repeat: String::new(),
            skipped: Vec::new(),
            extra: Vec::new(),
            remote: String::new(),
            etag: String::new(),
            source: String::new(),
            ..event
        };
    }
    change(&mut event)?;
    series.changed.retain(|changed| changed.occurrence != Some(start));
    series.changed.push(event);
    let index = series.changed.len() - 1;
    online::push(store, calendar, &Act::SaveOccurrence(index), series, email_guests)?;
    store.change(|store| store.put_series(series))?;
    Ok(series.changed.remove(index))
}

/// Changes a repeating event from one occurrence on, which makes two events of it.
fn save_following(store: &Store, calendar: &Calendar, series: &mut Series, edit: &Edit) -> Result<Event> {
    let start = edit.occurrence_of(series)?;
    let (before, after) = repeat::split(&series.event, start);
    let id = new_id();
    let mut event = Event {
        uid: format!("{id}@yuos"),
        id,
        repeat: after,
        occurrence: None,
        remote: String::new(),
        etag: String::new(),
        source: String::new(),
        ..at(&series.event, start)
    };
    event.skipped.retain(|skipped| skipped.moment() >= start.moment());
    event.extra.retain(|extra| extra.moment() >= start.moment());
    edit.apply(&mut event)?;
    if edit.repeat.is_none() {
        event.repeat = repeat::follow(&event.repeat, day(start, &event), day(event.start, &event));
    }
    let mut rest = Series { event, changed: Vec::new() };
    online::push(store, calendar, &Act::Save, &mut rest, edit.email_guests)?;
    cut(series, before, start);
    online::push(store, calendar, &Act::Save, series, false)?;
    store.change(|store| {
        store.put_series(series)?;
        store.put_series(&rest)
    })?;
    Ok(rest.event)
}

/// Ends a series before `start`.
fn cut(series: &mut Series, rule: String, start: When) {
    series.event.repeat = rule;
    series.event.updated = time::now();
    series.changed.retain(|event| event.occurrence.is_some_and(|at| at.moment() < start.moment()));
    series.event.skipped.retain(|at| at.moment() < start.moment());
    series.event.extra.retain(|at| at.moment() < start.moment());
}

/// The day an event's own clock shows.
fn day(at: When, event: &Event) -> NaiveDate {
    at.wall(event.zone()).date()
}

/// Changes an event, with every occurrence it has, and gives back the one that was meant.
fn save(store: &Store, calendar: &Calendar, series: &mut Series, edit: &Edit) -> Result<Event> {
    let old = series.event.clone();
    let shown = if repeats(&old) { occurrence(series, edit.occurrence_of(series)?) } else { old.clone() };
    let mut edited = shown.clone();
    edit.apply(&mut edited)?;
    let zone = old.zone();

    // Moving one occurrence by an hour moves them all by an hour.
    let shift = edited.start.wall(zone) - shown.start.wall(zone);
    let moved = |at: When| edited.start.at_wall(at.wall(zone) + shift, zone);

    let event = &mut series.event;
    Edit { start: None, end: None, ..edit.clone() }.apply(event)?;
    event.start = moved(old.start);
    for at in event.skipped.iter_mut().chain(&mut event.extra) {
        *at = moved(*at);
    }
    // One occurrence may be longer or shorter than the rest.
    let resized = edit.start.is_some() || edit.end.is_some();
    event.end = event.start.plus(if resized { edited.length() } else { old.length() });
    if edit.repeat.is_none() {
        event.repeat = repeat::follow(&event.repeat, day(old.start, &old), event.start.wall(zone).date());
    }
    if event.start != old.start || event.repeat != old.repeat {
        series.changed.clear();
    }

    let target = match edit.calendar.as_deref().filter(|id| !id.is_empty()) {
        Some(_) => home(store, edit)?,
        None => calendar.clone(),
    };
    if target.id == calendar.id {
        online::push(store, calendar, &Act::Save, series, edit.email_guests)?;
    } else {
        for event in std::iter::once(&mut series.event).chain(&mut series.changed) {
            event.calendar = target.id.clone();
            event.remote.clear();
            event.etag.clear();
            event.source.clear();
        }
        online::push(store, &target, &Act::Save, series, false)?;
        for index in 0..series.changed.len() {
            online::push(store, &target, &Act::SaveOccurrence(index), series, false)?;
        }
        online::push(store, calendar, &Act::Remove, &mut store.series(&old.id)?, false)?;
    }
    store.change(|store| store.put_series(series))?;
    online::read_back(store, &target, &series.event)?;
    Ok(match edit.occurrence()? {
        Some(start) if repeats(&series.event) => occurrence(series, moved(start)),
        _ => series.event.clone(),
    })
}

pub fn delete(store: &Store, edit: &Edit) -> Result<()> {
    let mut series = store.series(&edit.id)?;
    let calendar = writable(store, &series.event)?;
    let listed = listed(&series.event);
    match edit.scope(listed || repeats(&series.event))? {
        Scope::All if listed => {
            online::push_listed(store, &calendar, &Act::Remove, &series.event, &series.event)?;
        }
        Scope::This if !listed => {
            let start = edit.occurrence_of(&series)?;
            series.changed.retain(|event| event.occurrence != Some(start));
            series.event.skipped.push(start);
            series.event.updated = time::now();
            online::push(store, &calendar, &Act::Skip(start), &mut series, edit.email_guests)?;
            store.change(|store| store.put_series(&series))?;
        }
        Scope::Following if edit.occurrence_of(&series)? != series.event.start => {
            let start = edit.occurrence_of(&series)?;
            let (before, _) = repeat::split(&series.event, start);
            cut(&mut series, before, start);
            online::push(store, &calendar, &Act::Save, &mut series, edit.email_guests)?;
            store.change(|store| store.put_series(&series))?;
        }
        _ => {
            online::push(store, &calendar, &Act::Remove, &mut series, edit.email_guests)?;
            store.change(|store| store.remove_event(&series.event.id))?;
        }
    }
    publish("calendar.event.deleted", "local-event", &edit.id);
    Ok(())
}

/// Answers an invitation.
pub fn respond(store: &Store, edit: &Edit) -> Result<Event> {
    let response = edit.response.clone().unwrap_or_default();
    let mut series = store.series(&edit.id)?;
    let calendar = store.calendar(&series.event.calendar)?;
    let listed = listed(&series.event);
    if !calendar.account.is_empty() && !series.event.guests.iter().any(|guest| guest.me) {
        return Err(localized("You aren't a guest of this event.").into());
    }
    let answer = |event: &mut Event| match event.guests.iter_mut().find(|guest| guest.me) {
        Some(me) => me.response = response.clone(),
        None => event.status = if response == "tentative" { "tentative" } else { "confirmed" }.into(),
    };
    let act = Act::Respond(response.clone());
    let event = match edit.scope(listed || repeats(&series.event))? {
        Scope::This if !listed => {
            let start = edit.occurrence_of(&series)?;
            save_occurrence(store, &calendar, &mut series, start, true, |event| {
                answer(event);
                Ok(())
            })?
        }
        Scope::All if listed => {
            online::push_listed(store, &calendar, &act, &series.event, &series.event)?;
            answer(&mut series.event);
            series.event
        }
        _ => {
            answer(&mut series.event);
            series.changed.iter_mut().for_each(answer);
            online::push(store, &calendar, &act, &mut series, true)?;
            store.change(|store| store.put_series(&series))?;
            series.event
        }
    };
    publish("calendar.event.responded", "local-event", &edit.id);
    Ok(event)
}

/// Events that hold every word, the latest first.
pub fn search(store: &Store, query: &str, limit: usize) -> Result<Vec<Event>> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let Some(longest) = words.iter().max_by_key(|word| word.len()) else { return Ok(Vec::new()) };
    let mut found = Vec::new();
    for event in store.events_like(longest)? {
        let mut text = format!("{} {} {}", event.title, event.location, event.description);
        for guest in &event.guests {
            text += &format!(" {} {}", guest.name, guest.email);
        }
        let text = text.to_lowercase();
        if event.takes_place() && words.iter().all(|word| text.contains(word)) {
            found.push(if event.series.is_empty() { upcoming(store, event)? } else { event });
            if found.len() == limit {
                break;
            }
        }
    }
    Ok(found)
}

/// Gaps of at least `minutes` between events, within `hours` of each day.
pub fn free(
    store: &Store,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
    minutes: i64,
    hours: (NaiveTime, NaiveTime),
) -> Result<Vec<(DateTime<Utc>, DateTime<Utc>)>> {
    let shown: Vec<String> =
        store.calendars()?.into_iter().filter(|calendar| calendar.visible).map(|calendar| calendar.id).collect();
    let busy: Vec<_> = between(store, from, to)?
        .into_iter()
        .filter(|event| !event.start.is_day() && shown.contains(&event.calendar))
        .filter(|event| !event.declined())
        .map(|event| (event.start.moment(), event.end.moment()))
        .collect();
    let zone = time::local();
    let mut gaps = Vec::new();
    let mut day = from.with_timezone(&zone).date_naive();
    while time::midnight(day) < to && gaps.len() < 200 {
        let mut start = time::moment(day.and_time(hours.0), zone).max(from);
        let end = time::moment(day.and_time(hours.1), zone).min(to);
        for (begins, ends) in busy.iter().filter(|(begins, _)| *begins < end).copied().chain([(end, end)]) {
            if begins - start >= Duration::minutes(minutes) {
                gaps.push((start, begins));
            }
            start = start.max(ends);
        }
        day = day + Days::new(1);
    }
    Ok(gaps)
}
