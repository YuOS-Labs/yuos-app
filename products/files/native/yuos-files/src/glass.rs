// SPDX-License-Identifier: GPL-3.0-only

use cosmic::iced::{Background, Border, Color, Shadow, Vector};
use cosmic::widget::{button, container};
use cosmic::{Theme, theme};

const CHROME_ALPHA: f32 = 0.62;
const CONTENT_ALPHA: f32 = 0.92;
const DASHBOARD_ALPHA: f32 = 0.72;

fn material(color: impl Into<Color>, alpha: f32, frosted: bool) -> Color {
    let mut color = color.into();
    if frosted {
        color.a = alpha;
    }
    color
}

fn accent(theme: &Theme, alpha: f32) -> Color {
    let mut color: Color = theme.cosmic().accent_color().into();
    color.a = alpha;
    color
}

/// Neutral hairline for glass chrome.
///
/// `on_bg_color` is near-black on a light theme and near-white on a dark one,
/// so one low-alpha expression edges a surface correctly in both without
/// tinting the glass it borders.
fn hairline(theme: &Theme, alpha: f32) -> Color {
    let mut color: Color = theme.cosmic().on_bg_color().into();
    color.a = alpha;
    color
}

fn depth_shadow(theme: &Theme, alpha: f32, y: f32, blur_radius: f32) -> Shadow {
    let alpha = if theme.cosmic().is_dark {
        alpha
    } else {
        alpha * 0.45
    };
    Shadow {
        color: Color::from_rgba(0.0, 0.0, 0.0, alpha),
        offset: Vector::new(0.0, y),
        blur_radius,
    }
}

fn rgb(light: u32, dark: u32, is_dark: bool) -> Color {
    let hex = if is_dark { dark } else { light };
    Color::from_rgb8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn primary(theme: &Theme) -> Color {
    rgb(0x1f_29_37, 0xe6_ed_f7, theme.cosmic().is_dark)
}

fn secondary(theme: &Theme) -> Color {
    rgb(0x5a_66_78, 0x9a_a5_b5, theme.cosmic().is_dark)
}

fn tertiary(theme: &Theme) -> Color {
    rgb(0x7c_89_9c, 0x7f_8b_9d, theme.cosmic().is_dark)
}

/// Accent for glyphs and labels; the brand blue is too dark to read on the dark surfaces.
fn accent_glyph(theme: &Theme) -> Color {
    if theme.cosmic().is_dark {
        Color::from_rgb8(0x6b, 0xa4, 0xff)
    } else {
        accent(theme, 1.0)
    }
}

fn text(color: Color) -> cosmic::iced::widget::text::Style {
    cosmic::iced::widget::text::Style { color: Some(color) }
}

/// Main label colour on any Files surface.
pub fn text_primary() -> theme::Text {
    theme::Text::Custom(|theme| text(primary(theme)))
}

/// Metadata and supporting text.
pub fn text_secondary() -> theme::Text {
    theme::Text::Custom(|theme| text(secondary(theme)))
}

/// Section headings and other quiet labels.
pub fn text_tertiary() -> theme::Text {
    theme::Text::Custom(|theme| text(tertiary(theme)))
}

/// Monochrome icon tint matching [`text_tertiary`].
pub fn icon_tertiary() -> theme::Svg {
    theme::Svg::custom(|theme| cosmic::iced::widget::svg::Style {
        color: Some(tertiary(theme)),
    })
}

/// Give the stock toolkit widgets (drawers, dropdowns, buttons, tooltips, lists) the
/// same colours as the surfaces in this module instead of the grey system component colour.
pub fn align_theme(theme: Theme) -> Theme {
    use theme::CosmicColor;

    if theme.cosmic().is_high_contrast {
        return theme;
    }

    let mut t = theme.cosmic().clone();
    let dark = t.is_dark;
    let color = |light: u32, dark_hex: u32, alpha: f32| -> CosmicColor {
        let c = rgb(light, dark_hex, dark);
        CosmicColor::new(c.r, c.g, c.b, alpha)
    };
    let on = color(0x1b_22_30, 0xee_f2_f7, 1.0);
    let on_disabled = color(0x1b_22_30, 0xee_f2_f7, 0.45);
    let divider = color(0x84_92_a6, 0x84_92_a6, 0.32);
    let white = CosmicColor::new(1.0, 1.0, 1.0, 1.0);

    for (container, base, component) in [
        (&mut t.background, color(0xf7_f9_fc, 0x1b_21_2b, 1.0), color(0xf7_f9_fc, 0x1b_21_2b, 1.0)),
        (&mut t.primary, color(0xf6_f8_fc, 0x14_19_22, 1.0), color(0xff_ff_ff, 0x1c_22_2d, 1.0)),
        (&mut t.secondary, color(0xed_f3_fa, 0x18_1d_26, 1.0), color(0xff_ff_ff, 0x1c_22_2d, 1.0)),
    ] {
        container.base = base;
        container.on = on;
        container.divider = color(0xe3_e8_f0, 0x28_30_3e, 1.0);
        container.small_widget = color(0xff_ff_ff, 0x12_16_1f, 1.0);
        let c = &mut container.component;
        c.base = component;
        c.hover = color(0xea_f1_fb, 0x28_32_44, 1.0);
        c.selected = c.hover;
        c.pressed = color(0xdd_e8_f8, 0x30_3b_4f, 1.0);
        c.disabled = component;
        c.on = on;
        c.on_disabled = on_disabled;
        c.divider = divider;
        c.border = divider;
        c.disabled_border = divider;
    }

    t.button.base = color(0x1b_22_30, 0xee_f2_f7, 0.06);
    t.button.hover = color(0x1b_22_30, 0xee_f2_f7, 0.10);
    t.button.pressed = color(0x1b_22_30, 0xee_f2_f7, 0.14);
    t.button.on = on;
    t.button.on_disabled = on_disabled;
    t.accent.on = white;
    t.accent_button.on = white;
    t.corner_radii.radius_l = [10.0; 4];
    t.corner_radii.radius_xl = [8.0; 4];

    Theme::custom(std::sync::Arc::new(t))
}

pub fn toolbar(theme: &Theme) -> container::Style {
    top_toolbar_surface(theme)
}

pub fn tab_strip(theme: &Theme) -> container::Style {
    action_strip_surface(theme)
}

/// Sidebar of the file picker, a card inside the window.
pub fn sidebar_card(theme: &Theme) -> container::Style {
    let mut style = sidebar_surface(theme);
    style.border = Border {
        color: hairline(theme, 0.08),
        width: 1.0,
        radius: 8.0.into(),
    };
    style
}

/// Sidebar rows of the file picker, matching [`sidebar_item_button`].
pub fn sidebar_nav() -> theme::SegmentedButton {
    segmented(|theme| {
        [
            (Some(accent(theme, 1.0)), Color::TRANSPARENT, Color::WHITE),
            (None, Color::TRANSPARENT, primary(theme)),
            (Some(hairline(theme, 0.06)), Color::TRANSPARENT, primary(theme)),
        ]
    })
}

/// Finder-like tabs: quiet labels with the active tab as a raised pill.
pub fn tab_bar() -> theme::SegmentedButton {
    segmented(|theme| {
        [
            (
                Some(rgb(0xff_ff_ff, 0x28_32_44, theme.cosmic().is_dark)),
                hairline(theme, 0.10),
                primary(theme),
            ),
            (None, Color::TRANSPARENT, secondary(theme)),
            (Some(hairline(theme, 0.05)), Color::TRANSPARENT, primary(theme)),
        ]
    })
}

/// Rounded items given as (fill, border, text) when active, inactive and hovered.
fn segmented(
    items: fn(&Theme) -> [(Option<Color>, Color, Color); 3],
) -> theme::SegmentedButton {
    use cosmic::widget::segmented_button::{Appearance, ItemAppearance, ItemStatusAppearance};

    theme::SegmentedButton::Custom(Box::new(move |theme| {
        let [active, inactive, hover] = items(theme).map(|(fill, border, text_color)| {
            let item = ItemAppearance {
                border: Border {
                    color: border,
                    width: if border.a > 0.0 { 1.0 } else { 0.0 },
                    radius: 6.0.into(),
                },
            };
            ItemStatusAppearance {
                background: fill.map(Background::Color),
                first: item,
                middle: item,
                last: item,
                text_color,
            }
        });
        Appearance {
            active,
            inactive,
            hover,
            pressed: hover,
            ..Default::default()
        }
    }))
}

/// Backdrop of the full-window image and text viewer.
pub fn gallery_backdrop(theme: &Theme) -> container::Style {
    let mut style = content(theme);
    if let Some(Background::Color(color)) = &mut style.background {
        color.a = 0.97;
    }
    style
}

pub fn content(theme: &Theme) -> container::Style {
    let is_dark = theme.cosmic().is_dark;
    let bg = if is_dark {
        Color::from_rgb8(0x12, 0x16, 0x1f)
    } else {
        Color::WHITE
    };
    let fg = if is_dark {
        Color::from_rgb8(0xee, 0xf2, 0xf7)
    } else {
        Color::from_rgb8(0x1b, 0x22, 0x30)
    };
    container::Style {
        icon_color: Some(fg),
        text_color: Some(fg),
        background: Some(Background::Color(bg)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 0.0.into(),
        },
        snap: true,
        ..Default::default()
    }
}

pub fn sidebar_surface(theme: &Theme) -> container::Style {
    let is_dark = theme.cosmic().is_dark;
    let bg = if is_dark {
        Color::from_rgb8(0x18, 0x1d, 0x26)
    } else {
        Color::from_rgb8(0xed, 0xf3, 0xfa)
    };
    let fg = if is_dark {
        Color::from_rgb8(0xe6, 0xed, 0xf7)
    } else {
        Color::from_rgb8(0x25, 0x30, 0x41)
    };
    container::Style {
        icon_color: Some(fg),
        text_color: Some(fg),
        background: Some(Background::Color(bg)),
        border: Border::default(),
        snap: true,
        ..Default::default()
    }
}

pub fn top_toolbar_surface(theme: &Theme) -> container::Style {
    let is_dark = theme.cosmic().is_dark;
    let bg = if is_dark {
        Color::from_rgb8(0x1b, 0x21, 0x2b)
    } else {
        Color::from_rgb8(0xf7, 0xf9, 0xfc)
    };
    let fg = if is_dark {
        Color::from_rgb8(0xee, 0xf2, 0xf7)
    } else {
        Color::from_rgb8(0x1b, 0x24, 0x32)
    };
    container::Style {
        icon_color: Some(fg),
        text_color: Some(fg),
        background: Some(Background::Color(bg)),
        border: Border::default(),
        snap: true,
        ..Default::default()
    }
}

pub fn action_strip_surface(theme: &Theme) -> container::Style {
    let is_dark = theme.cosmic().is_dark;
    let bg = if is_dark {
        Color::from_rgb8(0x16, 0x1b, 0x24)
    } else {
        Color::from_rgb8(0xfc, 0xfd, 0xff)
    };
    let fg = if is_dark {
        Color::from_rgb8(0xc7, 0xd0, 0xde)
    } else {
        Color::from_rgb8(0x46, 0x52, 0x64)
    };
    container::Style {
        icon_color: Some(fg),
        text_color: Some(fg),
        background: Some(Background::Color(bg)),
        border: Border::default(),
        snap: true,
        ..Default::default()
    }
}

pub fn table_header_surface(theme: &Theme) -> container::Style {
    let is_dark = theme.cosmic().is_dark;
    let bg = if is_dark {
        Color::from_rgb8(0x17, 0x1c, 0x25)
    } else {
        Color::from_rgb8(0xfb, 0xfc, 0xfe)
    };
    let fg = if is_dark {
        Color::from_rgb8(0x9a, 0xa5, 0xb5)
    } else {
        Color::from_rgb8(0x54, 0x60, 0x72)
    };
    container::Style {
        icon_color: Some(fg),
        text_color: Some(fg),
        background: Some(Background::Color(bg)),
        border: Border::default(),
        snap: true,
        ..Default::default()
    }
}

pub fn bottom_bar_surface(theme: &Theme) -> container::Style {
    let is_dark = theme.cosmic().is_dark;
    let bg = if is_dark {
        Color::from_rgb8(0x18, 0x1d, 0x26)
    } else {
        Color::from_rgb8(0xf6, 0xf8, 0xfc)
    };
    let fg = if is_dark {
        Color::from_rgb8(0x9a, 0xa5, 0xb5)
    } else {
        Color::from_rgb8(0x55, 0x62, 0x75)
    };
    container::Style {
        icon_color: Some(fg),
        text_color: Some(fg),
        background: Some(Background::Color(bg)),
        border: Border::default(),
        snap: true,
        ..Default::default()
    }
}

pub fn ai_drawer_surface(theme: &Theme) -> container::Style {
    let is_dark = theme.cosmic().is_dark;
    let bg = if is_dark {
        Color::from_rgb8(0x14, 0x19, 0x22)
    } else {
        Color::from_rgb8(0xf6, 0xf8, 0xfc)
    };
    let fg = if is_dark {
        Color::from_rgb8(0xee, 0xf2, 0xf7)
    } else {
        Color::from_rgb8(0x1b, 0x22, 0x30)
    };
    container::Style {
        icon_color: Some(fg),
        text_color: Some(fg),
        background: Some(Background::Color(bg)),
        border: Border::default(),
        snap: true,
        ..Default::default()
    }
}

pub fn ai_pill_surface(theme: &Theme) -> container::Style {
    let is_dark = theme.cosmic().is_dark;
    let (bg, border_col, fg) = if is_dark {
        (
            Color::from_rgba(1.0, 1.0, 1.0, 0.06),
            Color::from_rgba(1.0, 1.0, 1.0, 0.10),
            Color::from_rgb8(0xd8, 0xe7, 0xff),
        )
    } else {
        (
            Color::from_rgb8(0xf1, 0xf5, 0xf9),
            Color::from_rgb8(0xe2, 0xe8, 0xf0),
            Color::from_rgb8(0x33, 0x41, 0x55),
        )
    };
    container::Style {
        icon_color: Some(fg),
        text_color: Some(fg),
        background: Some(Background::Color(bg)),
        border: Border {
            color: border_col,
            width: 1.0,
            radius: 6.0.into(),
        },
        snap: true,
        ..Default::default()
    }
}

pub fn ai_user_bubble(theme: &Theme) -> container::Style {
    let is_dark = theme.cosmic().is_dark;
    let (bg, fg) = if is_dark {
        (
            Color::from_rgb8(0x1e, 0x29, 0x3b),
            Color::from_rgb8(0xf1, 0xf5, 0xf9),
        )
    } else {
        (
            Color::from_rgb8(0xe8, 0xf0, 0xfe),
            Color::from_rgb8(0x17, 0x25, 0x3b),
        )
    };
    container::Style {
        icon_color: Some(fg),
        text_color: Some(fg),
        background: Some(Background::Color(bg)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 14.0.into(),
        },
        snap: true,
        ..Default::default()
    }
}

pub fn ai_composer_card(theme: &Theme) -> container::Style {
    let is_dark = theme.cosmic().is_dark;
    let (bg, border_col) = if is_dark {
        (
            Color::from_rgb8(0x1b, 0x22, 0x30),
            Color::from_rgb8(0x2d, 0x37, 0x48),
        )
    } else {
        (
            Color::WHITE,
            Color::from_rgb8(0xdc, 0xe4, 0xf0),
        )
    };
    container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            color: border_col,
            width: 1.0,
            radius: 12.0.into(),
        },
        snap: true,
        ..Default::default()
    }
}

pub fn view_switcher_group(theme: &Theme) -> container::Style {
    let is_dark = theme.cosmic().is_dark;
    let (bg, border_col) = if is_dark {
        (
            Color::from_rgba(1.0, 1.0, 1.0, 0.05),
            Color::from_rgba(1.0, 1.0, 1.0, 0.10),
        )
    } else {
        (
            Color::from_rgba8(25, 39, 64, 0.04),
            Color::from_rgba8(25, 39, 64, 0.08),
        )
    };
    container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            color: border_col,
            width: 1.0,
            radius: 7.0.into(),
        },
        snap: true,
        ..Default::default()
    }
}

pub fn view_switcher_button(active: bool) -> theme::Button {
    theme::Button::Custom {
        active: Box::new(move |_focused, theme| view_switcher_btn_style(theme, active, false)),
        hovered: Box::new(move |_focused, theme| view_switcher_btn_style(theme, active, true)),
        pressed: Box::new(move |_focused, theme| view_switcher_btn_style(theme, active, true)),
        disabled: Box::new(move |theme| view_switcher_btn_style(theme, active, false)),
    }
}

fn view_switcher_btn_style(theme: &Theme, active: bool, hovered: bool) -> button::Style {
    let is_dark = theme.cosmic().is_dark;
    let mut style = button::Style::new();
    style.border_radius = 5.0.into();
    style.icon_color = Some(secondary(theme));
    if active {
        style.background = Some(Background::Color(if is_dark {
            Color::from_rgb8(0x28, 0x32, 0x44)
        } else {
            Color::WHITE
        }));
        style.border_width = 1.0;
        style.border_color = if is_dark {
            Color::from_rgba(1.0, 1.0, 1.0, 0.12)
        } else {
            Color::from_rgba8(15, 26, 46, 0.08)
        };
        style.icon_color = Some(accent_glyph(theme));
        style.text_color = Some(accent_glyph(theme));
    } else if hovered {
        style.background = Some(Background::Color(if is_dark {
            Color::from_rgba(1.0, 1.0, 1.0, 0.06)
        } else {
            Color::from_rgba8(25, 39, 64, 0.06)
        }));
    }
    style
}

pub fn search_box_surface(theme: &Theme) -> container::Style {
    let is_dark = theme.cosmic().is_dark;
    let (bg, border_col) = if is_dark {
        (
            Color::from_rgb8(0x1b, 0x22, 0x30),
            Color::from_rgb8(0x31, 0x3c, 0x4f),
        )
    } else {
        (
            Color::WHITE,
            Color::from_rgb8(0xd5, 0xdd, 0xe9),
        )
    };
    container::Style {
        icon_color: Some(tertiary(theme)),
        text_color: Some(primary(theme)),
        background: Some(Background::Color(bg)),
        border: Border {
            color: border_col,
            width: 1.0,
            radius: 7.0.into(),
        },
        snap: true,
        ..Default::default()
    }
}

pub fn divider_rule() -> theme::Rule {
    theme::Rule::Custom(Box::new(|theme| cosmic::iced::widget::rule::Style {
        color: if theme.cosmic().is_dark {
            Color::from_rgb8(0x28, 0x30, 0x3e)
        } else {
            Color::from_rgb8(0xe3, 0xe8, 0xf0)
        },
        radius: 0.0.into(),
        fill_mode: cosmic::iced::widget::rule::FillMode::Full,
        snap: true,
    }))
}

pub fn sidebar_rule() -> theme::Rule {
    theme::Rule::Custom(Box::new(|theme| cosmic::iced::widget::rule::Style {
        color: if theme.cosmic().is_dark {
            Color::from_rgb8(0x25, 0x2d, 0x3a)
        } else {
            Color::from_rgb8(0xd9, 0xe1, 0xec)
        },
        radius: 0.0.into(),
        fill_mode: cosmic::iced::widget::rule::FillMode::Full,
        snap: true,
    }))
}

pub fn splitter_active_rule() -> theme::Rule {
    theme::Rule::Custom(Box::new(|_theme| cosmic::iced::widget::rule::Style {
        color: Color::from_rgb8(0x00, 0x5c, 0xfe),
        radius: 0.0.into(),
        fill_mode: cosmic::iced::widget::rule::FillMode::Full,
        snap: true,
    }))
}

pub fn sidebar_item_button(active: bool) -> theme::Button {
    theme::Button::Custom {
        active: Box::new(move |_focused, theme| sidebar_item_style(theme, active, false)),
        hovered: Box::new(move |_focused, theme| sidebar_item_style(theme, active, true)),
        pressed: Box::new(move |_focused, theme| sidebar_item_style(theme, active, true)),
        disabled: Box::new(move |theme| sidebar_item_style(theme, active, false)),
    }
}

fn sidebar_item_style(theme: &Theme, active: bool, hovered: bool) -> button::Style {
    let is_dark = theme.cosmic().is_dark;
    let mut style = button::Style::new();
    style.border_radius = 6.0.into();
    if active {
        style.background = Some(Background::Color(accent(theme, 1.0)));
        style.text_color = Some(Color::WHITE);
        style.icon_color = Some(Color::WHITE);
    } else {
        if hovered {
            style.background = Some(Background::Color(if is_dark {
                Color::from_rgba(1.0, 1.0, 1.0, 0.07)
            } else {
                Color::from_rgba8(25, 39, 64, 0.06)
            }));
        }
        style.text_color = Some(primary(theme));
        style.icon_color = Some(secondary(theme));
    }
    style
}

pub fn sidebar_chevron_button(active: bool) -> theme::Button {
    theme::Button::Custom {
        active: Box::new(move |_focused, theme| sidebar_chevron_style(theme, active)),
        hovered: Box::new(move |_focused, theme| sidebar_chevron_style(theme, active)),
        pressed: Box::new(move |_focused, theme| sidebar_chevron_style(theme, active)),
        disabled: Box::new(move |theme| sidebar_chevron_style(theme, active)),
    }
}

fn sidebar_chevron_style(theme: &Theme, active: bool) -> button::Style {
    let is_dark = theme.cosmic().is_dark;
    let mut style = button::Style::new();
    style.border_radius = 4.0.into();
    let fg = if active {
        Color::WHITE
    } else if is_dark {
        Color::from_rgb8(0x98, 0xa4, 0xb5)
    } else {
        Color::from_rgb8(0x64, 0x74, 0x8b)
    };
    style.text_color = Some(fg);
    style.icon_color = Some(fg);
    style
}

pub fn toolbar_icon_button(active: bool) -> theme::Button {
    theme::Button::Custom {
        active: Box::new(move |_focused, theme| toolbar_icon_style(theme, active, false)),
        hovered: Box::new(move |_focused, theme| toolbar_icon_style(theme, active, true)),
        pressed: Box::new(move |_focused, theme| toolbar_icon_style(theme, active, true)),
        disabled: Box::new(move |theme| {
            let mut s = toolbar_icon_style(theme, false, false);
            s.icon_color = Some(Color::from_rgba8(0x87, 0x92, 0xa3, 0.45));
            s.text_color = Some(Color::from_rgba8(0x87, 0x92, 0xa3, 0.45));
            s
        }),
    }
}

fn toolbar_icon_style(theme: &Theme, active: bool, hovered: bool) -> button::Style {
    let is_dark = theme.cosmic().is_dark;
    let mut style = button::Style::new();
    style.border_radius = 6.0.into();
    if active {
        style.background = Some(Background::Color(if is_dark {
            Color::from_rgba8(0x00, 0x5c, 0xfe, 0.24)
        } else {
            Color::from_rgba8(0x00, 0x5c, 0xfe, 0.10)
        }));
        style.border_width = 1.0;
        style.border_color = Color::from_rgba8(0x00, 0x5c, 0xfe, 0.28);
        style.icon_color = Some(accent_glyph(theme));
        style.text_color = Some(accent_glyph(theme));
    } else {
        if hovered {
            style.background = Some(Background::Color(if is_dark {
                Color::from_rgba(1.0, 1.0, 1.0, 0.08)
            } else {
                Color::from_rgba8(25, 39, 64, 0.07)
            }));
        }
        let fg = if is_dark {
            Color::from_rgb8(0xc7, 0xd0, 0xde)
        } else {
            Color::from_rgb8(0x46, 0x52, 0x64)
        };
        style.icon_color = Some(fg);
        style.text_color = Some(fg);
    }
    style
}

pub fn ai_chip_button() -> theme::Button {
    theme::Button::Custom {
        active: Box::new(|_focused, theme| ai_chip_style(theme, false)),
        hovered: Box::new(|_focused, theme| ai_chip_style(theme, true)),
        pressed: Box::new(|_focused, theme| ai_chip_style(theme, true)),
        disabled: Box::new(|theme| ai_chip_style(theme, false)),
    }
}

fn ai_chip_style(theme: &Theme, hovered: bool) -> button::Style {
    let is_dark = theme.cosmic().is_dark;
    let mut style = button::Style::new();
    style.border_radius = 999.0.into();
    style.border_width = 1.0;
    if hovered {
        style.background = Some(Background::Color(if is_dark {
            Color::from_rgba8(0x00, 0x5c, 0xfe, 0.18)
        } else {
            Color::from_rgb8(0xea, 0xf2, 0xff)
        }));
        style.border_color = accent_glyph(theme);
        style.text_color = Some(accent_glyph(theme));
    } else {
        style.background = Some(Background::Color(if is_dark {
            Color::from_rgb8(0x1e, 0x25, 0x32)
        } else {
            Color::WHITE
        }));
        style.border_color = if is_dark {
            Color::from_rgb8(0x2d, 0x36, 0x46)
        } else {
            Color::from_rgb8(0xe2, 0xe8, 0xf0)
        };
        style.text_color = Some(if is_dark {
            Color::from_rgb8(0xd0, 0xd8, 0xe6)
        } else {
            Color::from_rgb8(0x33, 0x41, 0x55)
        });
    }
    style
}

pub fn ai_send_button() -> theme::Button {
    theme::Button::Custom {
        active: Box::new(|_focused, _theme| {
            let mut s = button::Style::new();
            s.background = Some(Background::Color(Color::from_rgb8(0x00, 0x5c, 0xfe)));
            s.icon_color = Some(Color::WHITE);
            s.text_color = Some(Color::WHITE);
            s.border_radius = 13.0.into();
            s
        }),
        hovered: Box::new(|_focused, _theme| {
            let mut s = button::Style::new();
            s.background = Some(Background::Color(Color::from_rgb8(0x00, 0x4e, 0xd8)));
            s.icon_color = Some(Color::WHITE);
            s.text_color = Some(Color::WHITE);
            s.border_radius = 13.0.into();
            s
        }),
        pressed: Box::new(|_focused, _theme| {
            let mut s = button::Style::new();
            s.background = Some(Background::Color(Color::from_rgb8(0x00, 0x44, 0xbd)));
            s.icon_color = Some(Color::WHITE);
            s.text_color = Some(Color::WHITE);
            s.border_radius = 13.0.into();
            s
        }),
        disabled: Box::new(|_theme| {
            let mut s = button::Style::new();
            s.background = Some(Background::Color(Color::from_rgba8(0x00, 0x5c, 0xfe, 0.45)));
            s.icon_color = Some(Color::WHITE);
            s.text_color = Some(Color::WHITE);
            s.border_radius = 13.0.into();
            s
        }),
    }
}

/// Backdrop for the desktop icon grid.
///
/// In `Mode::Desktop` the tab is stretched across the entire output behind the
/// icon grid, so giving it [`content`]'s surface paints a full-screen sheet
/// over the wallpaper — at `CONTENT_ALPHA` that reads as a large rounded
/// rectangle covering the desktop, hairline and all. Out here the wallpaper is
/// the surface. Keep the foreground colours so icon labels stay legible and
/// drop the fill, border and radius.
pub fn desktop_content(theme: &Theme) -> container::Style {
    let cosmic = theme.cosmic();
    container::Style {
        icon_color: Some(cosmic.on_bg_color().into()),
        text_color: Some(cosmic.on_bg_color().into()),
        background: None,
        ..Default::default()
    }
}

pub fn navigation(theme: &Theme) -> container::Style {
    let cosmic = theme.cosmic();
    container::Style {
        icon_color: Some(cosmic.on_bg_color().into()),
        text_color: Some(cosmic.on_bg_color().into()),
        background: Some(Background::Color(material(
            cosmic.primary.base,
            CHROME_ALPHA,
            cosmic.is_frosted,
        ))),
        border: Border {
            color: hairline(theme, 0.11),
            width: 1.0,
            radius: cosmic.radius_s().into(),
        },
        shadow: depth_shadow(theme, 0.12, 3.0, 18.0),
        snap: true,
    }
}

pub fn menu(theme: &Theme) -> container::Style {
    container::Style {
        border: Border {
            color: hairline(theme, 0.15),
            width: 1.0,
            radius: 10.0.into(),
        },
        shadow: depth_shadow(theme, 0.34, 4.0, 14.0),
        ..top_toolbar_surface(theme)
    }
}

pub fn menu_item_button() -> theme::Button {
    theme::Button::Custom {
        active: Box::new(|focused, _theme| menu_item_style(focused)),
        hovered: Box::new(|_focused, _theme| menu_item_style(true)),
        pressed: Box::new(|_focused, _theme| menu_item_style(true)),
        disabled: Box::new(|theme| {
            let mut style = button::Style::new();
            style.text_color = Some(hairline(theme, 0.5));
            style
        }),
    }
}

fn menu_item_style(highlighted: bool) -> button::Style {
    let mut style = button::Style::new();
    if highlighted {
        style.background = Some(Background::Color(Color::from_rgb8(0x00, 0x5c, 0xfe)));
        style.text_color = Some(Color::WHITE);
        style.border_radius = 5.0.into();
    }
    style
}

pub fn dashboard_card(theme: &Theme) -> container::Style {
    let cosmic = theme.cosmic();
    container::Style {
        icon_color: Some(cosmic.on_bg_color().into()),
        text_color: Some(cosmic.on_bg_color().into()),
        background: Some(Background::Color(material(
            cosmic.bg_component_color(),
            DASHBOARD_ALPHA,
            cosmic.is_frosted,
        ))),
        border: Border {
            color: hairline(theme, 0.09),
            width: 1.0,
            radius: cosmic.radius_l().into(),
        },
        shadow: depth_shadow(theme, 0.10, 4.0, 18.0),
        snap: true,
    }
}

pub fn dashboard_accent_card(theme: &Theme) -> container::Style {
    let cosmic = theme.cosmic();
    container::Style {
        icon_color: Some(cosmic.accent_color().into()),
        text_color: Some(cosmic.on_bg_color().into()),
        background: Some(Background::Color(accent(
            theme,
            if cosmic.is_frosted { 0.10 } else { 0.07 },
        ))),
        border: Border {
            color: accent(theme, 0.22),
            width: 1.0,
            radius: cosmic.radius_l().into(),
        },
        shadow: depth_shadow(theme, 0.08, 3.0, 16.0),
        snap: true,
    }
}

pub fn dashboard_button() -> theme::Button {
    theme::Button::Custom {
        active: Box::new(|focused, theme| dashboard_button_style(theme, focused, 0.44, 0.12, 0.06)),
        hovered: Box::new(|focused, theme| {
            dashboard_button_style(theme, focused, 0.62, 0.24, 0.12)
        }),
        pressed: Box::new(|focused, theme| {
            dashboard_button_style(theme, focused, 0.72, 0.30, 0.06)
        }),
        disabled: Box::new(|theme| dashboard_button_style(theme, false, 0.30, 0.08, 0.0)),
    }
}

fn dashboard_button_style(
    theme: &Theme,
    focused: bool,
    background_alpha: f32,
    border_alpha: f32,
    shadow_alpha: f32,
) -> button::Style {
    let cosmic = theme.cosmic();
    let mut style = button::Style::new();
    style.background = Some(Background::Color(material(
        cosmic.bg_component_color(),
        background_alpha,
        cosmic.is_frosted,
    )));
    style.icon_color = Some(cosmic.accent_color().into());
    style.text_color = Some(cosmic.on_bg_color().into());
    style.border_radius = cosmic.radius_l().into();
    style.border_width = 1.0;
    style.border_color = hairline(theme, border_alpha);
    style.shadow_offset = Vector::new(0.0, if shadow_alpha > 0.0 { 2.0 } else { 0.0 });
    if focused {
        style.outline_width = 1.0;
        style.outline_color = cosmic.accent_color().into();
    }
    style
}

pub fn address_box_surface(focused: bool) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let mut style = search_box_surface(theme);
        if focused {
            style.border.color = theme.cosmic().accent_color().into();
        }
        style
    }
}

pub fn address_input() -> theme::TextInput {
    fn appearance(theme: &Theme) -> cosmic::widget::text_input::Appearance {
        let is_dark = theme.cosmic().is_dark;
        let (text, selection) = if is_dark {
            (
                Color::from_rgb8(0xe6, 0xea, 0xf0),
                Color::from_rgba8(0x3f, 0x78, 0xd8, 0.55),
            )
        } else {
            (
                Color::from_rgb8(0x1b, 0x24, 0x32),
                Color::from_rgb8(0xb3, 0xd7, 0xff),
            )
        };
        cosmic::widget::text_input::Appearance {
            background: Color::TRANSPARENT.into(),
            border_radius: 0.0.into(),
            border_offset: None,
            border_width: 0.0,
            border_color: Color::TRANSPARENT,
            label_color: text,
            placeholder_color: text,
            selected_text_color: text,
            icon_color: None,
            text_color: Some(text),
            selected_fill: selection,
        }
    }
    theme::TextInput::Custom {
        active: Box::new(appearance),
        error: Box::new(appearance),
        hovered: Box::new(appearance),
        focused: Box::new(appearance),
        disabled: Box::new(appearance),
    }
}

pub fn tag_dot_style(rgb: Option<(u8, u8, u8)>, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let is_dark = theme.cosmic().is_dark;
        match rgb {
            Some((r, g, b)) => container::Style {
                background: Some(Background::Color(Color::from_rgb8(r, g, b))),
                border: Border {
                    color: Color::from_rgba(0.0, 0.0, 0.0, if is_dark { 0.35 } else { 0.14 }),
                    width: 0.75,
                    radius: radius.into(),
                },
                snap: true,
                ..Default::default()
            },
            None => container::Style {
                background: None,
                border: Border {
                    color: if is_dark {
                        Color::from_rgb8(0x8e, 0x99, 0xab)
                    } else {
                        Color::from_rgb8(0x7c, 0x89, 0x9c)
                    },
                    width: 1.5,
                    radius: radius.into(),
                },
                snap: true,
                ..Default::default()
            },
        }
    }
}

pub fn tag_swatch_button(rgb: Option<(u8, u8, u8)>, selected: bool) -> theme::Button {
    theme::Button::Custom {
        active: Box::new(move |_focused, theme| tag_swatch_style(theme, rgb, selected, false)),
        hovered: Box::new(move |_focused, theme| tag_swatch_style(theme, rgb, selected, true)),
        pressed: Box::new(move |_focused, theme| tag_swatch_style(theme, rgb, selected, true)),
        disabled: Box::new(move |theme| tag_swatch_style(theme, rgb, selected, false)),
    }
}

fn tag_swatch_style(
    theme: &Theme,
    rgb: Option<(u8, u8, u8)>,
    selected: bool,
    hovered: bool,
) -> button::Style {
    let is_dark = theme.cosmic().is_dark;
    let mut style = button::Style::new();
    style.border_radius = 999.0.into();
    match rgb {
        Some((r, g, b)) => {
            style.background = Some(Background::Color(Color::from_rgb8(r, g, b)));
            style.text_color = Some(Color::WHITE);
            style.icon_color = Some(Color::WHITE);
            style.border_width = if selected || hovered { 2.0 } else { 1.0 };
            style.border_color = if selected {
                if is_dark {
                    Color::WHITE
                } else {
                    Color::from_rgb8(0x0f, 0x17, 0x2a)
                }
            } else if hovered {
                Color::from_rgba(1.0, 1.0, 1.0, 0.85)
            } else {
                Color::from_rgba(0.0, 0.0, 0.0, 0.16)
            };
        }
        None => {
            style.background = Some(Background::Color(Color::TRANSPARENT));
            let fg = if is_dark {
                Color::from_rgb8(0xd8, 0xe0, 0xec)
            } else {
                Color::from_rgb8(0x47, 0x55, 0x69)
            };
            style.text_color = Some(fg);
            style.icon_color = Some(fg);
            style.border_width = if selected { 2.0 } else { 1.5 };
            style.border_color = if selected {
                Color::from_rgb8(0x00, 0x5c, 0xfe)
            } else {
                fg
            };
        }
    }
    style
}


const SHEET_ACCENT: Color = Color::from_rgb8(0x00, 0x5c, 0xfe);

/// Yu OS standard modal card (shared look with Mail and Activity Monitor).
pub fn sheet_card(theme: &Theme) -> container::Style {
    let is_dark = theme.cosmic().is_dark;
    let (bg, fg) = if is_dark {
        (Color::from_rgb8(0x1c, 0x21, 0x2b), Color::from_rgb8(0xee, 0xf2, 0xf7))
    } else {
        (Color::WHITE, Color::from_rgb8(0x1b, 0x22, 0x30))
    };
    container::Style {
        icon_color: Some(fg),
        text_color: Some(fg),
        background: Some(Background::Color(bg)),
        border: Border {
            color: hairline(theme, 0.12),
            width: 1.0,
            radius: 14.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if is_dark { 0.45 } else { 0.18 }),
            offset: Vector::new(0.0, 12.0),
            blur_radius: 32.0,
        },
        ..Default::default()
    }
}

pub fn sheet_input() -> theme::TextInput {
    fn appearance(theme: &Theme, focused: bool) -> cosmic::widget::text_input::Appearance {
        let is_dark = theme.cosmic().is_dark;
        let (bg, text, selection) = if is_dark {
            (
                Color::from_rgb8(0x12, 0x16, 0x1f),
                Color::from_rgb8(0xe6, 0xea, 0xf0),
                Color::from_rgba8(0x3f, 0x78, 0xd8, 0.55),
            )
        } else {
            (
                Color::WHITE,
                Color::from_rgb8(0x1b, 0x24, 0x32),
                Color::from_rgb8(0xb3, 0xd7, 0xff),
            )
        };
        cosmic::widget::text_input::Appearance {
            background: bg.into(),
            border_radius: 7.0.into(),
            border_offset: None,
            border_width: if focused { 1.5 } else { 1.0 },
            border_color: if focused { SHEET_ACCENT } else { hairline(theme, 0.18) },
            label_color: text,
            placeholder_color: hairline(theme, 0.4),
            selected_text_color: text,
            icon_color: None,
            text_color: Some(text),
            selected_fill: selection,
        }
    }
    theme::TextInput::Custom {
        active: Box::new(|theme| appearance(theme, false)),
        error: Box::new(|theme| appearance(theme, false)),
        hovered: Box::new(|theme| appearance(theme, false)),
        focused: Box::new(|theme| appearance(theme, true)),
        disabled: Box::new(|theme| appearance(theme, false)),
    }
}

pub fn sheet_primary_button() -> theme::Button {
    fn style(hovered: bool, enabled: bool) -> button::Style {
        let mut style = button::Style::new();
        style.border_radius = 8.0.into();
        style.background = Some(Background::Color(if !enabled {
            Color { a: 0.4, ..SHEET_ACCENT }
        } else if hovered {
            Color::from_rgb8(0x00, 0x4e, 0xe0)
        } else {
            SHEET_ACCENT
        }));
        style.text_color = Some(Color::WHITE);
        style
    }
    theme::Button::Custom {
        active: Box::new(|_, _| style(false, true)),
        hovered: Box::new(|_, _| style(true, true)),
        pressed: Box::new(|_, _| style(true, true)),
        disabled: Box::new(|_| style(false, false)),
    }
}

pub fn sheet_secondary_button() -> theme::Button {
    fn style(theme: &Theme, hovered: bool) -> button::Style {
        let mut style = button::Style::new();
        style.border_radius = 8.0.into();
        style.background = Some(Background::Color(hairline(theme, if hovered { 0.10 } else { 0.06 })));
        style.text_color = Some(theme.cosmic().on_bg_color().into());
        style
    }
    theme::Button::Custom {
        active: Box::new(|_, theme| style(theme, false)),
        hovered: Box::new(|_, theme| style(theme, true)),
        pressed: Box::new(|_, theme| style(theme, true)),
        disabled: Box::new(|theme| style(theme, false)),
    }
}

pub fn sheet_destructive_button() -> theme::Button {
    fn style(hovered: bool, enabled: bool) -> button::Style {
        let mut style = button::Style::new();
        style.border_radius = 8.0.into();
        style.background = Some(Background::Color(if !enabled {
            Color::from_rgba(
                0xe5 as f32 / 255.0,
                0x48 as f32 / 255.0,
                0x4d as f32 / 255.0,
                0.4,
            )
        } else if hovered {
            Color::from_rgb8(0xc9, 0x32, 0x38)
        } else {
            Color::from_rgb8(0xe5, 0x48, 0x4d)
        }));
        style.text_color = Some(Color::WHITE);
        style
    }
    theme::Button::Custom {
        active: Box::new(|_, _| style(false, true)),
        hovered: Box::new(|_, _| style(true, true)),
        pressed: Box::new(|_, _| style(true, true)),
        disabled: Box::new(|_| style(false, false)),
    }
}

pub fn sheet_note(error: bool) -> theme::Text {
    fn muted(theme: &Theme) -> cosmic::iced::widget::text::Style {
        cosmic::iced::widget::text::Style {
            color: Some(hairline(theme, 0.55)),
        }
    }
    if error {
        theme::Text::Color(Color::from_rgb8(0xe5, 0x48, 0x4d))
    } else {
        theme::Text::Custom(muted)
    }
}
