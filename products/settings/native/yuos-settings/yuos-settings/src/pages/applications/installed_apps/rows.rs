// SPDX-License-Identifier: GPL-3.0-only

//! The rows of the installed-apps list: which launchers stand for one app,
//! what an uninstall from each row acts on, and what the row may say about it.
//! Everything comes from what the page read and from the broker's answers; a
//! row never decides for itself that an app may be removed.

use std::collections::{HashMap, HashSet};

use super::visibility::{self, Entry, Scope};

/// The packages that install a launcher in front of another package's app.
const DESKTOP_PACKAGES: [&str; 2] = ["yuos-desktop", "yuos-desktop-ubuntu"];

/// The broker's answer about one package, in the shape `yuos_sdk::packages`
/// gives it. The page converts, so this file compiles with `rustc` alone.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Answer {
    Yes,
    No {
        reason: Reason,
        required_by: Vec<String>,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reason {
    Component,
    Required,
    Essential,
    Unknown,
    Absent,
}

/// Why a row has no Uninstall button. Each is one sentence of its own.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Blocked {
    /// The desktop component needs the package.
    Desktop,
    /// It is a system component, or another part of Yu OS needs it.
    System,
    /// The broker could not say.
    Unconfirmed,
}

/// One launcher as the page read it from disk.
#[derive(Clone, Debug)]
pub struct Launcher {
    /// Compared exactly. An entry with an empty ID is never shown.
    pub desktop_id: String,
    pub scope: Scope,
    /// Lookup precedence within the scope: the lower rank wins.
    pub rank: usize,
    pub hidden: bool,
    pub no_display: bool,
    pub launchable: bool,
    pub name: String,
    pub icon: String,
    /// The package that installed this file, when the OS knows it.
    pub package: Option<String>,
    /// `flatpak:<user|system>:<id>` for a Flatpak deployment.
    pub flatpak: Option<String>,
}

/// An installed Yu OS App, whether or not its package has a launcher.
#[derive(Clone, Debug)]
pub struct YuApp {
    pub id: String,
    pub name: String,
    pub package: String,
}

/// One line of the list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub icon: String,
    /// The package or Flatpak deployment an uninstall acts on. `None` when no
    /// one owns the launcher: the row is shown and offers nothing.
    pub target: Option<String>,
    /// Other apps that an uninstall from this row takes with it.
    pub also: Vec<String>,
    /// Why the row has no Uninstall button.
    pub blocked: Option<Blocked>,
}

impl Row {
    /// Whether the row offers an Uninstall button.
    pub fn removable(&self) -> bool {
        self.blocked.is_none() && self.target.is_some()
    }
}

impl Launcher {
    /// Whether this launcher is found before `other` for the same app, and so
    /// stands in front of it: same scope, same desktop ID, lower rank.
    fn masks(&self, other: &Launcher) -> bool {
        self.scope == other.scope && self.desktop_id == other.desktop_id && self.rank < other.rank
    }
}

impl Answer {
    /// `None` when the package may be removed, otherwise the one reason a row
    /// shows.
    fn blocked(&self) -> Option<Blocked> {
        match self {
            Answer::Yes => None,
            Answer::No {
                reason,
                required_by,
            } => Some(reason_of(reason, required_by)),
        }
    }
}

/// The one sentence a row shows for a refusal. `desktop` in `required_by` is
/// the desktop component.
fn reason_of(reason: &Reason, required_by: &[String]) -> Blocked {
    match reason {
        Reason::Unknown | Reason::Absent => Blocked::Unconfirmed,
        Reason::Required if required_by.iter().any(|name| name == "desktop") => Blocked::Desktop,
        _ => Blocked::System,
    }
}

/// What an uninstall from the launcher at `index` acts on: its Flatpak
/// deployment, or a package.
///
/// Yu OS's desktop package installs a launcher in front of another package's
/// launcher when an app should open its own way, as it does for the browser.
/// The row shows the desktop's name and icon but manages the package behind
/// it. When the launchers behind it do not name one other package, nothing is
/// guessed: the row keeps its own package, or offers nothing.
fn target(launchers: &[Launcher], index: usize) -> Option<String> {
    let shown = &launchers[index];
    if let Some(flatpak) = &shown.flatpak {
        return Some(flatpak.clone());
    }
    let own = shown.package.as_deref()?;
    if !DESKTOP_PACKAGES.contains(&own) {
        return Some(own.to_string());
    }
    let behind: HashSet<&str> = launchers
        .iter()
        .filter(|launcher| shown.masks(launcher))
        .filter_map(|launcher| launcher.package.as_deref())
        .filter(|package| !DESKTOP_PACKAGES.contains(package))
        .collect();
    match behind.len() {
        0 => Some(own.to_string()),
        1 => behind.into_iter().next().map(str::to_string),
        _ => None,
    }
}

/// The rows to show, in the order to show them: one per visible launcher,
/// then one for each Yu OS App whose package has no launcher at all.
pub fn rows(launchers: &[Launcher], apps: &[YuApp]) -> Vec<Row> {
    let mut entries: Vec<Entry<'_>> = Vec::with_capacity(launchers.len());
    for launcher in launchers {
        entries.push(Entry {
            desktop_id: &launcher.desktop_id,
            scope: launcher.scope,
            rank: launcher.rank,
            hidden: launcher.hidden,
            no_display: launcher.no_display,
            launchable: launcher.launchable,
        });
    }
    let mut rows: Vec<Row> = Vec::new();
    for index in visibility::visible(&entries) {
        let launcher = &launchers[index];
        rows.push(Row {
            id: launcher.desktop_id.clone(),
            name: launcher.name.clone(),
            icon: launcher.icon.clone(),
            target: target(launchers, index),
            also: Vec::new(),
            blocked: None,
        });
    }
    // A Yu OS App whose package already stands behind a row gets no row of its
    // own; it is named where an uninstall would take it. Neither does one whose
    // package has a launcher that is not shown: hiding it was a choice.
    let managed: HashSet<String> = rows
        .iter()
        .filter_map(|row| row.target.clone())
        .chain(
            launchers
                .iter()
                .filter_map(|launcher| launcher.package.clone()),
        )
        .collect();
    let mut covered: Vec<&YuApp> = Vec::new();
    for app in apps {
        if managed.contains(&app.package) {
            covered.push(app);
        } else {
            rows.push(Row {
                id: app.id.clone(),
                name: app.name.clone(),
                icon: "application-x-executable".to_string(),
                target: Some(app.package.clone()),
                also: Vec::new(),
                blocked: None,
            });
        }
    }
    rows.sort_by_key(|row| (row.name.to_lowercase(), row.id.clone()));
    covered.sort_by_key(|app| app.name.to_lowercase());

    // What an uninstall takes with it: the package's other rows, then the Yu
    // OS Apps behind one of them. An App named like the row is that row's own
    // app, shown by its launcher, so it is not listed again.
    let also: Vec<Vec<String>> = rows
        .iter()
        .map(|row| {
            let Some(target) = row.target.as_deref() else {
                return Vec::new();
            };
            let mut names: Vec<String> = rows
                .iter()
                .filter(|other| other.target.as_deref() == Some(target) && other.id != row.id)
                .map(|other| other.name.clone())
                .collect();
            names.extend(
                covered
                    .iter()
                    .filter(|app| app.package == target && app.name != row.name)
                    .map(|app| app.name.clone()),
            );
            names
        })
        .collect();
    for (row, names) in rows.iter_mut().zip(also) {
        row.also = names;
    }
    rows
}

/// Records why each row the broker refused has no Uninstall button. A target
/// the broker did not answer about counts as unconfirmed.
pub fn block(rows: &mut [Row], answers: &HashMap<String, Answer>) {
    for row in rows {
        row.blocked = match row.target.as_deref() {
            None => None,
            Some(target) => match answers.get(target) {
                Some(answer) => answer.blocked(),
                None => Some(Blocked::Unconfirmed),
            },
        };
    }
}
