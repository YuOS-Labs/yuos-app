// Copyright 2023 System76 <info@system76.com>
// SPDX-License-Identifier: MPL-2.0

use crate::Theme;
use crate::widget::dropdown;
use iced::{Background, Color};

impl dropdown::menu::StyleSheet for Theme {
    type Style = ();

    fn appearance(&self, _style: &Self::Style) -> dropdown::menu::Appearance {
        let cosmic = self.cosmic();
        let dark = cosmic.is_dark;
        let fg = if dark {
            Color::from_rgb(0xF5 as f32 / 255.0, 0xF5 as f32 / 255.0, 0xF7 as f32 / 255.0)
        } else {
            Color::from_rgb(0x1D as f32 / 255.0, 0x1D as f32 / 255.0, 0x1F as f32 / 255.0)
        };
        let bg = if dark {
            Color::from_rgb(0x2A as f32 / 255.0, 0x2A as f32 / 255.0, 0x2E as f32 / 255.0)
        } else {
            Color::WHITE
        };

        dropdown::menu::Appearance {
            text_color: fg,
            background: Background::Color(bg),
            border_width: 0.0,
            border_radius: 7.0.into(),
            border_color: Color::TRANSPARENT,

            hovered_text_color: fg,
            hovered_background: Background::Color(crate::theme::ink(self, if dark { 0.12 } else { 0.065 })),

            selected_text_color: fg,
            selected_background: Background::Color(Color::TRANSPARENT),
            check_color: cosmic.accent_text_color().into(),

            description_color: cosmic.primary.component.on_disabled.into(),
        }
    }
}
