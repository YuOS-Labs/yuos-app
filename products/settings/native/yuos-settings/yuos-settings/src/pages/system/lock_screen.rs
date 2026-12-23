// SPDX-License-Identifier: GPL-3.0-only

use crate::owner_config::{Config, ConfigGet, ConfigSet};
use crate::pages::extra::{Row, Spec};
use crate::shell_config;
use cosmic::cosmic_config::CosmicConfigEntry;
use cosmic_idle_config::CosmicIdleConfig;
use serde_json::json;

const CONFIG: &str = "com.yuos.LockScreen";
const IDLE: &str = "com.yuos.Idle";

const MINUTE: u32 = 60_000;
const HOUR: u32 = 60 * MINUTE;

static DISPLAY_OFF: &[Option<u32>] = &[
    Some(MINUTE),
    Some(2 * MINUTE),
    Some(5 * MINUTE),
    Some(10 * MINUTE),
    Some(15 * MINUTE),
    Some(30 * MINUTE),
    Some(HOUR),
    None,
];

static REQUIRE_PASSWORD: &[Option<u32>] = &[
    Some(0),
    Some(5_000),
    Some(MINUTE),
    Some(5 * MINUTE),
    Some(15 * MINUTE),
    Some(HOUR),
    Some(8 * HOUR),
    None,
];

fn duration_label(ms: Option<u32>) -> String {
    match ms {
        None => fl!("never"),
        Some(0) => fl!("lock-screen-immediately"),
        Some(ms) if ms < MINUTE => fl!("x-seconds", number = u64::from(ms / 1000)),
        Some(ms) if ms % HOUR == 0 => fl!("x-hours", number = u64::from(ms / HOUR)),
        Some(ms) => fl!("x-minutes", number = u64::from(ms / MINUTE)),
    }
}

fn idle_choice(
    label: String,
    key: &'static str,
    values: &'static [Option<u32>],
    current: Option<u32>,
) -> Row {
    Row::choice(
        label,
        values.iter().copied().map(duration_label).collect(),
        values.iter().position(|value| *value == current),
        move |index| {
            Config::new(IDLE, 1)
                .and_then(|config| config.set(key, values[index]))
                .map_err(|why| why.to_string())?;
            shell_config::sync_idle()
        },
    )
}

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
        let idle = Config::new(IDLE, 1).ok();
        let screen_off = idle.as_ref().map_or(Some(15 * MINUTE), |config| {
            CosmicIdleConfig::get_entry(config)
                .unwrap_or_else(|(_, idle)| idle)
                .screen_off_time
        });
        let lock_delay = idle
            .and_then(|config| config.get::<Option<u32>>("lock_delay").ok())
            .unwrap_or(Some(0));
        vec![
            idle_choice(
                fl!("lock-screen-display-off"),
                "screen_off_time",
                DISPLAY_OFF,
                screen_off,
            ),
            idle_choice(
                fl!("lock-screen-require-password"),
                "lock_delay",
                REQUIRE_PASSWORD,
                lock_delay,
            ),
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
