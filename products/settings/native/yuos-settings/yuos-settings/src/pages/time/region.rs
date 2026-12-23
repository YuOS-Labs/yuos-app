// Copyright 2023 System76 <info@system76.com>
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use crate::pages::applications::installed_apps::{self, DesktopApp, app_icon};
use crate::widget::selection_context_item;
use cosmic::app::{ContextDrawer, context_drawer};
use cosmic::iced::{Alignment, Length};
use cosmic::widget::{self, button};
use cosmic::{Apply, Element};
use cosmic::cosmic_config::{self, ConfigGet, ConfigSet};
use yuos_settings_page::Section;
use yuos_settings_page::{self as page, section};
use eyre::Context;
use icu::{
    calendar::{types::Weekday, week},
    datetime::{
        DateTimeFormatter, DateTimeFormatterPreferences, fieldsets,
        input::{Date, DateTime, Time},
    },
    decimal::{DecimalFormatter, input::Decimal},
    locale::Locale,
};
use locales_rs as locale;
use regex::Regex;
use slotmap::{DefaultKey, SlotMap};

/// UI languages Yu OS is translated into: locale and its own name.
const UI_LANGUAGES: [(&str, &str); 2] = [("en_US.UTF-8", "English"), ("zh_CN.UTF-8", "简体中文")];
/// The languages a single App can have, as Yu OS reads them, and their own names.
const APP_LANGUAGES: [&str; 2] = ["en", "zh-CN"];
static APP_LANGUAGE_NAMES: [&str; 2] = ["English", "简体中文"];

#[derive(Clone, Debug)]
pub enum Message {
    AddApp(String),
    AddAppContext,
    AddLanguage(&'static str),
    AddLanguageContext,
    AppLanguage(String, Option<&'static str>),
    RegionSearch(String),
    ExpandLanguagePopover(Option<usize>),
    SelectRegion(DefaultKey),
    SourceContext(SourceContext),
    Refresh(Arc<eyre::Result<PageRefresh>>),
    Error(String),
    RegionContext,
    RemoveLanguage(&'static str),
}

impl From<Message> for crate::app::Message {
    fn from(message: Message) -> Self {
        crate::pages::Message::Region(message).into()
    }
}

impl From<Message> for crate::pages::Message {
    fn from(message: Message) -> Self {
        crate::pages::Message::Region(message)
    }
}

enum ContextView {
    AddApp,
    AddLanguage,
    Region,
}

#[derive(Clone, Debug)]
pub enum SourceContext {
    MoveDown(usize),
    MoveUp(usize),
    Remove(usize),
}

#[derive(Clone, Debug)]
pub struct SystemLocale {
    lang_code: String,
    display_name: String,
    region_name: String,
}

impl Eq for SystemLocale {}

impl Ord for SystemLocale {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.display_name.cmp(&other.display_name)
    }
}

impl PartialOrd for SystemLocale {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for SystemLocale {
    fn eq(&self, other: &Self) -> bool {
        self.display_name == other.display_name
    }
}

#[derive(Debug)]
pub struct PageRefresh {
    config: Option<(cosmic_config::Config, Vec<String>)>,
    /// Locale code of the current UI language.
    language: Option<String>,
    region: Option<SystemLocale>,
    available_regions: SlotMap<DefaultKey, SystemLocale>,
    system_locales: BTreeMap<String, SystemLocale>,
    apps: Vec<DesktopApp>,
    app_languages: BTreeMap<String, String>,
}

#[derive(Default)]
pub struct Page {
    entity: page::Entity,
    config: Option<(cosmic_config::Config, Vec<String>)>,
    context: Option<ContextView>,
    /// Locale code of the current UI language.
    language: Option<String>,
    region: Option<SystemLocale>,
    available_regions: SlotMap<DefaultKey, SystemLocale>,
    system_locales: BTreeMap<String, SystemLocale>,
    /// Installed Yu OS Apps that have a window.
    apps: Vec<DesktopApp>,
    /// Languages of the Apps that do not follow the system, by App id.
    app_languages: BTreeMap<String, String>,
    expanded_source_popover: Option<usize>,
    region_search: String,
    /// Cached LC_NUMERIC locale in icu locale format.
    numeric_locale: Option<Locale>,
    /// Cached LC_TIME locale in icu locale format.
    time_locale: Option<Locale>,
    error: Option<String>,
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
            sections.insert(preferred_languages::section()),
            sections.insert(app_languages::section()),
            sections.insert(formatting::section()),
        ])
    }

    fn info(&self) -> page::Info {
        page::Info::new("time-region", "preferences-region-and-language-symbolic")
            .title(fl!("time-region"))
            .description(fl!("xdg-entry-region-language-comment"))
    }

    fn on_enter(&mut self) -> cosmic::Task<crate::pages::Message> {
        cosmic::task::future(async move { Message::Refresh(Arc::new(page_reload().await)) })
    }

    fn on_leave(&mut self) -> cosmic::Task<crate::pages::Message> {
        self.region_search = String::new();
        self.available_regions = SlotMap::new();
        self.config = None;
        self.context = None;
        self.expanded_source_popover = None;
        self.language = None;
        self.region = None;
        self.system_locales = BTreeMap::new();
        self.apps = Vec::new();
        self.app_languages = BTreeMap::new();
        cosmic::Task::none()
    }

    fn context_drawer(&self) -> Option<ContextDrawer<'_, crate::pages::Message>> {
        Some(match self.context.as_ref()? {
            ContextView::AddApp => context_drawer(
                self.add_app_view().map(crate::pages::Message::from),
                crate::pages::Message::CloseContextDrawer,
            )
            .title(fl!("app-languages", "add")),
            ContextView::AddLanguage => context_drawer(
                self.add_language_view().map(crate::pages::Message::from),
                crate::pages::Message::CloseContextDrawer,
            )
            .title(fl!("add-language", "context")),
            ContextView::Region => {
                let search = crate::widget::search_field("", &self.region_search)
                    .on_input(Message::RegionSearch)
                    .on_clear(Message::RegionSearch(String::new()))
                    .apply(Element::from)
                    .map(crate::pages::Message::from);

                context_drawer(
                    self.region_view().map(crate::pages::Message::from),
                    crate::pages::Message::CloseContextDrawer,
                )
                .title(fl!("region"))
                .header(search)
            }
        })
    }
}

impl Page {
    pub fn update(&mut self, message: Message) -> cosmic::Task<crate::app::Message> {
        match message {
            Message::AddApp(id) => {
                let chinese = self.language.as_ref().is_some_and(|l| l.starts_with("zh"));
                self.set_app_language(id, Some(if chinese { "en" } else { "zh-CN" }));
                return cosmic::task::message(crate::pages::Message::CloseContextDrawer);
            }

            Message::AddAppContext => {
                self.context = Some(ContextView::AddApp);
                return cosmic::Task::done(crate::app::Message::OpenContextDrawer(self.entity));
            }

            Message::AppLanguage(id, language) => self.set_app_language(id, language),

            Message::AddLanguage(code) => {
                if let Some((_, locales)) = self.config.as_mut()
                    && !locales.iter().any(|l| l == code)
                {
                    locales.push(code.to_owned());
                    return self.apply_languages();
                }
            }

            Message::RemoveLanguage(code) => {
                if let Some((_, locales)) = self.config.as_mut()
                    && locales.len() > 1
                {
                    locales.retain(|l| l != code);
                    return self.apply_languages();
                }
            }

            Message::SelectRegion(id) => {
                if let Some((region, language)) =
                    self.available_regions.get(id).zip(self.language.as_ref())
                {
                    self.region = Some(region.clone());

                    let lang = language.clone();
                    let region = region.lang_code.clone();

                    return cosmic::task::future(async move {
                        match set_locale(lang, region.clone()).await {
                            Ok(()) => update_time_settings_after_region_change(region),
                            Err(why) if not_authorized(&why) => (),
                            Err(why) => return Message::Error(format!("{why:#}")),
                        }

                        Message::Refresh(Arc::new(page_reload().await))
                    });
                }
            }

            Message::AddLanguageContext => {
                self.context = Some(ContextView::AddLanguage);
                return cosmic::Task::done(crate::app::Message::OpenContextDrawer(self.entity));
            }

            Message::RegionSearch(search) => {
                self.region_search = search;
            }

            Message::ExpandLanguagePopover(id) => {
                self.expanded_source_popover = id;
            }

            Message::Refresh(result) => match Arc::into_inner(result).unwrap() {
                Ok(page_refresh) => {
                    self.config = page_refresh.config;
                    self.available_regions = page_refresh.available_regions;
                    self.system_locales = page_refresh.system_locales;
                    self.language = page_refresh.language;
                    self.region = page_refresh.region;
                    self.apps = page_refresh.apps;
                    self.app_languages = page_refresh.app_languages;
                    self.numeric_locale = self.icu_locale_from_env("LC_NUMERIC");
                    self.time_locale = self.icu_locale_from_env("LC_TIME");
                    self.error = None;
                }

                Err(why) => {
                    tracing::error!(?why, "failed to get locales from the system");
                    self.error = Some(format!("{why:#}"));
                }
            },

            Message::Error(why) => {
                tracing::error!(why);
                self.error = Some(why);
            }

            Message::RegionContext => {
                self.context = Some(ContextView::Region);
                return cosmic::Task::done(crate::app::Message::OpenContextDrawer(self.entity));
            }

            Message::SourceContext(context_message) => {
                self.expanded_source_popover = None;

                if let Some((_, locales)) = self.config.as_mut() {
                    match context_message {
                        SourceContext::MoveDown(id) => {
                            if id + 1 < locales.len() {
                                locales.swap(id, id + 1);
                            }
                        }

                        SourceContext::MoveUp(id) => {
                            if id > 0 {
                                locales.swap(id, id - 1);
                            }
                        }

                        SourceContext::Remove(id) => {
                            if locales.len() > 1 {
                                locales.remove(id);
                            }
                        }
                    }

                    return self.apply_languages();
                }
            }
        }

        cosmic::Task::none()
    }

    /// Saves the preferred languages and makes the first one the system language.
    fn apply_languages(&mut self) -> cosmic::Task<crate::app::Message> {
        let Some((config, locales)) = self.config.as_ref() else {
            return cosmic::Task::none();
        };
        _ = config.set("system_locales", locales);

        // Build the LANGUAGE string for AccountsService (colon-separated locales)
        let language_list = build_language_list(locales);

        let Some(language) = locales.first().cloned() else {
            return cosmic::Task::none();
        };
        self.language = Some(language.clone());
        let region = self
            .region
            .as_ref()
            .map_or_else(|| language.clone(), |region| region.lang_code.clone());

        cosmic::task::future(async move {
            let set = async {
                set_locale(language, region).await?;
                // Set the LANGUAGE variable via AccountsService
                set_user_language(language_list).await
            }
            .await;
            if let Err(why) = set
                && !not_authorized(&why)
            {
                return Message::Error(format!("{why:#}"));
            }

            Message::Refresh(Arc::new(page_reload().await))
        })
    }

    /// Gives an App its own language, or lets it follow the system again.
    fn set_app_language(&mut self, id: String, language: Option<&str>) {
        match language {
            Some(language) => self.app_languages.insert(id, language.to_owned()),
            None => self.app_languages.remove(&id),
        };
        if let Err(why) = save_app_languages(&self.app_languages) {
            tracing::error!(?why, "failed to save the App languages");
            self.error = Some(why.to_string());
        }
    }

    fn add_app_view(&self) -> cosmic::Element<'_, crate::pages::Message> {
        let mut list = widget::list_column::with_capacity(self.apps.len());

        for app in &self.apps {
            if !self.app_languages.contains_key(&app.id) {
                list = list.add(
                    widget::settings::item_row(vec![
                        app_icon(&app.icon, 24).into(),
                        crate::widget::text::body(&app.name)
                            .width(Length::Fill)
                            .into(),
                    ])
                    .apply(widget::list::button)
                    .on_press(Message::AddApp(app.id.clone())),
                );
            }
        }

        list.apply(Element::from).map(crate::pages::Message::Region)
    }

    fn add_language_view(&self) -> cosmic::Element<'_, crate::pages::Message> {
        let mut list = widget::list_column::with_capacity(UI_LANGUAGES.len());

        for (code, name) in UI_LANGUAGES {
            let is_added = self
                .config
                .as_ref()
                .is_some_and(|(_, locales)| locales.iter().any(|l| l == code));

            list = list.add(selection_context_item(
                name,
                is_added,
                if is_added {
                    Message::RemoveLanguage(code)
                } else {
                    Message::AddLanguage(code)
                },
            ))
        }

        list.apply(Element::from).map(crate::pages::Message::Region)
    }

    fn icu_locale_from_env(&self, key: &'static str) -> Option<Locale> {
        self.system_locales
            .get(key)
            .or_else(|| self.system_locales.get("LANG"))
            .map_or("en-US", |locale| &locale.lang_code)
            .split('.')
            .next()
            .unwrap_or("en-US")
            .replacen('_', "-", 1)
            .parse::<Locale>()
            .ok()
    }

    fn formatted_date(&self) -> String {
        let Some(locale) = self.time_locale.as_ref() else {
            return String::new();
        };

        let prefs = DateTimeFormatterPreferences::from(locale);
        let dtf = DateTimeFormatter::try_new(prefs, fieldsets::YMD::medium()).unwrap();

        let datetime = DateTime {
            date: Date::try_new_gregorian(1776, 7, 4).unwrap(),
            time: Time::try_new(12, 0, 0, 0).unwrap(),
        };

        dtf.format(&datetime).to_string()
    }

    fn formatted_dates_and_times(&self) -> String {
        let Some(locale) = self.time_locale.as_ref() else {
            return String::new();
        };

        let prefs = DateTimeFormatterPreferences::from(locale);
        let dtf = DateTimeFormatter::try_new(prefs, fieldsets::YMDT::long()).unwrap();

        let datetime = DateTime {
            date: Date::try_new_gregorian(1776, 7, 4).unwrap(),
            time: Time::try_new(13, 0, 0, 0).unwrap(),
        };

        dtf.format(&datetime).to_string()
    }

    fn formatted_time(&self) -> String {
        let Some(locale) = self.time_locale.as_ref() else {
            return String::new();
        };

        let prefs = DateTimeFormatterPreferences::from(locale);
        let dtf = DateTimeFormatter::try_new(prefs, fieldsets::T::medium()).unwrap();

        let datetime = DateTime {
            date: Date::try_new_gregorian(1776, 7, 4).unwrap(),
            time: Time::try_new(13, 0, 0, 0).unwrap(),
        };

        dtf.format(&datetime).to_string()
    }

    fn formatted_numbers(&self) -> String {
        let Some(locale) = self.numeric_locale.as_ref() else {
            return String::new();
        };

        let formatter = DecimalFormatter::try_new(locale.into(), Default::default()).unwrap();
        let mut value = Decimal::from(123456789);
        value.multiply_pow10(-2);

        formatter.format(&value).to_string()
    }

    fn region_view(&self) -> cosmic::Element<'_, crate::pages::Message> {
        let mut list = widget::list_column::with_capacity(self.available_regions.len());

        let search_input = &self.region_search.trim().to_lowercase();

        for (id, locale) in &self.available_regions {
            if search_input.is_empty() || locale.display_name.to_lowercase().contains(search_input)
            {
                let is_selected = self
                    .region
                    .as_ref()
                    .is_some_and(|l| l.lang_code == locale.lang_code);

                list = list.add(selection_context_item(
                    &locale.region_name,
                    is_selected,
                    if is_selected {
                        None
                    } else {
                        Some(Message::SelectRegion(id))
                    },
                ))
            }
        }

        list.apply(Element::from).map(crate::pages::Message::Region)
    }
}

impl page::AutoBind<crate::pages::Message> for Page {}

mod preferred_languages {
    use super::{Message, UI_LANGUAGES};
    use cosmic::{
        Apply,
        iced::{Alignment, Length},
        widget,
    };
    use yuos_settings_page::Section;

    pub fn section() -> Section<crate::pages::Message> {
        crate::slab!(descriptions {
            pref_lang_desc = fl!("preferred-languages", "desc");
            add_lang_txt = fl!("add-language");
        });

        Section::default()
            .title(fl!("preferred-languages"))
            .descriptions(descriptions)
            .view::<super::Page>(move |_binder, page, section| {
                let title = crate::widget::text::body(&section.title).font(cosmic::font::bold());

                let description = crate::widget::text::body(&section.descriptions[pref_lang_desc]);

                let mut content = crate::widget::yuos_section();

                if let Some((_config, locales)) = page.config.as_ref() {
                    for (id, locale) in locales.iter().enumerate() {
                        if let Some((_, name)) = UI_LANGUAGES.iter().find(|(l, _)| l == locale) {
                            content = content.add(super::language_element(
                                id,
                                (*name).to_owned(),
                                page.expanded_source_popover,
                            ));
                        }
                    }
                }

                let add_language_button =
                    crate::widget::standard_button(&section.descriptions[add_lang_txt])
                        .on_press(Message::AddLanguageContext)
                        .apply(widget::container)
                        .width(Length::Fill)
                        .align_x(Alignment::End);

                widget::column::with_capacity(5)
                    .push(title)
                    .push(description)
                    .push(content)
                    .push(add_language_button)
                    .push_maybe(page.error.as_deref().map(crate::widget::text::body))
                    .spacing(cosmic::theme::spacing().space_xxs)
                    .apply(cosmic::Element::from)
                    .map(Into::into)
            })
    }
}

mod app_languages {
    use super::{APP_LANGUAGE_NAMES, APP_LANGUAGES, Message, app_icon};
    use cosmic::{
        Apply,
        iced::{Alignment, Length},
        widget,
    };
    use yuos_settings_page::Section;

    pub fn section() -> Section<crate::pages::Message> {
        crate::slab!(descriptions {
            app_lang_desc = fl!("app-languages", "desc");
            add_app_txt = fl!("app-languages", "add");
        });

        Section::default()
            .title(fl!("app-languages"))
            .descriptions(descriptions)
            .view::<super::Page>(move |_binder, page, section| {
                let spacing = cosmic::theme::spacing();

                let title = crate::widget::text::body(&section.title).font(cosmic::font::bold());

                let description = crate::widget::text::body(&section.descriptions[app_lang_desc]);

                let mut content = None;

                for app in &page.apps {
                    let Some(language) = page.app_languages.get(&app.id) else {
                        continue;
                    };
                    let id = app.id.clone();
                    let languages = widget::dropdown(
                        APP_LANGUAGE_NAMES.as_slice(),
                        APP_LANGUAGES.iter().position(|tag| tag == language),
                        move |index| Message::AppLanguage(id.clone(), Some(APP_LANGUAGES[index])),
                    )
                    .padding([3, 6])
                    .text_size(13.0);
                    let remove = crate::widget::icon_action("edit-delete-symbolic")
                        .on_press(Message::AppLanguage(app.id.clone(), None));

                    let row = widget::row::with_capacity(4)
                        .push(app_icon(&app.icon, 24))
                        .push(crate::widget::text::body(&app.name).width(Length::Fill))
                        .push(languages)
                        .push(remove)
                        .align_y(Alignment::Center)
                        .spacing(spacing.space_xs);

                    content = Some(content.unwrap_or_else(crate::widget::yuos_section).add(row));
                }

                let add_app_button =
                    crate::widget::standard_button(&section.descriptions[add_app_txt])
                        .on_press(Message::AddAppContext)
                        .apply(widget::container)
                        .width(Length::Fill)
                        .align_x(Alignment::End);

                widget::column::with_capacity(4)
                    .push(title)
                    .push(description)
                    .push_maybe(content)
                    .push(add_app_button)
                    .spacing(spacing.space_xxs)
                    .apply(cosmic::Element::from)
                    .map(Into::into)
            })
    }
}

mod formatting {
    use super::Message;
    use cosmic::{Apply, widget};
    use yuos_settings_page::Section;

    pub fn section() -> Section<crate::pages::Message> {
        crate::slab!(descriptions {
            formatting_txt = fl!("formatting");
            dates_txt = fl!("formatting", "dates");
            time_txt = fl!("formatting", "time");
            date_and_time_txt = fl!("formatting", "date-and-time");
            numbers_txt = fl!("formatting", "numbers");
            region_txt = fl!("region");
        });

        Section::default()
            .title(fl!("formatting"))
            .descriptions(descriptions)
            .view::<super::Page>(move |_binder, page, section| {
                let desc = &section.descriptions;

                let dates = widget::row::with_capacity(2)
                    .push(crate::widget::text::body(&desc[dates_txt]))
                    .push(crate::widget::text::body(page.formatted_date()).font(cosmic::font::bold()))
                    .spacing(4);

                let time = widget::row::with_capacity(2)
                    .push(crate::widget::text::body(&desc[time_txt]))
                    .push(crate::widget::text::body(page.formatted_time()).font(cosmic::font::bold()))
                    .spacing(4);

                let dates_and_times = widget::row::with_capacity(2)
                    .push(crate::widget::text::body(&desc[date_and_time_txt]))
                    .push(
                        crate::widget::text::body(page.formatted_dates_and_times())
                            .font(cosmic::font::bold()),
                    )
                    .spacing(4);

                let numbers = widget::row::with_capacity(2)
                    .push(crate::widget::text::body(&desc[numbers_txt]))
                    .push(crate::widget::text::body(page.formatted_numbers()).font(cosmic::font::bold()))
                    .spacing(4);

                // TODO: Display measurement and paper demos

                // let measurement = widget::row::with_capacity(2)
                //     .push(crate::widget::text::body(measurement_label.clone()))
                //     .push(crate::widget::text::body("").font(cosmic::font::bold()))
                //     .spacing(4);

                // let paper = widget::row::with_capacity(2)
                //     .push(crate::widget::text::body(paper_label.clone()))
                //     .push(crate::widget::text::body("").font(cosmic::font::bold()))
                //     .spacing(4);

                let formatted_demo = widget::column::with_capacity(6)
                    .push(dates)
                    .push(time)
                    .push(dates_and_times)
                    .push(numbers)
                    // .push(measurement)
                    // .push(paper)
                    .spacing(4)
                    .padding(5.0)
                    .apply(|column| widget::settings::item_row(vec![column.into()]));

                let region = page
                    .region
                    .as_ref()
                    .map(|locale| locale.region_name.as_str())
                    .unwrap_or("");

                let select_region = crate::widget::go_next_with_item(
                    &desc[region_txt],
                    crate::widget::text::body(region),
                    Message::RegionContext,
                );

                crate::widget::yuos_section()
                    .title(&desc[formatting_txt])
                    .add(formatted_demo)
                    .add(select_region)
                    .apply(cosmic::Element::from)
                    .map(Into::into)
            })
    }
}

pub async fn page_reload() -> eyre::Result<PageRefresh> {
    let conn = zbus::Connection::system()
        .await
        .wrap_err_with(|| fl!("region-error-read"))?;

    let registry = locale::Registry::new().wrap_err_with(|| fl!("region-error-read"))?;

    let system_locales: BTreeMap<String, SystemLocale> = locale1::locale1Proxy::new(&conn)
        .await
        .wrap_err_with(|| fl!("region-error-read"))?
        .locale()
        .await
        .wrap_err_with(|| fl!("region-error-read"))?
        .into_iter()
        .filter_map(|expression| {
            let mut fields = expression.split('=');
            let var = fields.next()?;
            let lang_code = fields.next()?;
            let locale = registry.locale(lang_code)?;

            Some((
                var.to_owned(),
                localized_locale(&locale, lang_code.to_owned()),
            ))
        })
        .collect();

    let config = cosmic_config::Config::new("com.yuos.Settings", 1)
        .ok()
        .map(|context| {
            let saved = context
                .get::<Vec<String>>("system_locales")
                .unwrap_or_else(|_| {
                    system_locales
                        .get("LANG")
                        .map(|l| l.lang_code.clone())
                        .into_iter()
                        .collect()
                });

            (context, ui_languages(&saved))
        });

    let language = system_locales
        .get("LC_ALL")
        .or_else(|| system_locales.get("LANG"))
        .map(|l| l.lang_code.clone());

    let region = system_locales
        .get("LC_TIME")
        .or_else(|| system_locales.get("LANG"))
        .cloned();

    let mut regions = BTreeSet::new();

    // Use 'locale -a' instead of 'localectl list-locales' for OpenRC compatibility
    let output_result = tokio::process::Command::new("locale")
        .arg("-a")
        .output()
        .await;

    let locale_list = match output_result {
        Ok(output) => parse_locale_output(&String::from_utf8_lossy(&output.stdout)),
        Err(why) => {
            tracing::error!(?why, "failed to list available locales using 'locale -a'");
            Vec::new()
        }
    };

    for line in locale_list {
        if let Some(locale) = registry.locale(&line) {
            regions.insert(localized_locale(&locale, line));
        }
    }

    let mut available_regions = SlotMap::new();
    for region in regions {
        available_regions.insert(region);
    }

    let apps = tokio::task::spawn_blocking(installed_apps::desktop_apps)
        .await
        .unwrap_or_default();

    Ok(PageRefresh {
        config,
        language,
        region,
        available_regions,
        system_locales,
        apps,
        app_languages: load_app_languages(),
    })
}

/// Yu OS reads this file when it starts an App; Apps without an entry follow the system.
fn app_languages_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_default()
        .join(".config/yuos/app-languages.json")
}

fn load_app_languages() -> BTreeMap<String, String> {
    std::fs::read(app_languages_path())
        .ok()
        .and_then(|file| serde_json::from_slice(&file).ok())
        .unwrap_or_default()
}

fn save_app_languages(languages: &BTreeMap<String, String>) -> std::io::Result<()> {
    let path = app_languages_path();
    let temporary = path.with_extension("json.tmp");
    if let Some(directory) = path.parent() {
        std::fs::create_dir_all(directory)?;
    }
    std::fs::write(&temporary, serde_json::to_vec_pretty(languages)?)?;
    std::fs::rename(&temporary, &path)
}

/// Maps saved locales to the supported UI languages, one entry each, in order.
fn ui_languages(saved: &[String]) -> Vec<String> {
    let mut languages = Vec::new();
    for locale in saved {
        for (code, _) in UI_LANGUAGES {
            if locale.get(..2) == code.get(..2) && !languages.iter().any(|l| l == code) {
                languages.push(code.to_owned());
            }
        }
    }
    if languages.is_empty() {
        languages.push(UI_LANGUAGES[0].0.to_owned());
    }
    languages
}

fn language_element(
    id: usize,
    description: String,
    expanded_source_popover: Option<usize>,
) -> cosmic::Element<'static, Message> {
    let expanded = expanded_source_popover.is_some_and(|expanded_id| expanded_id == id);

    widget::settings::item(description, popover_button(id, expanded)).into()
}

fn localized_iso_codes(locale: &locale::Locale) -> (String, String) {
    let mut language = gettextrs::dgettext("iso_639", &locale.language.display_name);
    let country = gettextrs::dgettext("iso_3166", &locale.territory.display_name);

    // Ensure language is title-cased.
    let mut chars = language.chars();
    if let Some(c) = chars.next() {
        language = c.to_uppercase().collect::<String>() + chars.as_str();
    }

    (language, country)
}

fn localized_locale(locale: &locale::Locale, lang_code: String) -> SystemLocale {
    let (language, country) = localized_iso_codes(locale);

    SystemLocale {
        lang_code,
        display_name: format!("{language} ({country})"),
        region_name: fl!("region-name", region = country, language = language),
    }
}

fn popover_button(id: usize, expanded: bool) -> Element<'static, Message> {
    let on_press = Message::ExpandLanguagePopover(if expanded { None } else { Some(id) });

    let button = button::icon(widget::icon::from_name("view-more-symbolic"))
        .extra_small()
        .on_press(on_press);

    if expanded {
        widget::popover(button)
            .position(widget::popover::Position::Bottom)
            .popup(popover_menu(id))
            .on_close(Message::ExpandLanguagePopover(None))
            .into()
    } else {
        button.into()
    }
}

fn popover_menu(id: usize) -> Element<'static, Message> {
    widget::column::with_children([
        popover_menu_row(
            id,
            fl!("keyboard-sources", "move-up"),
            SourceContext::MoveUp,
        ),
        widget::divider::horizontal::default()
            .apply(widget::container)
            .padding([0, 8])
            .into(),
        popover_menu_row(
            id,
            fl!("keyboard-sources", "move-down"),
            SourceContext::MoveDown,
        ),
        widget::divider::horizontal::default()
            .apply(widget::container)
            .padding([0, 8])
            .into(),
        popover_menu_row(id, fl!("keyboard-sources", "remove"), SourceContext::Remove),
    ])
    .width(Length::Fixed(200.0))
    .apply(widget::container)
    .padding(cosmic::theme::spacing().space_xxs)
    .class(cosmic::theme::Container::Dropdown)
    .into()
}

fn popover_menu_row(
    id: usize,
    label: String,
    message: impl Fn(usize) -> SourceContext + 'static,
) -> cosmic::Element<'static, Message> {
    let spacing = cosmic::theme::spacing();
    crate::widget::text::body(label)
        .align_y(Alignment::Center)
        .apply(button::custom)
        .padding([spacing.space_xxxs, spacing.space_xs])
        .width(Length::Fill)
        .class(cosmic::theme::Button::MenuItem)
        .on_press(Message::SourceContext(message(id)))
        .apply(Element::from)
}

/// No valid password was entered, so the locale stays as it was.
fn not_authorized(why: &eyre::Report) -> bool {
    why.downcast_ref().is_some_and(crate::utils::not_authorized)
}

/// Sets the system locale using D-Bus instead of localectl for OpenRC compatibility.
pub async fn set_locale(lang: String, region: String) -> eyre::Result<()> {
    tracing::debug!("setting locale lang={lang}, region={region}");

    let conn = zbus::Connection::system()
        .await
        .wrap_err_with(|| fl!("region-error-save"))?;

    let proxy = locale1::locale1Proxy::new(&conn)
        .await
        .wrap_err_with(|| fl!("region-error-save"))?;

    let locale_settings = build_locale_settings(&lang, &region);
    let locale_strs: Vec<&str> = locale_settings.iter().map(|s| s.as_str()).collect();

    proxy
        .set_locale(&locale_strs, true)
        .await
        .wrap_err_with(|| fl!("region-error-save"))?;

    tracing::debug!("successfully set locale via D-Bus");
    Ok(())
}

/// Sets the user's preferred language list via AccountsService D-Bus.
/// This updates the LANGUAGE environment variable for gettext-based applications.
/// The language_list should be a colon-separated string like "zh_CN:zh:en_US:en".
pub async fn set_user_language(language_list: String) -> eyre::Result<()> {
    let conn = zbus::Connection::system()
        .await
        .wrap_err_with(|| fl!("region-error-save"))?;

    let uid = rustix::process::getuid().as_raw() as u64;

    let user_proxy = accounts_zbus::UserProxy::from_uid(&conn, uid)
        .await
        .wrap_err_with(|| fl!("region-error-save"))?;

    user_proxy
        .set_language(&language_list)
        .await
        .wrap_err_with(|| fl!("region-error-save"))?;

    tracing::debug!("set user language via AccountsService: {language_list}");
    Ok(())
}

fn parse_locale(locale: &str) -> Option<Locale> {
    locale
        .split('.')
        .next()?
        .replacen('_', "-", 1)
        .parse::<Locale>()
        .ok()
}

fn get_default_24h(locale: &str) -> bool {
    let Some(locale) = parse_locale(locale) else {
        return false;
    };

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

fn get_default_first_day(locale: &str) -> usize {
    let Some(locale) = parse_locale(locale) else {
        return 6;
    };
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

fn update_time_settings_after_region_change(region: String) {
    // Create the same config that date.rs uses
    let cosmic_applet_config = match cosmic_config::Config::new("com.yuos.AppletTime", 1) {
        Ok(config) => config,
        Err(err) => {
            tracing::error!(
                ?err,
                "Failed to create cosmic applet config for time settings"
            );
            return;
        }
    };

    // Update military_time based on new locale
    let new_military_time = get_default_24h(&region);
    if let Err(why) = cosmic_applet_config.set("military_time", new_military_time) {
        tracing::error!(?why, "Failed to update military_time after region change");
    }
    if let Err(why) = crate::shell_config::set_twenty_four_hour_clock(new_military_time) {
        tracing::error!(?why, "Failed to update the desktop clock after region change");
    }

    // Update first_day_of_week based on new locale
    let new_first_day = get_default_first_day(&region);
    if let Err(why) = cosmic_applet_config.set("first_day_of_week", new_first_day) {
        tracing::error!(
            ?why,
            "Failed to update first_day_of_week after region change"
        );
    }
}

/// Builds a colon-separated language list for the LANGUAGE environment variable.
/// Converts locales like ["zh_CN.UTF-8", "en_US.UTF-8"] to "zh_CN:zh:en_US:en".
///
/// Important: The list stops at English locales since English is typically the
/// source language and doesn't need translation files. This prevents fallback
/// to other languages when English is selected.
fn build_language_list(locales: &[String]) -> String {
    let mut parts = Vec::new();

    for locale in locales {
        // Parse locale: language_TERRITORY[.CODESET][@MODIFIER]
        // We want to extract "language_TERRITORY" without codeset or modifier
        let base = strip_locale_suffix(locale);

        // Get the language-only code (e.g., "zh" from "zh_CN")
        let lang = base.split('_').next().unwrap_or(&base);

        // Add the full locale code (e.g., "zh_CN")
        parts.push(base.clone());

        // Add the language-only code as fallback if different
        if lang != base {
            parts.push(lang.to_string());
        }

        // Stop after English - it's the source language and needs no translation
        if lang == "en" {
            break;
        }
    }

    parts.join(":")
}

/// Strips the codeset (.UTF-8) and modifier (@latin) from a locale string.
/// "de_DE.UTF-8" -> "de_DE"
/// "sr_RS@latin" -> "sr_RS"
/// "sr_RS.UTF-8@latin" -> "sr_RS"
fn strip_locale_suffix(locale: &str) -> String {
    // First strip the codeset (everything from '.' onwards)
    let without_codeset = locale.split('.').next().unwrap_or(locale);
    // Then strip the modifier (everything from '@' onwards)
    without_codeset
        .split('@')
        .next()
        .unwrap_or(without_codeset)
        .to_string()
}

/// Parses the output from `locale -a` command and returns a vector of locale strings.
/// Filters out pseudo-locales (C, POSIX) and accepts only allowed character encodings.
fn parse_locale_output(output: &str) -> Vec<String> {
    // Regex to match pseudo-locales: C or POSIX, optionally followed by .anything
    let pseudo_locale_re = Regex::new(r"^(C|POSIX)(\.|$)").unwrap();

    // Regex to match UTF-8 encoded locales (case-insensitive)
    // Supports optional modifiers after encoding (e.g., @euro, @valencia)
    let utf8_encoding_re = Regex::new(r"(?i)\.(utf-?8)(@.*)?$").unwrap();

    output
        .lines()
        .map(|line| line.trim())
        .filter(|line| !pseudo_locale_re.is_match(line))
        .filter(|line| utf8_encoding_re.is_match(line))
        .map(|line| line.to_string())
        .collect()
}

/// Builds the locale settings array for D-Bus SetLocale call.
/// Sets LANG to the language parameter and all LC_* variables to the region parameter.
fn build_locale_settings(lang: &str, region: &str) -> Vec<String> {
    vec![
        format!("LANG={}", lang),
        format!("LC_ADDRESS={}", region),
        format!("LC_IDENTIFICATION={}", region),
        format!("LC_MEASUREMENT={}", region),
        format!("LC_MONETARY={}", region),
        format!("LC_NAME={}", region),
        format!("LC_NUMERIC={}", region),
        format!("LC_PAPER={}", region),
        format!("LC_TELEPHONE={}", region),
        format!("LC_TIME={}", region),
    ]
}

#[cfg(test)]
mod tests {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/test/unit/pages/time/region.rs"
    ));
}
