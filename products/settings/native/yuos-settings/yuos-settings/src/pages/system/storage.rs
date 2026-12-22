// SPDX-License-Identifier: GPL-3.0-only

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
        let mut rows = Vec::new();
        let df = shell_config::run(
            "df",
            &[
                "-B1",
                "--output=source,size,used,target",
                "-t", "ext4", "-t", "btrfs", "-t", "xfs", "-t", "vfat",
                "-t", "exfat", "-t", "ntfs3", "-t", "f2fs",
            ],
        )
        .unwrap_or_default();
        let mut seen = Vec::new();
        for line in df.lines().skip(1) {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let [source, size, used, ref mount @ ..] = fields[..] else {
                continue;
            };
            let mount = mount.join(" ");
            // The startup disk and the user's own drives; system partitions stay hidden.
            let name = if mount == "/" {
                "Yu OS".to_owned()
            } else if ["/media/", "/run/media/", "/mnt/"].iter().any(|dir| mount.starts_with(dir)) {
                mount.rsplit('/').next().unwrap_or_default().to_owned()
            } else {
                continue;
            };
            let (Ok(size), Ok(used)) = (size.parse::<u64>(), used.parse::<u64>()) else {
                continue;
            };
            if size == 0 || seen.contains(&source) {
                continue;
            }
            seen.push(source);
            rows.push(Row::meter(
                name,
                fl!("storage-usage", used = bytes(used), size = bytes(size)),
                used as f32 / size as f32,
            ));
        }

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

/// Decimal sizes as macOS shows them, e.g. `57.5 GB`, `1 TB`.
fn bytes(count: u64) -> String {
    const UNITS: [&str; 5] = ["bytes", "KB", "MB", "GB", "TB"];
    let mut value = count as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    let value = format!("{value:.1}");
    format!("{} {}", value.trim_end_matches(".0"), UNITS[unit])
}

pub type Page = crate::pages::extra::Page<Storage>;
