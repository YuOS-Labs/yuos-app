use thiserror::Error;

use crate::fl;

#[derive(Error, Debug)]
pub enum Error {
    #[error("Invalid time component range: {0}")]
    Time(#[from] time::error::ComponentRange),
    #[error("Date calculation error: {0}")]
    DateCalculation(String),
    #[error("Serde JSON error: {0}")]
    SerdeJson(#[from] serde_json::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Storage error: {0}")]
    Storage(String),
    #[error("Unknown error: {0}")]
    Unknown(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// A failure as shown in the window. The texts are English where they are made,
/// because the command line and MCP return them too.
pub fn reason(error: &str) -> String {
    let error = error.strip_prefix("Storage error: ").unwrap_or(error);
    match error {
        "event not found" | "active event not found" => fl!("error-event-missing"),
        "calendar not found"
        | "active calendar not found"
        | "archived calendar not found"
        | "destination calendar no longer exists" => fl!("error-calendar-missing"),
        "remote events are read-only" => fl!("error-read-only"),
        "event belongs to an archived calendar" => fl!("error-event-archived"),
        "restore the calendar containing the related occurrence before deleting this event" => {
            fl!("error-restore-calendar")
        }
        "task is in the trash; restore it first" => fl!("error-task-in-trash"),
        "parent task is in the trash" => fl!("error-parent-in-trash"),
        _ => match error.strip_prefix("invalid datetime: ") {
            Some(value) => fl!("error-invalid-date", value = value),
            None if error.starts_with("task not found: ") => fl!("error-task-missing"),
            None => error.to_owned(),
        },
    }
}
