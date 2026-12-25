//! What Calendar does with the rest of the computer: Workspaces, Notes, Mail and the activity feed.

use std::thread;

use serde_json::{Value, json};
use yuos_sdk::{
    app_calls,
    i18n::localized,
    objects,
    workspaces::{self, WorkspaceState, WorkspaceView},
};

use crate::{
    events,
    model::{APP_ID, Event, Result, new_id, object, reference, text},
    store::Store,
    time::{self, When},
};

/// Tells the activity feed what happened, without holding up whoever did it.
pub fn publish(kind: &'static str, object_type: &str, id: &str) {
    if std::env::var_os("YUOS_SESSION").is_none() {
        return;
    }
    let (reference, id) = (reference(object_type, id), id.to_owned());
    thread::spawn(move || {
        let key = format!("{kind}:{id}:{}", new_id());
        if let Err(error) = yuos_sdk::events::publish(kind, &key, Some(json!({ "object": reference })), Some(&id)) {
            eprintln!("yuos-calendar: {error}");
        }
    });
}

fn space(view: &WorkspaceView) -> Value {
    let members = |object_type: &str| -> Vec<_> {
        let own = view.objects.iter().map(|member| &member.object);
        own.filter(|object| object.app_id == APP_ID && object.object_type == object_type)
            .map(|object| object.object_id.clone())
            .collect()
    };
    json!({
        "id": view.workspace.id,
        "name": view.workspace.name,
        "events": members("local-event"),
        "tasks": members("task"),
    })
}

/// The owner's Workspaces and what each holds from Calendar.
pub fn spaces() -> Result<Value> {
    let active: Vec<_> = workspaces::list_workspaces()
        .map_err(text)?
        .into_iter()
        .filter(|workspace| workspace.state == WorkspaceState::Active)
        .collect();
    let mut spaces: Vec<Value> = thread::scope(|scope| {
        let views: Vec<_> = active.iter().map(|workspace| scope.spawn(|| workspaces::get(&workspace.id))).collect();
        views.into_iter().filter_map(|view| view.join().ok()?.ok()).map(|view| space(&view)).collect()
    });
    spaces.sort_by_key(|space| space["name"].as_str().unwrap_or_default().to_lowercase());
    Ok(json!({ "workspaces": spaces }))
}

pub fn create_space(name: &str) -> Result<Value> {
    Ok(json!({ "workspace": space(&workspaces::create(name.trim(), "", "").map_err(text)?) }))
}

/// Puts an event or a task in a Workspace, or takes it out.
pub fn set_space(id: &str, object_type: &str, workspace: &str, linked: bool) -> Result<Value> {
    let mut view = workspaces::get(workspace).map_err(text)?;
    let members: Vec<_> = view
        .objects
        .iter()
        .filter(|member| member.object.app_id == APP_ID && member.object.object_id == id)
        .map(|member| member.id.clone())
        .collect();
    if linked && members.is_empty() {
        view = workspaces::share_object(workspace, &object(object_type, id)).map_err(text)?;
    } else if !linked {
        for member in members {
            view = workspaces::unshare_object(workspace, &member).map_err(text)?;
        }
    }
    Ok(json!({ "workspace": space(&view) }))
}

/// The note about an event; it is written the first time someone asks for it.
pub fn note(store: &Store, id: &str, occurrence: Option<When>) -> Result<Value> {
    let event = store.event(id)?;
    let linked = event.links.iter().filter_map(|link| objects::parse_reference(link).ok());
    for note in linked.filter(|link| link.app_id == "yuos-notes") {
        if app_calls::call("yuos-notes", "yuos-notes.read", Some(json!({ "id": note.object_id })), None).is_ok() {
            return Ok(json!({ "note": note.object_id, "created": false }));
        }
    }
    let shown = match occurrence {
        Some(start) => events::one(store, id, start)?,
        None => events::upcoming(store, event)?,
    };
    let reply = app_calls::call("yuos-notes", "yuos-notes.create", Some(json!({ "content": outline(&shown) })), None)
        .map_err(text)?;
    let note = reply["note"]["id"].as_str().or(reply["id"].as_str()).unwrap_or_default().to_owned();
    let link = objects::format_reference(&yuos_sdk::generated::ObjectRef {
        app_id: "yuos-notes".into(),
        object_type: "note".into(),
        object_id: note.clone(),
        revision: None,
    })
    .map_err(text)?;
    store.change(|store| {
        let mut event = store.event(id)?;
        event.links.retain(|link| !link.starts_with("app://yuos-notes/"));
        event.links.push(link);
        store.put_event(&event)
    })?;
    Ok(json!({ "note": note, "created": true }))
}

/// How a note about an event begins.
fn outline(event: &Event) -> String {
    let zone = time::local();
    let when = match (event.start, event.end) {
        (When::At(start), When::At(end)) => {
            let (start, end) = (start.with_timezone(&zone), end.with_timezone(&zone));
            format!("{} {} – {}", start.format("%Y-%m-%d"), start.format("%H:%M"), end.format("%H:%M"))
        }
        (start, _) => start.to_string(),
    };
    let mut lines = vec![format!("# {}", event.title), when];
    if !event.location.is_empty() {
        lines.push(event.location.clone());
    }
    let guests: Vec<_> =
        event.guests.iter().map(|guest| if guest.name.is_empty() { &*guest.email } else { &*guest.name }).collect();
    if !guests.is_empty() {
        lines.push(guests.join(", "));
    }
    lines.join("\n\n") + &format!("\n\n## {}\n\n\n\n## {}\n\n- [ ] ", localized("Notes"), localized("To do"))
}

/// Notes and mail about an event, found by its title.
pub fn related(store: &Store, id: &str) -> Result<Value> {
    let event = store.event(id)?;
    let (notes, mails) = thread::scope(|scope| {
        let notes = scope.spawn(|| {
            let query = json!({ "query": event.title, "limit": 5 });
            app_calls::call("yuos-notes", "yuos-notes.search", Some(query), None)
        });
        let mails = scope.spawn(|| mails(&event));
        (notes.join(), mails.join())
    });
    let notes = notes.ok().and_then(std::result::Result::ok).map_or(Value::Null, |mut reply| reply["notes"].take());
    Ok(json!({
        "notes": if notes.is_array() { notes } else { json!([]) },
        "mails": mails.unwrap_or_default(),
    }))
}

fn mails(event: &Event) -> Vec<Value> {
    let Ok(reply) = app_calls::call("yuos-mail", "email.accounts", None, None) else { return Vec::new() };
    let accounts = reply["accounts"].as_array().cloned().unwrap_or_default();
    let search = |account: &Value| {
        let query = json!({ "account": account["id"], "query": event.title, "max-results": 5 });
        app_calls::call("yuos-mail", "email.search", Some(query), None).ok()
    };
    let mut mails: Vec<Value> =
        accounts.iter().filter_map(search).filter_map(|reply| reply["messages"].as_array().cloned()).flatten().collect();
    mails.truncate(5);
    mails
}
