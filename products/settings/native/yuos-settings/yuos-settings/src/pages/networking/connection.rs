// SPDX-License-Identifier: GPL-3.0-only

//! Settings of one NetworkManager connection profile, edited through `nmcli`.

use std::collections::BTreeMap;
use std::sync::Mutex;

use crate::pages::extra::{Row, Spec};
use crate::shell_config;

pub struct ConnectionSettings;

static CURRENT: Mutex<String> = Mutex::new(String::new());

const FIELDS: &str = "connection.id,connection.type,connection.autoconnect,connection.metered,\
ipv4.method,ipv4.addresses,ipv4.gateway,ipv4.dns,ipv6.method,ipv6.dns,\
802-11-wireless.cloned-mac-address,802-3-ethernet.mtu,GENERAL.DEVICES,\
IP4.ADDRESS,IP4.GATEWAY,IP4.DNS,IP6.ADDRESS,IP6.DNS";

pub fn select(uuid: &str) {
    *CURRENT.lock().unwrap() = uuid.to_owned();
}

/// Terse `nmcli` output as a map; indexed keys like `IP4.ADDRESS[2]` are joined.
fn show(fields: &str, args: &[&str]) -> BTreeMap<String, String> {
    let mut command = vec!["-t", "--escape", "no", "-f", fields];
    command.extend_from_slice(args);
    let mut map = BTreeMap::<String, String>::new();
    for line in shell_config::run("nmcli", &command).unwrap_or_default().lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if value.is_empty() {
            continue;
        }
        let key = key.split('[').next().unwrap_or(key).to_owned();
        map.entry(key)
            .and_modify(|joined| *joined = format!("{joined}, {value}"))
            .or_insert_with(|| value.to_owned());
    }
    map
}

/// Change the profile and apply it to the adapter that is using it.
fn modify(uuid: &str, settings: &[(&str, &str)]) -> Result<(), String> {
    let mut args = vec!["connection", "modify", uuid];
    for (key, value) in settings {
        args.extend([*key, *value]);
    }
    shell_config::run("nmcli", &args)?;
    if let Some(device) = show("GENERAL.DEVICES", &["connection", "show", uuid]).remove("GENERAL.DEVICES")
        && shell_config::run("nmcli", &["device", "reapply", &device]).is_err()
    {
        shell_config::run("nmcli", &["connection", "up", uuid])?;
    }
    Ok(())
}

fn yes_no(on: bool) -> &'static str {
    if on { "yes" } else { "no" }
}

fn set_dns(uuid: &str, servers: &str, ipv6: bool) -> Result<(), String> {
    let (v6, v4): (Vec<&str>, Vec<&str>) = servers
        .split([',', ' '])
        .filter(|server| !server.is_empty())
        .partition(|server| server.contains(':'));
    let custom = yes_no(!v4.is_empty() || !v6.is_empty());
    let (v4, v6) = (v4.join(","), v6.join(","));
    let mut settings = vec![("ipv4.dns", v4.as_str()), ("ipv4.ignore-auto-dns", custom)];
    if ipv6 {
        settings.extend([("ipv6.dns", v6.as_str()), ("ipv6.ignore-auto-dns", custom)]);
    }
    modify(uuid, &settings)
}

impl Spec for ConnectionSettings {
    const ID: &'static str = "network-connection";
    const ICON: &'static str = "preferences-network-and-wireless-symbolic";

    fn title() -> String {
        fl!("network-connection")
    }

    fn description() -> String {
        fl!("network-connection-description")
    }

    fn rows() -> Vec<Row> {
        let uuid = CURRENT.lock().unwrap().clone();
        let conn = show(FIELDS, &["connection", "show", &uuid]);
        let Some(name) = conn.get("connection.id") else {
            return Vec::new();
        };
        let get = |key: &str| conn.get(key).cloned().unwrap_or_default();
        let kind = get("connection.type");
        let wifi = kind == "802-11-wireless";
        let ipv6 = !matches!(get("ipv6.method").as_str(), "disabled" | "ignore");
        let mut rows = vec![Row::Heading(name.clone())];

        if let Some(device) = conn.get("GENERAL.DEVICES") {
            let hw = show("GENERAL.HWADDR,CAPABILITIES.SPEED", &["device", "show", device]);
            let dns = [get("IP4.DNS"), get("IP6.DNS")]
                .into_iter()
                .filter(|dns| !dns.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            for (label, value) in [
                (fl!("network-ip-address"), get("IP4.ADDRESS")),
                (fl!("network-router"), get("IP4.GATEWAY")),
                (fl!("network-dns"), dns),
                (fl!("network-ipv6-address"), get("IP6.ADDRESS")),
                (fl!("network-mac-address"), hw.get("GENERAL.HWADDR").cloned().unwrap_or_default()),
                (fl!("network-speed"), hw.get("CAPABILITIES.SPEED").cloned().unwrap_or_default()),
            ] {
                if !value.is_empty() && value != "unknown" {
                    rows.push(Row::info(label, value));
                }
            }
        }

        let id = uuid.clone();
        rows.push(Row::toggle(
            fl!("network-autoconnect"),
            get("connection.autoconnect") == "yes",
            move |on| modify(&id, &[("connection.autoconnect", yes_no(on))]),
        ));
        let id = uuid.clone();
        rows.push(Row::toggle(
            fl!("network-metered"),
            get("connection.metered").ends_with("yes"),
            move |on| modify(&id, &[("connection.metered", yes_no(on))]),
        ));
        if wifi {
            let id = uuid.clone();
            rows.push(Row::toggle(
                fl!("network-private-address"),
                matches!(get("802-11-wireless.cloned-mac-address").as_str(), "stable" | "random"),
                move |on| {
                    let mac = if on { "stable" } else { "permanent" };
                    modify(&id, &[("802-11-wireless.cloned-mac-address", mac)])
                },
            ));
        }

        let manual = get("ipv4.method") == "manual";
        let (address, gateway) = (get("IP4.ADDRESS"), get("IP4.GATEWAY"));
        let id = uuid.clone();
        rows.push(Row::choice(
            fl!("network-configure-ipv4"),
            vec![fl!("network-automatic-dhcp"), fl!("network-manual")],
            Some(usize::from(manual)),
            move |index| match index {
                0 => modify(
                    &id,
                    &[("ipv4.method", "auto"), ("ipv4.addresses", ""), ("ipv4.gateway", "")],
                ),
                _ => {
                    let address = address.split(", ").next().unwrap_or_default();
                    modify(
                        &id,
                        &[("ipv4.method", "manual"), ("ipv4.addresses", address), ("ipv4.gateway", gateway.as_str())],
                    )
                }
            },
        ));
        if manual {
            let id = uuid.clone();
            rows.push(Row::text(
                fl!("network-ip-address"),
                get("ipv4.addresses"),
                "192.168.1.10/24".into(),
                move |address| {
                    let address = if address.contains('/') { address } else { format!("{address}/24") };
                    modify(&id, &[("ipv4.addresses", address.as_str())])
                },
            ));
            let id = uuid.clone();
            rows.push(Row::text(
                fl!("network-router"),
                get("ipv4.gateway"),
                "192.168.1.1".into(),
                move |gateway| modify(&id, &[("ipv4.gateway", gateway.as_str())]),
            ));
        }

        let servers = [get("ipv4.dns"), get("ipv6.dns")]
            .into_iter()
            .filter(|dns| !dns.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let id = uuid.clone();
        rows.push(Row::text(
            fl!("network-dns-servers"),
            servers,
            fl!("network-automatic"),
            move |servers| set_dns(&id, &servers, ipv6),
        ));

        let id = uuid.clone();
        rows.push(Row::choice(
            fl!("network-configure-ipv6"),
            vec![fl!("network-automatic"), fl!("network-off")],
            Some(usize::from(!ipv6)),
            move |index| {
                let method = if index == 0 { "auto" } else { "disabled" };
                modify(&id, &[("ipv6.method", method)])
            },
        ));

        if kind == "802-3-ethernet" {
            let mtu = get("802-3-ethernet.mtu");
            rows.push(Row::text(
                "MTU".into(),
                if mtu == "auto" || mtu == "0" { String::new() } else { mtu },
                fl!("network-automatic"),
                move |mtu| {
                    let mtu = if mtu.is_empty() { "0" } else { mtu.as_str() };
                    modify(&uuid, &[("802-3-ethernet.mtu", mtu)])
                },
            ));
        }
        rows
    }
}

pub type Page = crate::pages::extra::Page<ConnectionSettings>;
