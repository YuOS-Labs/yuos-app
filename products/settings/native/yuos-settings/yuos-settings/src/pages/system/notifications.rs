// SPDX-License-Identifier: GPL-3.0-only

use std::borrow::Cow;

use chrono::{DateTime, Local, TimeZone};
use cosmic::Task;
use cosmic::iced::{Alignment, Length};
use cosmic::widget::{self, icon, settings};
use serde::{Deserialize, Serialize};
use slotmap::SlotMap;
use yuos_settings_page::{self as page, Section, section};

use crate::pages;
use crate::widget::text;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Preferences {
    web_enabled: bool,
    desktop_enabled: bool,
    ntfy_enabled: bool,
    web_min_severity: String,
    desktop_min_severity: String,
    ntfy_min_severity: String,
    muted_kinds: Vec<String>,
    #[serde(default)]
    dnd_start_minute_utc: Option<u16>,
    #[serde(default)]
    dnd_end_minute_utc: Option<u16>,
    critical_bypasses_dnd: bool,
    retention_days: u16,
    ntfy_server: String,
    #[serde(default)]
    ntfy_topic: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
enum Request {
    NotificationPreferencesStatus,
    NotificationPreferencesApply {
        notification_preferences: Preferences,
    },
}

#[derive(Clone, Debug)]
pub enum Message {
    Refresh,
    SetWeb(bool),
    SetDesktop(bool),
    SetNtfy(bool),
    SetCriticalBypass(bool),
    EditQuietStart(String),
    EditQuietEnd(String),
    Save,
    Completed(Result<Preferences, String>),
    SetAppAllowed(usize, bool),
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct NotifyingApp {
    name: String,
    #[serde(default)]
    icon: String,
    /// Chosen on one of its notifications, in milliseconds since 1970.
    #[serde(default, rename = "mutedUntil")]
    muted_until: i64,
}

impl NotifyingApp {
    fn muted_until(&self) -> Option<DateTime<Local>> {
        Local
            .timestamp_millis_opt(self.muted_until)
            .single()
            .filter(|until| *until > Local::now())
    }
}

#[derive(Default)]
pub struct Page {
    confirmed: Option<Preferences>,
    draft: Option<Preferences>,
    quiet_start: Option<String>,
    quiet_end: Option<String>,
    pending: Option<Request>,
    error: Option<String>,
    apps: Vec<NotifyingApp>,
    muted: Vec<String>,
    /// The app whose notification opened this page, which then stands first.
    pub asked_for: String,
}

fn format_minute(minute: Option<u16>) -> String {
    minute.map_or_else(String::new, |minute| {
        format!("{:02}:{:02}", minute / 60, minute % 60)
    })
}

fn parse_minute(value: &str) -> Option<Option<u16>> {
    if value.is_empty() {
        return Some(None);
    }
    let (hour, minute) = value.split_once(':')?;
    if hour.len() != 2 || minute.len() != 2 {
        return None;
    }
    let hour = hour.parse::<u16>().ok()?;
    let minute = minute.parse::<u16>().ok()?;
    if hour > 23 || minute > 59 {
        return None;
    }
    Some(Some(hour * 60 + minute))
}

async fn request(request: Request) -> Result<Preferences, String> {
    let bytes = serde_json::to_vec(&request).map_err(|error| error.to_string())?;
    let value = yuos_sdk::yu_call_json_async_with_stdin_binary(
        "/usr/local/bin/yu",
        "notification-settings",
        "control",
        ["__system-settings", "--request-stdin"],
        &bytes,
    )
    .await
    .map_err(|error| error.to_string())?;
    let preferences: Preferences =
        serde_json::from_value(value).map_err(|error| error.to_string())?;
    if let Request::NotificationPreferencesApply {
        notification_preferences,
    } = request
        && preferences != notification_preferences
    {
        return Err(fl!("error-not-confirmed"));
    }
    Ok(preferences)
}

impl page::AutoBind<pages::Message> for Page {}

impl page::Page<pages::Message> for Page {
    fn set_id(&mut self, _: page::Entity) {}

    fn info(&self) -> page::Info {
        page::Info::new("notifications", "preferences-desktop-notification-symbolic")
            .title(fl!("notifications-settings"))
            .description(fl!("notifications-settings-description"))
    }

    fn content(
        &self,
        sections: &mut SlotMap<section::Entity, Section<pages::Message>>,
    ) -> Option<page::Content> {
        let asked_for = Section::default()
            .show_while::<Self>(|page| page.apps.iter().any(|app| app.name == page.asked_for))
            .view::<Self>(|_, page, _| page.apps_view(true).map(pages::Message::Notifications));
        let content = Section::default()
            .view::<Self>(|_, page, _| page.view().map(pages::Message::Notifications));
        let apps = Section::default()
            .title(fl!("notifications-apps"))
            .show_while::<Self>(|page| page.apps.iter().any(|app| app.name != page.asked_for))
            .view::<Self>(|_, page, _| page.apps_view(false).map(pages::Message::Notifications));
        Some([asked_for, content, apps].map(|section| sections.insert(section)).into())
    }

    fn on_enter(&mut self) -> Task<pages::Message> {
        self.load_apps();
        self.update(Message::Refresh)
    }

    fn on_leave(&mut self) -> Task<pages::Message> {
        self.asked_for.clear();
        Task::none()
    }
}

impl Page {
    fn start(&mut self, action: Request) -> Task<pages::Message> {
        self.pending = Some(action.clone());
        self.error = None;
        Task::future(async move {
            pages::Message::Notifications(Message::Completed(request(action).await))
        })
    }

    fn edited_preferences(&self) -> Option<Preferences> {
        let mut preferences = self.draft.clone()?;
        let start = parse_minute(self.quiet_start.as_deref()?)?;
        let end = parse_minute(self.quiet_end.as_deref()?)?;
        if start.is_some() != end.is_some() {
            return None;
        }
        preferences.dnd_start_minute_utc = start;
        preferences.dnd_end_minute_utc = end;
        Some(preferences)
    }

    fn changed(&self) -> Option<Preferences> {
        let edited = self.edited_preferences()?;
        (self.confirmed.as_ref() != Some(&edited)).then_some(edited)
    }

    pub fn load_apps(&mut self) {
        let value = |key| crate::display_settings::read_shell_value(key).unwrap_or_default();
        self.apps = serde_json::from_value(value("notificationApps")).unwrap_or_default();
        self.apps.sort_by_key(|app| app.name.to_lowercase());
        self.muted = serde_json::from_value(value("mutedNotificationApps")).unwrap_or_default();
    }

    pub fn update(&mut self, message: Message) -> Task<pages::Message> {
        match message {
            Message::SetAppAllowed(index, allowed) => {
                if let Some(app) = self.apps.get_mut(index) {
                    app.muted_until = 0;
                    self.muted.retain(|name| name != &app.name);
                    if !allowed {
                        self.muted.push(app.name.clone());
                    }
                    crate::display_settings::write_shell_values([
                        ("notificationApps", serde_json::json!(self.apps)),
                        ("mutedNotificationApps", serde_json::json!(self.muted)),
                    ]);
                }
            }
            Message::Refresh if self.pending.is_none() => {
                return self.start(Request::NotificationPreferencesStatus);
            }
            Message::SetWeb(value) if self.pending.is_none() => {
                if let Some(preferences) = self.draft.as_mut() {
                    preferences.web_enabled = value;
                }
            }
            Message::SetDesktop(value) if self.pending.is_none() => {
                if let Some(preferences) = self.draft.as_mut() {
                    preferences.desktop_enabled = value;
                }
            }
            Message::SetNtfy(value) if self.pending.is_none() => {
                if let Some(preferences) = self.draft.as_mut() {
                    preferences.ntfy_enabled = value;
                }
            }
            Message::SetCriticalBypass(value) if self.pending.is_none() => {
                if let Some(preferences) = self.draft.as_mut() {
                    preferences.critical_bypasses_dnd = value;
                }
            }
            Message::EditQuietStart(value) if self.pending.is_none() => {
                self.quiet_start = Some(value);
            }
            Message::EditQuietEnd(value) if self.pending.is_none() => {
                self.quiet_end = Some(value);
            }
            Message::Save if self.pending.is_none() => {
                if let Some(notification_preferences) = self.changed() {
                    return self.start(Request::NotificationPreferencesApply {
                        notification_preferences,
                    });
                }
            }
            Message::Completed(result) => {
                if let Some(action) = self.pending.take() {
                    let saving = matches!(action, Request::NotificationPreferencesApply { .. });
                    match result {
                        Ok(preferences) => {
                            self.quiet_start =
                                Some(format_minute(preferences.dnd_start_minute_utc));
                            self.quiet_end = Some(format_minute(preferences.dnd_end_minute_utc));
                            self.draft = Some(preferences.clone());
                            self.confirmed = Some(preferences);
                        }
                        Err(error) => {
                            self.error = Some(if saving {
                                fl!("notifications-save-failed", detail = error.as_str())
                            } else {
                                fl!("notifications-load-failed", detail = error.as_str())
                            });
                        }
                    }
                }
            }
            _ => {}
        }
        Task::none()
    }

    /// The app that was asked for, or all others.
    fn apps_view(&self, asked_for: bool) -> cosmic::Element<'_, Message> {
        let mut list = crate::widget::yuos_list_column();
        for (index, app) in self.apps.iter().enumerate() {
            if (app.name == self.asked_for) != asked_for {
                continue;
            }
            let glyph = if app.icon.starts_with('/') {
                icon::icon(icon::from_path(app.icon.clone().into())).size(24)
            } else if app.icon.is_empty() {
                icon::from_name("application-x-executable").size(24).icon()
            } else {
                icon::from_name(app.icon.as_str()).size(24).icon()
            };
            let muted_until = app.muted_until();
            let allowed = muted_until.is_none() && !self.muted.contains(&app.name);
            let mut item = settings::item::builder(app.name.as_str()).icon(glyph);
            if let Some(until) = muted_until {
                let time = until.format("%H:%M").to_string();
                item = item.description(fl!("notifications-muted-until", time = time));
            }
            list = list.add(item.toggler(allowed, move |allowed| {
                Message::SetAppAllowed(index, allowed)
            }));
        }
        list.into()
    }

    fn view(&self) -> cosmic::Element<'_, Message> {
        let ready = self.pending.is_none();
        let mut card = None;
        let mut save: Option<cosmic::Element<'_, Message>> = None;
        if let Some(preferences) = &self.draft {
            let start = self.quiet_start.as_deref().unwrap_or_default();
            let end = self.quiet_end.as_deref().unwrap_or_default();
            let mut start_input =
                crate::widget::text_field("HH:MM", Cow::Borrowed(start)).width(Length::Fixed(72.0));
            let mut end_input =
                crate::widget::text_field("HH:MM", Cow::Borrowed(end)).width(Length::Fixed(72.0));
            if ready {
                start_input = start_input.on_input(Message::EditQuietStart);
                end_input = end_input.on_input(Message::EditQuietEnd);
            }
            let ntfy = settings::item::builder(fl!("notifications-ntfy"));
            let ntfy = if preferences.ntfy_topic.is_none() {
                ntfy.description(fl!("notifications-ntfy-requires-topic"))
            } else {
                ntfy
            };
            let mut content = crate::widget::yuos_list_column()
                .add(
                    settings::item::builder(fl!("notifications-web")).toggler_maybe(
                        preferences.web_enabled,
                        ready.then_some(|value| Message::SetWeb(value)),
                    ),
                )
                .add(
                    settings::item::builder(fl!("notifications-desktop")).toggler_maybe(
                        preferences.desktop_enabled,
                        ready.then_some(|value| Message::SetDesktop(value)),
                    ),
                )
                .add(ntfy.toggler_maybe(
                    preferences.ntfy_enabled,
                    (ready && preferences.ntfy_topic.is_some())
                        .then_some(|value| Message::SetNtfy(value)),
                ))
                .add(settings::item(
                    fl!("notifications-quiet"),
                    widget::row::with_capacity(3)
                        .push(start_input)
                        .push(text::body("–").class(crate::theme::secondary_text()))
                        .push(end_input)
                        .spacing(8)
                        .align_y(Alignment::Center),
                ))
                .add(
                    settings::item::builder(fl!("notifications-critical-bypass")).toggler_maybe(
                        preferences.critical_bypasses_dnd,
                        ready.then_some(|value| Message::SetCriticalBypass(value)),
                    ),
                );
            if self.edited_preferences().is_none() {
                content = content.add(
                    text::caption(fl!("notifications-invalid-time")).class(crate::theme::danger_text()),
                );
            }
            card = Some(content);
            save = (ready && self.changed().is_some()).then(|| {
                crate::widget::suggested_button(fl!("save"))
                    .on_press(Message::Save)
                    .into()
            });
        }
        let refresh = (ready && self.error.is_some()).then(|| {
            crate::widget::standard_button(fl!("notifications-refresh"))
                .on_press(Message::Refresh)
                .into()
        });
        widget::column::with_capacity(5)
            .spacing(8)
            .push_maybe(card)
            .push_maybe(
                self.error.as_ref().map(crate::widget::notice),
            )
            .push(crate::widget::button_bar(refresh.into_iter().chain(save)))
            .into()
    }
}
