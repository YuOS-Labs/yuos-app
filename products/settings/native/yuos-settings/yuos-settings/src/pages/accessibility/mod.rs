use crate::widget::text;
use cosmic::{
    Apply, Element, Task,
    cosmic_theme::{CosmicPalette, ThemeBuilder},
    iced::core::text::Wrapping,
    surface,
    theme::CosmicTheme,
    widget::{dropdown, settings},
};
pub use cosmic_comp_config::ZoomMovement;
use crate::owner_config::{self as cosmic_config, Config, ConfigGet, ConfigSet, CosmicConfigEntry};
use yuos_settings_accessibility_subscription as a11y_bus;
use cosmic_settings_daemon_config::CosmicSettingsDaemonConfig;
use yuos_settings_page::{
    self as page, Insert,
    section::{self, Section},
};
use num_traits::FromPrimitive;
use slotmap::SlotMap;

pub mod magnifier;
pub mod motion;
pub mod text_size;
use yuos_settings_a11y_manager_subscription::ColorFilter;
use tokio::sync::mpsc::UnboundedSender;

#[derive(Debug)]
pub struct Page {
    comp_config: Config,
    magnifier_state: bool,
    screen_inverted: bool,
    screen_filter_active: bool,
    screen_filter_selection: ColorFilter,
    screen_filter_selections: Vec<String>,

    theme: Box<cosmic::cosmic_theme::Theme>,
    high_contrast: Option<bool>,
    daemon_config: CosmicSettingsDaemonConfig,
    daemon_helper: cosmic_config::Config,
    dbus_sender: Option<UnboundedSender<a11y_bus::Request>>,
    reader_enabled: bool,
}

impl Default for Page {
    fn default() -> Self {
        let daemon_helper = Config::new("com.yuos.SettingsDaemon", 1).unwrap();
        let mut page = Page {
            dbus_sender: None,
            comp_config: Config::new("com.yuos.Comp", 1).unwrap(),
            magnifier_state: false,
            screen_inverted: false,
            screen_filter_active: false,
            screen_filter_selection: ColorFilter::Greyscale,
            screen_filter_selections: vec![
                // This order has to match the representation of `ColorFilter`
                fl!("color-filter", "greyscale"),
                fl!("color-filter", "deuteranopia"),
                fl!("color-filter", "protanopia"),
                fl!("color-filter", "tritanopia"),
            ],

            theme: Box::default(),
            high_contrast: None,
            daemon_config: CosmicSettingsDaemonConfig::get_entry(&daemon_helper)
                .unwrap_or_default(),
            daemon_helper,
            reader_enabled: false,
        };
        page.load_screen_state();
        page
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    A11yBus(a11y_bus::Response),
    HighContrast(bool),
    ScreenReaderEnabled(bool),
    SetScreenFilterActive(bool),
    SetScreenFilterSelection(ColorFilter),
    SetScreenInverted(bool),
    SetSoundMono(bool),
    Surface(surface::Action),
    SystemTheme(Box<cosmic::cosmic_theme::Theme>),
}

impl From<Message> for crate::pages::Message {
    fn from(message: Message) -> Self {
        crate::pages::Message::Accessibility(message)
    }
}

impl From<Message> for crate::app::Message {
    fn from(message: Message) -> Self {
        crate::app::Message::PageMessage(message.into())
    }
}

impl page::Page<crate::pages::Message> for Page {
    fn info(&self) -> page::Info {
        page::Info::new(
            "accessibility",
            "preferences-desktop-accessibility-symbolic",
        )
        .title(fl!("accessibility"))
    }

    fn content(
        &self,
        sections: &mut SlotMap<section::Entity, page::Section<crate::pages::Message>>,
    ) -> Option<page::Content> {
        Some(vec![sections.insert(vision()), sections.insert(hearing())])
    }

    fn on_enter(&mut self) -> cosmic::Task<crate::pages::Message> {
        self.load_screen_state();

        cosmic::Task::none()
    }

    fn subscription(
        &self,
        _core: &cosmic::Core,
    ) -> cosmic::iced::Subscription<crate::pages::Message> {
        a11y_bus::subscription().map(|m| super::Message::Accessibility(Message::A11yBus(m)))
    }
}

impl page::AutoBind<crate::pages::Message> for Page {
    fn sub_pages(page: Insert<crate::pages::Message>) -> Insert<crate::pages::Message> {
        page.sub_page::<magnifier::Page>().sub_page::<motion::Page>().sub_page::<text_size::Page>()
    }
}

pub fn vision() -> section::Section<crate::pages::Message> {
    crate::slab!(descriptions {
        screen_reader = fl!("accessibility", "screen-reader");
        magnifier = fl!("magnifier");
        vision = fl!("accessibility", "vision");
        on = fl!("accessibility", "on");
        off = fl!("accessibility", "off");
        high_contrast = fl!("accessibility", "high-contrast");
        invert_colors = fl!("accessibility", "invert-colors");
        color_filters = fl!("accessibility", "color-filters");
        color_filter_type = fl!("color-filter");
    });

    Section::default()
        .title(&descriptions[vision])
        .descriptions(descriptions)
        .view::<Page>(move |binder, page, section| {
            let descriptions = &section.descriptions;

            let (magnifier_entity, _magnifier_info) = binder
                .info
                .iter()
                .find(|(_, v)| v.id == "accessibility_magnifier")
                .expect("magnifier page not found");

            let status_text = if page.magnifier_state {
                &descriptions[on]
            } else {
                &descriptions[off]
            };

            crate::widget::yuos_section()
                .title(&section.title)
                .add(
                    settings::item::builder(&descriptions[screen_reader]).toggler(
                        page.reader_enabled,
                        |enabled| {
                            crate::pages::Message::from(Message::ScreenReaderEnabled(enabled))
                        },
                    ),
                )
                .add(crate::widget::go_next_with_item(
                    &descriptions[magnifier],
                    text::body(status_text).wrapping(Wrapping::Word),
                    crate::pages::Message::Page(magnifier_entity),
                ))
                .add(
                    settings::item::builder(&descriptions[high_contrast])
                        .toggler(page.theme.is_high_contrast, |enable| {
                            Message::HighContrast(enable).into()
                        }),
                )
                .add(
                    settings::item::builder(&descriptions[invert_colors])
                        .toggler(page.screen_inverted, |set| {
                            Message::SetScreenInverted(set).into()
                        }),
                )
                .add(
                    settings::item::builder(&descriptions[color_filters])
                        .toggler(page.screen_filter_active, |set| {
                            Message::SetScreenFilterActive(set).into()
                        }),
                )
                .add({
                    let dropdown = cosmic::Element::from(dropdown::popup_dropdown(
                        &page.screen_filter_selections,
                        Some(page.screen_filter_selection as usize),
                        move |idx| {
                            let filter = ColorFilter::from_usize(idx).unwrap_or_default();
                            Message::SetScreenFilterSelection(filter)
                        },
                        cosmic::iced::window::Id::RESERVED,
                        Message::Surface,
                        |a| {
                            crate::app::Message::PageMessage(crate::pages::Message::Accessibility(
                                a,
                            ))
                        },
                    ))
                    .map(crate::pages::Message::Accessibility);

                    settings::item::builder(&descriptions[color_filter_type]).control(dropdown)
                })
                .into()
        })
}

pub fn hearing() -> section::Section<crate::pages::Message> {
    crate::slab!(descriptions {
        hearing = fl!("hearing");
        mono = fl!("hearing", "mono");
    });

    Section::default()
        .title(&descriptions[hearing])
        .descriptions(descriptions)
        .view::<Page>(move |_, page, section| {
            let descriptions = &section.descriptions;

            crate::widget::yuos_section()
                .title(&section.title)
                .add(
                    settings::item::builder(&descriptions[mono])
                        .toggler(page.daemon_config.mono_sound, Message::SetSoundMono),
                )
                .apply(Element::from)
                .map(crate::pages::Message::Accessibility)
        })
}

impl Page {
    fn load_screen_state(&mut self) {
        let enabled = |key: &str| self.comp_config.get(key).unwrap_or_default();
        self.magnifier_state = enabled("magnifier_enabled");
        self.screen_inverted = enabled("screen_inverted");
        self.screen_filter_active = enabled("screen_filter_active");
        self.screen_filter_selection = match self
            .comp_config
            .get::<String>("screen_filter")
            .unwrap_or_default()
            .as_str()
        {
            "Deuteranopia" => ColorFilter::Deuteranopia,
            "Protanopia" => ColorFilter::Protanopia,
            "Tritanopia" => ColorFilter::Tritanopia,
            _ => ColorFilter::Greyscale,
        };
    }

    fn save_screen_state<T: serde::Serialize>(&self, key: &str, value: T) {
        if let Err(err) = self.comp_config.set(key, value) {
            tracing::error!(?err, key, "failed to save screen preference");
        } else {
            #[cfg(feature = "page-input")]
            crate::pages::input::reload_hyprland_input();
        }
    }

    pub fn update(&mut self, message: Message) -> cosmic::iced::Task<crate::app::Message> {
        match message {
            Message::SystemTheme(theme) => {
                self.theme = theme;
            }
            Message::HighContrast(enabled) => {
                if self.theme.is_high_contrast == enabled
                    || self.high_contrast.is_some_and(|hc| hc == enabled)
                {
                    return Task::none();
                }
                self.high_contrast = Some(enabled);

                _ = std::thread::spawn(move || {
                    let set_hc = |is_dark: bool| {
                        let builder_config = if is_dark {
                            Config::new(cosmic::cosmic_theme::DARK_THEME_BUILDER_ID, ThemeBuilder::VERSION)?
                        } else {
                            Config::new(cosmic::cosmic_theme::LIGHT_THEME_BUILDER_ID, ThemeBuilder::VERSION)?
                        };
                        let mut builder = match ThemeBuilder::get_entry(&builder_config) {
                            Ok(b) => b,
                            Err((errs, b)) => {
                                tracing::warn!("{errs:?}");
                                b
                            }
                        };

                        builder.palette = if is_dark {
                            if enabled {
                                CosmicPalette::HighContrastDark(builder.palette.inner())
                            } else {
                                CosmicPalette::Dark(builder.palette.inner())
                            }
                        } else if enabled {
                            CosmicPalette::HighContrastLight(builder.palette.inner())
                        } else {
                            CosmicPalette::Light(builder.palette.inner())
                        };
                        builder_config.write_entry(&builder)?;

                        let new_theme = builder.build();

                        let theme_config = if is_dark {
                            Config::new(cosmic::cosmic_theme::DARK_THEME_ID, CosmicTheme::VERSION)?
                        } else {
                            Config::new(cosmic::cosmic_theme::LIGHT_THEME_ID, CosmicTheme::VERSION)?
                        };

                        theme_config.write_entry(&new_theme)?;

                        Result::<(), cosmic_config::Error>::Ok(())
                    };
                    if let Err(err) = set_hc(true) {
                        tracing::warn!("{err:?}");
                    }
                    if let Err(err) = set_hc(false) {
                        tracing::warn!("{err:?}");
                    }
                });
            }
            Message::SetScreenInverted(inverted) => {
                self.screen_inverted = inverted;
                self.save_screen_state("screen_inverted", inverted);
            }
            Message::SetScreenFilterActive(active) => {
                self.screen_filter_active = active;
                self.save_screen_state("screen_filter_active", active);
            }
            Message::SetScreenFilterSelection(filter) => {
                self.screen_filter_selection = filter;
                self.save_screen_state("screen_filter", format!("{filter:?}"));
            }
            Message::Surface(a) => {
                return cosmic::task::message(crate::app::Message::Surface(a));
            }
            Message::SetSoundMono(active) => {
                if let Err(err) = self.daemon_helper.edit(&mut self.daemon_config, |entry, local|
                    entry.set_mono_sound(local, active))
                {
                    tracing::error!("{err:?}");
                }
            }
            Message::A11yBus(update) => match update {
                a11y_bus::Response::Error(err) => {
                    tracing::error!("{err}");
                    let _ = self.dbus_sender.take();
                    self.reader_enabled = false;
                }
                a11y_bus::Response::ScreenReader(enabled) => {
                    self.reader_enabled = enabled;
                }
                a11y_bus::Response::IsEnabled(_) => (),
                a11y_bus::Response::Init(enabled, tx) => {
                    self.reader_enabled = enabled;
                    self.dbus_sender = Some(tx);
                }
            },
            Message::ScreenReaderEnabled(enabled) => {
                if let Some(tx) = &self.dbus_sender {
                    let _ = tx.send(a11y_bus::Request::ScreenReader(enabled));
                    if let Err(err) = set_screen_reader_service(enabled) {
                        tracing::error!(%err, "failed to switch the screen reader");
                    }
                } else {
                    self.reader_enabled = false;
                }
            }
        }
        cosmic::iced::Task::none()
    }
}

/// The marker keeps Orca on across logins; the service runs it in this session.
fn set_screen_reader_service(enabled: bool) -> std::io::Result<()> {
    let dir = dirs::config_dir()
        .ok_or_else(|| std::io::Error::other("no config directory"))?
        .join("yuos");
    let marker = dir.join("screen-reader");
    if enabled {
        std::fs::create_dir_all(&dir)?;
        std::fs::write(&marker, "")?;
    } else if marker.exists() {
        std::fs::remove_file(&marker)?;
    }
    std::process::Command::new("systemctl")
        .args(["--user", "--no-block"])
        .arg(if enabled { "start" } else { "stop" })
        .arg("yuos-screen-reader.service")
        .status()?;
    Ok(())
}
