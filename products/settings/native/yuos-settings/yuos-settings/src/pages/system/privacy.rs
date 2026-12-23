// SPDX-License-Identifier: GPL-3.0-only
//! macOS-style Privacy & Security page grouped by permission category,
//! backed by both Yu OS App permissions (`yuosd`) and the XDG Desktop Portal
//! `PermissionStore` (Flatpak and desktop applications).

use std::collections::HashMap;

use cosmic::iced::Alignment;
use cosmic::widget::{button, column, icon, list, row, settings, toggler};
use cosmic::{Apply, Element, Task};
use serde_json::{Value, json};
use slotmap::SlotMap;
use yuos_settings_page::{self as page, Section, section};
use zbus::zvariant::OwnedValue;

use crate::pages;
use crate::shell_config;
use crate::widget::text;

const PRIVACY_SCHEMA: &str = "org.gnome.desktop.privacy";
const PORTAL_BUS: &str = "org.freedesktop.impl.portal.PermissionStore";
const PORTAL_PATH: &str = "/org/freedesktop/impl/portal/PermissionStore";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    Location,
    Camera,
    Microphone,
    ScreenRecording,
    FilesAndFolders,
    Accessibility,
    Notifications,
    Background,
}

impl Category {
    const ALL: [Self; 8] = [
        Self::Location,
        Self::Camera,
        Self::Microphone,
        Self::ScreenRecording,
        Self::FilesAndFolders,
        Self::Accessibility,
        Self::Notifications,
        Self::Background,
    ];

    fn title(self) -> String {
        match self {
            Self::Location => fl!("privacy-cat-location"),
            Self::Camera => fl!("privacy-cat-camera"),
            Self::Microphone => fl!("privacy-cat-microphone"),
            Self::ScreenRecording => fl!("privacy-cat-screen"),
            Self::FilesAndFolders => fl!("privacy-cat-files"),
            Self::Accessibility => fl!("privacy-cat-accessibility"),
            Self::Notifications => fl!("privacy-cat-notifications"),
            Self::Background => fl!("privacy-cat-background"),
        }
    }

    fn icon_name(self) -> &'static str {
        match self {
            Self::Location => "find-location-symbolic",
            Self::Camera => "camera-web-symbolic",
            Self::Microphone => "audio-input-microphone-symbolic",
            Self::ScreenRecording => "video-display-symbolic",
            Self::FilesAndFolders => "folder-symbolic",
            Self::Accessibility => "preferences-desktop-accessibility-symbolic",
            Self::Notifications => "preferences-system-notifications-symbolic",
            Self::Background => "system-run-symbolic",
        }
    }

    fn portal_key(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::Location => Some(("location", "location")),
            Self::Camera => Some(("devices", "camera")),
            Self::Microphone => Some(("devices", "microphone")),
            Self::ScreenRecording => Some(("screencast", "screencast")),
            Self::Notifications => Some(("notifications", "notification")),
            Self::Background => Some(("background", "background")),
            Self::FilesAndFolders | Self::Accessibility => None,
        }
    }

    fn from_yuos_permission(permission_id: &str, target: &str) -> Option<Self> {
        let key = format!("{permission_id} {target}").to_ascii_lowercase();
        if key.contains("location") {
            Some(Self::Location)
        } else if key.contains("camera") {
            Some(Self::Camera)
        } else if key.contains("microphone") || key.contains("audio.input") {
            Some(Self::Microphone)
        } else if key.contains("screen") || key.contains("display") || key.contains("capture") {
            Some(Self::ScreenRecording)
        } else if key.contains("accessibility") {
            Some(Self::Accessibility)
        } else if key.contains("notif") {
            Some(Self::Notifications)
        } else if key.contains("fs.") || key.contains("file") || key.contains("folder") {
            Some(Self::FilesAndFolders)
        } else {
            None
        }
    }
}

#[derive(Clone, Debug)]
pub enum EntrySource {
    Yuos {
        app_id: String,
        permission_id: String,
        revision: String,
    },
    Portal {
        table: &'static str,
        id: &'static str,
        app_id: String,
    },
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub category: Category,
    pub app_id: String,
    pub detail: String,
    pub enabled: bool,
    pub source: EntrySource,
}

#[derive(Clone, Debug)]
pub enum Message {
    Refresh,
    Loaded(u64, Result<Vec<Entry>, String>),
    OpenCategory(Option<Category>),
    ToggleEntry(usize, bool),
    Toggled(u64, Result<(), String>),
    ToggleRecent(bool),
    ClearRecent,
    ClearThumbnails,
}

#[derive(Default)]
pub struct Page {
    entries: Vec<Entry>,
    selected: Option<Category>,
    busy: bool,
    epoch: u64,
    error: Option<String>,
    status: Option<String>,
    remember_recent: bool,
}

fn read_remember_recent() -> bool {
    shell_config::run("gsettings", &["get", PRIVACY_SCHEMA, "remember-recent-files"])
        .is_ok_and(|out| out.trim() == "true")
}

async fn load_portal_entries() -> Vec<Entry> {
    let Ok(conn) = zbus::Connection::session().await else {
        return Vec::new();
    };
    let Ok(proxy) = zbus::Proxy::new(&conn, PORTAL_BUS, PORTAL_PATH, PORTAL_BUS).await else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for category in Category::ALL {
        let Some((table, id)) = category.portal_key() else {
            continue;
        };
        let Ok((perms, _data)): Result<(HashMap<String, Vec<String>>, OwnedValue), _> =
            proxy.call("Lookup", &(table, id)).await
        else {
            continue;
        };
        for (app_id, values) in perms {
            if app_id.is_empty() {
                continue;
            }
            let enabled = values.iter().any(|v| {
                let low = v.to_ascii_lowercase();
                low == "yes" || low == "exact" || low == "city" || low == "neighborhood" || low == "street"
            });
            // Apps outside a sandbox are recorded by executable path.
            let (name, detail) = match app_id.rsplit_once('/') {
                Some((_, file)) => (file.to_owned(), app_id.clone()),
                None => (app_id.clone(), String::new()),
            };
            entries.push(Entry {
                category,
                app_id: name,
                detail,
                enabled,
                source: EntrySource::Portal { table, id, app_id },
            });
        }
    }
    entries
}

async fn load_yuos_entries() -> Result<Vec<Entry>, String> {
    let catalog = crate::permissions::call(json!({"action": "list"})).await?;
    let apps = catalog["apps"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut entries = Vec::new();
    for app in apps {
        let Some(app_id) = app["app_id"].as_str() else {
            continue;
        };
        let Ok(details) = crate::permissions::call(json!({
            "action": "show_choices",
            "app_id": app_id,
        }))
        .await
        else {
            continue;
        };
        let revision = details["revision"].as_str().unwrap_or_default().to_owned();
        let Some(perms) = details["permissions"].as_array() else {
            continue;
        };
        for perm in perms {
            let Some(permission_id) = perm["permission_id"].as_str() else {
                continue;
            };
            let target = perm["target"].as_str().unwrap_or_default();
            let Some(category) = Category::from_yuos_permission(permission_id, target) else {
                continue;
            };
            let enabled = perm["enabled"].as_bool().unwrap_or(false);
            let label = perm["label"].as_str().unwrap_or(permission_id);
            let detail = if target.is_empty() {
                label.to_owned()
            } else {
                format!("{label} · {target}")
            };
            entries.push(Entry {
                category,
                app_id: app_id.to_owned(),
                detail,
                enabled,
                source: EntrySource::Yuos {
                    app_id: app_id.to_owned(),
                    permission_id: permission_id.to_owned(),
                    revision: revision.clone(),
                },
            });
        }
    }
    Ok(entries)
}

async fn load_all_entries() -> Result<Vec<Entry>, String> {
    let mut entries = load_portal_entries().await;
    match load_yuos_entries().await {
        Ok(mut yuos) => entries.append(&mut yuos),
        Err(err) if entries.is_empty() => return Err(err),
        Err(_) => {}
    }
    entries.sort_by(|a, b| a.app_id.cmp(&b.app_id).then_with(|| a.detail.cmp(&b.detail)));
    Ok(entries)
}

async fn apply_toggle(source: EntrySource, enable: bool) -> Result<(), String> {
    match source {
        EntrySource::Yuos {
            app_id,
            permission_id,
            revision,
        } => {
            crate::permissions::call(crate::permissions::choice(
                enable,
                &app_id,
                &permission_id,
                &revision,
            ))
            .await
            .map(|_: Value| ())
        }
        EntrySource::Portal { table, id, app_id } => {
            let conn = zbus::Connection::session()
                .await
                .map_err(|e| e.to_string())?;
            let proxy = zbus::Proxy::new(&conn, PORTAL_BUS, PORTAL_PATH, PORTAL_BUS)
                .await
                .map_err(|e| e.to_string())?;
            let perms: Vec<&str> = if table == "location" {
                vec![if enable { "EXACT" } else { "NONE" }]
            } else {
                vec![if enable { "yes" } else { "no" }]
            };
            proxy
                .call::<_, _, ()>("SetPermission", &(table, true, id, app_id.as_str(), perms))
                .await
                .map_err(|e| e.to_string())
        }
    }
}

impl Page {
    fn start_load(&mut self) -> Task<pages::Message> {
        self.epoch = self.epoch.wrapping_add(1);
        self.busy = true;
        self.error = None;
        self.remember_recent = read_remember_recent();
        let epoch = self.epoch;
        Task::future(async move {
            pages::Message::Privacy(Message::Loaded(epoch, load_all_entries().await))
        })
    }

    pub fn update(&mut self, message: Message) -> Task<pages::Message> {
        match message {
            Message::Refresh => return self.start_load(),
            Message::Loaded(epoch, result) if epoch == self.epoch => {
                self.busy = false;
                match result {
                    Ok(entries) => self.entries = entries,
                    Err(err) => self.error = Some(err),
                }
            }
            Message::OpenCategory(cat) => {
                self.selected = cat;
                self.status = None;
            }
            Message::ToggleEntry(index, enable) if !self.busy => {
                if let Some(entry) = self.entries.get_mut(index) {
                    entry.enabled = enable;
                    let source = entry.source.clone();
                    self.busy = true;
                    self.error = None;
                    let epoch = self.epoch;
                    return Task::future(async move {
                        pages::Message::Privacy(Message::Toggled(
                            epoch,
                            apply_toggle(source, enable).await,
                        ))
                    });
                }
            }
            Message::Toggled(epoch, result) if epoch == self.epoch => {
                self.busy = false;
                if let Err(err) = result {
                    self.error = Some(err);
                }
                return self.start_load();
            }
            Message::ToggleRecent(on) => {
                self.remember_recent = on;
                if let Err(err) = shell_config::run(
                    "gsettings",
                    &["set", PRIVACY_SCHEMA, "remember-recent-files", &on.to_string()],
                ) {
                    self.error = Some(err);
                }
            }
            Message::ClearRecent => {
                let path = dirs::data_dir().unwrap_or_default().join("recently-used.xbel");
                let empty = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xbel version=\"1.0\"\n      xmlns:bookmark=\"http://www.freedesktop.org/standards/desktop-bookmarks\"\n      xmlns:mime=\"http://www.freedesktop.org/standards/shared-mime-info\"\n>\n</xbel>\n";
                match std::fs::write(path, empty) {
                    Ok(()) => self.status = Some(fl!("privacy-cleared")),
                    Err(err) => self.error = Some(err.to_string()),
                }
            }
            Message::ClearThumbnails => {
                let path = dirs::cache_dir().unwrap_or_default().join("thumbnails");
                match std::fs::remove_dir_all(path) {
                    Ok(()) => self.status = Some(fl!("privacy-cleared")),
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                        self.status = Some(fl!("privacy-cleared"))
                    }
                    Err(err) => self.error = Some(err.to_string()),
                }
            }
            _ => {}
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let note = self
            .error
            .as_ref()
            .map(|error| text::caption(error).class(crate::theme::danger_text()))
            .or_else(|| {
                self.status
                    .as_ref()
                    .map(|status| text::caption(status).class(crate::theme::secondary_text()))
            });

        if let Some(category) = self.selected {
            let back = button::icon(icon::from_name("go-previous-symbolic"))
                .extra_small()
                .padding(0)
                .label(fl!("privacy-back"))
                .spacing(4)
                .class(button::ButtonClass::Link)
                .on_press(Message::OpenCategory(None));
            let mut content = crate::widget::yuos_list_column();
            let mut matched = false;
            for (idx, entry) in self.entries.iter().enumerate() {
                if entry.category != category {
                    continue;
                }
                matched = true;
                let mut item = settings::item::builder(&entry.app_id);
                if !entry.detail.is_empty() {
                    item = item.description(&entry.detail);
                }
                content = content.add(
                    item.control(toggler(entry.enabled).on_toggle(move |on| {
                        Message::ToggleEntry(idx, on)
                    })),
                );
            }
            if !matched {
                content = content.add(
                    text::body(fl!("privacy-empty-category")).class(crate::theme::secondary_text()),
                );
            }
            return column::with_capacity(4)
                .spacing(8)
                .push(back)
                .push(text::title3(category.title()))
                .push(content)
                .push_maybe(note)
                .into();
        }

        let mut perms_section = crate::widget::yuos_section().title(fl!("privacy"));
        for category in Category::ALL {
            let count = self
                .entries
                .iter()
                .filter(|e| e.category == category)
                .count();
            let granted = self
                .entries
                .iter()
                .filter(|e| e.category == category && e.enabled)
                .count();
            let badge = if count == 0 {
                String::new()
            } else {
                format!("{granted}/{count}")
            };
            perms_section = perms_section.add(
                settings::item::builder(category.title())
                    .icon(icon::from_name(category.icon_name()).size(18))
                    .control(
                        row::with_capacity(2)
                            .spacing(8)
                            .align_y(Alignment::Center)
                            .push(text::body(badge).class(crate::theme::secondary_text()))
                            .push(
                                icon::from_name("go-next-symbolic")
                                    .size(15)
                                    .symbolic(true)
                                    .icon()
                                    .class(crate::theme::tertiary_icon()),
                            ),
                    )
                    .apply(list::button)
                    .on_press(Message::OpenCategory(Some(category))),
            );
        }

        let history_section = crate::widget::yuos_section()
            .title(fl!("privacy-history"))
            .add(
                settings::item::builder(fl!("privacy-recent"))
                    .control(toggler(self.remember_recent).on_toggle(Message::ToggleRecent)),
            )
            .add(
                settings::item::builder(fl!("privacy-clear-recent")).control(
                    crate::widget::standard_button(fl!("privacy-clear-action"))
                        .on_press(Message::ClearRecent),
                ),
            )
            .add(
                settings::item::builder(fl!("privacy-clear-thumbnails")).control(
                    crate::widget::standard_button(fl!("privacy-clear-action"))
                        .on_press(Message::ClearThumbnails),
                ),
            );

        column::with_capacity(3)
            .spacing(20)
            .push(perms_section)
            .push(history_section)
            .push_maybe(note)
            .into()
    }
}

impl page::AutoBind<pages::Message> for Page {
    fn sub_pages(page: page::Insert<pages::Message>) -> page::Insert<pages::Message> {
        page.sub_page::<super::security::Page>()
    }
}

impl page::Page<pages::Message> for Page {
    fn set_id(&mut self, _: page::Entity) {}

    fn info(&self) -> page::Info {
        page::Info::new("privacy", "preferences-system-privacy-symbolic")
            .title(fl!("privacy-security"))
            .description(fl!("privacy-description"))
    }

    fn content(
        &self,
        sections: &mut SlotMap<section::Entity, Section<pages::Message>>,
    ) -> Option<page::Content> {
        let content =
            Section::default().view::<Self>(|_, page, _| page.view().map(pages::Message::Privacy));
        Some(vec![sections.insert(content)])
    }

    fn on_enter(&mut self) -> Task<pages::Message> {
        self.start_load()
    }

    fn on_leave(&mut self) -> Task<pages::Message> {
        self.selected = None;
        Task::none()
    }
}
