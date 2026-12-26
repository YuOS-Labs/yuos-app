// SPDX-License-Identifier: GPL-3.0-only

use std::sync::Mutex;

use crate::pages::extra::{Row, Spec};
use crate::shell_config;

pub struct Printers;

/// The printers the last search came back with.
static FOUND: Mutex<Option<Vec<Device>>> = Mutex::new(None);

struct Printer {
    name: String,
    title: String,
    status: String,
    /// CUPS put it here by itself and would again.
    automatic: bool,
}

#[derive(Clone, Default)]
struct Device {
    uri: String,
    title: String,
    model: String,
    id: String,
}

/// Runs a CUPS command in English, because its answers are read below.
fn cups(program: &str, args: &[&str]) -> Result<String, String> {
    shell_config::run("env", &[&["LC_ALL=C", program], args].concat())
}

fn printers() -> Vec<Printer> {
    let mut printers: Vec<Printer> = Vec::new();
    for line in cups("lpstat", &["-l", "-p"]).unwrap_or_default().lines() {
        if let Some((name, status)) = line
            .strip_prefix("printer ")
            .and_then(|rest| rest.split_once(' '))
        {
            let status = status.split('.').next().unwrap_or(status);
            printers.push(Printer {
                name: name.to_owned(),
                title: name.to_owned(),
                status: match status.trim().trim_start_matches("is ") {
                    s if s.starts_with("idle") => fl!("printers-state", "idle"),
                    s if s.starts_with("now printing") => fl!("printers-state", "printing"),
                    s if s.starts_with("disabled") => fl!("printers-state", "paused"),
                    s => s.to_owned(),
                },
                automatic: cups("lpoptions", &["-p", name])
                    .is_ok_and(|options| options.contains("cups-browsed=true")),
            });
        } else if let Some(title) = line.trim().strip_prefix("Description: ")
            && let Some(printer) = printers.last_mut()
        {
            printer.title = title.to_owned();
        }
    }
    printers
}

fn default_printer() -> Option<String> {
    cups("lpstat", &["-d"])
        .ok()?
        .split_once(": ")
        .map(|(_, name)| name.trim().to_owned())
}

/// What CUPS may call a printer.
fn queue(title: &str) -> String {
    title
        .split(|c: char| !c.is_alphanumeric() && c != '-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("_")
}

fn search() -> Result<Vec<Device>, String> {
    let mut devices = Vec::new();
    for device in cups("/usr/sbin/lpinfo", &["-l", "-v"])?.split("Device: ") {
        let mut found = Device::default();
        for line in device.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim().to_owned();
            match key.trim() {
                "uri" => found.uri = value,
                "info" => found.title = value,
                "make-and-model" => found.model = value,
                "device-id" => found.id = value,
                _ => {}
            }
        }
        // The rest are ways to connect, not printers.
        if found.uri.contains(":/") && !found.uri.starts_with("cups-brf:") {
            devices.push(found);
        }
    }
    let known = cups("lpstat", &["-v"]).unwrap_or_default();
    let names = printers();
    devices.retain(|device| {
        !known.lines().any(|line| line.ends_with(&device.uri))
            && !names.iter().any(|known| known.name == queue(&device.title))
    });
    Ok(devices)
}

fn install(title: &str, uri: &str, driver: &str) -> Result<(), String> {
    let mut name = queue(title);
    let taken = printers();
    while name.is_empty() || taken.iter().any(|printer| printer.name == name) {
        name.push_str("_2");
    }
    let added = cups(
        "/usr/sbin/lpadmin",
        &["-p", &name, "-D", title, "-v", uri, "-m", driver, "-E"],
    );
    if let Err(error) = added {
        // It stays behind when the printer didn't answer.
        let _ = cups("/usr/sbin/lpadmin", &["-x", &name]);
        return Err(error);
    }
    if default_printer().is_none() {
        cups("lpoptions", &["-d", &name])?;
    }
    Ok(())
}

fn add(device: &Device) -> Result<(), String> {
    if device.uri.starts_with("ipp") || device.uri.contains("._ipp") {
        return install(&device.title, &device.uri, "everywhere");
    }
    let model = device.model.trim_end_matches(" Series");
    let driver = [
        ("--device-id", device.id.as_str()),
        ("--make-and-model", model),
    ]
    .into_iter()
    .filter(|(_, value)| !value.is_empty())
    .find_map(|(by, value)| {
        let drivers = cups("/usr/sbin/lpinfo", &[by, value, "-m"]).ok()?;
        let best = drivers.split_whitespace().next()?;
        (best != "everywhere").then(|| best.to_owned())
    })
    .ok_or_else(|| fl!("printers-no-driver"))?;
    install(&device.title, &device.uri, &driver)
}

/// Adds the printer at a network address.
fn add_address(address: &str) -> Result<(), String> {
    // It answers with one line: class, URI, "model", "title", "device ID".
    let answer = shell_config::run("/usr/lib/cups/backend/snmp", &[address]).unwrap_or_default();
    let quoted: Vec<&str> = answer.split('"').collect();
    let device = match (answer.split_whitespace().nth(1), &quoted[..]) {
        (Some(uri), &[_, model, _, title, _, id, ..]) => Some(Device {
            uri: uri.to_owned(),
            title: title.to_owned(),
            model: model.to_owned(),
            id: id.to_owned(),
        }),
        _ => None,
    };
    let title = device.as_ref().map_or(address, |device| &device.title);
    install(title, &format!("ipp://{address}/ipp/print"), "everywhere")
        .or_else(|error| add(&device.ok_or(error)?))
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
        let printers = printers();
        let mut rows = Vec::new();
        for printer in &printers {
            let (title, status) = (printer.title.clone(), printer.status.clone());
            let name = printer.name.clone();
            rows.push(if printer.automatic {
                Row::info(title, status)
            } else {
                Row::action(title, status, fl!("printers-remove"), move || {
                    cups("/usr/sbin/lpadmin", &["-x", &name])
                })
            });
        }
        if printers.is_empty() {
            rows.push(Row::Note(fl!("printers-none")));
        } else {
            let selected =
                default_printer().and_then(|d| printers.iter().position(|p| p.name == d));
            let (names, titles): (Vec<_>, Vec<_>) =
                printers.into_iter().map(|p| (p.name, p.title)).unzip();
            rows.push(Row::choice(
                fl!("printers-default"),
                titles,
                selected,
                move |index| cups("lpoptions", &["-d", &names[index]]).map(|_| ()),
            ));
            rows.push(Row::button(fl!("printers-test-page"), || {
                let printer = default_printer().ok_or_else(|| fl!("printers-no-default"))?;
                cups("lp", &["-d", &printer, "/usr/share/cups/data/testprint"])
                    .map(|_| String::new())
            }));
        }

        rows.push(Row::Heading(fl!("printers-add")));
        if let Some(found) = &*FOUND.lock().unwrap() {
            for device in found {
                let title = device.title.clone();
                let model = Some(device.model.clone()).filter(|model| *model != title);
                let device = device.clone();
                rows.push(Row::action(
                    title,
                    model.unwrap_or_default(),
                    fl!("printers-add", "button"),
                    move || {
                        add(&device)?;
                        if let Some(found) = &mut *FOUND.lock().unwrap() {
                            found.retain(|other| other.uri != device.uri);
                        }
                        Ok(String::new())
                    },
                ));
            }
            if found.is_empty() {
                rows.push(Row::Note(fl!("printers-none-found")));
            }
        }
        rows.push(Row::button(fl!("printers-search"), || {
            let found = search()?;
            *FOUND.lock().unwrap() = Some(found);
            Ok(String::new())
        }));
        rows.push(Row::text(
            fl!("printers-address"),
            "",
            "192.168.1.20".to_owned(),
            |address| match address.as_str() {
                "" => Ok(()),
                address => add_address(address),
            },
        ));
        rows
    }
}

pub type Page = crate::pages::extra::Page<Printers>;
