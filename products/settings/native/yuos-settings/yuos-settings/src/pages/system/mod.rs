// Copyright 2023 System76 <info@system76.com>
// SPDX-License-Identifier: GPL-3.0-only

#[cfg(feature = "page-about")]
pub mod about;

#[cfg(feature = "page-about")]
pub mod info;
#[cfg(feature = "page-users")]
pub mod users;
pub mod ai_budget;
#[cfg(feature = "page-users")]
pub mod machine;
pub mod lock_screen;
pub mod backup;
pub mod privacy;
pub mod sharing;
pub mod online_accounts;
pub mod firewall;
pub mod security;
pub mod printers;
pub mod storage;
pub mod notifications;
