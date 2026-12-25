use crate::widget::{icons, text};
use cosmic::cosmic_theme::palette::Srgba;
use cosmic::iced::Color;
use cosmic::iced::core::{Alignment, Length};
use cosmic::widget::{self, button, column, container, list, row, settings, space};
use cosmic::{Apply, Element};
use std::collections::HashMap;
use yuos_settings_page::Section;

use super::{ContextView, Message, Page};

/// Corners of a preview.
const PREVIEW_RADIUS: f32 = 11.0;

/// One side of a small window on a small desktop: its sidebar, its page, or both.
fn preview<'a>(dark: bool, sidebar: bool, page: bool) -> Element<'a, Message> {
    let (wallpaper, window, line) = if dark {
        (
            [Color::from_rgb8(0x1A, 0x27, 0x4A), Color::from_rgb8(0x33, 0x18, 0x33)],
            Color::from_rgb8(0x1D, 0x1D, 0x20),
            Color::from_rgba(1.0, 1.0, 1.0, 0.2),
        )
    } else {
        (
            [Color::from_rgb8(0xD3, 0xE1, 0xFF), Color::from_rgb8(0xFB, 0xDF, 0xEA)],
            Color::WHITE,
            Color::from_rgba(0.0, 0.0, 0.0, 0.13),
        )
    };
    let ends = move |radius: f32| {
        let left = if sidebar { radius } else { 0.0 };
        let right = if page { radius } else { 0.0 };
        [left, right, right, left]
    };
    let bar = |width: Length, class| {
        container(space().width(width).height(Length::Fixed(5.0))).class(class)
    };
    let line = |part: u16| {
        row::with_capacity(2)
            .push(bar(Length::FillPortion(part), crate::theme::solid_box(line, 2.5)))
            .push(space().width(Length::FillPortion(10 - part)))
    };

    let entries = sidebar.then(|| {
        column::with_capacity(3)
            .push(bar(Length::Fill, crate::theme::accent_bar(2.5)))
            .push(line(7))
            .push(line(8))
            .spacing(6)
            .padding(9)
            .width(Length::FillPortion(3))
    });
    let settings = page.then(|| {
        column::with_capacity(3)
            .push(line(4))
            .push(
                row::with_capacity(2)
                    .push(line(6).width(Length::Fill))
                    .push(bar(Length::Fixed(11.0), crate::theme::accent_bar(2.5))),
            )
            .push(line(8))
            .spacing(6)
            .padding(9)
            .width(Length::FillPortion(5))
    });
    let window = container(
        row::with_capacity(2)
            .push_maybe(entries)
            .push_maybe(settings),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .class(crate::theme::solid_box_radii(window.into(), ends(6.0)));

    container(window)
        .width(Length::Fill)
        .height(Length::Fixed(92.0))
        .padding([
            16,
            if page { 18 } else { 0 },
            16,
            if sidebar { 18 } else { 0 },
        ])
        .class(crate::theme::solid_box_radii(
            crate::theme::downward(wallpaper[0], wallpaper[1]),
            ends(PREVIEW_RADIUS),
        ))
        .into()
}

fn mode_cards_row<'a>(page: &'a Page) -> Element<'a, Message> {
    let mode = page.theme_manager.mode();
    let chosen = if mode.auto_switch {
        2
    } else {
        usize::from(mode.is_dark)
    };
    let modes = [
        (
            preview(false, true, true),
            fl!("light"),
            Message::ThemePreset { auto: false, dark: false },
        ),
        (
            preview(true, true, true),
            fl!("dark"),
            Message::ThemePreset { auto: false, dark: true },
        ),
        (
            row::with_capacity(2)
                .push(preview(false, true, false))
                .push(preview(true, false, true))
                .into(),
            fl!("auto"),
            Message::ThemePreset { auto: true, dark: mode.is_dark },
        ),
    ];

    let mut previews = row::with_capacity(modes.len()).spacing(18);
    let mut names = row::with_capacity(modes.len()).spacing(18);
    for (place, (preview, name, message)) in modes.into_iter().enumerate() {
        previews = previews.push(
            button::custom(preview)
                .padding(0)
                .width(Length::FillPortion(1))
                .class(crate::theme::preview_button(PREVIEW_RADIUS))
                .on_press(message),
        );
        let name = if place == chosen {
            text::caption_heading(name)
        } else {
            text::caption(name).class(crate::theme::secondary_text())
        };
        names = names.push(
            name.width(Length::FillPortion(1))
                .align_x(Alignment::Center),
        );
    }

    column::with_capacity(2)
        .push(widget::highlight(
            previews,
            Some((chosen as u64, chosen)),
            |theme| crate::theme::chosen_outline(theme, PREVIEW_RADIUS),
        ))
        .push(names)
        .spacing(10)
        .padding([8, 0, 2, 0])
        .into()
}

fn accent_swatches_row<'a>(page: &'a Page) -> Element<'a, Message> {
    let accent = page.theme_manager.accent_palette().as_ref().unwrap();
    let cur_accent = page
        .theme_manager
        .builder()
        .accent
        .map(Srgba::from)
        .unwrap_or_else(|| accent[0]);
    let mut swatches = Vec::with_capacity(accent.len() + 1);

    let matches_color = |a: Srgba, b: Srgba| -> bool {
        (a.red - b.red).abs() < 0.02
            && (a.green - b.green).abs() < 0.02
            && (a.blue - b.blue).abs() < 0.02
    };
    let custom = page.drawer.custom_accent.get_applied_color();
    let chosen = accent
        .iter()
        .position(|&color| matches_color(cur_accent, color))
        .or_else(|| {
            custom
                .is_some_and(|color| Color::from(cur_accent) == color)
                .then_some(accent.len())
        })
        .unwrap_or(0);

    for (idx, &color) in accent.iter().enumerate() {
        swatches.push(crate::widget::swatch(
            color.into(),
            idx == chosen,
            Message::PaletteAccent(color.into()),
        ));
    }

    if let Some(color) = custom {
        swatches.push(crate::widget::swatch(
            color,
            chosen == accent.len(),
            Message::DrawerOpen(ContextView::CustomAccent),
        ));
    } else {
        swatches.push(
            button::custom(
                container(icons::drawing(icons::PLUS, 12).class(crate::theme::row_icon()))
                    .center(Length::Fixed(f32::from(crate::widget::SWATCH))),
            )
            .padding(0)
            .class(crate::theme::custom_swatch_button())
            .on_press(Message::DrawerOpen(ContextView::CustomAccent))
            .into(),
        );
    }

    settings::item::builder(fl!("accent-color"))
        .flex_control(crate::widget::swatches(swatches, Some(chosen)))
        .into()
}

#[allow(clippy::too_many_lines)]
pub fn section() -> Section<crate::pages::Message> {
    let (descriptions, label_keys) = i18n();

    Section::default()
        .title(fl!("mode-and-colors"))
        .descriptions(descriptions)
        .view::<Page>(move |_binder, page, section| {
            let label_keys = label_keys.clone();
            let descriptions = &section.descriptions;
            let theme_manager = &page.theme_manager;

            let mut section = crate::widget::yuos_section()
                .title(&section.title)
                .add(theme_mode(page, section, &label_keys))
                .add(accent_color_palette(page, section, &label_keys))
                .add(application_background(page, section, &label_keys))
                .add(container_background(page, section, &label_keys))
                .add(interface_text(page, section, &label_keys))
                .add(control_tint(page, section, &label_keys))
                .add(
                    settings::item::builder(&descriptions[label_keys["window_hint_toggle"]])
                        .toggler(
                            theme_manager.custom_window_hint().is_none(),
                            Message::UseDefaultWindowHint,
                        ),
                );
            if theme_manager.custom_window_hint().is_some() {
                section = section.add(
                    settings::item::builder(&descriptions[label_keys["window_hint"]]).control(
                        page.drawer
                            .accent_window_hint
                            .picker_button(
                                |_| Message::DrawerOpen(ContextView::AccentWindowHint),
                                Some(24),
                            )
                            .width(Length::Fixed(48.0))
                            .height(Length::Fixed(24.0)),
                    ),
                );
            }
            section
                .apply(Element::from)
                .map(crate::pages::Message::Appearance)
        })
}

fn container_background<'a>(
    page: &Page,
    section: &'a Section<crate::pages::Message>,
    labels: &HashMap<String, usize>,
) -> list::ListButton<'a, Message> {
    let descriptions = &section.descriptions;

    list::button(
        settings::item::builder(&descriptions[labels["container_bg"]])
            .description(&descriptions[labels["container_bg_desc"]])
            .control(
                if page
                    .drawer
                    .container_background
                    .get_applied_color()
                    .is_some()
                {
                    Element::from(
                        page.drawer
                            .container_background
                            .picker_button(
                                |_| Message::DrawerOpen(ContextView::ContainerBackground),
                                Some(24),
                            )
                            .width(Length::Fixed(48.0))
                            .height(Length::Fixed(24.0)),
                    )
                } else {
                    row::with_capacity(2)
                        .push(
                            text::body(&descriptions[labels["auto"]])
                                .class(crate::theme::secondary_text()),
                        )
                        .push(crate::widget::chevron())
                        .align_y(Alignment::Center)
                        .spacing(8)
                        .into()
                },
            ),
    )
    .on_press(Message::DrawerOpen(ContextView::ContainerBackground))
}

fn application_background<'a>(
    page: &Page,
    section: &'a Section<crate::pages::Message>,
    labels: &HashMap<String, usize>,
) -> list::ListButton<'a, Message> {
    let descriptions = &section.descriptions;

    list::button(
        settings::item::builder(&descriptions[labels["app_bg"]]).control(
            page.drawer
                .application_background
                .picker_button(
                    |_| Message::DrawerOpen(ContextView::ApplicationBackground),
                    Some(24),
                )
                .width(Length::Fixed(48.0))
                .height(Length::Fixed(24.0)),
        ),
    )
    .on_press(Message::DrawerOpen(ContextView::ApplicationBackground))
}

fn control_tint<'a>(
    page: &Page,
    section: &'a Section<crate::pages::Message>,
    labels: &HashMap<String, usize>,
) -> list::ListButton<'a, Message> {
    let descriptions = &section.descriptions;

    list::button(
        settings::item::builder(&descriptions[labels["control_tint"]])
            .description(&descriptions[labels["control_tint_desc"]])
            .control(
                page.drawer
                    .control_component
                    .picker_button(
                        |_| Message::DrawerOpen(ContextView::ControlComponent),
                        Some(24),
                    )
                    .width(Length::Fixed(48.0))
                    .height(Length::Fixed(24.0)),
            ),
    )
    .on_press(Message::DrawerOpen(ContextView::ControlComponent))
}

fn interface_text<'a>(
    page: &Page,
    section: &'a Section<crate::pages::Message>,
    labels: &HashMap<String, usize>,
) -> list::ListButton<'a, Message> {
    let descriptions = &section.descriptions;

    list::button(
        settings::item::builder(&descriptions[labels["text_tint"]])
            .description(&descriptions[labels["text_tint_desc"]])
            .control(
                page.drawer
                    .interface_text
                    .picker_button(
                        |_| Message::DrawerOpen(ContextView::InterfaceText),
                        Some(24),
                    )
                    .width(Length::Fixed(48.0))
                    .height(Length::Fixed(24.0)),
            ),
    )
    .on_press(Message::DrawerOpen(ContextView::InterfaceText))
}
fn accent_color_palette<'a>(
    page: &'a Page,
    _section: &'a Section<crate::pages::Message>,
    _labels: &HashMap<String, usize>,
) -> impl Into<Element<'a, Message>> {
    accent_swatches_row(page)
}

fn theme_mode<'a>(
    page: &'a Page,
    _section: &'a Section<crate::pages::Message>,
    _labels: &HashMap<String, usize>,
) -> impl Into<Element<'a, Message>> {
    mode_cards_row(page)
}

#[inline]
fn i18n() -> (slab::Slab<String>, HashMap<String, usize>) {
    let mut descriptions = slab::Slab::new();
    let keys: HashMap<String, usize> = HashMap::from([
        ("auto".into(), descriptions.insert(fl!("auto"))),
        (
            "accent_color".into(),
            descriptions.insert(fl!("accent-color")),
        ),
        ("app_bg".into(), descriptions.insert(fl!("app-background"))),
        (
            "container_bg".into(),
            descriptions.insert(fl!("container-background")),
        ),
        (
            "container_bg_desc".into(),
            descriptions.insert(fl!("container-background", "desc")),
        ),
        ("text_tint".into(), descriptions.insert(fl!("text-tint"))),
        (
            "text_tint_desc".into(),
            descriptions.insert(fl!("text-tint", "desc")),
        ),
        (
            "control_tint".into(),
            descriptions.insert(fl!("control-tint")),
        ),
        (
            "control_tint_desc".into(),
            descriptions.insert(fl!("control-tint", "desc")),
        ),
        (
            "window_hint_toggle".into(),
            descriptions.insert(fl!("window-hint-accent-toggle")),
        ),
        (
            "window_hint".into(),
            descriptions.insert(fl!("window-hint-accent")),
        ),
        ("dark".into(), descriptions.insert(fl!("dark"))),
        ("light".into(), descriptions.insert(fl!("light"))),
    ]);

    (descriptions, keys)
}
