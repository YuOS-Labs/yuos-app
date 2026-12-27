// SPDX-License-Identifier: GPL-3.0-only

//! Colors and styles: a quiet tinted ground with one raised sheet of content.

use cosmic::iced::widget::{rule, svg, text as iced_text, text_editor};
use cosmic::iced::{Background, Border, Color, Shadow, Vector};
use cosmic::widget::{button, container, text_input};
use cosmic::{Element, Theme, theme};

pub const ACCENT: Color = Color::from_rgb8(0x0a, 0x84, 0xff);
const ACCENT_HOVER: Color = Color::from_rgb8(0x00, 0x73, 0xe6);
const STAR: Color = Color::from_rgb8(0xf5, 0xa5, 0x24);
const DANGER: Color = Color::from_rgb8(0xe5, 0x48, 0x4d);

fn dark(theme: &Theme) -> bool {
    theme.cosmic().is_dark
}

fn pick(theme: &Theme, light: u32, dark_value: u32) -> Color {
    let rgb = if dark(theme) { dark_value } else { light };
    Color::from_rgb8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

pub fn ink(theme: &Theme) -> Color {
    pick(theme, 0x18181b, 0xf4f4f5)
}

pub fn secondary(theme: &Theme) -> Color {
    pick(theme, 0x71717a, 0xa1a1aa)
}

fn tertiary(theme: &Theme) -> Color {
    pick(theme, 0xa1a1aa, 0x71717a)
}

fn sheet_color(theme: &Theme) -> Color {
    pick(theme, 0xffffff, 0x1f1f22)
}

fn wash(theme: &Theme, alpha: f32) -> Color {
    if dark(theme) {
        Color::from_rgba(1.0, 1.0, 1.0, alpha * 1.5)
    } else {
        Color::from_rgba8(0x18, 0x18, 0x1b, alpha)
    }
}

fn surface(background: Color, text: Color, radius: f32) -> container::Style {
    container::Style {
        icon_color: Some(text),
        text_color: Some(text),
        background: Some(Background::Color(background)),
        border: Border {
            radius: radius.into(),
            ..Default::default()
        },
        snap: true,
        ..Default::default()
    }
}

fn floating(theme: &Theme, radius: f32, blur: f32) -> container::Style {
    let mut style = surface(sheet_color(theme), ink(theme), radius);
    style.border.width = 1.0;
    style.border.color = wash(theme, 0.08);
    style.shadow = Shadow {
        color: Color::from_rgba(0.0, 0.0, 0.0, if dark(theme) { 0.5 } else { 0.12 }),
        offset: Vector::new(0.0, blur / 5.0),
        blur_radius: blur,
    };
    style
}

pub fn ground(theme: &Theme) -> container::Style {
    surface(pick(theme, 0xf4f4f5, 0x161618), ink(theme), 0.0)
}

pub fn sheet(theme: &Theme) -> container::Style {
    let mut style = surface(sheet_color(theme), ink(theme), 12.0);
    style.border.width = 1.0;
    style.border.color = wash(theme, 0.07);
    style
}

pub fn dialog(theme: &Theme) -> container::Style {
    floating(theme, 16.0, 48.0)
}

pub fn menu(theme: &Theme) -> container::Style {
    floating(theme, 12.0, 24.0)
}

pub fn backdrop(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.28))),
        ..Default::default()
    }
}

pub fn toast(theme: &Theme) -> container::Style {
    let mut style = floating(theme, 12.0, 24.0);
    style.background = Some(Background::Color(pick(theme, 0x27272a, 0x3f3f46)));
    style.text_color = Some(Color::WHITE);
    style.icon_color = Some(Color::WHITE);
    style
}

/// White sheet for messages whose colors only work on white.
pub fn paper(_theme: &Theme) -> container::Style {
    surface(Color::WHITE, Color::BLACK, 12.0)
}

/// Tinted block for fields that belong together.
pub fn group(theme: &Theme) -> container::Style {
    surface(wash(theme, 0.045), ink(theme), 12.0)
}

pub fn assistant(theme: &Theme) -> container::Style {
    surface(
        Color {
            a: if dark(theme) { 0.16 } else { 0.07 },
            ..ACCENT
        },
        ink(theme),
        12.0,
    )
}

/// The field in which the owner writes to Yu.
pub fn ask(theme: &Theme) -> container::Style {
    floating(theme, 22.0, 14.0)
}

/// What the owner said to Yu.
pub fn said(theme: &Theme) -> container::Style {
    surface(wash(theme, 0.06), ink(theme), 16.0)
}

pub fn tag(theme: &Theme) -> container::Style {
    surface(wash(theme, 0.07), ink(theme), 6.0)
}

pub fn tag_round(theme: &Theme) -> container::Style {
    surface(wash(theme, 0.07), ink(theme), 999.0)
}

pub fn quote_bar(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(secondary(theme).scale_alpha(0.35))),
        ..container::Style::default()
    }
}

pub fn unread_dot(_theme: &Theme) -> container::Style {
    surface(ACCENT, ACCENT, 999.0)
}

pub fn all_accounts(_theme: &Theme) -> container::Style {
    surface(Color { a: 0.14, ..ACCENT }, ACCENT, 999.0)
}

/// Takes the avatar's place on a picked message.
pub fn picked(_theme: &Theme) -> container::Style {
    surface(ACCENT, Color::WHITE, 999.0)
}

/// Stable pastel for one correspondent.
pub fn avatar(key: &str) -> theme::Container<'static> {
    const LIGHT: [(u32, u32); 8] = [
        (0xffe4e6, 0xbe123c),
        (0xffedd5, 0xc2410c),
        (0xfef3c7, 0xb45309),
        (0xd1fae5, 0x047857),
        (0xccfbf1, 0x0f766e),
        (0xe0f2fe, 0x0369a1),
        (0xe0e7ff, 0x4338ca),
        (0xede9fe, 0x6d28d9),
    ];
    const DARK: [u32; 8] = [
        0xfda4af, 0xfdba74, 0xfcd34d, 0x6ee7b7, 0x5eead4, 0x7dd3fc, 0xa5b4fc, 0xc4b5fd,
    ];
    let index = key.bytes().fold(0x811c_9dc5u32, |hash, byte| {
        (hash ^ u32::from(byte.to_ascii_lowercase())).wrapping_mul(0x0100_0193)
    });
    let index = (index ^ (index >> 15)) as usize % LIGHT.len();
    theme::Container::custom(move |theme| {
        let (background, foreground) = LIGHT[index];
        let foreground = pick(theme, foreground, DARK[index]);
        let background = if dark(theme) {
            Color {
                a: 0.2,
                ..foreground
            }
        } else {
            pick(theme, background, background)
        };
        surface(background, foreground, 999.0)
    })
}

/// File tile tinted by document kind.
pub fn file_tile(extension: &str) -> theme::Container<'static> {
    let color = match extension {
        "pdf" => 0xe5484d,
        "doc" | "docx" | "txt" | "md" | "rtf" => 0x3b82f6,
        "xls" | "xlsx" | "csv" => 0x16a34a,
        "ppt" | "pptx" | "key" => 0xea7317,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "heic" => 0x8b5cf6,
        _ => 0x71717a,
    };
    theme::Container::custom(move |theme| surface(pick(theme, color, color), Color::WHITE, 8.0))
}

pub fn hairline<'a, M: 'a>() -> Element<'a, M> {
    rule::horizontal(1).class(rule_class()).into()
}

pub fn v_hairline<'a, M: 'a>() -> Element<'a, M> {
    rule::vertical(1).class(rule_class()).into()
}

fn rule_class() -> theme::Rule {
    theme::Rule::Custom(Box::new(|theme| rule::Style {
        color: wash(theme, 0.08),
        radius: 0.0.into(),
        fill_mode: rule::FillMode::Full,
        snap: true,
    }))
}

pub fn muted() -> theme::Text {
    theme::Text::Custom(|theme| iced_text::Style {
        color: Some(secondary(theme)),
    })
}

pub fn danger() -> theme::Text {
    theme::Text::Custom(|_| iced_text::Style {
        color: Some(DANGER),
    })
}

fn tint(color: fn(&Theme) -> Color) -> theme::Svg {
    theme::Svg::Custom(std::rc::Rc::new(move |theme| svg::Style {
        color: Some(color(theme)),
    }))
}

pub fn muted_icon() -> theme::Svg {
    tint(secondary)
}

pub fn faint_icon() -> theme::Svg {
    tint(tertiary)
}

pub fn accent_icon() -> theme::Svg {
    tint(|_| ACCENT)
}

pub fn danger_icon() -> theme::Svg {
    tint(|_| DANGER)
}

pub fn star_icon() -> theme::Svg {
    tint(|_| STAR)
}

fn button_class(style: impl Fn(&Theme, bool) -> button::Style + Clone + 'static) -> theme::Button {
    let (active, hovered, pressed, disabled) = (style.clone(), style.clone(), style.clone(), style);
    theme::Button::Custom {
        active: Box::new(move |_, theme| active(theme, false)),
        hovered: Box::new(move |_, theme| hovered(theme, true)),
        pressed: Box::new(move |_, theme| pressed(theme, true)),
        disabled: Box::new(move |theme| {
            let mut style = disabled(theme, false);
            style.text_color = style.text_color.map(|color| Color { a: 0.55, ..color });
            style.icon_color = style.icon_color.map(|color| Color { a: 0.45, ..color });
            style
        }),
    }
}

fn filled(background: Option<Color>, text: Color, radius: f32) -> button::Style {
    let mut style = button::Style::new();
    style.border_radius = radius.into();
    style.background = background.map(Background::Color);
    style.text_color = Some(text);
    style.icon_color = Some(text);
    style
}

/// Borderless button that only shows itself under the pointer.
pub fn ghost(active: bool) -> theme::Button {
    button_class(move |theme, hovered| {
        let background = (active || hovered).then(|| wash(theme, 0.06));
        let color = if active { ink(theme) } else { secondary(theme) };
        filled(background, color, 8.0)
    })
}

pub fn window_close() -> theme::Button {
    button_class(|theme, hovered| {
        if hovered {
            filled(Some(DANGER), Color::WHITE, 8.0)
        } else {
            filled(None, secondary(theme), 8.0)
        }
    })
}

/// Row in a list, menu, or sidebar.
pub fn item(selected: bool) -> theme::Button {
    button_class(move |theme, hovered| {
        let background = if selected {
            Some(wash(theme, 0.07))
        } else {
            hovered.then(|| wash(theme, 0.035))
        };
        filled(background, ink(theme), 9.0)
    })
}

pub fn tile() -> theme::Button {
    button_class(|theme, hovered| {
        filled(
            Some(wash(theme, if hovered { 0.08 } else { 0.04 })),
            ink(theme),
            14.0,
        )
    })
}

pub fn segment(selected: bool) -> theme::Button {
    button_class(move |theme, hovered| {
        if selected {
            let mut style = filled(Some(pick(theme, 0xffffff, 0x4a4a50)), ink(theme), 6.0);
            style.border_width = 1.0;
            style.border_color = wash(theme, 0.08);
            style
        } else {
            let color = if hovered {
                ink(theme)
            } else {
                secondary(theme)
            };
            filled(None, color, 6.0)
        }
    })
}

pub fn segment_track(theme: &Theme) -> container::Style {
    surface(wash(theme, 0.05), ink(theme), 8.0)
}

pub fn primary(radius: f32) -> theme::Button {
    button_class(move |_, hovered| {
        filled(
            Some(if hovered { ACCENT_HOVER } else { ACCENT }),
            Color::WHITE,
            radius,
        )
    })
}

pub fn soft() -> theme::Button {
    button_class(|theme, hovered| {
        filled(
            Some(wash(theme, if hovered { 0.09 } else { 0.05 })),
            ink(theme),
            999.0,
        )
    })
}

/// A day in a calendar.
pub fn round(marked: bool) -> theme::Button {
    button_class(move |theme, hovered| {
        let shade = match (marked, hovered) {
            (_, true) => Some(0.09),
            (true, _) => Some(0.05),
            _ => None,
        };
        filled(shade.map(|shade| wash(theme, shade)), ink(theme), 999.0)
    })
}

/// Text field that leaves its shape to the surrounding layout.
pub fn bare_input() -> theme::TextInput {
    fn appearance(theme: &Theme) -> text_input::Appearance {
        text_input::Appearance {
            background: Color::TRANSPARENT.into(),
            border_radius: 0.0.into(),
            border_offset: None,
            border_width: 0.0,
            border_color: Color::TRANSPARENT,
            label_color: secondary(theme),
            placeholder_color: tertiary(theme),
            selected_text_color: ink(theme),
            icon_color: Some(secondary(theme)),
            text_color: Some(ink(theme)),
            selected_fill: Color { a: 0.28, ..ACCENT },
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

pub fn bare_editor(theme: &Theme, _status: text_editor::Status) -> text_editor::Style {
    text_editor::Style {
        background: Color::TRANSPARENT.into(),
        border: Border::default(),
        placeholder: tertiary(theme),
        value: ink(theme),
        selection: Color { a: 0.28, ..ACCENT },
    }
}
