//! Invitations that arrived by mail. The OS passes on the answer the owner gave in Mail.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    apps::publish,
    events::repeats,
    ics::{self, Component},
    model::{Event, Result, known_id, new_id},
    store::{Series, Store},
    time::{self, When},
};

/// The last answer to an invitation, so an older mail can't undo it.
#[derive(Serialize, Deserialize)]
struct Receipt {
    event: String,
    status: String,
    sequence: i64,
    content: String,
}

#[derive(Deserialize)]
pub struct Invitation {
    ics: String,
    response: Option<String>,
    /// Who it was sent to and who sent it, as Mail and the OS vouch for.
    #[serde(default)]
    source_mailbox: String,
    #[serde(default)]
    organizer: String,
}

pub fn apply(store: &Store, args: Invitation) -> Result<Value> {
    let fail = |code: &str, message: &str| Err(format!("{code}: {message}"));
    if args.ics.len() > 64 * 1024 {
        return fail("invalid_invitation", "the invitation is larger than 64 KiB");
    }
    let calendar = Component::parse(&args.ics).map_err(|error| format!("invalid_invitation: {error}"))?;
    let events: Vec<_> = calendar.components.iter().filter(|component| component.name == "VEVENT").collect();
    let ([event], true) = (&events[..], calendar.text("VERSION") == "2.0") else {
        return fail("invalid_invitation", "expected one event in iCalendar 2.0");
    };
    let uid = event.text("UID");
    let sender = event.get("ORGANIZER").map(ics::email).unwrap_or_default();
    if uid.is_empty() {
        return fail("invalid_invitation", "the event has no UID");
    }
    if args.source_mailbox.is_empty() || !sender.eq_ignore_ascii_case(&args.organizer) {
        return fail("invite_not_applicable", "the sender of the invitation could not be verified");
    }
    let method = calendar.text("METHOD").to_uppercase();
    let status = match (method.as_str(), args.response.as_deref()) {
        ("CANCEL", None) => "cancelled",
        ("REQUEST", Some("accept")) => "accepted",
        ("REQUEST", Some("tentative")) => "tentative",
        ("REQUEST", Some("decline")) => "declined",
        _ => return fail("invalid_invitation", "the answer does not fit the invitation"),
    };
    let sequence: i64 = event.text("SEQUENCE").parse().unwrap_or(0);
    let read = ics::read(event, &args.source_mailbox);
    let about = About { uid, occurrence: read.as_ref().and_then(|event| event.occurrence), sequence };
    if status == "cancelled" {
        return settle(store, &args, about, status, None);
    }
    let Some(mut read) = read else { return fail("invalid_invitation", "the event has no time") };
    if read.end.moment() <= read.start.moment() {
        return fail("invalid_invitation", "the event has no length");
    }
    if let Some(me) = read.guests.iter_mut().find(|guest| guest.me) {
        me.response = status.into();
    }
    settle(store, &args, about, status, Some(read))
}

/// What an invitation is about.
struct About {
    uid: String,
    /// Set when it is about one occurrence of a repeating event.
    occurrence: Option<When>,
    sequence: i64,
}

fn settle(store: &Store, args: &Invitation, about: About, status: &str, read: Option<Event>) -> Result<Value> {
    let About { uid, occurrence, sequence } = about;
    let whole = format!("{}\n{uid}", args.organizer.to_lowercase());
    let key = |about: &str| known_id(&args.source_mailbox.to_lowercase(), about);
    // The series an occurrence belongs to, when the owner has it.
    let series = match (occurrence, store.invitation::<Receipt>(&key(&whole))?) {
        (Some(_), Some(last)) => store.find_event(&last.event)?.filter(repeats).map(|event| event.id),
        _ => None,
    };
    let key = key(&occurrence.map_or(whole.clone(), |at| format!("{whole}\n{at}")));
    let content = read.as_ref().map(|read| {
        let guests: Vec<_> = read.guests.iter().map(|guest| &guest.email).collect();
        json!([read.title, read.start, read.end, read.description, read.location, guests]).to_string()
    });
    let content = known_id("invitation", &content.unwrap_or_default());
    let answered: Option<Receipt> = store.invitation(&key)?;
    let id = match (&series, &answered) {
        (_, Some(last)) if sequence < last.sequence => {
            return Err("stale_invitation: a newer version of this invitation was answered already".into());
        }
        (_, Some(last)) if sequence == last.sequence => {
            if last.status != status || last.content != content {
                return Err("invitation_conflict: this version of the invitation was answered differently".into());
            }
            return Ok(json!({ "event_id": last.event, "status": status }));
        }
        (Some(series), _) => series.clone(),
        (None, Some(last)) => last.event.clone(),
        (None, None) if status == "cancelled" => {
            return Err("invite_not_applicable: there is no such invitation to cancel".into());
        }
        (None, None) => format!("evt-invite-{}", new_id().replace('-', "")),
    };
    let created = store.find_event(&id)?.is_none();
    let read = read.filter(|_| status != "declined");
    store.change(|store| {
        match (read, occurrence.filter(|_| series.is_some())) {
            (read, Some(at)) => put_occurrence(store, &id, at, read)?,
            (Some(read), None) => put_whole(store, &id, read)?,
            (None, None) => store.remove_event(&id)?,
        }
        store.put_invitation(&key, &Receipt { event: id.clone(), status: status.into(), sequence, content })
    })?;
    match status {
        "accepted" | "tentative" if created => publish("calendar.event.created", "local-event", &id),
        "accepted" | "tentative" => publish("calendar.event.updated", "local-event", &id),
        _ if !created => publish("calendar.event.deleted", "local-event", &id),
        _ => {}
    }
    Ok(json!({ "event_id": id, "status": status }))
}

fn put_whole(store: &Store, id: &str, read: Event) -> Result<()> {
    let id = id.to_owned();
    let Some(known) = store.find_event(&id)? else {
        let event = Event { id, calendar: home(store)?, reminders: store.settings()?.reminders, occurrence: None, ..read };
        return store.put_series(&Series { event, changed: Vec::new() });
    };
    let mut changed = Vec::new();
    let mut skipped = read.skipped.clone();
    // What was said about single occurrences still holds while they are at the same times.
    if (known.start, &known.repeat) == (read.start, &read.repeat) {
        changed = store.changed(&id)?;
        skipped.extend(known.skipped.into_iter().filter(|at| !read.skipped.contains(at)));
    }
    let event = Event {
        id,
        calendar: known.calendar,
        links: known.links,
        reminders: known.reminders,
        occurrence: None,
        skipped,
        updated: time::now(),
        ..read
    };
    store.put_series(&Series { event, changed })
}

/// Changes one occurrence of a series, or takes it out.
fn put_occurrence(store: &Store, id: &str, at: When, read: Option<Event>) -> Result<()> {
    let mut series = store.series(id)?;
    series.changed.retain(|event| event.occurrence != Some(at));
    series.event.skipped.retain(|skipped| *skipped != at);
    match read {
        Some(read) => series.changed.push(Event {
            id: known_id(id, &at.to_string()),
            calendar: series.event.calendar.clone(),
            series: id.into(),
            repeat: String::new(),
            reminders: series.event.reminders.clone(),
            updated: time::now(),
            ..read
        }),
        None => series.event.skipped.push(at),
    }
    store.put_series(&series)
}

/// Invitations go in a calendar on this computer: an online one would send the organizer a second answer.
fn home(store: &Store) -> Result<String> {
    let usual = store.settings()?.calendar;
    let calendars = store.calendars()?;
    let local = calendars.iter().filter(|calendar| calendar.account.is_empty());
    Ok(local.min_by_key(|calendar| calendar.id != usual).map(|calendar| calendar.id.clone()).unwrap_or_default())
}
