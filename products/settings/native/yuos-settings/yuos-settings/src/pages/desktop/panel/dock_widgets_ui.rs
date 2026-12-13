// SPDX-License-Identifier: GPL-3.0-only

use cosmic::{
    Apply, Element, Theme,
    iced::{Alignment, Background, Border, Color, Length},
    theme,
    widget::{self, button, column, container, row, settings, space},
};
use yuos_settings_page::Section;

use crate::display_settings::PanelSettings;
use crate::widget::{segmented_control, text};

use super::{Message, Page, inner};

fn tile_svg(id: &str, bar: &PanelSettings, scale: f32, show_remove_badge: bool) -> Element<'static, inner::Message> {
    let light = bar.appearance != "dark";
    let (base_w, base_h): (f32, f32) = match id {
        "weather" => (86.0, 38.0),
        "cpu_sparkline" => (104.0, 38.0),
        "net_sparkline" => (112.0, 38.0),
        "dot_progress" => (100.0, 38.0),
        "now_playing" => (154.0, 38.0),
        "pomodoro" => (98.0, 38.0),
        "quick_actions" => (68.0, 38.0),
        _ => (86.0, 38.0),
    };

    let tile_fill = if light { "rgba(255,255,255,0.88)" } else { "rgba(255,255,255,0.09)" };
    let tile_stroke = if light { "rgba(0,0,0,0.10)" } else { "rgba(255,255,255,0.16)" };
    let ink = if light { "#1d1d1f" } else { "#f5f5f7" };
    let dim = if light { "#6e6e73" } else { "#98989d" };
    let subtle = if light { "rgba(0,0,0,0.08)" } else { "rgba(255,255,255,0.14)" };

    let body = match id {
        "weather" => {
            let sun = if light { "#ea8800" } else { "#fbbf24" };
            let temp = if bar.dock_weather_unit == "f" { "70°F" } else { "21°C" };
            format!(
                r#"<g transform="translate(13,11)">
                    <circle cx="8" cy="8" r="3.4" fill="{sun}" fill-opacity="0.25" stroke="{sun}" stroke-width="1.5"/>
                    <path d="M8 1.2V2.8 M8 13.2V14.8 M1.2 8H2.8 M13.2 8H14.8 M3.2 3.2L4.3 4.3 M11.7 11.7L12.8 12.8 M12.8 3.2L11.7 4.3 M4.3 11.7L3.2 12.8" stroke="{sun}" stroke-width="1.4" stroke-linecap="round"/>
                </g>
                <text x="35" y="23.5" fill="{ink}" font-family="sans-serif" font-size="12.5" font-weight="700">{temp}</text>"#
            )
        }
        "cpu_sparkline" => {
            let is_ram = bar.dock_sys_metric == "ram";
            let label = if is_ram { "RAM" } else { "CPU" };
            let pct = if is_ram { "42%" } else { "18%" };
            let line = if is_ram {
                if light { "#0284c7" } else { "#38bdf8" }
            } else if light {
                "#059669"
            } else {
                "#34d399"
            };
            format!(
                r#"<defs>
                    <linearGradient id="cg" x1="0" y1="16" x2="0" y2="37" gradientUnits="userSpaceOnUse">
                        <stop offset="0%" stop-color="{line}" stop-opacity="0.34"/>
                        <stop offset="100%" stop-color="{line}" stop-opacity="0.0"/>
                    </linearGradient>
                    <clipPath id="cc"><rect x="1" y="1" width="102" height="36" rx="9.5"/></clipPath>
                </defs>
                <g clip-path="url(#cc)">
                    <path d="M1 31 Q18 26 32 29 T64 20 T103 23 L103 37 L1 37 Z" fill="url(#cg)"/>
                    <path d="M1 31 Q18 26 32 29 T64 20 T103 23" fill="none" stroke="{line}" stroke-width="1.6" stroke-linecap="round"/>
                </g>
                <text x="8" y="13.5" fill="{dim}" font-family="sans-serif" font-size="9.2" font-weight="600">{label}</text>
                <text x="96" y="13.5" text-anchor="end" fill="{ink}" font-family="sans-serif" font-size="9.8" font-weight="700">{pct}</text>"#
            )
        }
        "net_sparkline" => {
            let dl = if light { "#0284c7" } else { "#38bdf8" };
            let ul = if light { "#4f46e5" } else { "#818cf8" };
            format!(
                r#"<defs>
                    <linearGradient id="ng" x1="0" y1="17" x2="0" y2="37" gradientUnits="userSpaceOnUse">
                        <stop offset="0%" stop-color="{dl}" stop-opacity="0.32"/>
                        <stop offset="100%" stop-color="{dl}" stop-opacity="0.0"/>
                    </linearGradient>
                    <clipPath id="nc"><rect x="1" y="1" width="110" height="36" rx="9.5"/></clipPath>
                </defs>
                <g clip-path="url(#nc)">
                    <path d="M1 32 Q26 21 54 26 T111 19 L111 37 L1 37 Z" fill="url(#ng)"/>
                    <path d="M1 34 Q32 29 66 31 T111 27" fill="none" stroke="{ul}" stroke-width="1.3" stroke-linecap="round"/>
                    <path d="M1 32 Q26 21 54 26 T111 19" fill="none" stroke="{dl}" stroke-width="1.6" stroke-linecap="round"/>
                </g>
                <text x="7" y="13.5" fill="{dl}" font-family="sans-serif" font-size="9.2" font-weight="700">↓4.2M</text>
                <text x="105" y="13.5" text-anchor="end" fill="{ul}" font-family="sans-serif" font-size="9.2" font-weight="600">↑820K</text>"#
            )
        }
        "dot_progress" => {
            let mut dots = String::new();
            for r in 0..2 {
                for c in 0..12 {
                    let idx = r * 12 + c;
                    let cx = 13.5 + (c as f32) * 6.6;
                    let cy = 10.0 + (r as f32) * 6.6;
                    let op = if idx < 18 { "0.90" } else { "0.20" };
                    dots.push_str(&format!(
                        r#"<circle cx="{cx:.1}" cy="{cy:.1}" r="1.8" fill="{ink}" fill-opacity="{op}"/>"#
                    ));
                }
            }
            let tag = match bar.dock_progress_mode.as_str() {
                "month" => "DEC",
                "day" => "DAY",
                _ => "2026",
            };
            format!(
                r#"{dots}
                <text x="9" y="32.5" fill="{dim}" font-family="sans-serif" font-size="8.8" font-weight="600">{tag}</text>
                <text x="91" y="32.5" text-anchor="end" fill="{ink}" font-family="sans-serif" font-size="8.8" font-weight="700">75%</text>"#
            )
        }
        "now_playing" => {
            format!(
                r##"<defs>
                    <clipPath id="mc"><rect x="1" y="1" width="152" height="36" rx="9.5"/></clipPath>
                </defs>
                <g clip-path="url(#mc)">
                    <rect x="6" y="6" width="26" height="26" rx="6" fill="#005CFE" fill-opacity="0.22"/>
                    <path d="M16.5 23.5V14.2L23 12.8V21.8" fill="none" stroke="#005CFE" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>
                    <circle cx="15" cy="23.5" r="1.8" fill="#005CFE"/>
                    <circle cx="21.5" cy="21.8" r="1.8" fill="#005CFE"/>
                    <text x="38" y="17.5" fill="{ink}" font-family="sans-serif" font-size="9.8" font-weight="700">Starlight</text>
                    <text x="38" y="28" fill="{dim}" font-family="sans-serif" font-size="8.2">Now Playing</text>
                    <path d="M108 15.5L103.5 19L108 22.5Z M102.2 15.8V22.2" fill="{dim}" stroke="{dim}" stroke-width="0.9" stroke-linecap="round"/>
                    <circle cx="122" cy="19" r="9.5" fill="{subtle}"/>
                    <path d="M120 15.2L126 19L120 22.8Z" fill="{ink}"/>
                    <path d="M136 15.5L140.5 19L136 22.5Z M141.8 15.8V22.2" fill="{dim}" stroke="{dim}" stroke-width="0.9" stroke-linecap="round"/>
                    <rect x="1" y="35" width="92" height="2" fill="#005CFE"/>
                </g>"##
            )
        }
        "pomodoro" => {
            let mins = bar.dock_pomodoro_minutes.clamp(1, 180);
            format!(
                r##"<text x="12" y="23.5" fill="{ink}" font-family="sans-serif" font-size="12.5" font-weight="700">{mins:02}:00</text>
                <circle cx="76" cy="19" r="10" fill="#005CFE"/>
                <path d="M74.2 15.2L80.2 19L74.2 22.8Z" fill="#ffffff"/>"##
            )
        }
        _ => {
            format!(
                r#"<g transform="translate(15,12)" fill="none" stroke="{ink}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
                    <path d="M3.8 1.5V10.2H12.5 M1.5 3.8H9.8V12.5"/>
                </g>
                <g transform="translate(39,12)" fill="none" stroke="{ink}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
                    <rect x="2.8" y="6.2" width="8.4" height="6.2" rx="1.4"/>
                    <path d="M4.6 6.2V4.2A2.4 2.4 0 0 1 9.4 4.2V6.2"/>
                </g>"#
            )
        }
    };

    let badge = if show_remove_badge {
        let bx = base_w - 7.5;
        format!(
            r##"<circle cx="{bx:.1}" cy="7.5" r="6.5" fill="#ff3b30" stroke="rgba(255,255,255,0.65)" stroke-width="1"/>
            <rect x="{:.1}" y="6.7" width="6.4" height="1.6" rx="0.8" fill="#ffffff"/>"##,
            bx - 3.2
        )
    } else {
        String::new()
    };

    let svg_markup = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{base_w}" height="{base_h}" viewBox="0 0 {base_w} {base_h}">
            <rect x="0.75" y="0.75" width="{:.2}" height="{:.2}" rx="10" fill="{tile_fill}" stroke="{tile_stroke}" stroke-width="1"/>
            {body}
            {badge}
        </svg>"#,
        base_w - 1.5,
        base_h - 1.5
    );

    cosmic::widget::svg(cosmic::widget::svg::Handle::from_memory(svg_markup.into_bytes()))
        .width(Length::Fixed((base_w * scale).round()))
        .height(Length::Fixed((base_h * scale).round()))
        .into()
}

fn dock_capsule_style(light_bar: bool) -> theme::Container<'static> {
    theme::Container::custom(move |_theme| cosmic::widget::container::Style {
        background: Some(Background::Color(if light_bar {
            Color::from_rgb8(0xEC, 0xEE, 0xF3)
        } else {
            Color::from_rgb8(0x16, 0x18, 0x1E)
        })),
        border: Border {
            color: if light_bar {
                Color::from_rgba(0.0, 0.0, 0.0, 0.09)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.14)
            },
            radius: 16.0.into(),
            width: 1.0,
        },
        ..Default::default()
    })
}

fn preview_well_style(light_bar: bool) -> theme::Container<'static> {
    theme::Container::custom(move |_theme| cosmic::widget::container::Style {
        background: Some(Background::Color(if light_bar {
            Color::from_rgb8(0xEC, 0xEE, 0xF3)
        } else {
            Color::from_rgb8(0x18, 0x1A, 0x20)
        })),
        border: Border {
            color: if light_bar {
                Color::from_rgba(0.0, 0.0, 0.0, 0.06)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.09)
            },
            radius: 10.0.into(),
            width: 1.0,
        },
        ..Default::default()
    })
}

fn studio_card_style(added: bool) -> theme::Container<'static> {
    theme::Container::custom(move |theme: &Theme| {
        let dark = theme.cosmic().is_dark;
        let accent: Color = theme.cosmic().accent.base.into();
        cosmic::widget::container::Style {
            background: Some(Background::Color(if dark {
                if added {
                    Color::from_rgb8(0x2C, 0x2E, 0x34)
                } else {
                    Color::from_rgb8(0x26, 0x27, 0x2B)
                }
            } else if added {
                Color::from_rgb8(0xF3, 0xF6, 0xFC)
            } else {
                Color::from_rgb8(0xF7, 0xF7, 0xF9)
            })),
            border: Border {
                color: if added {
                    Color { a: 0.42, ..accent }
                } else if dark {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.08)
                } else {
                    Color::from_rgba(0.0, 0.0, 0.0, 0.06)
                },
                radius: 12.0.into(),
                width: 1.0,
            },
            ..Default::default()
        }
    })
}

fn transparent_tile_button() -> theme::Button {
    let style = |_focused: bool, _theme: &Theme, hovered: bool| cosmic::widget::button::Style {
        background: Some(Background::Color(if hovered {
            Color::from_rgba(1.0, 1.0, 1.0, 0.06)
        } else {
            Color::TRANSPARENT
        })),
        border_radius: 9.0.into(),
        border_width: 0.0,
        border_color: Color::TRANSPARENT,
        outline_width: 0.0,
        text_color: None,
        icon_color: None,
        ..Default::default()
    };
    theme::Button::Custom {
        active: Box::new(move |f, t| style(f, t, false)),
        hovered: Box::new(move |f, t| style(f, t, true)),
        pressed: Box::new(move |f, t| style(f, t, true)),
        disabled: Box::new(move |t| style(false, t, false)),
    }
}

pub(super) fn section() -> Section<crate::pages::Message> {
    crate::slab!(descriptions {
        enable = fl!("panel-dock-widgets", "enable");
        weather = fl!("panel-dock-widgets", "weather");
        cpu = fl!("panel-dock-widgets", "cpu");
        network = fl!("panel-dock-widgets", "network");
        progress = fl!("panel-dock-widgets", "progress");
        now_playing = fl!("panel-dock-widgets", "now-playing");
        pomodoro = fl!("panel-dock-widgets", "pomodoro");
        quick_actions = fl!("panel-dock-widgets", "quick-actions");
        add_label = fl!("panel-dock-widgets", "add");
        remove_label = fl!("panel-dock-widgets", "remove");
        auto_loc_label = fl!("panel-dock-widgets", "auto-location");
        ram_label = fl!("panel-dock-widgets", "ram");
        year_label = fl!("panel-dock-widgets", "year");
        month_label = fl!("panel-dock-widgets", "month");
        day_label = fl!("panel-dock-widgets", "day");
    });

    Section::default()
        .title(fl!("panel-dock-widgets"))
        .descriptions(descriptions)
        .view::<Page>(move |_binder, page, section| {
            let d = &section.descriptions;
            let bar = &page.bar;
            let top_toggle = crate::widget::yuos_section()
                .title(&section.title)
                .add(
                    settings::item::builder(&d[enable])
                        .toggler(bar.dock_widgets, inner::Message::DockWidgets),
                );

            if !bar.dock_widgets {
                return Element::from(top_toggle)
                    .map(|m| crate::pages::Message::Panel(Message(m)));
            }

            let light_bar = bar.appearance != "dark";

            // 1. Live Dock Capsule Strip Preview (shows active widgets in exact order, click to remove)
            let mut root_col = column::with_capacity(6)
                .spacing(12)
                .width(Length::Fill)
                .push(top_toggle);

            if !bar.dock_widget_items.is_empty() {
                let mut strip_row = row::with_capacity(bar.dock_widget_items.len() + 2)
                    .align_y(Alignment::Center)
                    .spacing(5);

                for item in &bar.dock_widget_items {
                    if let Some(&static_id) = crate::display_settings::ALL_DOCK_WIDGETS
                        .iter()
                        .find(|&&k| k == item.as_str())
                    {
                        strip_row = strip_row.push(
                            button::custom(tile_svg(static_id, bar, 0.76, true))
                                .padding(0)
                                .class(transparent_tile_button())
                                .on_press(inner::Message::ToggleDockWidget(static_id, false)),
                        );
                    }
                }

                let dock_capsule = container(
                    cosmic::iced::widget::scrollable(
                        container(strip_row).padding([8, 12]),
                    )
                    .direction(cosmic::iced::widget::scrollable::Direction::Horizontal(
                        cosmic::iced::widget::scrollable::Scrollbar::new()
                            .width(0)
                            .scroller_width(0),
                    )),
                )
                .width(Length::Fill)
                .center_x(Length::Fill)
                .class(dock_capsule_style(light_bar));

                root_col = root_col.push(dock_capsule);
            }

            // 2. 2-Column Visual Widget Studio Cards (Preview + Add/Remove/Reorder + Inline Modify)
            let specs: [(&'static str, &str); 7] = [
                ("weather", &d[weather]),
                ("cpu_sparkline", &d[cpu]),
                ("net_sparkline", &d[network]),
                ("dot_progress", &d[progress]),
                ("now_playing", &d[now_playing]),
                ("pomodoro", &d[pomodoro]),
                ("quick_actions", &d[quick_actions]),
            ];

            let active_len = bar.dock_widget_items.len();
            let mut grid_col = column::with_capacity(4).spacing(10).width(Length::Fill);

            for pair in specs.chunks(2) {
                let mut pair_row = row::with_capacity(2).spacing(10).width(Length::Fill);

                for &(wid, title) in pair {
                    let active_idx = bar.dock_widget_items.iter().position(|x| x == wid);
                    let added = active_idx.is_some();

                    let preview_box = container(tile_svg(wid, bar, 1.0, false))
                        .width(Length::Fill)
                        .height(Length::Fixed(52.0))
                        .center_x(Length::Fill)
                        .center_y(Length::Fixed(52.0))
                        .class(preview_well_style(light_bar));

                    let mut action_row = row::with_capacity(5)
                        .align_y(Alignment::Center)
                        .spacing(6)
                        .width(Length::Fill)
                        .push(text::body(title.to_string()))
                        .push(space::horizontal());

                    if let Some(idx) = active_idx
                        && active_len > 1
                    {
                        let left_btn = button::custom(text::caption("‹"))
                            .padding([2, 8])
                            .class(crate::theme::secondary_button());
                        let left_btn = if idx > 0 {
                            left_btn.on_press(inner::Message::MoveDockWidget(wid, -1))
                        } else {
                            left_btn
                        };

                        let right_btn = button::custom(text::caption("›"))
                            .padding([2, 8])
                            .class(crate::theme::secondary_button());
                        let right_btn = if idx + 1 < active_len {
                            right_btn.on_press(inner::Message::MoveDockWidget(wid, 1))
                        } else {
                            right_btn
                        };

                        action_row = action_row.push(left_btn).push(right_btn);
                    }

                    let toggle_btn = if added {
                        button::custom(text::caption(&d[remove_label]))
                            .padding([3, 10])
                            .class(crate::theme::danger_soft_button())
                            .on_press(inner::Message::ToggleDockWidget(wid, false))
                    } else {
                        button::custom(text::caption(format!("+ {}", &d[add_label])))
                            .padding([3, 10])
                            .class(crate::theme::primary_button())
                            .on_press(inner::Message::ToggleDockWidget(wid, true))
                    };
                    action_row = action_row.push(toggle_btn);

                    let mut card_col = column::with_capacity(3)
                        .spacing(8)
                        .width(Length::Fill)
                        .push(preview_box)
                        .push(action_row);

                    // Inline Per-Widget Parameter Modification Controls
                    match wid {
                        "weather" => {
                            let unit_seg = segmented_control([
                                ("°C", bar.dock_weather_unit != "f", inner::Message::DockWeatherUnit("c")),
                                ("°F", bar.dock_weather_unit == "f", inner::Message::DockWeatherUnit("f")),
                            ]);
                            let city_input = widget::text_input(&d[auto_loc_label], &bar.dock_weather_location)
                                .on_input(inner::Message::DockWeatherLocationInput)
                                .on_submit(|_| inner::Message::DockWeatherLocationApply)
                                .style(crate::theme::text_input())
                                .width(Length::Fill);

                            let mut w_row = row::with_capacity(3)
                                .align_y(Alignment::Center)
                                .spacing(6)
                                .width(Length::Fill)
                                .push(unit_seg)
                                .push(city_input);

                            if !bar.dock_weather_location.is_empty() {
                                w_row = w_row.push(
                                    button::custom(text::caption("×"))
                                        .padding([3, 8])
                                        .class(crate::theme::secondary_button())
                                        .on_press(inner::Message::DockWeatherLocationInput(String::new())),
                                );
                            }
                            card_col = card_col.push(w_row);
                        }
                        "cpu_sparkline" => {
                            card_col = card_col.push(segmented_control([
                                ("CPU", bar.dock_sys_metric != "ram", inner::Message::DockSysMetric("cpu")),
                                (d[ram_label].as_str(), bar.dock_sys_metric == "ram", inner::Message::DockSysMetric("ram")),
                            ]));
                        }
                        "dot_progress" => {
                            card_col = card_col.push(segmented_control([
                                (d[year_label].as_str(), bar.dock_progress_mode == "year", inner::Message::DockProgressMode("year")),
                                (d[month_label].as_str(), bar.dock_progress_mode == "month", inner::Message::DockProgressMode("month")),
                                (d[day_label].as_str(), bar.dock_progress_mode == "day", inner::Message::DockProgressMode("day")),
                            ]));
                        }
                        "pomodoro" => {
                            card_col = card_col.push(segmented_control([
                                ("15m", bar.dock_pomodoro_minutes == 15, inner::Message::DockPomodoroMinutes(15)),
                                ("25m", bar.dock_pomodoro_minutes == 25, inner::Message::DockPomodoroMinutes(25)),
                                ("45m", bar.dock_pomodoro_minutes == 45, inner::Message::DockPomodoroMinutes(45)),
                                ("60m", bar.dock_pomodoro_minutes == 60, inner::Message::DockPomodoroMinutes(60)),
                            ]));
                        }
                        _ => {}
                    }

                    pair_row = pair_row.push(
                        container(card_col)
                            .padding(10)
                            .width(Length::FillPortion(1))
                            .class(studio_card_style(added)),
                    );
                }

                if pair.len() == 1 {
                    pair_row = pair_row.push(space::horizontal().width(Length::FillPortion(1)));
                }

                grid_col = grid_col.push(pair_row);
            }

            root_col
                .push(grid_col)
                .apply(Element::from)
                .map(|m| crate::pages::Message::Panel(Message(m)))
        })
}
