// SPDX-License-Identifier: GPL-3.0-only

//! The drawings of Settings, all from Lucide. Pages have theirs in the sidebar and nowhere else.

use cosmic::Element;
use cosmic::iced::Length;
use cosmic::widget::{container, icon};

use crate::theme::Tint;

macro_rules! lucide {
    ($name:literal) => {
        include_bytes!(concat!("../../res/icons/", $name, ".svg")).as_slice()
    };
}

pub const BACK: &[u8] = lucide!("chevron-left");
pub const CHEVRON: &[u8] = lucide!("chevron-right");
pub const CHECK: &[u8] = lucide!("check");
pub const CLOSE: &[u8] = lucide!("x");
pub const COPY: &[u8] = lucide!("copy");
pub const DOWN: &[u8] = lucide!("chevron-down");
pub const EDIT: &[u8] = lucide!("pencil");
pub const GRIP: &[u8] = lucide!("grip-vertical");
pub const HIDE: &[u8] = lucide!("eye-off");
pub const LOCK: &[u8] = lucide!("lock");
pub const MAXIMIZE: &[u8] = lucide!("square");
pub const MICROPHONE: &[u8] = lucide!("mic");
pub const MICROPHONE_OFF: &[u8] = lucide!("mic-off");
pub const MINIMIZE: &[u8] = lucide!("minus");
pub const MOON: &[u8] = lucide!("moon");
pub const MORE: &[u8] = lucide!("ellipsis-vertical");
pub const PICTURE: &[u8] = lucide!("image-plus");
pub const PLUS: &[u8] = lucide!("plus");
pub const REMOVE: &[u8] = lucide!("trash");
pub const SEARCH: &[u8] = lucide!("search");
pub const SHOW: &[u8] = lucide!("eye");
pub const SUN: &[u8] = lucide!("sun");
pub const UP: &[u8] = lucide!("chevron-up");
pub const VOLUME: &[u8] = lucide!("volume-2");
pub const VOLUME_OFF: &[u8] = lucide!("volume-off");

#[must_use]
pub fn handle(svg: &'static [u8]) -> icon::Handle {
    icon::from_svg_bytes(svg).symbolic(true)
}

/// A drawing in the colour of the text around it.
#[must_use]
pub fn drawing(svg: &'static [u8], size: u16) -> icon::Icon {
    handle(svg).icon().size(size)
}

/// How strong a wireless signal is, of 100.
pub fn signal<'a, Message: 'a>(strength: u8, size: u16, in_use: bool) -> Element<'a, Message> {
    let arcs = match strength {
        0..25 => lucide!("wifi-zero"),
        25..50 => lucide!("wifi-low"),
        50..75 => lucide!("wifi-high"),
        _ => lucide!("wifi"),
    };
    cosmic::iced::widget::stack![
        drawing(lucide!("wifi"), size).class(crate::theme::faint_icon()),
        drawing(arcs, size).class(if in_use {
            crate::theme::accent_icon()
        } else {
            crate::theme::row_icon()
        }),
    ]
    .into()
}

/// The tile of a page in the sidebar: its drawing on a colour of its own.
pub fn page_tile<'a, Message: 'a>(id: &str, size: f32) -> Option<Element<'a, Message>> {
    let (svg, tint) = match id {
        "wifi" => (lucide!("wifi"), Tint::Blue),
        "bluetooth" => (lucide!("bluetooth"), Tint::Blue),
        "network-and-wireless" => (lucide!("globe"), Tint::Sky),
        "power" => (lucide!("battery-charging"), Tint::Green),

        "general" => (lucide!("settings"), Tint::Slate),
        "accessibility" => (lucide!("accessibility"), Tint::Blue),
        "appearance" => (lucide!("sun-moon"), Tint::Ink),
        "desktop" => (lucide!("app-window"), Tint::Indigo),
        "display" => (lucide!("monitor"), Tint::Sky),
        "wallpaper" => (lucide!("image"), Tint::Teal),

        "agent" => return Some(yuos_tile(size)),

        "notifications" => (lucide!("bell"), Tint::Red),
        "sound" => (VOLUME, Tint::Pink),

        "lock-screen" => (LOCK, Tint::Ink),
        "privacy" => (lucide!("hand"), Tint::Blue),
        "users" => (lucide!("users"), Tint::Sky),
        "passwords" => (lucide!("key-round"), Tint::Amber),

        "online-accounts" => (lucide!("at-sign"), Tint::Indigo),
        "applications" => (lucide!("layout-grid"), Tint::Violet),

        "keyboard" => (lucide!("keyboard"), Tint::Slate),
        "mouse" => (lucide!("mouse"), Tint::Slate),
        "touchpad" => (lucide!("touchpad"), Tint::Slate),
        "printers" => (lucide!("printer"), Tint::Slate),
        _ => return None,
    };
    Some(on_tile(
        drawing(svg, 2 * (size * 0.31).round() as u16).into(),
        tint,
        size,
    ))
}

/// The Yu OS mark on its tile.
pub fn yuos_tile<'a, Message: 'a>(size: f32) -> Element<'a, Message> {
    let mark = cosmic::widget::svg(cosmic::widget::svg::Handle::from_memory(
        include_bytes!("../../res/yuos-symbol-dark.svg").as_slice(),
    ))
    .width(Length::Fixed(size * 0.6))
    .height(Length::Fixed(size * 0.6));
    on_tile(mark.into(), Tint::Ink, size)
}

/// `content` on a coloured ground.
fn on_tile<'a, Message: 'a>(
    content: Element<'a, Message>,
    tint: Tint,
    size: f32,
) -> Element<'a, Message> {
    container(content)
        .center(Length::Fixed(size))
        .class(crate::theme::tinted_tile(tint, size * 0.29))
        .into()
}
