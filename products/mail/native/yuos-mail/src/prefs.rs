// SPDX-License-Identifier: GPL-3.0-only

//! The owner's choices for the window.

use crate::service;
use serde::{Deserialize, Serialize};

const FILE: &str = "settings.json";

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct Prefs {
    /// Open with the home page instead of the inbox.
    pub home: bool,
    /// Let Yu AI brief the owner whenever there is new mail.
    pub briefing: bool,
    /// Show notices and newsletters as one line each.
    pub aside: bool,
    /// Seconds in which the owner can take a letter back.
    pub regret: i64,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            home: true,
            briefing: true,
            aside: true,
            regret: 10,
        }
    }
}

impl Prefs {
    pub fn load() -> Self {
        service::kept(FILE)
    }

    pub fn save(&self) {
        service::keep(FILE, self);
    }
}
