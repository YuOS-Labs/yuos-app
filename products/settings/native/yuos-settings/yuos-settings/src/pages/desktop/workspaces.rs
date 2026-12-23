// Copyright 2023 System76 <info@system76.com>
// SPDX-License-Identifier: GPL-3.0-only

use crate::owner_config::{self as cosmic_config, ConfigGet, ConfigSet};
use cosmic::{Apply, Element, widget::settings};
use cosmic_comp_config::workspace::WorkspaceConfig;
use slotmap::SlotMap;
use tracing::error;
use yuos_settings_page::Section;
use yuos_settings_page::{self as page, section};

#[derive(Clone, Debug)]
pub enum Message {
    SetWorkspaceWraparound(bool),
}

pub struct Page {
    comp_config: cosmic_config::Config,
    comp_workspace_config: WorkspaceConfig,
}

impl Default for Page {
    fn default() -> Self {
        let comp_config = cosmic_config::Config::new("com.yuos.Comp", 1).unwrap();
        let comp_workspace_config = comp_config.get("workspaces").unwrap_or_else(|err| {
            if err.is_err() {
                error!(?err, "Failed to read config 'workspaces'");
            }

            WorkspaceConfig::default()
        });
        Self {
            comp_config,
            comp_workspace_config,
        }
    }
}

impl page::Page<crate::pages::Message> for Page {
    fn content(
        &self,
        sections: &mut SlotMap<section::Entity, Section<crate::pages::Message>>,
    ) -> Option<page::Content> {
        Some(vec![sections.insert(workspace_navigation())])
    }

    fn info(&self) -> page::Info {
        page::Info::new("workspaces", "preferences-workspaces-symbolic")
            .title(fl!("workspaces"))
            .description(fl!("xdg-entry-workspaces-comment"))
    }
}

impl page::AutoBind<crate::pages::Message> for Page {}

impl Page {
    pub fn update(&mut self, message: Message) -> cosmic::iced::Task<crate::app::Message> {
        match message {
            Message::SetWorkspaceWraparound(value) => {
                self.comp_workspace_config.workspace_wraparound = value;
                if let Err(err) = self
                    .comp_config
                    .set("workspaces", &self.comp_workspace_config)
                {
                    error!(?err, "Failed to set config 'workspaces'");
                } else {
                    #[cfg(feature = "page-input")]
                    crate::pages::input::reload_hyprland_input();
                }
            }
        }
        cosmic::iced::Task::none()
    }
}

fn workspace_navigation() -> Section<crate::pages::Message> {
    crate::slab!(descriptions {
        description = fl!("workspaces-navigation", "wraparound");
    });

    Section::default()
        .title(fl!("workspaces-navigation"))
        .descriptions(descriptions)
        .view::<Page>(move |_binder, page, section| {
            let descriptions = &section.descriptions;
            crate::widget::yuos_section()
                .title(&section.title)
                .add(settings::item::builder(&descriptions[description]).toggler(
                    page.comp_workspace_config.workspace_wraparound,
                    Message::SetWorkspaceWraparound,
                ))
                .apply(Element::from)
                .map(crate::pages::Message::DesktopWorkspaces)
        })
}
