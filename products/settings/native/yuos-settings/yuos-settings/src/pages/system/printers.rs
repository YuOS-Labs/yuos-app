// SPDX-License-Identifier: GPL-3.0-only

use crate::pages::extra::{Row, Spec};
use crate::shell_config;

pub struct Printers;

/// `lpstat` in English, because its answers are read below.
fn lpstat(option: &str) -> Result<String, String> {
    shell_config::run("env", &["LC_ALL=C", "lpstat", option])
}

fn printers() -> Vec<String> {
    lpstat("-e")
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

fn default_printer() -> Option<String> {
    lpstat("-d")
        .ok()?
        .split_once(": ")
        .map(|(_, name)| name.trim().to_owned())
}

impl Spec for Printers {
    const ID: &'static str = "printers";
    const ICON: &'static str = "printer-symbolic";

    fn title() -> String {
        fl!("printers")
    }

    fn description() -> String {
        fl!("printers-description")
    }

    fn rows() -> Vec<Row> {
        let names = printers();
        let mut rows = Vec::new();
        if names.is_empty() {
            rows.push(Row::Note(fl!("printers-none")));
        } else {
            for line in lpstat("-p").unwrap_or_default().lines() {
                if let Some(rest) = line.strip_prefix("printer ") {
                    if let Some((name, status)) = rest.split_once(' ') {
                        let status = status.split('.').next().unwrap_or(status);
                        let status = match status.trim().trim_start_matches("is ") {
                            s if s.starts_with("idle") => fl!("printers-state", "idle"),
                            s if s.starts_with("now printing") => fl!("printers-state", "printing"),
                            s if s.starts_with("disabled") => fl!("printers-state", "paused"),
                            s => s.to_owned(),
                        };
                        rows.push(Row::info(name.to_owned(), status));
                    }
                }
            }
            let selected = default_printer().and_then(|d| names.iter().position(|n| *n == d));
            let options = names.clone();
            rows.push(Row::choice(
                fl!("printers-default"),
                options,
                selected,
                move |index| {
                    shell_config::run("lpoptions", &["-d", &names[index]]).map(|_| ())
                },
            ));
            rows.push(Row::button(fl!("printers-test-page"), || {
                let printer = default_printer().ok_or_else(|| fl!("printers-no-default"))?;
                shell_config::run(
                    "lp",
                    &["-d", &printer, "/usr/share/cups/data/testprint"],
                )
            }));
        }
        rows.push(Row::button(fl!("printers-add"), || {
            std::process::Command::new("system-config-printer")
                .spawn()
                .map(|_| String::new())
                .map_err(|e| e.to_string())
        }));
        rows
    }
}

pub type Page = crate::pages::extra::Page<Printers>;
