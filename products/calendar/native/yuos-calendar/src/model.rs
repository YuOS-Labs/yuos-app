//! What Calendar keeps.

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use yuos_sdk::generated::ObjectRef;

use crate::time::{self, When};

pub const APP_ID: &str = "calendar";

pub type Result<T> = std::result::Result<T, String>;

pub fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// The same id every time for the same thing at a provider.
pub fn known_id(owner: &str, remote: &str) -> String {
    uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_URL, format!("yuos-calendar:{owner}\n{remote}").as_bytes()).to_string()
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Calendar {
    pub id: String,
    pub name: String,
    pub color: String,
    pub visible: bool,
    pub writable: bool,
    /// Empty for a calendar kept only on this computer.
    pub account: String,
    pub remote: String,
    /// Where the last sync left off.
    pub token: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Account {
    pub id: String,
    /// `google`, `outlook`, `caldav` or `feed`.
    pub provider: String,
    pub name: String,
    pub url: String,
    /// Why the last sync failed; empty when it worked.
    pub trouble: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Guest {
    pub email: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// `accepted`, `tentative`, `declined`, or empty while there is no answer.
    pub response: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub organizer: bool,
    /// The owner of this calendar.
    #[serde(rename = "self", skip_serializing_if = "std::ops::Not::not")]
    pub me: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Event {
    pub id: String,
    pub calendar: String,
    pub title: String,
    pub start: When,
    /// Exclusive.
    pub end: When,
    /// The zone whose clock a repeating event follows.
    pub timezone: String,
    pub description: String,
    pub location: String,
    pub url: String,
    pub color: String,
    /// An iCalendar RRULE; empty when it takes place once.
    pub repeat: String,
    pub skipped: Vec<When>,
    pub extra: Vec<When>,
    /// Set on a changed occurrence: the event it belongs to and when it would have started.
    pub series: String,
    pub occurrence: Option<When>,
    /// Minutes before the start.
    pub reminders: Vec<i64>,
    pub guests: Vec<Guest>,
    /// `confirmed`, `tentative` or `cancelled`; `series` when every occurrence is kept as an event of its own.
    pub status: String,
    /// App objects that belong to it, such as its meeting note.
    pub links: Vec<String>,
    pub updated: DateTime<Utc>,

    /// The copy at the provider.
    pub uid: String,
    pub remote: String,
    pub etag: String,
    /// The provider's id of its series, where every occurrence is kept as an event of its own.
    pub remote_series: String,
    /// The iCalendar text it came from, so a change keeps what Calendar doesn't know.
    pub source: String,
}

impl Default for Event {
    fn default() -> Self {
        let now = time::now();
        Self {
            id: String::new(),
            calendar: String::new(),
            title: String::new(),
            start: When::At(now),
            end: When::At(now),
            timezone: String::new(),
            description: String::new(),
            location: String::new(),
            url: String::new(),
            color: String::new(),
            repeat: String::new(),
            skipped: Vec::new(),
            extra: Vec::new(),
            series: String::new(),
            occurrence: None,
            reminders: Vec::new(),
            guests: Vec::new(),
            status: "confirmed".into(),
            links: Vec::new(),
            updated: now,
            uid: String::new(),
            remote: String::new(),
            etag: String::new(),
            remote_series: String::new(),
            source: String::new(),
        }
    }
}

impl Event {
    pub fn zone(&self) -> Tz {
        self.timezone.parse().unwrap_or_else(|_| time::local())
    }

    pub fn length(&self) -> chrono::Duration {
        self.end.since(self.start)
    }

    pub fn takes_place(&self) -> bool {
        !matches!(self.status.as_str(), "cancelled" | "series")
    }

    pub fn declined(&self) -> bool {
        self.guests.iter().any(|guest| guest.me && guest.response == "declined")
    }

    /// Whether it touches the time between two moments.
    pub fn overlaps(&self, from: DateTime<Utc>, to: DateTime<Utc>) -> bool {
        let (start, end) = (self.start.moment(), self.end.moment());
        start < to && (end > from || start >= from)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    High,
    #[default]
    Normal,
    Low,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Task {
    pub id: String,
    pub list: String,
    pub title: String,
    pub notes: String,
    pub due: Option<When>,
    /// How long it takes when it is planned at a time.
    pub minutes: i64,
    pub priority: Priority,
    pub favorite: bool,
    /// Planned for My Day.
    pub today: bool,
    pub tags: Vec<String>,
    pub parent: String,
    /// Minutes before it is due.
    pub reminders: Vec<i64>,
    pub links: Vec<String>,
    pub created: DateTime<Utc>,
    pub completed: Option<DateTime<Utc>>,
    pub deleted: Option<DateTime<Utc>>,
}

pub fn object(object_type: &str, id: &str) -> ObjectRef {
    ObjectRef { app_id: APP_ID.into(), object_type: object_type.into(), object_id: id.into(), revision: None }
}

pub fn reference(object_type: &str, id: &str) -> String {
    yuos_sdk::objects::format_reference(&object(object_type, id)).unwrap_or_default()
}
