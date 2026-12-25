// SPDX-License-Identifier: GPL-3.0-only

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use cosmic::iced::{Alignment, Length};
use cosmic::widget::{button, icon};
use cosmic::{Apply, Element, Task, widget};
use slotmap::{Key, SlotMap};
use yuos_settings_page::section::Entity;
use yuos_settings_page::{self as page, Content, Info, Section};

use crate::localize::manifest_text;
use crate::widget::text;

#[derive(Clone, Debug)]
pub struct App {
    name: String,
    icon: String,
    package: String,
    also: Vec<String>,
    removable: bool,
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
    Loaded(Vec<App>),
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
    apps: Option<Vec<App>>,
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
                self.busy = Some(app.package.clone());
                return Task::future(async move {
                    let package = app.package.clone();
                    let result = tokio::task::spawn_blocking(move || match package.strip_prefix("flatpak:") {
                        Some(target) => uninstall_flatpak(target),
                        None => yuos_sdk::packages::remove(&[package]),
                    })
                        .await
                        .unwrap_or_else(|error| Err(error.to_string()));
                    crate::app::Message::from(Message::Removed(app.name, result))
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
                let mut row = widget::row::with_capacity(3)
                    .spacing(12)
                    .align_y(Alignment::Center)
                    .push(app_icon(&app.icon, 28))
                    .push(text::body(app.name.as_str()).width(Length::Fill));
                if page.busy.as_deref() == Some(app.package.as_str()) {
                    row = row.push(
                        text::body(fl!("installed-apps-uninstalling"))
                            .class(crate::theme::secondary_text()),
                    );
                } else if app.removable {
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

/// Every installed app, with or without a window, grouped by the package that
/// installed it.
fn load() -> Vec<App> {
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
    let mut flatpak: HashMap<PathBuf, String> = HashMap::new();
    let mut found: Vec<(PathBuf, String, String, String)> = Vec::new();
    for entry in freedesktop_desktop_entry::Iter::new(dirs.into_iter()).entries(Some(&locales)) {
        if entry.no_display() || entry.hidden() || entry.exec().is_none() {
            continue;
        }
        let Some(name) = entry.name(&locales) else { continue };
        let icon = entry.icon().unwrap_or("application-x-executable").to_string();
        if let Some((scope, _)) = flatpak_dirs.iter().find(|(_, dir)| entry.path.starts_with(dir)) {
            let id = entry.desktop_entry("X-Flatpak").unwrap_or(&entry.appid);
            flatpak.insert(entry.path.clone(), format!("flatpak:{scope}:{id}"));
        }
        found.push((entry.path.clone(), entry.appid.clone(), name.into_owned(), icon));
    }
    let desktop = found.len();
    for (dir, manifest) in yuos_apps() {
        let (id, name) = id_and_name(&dir, &manifest);
        found.push((dir, id, name, "application-x-executable".into()));
    }

    let packaged: Vec<PathBuf> = found.iter().map(|app| app.0.clone()).filter(|path| !flatpak.contains_key(path)).collect();
    let mut owners = yuos_sdk::packages::owners(&packaged);
    owners.extend(flatpak.clone());
    let mut by_package: BTreeMap<String, Vec<(String, String, String)>> = BTreeMap::new();
    for (index, (path, id, name, icon)) in found.into_iter().enumerate() {
        let Some(package) = owners.get(&path) else { continue };
        let group = by_package.entry(package.clone()).or_default();
        // Yu Apps without a window only stand in for packages with no launcher.
        if index >= desktop && !group.is_empty() {
            continue;
        }
        if !group.iter().any(|(_, existing, _)| *existing == name) {
            group.push((id, name, icon));
        }
    }
    let packages: Vec<String> = by_package.keys().filter(|package| !package.starts_with("flatpak:")).cloned().collect();
    let mut removable = yuos_sdk::packages::removable(&packages);
    removable.extend(flatpak.into_values());
    let mut apps: Vec<App> = by_package.into_iter().map(|(package, mut group)| {
        group.sort_by_key(|(id, ..)| id.len());
        let (_, name, icon) = group.remove(0);
        App {
            name, icon,
            removable: removable.contains(&package),
            also: group.into_iter().map(|(_, name, _)| name).collect(),
            package,
        }
    }).collect();
    apps.sort_by_key(|app| app.name.to_lowercase());
    apps
}
