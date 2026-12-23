// SPDX-License-Identifier: GPL-3.0-only

use crate::owner_config::{Config, ConfigGet, ConfigSet};
use crate::pages::extra::{Row, Spec};
use crate::shell_config;
use serde_json::json;

const CONFIG: &str = "com.yuos.LockScreen";

pub struct LockScreen;

impl Spec for LockScreen {
    const ID: &'static str = "lock-screen";
    const ICON: &'static str = "system-lock-screen-symbolic";

    fn title() -> String {
        fl!("lock-screen-page")
    }

    fn description() -> String {
        fl!("lock-screen-page-description")
    }

    fn rows() -> Vec<Row> {
        let lock_after = shell_config::get("general.idle.timeouts")
            .and_then(|t| t.as_array().cloned())
            .and_then(|t| {
                t.into_iter()
                    .find(|e| e["idleAction"] == "lock" && e["enabled"] == true)
            })
            .and_then(|e| e["timeout"].as_u64())
            .map_or_else(
                || fl!("lock-screen-never"),
                |s| fl!("lock-screen-minutes", minutes = (s / 60).to_string()),
            );
        vec![
            Row::info(fl!("lock-screen-after"), lock_after),
            Row::Note(fl!("lock-screen-after-note")),
            Row::shell_toggle(
                fl!("lock-screen-before-sleep"),
                "general.idle.lockBeforeSleep",
                true,
            ),
            Row::shell_toggle(
                fl!("lock-screen-audio"),
                "general.idle.inhibitWhenAudio",
                true,
            ),
            Row::shell_choice(
                fl!("lock-screen-notifications"),
                "notifs.lockScreen",
                vec![json!("Full"), json!("Private"), json!("Off")],
                vec![
                    fl!("lock-screen-notifications", "full"),
                    fl!("lock-screen-notifications", "private"),
                    fl!("lock-screen-notifications", "off"),
                ],
                json!("Private"),
            ),
            Row::text(
                fl!("lock-screen-hint"),
                Config::new(CONFIG, 1)
                    .and_then(|config| config.get::<String>("password_hint"))
                    .unwrap_or_default(),
                fl!("lock-screen-hint", "placeholder"),
                |hint| {
                    Config::new(CONFIG, 1)
                        .and_then(|config| config.set("password_hint", hint.trim()))
                        .map_err(|why| why.to_string())
                },
            ),
            Row::button(fl!("lock-screen-now"), || {
                shell_config::run("loginctl", &["lock-session"]).map(|_| String::new())
            }),
        ]
    }
}

pub type Page = crate::pages::extra::Page<LockScreen>;
