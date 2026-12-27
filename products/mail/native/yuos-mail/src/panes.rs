// SPDX-License-Identifier: GPL-3.0-only

//! Widths of the window's panes, as the owner left them.

use crate::service;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The folders as icons alone.
const RAIL: f32 = 60.0;
const SIDEBAR_MIN: f32 = 208.0;
const SIDEBAR_MAX: f32 = 380.0;
const LIST_MIN: f32 = 300.0;
const READER_MIN: f32 = 400.0;
/// The lines around list and reader, and the margin beside them.
const FRAME: f32 = 11.0;

#[derive(Clone, Copy, Debug)]
pub enum Divider {
    Sidebar,
    List,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(default)]
pub struct Panes {
    sidebar: f32,
    list: f32,
    pub folded: bool,
}

impl Default for Panes {
    fn default() -> Self {
        Self {
            sidebar: 248.0,
            list: 324.0,
            folded: false,
        }
    }
}

fn file() -> PathBuf {
    service::data_dir().join("panes.json")
}

impl Panes {
    pub fn load() -> Self {
        std::fs::read(file())
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let saved = serde_json::to_vec(self)
            .map_err(std::io::Error::from)
            .and_then(|text| std::fs::write(file(), text));
        if let Err(error) = saved {
            eprintln!("yuos-mail: the widths of the panes were not saved: {error}");
        }
    }

    /// Whether the reader fits beside the list. Otherwise it takes its place.
    pub fn split(&self, window: f32) -> bool {
        window >= self.sidebar(window) + LIST_MIN + READER_MIN + FRAME
    }

    pub fn sidebar(&self, window: f32) -> f32 {
        if self.folded {
            return RAIL;
        }
        self.sidebar
            .min(window - LIST_MIN - READER_MIN - FRAME)
            .max(SIDEBAR_MIN)
    }

    pub fn list(&self, window: f32) -> f32 {
        self.list
            .min(window - self.sidebar(window) - READER_MIN - FRAME)
            .max(LIST_MIN)
    }

    /// Where a divider is.
    pub fn at(&self, divider: Divider, window: f32) -> f32 {
        match divider {
            Divider::Sidebar => self.sidebar(window),
            Divider::List => self.sidebar(window) + self.list(window),
        }
    }

    /// Moves a divider. Far enough to the left, the sidebar folds.
    pub fn pull(&mut self, divider: Divider, x: f32, window: f32) {
        match divider {
            Divider::Sidebar => {
                self.folded = x < (RAIL + SIDEBAR_MIN) / 2.0;
                if !self.folded {
                    self.sidebar = x.min(SIDEBAR_MAX);
                    self.sidebar = self.sidebar(window);
                }
            }
            Divider::List => {
                self.list = x - self.sidebar(window);
                self.list = self.list(window);
            }
        }
    }

    pub fn reset(&mut self, divider: Divider) {
        let usual = Self::default();
        match divider {
            Divider::Sidebar => (self.sidebar, self.folded) = (usual.sidebar, usual.folded),
            Divider::List => self.list = usual.list,
        }
    }
}
