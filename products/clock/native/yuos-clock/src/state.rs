// SPDX-License-Identifier: GPL-3.0-only

//! What the window and the App service share on disk.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::fl;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct City {
    pub label: String,
    pub tz: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Alarm {
    pub id: u64,
    pub hour: u8,
    pub minute: u8,
    pub label: String,
    pub enabled: bool,
}

impl Alarm {
    pub fn time(&self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }

    /// An alarm added over MCP without a label is stored as "Alarm".
    pub fn name(&self) -> String {
        if self.label.is_empty() || self.label == "Alarm" {
            fl!("alarm")
        } else {
            self.label.clone()
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct State {
    pub cities: Vec<City>,
    pub alarms: Vec<Alarm>,
    /// When the running timer ends, in Unix milliseconds; 0 while it is stopped.
    #[serde(default)]
    pub timer_ends_at: u64,
    #[serde(default)]
    pub timer_total_ms: u64,
}

pub fn path() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")
        });
    base.join("yuos").join("clock").join("state.json")
}

pub fn load() -> Option<State> {
    serde_json::from_str(&fs::read_to_string(path()).ok()?).ok()
}

impl State {
    pub fn save(&self) -> Result<(), String> {
        let path = path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create clock dir: {e}"))?;
        }
        let raw = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        // The ringer reads this file at any moment, so it must never be half written.
        let partial = path.with_extension("json.partial");
        fs::write(&partial, raw)
            .and_then(|()| fs::rename(&partial, &path))
            .map_err(|e| format!("write clock state: {e}"))
    }
}
