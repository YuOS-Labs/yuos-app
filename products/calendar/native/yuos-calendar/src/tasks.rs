//! Tasks.

use std::cmp::Reverse;

use serde::Deserialize;
use serde_json::{Value, json};
use yuos_sdk::i18n::localized;

use crate::{
    apps::publish,
    events::minutes,
    model::{Priority, Result, Task, new_id, reference},
    store::Store,
    time::{self, When},
};

/// What a caller asks of a task. An empty text clears that part.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Edit {
    pub id: String,
    pub title: Option<String>,
    pub notes: Option<String>,
    pub list: Option<String>,
    pub due: Option<String>,
    pub minutes: Option<i64>,
    pub priority: Option<Priority>,
    pub favorite: Option<bool>,
    pub today: Option<bool>,
    pub tags: Option<String>,
    pub parent: Option<String>,
    pub reminders: Option<String>,
}

impl Edit {
    fn apply(&self, store: &Store, task: &mut Task) -> Result<()> {
        if let Some(title) = &self.title {
            task.title = title.trim().into();
        }
        if task.title.is_empty() {
            return Err(localized("A task needs a title.").into());
        }
        if let Some(notes) = &self.notes {
            task.notes = notes.trim().into();
        }
        if let Some(wanted) = self.list.as_deref().filter(|list| !list.is_empty()) {
            let calendars = store.calendars()?;
            let list = calendars.iter().find(|calendar| calendar.id == wanted || calendar.name.eq_ignore_ascii_case(wanted));
            task.list =
                list.ok_or_else(|| localized!("There is no calendar named {name}.", name = wanted))?.id.clone();
        }
        if let Some(due) = &self.due {
            task.due = if due.is_empty() { None } else { Some(When::parse(due, time::local())?) };
        }
        if let Some(parent) = &self.parent {
            if !parent.is_empty() {
                let above = store.task(parent)?;
                if above.id == task.id || !above.parent.is_empty() {
                    return Err(localized("A subtask can't have subtasks of its own.").into());
                }
                if self.list.is_none() {
                    task.list = above.list;
                }
            }
            task.parent = parent.clone();
        }
        if let Some(tags) = &self.tags {
            let tags = tags.split([',', '，']).map(|tag| tag.trim().trim_start_matches('#'));
            task.tags = tags.filter(|tag| !tag.is_empty()).map(Into::into).collect();
        }
        if let Some(reminders) = &self.reminders {
            task.reminders = minutes(reminders)?;
        }
        task.minutes = self.minutes.unwrap_or(task.minutes);
        task.priority = self.priority.unwrap_or(task.priority);
        task.favorite = self.favorite.unwrap_or(task.favorite);
        task.today = self.today.unwrap_or(task.today);
        Ok(())
    }
}

/// Whether a task belongs in `all`, `today`, `favorites`, `completed` or `trash`.
fn shows(task: &Task, view: &str) -> bool {
    let done = task.completed.is_some();
    match view {
        "trash" => task.deleted.is_some(),
        _ if task.deleted.is_some() => false,
        "completed" => done,
        "favorites" => task.favorite,
        "today" => !done && (task.today || task.due.is_some_and(|due| due.wall(time::local()).date() <= time::today())),
        _ => true,
    }
}

/// The tasks in a view: what to do first comes first.
pub fn list(store: &Store, view: &str) -> Result<Vec<Task>> {
    let mut tasks: Vec<_> = store.tasks()?.into_iter().filter(|task| shows(task, view)).collect();
    tasks.sort_by_cached_key(|task| {
        let due = task.due.map(When::moment);
        (Reverse(task.completed.map_or(i64::MAX, |at| at.timestamp())), task.priority, due.is_none(), due, task.created)
    });
    Ok(tasks)
}

/// A task as other Apps, the window and the phone see it.
pub fn view(task: &Task, all: &[Task]) -> Value {
    let subtasks: Vec<_> =
        all.iter().filter(|sub| sub.parent == task.id && sub.deleted.is_none()).map(|sub| &sub.id).collect();
    json!({
        "id": task.id,
        "title": task.title,
        "notes": task.notes,
        "list": task.list,
        "due": task.due,
        "minutes": task.minutes,
        "completed": task.completed.is_some(),
        "completed_at": task.completed.map(time::stamp),
        "priority": task.priority,
        "favorite": task.favorite,
        "today": task.today,
        "tags": task.tags,
        "parent": task.parent,
        "subtasks": subtasks,
        "reminders": task.reminders,
        "links": task.links,
        "created": time::stamp(task.created),
        "deleted": task.deleted.is_some(),
        "object": reference("task", &task.id),
    })
}

/// A task and the tasks under it.
fn family(store: &Store, id: &str) -> Result<Vec<Task>> {
    let mut family = vec![store.task(id)?];
    family.extend(store.tasks()?.into_iter().filter(|task| task.parent == id));
    Ok(family)
}

pub fn create(store: &Store, edit: &Edit) -> Result<Task> {
    let mut task = Task { id: new_id(), created: time::now(), ..Task::default() };
    edit.apply(store, &mut task)?;
    if task.list.is_empty() {
        let usual = store.settings()?.calendar;
        let calendars = store.calendars()?;
        task.list = calendars
            .iter()
            .filter(|calendar| calendar.account.is_empty())
            .min_by_key(|calendar| calendar.id != usual)
            .map(|calendar| calendar.id.clone())
            .unwrap_or_default();
    }
    store.change(|store| store.put_task(&task))?;
    publish("calendar.task.created", "task", &task.id);
    Ok(task)
}

pub fn update(store: &Store, edit: &Edit) -> Result<Task> {
    let mut task = store.task(&edit.id)?;
    edit.apply(store, &mut task)?;
    store.change(|store| store.put_task(&task))?;
    publish("calendar.task.updated", "task", &task.id);
    Ok(task)
}

/// Finishing a task finishes the tasks under it.
pub fn complete(store: &Store, id: &str, completed: bool) -> Result<Task> {
    let mut family = family(store, id)?;
    if !completed {
        family.truncate(1);
    }
    for task in family.iter_mut().filter(|task| task.completed.is_some() != completed) {
        task.completed = completed.then(time::now);
    }
    store.change(|store| family.iter().try_for_each(|task| store.put_task(task)))?;
    publish(if completed { "calendar.task.completed" } else { "calendar.task.updated" }, "task", id);
    Ok(family.swap_remove(0))
}

/// Moves a task to the bin, or deletes it for good.
pub fn delete(store: &Store, id: &str, permanent: bool) -> Result<()> {
    let mut family = family(store, id)?;
    store.change(|store| {
        family.iter_mut().try_for_each(|task| {
            if permanent {
                return store.remove_task(&task.id);
            }
            task.deleted = Some(time::now());
            store.put_task(task)
        })
    })?;
    publish("calendar.task.deleted", "task", id);
    Ok(())
}

pub fn restore(store: &Store, id: &str) -> Result<Task> {
    let mut family = family(store, id)?;
    family.iter_mut().for_each(|task| task.deleted = None);
    store.change(|store| family.iter().try_for_each(|task| store.put_task(task)))?;
    publish("calendar.task.restored", "task", id);
    Ok(family.swap_remove(0))
}
