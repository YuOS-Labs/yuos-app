// Copyright 2023 System76 <info@system76.com>
// SPDX-License-Identifier: GPL-3.0-only

use crate::localize::LANGUAGE_LOADER;
use crate::widget::selection_context_item;
use cosmic::{
    Apply, Element, Task,
    app::ContextDrawer,
    cosmic_config::{self, ConfigGet, ConfigSet},
    iced::core::text::Wrapping,
    iced::{Subscription, stream},
    surface,
    widget::{self, dropdown, settings},
};
use futures::{SinkExt, StreamExt, channel::mpsc};
use i18n_embed::LanguageLoader;
use yuos_settings_page::{self as page, Section, section};
use icu::{
    calendar::{Gregorian, types::Weekday, week},
    datetime::{
        DateTimeFormatter, DateTimeFormatterPreferences, fieldsets,
        input::{Date, DateTime, Time},
        options::TimePrecision,
    },
    locale::{Locale, preferences::extensions::unicode::keywords::HourCycle},
};
use slotmap::{Key, SlotMap};
use std::path::Path;
pub use timedate_zbus::TimeDateProxy;
use tracing::error;

crate::cache_dynamic_lazy! {
    static WEEKDAYS: [String; 4] = [fl!("time-format", "friday"), fl!("time-format", "saturday"), fl!("time-format", "sunday"), fl!("time-format", "monday")];
}

/// Whether Yu OS follows the location, or `None` where it cannot.
fn automatic_timezone() -> Option<bool> {
    Path::new("/usr/libexec/yuos-automatic-timezone")
        .exists()
        .then(|| Path::new("/etc/yuos/automatic-timezone").exists())
}

#[derive(Debug, Clone)]
pub struct Info {
    pub ntp_enabled: bool,
    pub timezone_id: Option<usize>,
    pub timezone_list: Vec<String>,
}

pub struct Page {
    entity: page::Entity,
    cosmic_applet_config: cosmic_config::Config,
    first_day_of_week: usize,
    military_time: bool,
    show_seconds: bool,
    ntp_enabled: bool,
    show_date_in_top_panel: bool,
    timezone_context: bool,
    automatic_timezone: Option<bool>,
    local_time: Option<DateTime<Gregorian>>,
    timezone: Option<usize>,
    timezone_list: Vec<String>,
    timezone_search: String,
    formatted_date: String,
    error: Option<String>,
}

impl Default for Page {
    fn default() -> Self {
        let cosmic_applet_config = cosmic_config::Config::new("com.yuos.AppletTime", 1).unwrap();

        let military_time = cosmic_applet_config
            .get("military_time")
            .unwrap_or_else(|err| {
                if err.is_err() {
                    error!(?err, "Failed to read config 'military_time'");
                }

                let default = get_locale_default_24h();
                let _ = cosmic_applet_config.set("military_time", default);
                default
            });

        let show_seconds = cosmic_applet_config
            .get("show_seconds")
            .unwrap_or_else(|err| {
                if err.is_err() {
                    error!(?err, "Failed to read config 'show_seconds'");
                }

                false
            });

        let first_day_of_week = cosmic_applet_config
            .get("first_day_of_week")
            .unwrap_or_else(|err| {
                if err.is_err() {
                    error!(?err, "Failed to read config 'first_day_of_week'");
                }

                let default = get_locale_default_first_day();
                let _ = cosmic_applet_config.set("first_day_of_week", default);
                default
            });

        let show_date_in_top_panel = cosmic_applet_config
            .get("show_date_in_top_panel")
            .unwrap_or_else(|err| {
                if err.is_err() {
                    error!(?err, "Failed to read config 'show_date_in_top_panel'");
                }

                true
            });

        Self {
            entity: page::Entity::null(),
            cosmic_applet_config,
            first_day_of_week,
            formatted_date: String::new(),
            error: None,
            local_time: None,
            military_time,
            show_seconds,
            ntp_enabled: false,
            show_date_in_top_panel,
            timezone: None,
            timezone_context: false,
            automatic_timezone: None,
            timezone_list: Vec::new(),
            timezone_search: String::new(),
        }
    }
}

impl page::Page<crate::pages::Message> for Page {
    fn set_id(&mut self, entity: page::Entity) {
        self.entity = entity;
    }

    fn content(
        &self,
        sections: &mut SlotMap<section::Entity, Section<crate::pages::Message>>,
    ) -> Option<page::Content> {
        Some(vec![
            sections.insert(date()),
            sections.insert(timezone()),
            sections.insert(format()),
        ])
    }

    fn info(&self) -> page::Info {
        page::Info::new("time-date", "preferences-system-time-symbolic")
            .title(fl!("time-date"))
            .description(fl!("xdg-entry-date-time-comment"))
    }

    fn subscription(&self, _core: &cosmic::Core) -> Subscription<crate::pages::Message> {
        Subscription::run(|| {
            stream::channel(1, |mut sender: mpsc::Sender<Message>| async move {
                let Ok(client) = zbus::Connection::system().await else {
                    return;
                };
                let Ok(timedate_proxy) = TimeDateProxy::new(&client).await else {
                    return;
                };
                let mut changes = timedate_proxy.receive_timezone_changed().await;
                while let Some(change) = changes.next().await {
                    if let Ok(timezone) = change.get().await {
                        _ = sender.send(Message::TimezoneChanged(timezone)).await;
                    }
                }
            })
        })
        .map(crate::pages::Message::DateAndTime)
    }

    fn on_enter(&mut self) -> Task<crate::pages::Message> {
        self.automatic_timezone = automatic_timezone();
        cosmic::Task::future(async move {
            let client = match zbus::Connection::system().await {
                Ok(client) => client,
                Err(why) => {
                    return Message::Error(why.to_string());
                }
            };

            let timedate_proxy = match TimeDateProxy::new(&client).await {
                Ok(timedate_proxy) => timedate_proxy,
                Err(why) => {
                    return Message::Error(why.to_string());
                }
            };

            let can_ntp = timedate_proxy.can_ntp().await.unwrap_or_default();
            let ntp_enabled = can_ntp && timedate_proxy.ntp().await.unwrap_or_default();
            let timezone_list = timedate_proxy.list_timezones().await.unwrap_or_default();

            let timezone = timedate_proxy.timezone().await.unwrap_or_default();

            Message::Refresh(Info {
                ntp_enabled,
                timezone_id: timezone_list.iter().position(|tz| tz == &timezone),
                timezone_list,
            })
        })
        .map(crate::pages::Message::DateAndTime)
    }

    fn context_drawer(&self) -> Option<ContextDrawer<'_, crate::pages::Message>> {
        if self.timezone_context {
            let search = crate::widget::search_field(&self.timezone_search, Message::TimezoneSearch)
                .apply(Element::from)
                .map(crate::pages::Message::DateAndTime);

            return Some(
                cosmic::app::context_drawer(
                    self.timezone_context_view()
                        .map(crate::pages::Message::from),
                    crate::pages::Message::CloseContextDrawer,
                )
                .title(fl!("time-zone"))
                .header(search),
            );
        }

        None
    }
}

impl Page {
    pub fn update(&mut self, message: Message) -> Task<crate::Message> {
        match message {
            Message::TimezoneContext => {
                self.timezone_search.clear();
                self.timezone_context = true;
                return cosmic::task::message(crate::app::Message::OpenContextDrawer(self.entity));
            }

            Message::MilitaryTime(enable) => {
                self.military_time = enable;
                self.update_local_time();

                if let Err(err) = self.cosmic_applet_config.set("military_time", enable) {
                    error!(?err, "Failed to set config 'military_time'");
                }
                if let Err(err) = crate::shell_config::set_twenty_four_hour_clock(enable) {
                    error!(?err, "Failed to change the desktop clock format");
                }
            }

            Message::ShowSeconds(enable) => {
                self.show_seconds = enable;
                self.update_local_time();

                if let Err(err) = self.cosmic_applet_config.set("show_seconds", enable) {
                    error!(?err, "Failed to set config 'show_seconds'");
                }
            }

            Message::FirstDayOfWeek(weekday) => {
                self.first_day_of_week = weekday;

                if let Err(err) = self.cosmic_applet_config.set("first_day_of_week", weekday) {
                    error!(?err, "Failed to set config 'first_day_of_week'");
                }
            }

            Message::ShowDate(enable) => {
                self.show_date_in_top_panel = enable;

                if let Err(err) = self
                    .cosmic_applet_config
                    .set("show_date_in_top_panel", enable)
                {
                    error!(?err, "Failed to set config 'show_date_in_top_panel'");
                }
            }

            Message::TimezoneSearch(text) => {
                self.timezone_search = text;
            }

            Message::AutomaticTimezone(enable) => {
                self.automatic_timezone = Some(enable);
                self.error = None;
                return cosmic::Task::future(async move {
                    let action = if enable {
                        "enable-automatic-timezone"
                    } else {
                        "disable-automatic-timezone"
                    };
                    match crate::pages::system::machine::system_settings(action).await {
                        Ok(_) => Message::None,
                        Err(why) => Message::Error(why),
                    }
                })
                .map(crate::pages::Message::DateAndTime)
                .map(crate::Message::PageMessage);
            }

            Message::Timezone(timezone_id) => {
                if let Some(timezone) = self.timezone_list.get(timezone_id).cloned() {
                    return cosmic::Task::future(async move {
                        let client = match zbus::Connection::system().await {
                            Ok(client) => client,
                            Err(why) => {
                                return Message::Error(why.to_string());
                            }
                        };

                        let timedate_proxy = match TimeDateProxy::new(&client).await {
                            Ok(timedate_proxy) => timedate_proxy,
                            Err(why) => {
                                return Message::Error(why.to_string());
                            }
                        };

                        match timedate_proxy.set_timezone(&timezone, true).await {
                            Ok(_) => Message::UpdateTime(timezone_id),
                            Err(why) if crate::utils::not_authorized(&why) => Message::None,
                            Err(why) => Message::Error(why.to_string()),
                        }
                    })
                    .map(crate::pages::Message::DateAndTime)
                    .map(crate::Message::PageMessage);
                }
            }

            Message::Error(why) => {
                tracing::error!(why, "failed to set timezone");
                self.error = Some(why);
                self.automatic_timezone = automatic_timezone();
                self.timezone_context = false;
                return cosmic::task::message(crate::pages::Message::CloseContextDrawer);
            }

            Message::UpdateTime(timezone_id) => {
                self.timezone = Some(timezone_id);
                self.error = None;
                if !self.ntp_enabled {
                    self.set_ntp(true);
                }
                self.update_local_time();
                self.timezone_context = false;
                return cosmic::task::message(crate::pages::Message::CloseContextDrawer);
            }

            Message::TimezoneChanged(timezone) => {
                self.timezone = self.timezone_list.iter().position(|tz| *tz == timezone);
                self.update_local_time();
            }

            Message::Refresh(info) => {
                self.ntp_enabled = info.ntp_enabled;
                self.timezone_list = info.timezone_list;
                self.timezone = info.timezone_id;

                self.update_local_time();
            }

            Message::Surface(a) => {
                return cosmic::task::message(crate::app::Message::Surface(a));
            }

            Message::None => (),
        }

        Task::none()
    }

    fn set_ntp(&mut self, enable: bool) {
        self.ntp_enabled = enable;

        tokio::task::spawn(async move {
            let client = match zbus::Connection::system().await {
                Ok(client) => client,
                Err(why) => {
                    tracing::error!(?why, "zbus client error");
                    return;
                }
            };

            let timedate_proxy = match TimeDateProxy::new(&client).await {
                Ok(timedate_proxy) => timedate_proxy,
                Err(why) => {
                    tracing::error!(?why, "zbus client error");
                    return;
                }
            };

            _ = timedate_proxy.set_ntp(enable, true).await;
        });
    }

    fn timezone_context_view(&self) -> Element<'_, crate::pages::Message> {
        let mut list = crate::widget::yuos_list_column();

        let search_input = &self.timezone_search.trim().to_lowercase();

        for (id, timezone) in self.timezone_list.iter().enumerate() {
            if search_input.is_empty() || timezone.to_lowercase().contains(search_input) {
                list = list.add(selection_context_item(
                    timezone,
                    Some(id) == self.timezone,
                    Message::Timezone(id),
                ));
            }
        }

        list.apply(Element::from)
            .map(crate::pages::Message::DateAndTime)
    }

    fn update_local_time(&mut self) {
        self.local_time = Some(update_local_time());

        self.formatted_date = match self.local_time {
            Some(ref time) => format_date(time, self.military_time, self.show_seconds),
            None => fl!("unknown"),
        }
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    AutomaticTimezone(bool),
    Error(String),
    MilitaryTime(bool),
    ShowSeconds(bool),
    None,
    FirstDayOfWeek(usize),
    Refresh(Info),
    ShowDate(bool),
    Timezone(usize),
    TimezoneChanged(String),
    TimezoneContext,
    TimezoneSearch(String),
    UpdateTime(usize),
    Surface(surface::Action),
}

impl page::AutoBind<crate::pages::Message> for Page {}

fn date() -> Section<crate::pages::Message> {
    crate::slab!(descriptions {
        title = fl!("time-date");
    });

    Section::default()
        .title(fl!("time-date"))
        .descriptions(descriptions)
        .view::<Page>(move |_binder, page, section| {
            cosmic::widget::column::with_capacity(2)
                .push(
                    crate::widget::yuos_list_column().add(
                        settings::item::builder(&*section.descriptions[title])
                            .description(fl!("time-date", "auto-ntp"))
                            .control(
                                crate::widget::text::body(&page.formatted_date)
                                    .class(crate::theme::secondary_text()),
                            ),
                    ),
                )
                .push_maybe(page.error.as_deref().map(crate::widget::notice))
                .spacing(8)
                .apply(cosmic::Element::from)
                .map(crate::pages::Message::DateAndTime)
        })
}

fn format() -> Section<crate::pages::Message> {
    crate::slab!(descriptions {
        military = fl!("time-format", "twenty-four");
        show_seconds = fl!("time-format", "show-seconds");
        first = fl!("time-format", "first");
        show_date = fl!("time-format", "show-date");
    });

    Section::default()
        .title(fl!("time-format"))
        .descriptions(descriptions)
        .view::<Page>(move |_binder, page, section| {
            crate::widget::yuos_section()
                .title(&section.title)
                // 24-hour toggle
                .add(
                    settings::item::builder(&section.descriptions[military])
                        .toggler(page.military_time, Message::MilitaryTime),
                )
                // Show seconds in time format
                .add(
                    settings::item::builder(&section.descriptions[show_seconds])
                        .toggler(page.show_seconds, Message::ShowSeconds),
                )
                // First day of week
                .add(
                    settings::item::builder(&section.descriptions[first]).control(
                        dropdown::popup_dropdown(
                            &*WEEKDAYS,
                            match page.first_day_of_week {
                                4 => Some(0), // friday
                                5 => Some(1), // saturday
                                0 => Some(3), // monday
                                _ => Some(2), // sunday
                            },
                            |v| {
                                match v {
                                    0 => Message::FirstDayOfWeek(4), // friday
                                    1 => Message::FirstDayOfWeek(5), // saturday
                                    3 => Message::FirstDayOfWeek(0), // monday
                                    _ => Message::FirstDayOfWeek(6), // sunday
                                }
                            },
                            cosmic::iced::window::Id::RESERVED,
                            Message::Surface,
                            |a| {
                                crate::app::Message::PageMessage(
                                    crate::pages::Message::DateAndTime(a),
                                )
                            },
                        ),
                    ),
                )
                // Date on top panel toggle
                .add(
                    settings::item::builder(&section.descriptions[show_date])
                        .toggler(page.show_date_in_top_panel, Message::ShowDate),
                )
                .apply(cosmic::Element::from)
                .map(crate::pages::Message::DateAndTime)
        })
}

fn timezone() -> Section<crate::pages::Message> {
    crate::slab!(descriptions {
        time_zone = fl!("time-zone");
        automatic = fl!("time-zone", "auto");
    });

    Section::default()
        .title(fl!("time-zone"))
        .descriptions(descriptions)
        .view::<Page>(move |_binder, page, section| {
            let title = &section.descriptions[time_zone];
            let current = crate::widget::text::body(
                page.timezone
                    .map(|id| &*page.timezone_list[id])
                    .unwrap_or_default(),
            )
            .class(crate::theme::secondary_text())
            .wrapping(Wrapping::Word);
            let list = crate::widget::yuos_section()
                .title(&section.title)
                .add_maybe(page.automatic_timezone.map(|enabled| {
                    settings::item::builder(&section.descriptions[automatic])
                        .toggler(enabled, Message::AutomaticTimezone)
                }));
            if page.automatic_timezone == Some(true) {
                list.add(settings::item::builder(title).control(current))
            } else {
                list.add(crate::widget::go_next_with_item(
                    title,
                    current,
                    Message::TimezoneContext,
                ))
            }
            .apply(cosmic::Element::from)
            .map(crate::pages::Message::DateAndTime)
        })
}

fn locale() -> Result<Locale, Box<dyn std::error::Error>> {
    let locale_env = std::env::var("LC_TIME").or_else(|_| std::env::var("LANG"))?;

    locale_env
        .split('.')
        .next()
        .ok_or(format!("Can't split the locale {locale_env}"))?
        .replacen("_", "-", 1)
        .parse::<Locale>()
        .map_err(|e| format!("{e:?}").into())
}

fn format_date(date: &DateTime<Gregorian>, military: bool, show_seconds: bool) -> String {
    let Ok(mut locale) = locale() else {
        return String::new();
    };
    // The region decides the format, the App's language the words.
    if let Ok(language) = LANGUAGE_LOADER.current_language().language.as_str().parse() {
        locale.id.language = language;
        locale.id.script = None;
    }

    let mut prefs = DateTimeFormatterPreferences::from(locale);
    prefs.hour_cycle = Some(if military {
        HourCycle::H23
    } else {
        HourCycle::H12
    });

    let mut fs = fieldsets::YMDT::long();
    if !show_seconds {
        fs = fs.with_time_precision(TimePrecision::Minute);
    }

    let dtf = DateTimeFormatter::try_new(prefs, fs).unwrap();

    dtf.format(date).to_string()
}

fn update_local_time() -> DateTime<Gregorian> {
    let now = jiff::Zoned::now();

    DateTime {
        date: Date::try_new_gregorian(now.year() as i32, now.month() as u8, now.day() as u8)
            .unwrap(),
        time: Time::try_new(now.hour() as u8, now.minute() as u8, now.second() as u8, 0).unwrap(),
    }
}

fn get_locale_default_24h() -> bool {
    let Ok(locale) = locale() else { return false };

    let test_time = DateTime {
        date: Date::try_new_gregorian(2024, 1, 1).unwrap(),
        time: Time::try_new(13, 0, 0, 0).unwrap(),
    };

    let prefs = DateTimeFormatterPreferences::from(locale);
    let Ok(dtf) = DateTimeFormatter::try_new(prefs, fieldsets::T::medium()) else {
        return false;
    };

    let formatted = dtf.format(&test_time).to_string();

    // If we see "13" in the output, it's 24-hour format
    // If we see "1" (but not "13"), it's 12-hour format
    formatted.contains("13")
}

fn get_locale_default_first_day() -> usize {
    let Ok(locale) = locale() else { return 6 };
    let Ok(week_info) = week::WeekInformation::try_new(week::WeekPreferences::from(&locale)) else {
        return 6;
    };

    match week_info.first_weekday {
        Weekday::Monday => 0,
        Weekday::Tuesday => 1,
        Weekday::Wednesday => 2,
        Weekday::Thursday => 3,
        Weekday::Friday => 4,
        Weekday::Saturday => 5,
        Weekday::Sunday => 6,
    }
}
