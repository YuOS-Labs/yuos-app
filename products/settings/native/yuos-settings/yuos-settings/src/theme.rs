// Copyright 2023 System76 <info@system76.com>
// SPDX-License-Identifier: GPL-3.0-only

use cosmic::{
    Theme,
    cosmic_theme::{composite::over, palette::Srgba},
    iced::{Background, Border, Color, Shadow, Vector},
    theme,
};
use std::sync::Arc;

pub const BRAND_BLUE: Color = Color::from_rgb8(0x00, 0x5C, 0xFE);
const DANGER: Color = Color::from_rgb8(0xFF, 0x3B, 0x30);

/// Corners of controls and cards, and of surfaces floating above the page.
const CONTROL_RADIUS: f32 = 4.0;
const OVERLAY_RADIUS: f32 = 8.0;

/// The system theme with this app's neutrals and corners, so that toolkit
/// widgets without a style of their own match the rest of Settings.
#[must_use]
pub fn settings_theme(system: &Theme) -> Theme {
    let mut cosmic = system.cosmic().clone();
    if !cosmic.is_high_contrast {
        let ink_color = if cosmic.is_dark { Color::WHITE } else { Color::BLACK };
        let ink = |alpha: f32| Srgba::from(Color { a: alpha, ..ink_color });
        let on = Srgba::from(fg_primary(system));
        let card = Srgba::from(card_bg(system));

        for (container, base) in [
            (&mut cosmic.background, canvas_bg(system)),
            (&mut cosmic.primary, canvas_bg(system)),
            (&mut cosmic.secondary, card_bg(system)),
        ] {
            container.base = base.into();
            container.on = on;
            container.divider = over(ink(0.12), container.base);
            container.component.base = card;
            container.component.hover = over(ink(0.04), card);
            container.component.selected = container.component.hover;
            container.component.pressed = over(ink(0.07), card);
            container.component.disabled = card;
            container.component.on = on;
            container.component.on_disabled = fg_tertiary(system).into();
            // Lists draw this at 38% opacity, which leaves the border of a card.
            container.component.divider = over(ink(0.21), card);
        }

        for (button, rest, hover, pressed) in [
            (&mut cosmic.button, 0.06, 0.09, 0.04),
            (&mut cosmic.icon_button, 0.0, 0.05, 0.03),
            (&mut cosmic.text_button, 0.0, 0.05, 0.03),
            (&mut cosmic.list_button, 0.0, 0.037, 0.024),
        ] {
            button.base = ink(rest);
            button.hover = ink(hover);
            button.selected = ink(hover);
            button.pressed = ink(pressed);
        }

        cosmic.corner_radii.radius_m = [OVERLAY_RADIUS; 4];
        cosmic.corner_radii.radius_l = [CONTROL_RADIUS; 4];
        cosmic.corner_radii.radius_xl = [CONTROL_RADIUS; 4];
    }
    Theme::custom(Arc::new(cosmic))
}

fn is_dark(theme: &Theme) -> bool {
    theme.cosmic().is_dark
}

fn is_hc(theme: &Theme) -> bool {
    theme.cosmic().is_high_contrast
}

fn accent_color(theme: &Theme) -> Color {
    theme.cosmic().accent.base.into()
}

fn canvas_bg(theme: &Theme) -> Color {
    if is_hc(theme) {
        theme.cosmic().background.base.into()
    } else if is_dark(theme) {
        Color::from_rgb8(0x20, 0x20, 0x20)
    } else {
        Color::from_rgb8(0xF3, 0xF3, 0xF3)
    }
}

fn sidebar_bg(theme: &Theme) -> Color {
    if is_hc(theme) {
        theme.cosmic().background.base.into()
    } else if is_dark(theme) {
        Color::from_rgb8(0x20, 0x20, 0x20)
    } else {
        Color::from_rgb8(0xF3, 0xF3, 0xF3)
    }
}

fn card_bg(theme: &Theme) -> Color {
    if is_hc(theme) {
        theme.cosmic().background.base.into()
    } else if is_dark(theme) {
        Color::from_rgb8(0x2B, 0x2B, 0x2B)
    } else {
        Color::from_rgb8(0xFB, 0xFB, 0xFB)
    }
}

fn fg_primary(theme: &Theme) -> Color {
    if is_hc(theme) {
        theme.cosmic().on_bg_color().into()
    } else if is_dark(theme) {
        Color::WHITE
    } else {
        Color::from_rgb8(0x1B, 0x1B, 0x1B)
    }
}

fn fg_secondary(theme: &Theme) -> Color {
    if is_hc(theme) {
        theme.cosmic().on_bg_color().into()
    } else if is_dark(theme) {
        Color::from_rgb8(0xC5, 0xC5, 0xC5)
    } else {
        Color::from_rgb8(0x61, 0x61, 0x61)
    }
}

fn fg_tertiary(theme: &Theme) -> Color {
    if is_hc(theme) {
        theme.cosmic().on_bg_color().into()
    } else if is_dark(theme) {
        Color::from_rgb8(0x9D, 0x9D, 0x9D)
    } else {
        Color::from_rgb8(0x8A, 0x8A, 0x8A)
    }
}

fn border_subtle(theme: &Theme) -> Color {
    if is_hc(theme) {
        Color { a: 0.55, ..fg_primary(theme) }
    } else if is_dark(theme) {
        Color::from_rgba(1.0, 1.0, 1.0, 0.08)
    } else {
        Color::from_rgba(0.0, 0.0, 0.0, 0.08)
    }
}

fn border_strong(theme: &Theme) -> Color {
    if is_dark(theme) {
        Color::from_rgba(1.0, 1.0, 1.0, 0.16)
    } else {
        Color::from_rgba(0.0, 0.0, 0.0, 0.10)
    }
}

fn hover_wash(theme: &Theme) -> Color {
    if is_dark(theme) {
        Color::from_rgba(1.0, 1.0, 1.0, 0.06)
    } else {
        Color::from_rgba(0.0, 0.0, 0.0, 0.045)
    }
}

#[must_use]
pub fn page() -> theme::Container<'static> {
    theme::Container::custom(|theme| cosmic::widget::container::Style {
        text_color: Some(fg_primary(theme)),
        icon_color: Some(fg_primary(theme)),
        background: Some(Background::Color(canvas_bg(theme))),
        snap: true,
        ..Default::default()
    })
}

#[must_use]
pub fn sidebar() -> theme::Container<'static> {
    theme::Container::custom(|theme| cosmic::widget::container::Style {
        text_color: Some(fg_primary(theme)),
        icon_color: Some(fg_primary(theme)),
        background: Some(Background::Color(sidebar_bg(theme))),
        snap: true,
        ..Default::default()
    })
}

#[must_use]
pub fn section_card() -> theme::Container<'static> {
    theme::Container::custom(|theme| cosmic::widget::container::Style {
        icon_color: Some(fg_primary(theme)),
        text_color: Some(fg_primary(theme)),
        background: Some(Background::Color(card_bg(theme))),
        border: Border {
            color: border_subtle(theme),
            radius: CONTROL_RADIUS.into(),
            width: 1.0,
        },
        shadow: Shadow::default(),
        snap: true,
    })
}

/// A card that is part of a choice; the accent colour outlines a chosen one.
#[must_use]
pub fn choice_card(chosen: bool) -> theme::Container<'static> {
    theme::Container::custom(move |theme| cosmic::widget::container::Style {
        icon_color: Some(fg_primary(theme)),
        text_color: Some(fg_primary(theme)),
        background: Some(Background::Color(card_bg(theme))),
        border: Border {
            color: if chosen {
                accent_color(theme)
            } else {
                border_subtle(theme)
            },
            radius: CONTROL_RADIUS.into(),
            width: 1.0,
        },
        snap: true,
        ..Default::default()
    })
}

/// Dims the window behind a dialog.
#[must_use]
pub fn smoke() -> theme::Container<'static> {
    theme::Container::custom(|_| cosmic::widget::container::Style {
        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.3))),
        ..Default::default()
    })
}

#[must_use]
pub fn dialog_surface() -> theme::Container<'static> {
    theme::Container::custom(|theme| cosmic::widget::container::Style {
        icon_color: Some(fg_primary(theme)),
        text_color: Some(fg_primary(theme)),
        background: Some(Background::Color(if is_dark(theme) || is_hc(theme) {
            card_bg(theme)
        } else {
            Color::WHITE
        })),
        border: Border {
            color: border_strong(theme),
            radius: OVERLAY_RADIUS.into(),
            width: 1.0,
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if is_dark(theme) { 0.5 } else { 0.22 }),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 32.0,
        },
        snap: true,
    })
}

/// The strip of buttons along the bottom of a dialog.
#[must_use]
pub fn dialog_buttons() -> theme::Container<'static> {
    theme::Container::custom(|theme| cosmic::widget::container::Style {
        background: Some(Background::Color(canvas_bg(theme))),
        border: Border {
            radius: [0.0, 0.0, OVERLAY_RADIUS - 1.0, OVERLAY_RADIUS - 1.0].into(),
            ..Default::default()
        },
        ..Default::default()
    })
}

#[must_use]
pub fn rule() -> theme::Rule {
    theme::Rule::Custom(Box::new(|theme| cosmic::iced::widget::rule::Style {
        color: border_subtle(theme),
        radius: 0.0.into(),
        fill_mode: cosmic::iced::widget::rule::FillMode::Full,
        snap: true,
    }))
}

#[must_use]
pub fn sidebar_icon(selected: bool) -> theme::Svg {
    theme::Svg::custom(move |theme| cosmic::iced::widget::svg::Style {
        color: Some(if selected {
            fg_primary(theme)
        } else {
            fg_secondary(theme)
        }),
    })
}

#[must_use]
pub fn row_icon() -> theme::Svg {
    theme::Svg::custom(|theme| cosmic::iced::widget::svg::Style {
        color: Some(fg_secondary(theme)),
    })
}

#[must_use]
pub fn tertiary_icon() -> theme::Svg {
    theme::Svg::custom(|theme| cosmic::iced::widget::svg::Style {
        color: Some(fg_tertiary(theme)),
    })
}

#[must_use]
pub fn secondary_text() -> theme::Text {
    theme::Text::Custom(|theme| cosmic::iced::widget::text::Style {
        color: Some(fg_secondary(theme)),
    })
}

#[must_use]
pub fn tertiary_text() -> theme::Text {
    theme::Text::Custom(|theme| cosmic::iced::widget::text::Style {
        color: Some(fg_tertiary(theme)),
    })
}

#[must_use]
pub fn navigation_button(selected: bool, sub: bool) -> theme::Button {
    let style = move |focused: bool, theme: &Theme, hovered: bool| {
        let fg = if sub && !selected && !hovered {
            fg_secondary(theme)
        } else {
            fg_primary(theme)
        };
        let wash = if is_dark(theme) { 1.0 } else { 0.0 };
        let alpha = match (selected, hovered) {
            (true, true) => Some(if is_dark(theme) { 0.04 } else { 0.024 }),
            (true, false) | (false, true) => Some(if is_dark(theme) { 0.061 } else { 0.037 }),
            (false, false) => None,
        };
        cosmic::widget::button::Style {
            background: Some(Background::Color(
                alpha.map_or(Color::TRANSPARENT, |a| Color::from_rgba(wash, wash, wash, a)),
            )),
            border_radius: CONTROL_RADIUS.into(),
            outline_color: accent_color(theme),
            outline_width: if focused { 1.5 } else { 0.0 },
            text_color: Some(fg),
            icon_color: Some(fg),
            ..Default::default()
        }
    };
    theme::Button::Custom {
        active: Box::new(move |focused, theme| style(focused, theme, false)),
        hovered: Box::new(move |focused, theme| style(focused, theme, true)),
        pressed: Box::new(move |focused, theme| style(focused, theme, true)),
        disabled: Box::new(move |theme| style(false, theme, false)),
    }
}

#[must_use]
pub fn tool_button() -> theme::Button {
    let style = |focused: bool, theme: &Theme, hovered: bool| {
        let fg = if hovered {
            fg_primary(theme)
        } else {
            fg_secondary(theme)
        };
        cosmic::widget::button::Style {
            background: Some(Background::Color(if hovered {
                hover_wash(theme)
            } else {
                Color::TRANSPARENT
            })),
            border_radius: CONTROL_RADIUS.into(),
            outline_color: accent_color(theme),
            outline_width: if focused { 1.5 } else { 0.0 },
            text_color: Some(fg),
            icon_color: Some(fg),
            ..Default::default()
        }
    };
    theme::Button::Custom {
        active: Box::new(move |focused, theme| style(focused, theme, false)),
        hovered: Box::new(move |focused, theme| style(focused, theme, true)),
        pressed: Box::new(move |focused, theme| style(focused, theme, true)),
        disabled: Box::new(move |theme| style(false, theme, false)),
    }
}

#[must_use]
pub fn close_button() -> theme::Button {
    let style = |focused: bool, theme: &Theme, hovered: bool| {
        let fg = if hovered {
            Color::WHITE
        } else {
            fg_secondary(theme)
        };
        cosmic::widget::button::Style {
            background: Some(Background::Color(if hovered {
                DANGER
            } else {
                Color::TRANSPARENT
            })),
            border_radius: CONTROL_RADIUS.into(),
            outline_color: accent_color(theme),
            outline_width: if focused { 1.5 } else { 0.0 },
            text_color: Some(fg),
            icon_color: Some(fg),
            ..Default::default()
        }
    };
    theme::Button::Custom {
        active: Box::new(move |focused, theme| style(focused, theme, false)),
        hovered: Box::new(move |focused, theme| style(focused, theme, true)),
        pressed: Box::new(move |focused, theme| style(focused, theme, true)),
        disabled: Box::new(move |theme| style(false, theme, false)),
    }
}

#[must_use]
pub fn profile_button() -> theme::Button {
    let style = |focused: bool, theme: &Theme, hovered: bool| cosmic::widget::button::Style {
        background: Some(Background::Color(if hovered {
            hover_wash(theme)
        } else {
            Color::TRANSPARENT
        })),
        border_radius: 0.0.into(),
        outline_color: accent_color(theme),
        outline_width: if focused { 1.5 } else { 0.0 },
        text_color: Some(fg_primary(theme)),
        icon_color: Some(fg_primary(theme)),
        ..Default::default()
    };
    theme::Button::Custom {
        active: Box::new(move |focused, theme| style(focused, theme, false)),
        hovered: Box::new(move |focused, theme| style(focused, theme, true)),
        pressed: Box::new(move |focused, theme| style(focused, theme, true)),
        disabled: Box::new(move |theme| style(false, theme, false)),
    }
}

#[must_use]
pub fn avatar_badge() -> theme::Container<'static> {
    theme::Container::custom(|theme| cosmic::widget::container::Style {
        text_color: Some(Color::WHITE),
        background: Some(Background::Color(accent_color(theme))),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    })
}

#[must_use]
pub fn device_mark_box() -> theme::Container<'static> {
    theme::Container::custom(|theme| cosmic::widget::container::Style {
        background: Some(Background::Color(sidebar_bg(theme))),
        border: Border {
            color: border_subtle(theme),
            width: 1.0,
            radius: CONTROL_RADIUS.into(),
        },
        ..Default::default()
    })
}

#[must_use]
pub fn mode_card_button(selected: bool) -> theme::Button {
    let style = move |focused: bool, theme: &Theme, hovered: bool| cosmic::widget::button::Style {
        background: Some(Background::Color(Color::TRANSPARENT)),
        border_radius: 6.0.into(),
        border_width: if selected { 2.0 } else { 1.0 },
        border_color: if selected {
            accent_color(theme)
        } else if hovered {
            border_strong(theme)
        } else {
            border_subtle(theme)
        },
        outline_color: accent_color(theme),
        outline_width: if focused { 1.5 } else { 0.0 },
        ..Default::default()
    };
    theme::Button::Custom {
        active: Box::new(move |focused, theme| style(focused, theme, false)),
        hovered: Box::new(move |focused, theme| style(focused, theme, true)),
        pressed: Box::new(move |focused, theme| style(focused, theme, true)),
        disabled: Box::new(move |theme| style(false, theme, false)),
    }
}

#[must_use]
pub fn solid_box_radii(color: Color, radius: [f32; 4]) -> theme::Container<'static> {
    theme::Container::custom(move |_| cosmic::widget::container::Style {
        background: Some(Background::Color(color)),
        border: Border {
            radius: radius.into(),
            ..Default::default()
        },
        ..Default::default()
    })
}

#[must_use]
pub fn solid_box(color: Color, radius: f32) -> theme::Container<'static> {
    theme::Container::custom(move |_| cosmic::widget::container::Style {
        background: Some(Background::Color(color)),
        border: Border {
            radius: radius.into(),
            ..Default::default()
        },
        ..Default::default()
    })
}

#[must_use]
pub fn bordered_box(bg: Color, border: Color, radius: f32) -> theme::Container<'static> {
    theme::Container::custom(move |_| cosmic::widget::container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            color: border,
            width: 1.0,
            radius: radius.into(),
        },
        ..Default::default()
    })
}

#[must_use]
pub fn accent_bar(radius: f32) -> theme::Container<'static> {
    theme::Container::custom(move |theme| cosmic::widget::container::Style {
        background: Some(Background::Color(accent_color(theme))),
        border: Border {
            radius: radius.into(),
            ..Default::default()
        },
        ..Default::default()
    })
}

#[must_use]
pub fn segment_track() -> theme::Container<'static> {
    theme::Container::custom(|theme| cosmic::widget::container::Style {
        background: Some(Background::Color(if is_hc(theme) {
            theme.cosmic().bg_component_color().into()
        } else if is_dark(theme) {
            Color::from_rgba(1.0, 1.0, 1.0, 0.07)
        } else {
            Color::from_rgba(0.0, 0.0, 0.0, 0.055)
        })),
        border: Border {
            radius: CONTROL_RADIUS.into(),
            ..Default::default()
        },
        ..Default::default()
    })
}

#[must_use]
pub fn color_swatch(color: Color, selected: bool) -> theme::Button {
    let style = move |focused: bool, theme: &Theme| cosmic::widget::button::Style {
        background: Some(Background::Color(color)),
        border_radius: 999.0.into(),
        border_width: if selected { 2.0 } else { 1.0 },
        border_color: if selected {
            card_bg(theme)
        } else {
            Color::from_rgba(0.0, 0.0, 0.0, 0.14)
        },
        outline_width: if selected || focused { 2.0 } else { 0.0 },
        outline_color: color,
        ..Default::default()
    };
    theme::Button::Custom {
        active: Box::new(style),
        hovered: Box::new(style),
        pressed: Box::new(style),
        disabled: Box::new(move |theme| style(false, theme)),
    }
}

#[must_use]
pub fn custom_swatch_button() -> theme::Button {
    let style = |focused: bool, theme: &Theme, hovered: bool| cosmic::widget::button::Style {
        background: Some(Background::Color(if hovered {
            hover_wash(theme)
        } else {
            sidebar_bg(theme)
        })),
        border_radius: 999.0.into(),
        border_width: 1.0,
        border_color: border_strong(theme),
        outline_width: if focused { 1.5 } else { 0.0 },
        outline_color: accent_color(theme),
        text_color: Some(fg_secondary(theme)),
        icon_color: Some(fg_secondary(theme)),
        ..Default::default()
    };
    theme::Button::Custom {
        active: Box::new(move |focused, theme| style(focused, theme, false)),
        hovered: Box::new(move |focused, theme| style(focused, theme, true)),
        pressed: Box::new(move |focused, theme| style(focused, theme, true)),
        disabled: Box::new(move |theme| style(false, theme, false)),
    }
}

#[must_use]
pub fn segment_button(selected: bool) -> theme::Button {
    let style = move |focused: bool, theme: &Theme| cosmic::widget::button::Style {
        background: Some(Background::Color(if selected {
            if is_dark(theme) {
                Color::from_rgb8(0x46, 0x46, 0x4B)
            } else {
                Color::WHITE
            }
        } else {
            Color::TRANSPARENT
        })),
        border_radius: 3.0.into(),
        border_width: 0.0,
        border_color: Color::TRANSPARENT,
        shadow_offset: Vector::ZERO,
        text_color: Some(if selected {
            fg_primary(theme)
        } else {
            fg_secondary(theme)
        }),
        outline_width: if focused { 1.5 } else { 0.0 },
        outline_color: accent_color(theme),
        ..Default::default()
    };
    theme::Button::Custom {
        active: Box::new(style),
        hovered: Box::new(style),
        pressed: Box::new(style),
        disabled: Box::new(move |theme| style(false, theme)),
    }
}

#[must_use]
pub fn display_container_frame() -> theme::Container<'static> {
    theme::Container::custom(|theme| cosmic::widget::container::Style {
        icon_color: None,
        text_color: None,
        background: Some(Background::Color(card_bg(theme))),
        border: Border {
            color: accent_color(theme),
            radius: 8.0.into(),
            width: 2.0,
        },
        shadow: Default::default(),
        snap: true,
    })
}

#[must_use]
pub fn display_container_screen() -> theme::Container<'static> {
    theme::Container::custom(|theme| cosmic::widget::container::Style {
        icon_color: None,
        text_color: None,
        background: Some(Background::Color(if is_dark(theme) {
            Color::from_rgb8(0x0B, 0x0B, 0x0D)
        } else {
            Color::from_rgb8(0x16, 0x18, 0x1D)
        })),
        border: Border {
            color: Color::TRANSPARENT,
            radius: 6.0.into(),
            width: 0.0,
        },
        shadow: Default::default(),
        snap: true,
    })
}

#[must_use]
pub fn danger_text() -> theme::Text {
    theme::Text::Custom(|theme| cosmic::iced::widget::text::Style {
        color: Some(danger_color(theme)),
    })
}

#[must_use]
pub fn status_dot(ready: bool) -> theme::Container<'static> {
    theme::Container::custom(move |theme| cosmic::widget::container::Style {
        background: Some(Background::Color(if ready {
            if is_dark(theme) {
                Color::from_rgb8(0x30, 0xD1, 0x58)
            } else {
                Color::from_rgb8(0x34, 0xC7, 0x59)
            }
        } else {
            fg_tertiary(theme)
        })),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    })
}

fn input_bg(theme: &Theme) -> Color {
    if is_dark(theme) {
        Color::from_rgba(1.0, 1.0, 1.0, 0.06)
    } else {
        Color::WHITE
    }
}

fn input_border(theme: &Theme) -> Color {
    if is_dark(theme) {
        Color::from_rgba(1.0, 1.0, 1.0, 0.12)
    } else {
        Color::from_rgba(0.0, 0.0, 0.0, 0.11)
    }
}

#[must_use]
pub fn input_box() -> theme::Container<'static> {
    theme::Container::custom(|theme| cosmic::widget::container::Style {
        icon_color: Some(fg_secondary(theme)),
        text_color: Some(fg_primary(theme)),
        background: Some(Background::Color(input_bg(theme))),
        border: Border {
            color: input_border(theme),
            radius: CONTROL_RADIUS.into(),
            width: 1.0,
        },
        ..Default::default()
    })
}

#[must_use]
pub fn text_input() -> theme::TextInput {
    let make = |theme: &Theme, focused: bool, hovered: bool, disabled: bool| {
        let dark = is_dark(theme);
        let bg = if disabled {
            if dark {
                Color::from_rgba(1.0, 1.0, 1.0, 0.04)
            } else {
                Color::from_rgba(0.0, 0.0, 0.0, 0.03)
            }
        } else {
            input_bg(theme)
        };
        let border_color = if focused {
            accent_color(theme)
        } else if hovered {
            if dark {
                Color::from_rgba(1.0, 1.0, 1.0, 0.18)
            } else {
                Color::from_rgba(0.0, 0.0, 0.0, 0.18)
            }
        } else {
            input_border(theme)
        };
        cosmic::widget::text_input::Appearance {
            background: Background::Color(bg),
            border_radius: CONTROL_RADIUS.into(),
            border_width: if focused { 1.5 } else { 1.0 },
            border_offset: None,
            border_color,
            label_color: fg_secondary(theme),
            placeholder_color: fg_tertiary(theme),
            selected_text_color: Color::WHITE,
            icon_color: Some(fg_secondary(theme)),
            text_color: Some(if disabled {
                fg_tertiary(theme)
            } else {
                fg_primary(theme)
            }),
            selected_fill: accent_color(theme),
        }
    };
    theme::TextInput::Custom {
        active: Box::new(move |theme| make(theme, false, false, false)),
        error: Box::new(move |theme| {
            let mut a = make(theme, false, false, false);
            a.border_color = danger_color(theme);
            a
        }),
        hovered: Box::new(move |theme| make(theme, false, true, false)),
        focused: Box::new(move |theme| make(theme, true, false, false)),
        disabled: Box::new(move |theme| make(theme, false, false, true)),
    }
}

#[must_use]
pub fn icon_tile() -> theme::Container<'static> {
    theme::Container::custom(|theme| cosmic::widget::container::Style {
        text_color: Some(accent_color(theme)),
        icon_color: Some(accent_color(theme)),
        background: Some(Background::Color(Color {
            a: 0.14,
            ..accent_color(theme)
        })),
        border: Border {
            radius: CONTROL_RADIUS.into(),
            ..Default::default()
        },
        ..Default::default()
    })
}

fn danger_color(theme: &Theme) -> Color {
    if is_dark(theme) {
        Color::from_rgb8(0xFF, 0x45, 0x3A)
    } else {
        DANGER
    }
}

#[derive(Clone, Copy)]
enum Push {
    Plain,
    Prominent,
    Destructive,
}

/// Fluent push button: a 4px rectangle that stands out from the card it sits on.
fn push_button(kind: Push) -> theme::Button {
    let style = move |focused: bool, theme: &Theme, hovered: bool, pressed: bool, disabled: bool| {
        let dark = is_dark(theme);
        let accent = accent_color(theme);
        let (mut background, border, mut fg) = if let Push::Prominent = kind {
            let shade = if pressed { 0.84 } else if hovered { 0.92 } else { 1.0 };
            (
                Color::from_rgb(accent.r * shade, accent.g * shade, accent.b * shade),
                Color::TRANSPARENT,
                Color::WHITE,
            )
        } else {
            let background = match (dark, pressed, hovered) {
                (true, true, _) => Color::from_rgba(1.0, 1.0, 1.0, 0.22),
                (true, false, true) => Color::from_rgba(1.0, 1.0, 1.0, 0.18),
                (true, false, false) => Color::from_rgba(1.0, 1.0, 1.0, 0.13),
                (false, true, _) => Color::from_rgb8(0xF5, 0xF5, 0xF5),
                (false, false, true) => Color::from_rgb8(0xF6, 0xF6, 0xF6),
                (false, false, false) => Color::from_rgb8(0xFB, 0xFB, 0xFB),
            };
            let border = if dark {
                Color::from_rgba(1.0, 1.0, 1.0, 0.06)
            } else {
                Color::from_rgba(0.0, 0.0, 0.0, 0.13)
            };
            let fg = if let Push::Destructive = kind {
                danger_color(theme)
            } else {
                fg_primary(theme)
            };
            (background, border, fg)
        };
        if disabled {
            background.a *= 0.5;
            fg.a *= 0.45;
        }
        cosmic::widget::button::Style {
            background: Some(Background::Color(background)),
            border_radius: CONTROL_RADIUS.into(),
            border_width: if border.a > 0.0 { 1.0 } else { 0.0 },
            border_color: border,
            outline_color: Color { a: 0.5, ..accent },
            outline_width: if focused { 3.0 } else { 0.0 },
            text_color: Some(fg),
            icon_color: Some(fg),
            ..Default::default()
        }
    };
    theme::Button::Custom {
        active: Box::new(move |focused, theme| style(focused, theme, false, false, false)),
        hovered: Box::new(move |focused, theme| style(focused, theme, true, false, false)),
        pressed: Box::new(move |focused, theme| style(focused, theme, true, true, false)),
        disabled: Box::new(move |theme| style(false, theme, false, false, true)),
    }
}

#[must_use]
pub fn primary_button() -> theme::Button {
    push_button(Push::Prominent)
}

#[must_use]
pub fn secondary_button() -> theme::Button {
    push_button(Push::Plain)
}

#[must_use]
pub fn danger_soft_button() -> theme::Button {
    push_button(Push::Destructive)
}

#[must_use]
pub fn menu_item_button(destructive: bool) -> theme::Button {
    let style = move |focused: bool, theme: &Theme, hovered: bool| {
        let red = danger_color(theme);
        let highlight = if destructive { red } else { accent_color(theme) };
        let fg = if hovered {
            Color::WHITE
        } else if destructive {
            red
        } else {
            fg_primary(theme)
        };
        cosmic::widget::button::Style {
            background: Some(Background::Color(if hovered {
                highlight
            } else {
                Color::TRANSPARENT
            })),
            border_radius: CONTROL_RADIUS.into(),
            outline_color: highlight,
            outline_width: if focused { 1.5 } else { 0.0 },
            text_color: Some(fg),
            icon_color: Some(fg),
            ..Default::default()
        }
    };
    theme::Button::Custom {
        active: Box::new(move |focused, theme| style(focused, theme, false)),
        hovered: Box::new(move |focused, theme| style(focused, theme, true)),
        pressed: Box::new(move |focused, theme| style(focused, theme, true)),
        disabled: Box::new(move |theme| style(false, theme, false)),
    }
}

#[must_use]
pub fn wifi_badge() -> theme::Container<'static> {
    theme::Container::custom(|theme| cosmic::widget::container::Style {
        text_color: Some(Color::WHITE),
        icon_color: Some(Color::WHITE),
        background: Some(Background::Color(accent_color(theme))),
        border: Border {
            radius: CONTROL_RADIUS.into(),
            ..Default::default()
        },
        ..Default::default()
    })
}

#[must_use]
pub fn white_icon() -> theme::Svg {
    theme::Svg::custom(|_| cosmic::iced::widget::svg::Style {
        color: Some(Color::WHITE),
    })
}

#[must_use]
pub fn progress_bar_style() -> cosmic::theme::ProgressBar {
    cosmic::theme::ProgressBar::Custom(Box::new(|theme| {
        cosmic::iced::widget::progress_bar::Style {
            background: Background::Color(if is_dark(theme) {
                Color::from_rgba(1.0, 1.0, 1.0, 0.12)
            } else {
                Color::from_rgba(0.0, 0.0, 0.0, 0.08)
            }),
            bar: Background::Color(accent_color(theme)),
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
        }
    }))
}

