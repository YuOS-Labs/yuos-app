// SPDX-License-Identifier: GPL-3.0-only

use serde::Deserialize;
use serde_json::{Value, json};

use crate::pages::extra::{Row, Spec};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChargeMode {
    Full,
    Adaptive,
    Limit80,
}

impl ChargeMode {
    pub fn label(self) -> String {
        match self {
            Self::Full => fl!("battery-charge-full"),
            Self::Adaptive => fl!("battery-charge-adaptive"),
            Self::Limit80 => fl!("battery-charge-limit-80"),
        }
    }

    fn action(self) -> &'static str {
        match self {
            Self::Full => "battery-charge-full",
            Self::Adaptive => "battery-charge-adaptive",
            Self::Limit80 => "battery-charge-limit-80",
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ChargeStatus {
    pub supported: bool,
    pub mode: Option<ChargeMode>,
    pub available_modes: Vec<ChargeMode>,
}

fn call_charge_sync(action: &str) -> Result<ChargeStatus, String> {
    let value = yuos_sdk::yu_call_json_with_binary(
        "/usr/local/bin/yu",
        "settings",
        "system",
        ["__system-settings", action],
    )
    .map_err(|why| why.to_string())?;
    serde_json::from_value(value).map_err(|why| why.to_string())
}

async fn call_charge_async(action: &str) -> Result<ChargeStatus, String> {
    let value = yuos_sdk::yu_call_json_async_with_binary(
        "/usr/local/bin/yu",
        "settings",
        "system",
        ["__system-settings", action],
    )
    .await
    .map_err(|why| why.to_string())?;
    serde_json::from_value(value).map_err(|why| why.to_string())
}

pub fn charge_status_sync() -> Result<ChargeStatus, String> {
    call_charge_sync("battery-charge-status")
}

pub fn set_charge_mode_sync(mode: ChargeMode) -> Result<ChargeStatus, String> {
    call_charge_sync(mode.action())
}

pub async fn charge_status_async() -> Result<ChargeStatus, String> {
    call_charge_async("battery-charge-status").await
}

pub async fn set_charge_mode_async(mode: ChargeMode) -> Result<ChargeStatus, String> {
    call_charge_async(mode.action()).await
}

pub struct Battery;

fn battery_dir() -> Option<std::path::PathBuf> {
    std::fs::read_dir("/sys/class/power_supply")
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .find(|path| {
            std::fs::read_to_string(path.join("type")).is_ok_and(|t| t.trim() == "Battery")
        })
}

fn read(dir: &std::path::Path, name: &str) -> Option<String> {
    std::fs::read_to_string(dir.join(name))
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn number(dir: &std::path::Path, name: &str) -> Option<f64> {
    read(dir, name)?.parse().ok()
}

const WARN_LEVELS: [u8; 5] = [0, 10, 15, 20, 30];

impl Spec for Battery {
    const ID: &'static str = "battery";
    const ICON: &'static str = "battery-good-symbolic";

    fn title() -> String {
        fl!("battery-page")
    }

    fn description() -> String {
        fl!("battery-page-description")
    }

    fn rows() -> Vec<Row> {
        let mut rows = Vec::new();
        if let Some(dir) = battery_dir() {
            let full = number(&dir, "energy_full").or_else(|| number(&dir, "charge_full"));
            let design =
                number(&dir, "energy_full_design").or_else(|| number(&dir, "charge_full_design"));
            if let (Some(full), Some(design)) = (full, design)
                && design > 0.0
            {
                rows.push(Row::info(
                    fl!("battery-health"),
                    format!("{:.0}%", (full / design * 100.0).min(100.0)),
                ));
            }
            if let Some(cycles) = read(&dir, "cycle_count").filter(|c| c != "0") {
                rows.push(Row::info(fl!("battery-cycles"), cycles));
            }
            if let Some(status) = read(&dir, "status") {
                let status = match status.as_str() {
                    "Charging" => fl!("battery-status", "charging"),
                    "Discharging" => fl!("battery-status", "discharging"),
                    "Full" => fl!("battery-status", "full"),
                    "Not charging" => fl!("battery-status", "not-charging"),
                    _ => status,
                };
                rows.push(Row::info(fl!("battery-status"), status));
            }
            let model = [read(&dir, "manufacturer"), read(&dir, "technology")]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · ");
            if !model.is_empty() {
                rows.push(Row::info(fl!("battery-model"), model));
            }
            if let Ok(charge) = charge_status_sync()
                && charge.supported
                && !charge.available_modes.is_empty()
            {
                let modes = charge.available_modes;
                let selected = charge
                    .mode
                    .and_then(|mode| modes.iter().position(|&m| m == mode));
                let labels = modes.iter().map(|m| m.label()).collect();
                rows.push(Row::choice(
                    fl!("battery-charge-limit"),
                    labels,
                    selected,
                    move |index| set_charge_mode_sync(modes[index]).map(|_| ()),
                ));
            }
        } else {
            rows.push(Row::Note(fl!("battery-none")));
        }

        let current = crate::shell_config::get("general.battery.warnLevels")
            .and_then(|levels| levels.as_array().cloned())
            .map_or(Some(3), |levels| {
                let level = levels
                    .iter()
                    .filter(|l| !l["critical"].as_bool().unwrap_or(false))
                    .filter_map(|l| l["level"].as_u64())
                    .max()
                    .unwrap_or(0);
                WARN_LEVELS.iter().position(|w| u64::from(*w) == level)
            });
        let labels = WARN_LEVELS
            .iter()
            .map(|level| {
                if *level == 0 {
                    fl!("battery-warning-off")
                } else {
                    format!("{level}%")
                }
            })
            .collect();
        rows.push(Row::choice(
            fl!("battery-warning"),
            labels,
            current,
            |index| {
                let level = WARN_LEVELS[index];
                let levels: Value = if level == 0 {
                    json!([])
                } else {
                    json!([
                        {"level": level, "message": fl!("battery-warning", "soon"), "icon": "battery_android_frame_2"},
                        {"level": 5, "message": fl!("battery-warning", "now"), "icon": "battery_android_alert", "critical": true}
                    ])
                };
                crate::shell_config::set("general.battery.warnLevels", levels)
            },
        ));
        rows.push(Row::shell_toggle(
            fl!("battery-charger-toasts"),
            "utilities.toasts.chargingChanged",
            true,
        ));
        rows
    }
}

pub type Page = crate::pages::extra::Page<Battery>;
