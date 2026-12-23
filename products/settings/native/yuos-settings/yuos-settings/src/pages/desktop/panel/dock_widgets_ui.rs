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

fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars().take(22) {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn tile_svg(
    id: &str,
    title_hint: &str,
    sub_hint: &str,
    bar: &PanelSettings,
    scale: f32,
    show_remove_badge: bool,
) -> Element<'static, inner::Message> {
    let light = bar.appearance != "dark";
    let is_app = id.contains(':');
    let (base_w, base_h): (f32, f32) = if is_app {
        (146.0, 38.0)
    } else {
        match id {
            "clock" => (80.0, 38.0),
            "weather" => (86.0, 38.0),
            "cpu_sparkline" => (104.0, 38.0),
            "net_sparkline" => (112.0, 38.0),
            "dot_progress" => (100.0, 38.0),
            "now_playing" => (154.0, 38.0),
            "pomodoro" => (98.0, 38.0),
            "quick_actions" => (68.0, 38.0),
            _ => (86.0, 38.0),
        }
    };

    let tile_fill = if light { "rgba(255,255,255,0.88)" } else { "rgba(255,255,255,0.09)" };
    let tile_stroke = if light { "rgba(0,0,0,0.10)" } else { "rgba(255,255,255,0.16)" };
    let ink = if light { "#1d1d1f" } else { "#f5f5f7" };
    let dim = if light { "#6e6e73" } else { "#98989d" };
    let subtle = if light { "rgba(0,0,0,0.08)" } else { "rgba(255,255,255,0.14)" };

    let body = if is_app {
        let t = xml_escape(title_hint);
        let s = xml_escape(sub_hint);
        let badge_col = if id.starts_with("calendar:") {
            "#ff3b30"
        } else if id.contains("mail") || id.starts_with("email:") {
            "#007aff"
        } else if id.contains("files") || id.starts_with("fs:") {
            "#0a84ff"
        } else if id.starts_with("workspace:") {
            "#5e5ce6"
        } else if id.starts_with("hardware") || id.starts_with("power") {
            "#30d158"
        } else {
            "#005CFE"
        };
        let initial = title_hint
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "A".into());
        let ini_esc = xml_escape(&initial);
        format!(
            r##"<rect x="7" y="8" width="22" height="22" rx="6" fill="{badge_col}" fill-opacity="0.18"/>
            <text x="18" y="23" text-anchor="middle" fill="{badge_col}" font-family="sans-serif" font-size="11" font-weight="700">{ini_esc}</text>
            <text x="35" y="17.5" fill="{ink}" font-family="sans-serif" font-size="9.8" font-weight="700">{t}</text>
            <text x="35" y="28.5" fill="{dim}" font-family="sans-serif" font-size="8.4">{s}</text>"##
        )
    } else {
        match id {
            "clock" => {
                let date = fl!("panel-dock-widgets", "sample-date");
                format!(
                    r#"<text x="40" y="19" text-anchor="middle" fill="{ink}" font-family="sans-serif" font-size="12.5" font-weight="700">09:41</text>
                <text x="40" y="30" text-anchor="middle" fill="{dim}" font-family="sans-serif" font-size="8.4" font-weight="600">{date}</text>"#
                )
            }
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
                "month" => fl!("panel-dock-widgets", "sample-month"),
                "day" => fl!("panel-dock-widgets", "day").to_uppercase(),
                _ => "2026".to_string(),
            };
            format!(
                r#"{dots}
                <text x="9" y="32.5" fill="{dim}" font-family="sans-serif" font-size="8.8" font-weight="600">{tag}</text>
                <text x="91" y="32.5" text-anchor="end" fill="{ink}" font-family="sans-serif" font-size="8.8" font-weight="700">75%</text>"#
            )
        }
        "now_playing" => {
            let song = fl!("panel-dock-widgets", "sample-song");
            let now_playing = fl!("panel-dock-widgets", "now-playing");
            format!(
                r##"<defs>
                    <clipPath id="mc"><rect x="1" y="1" width="152" height="36" rx="9.5"/></clipPath>
                </defs>
                <g clip-path="url(#mc)">
                    <rect x="6" y="6" width="26" height="26" rx="6" fill="#005CFE" fill-opacity="0.22"/>
                    <path d="M16.5 23.5V14.2L23 12.8V21.8" fill="none" stroke="#005CFE" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>
                    <circle cx="15" cy="23.5" r="1.8" fill="#005CFE"/>
                    <circle cx="21.5" cy="21.8" r="1.8" fill="#005CFE"/>
                    <text x="38" y="17.5" fill="{ink}" font-family="sans-serif" font-size="9.8" font-weight="700">{song}</text>
                    <text x="38" y="28" fill="{dim}" font-family="sans-serif" font-size="8.2">{now_playing}</text>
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

struct UnifiedCardSpec {
    key: String,
    title: String,
    sub: String,
    sizes: Vec<String>,
}

pub(super) fn section() -> Section<crate::pages::Message> {
    crate::slab!(descriptions {
        enable = fl!("panel-dock-widgets", "enable");
        clock = fl!("panel-dock-widgets", "clock");
        weather = fl!("panel-dock-widgets", "weather");
        cpu = fl!("panel-dock-widgets", "cpu");
        network = fl!("panel-dock-widgets", "network");
        progress = fl!("panel-dock-widgets", "progress");
        now_playing = fl!("panel-dock-widgets", "now-playing");
        pomodoro = fl!("panel-dock-widgets", "pomodoro");
        quick_actions = fl!("panel-dock-widgets", "quick-actions");
        dock_label = fl!("panel-dock-widgets", "dock");
        desktop_label = fl!("panel-dock-widgets", "desktop");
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

            let light_bar = bar.appearance != "dark";

            // Unified catalog: 8 System widgets + all dynamically discovered installed App widgets
            let mut specs: Vec<UnifiedCardSpec> = vec![
                UnifiedCardSpec {
                    key: "weather".into(),
                    title: d[weather].clone(),
                    sub: String::new(),
                    sizes: vec!["small".into(), "medium".into()],
                },
                UnifiedCardSpec {
                    key: "cpu_sparkline".into(),
                    title: d[cpu].clone(),
                    sub: String::new(),
                    sizes: vec!["small".into(), "medium".into()],
                },
                UnifiedCardSpec {
                    key: "net_sparkline".into(),
                    title: d[network].clone(),
                    sub: String::new(),
                    sizes: vec!["small".into(), "medium".into()],
                },
                UnifiedCardSpec {
                    key: "dot_progress".into(),
                    title: d[progress].clone(),
                    sub: String::new(),
                    sizes: vec!["small".into()],
                },
                UnifiedCardSpec {
                    key: "clock".into(),
                    title: d[clock].clone(),
                    sub: String::new(),
                    sizes: vec!["small".into()],
                },
                UnifiedCardSpec {
                    key: "now_playing".into(),
                    title: d[now_playing].clone(),
                    sub: String::new(),
                    sizes: vec!["small".into(), "medium".into()],
                },
                UnifiedCardSpec {
                    key: "pomodoro".into(),
                    title: d[pomodoro].clone(),
                    sub: String::new(),
                    sizes: vec!["small".into()],
                },
                UnifiedCardSpec {
                    key: "quick_actions".into(),
                    title: d[quick_actions].clone(),
                    sub: String::new(),
                    sizes: vec!["small".into()],
                },
            ];

            for app_w in &page.app_widgets {
                specs.push(UnifiedCardSpec {
                    key: app_w.key.clone(),
                    title: app_w.label.clone(),
                    sub: app_w.app_name.clone(),
                    sizes: app_w.sizes.clone(),
                });
            }

            // 1. Live Dock Capsule Strip Preview (shows active Dock widgets in exact order, click to remove)
            let mut root_col = column::with_capacity(6)
                .spacing(12)
                .width(Length::Fill)
                .push(top_toggle);

            if bar.dock_widgets && !bar.dock_widget_items.is_empty() {
                let mut strip_row = row::with_capacity(bar.dock_widget_items.len() + 2)
                    .align_y(Alignment::Center)
                    .spacing(5);

                for item in &bar.dock_widget_items {
                    let found = specs.iter().find(|s| &s.key == item);
                    let t_hint = found.map(|s| s.title.as_str()).unwrap_or(item.as_str());
                    let s_hint = found.map(|s| s.sub.as_str()).unwrap_or("");
                    strip_row = strip_row.push(
                        button::custom(tile_svg(item, t_hint, s_hint, bar, 0.76, true))
                            .padding(0)
                            .class(transparent_tile_button())
                            .on_press(inner::Message::ToggleDockWidget(item.clone(), false)),
                    );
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

            // 2. 2-Column Unified Widget Studio Cards (Preview + Desktop & Dock toggles + Sizes + Params)
            let active_dock_len = bar.dock_widget_items.len();
            let mut grid_col = column::with_capacity((specs.len() + 1) / 2)
                .spacing(10)
                .width(Length::Fill);

            for pair in specs.chunks(2) {
                let mut pair_row = row::with_capacity(2).spacing(10).width(Length::Fill);

                for spec in pair {
                    let wid = spec.key.as_str();
                    let dock_idx = bar.dock_widget_items.iter().position(|x| x == wid);
                    let in_dock = bar.dock_widgets && dock_idx.is_some();
                    let desk_entry = bar.desktop_widgets.iter().find(|(k, _)| k == wid);
                    let on_desktop = desk_entry.is_some();
                    let current_desk_size = desk_entry
                        .map(|(_, sz)| sz.as_str())
                        .or_else(|| spec.sizes.first().map(String::as_str))
                        .unwrap_or("small");

                    let preview_box = container(tile_svg(wid, &spec.title, &spec.sub, bar, 1.0, false))
                        .width(Length::Fill)
                        .height(Length::Fixed(52.0))
                        .center_x(Length::Fill)
                        .center_y(Length::Fixed(52.0))
                        .class(preview_well_style(light_bar));

                    // Header row: Widget Title + Dock reorder chevrons
                    let mut title_row = row::with_capacity(4)
                        .align_y(Alignment::Center)
                        .spacing(6)
                        .width(Length::Fill)
                        .push(text::body(spec.title.clone()))
                        .push(space::horizontal());

                    if let Some(idx) = dock_idx
                        && bar.dock_widgets
                        && active_dock_len > 1
                    {
                        let left_btn = button::custom(text::caption("‹"))
                            .padding([2, 8])
                            .class(crate::theme::secondary_button());
                        let left_btn = if idx > 0 {
                            left_btn.on_press(inner::Message::MoveDockWidget(spec.key.clone(), -1))
                        } else {
                            left_btn
                        };

                        let right_btn = button::custom(text::caption("›"))
                            .padding([2, 8])
                            .class(crate::theme::secondary_button());
                        let right_btn = if idx + 1 < active_dock_len {
                            right_btn.on_press(inner::Message::MoveDockWidget(spec.key.clone(), 1))
                        } else {
                            right_btn
                        };

                        title_row = title_row.push(left_btn).push(right_btn);
                    }

                    // Dual surface placement row: Desktop (with S/M/L size selector) + Dock
                    let mut place_row = row::with_capacity(6)
                        .align_y(Alignment::Center)
                        .spacing(5)
                        .width(Length::Fill);

                    if spec.sizes.len() > 1 {
                        let size_choices = spec.sizes.iter().map(|sz| {
                            let tag = match sz.as_str() {
                                "large" => fl!("panel-dock-widgets", "size-large"),
                                "medium" => fl!("panel-dock-widgets", "size-medium"),
                                _ => fl!("panel-dock-widgets", "size-small"),
                            };
                            (
                                tag,
                                current_desk_size == sz.as_str(),
                                inner::Message::SetDesktopWidgetSize(spec.key.clone(), sz.clone()),
                            )
                        });
                        place_row = place_row.push(segmented_control(size_choices));
                    }

                    place_row = place_row.push(space::horizontal());

                    let desk_btn = if on_desktop {
                        button::custom(text::caption(format!("✓ {}", &d[desktop_label])))
                            .padding([3, 9])
                            .class(crate::theme::primary_button())
                            .on_press(inner::Message::ToggleDesktopWidget(
                                spec.key.clone(),
                                current_desk_size.to_string(),
                            ))
                    } else {
                        button::custom(text::caption(format!("+ {}", &d[desktop_label])))
                            .padding([3, 9])
                            .class(crate::theme::secondary_button())
                            .on_press(inner::Message::ToggleDesktopWidget(
                                spec.key.clone(),
                                current_desk_size.to_string(),
                            ))
                    };

                    let dock_btn = if in_dock {
                        button::custom(text::caption(format!("✓ {}", &d[dock_label])))
                            .padding([3, 9])
                            .class(crate::theme::primary_button())
                            .on_press(inner::Message::ToggleDockWidget(spec.key.clone(), false))
                    } else {
                        button::custom(text::caption(format!("+ {}", &d[dock_label])))
                            .padding([3, 9])
                            .class(crate::theme::secondary_button())
                            .on_press(inner::Message::ToggleDockWidget(spec.key.clone(), true))
                    };

                    place_row = place_row.push(desk_btn).push(dock_btn);

                    let mut card_col = column::with_capacity(4)
                        .spacing(8)
                        .width(Length::Fill)
                        .push(preview_box)
                        .push(title_row)
                        .push(place_row);

                    // Shared Per-Widget Parameter Modification Controls
                    match wid {
                        "weather" => {
                            let unit_seg = segmented_control([
                                ("°C", bar.dock_weather_unit != "f", inner::Message::DockWeatherUnit("c")),
                                ("°F", bar.dock_weather_unit == "f", inner::Message::DockWeatherUnit("f")),
                            ]);
                            let city_input = crate::widget::text_field(&d[auto_loc_label], &bar.dock_weather_location)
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
                            card_col = card_col.push(segmented_control([15, 25, 45, 60].map(|minutes| (
                                fl!("panel-dock-widgets", "minutes", minutes = minutes),
                                bar.dock_pomodoro_minutes == minutes,
                                inner::Message::DockPomodoroMinutes(minutes),
                            ))));
                        }
                        _ => {}
                    }

                    pair_row = pair_row.push(
                        container(card_col)
                            .padding(10)
                            .width(Length::FillPortion(1))
                            .class(studio_card_style(in_dock || on_desktop)),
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
