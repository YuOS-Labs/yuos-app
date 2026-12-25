//! Everything Calendar keeps, in one database that its window and its tools share.

use std::{path::Path, time::Duration};

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, Params, TransactionBehavior, params};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use yuos_sdk::i18n::localized;

use crate::{
    model::{Account, Calendar, Event, Result, Task, new_id, text},
    repeat, time,
};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS calendars (id TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS accounts (id TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS tasks (id TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS events (
    id TEXT PRIMARY KEY, calendar TEXT NOT NULL, series TEXT NOT NULL, remote TEXT NOT NULL,
    first INTEGER NOT NULL, last INTEGER NOT NULL, data TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS events_time ON events (last, first);
CREATE INDEX IF NOT EXISTS events_series ON events (series);
CREATE INDEX IF NOT EXISTS events_remote ON events (calendar, remote);
CREATE TABLE IF NOT EXISTS invitations (uid TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS state (name TEXT PRIMARY KEY, value TEXT NOT NULL);
";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Where new events go.
    pub calendar: String,
    /// Reminders a new event starts with.
    pub reminders: Vec<i64>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { calendar: String::new(), reminders: vec![10] }
    }
}

/// An event and the changed occurrences that belong to it.
#[derive(Clone, Debug)]
pub struct Series {
    pub event: Event,
    pub changed: Vec<Event>,
}

pub struct Store {
    db: Connection,
}

impl Store {
    pub fn open() -> Result<Self> {
        let folder = yuos_sdk::app::data_dir().map_err(text)?;
        let store = Self::open_at(&folder.join("calendar.db"))?;
        if store.calendars()?.is_empty() {
            store.change(|store| {
                if store.calendars()?.is_empty() {
                    crate::import::earlier_version(store, &folder.join("calendar"))?;
                }
                if store.calendars()?.is_empty() {
                    store.put_calendar(&Calendar {
                        id: new_id(),
                        name: localized("Personal").into(),
                        color: "#4c7dff".into(),
                        visible: true,
                        writable: true,
                        ..Calendar::default()
                    })?;
                }
                Ok(())
            })?;
        }
        Ok(store)
    }

    fn open_at(path: &Path) -> Result<Self> {
        let db = Connection::open(path).map_err(text)?;
        db.busy_timeout(Duration::from_secs(15)).map_err(text)?;
        db.execute_batch(SCHEMA).map_err(text)?;
        Ok(Self { db })
    }

    /// Makes changes together, and tells every open view that something changed.
    pub fn change<T>(&self, work: impl FnOnce(&Self) -> Result<T>) -> Result<T> {
        let transaction = rusqlite::Transaction::new_unchecked(&self.db, TransactionBehavior::Immediate).map_err(text)?;
        let result = work(self)?;
        self.set_state("version", &(self.version()? + 1))?;
        transaction.commit().map_err(text)?;
        Ok(result)
    }

    /// Goes up with every change.
    pub fn version(&self) -> Result<i64> {
        Ok(self.state("version")?.unwrap_or(0))
    }

    pub fn state<T: DeserializeOwned>(&self, name: &str) -> Result<Option<T>> {
        self.one("SELECT value FROM state WHERE name = ?", [name])
    }

    pub fn set_state(&self, name: &str, value: &impl Serialize) -> Result<()> {
        self.run("INSERT OR REPLACE INTO state VALUES (?, ?)", params![name, json(value)?])
    }

    pub fn settings(&self) -> Result<Settings> {
        Ok(self.state("settings")?.unwrap_or_default())
    }

    pub fn calendars(&self) -> Result<Vec<Calendar>> {
        self.all("SELECT data FROM calendars ORDER BY rowid", [])
    }

    pub fn calendar(&self, id: &str) -> Result<Calendar> {
        self.one("SELECT data FROM calendars WHERE id = ?", [id])?
            .ok_or_else(|| localized("That calendar no longer exists.").into())
    }

    pub fn put_calendar(&self, calendar: &Calendar) -> Result<()> {
        self.put("calendars", &calendar.id, calendar)
    }

    /// Its events go with it; its tasks move to a calendar on this computer.
    pub fn remove_calendar(&self, id: &str) -> Result<()> {
        let next = self.calendars()?.into_iter().find(|other| other.id != id && other.account.is_empty());
        if let Some(next) = next {
            for task in self.tasks()?.into_iter().filter(|task| task.list == id) {
                self.put_task(&Task { list: next.id.clone(), ..task })?;
            }
        }
        self.run("DELETE FROM events WHERE calendar = ?", [id])?;
        self.run("DELETE FROM calendars WHERE id = ?", [id])
    }

    pub fn accounts(&self) -> Result<Vec<Account>> {
        self.all("SELECT data FROM accounts ORDER BY rowid", [])
    }

    pub fn put_account(&self, account: &Account) -> Result<()> {
        self.put("accounts", &account.id, account)
    }

    pub fn remove_account(&self, id: &str) -> Result<()> {
        for calendar in self.calendars()?.iter().filter(|calendar| calendar.account == id) {
            self.remove_calendar(&calendar.id)?;
        }
        self.run("DELETE FROM accounts WHERE id = ?", [id])
    }

    pub fn event(&self, id: &str) -> Result<Event> {
        self.find_event(id)?.ok_or_else(|| localized("That event no longer exists.").into())
    }

    pub fn find_event(&self, id: &str) -> Result<Option<Event>> {
        self.one("SELECT data FROM events WHERE id = ?", [id])
    }

    pub fn find_remote(&self, calendar: &str, remote: &str) -> Result<Option<Event>> {
        self.one("SELECT data FROM events WHERE calendar = ? AND remote = ? AND series = ''", [calendar, remote])
    }

    pub fn put_event(&self, event: &Event) -> Result<()> {
        let last = repeat::ends(event).map_or(i64::MAX, |last| last.timestamp());
        self.run(
            "INSERT OR REPLACE INTO events (id, calendar, series, remote, first, last, data) VALUES (?, ?, ?, ?, ?, ?, ?)",
            params![
                event.id,
                event.calendar,
                event.series,
                event.remote,
                event.start.moment().timestamp(),
                last,
                json(event)?
            ],
        )
    }

    pub fn remove_event(&self, id: &str) -> Result<()> {
        self.run("DELETE FROM events WHERE id = ?1 OR series = ?1", [id])
    }

    pub fn changed(&self, series: &str) -> Result<Vec<Event>> {
        self.all("SELECT data FROM events WHERE series = ?", [series])
    }

    pub fn series(&self, id: &str) -> Result<Series> {
        Ok(Series { event: self.event(id)?, changed: self.changed(id)? })
    }

    pub fn put_series(&self, series: &Series) -> Result<()> {
        self.remove_event(&series.event.id)?;
        self.put_event(&series.event)?;
        series.changed.iter().try_for_each(|event| self.put_event(event))
    }

    /// What is stored that might take place between two moments; a repeating event counts once.
    pub fn events_between(&self, from: DateTime<Utc>, to: DateTime<Utc>) -> Result<Vec<Event>> {
        let day = chrono::Duration::days(1);
        self.all(
            "SELECT data FROM events WHERE last >= ? AND first < ? ORDER BY first",
            [(from - day).timestamp(), (to + day).timestamp()],
        )
    }

    /// The ids of a calendar's events, not of their changed occurrences.
    pub fn event_ids(&self, calendar: &str) -> Result<Vec<String>> {
        let sql = "SELECT id FROM events WHERE calendar = ? AND series = ''";
        let mut statement = self.db.prepare_cached(sql).map_err(text)?;
        let ids = statement.query_map([calendar], |row| row.get(0)).map_err(text)?;
        ids.collect::<rusqlite::Result<_>>().map_err(text)
    }

    pub fn calendar_events(&self, calendar: &str) -> Result<Vec<Event>> {
        self.all("SELECT data FROM events WHERE calendar = ? ORDER BY first", [calendar])
    }

    /// Events whose text holds `words`, latest first.
    pub fn events_like(&self, words: &str) -> Result<Vec<Event>> {
        let like = words.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
        self.all("SELECT data FROM events WHERE data LIKE ? ESCAPE '\\' ORDER BY first DESC", [format!("%{like}%")])
    }

    pub fn tasks(&self) -> Result<Vec<Task>> {
        self.all("SELECT data FROM tasks ORDER BY rowid", [])
    }

    pub fn task(&self, id: &str) -> Result<Task> {
        self.one("SELECT data FROM tasks WHERE id = ?", [id])?
            .ok_or_else(|| localized("That task no longer exists.").into())
    }

    pub fn put_task(&self, task: &Task) -> Result<()> {
        self.put("tasks", &task.id, task)
    }

    pub fn remove_task(&self, id: &str) -> Result<()> {
        self.run("DELETE FROM tasks WHERE id = ?", [id])
    }

    pub fn invitation<T: DeserializeOwned>(&self, uid: &str) -> Result<Option<T>> {
        self.one("SELECT data FROM invitations WHERE uid = ?", [uid])
    }

    pub fn put_invitation(&self, uid: &str, invitation: &impl Serialize) -> Result<()> {
        self.run("INSERT OR REPLACE INTO invitations VALUES (?, ?)", params![uid, json(invitation)?])
    }

    /// Empties the bin of what has been in it for a month.
    pub fn tidy(&self) -> Result<()> {
        let old = time::now() - chrono::Duration::days(30);
        let gone: Vec<_> =
            self.tasks()?.into_iter().filter(|task| task.deleted.is_some_and(|deleted| deleted < old)).collect();
        if gone.is_empty() {
            return Ok(());
        }
        self.change(|store| gone.iter().try_for_each(|task| store.remove_task(&task.id)))
    }

    fn put(&self, table: &str, id: &str, value: &impl Serialize) -> Result<()> {
        self.run(
            &format!("INSERT INTO {table} VALUES (?, ?) ON CONFLICT (id) DO UPDATE SET data = excluded.data"),
            params![id, json(value)?],
        )
    }

    fn run(&self, sql: &str, values: impl Params) -> Result<()> {
        self.db.prepare_cached(sql).and_then(|mut statement| statement.execute(values)).map(|_| ()).map_err(text)
    }

    fn one<T: DeserializeOwned>(&self, sql: &str, values: impl Params) -> Result<Option<T>> {
        self.db
            .prepare_cached(sql)
            .and_then(|mut statement| statement.query_row(values, |row| row.get::<_, String>(0)).optional())
            .map_err(text)?
            .map(|data| serde_json::from_str(&data).map_err(text))
            .transpose()
    }

    fn all<T: DeserializeOwned>(&self, sql: &str, values: impl Params) -> Result<Vec<T>> {
        let mut statement = self.db.prepare_cached(sql).map_err(text)?;
        let rows = statement.query_map(values, |row| row.get::<_, String>(0)).map_err(text)?;
        rows.map(|row| serde_json::from_str(&row.map_err(text)?).map_err(text)).collect()
    }
}

fn json(value: &impl Serialize) -> Result<String> {
    serde_json::to_string(value).map_err(text)
}
