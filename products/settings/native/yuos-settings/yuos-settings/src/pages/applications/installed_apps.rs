// SPDX-License-Identifier: GPL-3.0-only

mod rows;
mod visibility;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use cosmic::iced::{Alignment, Length};
use cosmic::widget::{button, icon};
use cosmic::{Apply, Element, Task, widget};
use slotmap::{Key, SlotMap};
use yuos_sdk::packages::Removable;
use yuos_settings_page::section::Entity;
use yuos_settings_page::{self as page, Content, Info, Section};

use crate::localize::manifest_text;
use crate::widget::text;

use rows::{Answer, Blocked, Launcher, Row, YuApp};
use visibility::Scope;

// The broker's answer in the terms the list reads.
impl From<Removable> for Answer {
    fn from(removable: Removable) -> Self {
        match removable {
            Removable::Yes => Self::Yes,
            Removable::No {
                reason,
                required_by,
            } => Self::No {
                reason: reason.into(),
                required_by,
            },
        }
    }
}

impl From<yuos_sdk::packages::Reason> for rows::Reason {
    fn from(reason: yuos_sdk::packages::Reason) -> Self {
        match reason {
            yuos_sdk::packages::Reason::Component => Self::Component,
            yuos_sdk::packages::Reason::Required => Self::Required,
            yuos_sdk::packages::Reason::Essential => Self::Essential,
            yuos_sdk::packages::Reason::Unknown => Self::Unknown,
            yuos_sdk::packages::Reason::Absent => Self::Absent,
        }
    }
}

/// A Yu OS App that has a window.
#[derive(Clone, Debug)]
pub struct DesktopApp {
    pub id: String,
    pub name: String,
    pub icon: String,
}

#[derive(Clone, Debug)]
pub enum Message {
    Loaded(Vec<Row>),
    Uninstall(usize),
    Confirm,
    Cancel,
    Removed(String, Result<(), String>),
}

impl From<Message> for crate::app::Message {
    fn from(message: Message) -> Self {
        crate::pages::Message::InstalledApps(message).into()
    }
}

impl From<Message> for crate::pages::Message {
    fn from(message: Message) -> Self {
        crate::pages::Message::InstalledApps(message)
    }
}

pub struct Page {
    entity: page::Entity,
    apps: Option<Vec<Row>>,
    confirm: Option<usize>,
    busy: Option<String>,
    error: Option<String>,
}

impl Default for Page {
    fn default() -> Self {
        Self { entity: page::Entity::null(), apps: None, confirm: None, busy: None, error: None }
    }
}

impl page::AutoBind<crate::pages::Message> for Page {}

impl page::Page<crate::pages::Message> for Page {
    fn info(&self) -> Info {
        page::Info::new("installed-apps", "preferences-applications-symbolic")
            .title(fl!("installed-apps"))
            .description(fl!("installed-apps", "description"))
    }

    fn content(&self, sections: &mut SlotMap<Entity, Section<crate::pages::Message>>) -> Option<Content> {
        Some(vec![sections.insert(list())])
    }

    fn on_enter(&mut self) -> Task<crate::pages::Message> {
        reload()
    }

    fn dialog(&self) -> Option<crate::pages::Element<'_>> {
        let app = self.apps.as_ref()?.get(self.confirm?)?;
        let mut body = fl!("installed-apps-confirm-body", name = app.name.as_str());
        if !app.also.is_empty() {
            body.push_str("\n\n");
            body.push_str(&fl!("installed-apps-also", names = app.also.join(", ")));
        }
        Some(
            crate::widget::dialog()
                .title(fl!("installed-apps-confirm", name = app.name.as_str()))
                .icon(app_icon(&app.icon, 48))
                .body(body)
                .primary_action(crate::widget::destructive_button(fl!("installed-apps-uninstall")).on_press(Message::Confirm.into()))
                .secondary_action(crate::widget::standard_button(fl!("cancel")).on_press(Message::Cancel.into()))
                .apply(Element::from),
        )
    }

    fn set_id(&mut self, entity: page::Entity) {
        self.entity = entity;
    }
}

impl Page {
    pub fn update(&mut self, message: Message) -> Task<crate::Message> {
        match message {
            Message::Loaded(apps) => self.apps = Some(apps),
            Message::Uninstall(index) => {
                self.confirm = Some(index);
                self.error = None;
                return cosmic::task::message(crate::app::Message::Page(self.entity));
            }
            Message::Cancel => self.confirm = None,
            Message::Confirm => {
                let Some(app) = self.confirm.take().and_then(|index| self.apps.as_ref()?.get(index).cloned()) else {
                    return Task::none();
                };
                let Row {
                    name,
                    target: Some(target),
                    ..
                } = app
                else {
                    return Task::none();
                };
                self.busy = Some(target.clone());
                return Task::future(async move {
                    let result = tokio::task::spawn_blocking(move || match target.strip_prefix("flatpak:") {
                        Some(target) => uninstall_flatpak(target),
                        None => yuos_sdk::packages::remove(&[target]),
                    })
                        .await
                        .unwrap_or_else(|error| Err(error.to_string()));
                    crate::app::Message::from(Message::Removed(name, result))
                });
            }
            Message::Removed(name, result) => {
                self.busy = None;
                if let Err(reason) = result {
                    self.error = Some(fl!("installed-apps-failed", name = name.as_str(), reason = reason.as_str()));
                }
                return reload().map(Into::into);
            }
        }
        Task::none()
    }
}

fn reload() -> Task<crate::pages::Message> {
    Task::future(async {
        let apps = tokio::task::spawn_blocking(load).await.unwrap_or_default();
        Message::Loaded(apps).into()
    })
}

/// `target` is `<user|system>:<flatpak app id>`.
fn uninstall_flatpak(target: &str) -> Result<(), String> {
    let (scope, id) = target.split_once(':').ok_or_else(|| fl!("error-response", error = target))?;
    let output = std::process::Command::new("flatpak")
        .args(["uninstall", "--noninteractive", &format!("--{scope}"), id])
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

pub fn app_icon(name: &str, size: u16) -> icon::Icon {
    if name.starts_with('/') {
        icon::icon(icon::from_path(PathBuf::from(name))).size(size)
    } else {
        icon::from_name(name).size(size).icon()
    }
}

fn list() -> Section<crate::pages::Message> {
    Section::default()
        .title(fl!("installed-apps"))
        .view::<Page>(move |_binder, page, _section| {
            let mut view = widget::column::with_capacity(2).spacing(12);
            if let Some(error) = &page.error {
                view = view.push(crate::widget::notice(error.as_str()));
            }
            let Some(apps) = &page.apps else {
                return view
                    .push(crate::widget::nothing(fl!("installed-apps-loading")))
                    .into();
            };
            let mut section = crate::widget::yuos_section();
            for (index, app) in apps.iter().enumerate() {
                let mut label = widget::column::with_capacity(2)
                    .spacing(2)
                    .push(text::body(app.name.as_str()));
                if let Some(blocked) = app.blocked {
                    label = label.push(
                        text::caption(reason_text(blocked)).class(crate::theme::secondary_text()),
                    );
                }
                let mut row = widget::row::with_capacity(3)
                    .spacing(12)
                    .align_y(Alignment::Center)
                    .push(app_icon(&app.icon, 28))
                    .push(label.width(Length::Fill));
                if page
                    .busy
                    .as_deref()
                    .is_some_and(|busy| Some(busy) == app.target.as_deref())
                {
                    row = row.push(
                        text::body(fl!("installed-apps-uninstalling"))
                            .class(crate::theme::secondary_text()),
                    );
                } else if app.removable() {
                    row = row.push(
                        crate::widget::standard_button(fl!("installed-apps-uninstall"))
                            .on_press_maybe(page.busy.is_none().then(|| Message::Uninstall(index).into())),
                    );
                }
                section = section.add(row);
            }
            view.push(section).into()
        })
}

/// The one sentence a row shows where the broker refused an uninstall.
fn reason_text(blocked: Blocked) -> String {
    match blocked {
        Blocked::Desktop => fl!("installed-apps-needed-by-desktop"),
        Blocked::System => fl!("installed-apps-needed"),
        Blocked::Unconfirmed => fl!("installed-apps-unconfirmed"),
    }
}

const YUOS_APPS: &str = "/usr/lib/yuos/apps";

fn manifest(dir: &Path) -> Option<serde_json::Value> {
    serde_json::from_slice(&std::fs::read(dir.join("app.json")).ok()?).ok()
}

/// The installed Yu OS Apps with their folders and manifests.
fn yuos_apps() -> Vec<(PathBuf, serde_json::Value)> {
    std::fs::read_dir(YUOS_APPS)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|dir| Some((dir.path(), manifest(&dir.path())?)))
        .collect()
}

/// The App's id and its name in the user's language.
fn id_and_name(dir: &Path, manifest: &serde_json::Value) -> (String, String) {
    let id = dir.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let name = manifest_text(&manifest["name"]).unwrap_or(&id).to_owned();
    (id, name)
}

/// The name of an installed Yu OS App in the user's language, or the id of any other App.
pub fn app_name(id: &str) -> String {
    let dir = Path::new(YUOS_APPS).join(id);
    manifest(&dir).map_or_else(|| id.to_owned(), |manifest| id_and_name(&dir, &manifest).1)
}

/// The installed Yu OS Apps that have a window, by name.
pub fn desktop_apps() -> Vec<DesktopApp> {
    let mut apps: Vec<DesktopApp> = yuos_apps()
        .into_iter()
        .filter(|(_, manifest)| manifest["desktop"].is_object())
        .map(|(dir, manifest)| {
            let (id, name) = id_and_name(&dir, &manifest);
            let entries = dir.join("resources/usr/share/applications");
            let icon = freedesktop_desktop_entry::Iter::new(std::iter::once(entries))
                .entries(None::<&[&str]>)
                .min_by_key(|entry| entry.appid.len())
                .and_then(|entry| entry.icon().map(str::to_owned))
                .unwrap_or_else(|| "application-x-executable".into());
            DesktopApp { id, name, icon }
        })
        .collect();
    apps.sort_by_key(|app| app.name.to_lowercase());
    apps
}

/// Every installed app: one row per launcher, and a row for each Yu OS App
/// whose package has no launcher of its own.
fn load() -> Vec<Row> {
    let locales = crate::localize::desktop_languages();
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let flatpak_dirs = [
        ("user", home.join(".local/share/flatpak/exports/share/applications")),
        ("system", PathBuf::from("/var/lib/flatpak/exports/share/applications")),
    ];
    let mut dirs: Vec<PathBuf> = freedesktop_desktop_entry::default_paths().collect();
    for (_, dir) in &flatpak_dirs {
        if !dirs.contains(dir) {
            dirs.push(dir.clone());
        }
    }
    let installed = yuos_apps();
    let mut launchers: Vec<Launcher> = Vec::new();
    // Each directory is read on its own, in lookup order: a Hidden file or a
    // desktop override must reach `visible` ahead of everything it covers.
    let mut paths: Vec<PathBuf> = Vec::new();
    for (rank, dir) in dirs.iter().enumerate() {
        let flatpak = flatpak_dirs
            .iter()
            .find(|(_, export)| dir.starts_with(export));
        let scope = match flatpak {
            Some(("user", _)) => Scope::FlatpakUser,
            Some(_) => Scope::FlatpakSystem,
            None => Scope::Desktop,
        };
        for entry in freedesktop_desktop_entry::Iter::new(std::iter::once(dir.clone()))
            .entries(Some(&locales))
        {
            // A file that only hides an app often has no name. It still counts, unshown.
            let name = entry.name(&locales);
            paths.push(entry.path.clone());
            launchers.push(Launcher {
                desktop_id: entry.appid.clone(),
                scope,
                rank,
                hidden: entry.hidden(),
                no_display: entry.no_display(),
                launchable: name.is_some() && entry.exec().is_some(),
                name: name.map(|name| name.into_owned()).unwrap_or_default(),
                icon: entry
                    .icon()
                    .unwrap_or("application-x-executable")
                    .to_string(),
                package: None,
                flatpak: flatpak.map(|(kind, _)| {
                    let id = entry.desktop_entry("X-Flatpak").unwrap_or(&entry.appid);
                    format!("flatpak:{kind}:{id}")
                }),
            });
        }
    }
    // One lookup for every launcher and every Yu OS App folder.
    paths.extend(installed.iter().map(|(dir, _)| dir.clone()));
    let owners = yuos_sdk::packages::owners(&paths);
    for (launcher, path) in launchers.iter_mut().zip(&paths) {
        launcher.package = owners.get(path).cloned();
    }
    let yu_apps: Vec<YuApp> = installed
        .iter()
        .filter_map(|(dir, manifest)| {
            let package = owners.get(dir)?;
            let (id, name) = id_and_name(dir, manifest);
            Some(YuApp {
                id,
                name,
                package: package.clone(),
            })
        })
        .collect();

    let mut apps = rows::rows(&launchers, &yu_apps);
    let mut packages: Vec<String> = apps
        .iter()
        .filter_map(|row| row.target.clone())
        .filter(|target| !target.starts_with("flatpak:"))
        .collect();
    packages.sort();
    packages.dedup();
    let mut answers: HashMap<String, Answer> = yuos_sdk::packages::removable(&packages)
        .into_iter()
        .map(|(package, removable)| (package, removable.into()))
        .collect();
    // A Flatpak deployment is removed with `flatpak uninstall`, never by the
    // package broker, so its rows offer that as before.
    for target in launchers
        .iter()
        .filter_map(|launcher| launcher.flatpak.clone())
    {
        answers.insert(target, Answer::Yes);
    }
    rows::block(&mut apps, &answers);
    apps
}
