//! What goes on while nobody is looking: reminders, syncing and emptying the bin.

use std::{fs::File, thread, time::Duration as Wait};

use chrono::{DateTime, Duration, Utc};
use yuos_sdk::{app, i18n::localized};

use crate::{
    events,
    model::{Result, text},
    online,
    store::Store,
    time::{self, When},
};

/// Runs in the window and in the tool server; whichever holds the lock does the work.
pub fn start() {
    thread::spawn(|| {
        let Ok(turn) = app::data_dir().and_then(|folder| File::create(folder.join("background.lock"))) else { return };
        if turn.lock().is_err() {
            return;
        }
        thread::spawn(|| {
            loop {
                report(Store::open().and_then(|store| online::sync(&store).and_then(|()| store.tidy())));
                thread::sleep(Wait::from_secs(300));
            }
        });
        let mut alarms = Alarms::default();
        loop {
            report(Store::open().and_then(|store| alarms.ring(&store)));
            thread::sleep(Wait::from_secs(15));
        }
    });
}

fn report(result: Result<()>) {
    if let Err(error) = result {
        eprintln!("yuos-calendar: {error}");
    }
}

struct Alarm {
    at: DateTime<Utc>,
    title: String,
    text: String,
}

/// The reminders of the coming hour.
#[derive(Default)]
struct Alarms {
    next: Vec<Alarm>,
    /// The version of the store and the hour they were read for.
    read: Option<(i64, i64)>,
    /// When they were looked at last.
    last: Option<DateTime<Utc>>,
}

impl Alarms {
    fn ring(&mut self, store: &Store) -> Result<()> {
        let now = time::now();
        let read = (store.version()?, now.timestamp() / 3600);
        let last = match self.last {
            Some(last) => last,
            None => store.state("rang")?.unwrap_or(now),
        };
        let fresh = self.read != Some(read);
        if fresh {
            // What fell due while the computer was off or asleep still counts, for half a day.
            self.next = alarms(store, last.max(now - Duration::hours(12)), now + Duration::minutes(61))?;
            self.read = Some(read);
        }
        self.last = Some(now);
        let (due, next): (Vec<_>, _) = std::mem::take(&mut self.next).into_iter().partition(|alarm: &Alarm| alarm.at <= now);
        self.next = next;
        if fresh || !due.is_empty() {
            store.set_state("rang", &now)?;
        }
        for alarm in due {
            report(app::notify(&alarm.title, &alarm.text).map(|_| ()).map_err(text));
        }
        Ok(())
    }
}

fn alarms(store: &Store, after: DateTime<Utc>, until: DateTime<Utc>) -> Result<Vec<Alarm>> {
    let mut alarms = Vec::new();
    let mut add = |start: When, reminders: &[i64], title: &str, note: &str| {
        let due = reminders.iter().map(|before| start.moment() - Duration::minutes(*before));
        for at in due.filter(|at| after < *at && *at <= until) {
            let lines: Vec<_> = [when(start), note.to_owned()].into_iter().filter(|line| !line.is_empty()).collect();
            alarms.push(Alarm { at, title: title.into(), text: lines.join(" · ") });
        }
    };
    let shown: Vec<_> =
        store.calendars()?.into_iter().filter(|calendar| calendar.visible).map(|calendar| calendar.id).collect();
    for event in events::between(store, after - Duration::days(1), until + Duration::days(32))? {
        // Something that is over needs no reminder.
        if !event.declined() && shown.contains(&event.calendar) && event.end.moment() > time::now() {
            let title = if event.title.is_empty() { localized("Untitled event") } else { &event.title };
            add(event.start, &event.reminders, title, &event.location);
        }
    }
    for task in store.tasks()?.iter().filter(|task| task.completed.is_none() && task.deleted.is_none()) {
        if let Some(due) = task.due {
            add(due, &task.reminders, &task.title, &task.notes);
        }
    }
    Ok(alarms)
}

/// `Today 14:30`.
fn when(at: When) -> String {
    let wall = at.wall(time::local());
    let day = match (wall.date() - time::today()).num_days() {
        0 => localized("Today").into(),
        1 => localized("Tomorrow").into(),
        _ => wall.date().to_string(),
    };
    if at.is_day() { day } else { format!("{day} {}", wall.format("%H:%M")) }
}
