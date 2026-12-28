// SPDX-License-Identifier: GPL-3.0-only

//! Apps that open only with the sign-in password. The desktop reads what is chosen here, and asks.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use freedesktop_desktop_entry::{Iter, current_desktop, default_paths};

use crate::pages::extra::{Row, Spec};

pub struct AppLock;

impl Spec for AppLock {
    const ID: &'static str = "app-lock";
    const ICON: &'static str = "system-lock-screen-symbolic";

    fn title() -> String {
        fl!("app-lock")
    }

    fn description() -> String {
        fl!("app-lock", "description")
    }

    fn rows() -> Vec<Row> {
        let chosen = chosen();
        let mut rows = vec![Row::Note(fl!("app-lock", "note"))];
        for app in apps() {
            let App {
                id,
                name,
                icon,
                always,
            } = app;
            rows.push(Row::App {
                icon,
                label: name.clone(),
                value: always || chosen.contains(&id),
                set: if always {
                    None
                } else {
                    Some(Arc::new(move |on| lock(&id, &name, on)))
                },
            });
            if always {
                rows.push(Row::Note(fl!("app-lock", "always")));
            }
        }
        rows
    }
}

struct App {
    id: String,
    name: String,
    icon: String,
    /// It asks for the password itself.
    always: bool,
}

/// The Apps with a window, by name. Those that always ask come first.
fn apps() -> Vec<App> {
    let locales = crate::localize::desktop_languages();
    let here = current_desktop().unwrap_or_default();
    let names_us = |desktops: Option<Vec<&str>>| {
        desktops.map(|all| {
            all.iter()
                .any(|name| here.iter().any(|own| own.eq_ignore_ascii_case(name)))
        })
    };
    let mut apps = BTreeMap::new();
    for entry in Iter::new(default_paths()).entries(Some(&locales)) {
        // Yu answers without its window too, and a terminal program opens in the terminal's.
        if entry.no_display()
            || entry.hidden()
            || entry.terminal()
            || entry.exec().is_none()
            || entry.appid == "com.yuos.Agent"
            || names_us(entry.only_show_in()) == Some(false)
            || names_us(entry.not_show_in()) == Some(true)
        {
            continue;
        }
        let Some(name) = entry.name(&locales) else {
            continue;
        };
        apps.entry(entry.appid.clone()).or_insert_with(|| App {
            id: entry.appid.clone(),
            name: name.into_owned(),
            icon: entry
                .icon()
                .unwrap_or("application-x-executable")
                .to_owned(),
            always: entry
                .categories()
                .is_some_and(|all| all.contains(&"X-YuOS-Locked")),
        });
    }
    let mut apps: Vec<App> = apps.into_values().collect();
    apps.sort_by_key(|app| (!app.always, app.name.to_lowercase()));
    apps
}

fn path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_default()
        .join(".config/yuos/app-locks.json")
}

fn chosen() -> Vec<String> {
    std::fs::read(path())
        .ok()
        .and_then(|file| serde_json::from_slice(&file).ok())
        .unwrap_or_default()
}

/// Only the owner may take a lock off.
fn lock(id: &str, name: &str, on: bool) -> Result<(), String> {
    if !on && !yuos_sdk::gui::confirm_owner(&fl!("app-lock", "confirm", name = name))? {
        return Ok(());
    }
    let mut ids = chosen();
    ids.retain(|own| own != id);
    if on {
        ids.push(id.to_owned());
    }
    save(&ids).map_err(|why| why.to_string())
}

fn save(ids: &[String]) -> std::io::Result<()> {
    let path = path();
    let temporary = path.with_extension("json.tmp");
    if let Some(directory) = path.parent() {
        std::fs::create_dir_all(directory)?;
    }
    std::fs::write(&temporary, serde_json::to_vec_pretty(ids)?)?;
    std::fs::rename(&temporary, &path)
}

pub type Page = crate::pages::extra::Page<AppLock>;
