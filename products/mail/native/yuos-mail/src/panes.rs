// SPDX-License-Identifier: GPL-3.0-only

//! Widths of the window's panes, as the owner left them.

use crate::service;
use serde::{Deserialize, Serialize};

const FILE: &str = "panes.json";

/// The folders as icons alone.
const RAIL: f32 = 60.0;
const SIDEBAR_MIN: f32 = 208.0;
const SIDEBAR_MAX: f32 = 380.0;
const LIST_MIN: f32 = 300.0;
const READER_MIN: f32 = 400.0;
const CHAT_MIN: f32 = 300.0;
const CHAT_MAX: f32 = 520.0;
/// Between the mail and Yu's pane, and beside the window's edge.
pub const GAP: f32 = 8.0;
/// The lines around list and reader, and the margin beside them.
const FRAME: f32 = 11.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Divider {
    Sidebar,
    List,
    Chat,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(default)]
pub struct Panes {
    sidebar: f32,
    list: f32,
    chat: f32,
    pub folded: bool,
}

impl Default for Panes {
    fn default() -> Self {
        Self {
            sidebar: 248.0,
            list: 324.0,
            chat: 360.0,
            folded: false,
        }
    }
}

impl Panes {
    pub fn load() -> Self {
        service::kept(FILE)
    }

    pub fn save(&self) {
        service::keep(FILE, self);
    }

    /// Whether the reader fits beside the list. Otherwise it takes its place.
    pub fn split(&self, window: f32) -> bool {
        window >= self.sidebar(window) + LIST_MIN + READER_MIN + FRAME
    }

    pub fn sidebar(&self, window: f32) -> f32 {
        if self.folded {
            return RAIL;
        }
        // Where list and reader both fit, a wide sidebar does not push one out.
        let room = window - READER_MIN - FRAME;
        let room = if room >= SIDEBAR_MIN + LIST_MIN {
            room - LIST_MIN
        } else {
            room
        };
        self.sidebar.min(room).max(SIDEBAR_MIN)
    }

    pub fn list(&self, window: f32) -> f32 {
        self.list
            .min(window - self.sidebar(window) - READER_MIN - FRAME)
            .max(LIST_MIN)
    }

    /// The width of Yu's pane beside the mail, or nothing when it has to take the mail's place.
    pub fn chat(&self, window: f32) -> Option<f32> {
        let sidebar = if self.folded { RAIL } else { SIDEBAR_MIN };
        let room = window - sidebar - READER_MIN - FRAME - GAP;
        (room >= CHAT_MIN).then(|| self.chat.min(room))
    }

    /// Where a divider is.
    pub fn at(&self, divider: Divider, window: f32) -> f32 {
        match divider {
            Divider::Sidebar => self.sidebar(window),
            Divider::List => self.sidebar(window) + self.list(window),
            Divider::Chat => window - self.chat(window).unwrap_or(self.chat) - GAP * 1.5,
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
            Divider::Chat => {
                self.chat = (window - GAP * 1.5 - x).clamp(CHAT_MIN, CHAT_MAX);
                self.chat = self.chat(window).unwrap_or(self.chat);
            }
        }
    }

    pub fn reset(&mut self, divider: Divider) {
        let usual = Self::default();
        match divider {
            Divider::Sidebar => (self.sidebar, self.folded) = (usual.sidebar, usual.folded),
            Divider::List => self.list = usual.list,
            Divider::Chat => self.chat = usual.chat,
        }
    }
}
