// Copyright 2023 System76 <info@system76.com>
// SPDX-License-Identifier: GPL-3.0-only

use cosmic::{
    Theme,
    cosmic_theme::{composite::over, palette::Srgba},
    iced::{Background, Border, Color, Radians, Shadow, Vector, gradient::Linear},
    theme,
};
use std::sync::Arc;

pub const BRAND_BLUE: Color = Color::from_rgb8(0x00, 0x5C, 0xFE);
const DANGER: Color = Color::from_rgb8(0xFF, 0x3B, 0x30);

/// Corners of controls, of cards, and of surfaces floating above the page.
const CONTROL_RADIUS: f32 = theme::FIELD_RADIUS;
const CARD_RADIUS: f32 = 14.0;
const OVERLAY_RADIUS: f32 = 18.0;

/// The system theme with this app's neutrals and corners, so that toolkit
/// widgets without a style of their own match the rest of Settings.
#[must_use]
pub fn settings_theme(system: &Theme) -> Theme {
    let mut cosmic = system.cosmic().clone();
    if !cosmic.is_high_contrast {
        let ink = |alpha: f32| Srgba::from(theme::ink(system, alpha));
        let on = Srgba::from(fg_primary(system));
        let card = Srgba::from(card_bg(system));

        for (container, base) in [
            (&mut cosmic.background, ground(system)),
            (&mut cosmic.primary, ground(system)),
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
            // Lists draw this at 38% opacity, which leaves a hairline.
            container.component.divider = over(ink(0.18), card);
        }

        for (button, rest, hover, pressed) in [
            (&mut cosmic.button, 0.06, 0.09, 0.04),
            (&mut cosmic.icon_button, 0.0, 0.05, 0.03),
            (&mut cosmic.text_button, 0.0, 0.05, 0.03),
            (&mut cosmic.list_button, 0.0, 0.045, 0.024),
        ] {
            button.base = ink(rest);
            button.hover = ink(hover);
            button.selected = ink(hover);
            button.pressed = ink(pressed);
        }

        cosmic.corner_radii.radius_s = [CONTROL_RADIUS; 4];
        cosmic.corner_radii.radius_m = [CARD_RADIUS; 4];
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

/// The ground everything stands on.
#[must_use]
pub fn ground(theme: &Theme) -> Color {
    if is_hc(theme) {
        theme.cosmic().background.base.into()
    } else if is_dark(theme) {
        Color::from_rgb8(0x13, 0x13, 0x15)
    } else {
        Color::WHITE
    }
}

fn card_bg(theme: &Theme) -> Color {
    if is_hc(theme) {
        theme.cosmic().background.base.into()
    } else if is_dark(theme) {
        Color::from_rgb8(0x1D, 0x1D, 0x20)
    } else {
        Color::WHITE
    }
}

fn fg_primary(theme: &Theme) -> Color {
    if is_hc(theme) {
        theme.cosmic().on_bg_color().into()
    } else if is_dark(theme) {
        Color::from_rgb8(0xF3, 0xF3, 0xF5)
    } else {
        Color::from_rgb8(0x17, 0x18, 0x1C)
    }
}

fn fg_secondary(theme: &Theme) -> Color {
    if is_hc(theme) {
        theme.cosmic().on_bg_color().into()
    } else if is_dark(theme) {
        Color::from_rgb8(0xAC, 0xAD, 0xB5)
    } else {
        Color::from_rgb8(0x5F, 0x62, 0x6B)
    }
}

fn fg_tertiary(theme: &Theme) -> Color {
    if is_hc(theme) {
        theme.cosmic().on_bg_color().into()
    } else if is_dark(theme) {
        Color::from_rgb8(0x80, 0x82, 0x8B)
    } else {
        Color::from_rgb8(0x90, 0x93, 0x9C)
    }
}

fn border_subtle(theme: &Theme) -> Color {
    if is_hc(theme) {
        Color { a: 0.55, ..fg_primary(theme) }
    } else {
        theme::ink(theme, if is_dark(theme) { 0.08 } else { 0.09 })
    }
}

fn border_strong(theme: &Theme) -> Color {
    theme::ink(theme, if is_dark(theme) { 0.15 } else { 0.14 })
}

fn hover_wash(theme: &Theme) -> Color {
    theme::ink(theme, if is_dark(theme) { 0.08 } else { 0.05 })
}

/// What lifts a card off the ground.
fn card_shadow(theme: &Theme) -> Shadow {
    if is_hc(theme) {
        return Shadow::default();
    }
    Shadow {
        color: Color::from_rgba(0.0, 0.0, 0.0, if is_dark(theme) { 0.0 } else { 0.05 }),
        offset: Vector::new(0.0, 2.0),
        blur_radius: 10.0,
    }
}

#[must_use]
pub fn page() -> theme::Container<'static> {
    theme::Container::custom(|theme| cosmic::widget::container::Style {
        text_color: Some(fg_primary(theme)),
        icon_color: Some(fg_primary(theme)),
        background: Some(Background::Color(ground(theme))),
        snap: true,
        ..Default::default()
    })
}

/// Softens the edge that content disappears under, above or below it.
#[must_use]
pub fn fade(above: bool) -> theme::Container<'static> {
    theme::Container::custom(move |theme| {
        let color = ground(theme);
        let clear = color.scale_alpha(0.0);
        cosmic::widget::container::Style {
            background: Some(if above {
                downward(color, clear)
            } else {
                downward(clear, color)
            }),
            ..Default::default()
        }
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
            radius: CARD_RADIUS.into(),
            width: 1.0,
        },
        shadow: card_shadow(theme),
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
            radius: CARD_RADIUS.into(),
            width: if chosen { 2.0 } else { 1.0 },
        },
        shadow: card_shadow(theme),
        snap: true,
    })
}

/// Dims the window behind a dialog.
#[must_use]
pub fn smoke() -> theme::Container<'static> {
    theme::Container::custom(|theme| cosmic::widget::container::Style {
        background: Some(Background::Color(Color::from_rgba(
            0.0,
            0.0,
            0.0,
            if is_dark(theme) { 0.55 } else { 0.26 },
        ))),
        ..Default::default()
    })
}

#[must_use]
pub fn dialog_surface() -> theme::Container<'static> {
    theme::Container::custom(|theme| cosmic::widget::container::Style {
        icon_color: Some(fg_primary(theme)),
        text_color: Some(fg_primary(theme)),
        background: Some(Background::Color(card_bg(theme))),
        border: Border {
            color: border_strong(theme),
            radius: OVERLAY_RADIUS.into(),
            width: 1.0,
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if is_dark(theme) { 0.6 } else { 0.22 }),
            offset: Vector::new(0.0, 14.0),
            blur_radius: 44.0,
        },
        snap: true,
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

/// What is only there to complete a drawing.
#[must_use]
pub fn faint_icon() -> theme::Svg {
    theme::Svg::custom(|theme| cosmic::iced::widget::svg::Style {
        color: Some(theme::mix(card_bg(theme), fg_primary(theme), 0.2)),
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

/// The highlight of the page on display, which slides from entry to entry.
#[must_use]
pub fn sidebar_highlight(theme: &Theme) -> cosmic::widget::highlight::Look {
    cosmic::widget::highlight::Look::new(
        theme::ink(theme, if is_dark(theme) { 0.11 } else { 0.07 }),
        CONTROL_RADIUS,
    )
}

/// The accent colour for text and thin lines, which need more light on a dark ground.
fn accent_ink(theme: &Theme) -> Color {
    if is_hc(theme) {
        fg_primary(theme)
    } else if is_dark(theme) {
        theme::mix(accent_color(theme), Color::WHITE, 0.52)
    } else {
        theme::mix(accent_color(theme), Color::BLACK, 0.14)
    }
}

#[must_use]
pub fn navigation_button(selected: bool) -> theme::Button {
    let style = move |focused: bool, theme: &Theme, hovered: bool| {
        let fg = fg_primary(theme);
        cosmic::widget::button::Style {
            background: Some(Background::Color(if hovered && !selected {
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
        border_radius: CONTROL_RADIUS.into(),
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
        background: Some(theme::lit(accent_color(theme))),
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
        background: Some(Background::Color(theme::field(theme, false))),
        border: Border {
            color: border_subtle(theme),
            width: 1.0,
            radius: CONTROL_RADIUS.into(),
        },
        ..Default::default()
    })
}

/// Around a picture that can be chosen.
#[must_use]
pub fn preview_button(radius: f32) -> theme::Button {
    let style = move |theme: &Theme, outlined: bool| cosmic::widget::button::Style {
        background: None,
        border_radius: radius.into(),
        outline_color: accent_color(theme).scale_alpha(0.5),
        outline_width: if outlined { 2.0 } else { 0.0 },
        ..Default::default()
    };
    theme::Button::Custom {
        active: Box::new(move |focused, theme| style(theme, focused)),
        hovered: Box::new(move |_, theme| style(theme, true)),
        pressed: Box::new(move |_, theme| style(theme, true)),
        disabled: Box::new(move |theme| style(theme, false)),
    }
}

/// A card that is part of a choice and can be pressed.
#[must_use]
pub fn choice_button(chosen: bool) -> theme::Button {
    let style = move |focused: bool, theme: &Theme, hovered: bool| cosmic::widget::button::Style {
        background: Some(Background::Color(theme::field(theme, hovered))),
        border_radius: CONTROL_RADIUS.into(),
        border_width: if chosen { 2.0 } else { 0.0 },
        border_color: accent_color(theme),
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

/// What outlines the chosen one of several opaque things, which slides from one to the other.
/// `radius` is that of their corners.
#[must_use]
pub fn chosen_outline(theme: &Theme, radius: f32) -> cosmic::widget::highlight::Look {
    const WIDTH: f32 = 3.0;
    cosmic::widget::highlight::Look {
        inset: [-WIDTH; 2],
        ..cosmic::widget::highlight::Look::new(accent_color(theme), radius + WIDTH)
    }
}

/// One colour above, turning into the other below.
#[must_use]
pub fn downward(above: Color, below: Color) -> Background {
    Background::Gradient(
        Linear::new(Radians::PI)
            .add_stop(0.0, above)
            .add_stop(1.0, below)
            .into(),
    )
}

#[must_use]
pub fn solid_box_radii(fill: Background, radius: [f32; 4]) -> theme::Container<'static> {
    theme::Container::custom(move |_| cosmic::widget::container::Style {
        background: Some(fill),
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
pub fn color_swatch(color: Color, selected: bool) -> theme::Button {
    let style = move |focused: bool, theme: &Theme| cosmic::widget::button::Style {
        background: Some(Background::Color(color)),
        border_radius: 999.0.into(),
        // Between the colour and the outline around the chosen one.
        border_width: if selected { 2.0 } else { 0.0 },
        border_color: card_bg(theme),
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

/// Around a round portrait.
#[must_use]
pub fn portrait_button(selected: bool) -> theme::Button {
    let style = move |focused: bool, theme: &Theme, hovered: bool| cosmic::widget::button::Style {
        background: Some(Background::Color(theme::field(theme, hovered))),
        border_radius: 999.0.into(),
        // Between the portrait and the outline around the chosen one.
        border_width: if selected { 2.0 } else { 0.0 },
        border_color: card_bg(theme),
        outline_width: if focused { 1.5 } else { 0.0 },
        outline_color: accent_color(theme),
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
pub fn custom_swatch_button() -> theme::Button {
    let style = |focused: bool, theme: &Theme, hovered: bool| cosmic::widget::button::Style {
        background: Some(Background::Color(if hovered {
            hover_wash(theme)
        } else {
            theme::field(theme, false)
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
pub fn key_cap() -> theme::Container<'static> {
    theme::Container::custom(|theme| cosmic::widget::container::Style {
        background: Some(Background::Color(theme::field(theme, false))),
        border: Border {
            radius: 6.0.into(),
            ..Default::default()
        },
        ..Default::default()
    })
}

#[must_use]
pub fn display_container_frame() -> theme::Container<'static> {
    theme::Container::custom(|theme| cosmic::widget::container::Style {
        icon_color: None,
        text_color: None,
        background: Some(Background::Color(card_bg(theme))),
        border: Border {
            color: border_subtle(theme),
            radius: 16.0.into(),
            width: 1.0,
        },
        shadow: card_shadow(theme),
        snap: true,
    })
}

#[must_use]
pub fn display_container_screen() -> theme::Container<'static> {
    theme::Container::custom(|theme| cosmic::widget::container::Style {
        icon_color: None,
        text_color: None,
        background: Some(Background::Color(theme::field(theme, false))),
        border: Border {
            color: Color::TRANSPARENT,
            radius: 12.0.into(),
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
pub fn accent_text() -> theme::Text {
    theme::Text::Custom(|theme| cosmic::iced::widget::text::Style {
        color: Some(accent_ink(theme)),
    })
}

#[must_use]
pub fn accent_icon() -> theme::Svg {
    theme::Svg::custom(|theme| cosmic::iced::widget::svg::Style {
        color: Some(accent_ink(theme)),
    })
}

#[must_use]
pub fn status_dot(ready: bool) -> theme::Container<'static> {
    theme::Container::custom(move |theme| cosmic::widget::container::Style {
        background: Some(Background::Color(if ready {
            GOOD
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

fn push_button(kind: Push) -> theme::Button {
    let style = move |focused: bool, theme: &Theme, hovered: bool, pressed: bool, disabled: bool| {
        let accent = accent_color(theme);
        let (mut background, mut fg) = if let Push::Prominent = kind {
            let color = if pressed {
                theme::mix(accent, Color::BLACK, 0.12)
            } else if hovered {
                theme::mix(accent, Color::WHITE, 0.1)
            } else {
                accent
            };
            (theme::lit(color), Color::WHITE)
        } else {
            let (background, fg) = if let Push::Destructive = kind {
                let red = danger_color(theme);
                (Color { a: if hovered { 0.17 } else { 0.11 }, ..red }, red)
            } else {
                (theme::field(theme, hovered), fg_primary(theme))
            };
            let background = if pressed { background.scale_alpha(1.4) } else { background };
            (Background::Color(background), fg)
        };
        if disabled {
            background = background.scale_alpha(0.5);
            fg.a *= 0.45;
        }
        cosmic::widget::button::Style {
            background: Some(background),
            border_radius: CONTROL_RADIUS.into(),
            border_width: if is_hc(theme) { 1.0 } else { 0.0 },
            border_color: fg_primary(theme),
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
        let fg = if destructive {
            danger_color(theme)
        } else {
            fg_primary(theme)
        };
        cosmic::widget::button::Style {
            background: Some(Background::Color(if !hovered {
                Color::TRANSPARENT
            } else if destructive {
                Color { a: 0.12, ..fg }
            } else {
                hover_wash(theme)
            })),
            border_radius: 7.0.into(),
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

/// The used and the free part of a meter.
#[must_use]
pub fn meter(theme: &Theme) -> [Background; 2] {
    [
        theme::lit(accent_color(theme)),
        Background::Color(theme::field(theme, false)),
    ]
}

/// What is well, or full.
const GOOD: Color = Color::from_rgb8(0x27, 0xC0, 0x62);

/// The meter of a battery.
#[must_use]
pub fn battery(theme: &Theme) -> [Background; 2] {
    [theme::lit(GOOD), meter(theme)[1]]
}

/// The meter of a battery that needs charging.
#[must_use]
pub fn empty_battery(theme: &Theme) -> [Background; 2] {
    [theme::lit(danger_color(theme)), meter(theme)[1]]
}

/// A round button on the ground, made like a card.
#[must_use]
pub fn round_button() -> theme::Button {
    let style = |focused: bool, theme: &Theme, hovered: bool| cosmic::widget::button::Style {
        background: Some(Background::Color(if hovered {
            theme::mix(card_bg(theme), accent_color(theme), 0.09)
        } else {
            card_bg(theme)
        })),
        border_radius: 999.0.into(),
        border_width: 1.0,
        border_color: border_subtle(theme),
        outline_color: accent_color(theme),
        outline_width: if focused { 1.5 } else { 0.0 },
        text_color: Some(fg_primary(theme)),
        icon_color: Some(if hovered { fg_primary(theme) } else { fg_secondary(theme) }),
        ..Default::default()
    };
    theme::Button::Custom {
        active: Box::new(move |focused, theme| style(focused, theme, false)),
        hovered: Box::new(move |focused, theme| style(focused, theme, true)),
        pressed: Box::new(move |focused, theme| style(focused, theme, true)),
        disabled: Box::new(move |theme| style(false, theme, false)),
    }
}

/// A message that something went well, or did not.
#[must_use]
pub fn outcome(well: bool) -> theme::Container<'static> {
    theme::Container::custom(move |theme| {
        let color = if well { GOOD } else { danger_color(theme) };
        cosmic::widget::container::Style {
            icon_color: Some(color),
            text_color: Some(fg_primary(theme)),
            background: Some(Background::Color(theme::mix(
                card_bg(theme),
                color,
                if is_dark(theme) { 0.16 } else { 0.07 },
            ))),
            border: Border {
                radius: CARD_RADIUS.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    })
}

/// The colour of an icon tile. Each kind of page has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    Blue,
    Sky,
    Teal,
    Green,
    Amber,
    Orange,
    Red,
    Pink,
    Violet,
    Indigo,
    Slate,
    Ink,
}

impl Tint {
    fn color(self) -> Color {
        let [r, g, b] = match self {
            Self::Blue => [0x1F, 0x6F, 0xFF],
            Self::Sky => [0x1E, 0xA7, 0xF5],
            Self::Teal => [0x12, 0xB5, 0xA6],
            Self::Green => [0x27, 0xC0, 0x62],
            Self::Amber => [0xF5, 0xA9, 0x0B],
            Self::Orange => [0xFA, 0x7B, 0x22],
            Self::Red => [0xF2, 0x4B, 0x4B],
            Self::Pink => [0xEF, 0x4A, 0x91],
            Self::Violet => [0x8B, 0x52, 0xF6],
            Self::Indigo => [0x5B, 0x5E, 0xEE],
            Self::Slate => [0x73, 0x81, 0x9A],
            Self::Ink => [0x23, 0x29, 0x38],
        };
        Color::from_rgb8(r, g, b)
    }
}

/// The ground of an icon.
#[must_use]
pub fn tinted_tile(tint: Tint, radius: f32) -> theme::Container<'static> {
    theme::Container::custom(move |_| cosmic::widget::container::Style {
        icon_color: Some(Color::WHITE),
        text_color: Some(Color::WHITE),
        background: Some(theme::lit(tint.color())),
        border: Border {
            radius: radius.into(),
            ..Default::default()
        },
        ..Default::default()
    })
}
