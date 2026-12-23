// Copyright 2023 System76 <info@system76.com>
// SPDX-License-Identifier: GPL-3.0-only

use crate::owner_config::{self as cosmic_config, ConfigGet, ConfigSet};
use cosmic::{Apply, Element, Task, widget::settings};
use cosmic_comp_config::XwaylandDescaling;
use slotmap::SlotMap;
use tracing::error;
use yuos_settings_page::Section;
use yuos_settings_page::{self as page, section};

#[derive(Clone, Debug)]
pub enum Message {
    SetXwaylandDescaling(XwaylandDescaling),
}

pub struct Page {
    comp_config: cosmic_config::Config,
    comp_config_descale_xwayland: XwaylandDescaling,
}

impl Default for Page {
    fn default() -> Self {
        let comp_config = cosmic_config::Config::new("com.yuos.Comp", 1).unwrap();
        let comp_config_descale_xwayland =
            match comp_config.get("descale_xwayland").unwrap_or_else(|err| {
                if err.is_err() {
                    error!(?err, "Failed to read config 'descale_xwayland'");
                }

                XwaylandDescaling::Disabled
            }) {
                XwaylandDescaling::Disabled => XwaylandDescaling::Disabled,
                _ => XwaylandDescaling::Fractional,
            };
        Self {
            comp_config,
            comp_config_descale_xwayland,
        }
    }
}

impl page::Page<crate::pages::Message> for Page {
    fn content(
        &self,
        sections: &mut SlotMap<section::Entity, Section<crate::pages::Message>>,
    ) -> Option<page::Content> {
        Some(vec![sections.insert(legacy_application_scaling())])
    }

    fn info(&self) -> page::Info {
        page::Info::new(
            "legacy-applications",
            "preferences-X11-applications-symbolic",
        )
        .title(fl!("legacy-applications"))
        .description(fl!("xdg-entry-x11-applications-comment"))
    }
}

impl page::AutoBind<crate::pages::Message> for Page {}

impl Page {
    pub fn update(&mut self, message: Message) -> Task<crate::app::Message> {
        match message {
            Message::SetXwaylandDescaling(descale) => {
                self.comp_config_descale_xwayland = descale;
                if let Err(err) = self
                    .comp_config
                    .set("descale_xwayland", self.comp_config_descale_xwayland)
                {
                    error!(?err, "Failed to set config 'descale_xwayland'");
                } else {
                    #[cfg(feature = "page-input")]
                    crate::pages::input::reload_hyprland_input();
                }
            }
        }

        Task::none()
    }
}

pub fn legacy_application_scaling() -> Section<crate::pages::Message> {
    crate::slab!(descriptions {
        gaming = fl!("legacy-app-scaling", "scaled-gaming");
        gaming_desc = fl!("legacy-app-scaling", "gaming-description");
        compat = fl!("legacy-app-scaling", "scaled-compatibility");
        compat_desc = fl!("legacy-app-scaling", "compatibility-description");
    });

    Section::default()
        .title(fl!("legacy-app-scaling"))
        .descriptions(descriptions)
        .view::<Page>(move |_binder, page, section| {
            let descriptions = &section.descriptions;
            crate::widget::yuos_section()
                .title(&section.title)
                .add(
                    settings::item::builder(&descriptions[gaming])
                        .description(&descriptions[gaming_desc])
                        .radio(
                            XwaylandDescaling::Fractional,
                            Some(page.comp_config_descale_xwayland),
                            Message::SetXwaylandDescaling,
                        ),
                )
                .add(
                    settings::item::builder(&descriptions[compat])
                        .description(&descriptions[compat_desc])
                        .radio(
                            XwaylandDescaling::Disabled,
                            Some(page.comp_config_descale_xwayland),
                            Message::SetXwaylandDescaling,
                        ),
                )
                .apply(Element::from)
                .map(crate::pages::Message::LegacyApplications)
        })
}
