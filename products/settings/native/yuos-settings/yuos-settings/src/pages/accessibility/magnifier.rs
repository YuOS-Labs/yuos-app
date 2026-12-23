use std::collections::HashSet;
use std::fmt::Write;

use cosmic::{
    Apply,
    iced::Element,
    surface,
    widget::{self, settings},
};
use cosmic_comp_config::{ZoomConfig, ZoomMovement};
use crate::owner_config::{self as cosmic_config, ConfigGet, ConfigSet};
use cosmic_settings_config::{Action, Binding, shortcuts};
use yuos_settings_page::{
    self as page,
    section::{self, Section},
};
use slotmap::SlotMap;
use tracing::error;

#[derive(Debug)]
pub struct Page {
    accessibility_config: cosmic_config::Config,
    zoom_config: ZoomConfig,
    increment_values: Vec<String>,
    increment_idx: Option<usize>,
    zoom_in_shortcuts: Vec<Binding>,
    zoom_out_shortcuts: Vec<Binding>,

    magnifier_state: bool,
}

#[derive(Debug, Clone)]
pub enum Message {
    CompConfigUpdate(Box<cosmic_comp_config::CosmicCompConfig>),
    SetMagnifier(bool),
    SetMouseShortcuts(bool),
    SetIncrement(usize),
    SetSignin(bool),
    SetMovement(ZoomMovement),
    Surface(surface::Action),
}

impl Default for Page {
    fn default() -> Self {
        let comp_config = cosmic_config::Config::new("com.yuos.Comp", 1).unwrap();
        let zoom_config: ZoomConfig = comp_config
            .get("accessibility_zoom")
            .inspect_err(|err| {
                if err.is_err() {
                    error!(?err, "Failed to read config 'accessibility_zoom'");
                }
            })
            .unwrap_or_default();

        let magnifier_state = comp_config.get("magnifier_enabled").unwrap_or_default();

        let mut values = HashSet::<u32>::from_iter([25, 50, 100, 150, 200, zoom_config.increment])
            .into_iter()
            .collect::<Vec<_>>();
        values.sort_unstable();
        let increment_values = values
            .into_iter()
            .map(|val| {
                let mut option_string = String::new();
                write!(&mut option_string, "{}%", val).expect("");
                if val == ZoomConfig::default().increment {
                    write!(&mut option_string, " ({})", fl!("default")).expect("");
                }
                option_string
            })
            .collect::<Vec<_>>();
        let increment_idx = increment_values.iter().position(|s| {
            s.split('%').next().and_then(|val| str::parse(val).ok()) == Some(zoom_config.increment)
        });

        let (zoom_in_shortcuts, zoom_out_shortcuts) = zoom_shortcuts();

        Page {
            accessibility_config: comp_config,
            zoom_config,
            increment_values,
            increment_idx,
            zoom_in_shortcuts,
            zoom_out_shortcuts,

            magnifier_state,
        }
    }
}

impl page::Page<crate::pages::Message> for Page {
    fn info(&self) -> page::Info {
        page::Info::new(
            "accessibility_magnifier",
            "preferences-desktop-accessibility",
        )
        .title(fl!("magnifier"))
    }

    fn content(
        &self,
        sections: &mut SlotMap<section::Entity, page::Section<crate::pages::Message>>,
    ) -> Option<page::Content> {
        Some(vec![
            sections.insert(magnifier(&self.zoom_in_shortcuts, &self.zoom_out_shortcuts)),
            sections.insert(view_movement()),
        ])
    }

    fn on_enter(&mut self) -> cosmic::Task<crate::pages::Message> {
        self.magnifier_state = self
            .accessibility_config
            .get("magnifier_enabled")
            .unwrap_or_default();

        cosmic::Task::none()
    }
}

impl page::AutoBind<crate::pages::Message> for Page {}

pub fn magnifier(
    zoom_in: &[Binding],
    zoom_out: &[Binding],
) -> section::Section<crate::pages::Message> {
    let zoom_in = if zoom_in.is_empty() {
        String::from("zero")
    } else {
        zoom_in.iter().fold(String::new(), |mut str, b| {
            if !str.is_empty() {
                str += ", ";
            }
            b.to_string_in_place(&mut str);
            str
        })
    };
    let zoom_out = if zoom_out.is_empty() {
        String::from("zero")
    } else {
        zoom_out.iter().fold(String::new(), |mut str, b| {
            if !str.is_empty() {
                str += ", ";
            }
            b.to_string_in_place(&mut str);
            str
        })
    };

    crate::slab!(descriptions {
        magnifier = fl!("magnifier");
        controls = fl!("magnifier", "controls", zoom_in = zoom_in, zoom_out = zoom_out);
        scroll_controls = fl!("magnifier", "scroll_controls");
        increment = fl!("magnifier", "increment");
        signin = fl!("magnifier", "signin");
    });

    Section::default()
        .title(&descriptions[magnifier])
        .descriptions(descriptions)
        .view::<Page>(move |_binder, page, section| {
            let descriptions = &section.descriptions;

            crate::widget::yuos_section()
                .title(&section.title)
                .add(
                    settings::item::builder(&descriptions[magnifier])
                        .description(&descriptions[controls])
                        .toggler(page.magnifier_state, Message::SetMagnifier),
                )
                .add(
                    settings::item::builder(&descriptions[scroll_controls]).toggler(
                        page.zoom_config.enable_mouse_zoom_shortcuts,
                        Message::SetMouseShortcuts,
                    ),
                )
                .add(settings::item(
                    &descriptions[increment],
                    widget::dropdown::popup_dropdown(
                        &page.increment_values,
                        page.increment_idx,
                        Message::SetIncrement,
                        cosmic::iced::window::Id::RESERVED,
                        Message::Surface,
                        |a| {
                            crate::app::Message::PageMessage(
                                crate::pages::Message::AccessibilityMagnifier(a),
                            )
                        },
                    ),
                ))
                .add(
                    settings::item::builder(&descriptions[signin])
                        .toggler(page.zoom_config.start_on_login, Message::SetSignin),
                )
                .apply(Element::from)
                .map(crate::pages::Message::AccessibilityMagnifier)
        })
}

pub fn view_movement() -> section::Section<crate::pages::Message> {
    crate::slab!(descriptions {
        movement = fl!("magnifier", "movement");
        continuous = fl!("magnifier", "continuous");
        onedge = fl!("magnifier", "onedge");
        centered = fl!("magnifier", "centered");
    });
    Section::default()
        .title(&descriptions[movement])
        .descriptions(descriptions)
        .view::<Page>(move |_binder, page, section| {
            let descriptions = &section.descriptions;

            crate::widget::yuos_section()
                .title(&section.title)
                .add(settings::item::builder(&descriptions[continuous]).radio(
                    ZoomMovement::Continuously,
                    Some(page.zoom_config.view_moves),
                    Message::SetMovement,
                ))
                .add(settings::item::builder(&descriptions[onedge]).radio(
                    ZoomMovement::OnEdge,
                    Some(page.zoom_config.view_moves),
                    Message::SetMovement,
                ))
                .add(settings::item::builder(&descriptions[centered]).radio(
                    ZoomMovement::Centered,
                    Some(page.zoom_config.view_moves),
                    Message::SetMovement,
                ))
                .apply(Element::from)
                .map(crate::pages::Message::AccessibilityMagnifier)
        })
}

impl Page {
    fn save_zoom(&self) {
        if let Err(err) = self
            .accessibility_config
            .set("accessibility_zoom", self.zoom_config)
        {
            error!(?err, "Failed to set config 'accessibility_zoom'");
        } else {
            #[cfg(feature = "page-input")]
            crate::pages::input::reload_hyprland_input();
        }
    }

    pub fn update(&mut self, message: Message) -> cosmic::iced::Task<crate::app::Message> {
        match message {
            Message::CompConfigUpdate(comp_config) => {
                if self.zoom_config.increment != comp_config.accessibility_zoom.increment {
                    self.zoom_config.increment = comp_config.accessibility_zoom.increment;

                    self.increment_idx = self.increment_values.iter().position(|s| {
                        s.split('%').next().and_then(|val| str::parse(val).ok())
                            == Some(self.zoom_config.increment)
                    });
                }

                if self.zoom_config.view_moves != comp_config.accessibility_zoom.view_moves {
                    self.zoom_config.view_moves = comp_config.accessibility_zoom.view_moves;
                }
            }
            Message::SetMagnifier(value) => {
                self.magnifier_state = value;
                if let Err(err) = self.accessibility_config.set("magnifier_enabled", value) {
                    error!(?err, "Failed to set config 'magnifier_enabled'");
                } else {
                    #[cfg(feature = "page-input")]
                    crate::pages::input::reload_hyprland_input();
                }
            }
            Message::SetMouseShortcuts(value) => {
                self.zoom_config.enable_mouse_zoom_shortcuts = value;
                self.save_zoom();
            }
            Message::SetIncrement(idx) => {
                self.increment_idx = Some(idx);
                let value = self.increment_values[idx]
                    .split("%")
                    .next()
                    .unwrap()
                    .parse::<u32>()
                    .unwrap();
                self.zoom_config.increment = value;
                self.save_zoom();
            }
            Message::SetSignin(value) => {
                self.zoom_config.start_on_login = value;
                self.save_zoom();
            }
            Message::SetMovement(zoom_movement) => {
                self.zoom_config.view_moves = zoom_movement;
                self.save_zoom();
            }
            Message::Surface(a) => {
                return cosmic::task::message(crate::app::Message::Surface(a));
            }
        }

        cosmic::iced::Task::none()
    }
}

fn zoom_shortcuts() -> (Vec<Binding>, Vec<Binding>) {
    let Some(config) = cosmic_config::Config::new(shortcuts::ID, 1).ok() else {
        return (Vec::new(), Vec::new());
    };
    let shortcuts = shortcuts::shortcuts(&config);

    let zoom_in = shortcuts
        .iter()
        .filter(|&(_binding, action)| *action == Action::ZoomIn)
        .map(|(binding, _action)| binding.clone())
        .collect();
    let zoom_out = shortcuts
        .iter()
        .filter(|&(_binding, action)| *action == Action::ZoomOut)
        .map(|(binding, _action)| binding.clone())
        .collect();

    (zoom_in, zoom_out)
}
