//! Google Calendar. Series are synced as series, with their changed occurrences beside them.

use chrono::Duration;
use serde_json::{Value, json};
use url::Url;

use super::{Act, Found, Pulled, Reply, accepted, api, difference, segment, service};
use crate::{
    events::repeats,
    ics,
    model::{Calendar, Event, Guest, Result, text},
    store::{Series, Store},
    time::{self, When},
};

/// Google's own event colours, as the palette shows them.
const COLORS: [(&str, &str); 11] = [
    ("1", "#8b8df2"),
    ("2", "#30a46c"),
    ("3", "#a855f7"),
    ("4", "#f26d78"),
    ("5", "#f5a623"),
    ("6", "#f76b15"),
    ("7", "#0091ff"),
    ("8", "#8b8d98"),
    ("9", "#4c7dff"),
    ("10", "#12a594"),
    ("11", "#e5484d"),
];

fn base() -> String {
    service("GOOGLE", "https://www.googleapis.com/calendar/v3")
}

fn request(method: &str, url: &str, body: Option<&Value>) -> Result<Reply> {
    api("google", method, url, &[], body)
}

fn events_url(calendar: &Calendar) -> String {
    format!("{}/calendars/{}/events", base(), segment(&calendar.remote))
}

/// The address of the owner, which is also what their main calendar is called.
pub fn owner() -> Result<String> {
    let reply = accepted(request("GET", &format!("{}/calendars/primary/events?maxResults=1", base()), None)?)?;
    Ok(reply.json()?["summary"].as_str().unwrap_or("Google").into())
}

pub fn calendars() -> Result<Vec<Found>> {
    let reply = request("GET", &format!("{}/users/me/calendarList?maxResults=250", base()), None)?;
    // The sign-in may only cover events, and then the main calendar is what can be read.
    if reply.status == 403 {
        return Ok(vec![Found { remote: "primary".into(), name: owner()?, writable: true, ..Found::default() }]);
    }
    let list = accepted(reply)?.json()?;
    let calendars = list["items"].as_array().cloned().unwrap_or_default();
    Ok(calendars
        .iter()
        .map(|calendar| Found {
            remote: words(&calendar["id"]),
            name: calendar["summaryOverride"].as_str().unwrap_or(calendar["summary"].as_str().unwrap_or("")).into(),
            color: words(&calendar["backgroundColor"]),
            writable: matches!(calendar["accessRole"].as_str(), Some("owner" | "writer")),
            hidden: calendar["selected"] != true,
        })
        .collect())
}

fn words(value: &Value) -> String {
    value.as_str().unwrap_or_default().into()
}

pub fn pull(store: &Store, calendar: &Calendar) -> Result<Pulled> {
    let mut token = calendar.token.clone();
    let mut page = String::new();
    let mut items: Vec<Value> = Vec::new();
    let (next, reminders) = loop {
        let mut url = Url::parse(&events_url(calendar)).map_err(text)?;
        url.query_pairs_mut().append_pair("maxResults", "2500");
        if token.is_empty() {
            let since = time::stamp(time::now() - Duration::days(2 * 366));
            url.query_pairs_mut().append_pair("timeMin", &since);
        } else {
            url.query_pairs_mut().append_pair("syncToken", &token);
        }
        if !page.is_empty() {
            url.query_pairs_mut().append_pair("pageToken", &page);
        }
        let reply = request("GET", url.as_str(), None)?;
        if reply.status == 410 && !token.is_empty() {
            // Too long ago to say what changed.
            (token, page) = (String::new(), String::new());
            items.clear();
            continue;
        }
        let mut reply = accepted(reply)?.json()?;
        if let Value::Array(more) = reply["items"].take() {
            items.extend(more);
        }
        match reply["nextPageToken"].as_str() {
            Some(next) => page = next.into(),
            None => break (words(&reply["nextSyncToken"]), reply["defaultReminders"].take()),
        }
    };

    let mut pulled = Pulled { token: next, whole: token.is_empty(), ..Pulled::default() };
    let (changed, own): (Vec<_>, Vec<_>) = items
        .iter()
        .filter(|item| item["eventType"] != "workingLocation")
        .partition(|item| item["recurringEventId"].is_string());
    for item in own {
        if item["status"] == "cancelled" {
            pulled.gone.push(words(&item["id"]));
        } else if let Some(event) = read(item, &reminders) {
            let mut series = Series { event, changed: Vec::new() };
            // What was changed about single occurrences isn't said again.
            if let Some(old) = store.find_remote(&calendar.id, &series.event.remote)? {
                if (old.start, &old.repeat) == (series.event.start, &series.event.repeat) {
                    series.event.skipped = old.skipped;
                    series.changed = store.changed(&old.id)?;
                }
            }
            pulled.series.push(series);
        }
    }
    for item in changed {
        let master = words(&item["recurringEventId"]);
        let place = match pulled.series.iter().position(|series| series.event.remote == master) {
            Some(place) => place,
            None => match store.find_remote(&calendar.id, &master)? {
                Some(event) => {
                    pulled.series.push(store.series(&event.id)?);
                    pulled.series.len() - 1
                }
                None => {
                    // The owner was only invited to this one of a series.
                    if item["status"] == "cancelled" {
                        pulled.gone.push(words(&item["id"]));
                    } else if let Some(event) = read(item, &reminders) {
                        pulled.series.push(Series { event, changed: Vec::new() });
                    }
                    continue;
                }
            },
        };
        let series = &mut pulled.series[place];
        let Some(occurrence) = read_time(&item["originalStartTime"]) else { continue };
        series.changed.retain(|event| event.occurrence != Some(occurrence));
        series.event.skipped.retain(|skipped| *skipped != occurrence);
        if item["status"] == "cancelled" {
            series.event.skipped.push(occurrence);
        } else if let Some(event) = read(item, &reminders) {
            series.changed.push(Event { occurrence: Some(occurrence), ..event });
        }
    }
    Ok(pulled)
}

fn read_time(value: &Value) -> Option<When> {
    When::parse(value["date"].as_str().or(value["dateTime"].as_str())?, time::local()).ok()
}

fn read(item: &Value, usual: &Value) -> Option<Event> {
    let rules: Vec<_> = item["recurrence"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let (repeat, skipped, extra) = ics::read_rules(&rules);
    let reminders = if item["reminders"]["useDefault"] == true { usual } else { &item["reminders"]["overrides"] };
    let video = item["conferenceData"]["entryPoints"].as_array().into_iter().flatten();
    let video = video.filter(|point| point["entryPointType"] == "video").find_map(|point| point["uri"].as_str());
    let organizer = item["organizer"]["email"].as_str().unwrap_or_default();
    let guests = item["attendees"].as_array().into_iter().flatten().filter(|guest| guest["resource"] != true);
    Some(Event {
        title: words(&item["summary"]),
        start: read_time(&item["start"])?,
        end: read_time(&item["end"])?,
        timezone: words(&item["start"]["timeZone"]),
        description: plain(item["description"].as_str().unwrap_or_default()),
        location: words(&item["location"]),
        url: video.or(item["hangoutLink"].as_str()).or(item["source"]["url"].as_str()).unwrap_or_default().into(),
        color: COLORS
            .iter()
            .find(|(id, _)| item["colorId"] == *id)
            .map(|(_, color)| (*color).into())
            .unwrap_or_default(),
        repeat,
        skipped,
        extra,
        reminders: reminders.as_array().into_iter().flatten().filter_map(|one| one["minutes"].as_i64()).collect(),
        guests: guests
            .map(|guest| Guest {
                email: words(&guest["email"]),
                name: words(&guest["displayName"]),
                response: match guest["responseStatus"].as_str() {
                    Some("needsAction") | None => "",
                    Some(response) => response,
                }
                .into(),
                organizer: guest["organizer"] == true || guest["email"] == organizer,
                me: guest["self"] == true,
            })
            .collect(),
        status: item["status"].as_str().unwrap_or("confirmed").into(),
        updated: item["updated"]
            .as_str()
            .and_then(|at| When::parse(at, time::local()).ok())
            .map_or_else(time::now, When::moment),
        uid: words(&item["iCalUID"]),
        remote: words(&item["id"]),
        etag: words(&item["etag"]),
        ..Event::default()
    })
}

/// Descriptions may be written as a web page.
fn plain(text: &str) -> String {
    if !text.contains('<') {
        return text.into();
    }
    let broken = ["<br>", "<br/>", "<br />", "</p>", "</div>", "</li>"].iter().fold(text.to_owned(), |text, tag| {
        text.replace(tag, "\n")
    });
    let mut plain = String::with_capacity(broken.len());
    let mut inside = false;
    for letter in broken.chars() {
        match letter {
            '<' => inside = true,
            '>' if inside => inside = false,
            _ if !inside => plain.push(letter),
            _ => {}
        }
    }
    let entities = [("&nbsp;", " "), ("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#39;", "'"), ("&amp;", "&")];
    entities.iter().fold(plain, |text, (from, to)| text.replace(from, to)).trim().into()
}

fn write_time(at: When, event: &Event) -> Value {
    match at {
        When::Day(day) => json!({ "date": day, "dateTime": null, "timeZone": null }),
        When::At(_) => json!({
            "date": null,
            "dateTime": at.wall(event.zone()).format("%Y-%m-%dT%H:%M:%S").to_string(),
            "timeZone": event.zone().name(),
        }),
    }
}

fn write(event: &Event) -> Value {
    let conference = event.url.contains("meet.google.com");
    json!({
        "summary": event.title,
        "description": event.description,
        "location": event.location,
        "start": write_time(event.start, event),
        "end": write_time(event.end, event),
        "recurrence": if repeats(event) { json!(ics::write_rules(event)) } else { json!([]) },
        "colorId": COLORS.iter().find(|(_, color)| *color == event.color).map(|(id, _)| id),
        "source": if event.url.is_empty() || conference {
            Value::Null
        } else {
            json!({ "title": event.title, "url": event.url })
        },
        "reminders": {
            "useDefault": false,
            "overrides": event.reminders.iter().filter(|minutes| **minutes >= 0).take(5)
                .map(|minutes| json!({ "method": "popup", "minutes": minutes })).collect::<Vec<_>>(),
        },
        "attendees": write_guests(event),
    })
}

fn write_guests(event: &Event) -> Vec<Value> {
    let guests = event.guests.iter().map(|guest| {
        let mut one = json!({
            "email": guest.email,
            "responseStatus": if guest.response.is_empty() { "needsAction" } else { &guest.response },
        });
        if !guest.name.is_empty() {
            one["displayName"] = guest.name.as_str().into();
        }
        one
    });
    guests.collect()
}

/// Google's id for one occurrence of a series.
fn occurrence_id(event: &Event, start: When) -> String {
    match start {
        When::Day(day) => format!("{}_{}", event.remote, day.format("%Y%m%d")),
        When::At(at) => format!("{}_{}", event.remote, at.format("%Y%m%dT%H%M%SZ")),
    }
}

pub fn push(store: &Store, calendar: &Calendar, act: &Act, series: &mut Series, email_guests: bool) -> Result<()> {
    let url = events_url(calendar);
    let mail = if email_guests { "?sendUpdates=all" } else { "?sendUpdates=none" };
    let one = |id: &str| format!("{url}/{}{mail}", segment(id));
    match act {
        Act::Save if series.event.remote.is_empty() => {
            let mut body = write(&series.event);
            body["iCalUID"] = json!(series.event.uid);
            let reply = accepted(request("POST", &format!("{url}{mail}"), Some(&body))?)?.json()?;
            series.event.remote = words(&reply["id"]);
            series.event.uid = words(&reply["iCalUID"]);
        }
        Act::Save => {
            let old = store.find_event(&series.event.id)?.map(|old| write(&old)).unwrap_or_default();
            let body = difference(&old, write(&series.event));
            accepted(request("PATCH", &one(&series.event.remote), Some(&body))?)?;
        }
        Act::SaveOccurrence(index) => {
            let event = &series.changed[*index];
            let start = event.occurrence.unwrap_or(event.start);
            let old = store.find_event(&event.id)?.unwrap_or_else(|| Event {
                start,
                end: start.plus(series.event.length()),
                repeat: String::new(),
                extra: Vec::new(),
                ..series.event.clone()
            });
            let id = occurrence_id(&series.event, start);
            accepted(request("PATCH", &one(&id), Some(&difference(&write(&old), write(event))))?)?;
            series.changed[*index].remote = id;
        }
        Act::Skip(start) => {
            accepted(request("DELETE", &one(&occurrence_id(&series.event, *start)), None)?)?;
        }
        Act::Remove => {
            let reply = request("DELETE", &one(&series.event.remote), None)?;
            // It may be gone already.
            if !matches!(reply.status, 404 | 410) {
                accepted(reply)?;
            }
        }
        Act::Respond(response) => {
            let me = series.event.guests.iter().find(|guest| guest.me).map(|guest| &guest.email);
            let body = json!({
                "attendees": [{ "email": me, "responseStatus": response }],
                "attendeesOmitted": true,
            });
            accepted(request("PATCH", &one(&series.event.remote), Some(&body))?)?;
        }
    }
    Ok(())
}
