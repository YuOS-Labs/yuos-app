// Copyright 2023 System76 <info@system76.com>
// SPDX-License-Identifier: MPL-2.0

//! A selection of multiple choices appearing as a conjoined button.
//!
//! See the [`segmented_button`] module for more details.

use std::borrow::Cow;

use iced_core::{Background, Border, Color, Shadow, Vector};

use super::highlight::{Look, highlight};
use super::segmented_button::{
    self, HorizontalSegmentedButton, Model, Selectable, VerticalSegmentedButton,
};
use super::{button, container, row, text};
use crate::theme::{self, FIELD_RADIUS, Theme, ink};

/// Between the track and the raised choice.
const INSET: f32 = 2.0;

/// A few choices beside each other. The chosen one is raised, and slides to the next one.
pub fn choices<'a, Message: Clone + 'static, Label: Into<Cow<'a, str>> + 'a>(
    choices: impl IntoIterator<Item = (Label, bool, Message)>,
) -> crate::Element<'a, Message> {
    let mut chosen = None;
    let buttons: Vec<_> = choices
        .into_iter()
        .enumerate()
        .map(|(place, (label, selected, message))| {
            if selected {
                chosen = Some((place as u64, place));
            }
            button::custom(text::body(label).size(12.5))
                .padding([4, 13])
                .selected(selected)
                .class(choice(selected))
                .on_press(message)
                .into()
        })
        .collect();
    container(highlight(row::with_children(buttons), chosen, raised))
        .padding(INSET)
        .class(theme::Container::custom(|theme| container::Style {
            background: Some(Background::Color(theme::field(theme, false))),
            border: Border {
                radius: FIELD_RADIUS.into(),
                ..Default::default()
            },
            ..Default::default()
        }))
        .into()
}

fn raised(theme: &Theme) -> Look {
    let dark = theme.cosmic().is_dark;
    Look {
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if dark { 0.3 } else { 0.16 }),
            offset: Vector::new(0.0, 1.0),
            blur_radius: 4.0,
        },
        ..Look::new(
            if dark {
                Color::from_rgb8(0x4C, 0x4C, 0x53)
            } else {
                Color::WHITE
            },
            FIELD_RADIUS - INSET,
        )
    }
}

fn choice(selected: bool) -> theme::Button {
    let style = move |focused: bool, theme: &Theme, hovered: bool| button::Style {
        background: Some(Background::Color(Color::TRANSPARENT)),
        border_radius: (FIELD_RADIUS - INSET).into(),
        text_color: Some(ink(theme, if selected || hovered { 0.9 } else { 0.62 })),
        outline_width: if focused { 1.5 } else { 0.0 },
        outline_color: theme::accent(theme),
        ..Default::default()
    };
    theme::Button::Custom {
        active: Box::new(move |focused, theme| style(focused, theme, false)),
        hovered: Box::new(move |focused, theme| style(focused, theme, true)),
        pressed: Box::new(move |focused, theme| style(focused, theme, true)),
        disabled: Box::new(move |theme| style(false, theme, false)),
    }
}

/// A selection of multiple choices appearing as a conjoined button.
///
/// The data for the widget comes from a model that is maintained the application.
///
/// For details on the model, see the [`segmented_button`] module for more details.
pub fn horizontal<SelectionMode: Default, Message>(
    model: &Model<SelectionMode>,
) -> HorizontalSegmentedButton<'_, SelectionMode, Message>
where
    Model<SelectionMode>: Selectable,
{
    let space_s = crate::theme::spacing().space_s;
    let space_xxs = crate::theme::spacing().space_xxs;

    segmented_button::horizontal(model)
        .button_alignment(iced::Alignment::Center)
        .dividers(true)
        .button_height(32)
        .button_padding([space_s, 0, space_s, 0])
        .button_spacing(space_xxs)
        .style(crate::theme::SegmentedButton::Control)
}

/// A selection of multiple choices appearing as a conjoined button.
///
/// The data for the widget comes from a model that is maintained the application.
///
/// For details on the model, see the [`segmented_button`] module for more details.
pub fn vertical<SelectionMode, Message>(
    model: &Model<SelectionMode>,
) -> VerticalSegmentedButton<'_, SelectionMode, Message>
where
    Model<SelectionMode>: Selectable,
    SelectionMode: Default,
{
    let space_s = crate::theme::spacing().space_s;
    let space_xxs = crate::theme::spacing().space_xxs;

    segmented_button::vertical(model)
        .button_alignment(iced::Alignment::Center)
        .dividers(true)
        .button_height(32)
        .button_padding([space_s, 0, space_s, 0])
        .button_spacing(space_xxs)
        .style(crate::theme::SegmentedButton::Control)
}
