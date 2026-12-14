// SPDX-License-Identifier: GPL-3.0-only

//! macOS Sonoma / Sequoia Activity Monitor color & surface system.

use cosmic::iced::{Background, Border, Color, Shadow, Vector};
use cosmic::widget::{button, container};
use cosmic::{Theme, theme};

pub const ACCENT: Color = Color::from_rgb(0x0a as f32 / 255.0, 0x84 as f32 / 255.0, 1.0);
pub const APPLE_BLUE: Color = Color::from_rgb(0x00 as f32 / 255.0, 0x7a as f32 / 255.0, 1.0);
pub const APPLE_RED: Color = Color::from_rgb(0xff as f32 / 255.0, 0x3b as f32 / 255.0, 0x30 as f32 / 255.0);
pub const APPLE_GREEN: Color = Color::from_rgb(0x30 as f32 / 255.0, 0xd1 as f32 / 255.0, 0x58 as f32 / 255.0);
pub const APPLE_YELLOW: Color = Color::from_rgb(0xff as f32 / 255.0, 0x9f as f32 / 255.0, 0x0a as f32 / 255.0);

pub fn is_dark(t: &Theme) -> bool {
    t.cosmic().is_dark
}

pub fn fg(t: &Theme) -> Color {
    if is_dark(t) {
        Color::from_rgb8(0xf5, 0xf5, 0xf7)
    } else {
        Color::from_rgb8(0x1d, 0x1d, 0x1f)
    }
}

pub fn secondary(t: &Theme) -> Color {
    if is_dark(t) {
        Color::from_rgb8(0x98, 0x98, 0x9f)
    } else {
        Color::from_rgb8(0x6e, 0x6e, 0x73)
    }
}

pub fn tertiary(t: &Theme) -> Color {
    if is_dark(t) {
        Color::from_rgb8(0x63, 0x63, 0x66)
    } else {
        Color::from_rgb8(0xae, 0xae, 0xb2)
    }
}

pub fn hair(t: &Theme) -> Color {
    if is_dark(t) {
        Color::from_rgba(1.0, 1.0, 1.0, 0.10)
    } else {
        Color::from_rgba(0.0, 0.0, 0.0, 0.09)
    }
}

fn wash(t: &Theme, alpha: f32) -> Color {
    if is_dark(t) {
        Color::from_rgba(1.0, 1.0, 1.0, alpha * 1.4)
    } else {
        Color::from_rgba(0.0, 0.0, 0.0, alpha)
    }
}

fn surface(bg: Color, text: Color) -> container::Style {
    container::Style {
        icon_color: Some(text),
        text_color: Some(text),
        background: Some(Background::Color(bg)),
        snap: true,
        ..Default::default()
    }
}

pub fn toolbar(t: &Theme) -> container::Style {
    surface(
        if is_dark(t) {
            Color::from_rgb8(0x28, 0x28, 0x2b)
        } else {
            Color::from_rgb8(0xf1, 0xf1, 0xf3)
        },
        fg(t),
    )
}

pub fn table_header(t: &Theme) -> container::Style {
    surface(
        if is_dark(t) {
            Color::from_rgb8(0x22, 0x22, 0x25)
        } else {
            Color::from_rgb8(0xf7, 0xf7, 0xf9)
        },
        secondary(t),
    )
}

pub fn section_header(t: &Theme) -> container::Style {
    surface(
        if is_dark(t) {
            Color::from_rgb8(0x25, 0x25, 0x29)
        } else {
            Color::from_rgb8(0xf2, 0xf2, 0xf5)
        },
        secondary(t),
    )
}

pub fn disclosure_button(selected: bool) -> theme::Button {
    theme::Button::Custom {
        active: Box::new(move |_, t| {
            let mut style = button::Style::new();
            style.text_color = Some(if selected { Color::WHITE } else { secondary(t) });
            style
        }),
        hovered: Box::new(move |_, t| {
            let mut style = button::Style::new();
            style.border_radius = 4.0.into();
            style.background = Some(Background::Color(if selected {
                Color::from_rgba(1.0, 1.0, 1.0, 0.16)
            } else {
                wash(t, 0.08)
            }));
            style.text_color = Some(if selected { Color::WHITE } else { fg(t) });
            style
        }),
        pressed: Box::new(move |_, t| {
            let mut style = button::Style::new();
            style.border_radius = 4.0.into();
            style.text_color = Some(if selected { Color::WHITE } else { fg(t) });
            style
        }),
        disabled: Box::new(move |t| {
            let mut style = button::Style::new();
            style.text_color = Some(tertiary(t));
            style
        }),
    }
}

pub fn table_body(t: &Theme) -> container::Style {
    surface(
        if is_dark(t) {
            Color::from_rgb8(0x1c, 0x1c, 0x1e)
        } else {
            Color::WHITE
        },
        fg(t),
    )
}

pub fn footer_dock(t: &Theme) -> container::Style {
    surface(
        if is_dark(t) {
            Color::from_rgb8(0x24, 0x24, 0x27)
        } else {
            Color::from_rgb8(0xee, 0xee, 0xf0)
        },
        fg(t),
    )
}

pub fn segmented_track(t: &Theme) -> container::Style {
    let mut style = surface(
        if is_dark(t) {
            Color::from_rgb8(0x1a, 0x1a, 0x1d)
        } else {
            Color::from_rgb8(0xe2, 0xe2, 0xe6)
        },
        fg(t),
    );
    style.border = Border {
        color: hair(t),
        width: 0.75,
        radius: 8.0.into(),
    };
    style
}

pub fn graph_well(t: &Theme) -> container::Style {
    let mut style = surface(
        if is_dark(t) {
            Color::from_rgb8(0x18, 0x18, 0x1b)
        } else {
            Color::from_rgb8(0xfb, 0xfb, 0xfd)
        },
        fg(t),
    );
    style.border = Border {
        color: hair(t),
        width: 1.0,
        radius: 7.0.into(),
    };
    style
}

pub fn swatch(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let mut style = surface(color, color);
        style.border.radius = 2.5.into();
        style
    }
}

pub fn modal_backdrop(_t: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.36))),
        ..Default::default()
    }
}

pub fn modal_card(t: &Theme) -> container::Style {
    let mut style = surface(
        if is_dark(t) {
            Color::from_rgb8(0x26, 0x26, 0x29)
        } else {
            Color::from_rgb8(0xf9, 0xf9, 0xfb)
        },
        fg(t),
    );
    style.border = Border {
        color: hair(t),
        width: 1.0,
        radius: 14.0.into(),
    };
    style.shadow = Shadow {
        color: Color::from_rgba(0.0, 0.0, 0.0, if is_dark(t) { 0.50 } else { 0.22 }),
        offset: Vector::new(0.0, 14.0),
        blur_radius: 36.0,
    };
    style
}

pub fn inspector_well(t: &Theme) -> container::Style {
    let mut style = surface(
        if is_dark(t) {
            Color::from_rgb8(0x1c, 0x1c, 0x1e)
        } else {
            Color::WHITE
        },
        fg(t),
    );
    style.border = Border {
        color: hair(t),
        width: 1.0,
        radius: 8.0.into(),
    };
    style
}

pub fn rule() -> theme::Rule {
    theme::Rule::Custom(Box::new(|t| cosmic::iced::widget::rule::Style {
        color: hair(t),
        radius: 0.0.into(),
        fill_mode: cosmic::iced::widget::rule::FillMode::Full,
        snap: true,
    }))
}

pub fn hairline<'a, M: 'a>() -> cosmic::Element<'a, M> {
    cosmic::iced::widget::rule::horizontal(1).class(rule()).into()
}

pub fn v_hairline<'a, M: 'a>() -> cosmic::Element<'a, M> {
    cosmic::iced::widget::rule::vertical(1).class(rule()).into()
}

pub fn secondary_text() -> theme::Text {
    theme::Text::Custom(|t| cosmic::iced::widget::text::Style {
        color: Some(secondary(t)),
    })
}

pub fn white_text() -> theme::Text {
    theme::Text::Custom(|_| cosmic::iced::widget::text::Style {
        color: Some(Color::WHITE),
    })
}

pub fn white_muted_text() -> theme::Text {
    theme::Text::Custom(|_| cosmic::iced::widget::text::Style {
        color: Some(Color::from_rgba(1.0, 1.0, 1.0, 0.85)),
    })
}

pub fn danger_text() -> theme::Text {
    theme::Text::Custom(|_| cosmic::iced::widget::text::Style {
        color: Some(APPLE_RED),
    })
}

pub fn segment_button(active: bool) -> theme::Button {
    theme::Button::Custom {
        active: Box::new(move |_, t| seg_style(t, active, false)),
        hovered: Box::new(move |_, t| seg_style(t, active, true)),
        pressed: Box::new(move |_, t| seg_style(t, active, true)),
        disabled: Box::new(move |t| seg_style(t, active, false)),
    }
}

fn seg_style(t: &Theme, active: bool, hovered: bool) -> button::Style {
    let mut style = button::Style::new();
    style.border_radius = 6.0.into();
    if active {
        style.background = Some(Background::Color(if is_dark(t) {
            Color::from_rgb8(0x3c, 0x3c, 0x41)
        } else {
            Color::WHITE
        }));
        style.shadow_offset = Vector::new(0.0, 1.0);
        style.border_width = 0.5;
        style.border_color = if is_dark(t) {
            Color::from_rgba(1.0, 1.0, 1.0, 0.14)
        } else {
            Color::from_rgba(0.0, 0.0, 0.0, 0.10)
        };
        style.text_color = Some(fg(t));
    } else {
        if hovered {
            style.background = Some(Background::Color(wash(t, 0.05)));
        }
        style.text_color = Some(secondary(t));
    }
    style
}

pub fn tool_button() -> theme::Button {
    theme::Button::Custom {
        active: Box::new(|_, t| tool_style(t, false, false)),
        hovered: Box::new(|_, t| tool_style(t, true, false)),
        pressed: Box::new(|_, t| tool_style(t, true, false)),
        disabled: Box::new(|t| tool_style(t, false, true)),
    }
}

fn tool_style(t: &Theme, hovered: bool, disabled: bool) -> button::Style {
    let mut style = button::Style::new();
    style.border_radius = 6.0.into();
    if hovered && !disabled {
        style.background = Some(Background::Color(wash(t, 0.07)));
    }
    let color = if disabled {
        tertiary(t)
    } else if is_dark(t) {
        Color::from_rgb8(0xd4, 0xd4, 0xd8)
    } else {
        Color::from_rgb8(0x42, 0x42, 0x47)
    };
    style.text_color = Some(color);
    style.icon_color = Some(color);
    style
}

pub fn stop_button() -> theme::Button {
    theme::Button::Custom {
        active: Box::new(|_, t| tool_style(t, false, false)),
        hovered: Box::new(|_, _| {
            let mut style = button::Style::new();
            style.border_radius = 6.0.into();
            style.background = Some(Background::Color(Color { a: 0.15, ..APPLE_RED }));
            style.text_color = Some(APPLE_RED);
            style.icon_color = Some(APPLE_RED);
            style
        }),
        pressed: Box::new(|_, _| {
            let mut style = button::Style::new();
            style.border_radius = 6.0.into();
            style.background = Some(Background::Color(APPLE_RED));
            style.text_color = Some(Color::WHITE);
            style.icon_color = Some(Color::WHITE);
            style
        }),
        disabled: Box::new(|t| tool_style(t, false, true)),
    }
}

pub fn close_window_button() -> theme::Button {
    theme::Button::Custom {
        active: Box::new(|_, t| tool_style(t, false, false)),
        hovered: Box::new(|_, _| {
            let mut style = button::Style::new();
            style.border_radius = 6.0.into();
            style.background = Some(Background::Color(APPLE_RED));
            style.text_color = Some(Color::WHITE);
            style.icon_color = Some(Color::WHITE);
            style
        }),
        pressed: Box::new(|_, _| {
            let mut style = button::Style::new();
            style.border_radius = 6.0.into();
            style.background = Some(Background::Color(APPLE_RED));
            style.text_color = Some(Color::WHITE);
            style.icon_color = Some(Color::WHITE);
            style
        }),
        disabled: Box::new(|t| tool_style(t, false, true)),
    }
}

pub fn header_cell_button(active: bool) -> theme::Button {
    theme::Button::Custom {
        active: Box::new(move |_, t| header_cell_style(t, active, false)),
        hovered: Box::new(move |_, t| header_cell_style(t, active, true)),
        pressed: Box::new(move |_, t| header_cell_style(t, active, true)),
        disabled: Box::new(move |t| header_cell_style(t, active, false)),
    }
}

fn header_cell_style(t: &Theme, active: bool, hovered: bool) -> button::Style {
    let mut style = button::Style::new();
    style.border_radius = 0.0.into();
    if hovered {
        style.background = Some(Background::Color(wash(t, 0.05)));
    }
    style.text_color = Some(if active { fg(t) } else { secondary(t) });
    style
}

pub fn row_style(selected: bool, zebra: bool) -> impl Fn(&Theme) -> container::Style {
    move |t| {
        if selected {
            surface(ACCENT, Color::WHITE)
        } else {
            let bg = if zebra {
                if is_dark(t) {
                    Color::from_rgb8(0x22, 0x22, 0x25)
                } else {
                    Color::from_rgb8(0xf6, 0xf6, 0xf8)
                }
            } else if is_dark(t) {
                Color::from_rgb8(0x1c, 0x1c, 0x1e)
            } else {
                Color::WHITE
            };
            surface(bg, fg(t))
        }
    }
}

pub fn primary_button() -> theme::Button {
    theme::Button::Custom {
        active: Box::new(|_, _| solid_button(ACCENT, Color::WHITE)),
        hovered: Box::new(|_, _| solid_button(APPLE_BLUE, Color::WHITE)),
        pressed: Box::new(|_, _| solid_button(APPLE_BLUE, Color::WHITE)),
        disabled: Box::new(|t| solid_button(wash(t, 0.12), tertiary(t))),
    }
}

pub fn danger_button() -> theme::Button {
    theme::Button::Custom {
        active: Box::new(|_, _| solid_button(APPLE_RED, Color::WHITE)),
        hovered: Box::new(|_, _| solid_button(Color::from_rgb8(0xe0, 0x2d, 0x24), Color::WHITE)),
        pressed: Box::new(|_, _| solid_button(Color::from_rgb8(0xc8, 0x24, 0x1c), Color::WHITE)),
        disabled: Box::new(|t| solid_button(wash(t, 0.12), tertiary(t))),
    }
}

pub fn secondary_button() -> theme::Button {
    theme::Button::Custom {
        active: Box::new(|_, t| secondary_btn_style(t, false)),
        hovered: Box::new(|_, t| secondary_btn_style(t, true)),
        pressed: Box::new(|_, t| secondary_btn_style(t, true)),
        disabled: Box::new(|t| secondary_btn_style(t, false)),
    }
}

fn solid_button(bg: Color, text: Color) -> button::Style {
    let mut style = button::Style::new();
    style.border_radius = 7.0.into();
    style.background = Some(Background::Color(bg));
    style.text_color = Some(text);
    style.icon_color = Some(text);
    style
}

fn secondary_btn_style(t: &Theme, hovered: bool) -> button::Style {
    let mut style = button::Style::new();
    style.border_radius = 7.0.into();
    style.background = Some(Background::Color(if hovered {
        wash(t, 0.11)
    } else if is_dark(t) {
        Color::from_rgb8(0x36, 0x36, 0x3a)
    } else {
        Color::from_rgb8(0xe8, 0xe8, 0xec)
    }));
    style.border_width = 0.75;
    style.border_color = hair(t);
    style.text_color = Some(fg(t));
    style.icon_color = Some(fg(t));
    style
}
