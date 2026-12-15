use std::sync::Arc;

use cosmic::{Element, iced::Length, widget};
use serde::Deserialize;
use serde_json::json;

use crate::{App, AppId, AppInfo, Message, OperationKind, backend::BackendName, fl};

pub(crate) const SOURCE_ID: &str = "yuos-apps";

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Catalog {
    pub apps: Vec<Release>,
    pub checked_at: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Release {
    pub id: String,
    pub name: String,
    pub description: String,
    pub package: String,
    pub released: String,
    pub installed: Option<String>,
    pub update: bool,
    #[serde(default)]
    pub size: Option<u64>,
    pub icon: Option<String>,
    #[serde(skip)]
    pub icon_handle: Option<widget::icon::Handle>,
}

impl Release {
    pub(crate) fn app_info(&self) -> Arc<AppInfo> {
        Arc::new(AppInfo {
            source_id: SOURCE_ID.into(),
            source_name: fl!("yuos-apps"),
            name: self.name.clone(),
            pkgnames: vec![self.package.clone()],
            releases: vec![crate::app_info::AppRelease {
                version: self.released.clone(),
                timestamp: None,
                description: None,
                url: None,
            }],
            ..AppInfo::default()
        })
    }
}

fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let value = bytes as f64;
    if value >= GB {
        format!("{:.1} GB", value / GB)
    } else if value >= MB {
        format!("{:.1} MB", value / MB)
    } else if value >= KB {
        format!("{:.0} KB", value / KB)
    } else {
        format!("{bytes} B")
    }
}

pub(crate) fn load() -> Result<Catalog, String> {
    let value = crate::product::query("store", json!({})).map_err(|error| error.to_string())?;
    let mut catalog: Catalog = serde_json::from_value(value).map_err(|error| error.to_string())?;
    for app in &mut catalog.apps {
        app.icon_handle = app.icon.as_deref().and_then(catalog_icon)
            .or_else(|| installed_icon(&app.id).map(widget::icon::from_path));
    }
    Ok(catalog)
}

/// The icon the signed catalog carries as a data URI.
fn catalog_icon(uri: &str) -> Option<widget::icon::Handle> {
    use base64::Engine;
    let (kind, data) = uri.strip_prefix("data:")?.split_once(";base64,")?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(data).ok()?;
    match kind {
        "image/svg+xml" => Some(widget::icon::from_svg_bytes(bytes)),
        "image/png" => Some(widget::icon::from_raster_bytes(bytes)),
        _ => None,
    }
}

/// The icon an installed Yu App ships for its launcher.
fn installed_icon(id: &str) -> Option<std::path::PathBuf> {
    let share = std::path::Path::new("/usr/lib/yuos/apps").join(id).join("resources/usr/share");
    let mut entries: Vec<_> = std::fs::read_dir(share.join("applications")).ok()?
        .flatten().map(|entry| entry.path()).collect();
    entries.sort_by_key(|path| path.as_os_str().len());
    let name = entries.iter().find_map(|path| {
        std::fs::read_to_string(path).ok()?.lines()
            .find_map(|line| line.strip_prefix("Icon=").map(str::to_owned))
    })?;
    let icons = share.join("icons/hicolor");
    ["scalable/apps/{}.svg", "256x256/apps/{}.png", "128x128/apps/{}.png", "64x64/apps/{}.png"]
        .iter()
        .map(|pattern| icons.join(pattern.replace("{}", &name)))
        .find(|path| path.is_file())
}

/// Refresh APT indexes and the Yu App catalog through Root, then reload.
pub(crate) fn refresh_and_load() -> Result<Catalog, String> {
    if let Err(error) = crate::product::query("refresh", json!({})) {
        log::warn!("Yu OS source refresh failed: {error}");
    }
    load()
}

impl App {
    pub(crate) fn pending_yuos_updates(&self) -> Vec<&Release> {
        let Some(Ok(catalog)) = &self.yuos_catalog else {
            return Vec::new();
        };
        let mut seen = std::collections::HashSet::new();
        let mut updates: Vec<&Release> = catalog
            .apps
            .iter()
            .filter(|app| app.update && seen.insert(app.package.as_str()))
            .collect();
        updates.sort_by(|left, right| crate::LANGUAGE_SORTER.compare(&left.name, &right.name));
        updates
    }

    pub(crate) fn yuos_updates_list(&self) -> Vec<Element<'_, Message>> {
        let mut items = Vec::new();
        for app in self.pending_yuos_updates() {
            let app_id = AppId::new(&app.id);
            let info = app.app_info();
            let request_status =
                self.package_request_status(BackendName::Packagekit, &app_id, &info);
            let busy = matches!(request_status, Some((_, true)));
            let requests: Vec<_> = self
                .root_operations
                .values()
                .filter(|request| {
                    request.intent.flatpak.is_none()
                        && request.intent.packages.contains(&app.package)
                })
                .collect();

            let icon: Element<'_, Message> = match &app.icon_handle {
                Some(handle) => widget::icon(handle.clone()).size(56).into(),
                None => widget::container(
                    widget::text::body(
                        app.name.chars().next().unwrap_or(' ').to_uppercase().to_string(),
                    )
                    .size(26),
                )
                .center_x(56)
                .center_y(56)
                .class(cosmic::theme::Container::custom(crate::glass::ask_tile))
                .into(),
            };

            let mut meta = fl!("yuos-update-version", version = app.released.as_str());
            if let Some(size) = app.size {
                meta.push_str(" · ");
                meta.push_str(&format_bytes(size));
            }

            let mut details = widget::column::with_capacity(3)
                .spacing(4)
                .width(Length::Fill)
                .push(
                    widget::text::body(app.name.as_str())
                        .size(15)
                        .font(cosmic::font::semibold()),
                )
                .push(
                    widget::text::body(meta)
                        .size(12)
                        .class(crate::glass::tertiary_text()),
                );
            if !app.description.is_empty() {
                details = details.push(
                    widget::text::body(app.description.as_str())
                        .size(13)
                        .class(crate::glass::secondary_text()),
                );
            }

            let mut row = widget::row::with_capacity(3)
                .spacing(16)
                .padding([18, 0])
                .align_y(cosmic::iced::Alignment::Center)
                .push(icon)
                .push(details);

            if let Some(progress) = requests
                .iter()
                .find(|request| !request.terminal())
                .and_then(|request| progress_indicator(&request.state))
            {
                row = row.push(progress);
            } else if let Some((status_text, _)) = request_status {
                row = row.push(
                    widget::text::body(status_text)
                        .size(12)
                        .class(crate::glass::secondary_text()),
                );
            }

            if !busy {
                row = row.push(crate::glass::pill_button(
                    fl!("update"),
                    crate::glass::Pill::Accent,
                    Some(Message::Operation(
                        OperationKind::Update,
                        BackendName::Packagekit,
                        app_id,
                        info,
                    )),
                ));
            }

            items.push(
                widget::column::with_children(vec![row.into(), crate::glass::hairline()])
                    .width(Length::Fill)
                    .into(),
            );
        }
        items
    }

    pub(crate) fn yuos_apps_view(&self, updates: bool) -> Element<'_, Message> {
        let mut column = widget::column::with_capacity(4).width(Length::Fill);
        if let Some(result) = &self.yuos_catalog {
            match result {
                Ok(catalog) => {
                    let query = if !updates && self.search_active {
                        self.search_input.trim().to_lowercase()
                    } else {
                        String::new()
                    };
                    let mut shown = std::collections::HashSet::new();
                    let mut rows = catalog
                        .apps
                        .iter()
                        .filter(|app| !updates || app.update)
                        .filter(|app| {
                            query.is_empty()
                                || app.name.to_lowercase().contains(&query)
                                || app.id.contains(&query)
                        })
                        .collect::<Vec<_>>();
                    rows.sort_by(|left, right| {
                        crate::LANGUAGE_SORTER.compare(&left.name, &right.name)
                    });
                    if rows.is_empty() {
                        return column
                            .push(widget::text::body(if updates {
                                fl!("yuos-no-updates")
                            } else if query.is_empty() {
                                fl!("yuos-no-apps")
                            } else {
                                fl!("no-results", search = self.search_input.trim())
                            }))
                            .into();
                    }
                    if !updates && query.is_empty() {
                        column = column.push(
                            widget::container(
                                widget::row::with_children(vec![
                                    widget::text::body(fl!("yuos-apps"))
                                        .size(42)
                                        .font(cosmic::font::semibold())
                                        .width(Length::Fill)
                                        .into(),
                                    widget::icon::from_name("com.yuos.Store").size(140).into(),
                                ])
                                .spacing(24)
                                .align_y(cosmic::iced::Alignment::Center),
                            )
                            .width(Length::Fill)
                            .padding(36)
                            .height(Length::Fixed(250.0))
                            .class(crate::glass::banner_class()),
                        );
                        column = column.push(widget::space::vertical().height(24));
                    }
                    let width = self.size.get().map_or(900, |size| size.width as usize)
                        .saturating_sub(80);
                    let metrics = crate::search::GridMetrics::new(width, 350, 28);
                    let mut grid = widget::grid().column_spacing(metrics.column_spacing);
                    let mut col = 0;
                    for app in rows {
                        if updates && !shown.insert(&app.package) {
                            continue;
                        }
                        let status = match &app.installed {
                            Some(current) if current == &app.released => {
                                fl!("yuos-installed", version = current.as_str())
                            }
                            Some(current) => fl!(
                                "yuos-version-pair",
                                current = current.as_str(),
                                available = app.released.as_str()
                            ),
                            None => fl!("yuos-release", version = app.released.as_str()),
                        };
                        let app_id = AppId::new(&app.id);
                        let info = Arc::new(AppInfo {
                            source_id: SOURCE_ID.into(),
                            source_name: fl!("yuos-apps"),
                            name: app.name.clone(),
                            pkgnames: vec![app.package.clone()],
                            releases: vec![crate::app_info::AppRelease {
                                version: app.released.clone(),
                                timestamp: None,
                                description: None,
                                url: None,
                            }],
                            ..AppInfo::default()
                        });
                        let request_status =
                            self.package_request_status(BackendName::Packagekit, &app_id, &info);
                        let busy = matches!(request_status, Some((_, true)));
                        let mut row = widget::row::with_capacity(3)
                            .spacing(14)
                            .padding([18, 0])
                            .align_y(cosmic::iced::Alignment::Center);
                        row = row.push(match &app.icon_handle {
                            Some(handle) => Element::from(widget::icon(handle.clone()).size(56)),
                            None => widget::container(
                                widget::text::body(
                                    app.name.chars().next().unwrap_or(' ').to_uppercase().to_string(),
                                )
                                .size(28),
                            )
                            .center_x(56)
                            .center_y(56)
                            .class(cosmic::theme::Container::custom(crate::glass::ask_tile))
                            .into(),
                        });
                        row = row.push(
                            widget::column::with_capacity(3)
                                .spacing(2)
                                .width(Length::Fill)
                                .push(
                                    widget::text::body(app.name.as_str())
                                        .font(cosmic::font::semibold()),
                                )
                                .push(
                                    widget::text::body(app.description.as_str())
                                        .size(12)
                                        .class(crate::glass::secondary_text()),
                                )
                                .push(
                                    widget::text::body(status)
                                        .size(12)
                                        .class(crate::glass::tertiary_text()),
                                ),
                        );
                        let requests: Vec<_> = self
                            .root_operations
                            .values()
                            .filter(|request| {
                                request.intent.flatpak.is_none()
                                    && request.intent.packages.contains(&app.package)
                            })
                            .collect();
                        if let Some(progress) = requests
                            .iter()
                            .find(|request| !request.terminal())
                            .and_then(|request| progress_indicator(&request.state))
                        {
                            row = row.push(progress);
                        } else if let Some((request_status, _)) = request_status {
                            row = row.push(
                                widget::text::body(request_status)
                                    .size(12)
                                    .class(crate::glass::secondary_text()),
                            );
                        }
                        let installed = app.installed.is_some()
                            || requests.iter().any(|request| request.confirmed_applied());
                        if !busy {
                            let (label, pill, message) = if app.update {
                                (
                                    fl!("update"),
                                    crate::glass::Pill::Accent,
                                    Message::Operation(
                                        OperationKind::Update,
                                        BackendName::Packagekit,
                                        app_id,
                                        info,
                                    ),
                                )
                            } else if installed {
                                (
                                    fl!("open"),
                                    crate::glass::Pill::Solid,
                                    Message::OpenYuApp(app.id.clone()),
                                )
                            } else {
                                (
                                    fl!("install"),
                                    crate::glass::Pill::Accent,
                                    Message::Operation(
                                        OperationKind::Install,
                                        BackendName::Packagekit,
                                        app_id,
                                        info,
                                    ),
                                )
                            };
                            row = row.push(crate::glass::pill_button(label, pill, Some(message)));
                        }
                        if col >= metrics.cols {
                            grid = grid.insert_row();
                            col = 0;
                        }
                        grid = grid.push(
                            widget::column::with_children(vec![
                                row.into(),
                                crate::glass::hairline(),
                            ])
                            .width(Length::Fixed(metrics.item_width as f32)),
                        );
                        col += 1;
                    }
                    column = column.push(grid);
                }
                Err(error) => {
                    column = column.push(widget::text::body(fl!(
                        "yuos-catalog-unavailable",
                        error = error.as_str()
                    )));
                }
            }
        } else {
            column = column.push(widget::text::body(fl!("yuos-catalog-loading")));
        }
        column.into()
    }
}

/// Download bar while Root fetches archives, spinner while it installs.
fn progress_indicator(state: &crate::package::State) -> Option<Element<'static, Message>> {
    use crate::package::State;
    use cosmic::widget::progress_bar;
    let bar = |progress: Option<f32>| -> Element<'static, Message> {
        match progress {
            Some(progress) => progress_bar::determinate_linear(progress),
            None => progress_bar::indeterminate_linear(),
        }
        .width(Length::Fixed(120.0))
        .girth(Length::Fixed(4.0))
        .into()
    };
    match state {
        State::Accepted(_) => Some(bar(None)),
        State::Transaction(record) | State::RecoveryRequested(record) => {
            match record["phase"].as_str() {
                Some("accepted") => Some(bar(None)),
                Some("planning") => {
                    let download = &record["download"];
                    Some(bar(download["done"].as_f64().zip(download["total"].as_f64())
                        .filter(|(_, total)| *total > 0.0)
                        .map(|(done, total)| (done / total) as f32)))
                }
                _ => Some(progress_bar::indeterminate_circular().size(22.0).into()),
            }
        }
        _ => None,
    }
}
