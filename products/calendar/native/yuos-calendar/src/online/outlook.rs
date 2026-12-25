//! Outlook, through Microsoft Graph. It lists every occurrence of a series, so each is kept as an event of its own.

use std::collections::HashMap;

use chrono::{DateTime, Datelike, Duration, NaiveDateTime, Utc, Weekday};
use serde_json::{Value, json};
use yuos_sdk::i18n::localized;

use super::{Act, Found, Pulled, Reply, accepted, api, difference, segment, service};
use crate::{
    model::{Account, Calendar, Event, Guest, Result},
    repeat,
    store::{Series, Store},
    time::{self, When},
};

/// Text bodies and UTC times, whatever the mailbox is set to.
const PREFER: (&str, &str) =
    ("Prefer", "outlook.timezone=\"UTC\", outlook.body-content-type=\"text\", odata.maxpagesize=200");
const DAYS: [(&str, &str); 7] = [
    ("MO", "monday"),
    ("TU", "tuesday"),
    ("WE", "wednesday"),
    ("TH", "thursday"),
    ("FR", "friday"),
    ("SA", "saturday"),
    ("SU", "sunday"),
];

fn base() -> String {
    service("MICROSOFT", "https://graph.microsoft.com/v1.0")
}

fn request(method: &str, url: &str, body: Option<&Value>) -> Result<Reply> {
    api("outlook", method, url, &[PREFER], body)
}

fn event_url(id: &str) -> String {
    format!("{}/me/events/{}", base(), segment(id))
}

fn words(value: &Value) -> String {
    value.as_str().unwrap_or_default().into()
}

fn list() -> Result<Vec<Value>> {
    let reply = accepted(request("GET", &format!("{}/me/calendars?$top=100", base()), None)?)?.json()?;
    Ok(reply["value"].as_array().cloned().unwrap_or_default())
}

/// The address of the owner.
pub fn owner() -> Result<String> {
    let calendars = list()?;
    let main = calendars.iter().find(|calendar| calendar["isDefaultCalendar"] == true).or(calendars.first());
    Ok(main.and_then(|main| main["owner"]["address"].as_str()).unwrap_or("Outlook").into())
}

pub fn calendars() -> Result<Vec<Found>> {
    let found = list()?.into_iter().map(|calendar| Found {
        remote: words(&calendar["id"]),
        name: words(&calendar["name"]),
        color: words(&calendar["hexColor"]),
        writable: calendar["canEdit"] != false,
        hidden: false,
    });
    Ok(found.collect())
}

/// The token is the day the window was opened and where to go on. It opens anew each month, to move along.
pub fn pull(store: &Store, calendar: &Calendar, account: &Account) -> Result<Pulled> {
    let opened = calendar.token.split_once(' ').filter(|(opened, _)| {
        opened.parse().is_ok_and(|opened: DateTime<Utc>| time::now() - opened < Duration::days(30))
    });
    let window = || {
        let edge = |days| time::stamp(time::now() + Duration::days(days));
        format!(
            "{}/me/calendars/{}/calendarView/delta?startDateTime={}&endDateTime={}",
            base(),
            segment(&calendar.remote),
            edge(-366),
            edge(2 * 366)
        )
    };
    let mut whole = opened.is_none();
    let mut since = opened.map_or_else(|| time::stamp(time::now()), |(since, _)| since.into());
    let mut url = opened.map_or_else(window, |(_, link)| link.into());
    let mut items = Vec::new();
    let next = loop {
        let reply = request("GET", &url, None)?;
        if reply.status == 410 && !whole {
            // Too long ago to say what changed.
            (whole, since, url) = (true, time::stamp(time::now()), window());
            items.clear();
            continue;
        }
        let mut reply = accepted(reply)?.json()?;
        if let Value::Array(more) = reply["value"].take() {
            items.extend(more);
        }
        match reply["@odata.nextLink"].as_str() {
            Some(next) => url = next.into(),
            None => break words(&reply["@odata.deltaLink"]),
        }
    };

    let mut pulled = Pulled { token: format!("{since} {next}"), whole, ..Pulled::default() };
    let mut masters: HashMap<String, Event> = HashMap::new();
    for item in items.iter().filter(|item| item["type"] == "seriesMaster") {
        if let Some(event) = read(item, account) {
            masters.insert(event.remote.clone(), Event { status: "series".into(), ..event });
        }
    }
    for item in &items {
        let id = words(&item["id"]);
        if item["@removed"].is_object() || item["isCancelled"] == true {
            pulled.gone.push(id);
            continue;
        }
        let series = words(&item["seriesMasterId"]);
        let event = if item["type"] == "occurrence" && item["subject"].is_null() {
            // An ordinary occurrence only says when it is; the rest is as in its series.
            let master = match masters.get(&series) {
                Some(master) => Some(master.clone()),
                None => store.find_remote(&calendar.id, &series)?,
            };
            master.zip(read_times(item)).map(|(master, (start, end))| Event {
                remote: id,
                start,
                end,
                status: "confirmed".into(),
                ..master
            })
        } else {
            read(item, account)
        };
        if let Some(event) = event.filter(|_| item["type"] != "seriesMaster") {
            pulled.series.push(Series { event: Event { remote_series: series, ..event }, changed: Vec::new() });
        }
    }
    pulled.series.extend(masters.into_values().map(|event| Series { event, changed: Vec::new() }));
    Ok(pulled)
}

fn read_times(item: &Value) -> Option<(When, When)> {
    let read = |value: &Value| {
        let wall = NaiveDateTime::parse_from_str(value["dateTime"].as_str()?, "%Y-%m-%dT%H:%M:%S%.f").ok()?;
        Some(if item["isAllDay"] == true { When::Day(wall.date()) } else { When::At(wall.and_utc()) })
    };
    Some((read(&item["start"])?, read(&item["end"])?))
}

fn read(item: &Value, account: &Account) -> Option<Event> {
    let (start, end) = read_times(item)?;
    let organizer = &item["organizer"]["emailAddress"];
    let response = |value: &Value| match value.as_str() {
        Some("organizer" | "accepted") => "accepted",
        Some("tentativelyAccepted") => "tentative",
        Some("declined") => "declined",
        _ => "",
    };
    let mut guests: Vec<Guest> = item["attendees"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|guest| guest["type"] != "resource")
        .map(|guest| Guest {
            email: words(&guest["emailAddress"]["address"]),
            name: words(&guest["emailAddress"]["name"]),
            response: response(&guest["status"]["response"]).into(),
            organizer: guest["emailAddress"]["address"] == organizer["address"],
            me: guest["emailAddress"]["address"].as_str().is_some_and(|email| email.eq_ignore_ascii_case(&account.name)),
        })
        .collect();
    if !guests.is_empty() && !guests.iter().any(|guest| guest.organizer) {
        guests.insert(
            0,
            Guest {
                email: words(&organizer["address"]),
                name: words(&organizer["name"]),
                response: "accepted".into(),
                organizer: true,
                me: item["isOrganizer"] == true,
            },
        );
    }
    if let Some(me) = guests.iter_mut().find(|guest| guest.me && !guest.organizer) {
        me.response = response(&item["responseStatus"]["response"]).into();
    }
    Some(Event {
        title: words(&item["subject"]),
        start,
        end,
        timezone: time::local().name().into(),
        description: words(&item["body"]["content"]).trim().into(),
        location: words(&item["location"]["displayName"]),
        url: words(&item["onlineMeeting"]["joinUrl"]),
        reminders: item["reminderMinutesBeforeStart"].as_i64().filter(|_| item["isReminderOn"] == true).into_iter().collect(),
        guests,
        status: if item["showAs"] == "tentative" { "tentative" } else { "confirmed" }.into(),
        updated: item["lastModifiedDateTime"]
            .as_str()
            .and_then(|at| When::parse(at, time::local()).ok())
            .map_or_else(time::now, When::moment),
        uid: words(&item["iCalUId"]),
        remote: words(&item["id"]),
        etag: words(&item["@odata.etag"]),
        ..Event::default()
    })
}

fn write(event: &Event) -> Value {
    let zone = event.zone();
    let at = |at: When| {
        json!({ "dateTime": at.wall(zone).format("%Y-%m-%dT%H:%M:%S").to_string(), "timeZone": zone.name() })
    };
    // Outlook has no place for a link, other than the text.
    let mut body = event.description.clone();
    if !event.url.is_empty() && !body.contains(&event.url) {
        body = format!("{body}\n\n{}", event.url).trim().into();
    }
    json!({
        "subject": event.title,
        "body": { "contentType": "text", "content": body },
        "location": { "displayName": event.location },
        "isAllDay": event.start.is_day(),
        "start": at(event.start),
        "end": at(event.end),
        "isReminderOn": !event.reminders.is_empty(),
        "reminderMinutesBeforeStart": event.reminders.first().copied().unwrap_or(15).max(0),
        "attendees": event.guests.iter().filter(|guest| !guest.organizer).map(|guest| json!({
            "emailAddress": { "address": guest.email, "name": guest.name },
            "type": "required",
        })).collect::<Vec<_>>(),
        "recurrence": recurrence(event),
    })
}

fn day_name(day: Weekday) -> &'static str {
    DAYS[day.num_days_from_monday() as usize].1
}

/// An RRULE the way Outlook writes it.
fn recurrence(event: &Event) -> Value {
    if event.repeat.is_empty() {
        return Value::Null;
    }
    let part = |name: &str| repeat::part(&event.repeat, name).unwrap_or_default();
    let first = event.start.wall(event.zone()).date();
    let named = part("BYDAY");
    let days: Vec<_> = named
        .split(',')
        .filter_map(|day| DAYS.iter().find(|(short, _)| day.ends_with(short)).map(|(_, name)| *name))
        .collect();
    let nth = part("BYSETPOS").parse().unwrap_or_else(|_| {
        named.trim_end_matches(|letter: char| letter.is_ascii_alphabetic()).parse::<i64>().unwrap_or(1)
    });
    let index = ["last", "first", "second", "third", "fourth"][nth.clamp(0, 4) as usize * usize::from(nth > 0)];
    let month_day = part("BYMONTHDAY").parse().unwrap_or(first.day());
    let month = part("BYMONTH").parse().unwrap_or(first.month());
    let interval: u32 = part("INTERVAL").parse().unwrap_or(1);
    let pattern = match (part("FREQ").as_str(), days.is_empty()) {
        ("WEEKLY", empty) => {
            let days = if empty { vec![day_name(first.weekday())] } else { days };
            json!({ "type": "weekly", "interval": interval, "daysOfWeek": days, "firstDayOfWeek": "sunday" })
        }
        ("MONTHLY", true) => json!({ "type": "absoluteMonthly", "interval": interval, "dayOfMonth": month_day }),
        ("MONTHLY", false) => {
            json!({ "type": "relativeMonthly", "interval": interval, "daysOfWeek": days, "index": index })
        }
        ("YEARLY", true) => {
            json!({ "type": "absoluteYearly", "interval": interval, "dayOfMonth": month_day, "month": month })
        }
        ("YEARLY", false) => json!({
            "type": "relativeYearly", "interval": interval, "daysOfWeek": days, "index": index, "month": month,
        }),
        _ => json!({ "type": "daily", "interval": interval }),
    };
    let range = if let Ok(count) = part("COUNT").parse::<u32>() {
        json!({ "type": "numbered", "startDate": first, "numberOfOccurrences": count })
    } else if let Some(end) = repeat::until(&event.repeat, event.zone()) {
        json!({ "type": "endDate", "startDate": first, "endDate": end.date() })
    } else {
        json!({ "type": "noEnd", "startDate": first })
    };
    json!({ "pattern": pattern, "range": range })
}

pub fn push(store: &Store, calendar: &Calendar, act: &Act, series: &mut Series) -> Result<()> {
    match act {
        Act::Save if series.event.remote.is_empty() => {
            let url = format!("{}/me/calendars/{}/events", base(), segment(&calendar.remote));
            let reply = accepted(request("POST", &url, Some(&write(&series.event)))?)?.json()?;
            series.event.remote = words(&reply["id"]);
            series.event.uid = words(&reply["iCalUId"]);
        }
        Act::Save => {
            let old = store.find_event(&series.event.id)?.map(|old| write(&old)).unwrap_or_default();
            let body = difference(&old, write(&series.event));
            accepted(request("PATCH", &event_url(&series.event.remote), Some(&body))?)?;
        }
        Act::Remove => remove(&series.event.remote)?,
        Act::Respond(response) => respond(&series.event.remote, response)?,
        // Outlook gives each occurrence as an event of its own, once it has been read back.
        Act::SaveOccurrence(_) | Act::Skip(_) => return Err(localized("Outlook is still adding this event.").into()),
    }
    Ok(())
}

fn remove(id: &str) -> Result<()> {
    let reply = request("DELETE", &event_url(id), None)?;
    // It may be gone already.
    if reply.status == 404 { Ok(()) } else { accepted(reply).map(|_| ()) }
}

fn respond(id: &str, response: &str) -> Result<()> {
    let action = match response {
        "accepted" => "accept",
        "tentative" => "tentativelyAccept",
        _ => "decline",
    };
    let url = format!("{}/{action}", event_url(id));
    accepted(request("POST", &url, Some(&json!({ "sendResponse": true })))?).map(|_| ())
}

/// Changes a series given one of its occurrences before and after.
pub fn push_series(act: &Act, old: &Event, new: &Event) -> Result<()> {
    let id = &old.remote_series;
    match act {
        Act::Remove => return remove(id),
        Act::Respond(response) => return respond(id, response),
        _ => {}
    }
    let mut body = difference(&write(old), write(new));
    let zone = new.zone();
    if (old.start, old.end) != (new.start, new.end) {
        let prefer = format!("outlook.timezone=\"{}\"", zone.name());
        let reply = api("outlook", "GET", &event_url(id), &[("Prefer", &prefer)], None)?;
        let master = accepted(reply)?.json()?;
        let begin = NaiveDateTime::parse_from_str(
            master["start"]["dateTime"].as_str().unwrap_or_default(),
            "%Y-%m-%dT%H:%M:%S%.f",
        )
        .map_err(|_| localized("That event no longer exists."))?;
        let moved = begin + (new.start.wall(zone) - old.start.wall(zone));
        let ends = moved + new.length();
        let at = |at: NaiveDateTime| {
            json!({ "dateTime": at.format("%Y-%m-%dT%H:%M:%S").to_string(), "timeZone": zone.name() })
        };
        (body["start"], body["end"]) = (at(moved), at(ends));
        if moved.date() != begin.date() {
            let mut recurrence = master["recurrence"].clone();
            recurrence["range"]["startDate"] = json!(moved.date());
            let pattern = &mut recurrence["pattern"];
            if let Value::Array(days) = &mut pattern["daysOfWeek"] {
                for day in days.iter_mut().filter(|day| **day == day_name(begin.weekday())) {
                    *day = day_name(moved.weekday()).into();
                }
            }
            if pattern["dayOfMonth"].as_u64().is_some_and(|day| day > 0) {
                pattern["dayOfMonth"] = json!(moved.day());
            }
            body["recurrence"] = recurrence;
        }
    }
    accepted(request("PATCH", &event_url(id), Some(&body))?).map(|_| ())
}
