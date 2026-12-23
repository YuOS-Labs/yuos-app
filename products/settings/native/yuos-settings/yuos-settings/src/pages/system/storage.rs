// SPDX-License-Identifier: GPL-3.0-only

use std::path::Path;

use serde_json::Value;

use crate::pages::extra::{Row, Spec};
use crate::shell_config;

pub struct Storage;

impl Spec for Storage {
    const ID: &'static str = "storage";
    const ICON: &'static str = "drive-harddisk-symbolic";

    fn title() -> String {
        fl!("storage")
    }

    fn description() -> String {
        fl!("storage-description")
    }

    fn rows() -> Vec<Row> {
        let mut rows = drives();
        let trash = dirs::data_dir().unwrap_or_default().join("Trash/files");
        let empty = std::fs::read_dir(&trash).map_or(true, |mut entries| entries.next().is_none());
        if empty {
            rows.push(Row::info(fl!("storage-trash"), fl!("storage-trash-empty")));
        } else {
            let size = shell_config::run("du", &["-sb", &trash.to_string_lossy()])
                .ok()
                .and_then(|out| out.split_whitespace().next()?.parse().ok())
                .unwrap_or(0);
            rows.push(Row::info(fl!("storage-trash"), bytes(size)));
            rows.push(Row::button(fl!("storage-empty-trash"), || {
                shell_config::run("gio", &["trash", "--empty"]).map(|_| String::new())
            }));
        }
        rows
    }
}

/// The startup disk, then the user's own drives; system partitions stay hidden.
fn drives() -> Vec<Row> {
    let inventory: Value = shell_config::run(
        "lsblk",
        &["-Jlb", "-o", "LABEL,FSSIZE,FSUSED,MOUNTPOINTS"],
    )
    .ok()
    .and_then(|out| serde_json::from_str(&out).ok())
    .unwrap_or_default();
    let mut rows = Vec::new();
    for device in inventory["blockdevices"].as_array().into_iter().flatten() {
        let mounts: Vec<&Path> = device["mountpoints"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(Path::new)
            .collect();
        let startup = mounts.contains(&Path::new("/"));
        let own = ["/media", "/run/media", "/mnt"]
            .iter()
            .any(|dir| mounts.iter().any(|mount| mount.starts_with(dir)));
        if !startup && !own {
            continue;
        }
        let (Some(size), Some(used)) = (device["fssize"].as_u64(), device["fsused"].as_u64())
        else {
            continue;
        };
        let name = if startup {
            "Yu OS".to_owned()
        } else {
            match device["label"].as_str().map(str::trim) {
                Some(label) if !label.is_empty() => label.to_owned(),
                _ => fl!("storage-untitled"),
            }
        };
        let row = Row::meter(
            name,
            fl!("storage-usage", used = bytes(used), size = bytes(size)),
            used as f32 / size.max(1) as f32,
        );
        rows.insert(if startup { 0 } else { rows.len() }, row);
    }
    rows
}

/// Decimal sizes as macOS shows them, e.g. `57.5 GB`, `1 TB`.
fn bytes(count: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if count < 1000 {
        return fl!("storage-bytes", count = count);
    }
    let mut value = count as f64 / 1000.0;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    let value = format!("{value:.1}");
    format!("{} {}", value.trim_end_matches(".0"), UNITS[unit])
}

pub type Page = crate::pages::extra::Page<Storage>;
