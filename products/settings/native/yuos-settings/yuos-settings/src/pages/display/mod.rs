// Copyright 2023 System76 <info@system76.com>
// SPDX-License-Identifier: GPL-3.0-only

pub mod arrangement;
pub mod night_light;

use crate::widget::text;
use crate::{app, pages};
use arrangement::Arrangement;
use cosmic::iced::core::text::{Ellipsize, EllipsizeHeightLimit};
use cosmic::iced::{Alignment, Length, stream, time};
use cosmic::widget::{self, column, container, dropdown, segmented_button, tab_bar};
use cosmic::{Apply, Element, Task, surface};
use cosmic_randr_shell::{
    AdaptiveSyncAvailability, AdaptiveSyncState, List, Output, OutputKey, Transform,
};
use futures::SinkExt;
use indexmap::Equivalent;
use slotmap::{Key, SecondaryMap, SlotMap};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};
use tokio::sync::oneshot;
use yuos_settings_page::{self as page, Section, section};

static DPI_SCALES: &[u32] = &[50, 75, 100, 125, 150, 175, 200, 225, 250, 275, 300];

static DPI_SCALE_LABELS: LazyLock<Vec<String>> =
    LazyLock::new(|| DPI_SCALES.iter().map(|scale| format!("{scale}%")).collect());

/// Display color depth options
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct ColorDepth(usize);

// /// Identifies the content to display in the context drawer
// pub enum ContextDrawer {
//     NightLight,
// }

/// Display mirroring options
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mirroring {
    Disable,
    // ProjectToAll,
    Project(OutputKey),
    Mirror(OutputKey),
}

/// Night light preferences
// #[derive(Clone, Copy, Debug)]
// pub enum NightLight {
/// Toggles night light's automatic scheduling.
//     AutoSchedule(bool),
/// Sets the night light schedule.
//     ManualSchedule,
/// Changes the preferred night light temperature.
//     Temperature(f32),
/// Toggles night light mode
//     Toggle(bool),
// }

#[derive(Clone, Debug)]
pub enum Message {
    /// Change placement of display
    Position(String, i32, i32),
    ArrangementDragging(bool),
    ApplyArrangement,
    DiscardArrangement,
    ArrangementResult {
        result: Arc<Result<(), String>>,
        reverting: bool,
    },
    /// Changes the active display being configured.
    Display(segmented_button::Entity),
    /// Set the color depth of a display.
    ColorDepth(ColorDepth),
    /// Set the color profile of a display.
    ColorProfile(usize),
    /// The dialog was cancelled, and will revert settings.
    DialogCancel,
    /// The dialog was completed.
    DialogComplete,
    /// How long until the dialog automatically cancels, in seconds.
    DialogCountdown,
    /// Toggles display on or off.
    DisplayToggle(bool),
    /// Makes a display the main display.
    PrimaryDisplay(OutputKey),
    /// Configures mirroring status of a display.
    Mirroring(Mirroring),
    /// Handle night light preferences.
    // NightLight(NightLight),
    /// Show the night light mode context drawer.
    // NightLightContext,
    /// Set the orientation of a display.
    Orientation(Transform),
    /// Status of an applied display change.
    RandrResult(Arc<std::io::Result<()>>),
    /// Set the refresh rate of a display.
    RefreshRate(usize),
    /// Set the VRR mode of a display.
    VariableRefreshRate(usize),
    /// Set the resolution of a display.
    Resolution(usize),
    /// Set the preferred scale for a display.
    Scale(usize),
    /// Adjust the display scale.
    AdjustScale(u32),
    /// Refreshes display outputs.
    Update {
        /// Available outputs from cosmic-randr.
        randr: Arc<Result<List, String>>,
    },
    Surface(surface::Action),
}

impl From<Message> for app::Message {
    fn from(message: Message) -> Self {
        let page_message = crate::pages::Message::Displays(message);
        app::Message::PageMessage(page_message)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Randr {
    Mirror(OutputKey),
    Arrangement,
    RefreshRate(u32),
    VariableRefreshRate(AdaptiveSyncState),
    Resolution(u32, u32),
    Scale(u32),
    Transform(Transform),
    Toggle(bool),
}

/// The page struct for the display settings page.
pub struct Page {
    /// Set when the page is being refreshed
    refreshing_page: Arc<AtomicBool>,
    list: List,
    display_tabs: segmented_button::SingleSelectModel,
    mirror_map: SecondaryMap<OutputKey, OutputKey>,
    mirror_menu: widget::dropdown::multi::Model<String, Mirroring>,
    active_display: OutputKey,
    primary_display: String,
    randr_handle: Option<(oneshot::Sender<()>, cosmic::iced::task::Handle)>,
    hotplug_handle: Option<(oneshot::Sender<()>, cosmic::iced::task::Handle)>,
    config: Config,
    cache: ViewCache,
    // context: Option<ContextDrawer>,
    committed_layout: Vec<crate::display_settings::LayoutOutput>,
    arrangement_restore: Option<Vec<crate::display_settings::LayoutOutput>>,
    arrangement_dragging: bool,
    arrangement_busy: bool,
    /// The setting to revert to if the next dialog page is cancelled.
    dialog: Option<Randr>,
    /// the instant the setting was changed.
    dialog_countdown: usize,
    show_display_options: bool,
    adjusted_scale: u32,
    error: Option<String>,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            refreshing_page: Arc::new(AtomicBool::new(false)),
            list: List::default(),
            display_tabs: segmented_button::SingleSelectModel::default(),
            mirror_map: SecondaryMap::new(),
            mirror_menu: widget::dropdown::multi::model(),
            active_display: OutputKey::default(),
            primary_display: String::new(),
            randr_handle: None,
            hotplug_handle: None,
            config: Config::default(),
            cache: ViewCache::default(),
            // context: None,
            committed_layout: Vec::new(),
            arrangement_restore: None,
            arrangement_dragging: false,
            arrangement_busy: false,
            dialog: None,
            dialog_countdown: 0,
            show_display_options: true,
            adjusted_scale: 0,
            error: None,
        }
    }
}

#[derive(Default)]
struct Config {
    /// Whether night light is enabled.
    // night_light_enabled: bool,
    refresh_rate: Option<u32>,
    vrr: Option<AdaptiveSyncState>,
    resolution: Option<(u32, u32)>,
    scale: u32,
}

/// Cached view content for widgets.
#[derive(Default)]
struct ViewCache {
    modes: BTreeMap<(u32, u32), Vec<u32>>,
    orientations: [String; 4],
    vrr_modes: Vec<String>,
    refresh_rates: Vec<String>,
    resolutions: Vec<String>,
    orientation_selected: Option<usize>,
    refresh_rate_selected: Option<usize>,
    vrr_selected: Option<usize>,
    resolution_selected: Option<usize>,
    scale_selected: Option<usize>,
}

impl page::AutoBind<crate::pages::Message> for Page {
    fn sub_pages(page: page::Insert<crate::pages::Message>) -> page::Insert<crate::pages::Message> {
        page.sub_page::<night_light::Page>()
    }
}

impl page::Page<crate::pages::Message> for Page {
    fn content(
        &self,
        sections: &mut SlotMap<section::Entity, Section<crate::pages::Message>>,
    ) -> Option<page::Content> {
        Some(vec![
            // Night light
            // sections.insert(
            //     Section::default()
            //         .descriptions(vec![
            //             text::NIGHT_LIGHT.as_str().into(),
            //             text::NIGHT_LIGHT_AUTO.as_str().into(),
            //             text::NIGHT_LIGHT_DESCRIPTION.as_str().into(),
            //         ])
            //         .view::<Page>(move |_binder, page, _section| page.night_light_view()),
            // ),
            // Display arrangement
            sections.insert(display_arrangement()),
            // Display configuration
            sections.insert(display_configuration()),
        ])
    }

    fn info(&self) -> page::Info {
        page::Info::new("display", "preferences-desktop-display-symbolic")
            .title(fl!("display"))
            .description(fl!("xdg-entry-displays-comment"))
    }

    #[cfg(not(feature = "test"))]
    fn on_enter(&mut self) -> Task<crate::pages::Message> {
        self.cache.orientations = [
            fl!("orientation", "standard"),
            fl!("orientation", "rotate-90"),
            fl!("orientation", "rotate-180"),
            fl!("orientation", "rotate-270"),
        ];

        if let Some((canceller, handle)) = self.randr_handle.take() {
            _ = canceller.send(());
            handle.abort();
        }

        if let Some((canceller, handle)) = self.hotplug_handle.take() {
            _ = canceller.send(());
            handle.abort();
        }

        let (cancel, cancelled) = oneshot::channel::<()>();
        let (task, handle) = Task::stream(stream::channel(
            1,
            move |mut emitter: futures::channel::mpsc::Sender<pages::Message>| async move {
                let poll = async move {
                    loop {
                        if emitter.send(on_enter().await).await.is_err() {
                            return;
                        }
                        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                    }
                };
                futures::pin_mut!(poll, cancelled);
                let _ = futures::future::select(poll, cancelled).await;
            },
        ))
        .abortable();
        self.randr_handle = Some((cancel, handle));
        task
    }

    fn on_leave(&mut self) -> Task<crate::pages::Message> {
        if let Some((canceller, handle)) = self.hotplug_handle.take() {
            _ = canceller.send(());
            handle.abort();
        }

        if let Some((canceller, handle)) = self.randr_handle.take() {
            _ = canceller.send(());
            handle.abort();
        }

        self.arrangement_dragging = false;
        if let Some(restore) = self.arrangement_restore.take() {
            self.dialog = None;
            self.arrangement_busy = true;
            return cosmic::task::future(async move {
                pages::Message::Displays(Message::ArrangementResult {
                    result: Arc::new(crate::display_settings::set_layout(&restore).await),
                    reverting: true,
                })
            });
        }
        self.discard_arrangement();
        Task::none()
    }

    #[cfg(feature = "test")]
    fn on_enter(&mut self) -> Task<crate::pages::Message> {
        cosmic::task::future(async move {
            let mut randr = List::default();

            let test_mode = randr.modes.insert(cosmic_randr_shell::Mode {
                size: (1920, 1080),
                refresh_rate: 144_000,
                preferred: true,
            });

            randr.outputs.insert(cosmic_randr_shell::Output {
                name: "Dummy-1".into(),
                enabled: true,
                make: None,
                model: "Test 1".into(),
                serial_number: "Serial 1".into(),
                mirroring: None,
                physical: (1, 1),
                position: (0, 0),
                scale: 1.0,
                transform: Some(Transform::Normal),
                modes: vec![test_mode],
                current: Some(test_mode),
                adaptive_sync: None,
                adaptive_sync_availability: None,
                xwayland_primary: None,
            });

            randr.outputs.insert(cosmic_randr_shell::Output {
                name: "Dummy-2".into(),
                enabled: true,
                make: None,
                model: "Test 1".into(),
                serial_number: "Serial 2".into(),
                mirroring: None,
                physical: (1, 1),
                position: (1920, 0),
                scale: 1.0,
                transform: Some(Transform::Normal),
                modes: vec![test_mode],
                current: Some(test_mode),
                adaptive_sync: Some(AdaptiveSyncState::Disabled),
                adaptive_sync_availability: Some(AdaptiveSyncAvailability::Supported),
                xwayland_primary: None,
            });

            crate::pages::Message::Displays(Message::Update {
                randr: Arc::new(Ok(randr)),
            })
        })
    }

    // fn context_drawer(&self) -> Option<Element<pages::Message>> {
    //     Some(match self.context {

    //         Some(ContextDrawer::NightLight) => self.night_light_context_view(),

    //         None => return None,
    //     })
    // }

    /// Opens a dialog to confirm the display settings.
    ///
    /// This dialog has a 10 (arbitrary) second counter which will
    /// automatically revert to the original display settings when depleted.
    ///
    /// To make a setting activate this dialog. Call the `set_dialog` method with
    /// the Randr enum value which undos the current change. Makde sure the
    /// return value is returned with the `exec_value` return value within a batch
    /// Task.
    fn dialog(&self) -> Option<Element<'_, pages::Message>> {
        self.dialog?;
        let element = crate::widget::dialog()
            .title(fl!("dialog", "title"))
            .body(fl!("dialog", "change-prompt", time = self.dialog_countdown))
            .primary_action(
                crate::widget::suggested_button(fl!("dialog", "keep-changes"))
                    .on_press(pages::Message::Displays(Message::DialogComplete)),
            )
            .secondary_action(
                crate::widget::standard_button(fl!("dialog", "revert-settings"))
                    .on_press(pages::Message::Displays(Message::DialogCancel)),
            )
            .into();
        Some(element)
    }
}

impl Page {
    fn arrangement_dirty(&self) -> bool {
        crate::display_settings::layout(&self.list) != self.committed_layout
    }

    fn discard_arrangement(&mut self) {
        for output in self.list.outputs.values_mut() {
            if let Some(saved) = self
                .committed_layout
                .iter()
                .find(|saved| saved.name == output.name)
            {
                output.position = saved.position;
            }
        }
    }

    pub fn update(&mut self, message: Message) -> Task<app::Message> {
        if (self.arrangement_dirty() || self.arrangement_busy)
            && matches!(
                &message,
                Message::DisplayToggle(_)
                    | Message::Mirroring(_)
                    | Message::Orientation(_)
                    | Message::RefreshRate(_)
                    | Message::VariableRefreshRate(_)
                    | Message::Resolution(_)
                    | Message::Scale(_)
                    | Message::AdjustScale(_)
            )
        {
            self.error = Some(fl!("display", "layout-pending"));
            return Task::none();
        }
        match message {
            Message::ArrangementDragging(dragging) => {
                self.arrangement_dragging = dragging;
            }
            Message::DiscardArrangement => {
                if !self.arrangement_busy && self.dialog.is_none() {
                    self.discard_arrangement();
                    self.error = None;
                }
            }
            Message::ApplyArrangement => {
                if self.arrangement_busy || self.dialog.is_some() || !self.arrangement_dirty() {
                    return Task::none();
                }
                if !arrangement::connected(&self.list) {
                    self.error = Some(fl!("display", "layout-invalid"));
                    return Task::none();
                }
                let before = self.committed_layout.clone();
                let after = crate::display_settings::layout(&self.list);
                self.arrangement_restore = Some(before.clone());
                self.arrangement_busy = true;
                self.error = None;
                return cosmic::task::future(async move {
                    Message::ArrangementResult {
                        result: Arc::new(
                            crate::display_settings::apply_layout(&before, &after).await,
                        ),
                        reverting: false,
                    }
                });
            }
            Message::ArrangementResult { result, reverting } => {
                self.arrangement_busy = false;
                match &*result {
                    Ok(()) if !reverting => {
                        return self.start_dialog(Randr::Arrangement);
                    }
                    Ok(()) => self.discard_arrangement(),
                    Err(error) => {
                        tracing::error!(%error, "display arrangement failed");
                        self.error = Some(error.clone());
                        self.discard_arrangement();
                    }
                }
                self.arrangement_restore = None;
            }
            Message::RandrResult(result) => {
                if let Some(Err(why)) = Arc::into_inner(result) {
                    tracing::error!(
                        why = why.to_string(),
                        "Hyprland display configuration failed"
                    );
                    self.error = Some(why.to_string());
                    // Cancel the revert dialog if resolution or refresh rate did not change.
                    // RandR may revert those changes in certain circumstances so showing the
                    // dialog is superfluous and confusing.
                    if let Some(mode) =
                        self.list
                            .outputs
                            .get(self.active_display)
                            .and_then(|display| {
                                display.current.and_then(|key| self.list.modes.get(key))
                            })
                    {
                        tracing::debug!(old = ?self.dialog, new = ?mode, "Mode update");
                        match self.dialog {
                            Some(Randr::Resolution(width, height)) => {
                                if mode.size.0 == width && mode.size.1 == height {
                                    self.config.resolution = Some((width, height));
                                    return self.update(Message::DialogComplete);
                                }
                            }
                            Some(Randr::RefreshRate(rate)) => {
                                if mode.refresh_rate == rate {
                                    self.config.refresh_rate = Some(rate);
                                    return self.update(Message::DialogComplete);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                if self.dialog.is_none() && self.randr_handle.is_none() {
                    return page::Page::on_enter(self).map(app::Message::PageMessage);
                }
            }

            Message::DialogCancel => {
                let revert = self.dialog.take();
                self.dialog_countdown = 0;
                if revert == Some(Randr::Arrangement) {
                    if let Some(restore) = self.arrangement_restore.take() {
                        self.arrangement_busy = true;
                        return cosmic::task::future(async move {
                            Message::ArrangementResult {
                                result: Arc::new(
                                    crate::display_settings::set_layout(&restore).await,
                                ),
                                reverting: true,
                            }
                        });
                    }
                    return Task::none();
                }
                if let Some((canceller, handle)) = self.randr_handle.take() {
                    _ = canceller.send(());
                    handle.abort();
                }
                match revert {
                    Some(Randr::Scale(old_scale)) => {
                        self.config.scale = old_scale;
                        if let Some(output) = self.list.outputs.get_mut(self.active_display) {
                            output.scale = f64::from(old_scale) / 100.0;
                        }
                        let selected_scale = DPI_SCALES
                            .iter()
                            .position(|scale| self.config.scale <= *scale)
                            .unwrap_or(DPI_SCALES.len() - 1);
                        self.adjusted_scale =
                            ((self.config.scale % 25).min(20) as f32 / 5.0).round() as u32 * 5;
                        self.cache.scale_selected =
                            Some(if self.adjusted_scale != 0 && selected_scale > 0 {
                                selected_scale - 1
                            } else {
                                selected_scale
                            });
                    }
                    Some(Randr::Resolution(width, height)) => {
                        self.config.resolution = Some((width, height));
                        self.cache.resolution_selected = self
                            .cache
                            .modes
                            .keys()
                            .rev()
                            .position(|&res| res == (width, height));
                    }
                    Some(Randr::RefreshRate(rate)) => {
                        self.config.refresh_rate = Some(rate);
                    }
                    Some(Randr::Toggle(enable)) => {
                        if let Some(output) = self.list.outputs.get_mut(self.active_display) {
                            output.enabled = enable;
                        }
                    }
                    Some(Randr::Transform(transform)) => {
                        if let Some(output) = self.list.outputs.get_mut(self.active_display) {
                            output.transform = Some(transform);
                        }
                        self.cache.orientation_selected = match transform {
                            Transform::Normal => Some(0),
                            Transform::Rotate90 => Some(1),
                            Transform::Rotate180 => Some(2),
                            _ => Some(3),
                        };
                    }
                    _ => {}
                }
                if let (Some(revert_request), Some(output)) =
                    (revert, self.list.outputs.get(self.active_display).cloned())
                {
                    return self.exec_randr(&output, revert_request);
                }
                return page::Page::on_enter(self).map(app::Message::PageMessage);
            }

            Message::DialogComplete => {
                if self.dialog == Some(Randr::Arrangement) {
                    let outputs = crate::display_settings::layout(&self.list);
                    if let Err(error) = crate::display_settings::save_layout(&outputs) {
                        tracing::error!(%error, "saving display arrangement failed");
                        self.error = Some(error);
                        return self.update(Message::DialogCancel);
                    }
                    self.committed_layout = outputs;
                    self.arrangement_restore = None;
                }
                self.dialog = None;
                self.dialog_countdown = 0;
            }

            Message::DialogCountdown => {
                if self.dialog_countdown == 0 {
                    if self.dialog.is_some() {
                        return cosmic::task::message(app::Message::from(Message::DialogCancel));
                    }
                } else {
                    self.dialog_countdown -= 1;
                    return cosmic::task::future(async move {
                        tokio::time::sleep(time::Duration::from_secs(1)).await;
                        Message::DialogCountdown
                    });
                }
            }

            Message::Display(display) => self.set_display(display),

            Message::ColorDepth(color_depth) => return self.set_color_depth(color_depth),

            Message::ColorProfile(profile) => return self.set_color_profile(profile),

            Message::DisplayToggle(enable) => return self.toggle_display(enable),

            Message::PrimaryDisplay(id) => {
                if let Some(output) = self.list.outputs.get(id) && output.enabled {
                    let name = output.name.clone();
                    if crate::display_settings::write_shell_pref("primaryDisplayName", &name) {
                        self.primary_display = name;
                        self.error = None;
                    } else {
                        self.error = Some(fl!("display", "primary-save-failed").to_string());
                    }
                }
            }

            Message::Mirroring(mirroring) => match mirroring {
                Mirroring::Disable => {
                    for k in self.mirror_map.keys() {
                        if k.equivalent(&self.active_display) {
                            return self.toggle_display(true);
                        }

                        if let Some(v) = self.mirror_map.get(k)
                            && v.equivalent(&self.active_display)
                        {
                            if let Some(output) = self.list.outputs.get(k) {
                                return self.exec_randr(output, Randr::Toggle(true));
                            } else {
                                return Task::none();
                            }
                        }
                    }

                    return Task::none();
                }

                Mirroring::Mirror(from_display) => {
                    let Some(output) = self.list.outputs.get(self.active_display) else {
                        return Task::none();
                    };

                    return self.exec_randr(output, Randr::Mirror(from_display));
                }

                Mirroring::Project(to_display) => {
                    let Some(output) = self.list.outputs.get(to_display) else {
                        return Task::none();
                    };

                    return self.exec_randr(output, Randr::Mirror(self.active_display));
                } // Mirroring::ProjectToAll => (),
            },

            // Message::NightLight(night_light) => {}
            //
            // Message::NightLightContext => {
            //     self.context = Some(ContextDrawer::NightLight);
            //     return cosmic::task::message(app::Message::OpenContextDrawer(
            //         text::NIGHT_LIGHT.clone().into(),
            //     ));
            // }
            Message::Orientation(orientation) => return self.set_orientation(orientation),

            Message::Position(display, x, y) => return self.set_position(&display, x, y),

            Message::RefreshRate(rate) => return self.set_refresh_rate(rate),

            Message::VariableRefreshRate(mode) => return self.set_vrr(mode),

            Message::Resolution(option) => return self.set_resolution(option),

            Message::Scale(option) => {
                self.adjusted_scale = 0;
                return self.set_scale(option);
            }

            Message::AdjustScale(scale) => {
                if self.adjusted_scale != scale {
                    self.adjusted_scale = scale;

                    if let Some(option) = self.cache.scale_selected {
                        return self.set_scale(option);
                    }
                }
            }

            Message::Update { randr } => {
                if self.dialog.is_some() || self.arrangement_dragging || self.arrangement_busy {
                    return Task::none();
                }
                match Arc::into_inner(randr) {
                    Some(Ok(outputs)) => {
                        if !self.arrangement_dirty() && same_displays(&self.list, &outputs) {
                            return Task::none();
                        }
                        if self.arrangement_dirty() {
                            let mut actual = crate::display_settings::layout(&outputs);
                            for output in &mut actual {
                                if let Some(saved) = self
                                    .committed_layout
                                    .iter()
                                    .find(|saved| saved.name == output.name)
                                {
                                    output.position = saved.position;
                                }
                            }
                            if actual == self.committed_layout {
                                return Task::none();
                            }
                            self.error = Some(fl!("display", "layout-changed"));
                        }
                        self.update_displays(outputs);
                    }

                    Some(Err(why)) => {
                        tracing::error!(why, "error fetching displays");
                        self.error = Some(why);
                    }

                    None => (),
                }

                self.refreshing_page.store(false, Ordering::SeqCst);
            }

            Message::Surface(a) => {
                return cosmic::task::message(crate::app::Message::Surface(a));
            }
        }

        Task::none()
    }

    // /// Displays the night light context drawer.
    // pub fn night_light_context_view(&self) -> Element<pages::Message> {
    //     column().into()
    // }

    /// Reloads the display list, and all information relevant to the active display.
    pub fn update_displays(&mut self, list: List) {
        let active_display_name = self
            .list
            .outputs
            .get(self.active_display)
            .map(|output| output.name.clone());
        let mut active_tab_pos: u16 = 0;

        self.active_display = OutputKey::null();
        self.display_tabs = Default::default();
        self.mirror_map = SecondaryMap::new();
        self.list = list;
        self.committed_layout = crate::display_settings::layout(&self.list);
        self.primary_display = crate::display_settings::primary_display_name(&self.list);

        let sorted_outputs = self
            .list
            .outputs
            .iter()
            .map(|(key, output)| ((!is_internal(&output.name), &*output.name), key))
            .collect::<BTreeMap<_, _>>();

        for (pos, (_name, id)) in sorted_outputs.into_iter().enumerate() {
            let Some(output) = self.list.outputs.get(id) else {
                continue;
            };

            if let Some(mirroring_from) = output.mirroring.as_deref() {
                for (other_id, other_output) in &self.list.outputs {
                    if other_output.name == mirroring_from {
                        self.mirror_map.insert(id, other_id);
                        break;
                    }
                }
            }

            let text = format!(
                "{} · {}",
                pos + 1,
                crate::utils::display_name(&output.name, &output.model)
            );

            if Some(&output.name) == active_display_name.as_ref() {
                active_tab_pos = pos as u16;
            }

            self.display_tabs.insert().text(text).data::<OutputKey>(id);
        }

        self.display_tabs.activate_position(active_tab_pos);

        // Retrieve data for the first, activated display.
        self.set_display(self.display_tabs.active());
    }

    /// Sets the dialog to be shown to the user. Will not show a dialog if the
    /// current request does not change anything.
    fn set_dialog(&mut self, revert_request: Randr, current_request: &Randr) -> Task<app::Message> {
        if revert_request == *current_request {
            return Task::none();
        }
        self.start_dialog(revert_request)
    }

    fn start_dialog(&mut self, revert_request: Randr) -> Task<app::Message> {
        self.dialog = Some(revert_request);
        self.dialog_countdown = 10;
        cosmic::task::future(async {
            tokio::time::sleep(time::Duration::from_secs(1)).await;
            app::Message::from(Message::DialogCountdown)
        })
    }

    /// Changes the color depth of the active display.
    pub fn set_color_depth(&mut self, _depth: ColorDepth) -> Task<app::Message> {
        unimplemented!()
    }

    /// Changes the color profile of the active display.
    pub fn set_color_profile(&mut self, _profile: usize) -> Task<app::Message> {
        unimplemented!()
    }

    /// Changes the active display, and regenerates available options for it.
    pub fn set_display(&mut self, display: segmented_button::Entity) {
        let Some(&output_id) = self.display_tabs.data::<OutputKey>(display) else {
            return;
        };

        let Some(output) = self.list.outputs.get_mut(output_id) else {
            return;
        };

        self.display_tabs.activate(display);
        self.active_display = output_id;
        self.config.refresh_rate = None;
        self.config.resolution = None;
        self.config.vrr = output.adaptive_sync;
        self.config.scale = (output.scale * 100.0).round() as u32;

        self.cache.modes.clear();
        self.cache.refresh_rates.clear();
        self.cache.vrr_modes.clear();
        self.cache.resolutions.clear();
        self.cache.orientation_selected = match output.transform {
            Some(Transform::Normal) => Some(0),
            Some(Transform::Rotate90) => Some(1),
            Some(Transform::Rotate180) => Some(2),
            Some(Transform::Rotate270) => Some(3),
            _ => None,
        };
        self.cache.resolution_selected = None;
        self.cache.refresh_rate_selected = None;
        self.cache.vrr_selected = None;

        let selected_scale = DPI_SCALES
            .iter()
            .position(|scale| self.config.scale <= *scale)
            .unwrap_or(DPI_SCALES.len() - 1);

        self.adjusted_scale = ((self.config.scale % 25).min(20) as f32 / 5.0).round() as u32 * 5;
        self.cache.scale_selected = Some(if self.adjusted_scale != 0 && selected_scale > 0 {
            selected_scale - 1
        } else {
            selected_scale
        });

        if let Some(current_mode_id) = output.current {
            for (mode_id, mode) in output
                .modes
                .iter()
                .filter_map(|&id| self.list.modes.get(id).map(|m| (id, m)))
            {
                let refresh_rates = self.cache.modes.entry(mode.size).or_default();

                refresh_rates.push(mode.refresh_rate);

                if current_mode_id == mode_id {
                    self.cache.refresh_rate_selected = Some(refresh_rates.len() - 1);
                    self.cache.resolution_selected = Some(self.cache.modes.len() - 1);
                    self.config.resolution = Some(mode.size);
                    self.config.refresh_rate = Some(mode.refresh_rate);
                }
            }
        }

        self.cache.resolution_selected = self
            .cache.modes.keys().rev()
            .position(|&resolution| Some(resolution) == self.config.resolution);

        for (&resolution, rates) in self.cache.modes.iter().rev() {
            self.cache
                .resolutions
                .push(format!("{}x{}", resolution.0, resolution.1));
            if Some(resolution) == self.config.resolution {
                cache_rates(&mut self.cache.refresh_rates, rates);
            }
        }

        if let Some(state) = output.adaptive_sync {
            match output.adaptive_sync_availability {
                Some(AdaptiveSyncAvailability::Supported) => {
                    self.cache.vrr_modes = vec![
                        fl!("vrr", "force"),
                        fl!("vrr", "auto"),
                        fl!("vrr", "disabled"),
                    ];
                    self.cache.vrr_selected = match state {
                        AdaptiveSyncState::Always => Some(0),
                        AdaptiveSyncState::Auto => Some(1),
                        AdaptiveSyncState::Disabled => Some(2),
                    };
                }
                Some(AdaptiveSyncAvailability::RequiresModeset) => {
                    self.cache.vrr_modes = vec![fl!("vrr", "enabled"), fl!("vrr", "disabled")];
                    self.cache.vrr_selected = match state {
                        AdaptiveSyncState::Always | AdaptiveSyncState::Auto => Some(0),
                        AdaptiveSyncState::Disabled => Some(1),
                    };
                }
                _ => {}
            }
        }

        self.mirror_menu.clear();

        self.mirror_menu.insert(widget::dropdown::multi::list(
            None,
            vec![(fl!("mirroring", "dont"), Mirroring::Disable)],
        ));

        self.mirror_menu.insert(widget::dropdown::multi::list(
            None,
            self.list
                .outputs
                .iter()
                .filter(|&(other_id, _)| other_id != output_id)
                .map(|(other_id, other_output)| {
                    let display = crate::utils::display_name(&other_output.name, &other_output.model);
                    (
                        fl!("mirroring", "project", display = display.as_str()),
                        Mirroring::Project(other_id),
                    )
                })
                .collect::<Vec<_>>(),
        ));

        self.mirror_menu.insert(widget::dropdown::multi::list(
            None,
            self.list
                .outputs
                .iter()
                .filter(|&(other_id, _)| other_id != output_id)
                .map(|(other_id, other_output)| {
                    let display = crate::utils::display_name(&other_output.name, &other_output.model);
                    (
                        fl!("mirroring", "mirror", display = display.as_str()),
                        Mirroring::Mirror(other_id),
                    )
                })
                .collect::<Vec<_>>(),
        ));

        self.mirror_menu.selected = self
            .mirror_map
            .get(output_id)
            .map(|id| Mirroring::Mirror(*id));

        self.show_display_options = self.mirror_menu.selected.is_none();

        if self.mirror_menu.selected.is_none() {
            self.mirror_menu.selected = self
                .mirror_map
                .iter()
                .find(|&(_, mirrored_id)| *mirrored_id == output_id)
                .map(|(projected_id, _)| Mirroring::Project(projected_id));
        }

        if self.mirror_menu.selected.is_none() {
            // If mirror menu is not set, set it to don't mirror.
            self.mirror_menu.selected = Some(Mirroring::Disable);
        }
    }

    /// Change display orientation.
    pub fn set_orientation(&mut self, transform: Transform) -> Task<app::Message> {
        let request = Randr::Transform(transform);

        let mut tasks = Vec::with_capacity(2);
        tasks.push(match self.cache.orientation_selected {
            Some(orientation) => self.set_dialog(
                Randr::Transform(match orientation {
                    1 => Transform::Rotate90,
                    2 => Transform::Rotate180,
                    3 => Transform::Rotate270,
                    _ => Transform::Normal,
                }),
                &request,
            ),
            None => Task::none(),
        });

        let Some(output) = self.list.outputs.get(self.active_display) else {
            return Task::none();
        };

        self.cache.orientation_selected = match transform {
            Transform::Normal => Some(0),
            Transform::Rotate90 => Some(1),
            Transform::Rotate180 => Some(2),
            _ => Some(3),
        };

        tasks.push(self.exec_randr(output, Randr::Transform(transform)));

        Task::batch(tasks)
    }

    /// Changes the position of the display.
    pub fn set_position(&mut self, display: &str, x: i32, y: i32) -> Task<app::Message> {
        let Some(output) = self
            .list
            .outputs
            .values_mut()
            .find(|output| output.name == display)
        else {
            self.error = Some(fl!("display", "layout-changed"));
            return Task::none();
        };

        if !self.arrangement_busy && self.dialog.is_none() {
            output.position = (x, y);
            self.error = None;
        }
        Task::none()
    }

    /// Changes the refresh rate of the active display.
    pub fn set_refresh_rate(&mut self, option: usize) -> Task<app::Message> {
        let Some(output) = self.list.outputs.get(self.active_display) else {
            return Task::none();
        };

        if let Some(ref resolution) = self.config.resolution
            && let Some(rates) = self.cache.modes.get(resolution)
            && let Some(&rate) = rates.get(option)
        {
            self.cache.refresh_rate_selected = Some(option);
            self.config.refresh_rate = Some(rate);
            return self.exec_randr(output, Randr::RefreshRate(rate));
        }

        Task::none()
    }

    /// Changes the variable refresh rate mode of the active display.
    pub fn set_vrr(&mut self, option: usize) -> Task<app::Message> {
        let Some(output) = self.list.outputs.get(self.active_display) else {
            return Task::none();
        };

        let mode = match output.adaptive_sync_availability {
            Some(AdaptiveSyncAvailability::Supported) => match option {
                0 => AdaptiveSyncState::Always,
                1 => AdaptiveSyncState::Auto,
                2 => AdaptiveSyncState::Disabled,
                _ => return Task::none(),
            },
            Some(AdaptiveSyncAvailability::RequiresModeset) => match option {
                0 => AdaptiveSyncState::Always,
                1 => AdaptiveSyncState::Disabled,
                _ => return Task::none(),
            },
            _ => return Task::none(),
        };

        self.cache.vrr_selected = Some(option);
        self.config.vrr = Some(mode);
        self.exec_randr(output, Randr::VariableRefreshRate(mode))
    }

    /// Change the resolution of the active display.
    pub fn set_resolution(&mut self, option: usize) -> Task<app::Message> {
        let mut tasks = Vec::with_capacity(2);

        let Some(output) = self.list.outputs.get(self.active_display) else {
            return Task::none();
        };

        let Some((&resolution, rates)) = self.cache.modes.iter().rev().nth(option) else {
            return Task::none();
        };

        self.cache.refresh_rates.clear();
        cache_rates(&mut self.cache.refresh_rates, rates);

        let Some(&rate) = rates.first() else {
            return Task::none();
        };

        let request = Randr::Resolution(resolution.0, resolution.1);
        let mut revert_request = request;
        if let Some(resolution) = self.config.resolution {
            revert_request = Randr::Resolution(resolution.0, resolution.1);
        }

        self.config.refresh_rate = Some(rate);
        self.config.resolution = Some(resolution);
        self.cache.refresh_rate_selected = Some(0);
        self.cache.resolution_selected = Some(option);
        tasks.push(self.exec_randr(output, Randr::Resolution(resolution.0, resolution.1)));
        tasks.push(self.set_dialog(revert_request, &request));

        Task::batch(tasks)
    }

    /// Set the scale of the active display.
    pub fn set_scale(&mut self, option: usize) -> Task<app::Message> {
        let Some(output) = self.list.outputs.get_mut(self.active_display) else {
            return Task::none();
        };

        let mut tasks = Vec::with_capacity(2);

        let scale = (option * 25 + 50) as u32 + self.adjusted_scale.min(20);
        let revert_request = match self.dialog {
            Some(Randr::Scale(old_scale)) => Randr::Scale(old_scale),
            _ => Randr::Scale(self.config.scale),
        };
        let request = Randr::Scale(scale);

        self.cache.scale_selected = Some(option);
        if self.config.scale != scale {
            self.config.scale = scale;
            output.scale = f64::from(scale) / 100.0;
            let output = &self.list.outputs[self.active_display];
            tasks.push(self.exec_randr(output, request));
            tasks.push(self.set_dialog(revert_request, &request));
        }
        Task::batch(tasks)
    }

    /// Enables or disables the active display.
    pub fn toggle_display(&mut self, enable: bool) -> Task<app::Message> {
        let mut tasks = Vec::with_capacity(2);
        let request = Randr::Toggle(enable);

        let Some(output) = self.list.outputs.get_mut(self.active_display) else {
            return Task::none();
        };

        let revert_request = Randr::Toggle(output.enabled);
        let current_request = request;

        output.enabled = enable;

        let output = &self.list.outputs[self.active_display];
        tasks.push(self.exec_randr(output, request));
        tasks.push(self.set_dialog(revert_request, &current_request));
        Task::batch(tasks)
    }

    /// Applies a display configuration via `cosmic-randr`.
    fn exec_randr(&self, output: &Output, request: Randr) -> Task<app::Message> {
        let mut tasks = Vec::with_capacity(2);

        // Removes the dialog if no change is being made
        if Some(request) == self.dialog {
            tasks.push(cosmic::task::message(app::Message::from(
                Message::DialogComplete,
            )));
        }

        let name = &*output.name;
        let current = output.current.and_then(|id| self.list.modes.get(id));
        let (mut width, mut height, mut refresh) = current.map_or((0, 0, 0), |mode| {
            (mode.size.0, mode.size.1, mode.refresh_rate)
        });
        let (x, y) = output.position;
        let mut scale = output.scale;
        let mut transform = output.transform.unwrap_or(Transform::Normal);
        let mut settings = serde_json::json!({ "output": name });

        match request {
            Randr::Mirror(from_id) => {
                let Some(from_output) = self.list.outputs.get(from_id) else {
                    return Task::none();
                };
                settings["mirror"] = from_output.name.clone().into();
            }
            Randr::Arrangement => return Task::none(),
            Randr::RefreshRate(rate) => refresh = rate,
            Randr::VariableRefreshRate(mode) => {
                let vrr = match mode {
                    AdaptiveSyncState::Disabled => 0,
                    AdaptiveSyncState::Always => 1,
                    AdaptiveSyncState::Auto => 2,
                };
                settings["vrr"] = vrr.into();
            }
            Randr::Resolution(new_width, new_height) => (width, height) = (new_width, new_height),
            Randr::Scale(new_scale) => scale = f64::from(new_scale) / 100.0,
            Randr::Toggle(enable) => {
                settings["disabled"] = (!enable).into();
                if enable {
                    settings["mirror"] = String::new().into();
                }
            }
            Randr::Transform(new_transform) => transform = new_transform,
        }

        let scale = clean_scale(scale, width, height);
        if request != Randr::Toggle(false) {
            let mode = if width == 0 {
                "preferred".to_owned()
            } else {
                format!("{width}x{height}@{}.{:03}", refresh / 1000, refresh % 1000)
            };
            settings["mode"] = mode.into();
            settings["position"] = format!("{x}x{y}").into();
            settings["scale"] = scale.to_string().into();
            settings["transform"] =
                crate::display_settings::transform_to_hyprland(transform).into();
        }

        tasks.push(cosmic::task::future(async move {
            let result = crate::display_settings::apply_monitor_config(settings).await;
            app::Message::from(Message::RandrResult(Arc::new(result)))
        }));
        Task::batch(tasks)
    }
}

/// Snaps `scale` to the nearest 1/120 step that divides the mode evenly, matching
/// Hyprland's scale check so it never rejects the value with an error overlay.
fn clean_scale(scale: f64, width: u32, height: u32) -> f64 {
    if width == 0 || height == 0 {
        return scale;
    }
    let base = (scale * 120.0).round();
    let clean = |steps: f64| {
        let s = steps / 120.0;
        let (w, h) = (f64::from(width) / s, f64::from(height) / s);
        s > 0.0 && w == w.round() && h == h.round()
    };
    if clean(base) {
        return base / 120.0;
    }
    for i in 1..90 {
        let i = f64::from(i);
        if clean(base + i) {
            return (base + i) / 120.0;
        }
        if clean(base - i) {
            return (base - i) / 120.0;
        }
    }
    scale
}

/// View for the display arrangement section.
pub fn display_arrangement() -> Section<crate::pages::Message> {
    crate::slab!(descriptions {
        _display_arrangement = fl!("display", "arrangement");
        display_arrangement_desc = fl!("display", "arrangement-desc");
    });

    Section::default()
        .title(fl!("display", "arrangement"))
        .descriptions(descriptions)
        // Show section when there is more than 1 display
        .show_while::<Page>(|page| page.list.outputs.len() > 1)
        .view::<Page>(move |_binder, page, section| {
            let descriptions = &section.descriptions;
            let cosmic::cosmic_theme::Spacing {
                space_xxs, space_m, ..
            } = cosmic::theme::spacing();

            column::with_capacity(3)
                .push(
                    text::body(&descriptions[display_arrangement_desc])
                        .apply(container)
                        .padding([space_xxs, space_m]),
                )
                .push({
                    Arrangement::new(&page.list, &page.display_tabs)
                        .on_select(|id| pages::Message::Displays(Message::Display(id)))
                        .on_drag(|dragging| {
                            pages::Message::Displays(Message::ArrangementDragging(dragging))
                        })
                        .interactive(!page.arrangement_busy && page.dialog.is_none())
                        .on_placement(|name, x, y| {
                            pages::Message::Displays(Message::Position(name, x, y))
                        })
                        .apply(container)
                        .center_x(Length::Fill)
                })
                .push(
                    widget::row::with_capacity(3)
                        .push(widget::space().width(Length::Fill))
                        .push(
                            crate::widget::standard_button(fl!("display", "discard")).on_press_maybe(
                                (page.arrangement_dirty()
                                    && !page.arrangement_busy
                                    && page.dialog.is_none())
                                .then_some(pages::Message::Displays(Message::DiscardArrangement)),
                            ),
                        )
                        .push(
                            crate::widget::suggested_button(fl!("display", "apply")).on_press_maybe(
                                (page.arrangement_dirty()
                                    && !page.arrangement_busy
                                    && page.dialog.is_none())
                                .then_some(pages::Message::Displays(Message::ApplyArrangement)),
                            ),
                        )
                        .spacing(space_m)
                        .apply(container)
                        .padding(space_m),
                )
                .apply(container)
                .class(crate::theme::section_card())
                .width(Length::Fill)
                .into()
        })
}

/// View for the display configuration section.
pub fn display_configuration() -> Section<crate::pages::Message> {
    crate::slab!(descriptions {
        _display = fl!("display");
        refresh_rate = fl!("display", "refresh-rate");
        vrr = fl!("vrr");
        resolution = fl!("display", "resolution");
        scale = fl!("display", "scale");
        additional_scale_options = fl!("display", "additional-scale-options");
        orientation = fl!("orientation");
        enable_label = fl!("display", "enable");
        primary_label = fl!("display", "primary");
        options_label = fl!("display", "options");
        mirroring_label = fl!("mirroring");
    });

    Section::default()
        .descriptions(descriptions)
        .view::<Page>(move |_binder, page, section| {
            let descriptions = &section.descriptions;

            if page.list.outputs.is_empty()
                && let Some(error) = page.error.as_deref()
            {
                return text::body(error)
                    .apply(Element::from)
                    .map(crate::pages::Message::Displays);
            }

            let Some(&active_id) = page.display_tabs.active_data::<OutputKey>() else {
                return widget::space().into();
            };

            let active_output = &page.list.outputs[active_id];
            let primary_id = page
                .list
                .outputs
                .iter()
                .find_map(|(id, output)| (output.name == page.primary_display).then_some(id));

            let display_options = (page.show_display_options && active_output.enabled).then(|| {
                let mut items = vec![
                    widget::settings::item(
                        &descriptions[resolution],
                        dropdown::popup_dropdown(
                            &page.cache.resolutions,
                            page.cache.resolution_selected,
                            Message::Resolution,
                            cosmic::iced::window::Id::RESERVED,
                            Message::Surface,
                            |a| {
                                crate::app::Message::PageMessage(crate::pages::Message::Displays(a))
                            },
                        ),
                    ),
                    widget::settings::item(
                        &descriptions[refresh_rate],
                        dropdown::popup_dropdown(
                            &page.cache.refresh_rates,
                            page.cache.refresh_rate_selected,
                            Message::RefreshRate,
                            cosmic::iced::window::Id::RESERVED,
                            Message::Surface,
                            |a| {
                                crate::app::Message::PageMessage(crate::pages::Message::Displays(a))
                            },
                        ),
                    ),
                ];

                if let Some(vrr_selected) = page.cache.vrr_selected {
                    items.push(widget::settings::item(
                        &descriptions[vrr],
                        dropdown::popup_dropdown(
                            &page.cache.vrr_modes,
                            Some(vrr_selected),
                            Message::VariableRefreshRate,
                            cosmic::iced::window::Id::RESERVED,
                            Message::Surface,
                            |a| {
                                crate::app::Message::PageMessage(crate::pages::Message::Displays(a))
                            },
                        ),
                    ));
                }

                items.extend(vec![
                    widget::settings::item(
                        &descriptions[scale],
                        dropdown::popup_dropdown(
                            DPI_SCALE_LABELS.as_slice(),
                            page.cache.scale_selected,
                            Message::Scale,
                            cosmic::iced::window::Id::RESERVED,
                            Message::Surface,
                            |a| {
                                crate::app::Message::PageMessage(crate::pages::Message::Displays(a))
                            },
                        ),
                    ),
                    widget::settings::item(
                        &descriptions[additional_scale_options],
                        widget::spin_button(
                            format!("{}%", page.adjusted_scale),
                            &descriptions[additional_scale_options],
                            page.adjusted_scale,
                            5,
                            0,
                            20,
                            Message::AdjustScale,
                        ),
                    ),
                    widget::settings::item(
                        &descriptions[orientation],
                        dropdown::popup_dropdown(
                            &page.cache.orientations,
                            page.cache.orientation_selected,
                            |id| {
                                Message::Orientation(match id {
                                    0 => Transform::Normal,
                                    1 => Transform::Rotate90,
                                    2 => Transform::Rotate180,
                                    _ => Transform::Rotate270,
                                })
                            },
                            cosmic::iced::window::Id::RESERVED,
                            Message::Surface,
                            |a| {
                                crate::app::Message::PageMessage(crate::pages::Message::Displays(a))
                            },
                        ),
                    ),
                ]);

                items
            });

            let mut content = column::with_capacity(2).spacing(cosmic::theme::spacing().space_xs);

            if page.list.outputs.len() > 1 {
                let display_switcher = tab_bar::horizontal(&page.display_tabs)
                    .button_alignment(Alignment::Center)
                    .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
                    .on_activate(Message::Display);

                let mut display_enable = if page
                    // Don't allow disabling display if it's the only active
                    .list
                    .outputs
                    .values()
                    .filter(|display| display.enabled)
                    .count()
                    > 1
                    || !active_output.enabled
                {
                    let mut column = crate::widget::yuos_list_column().add(
                        widget::settings::item::builder(&descriptions[enable_label])
                            .toggler(active_output.enabled, Message::DisplayToggle),
                    );
                    if active_output.enabled {
                        column = column.add(
                            widget::settings::item::builder(&descriptions[primary_label]).radio(
                                active_id,
                                primary_id,
                                Message::PrimaryDisplay,
                            ),
                        );
                    }
                    column.add(widget::settings::item(
                        &descriptions[mirroring_label],
                        widget::dropdown::multi::dropdown(&page.mirror_menu, Message::Mirroring),
                    ))
                } else {
                    crate::widget::yuos_list_column()
                };

                if let Some(items) = display_options {
                    for item in items {
                        display_enable = display_enable.add(item);
                    }
                }

                content = content.push(display_switcher).push(display_enable);
            } else {
                content = content
                    .push(text::heading(&descriptions[options_label]))
                    .push_maybe(display_options.map(|items| {
                        let mut column = crate::widget::yuos_list_column();
                        for item in items {
                            column = column.add(item);
                        }
                        column
                    }));
            }

            content
                .push_maybe(page.error.as_deref().map(text::body))
                .apply(Element::from)
                .map(pages::Message::Displays)
        })
}

fn is_internal(name: &str) -> bool {
    ["eDP-", "LVDS-", "DSI-"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

fn same_displays(before: &List, after: &List) -> bool {
    let modes = |list: &List, output: &Output| {
        output
            .modes
            .iter()
            .filter_map(|key| list.modes.get(*key))
            .map(|mode| (mode.size, mode.refresh_rate, mode.preferred))
            .collect::<Vec<_>>()
    };
    before.outputs.len() == after.outputs.len()
        && before.outputs.values().all(|a| {
            after.outputs.values().any(|b| {
                a.name == b.name
                    && a.enabled == b.enabled
                    && a.model == b.model
                    && a.make == b.make
                    && a.physical == b.physical
                    && a.mirroring == b.mirroring
                    && a.position == b.position
                    && a.scale == b.scale
                    && a.transform == b.transform
                    && a.adaptive_sync == b.adaptive_sync
                    && a.current == b.current
                    && modes(before, a) == modes(after, b)
            })
        })
}

fn cache_rates(cached_rates: &mut Vec<String>, rates: &[u32]) {
    cached_rates.clear();

    #[inline]
    fn round(rate: &u32) -> u32 {
        (*rate as f32 / 1000.0).round() as u32
    }

    #[inline]
    fn format_dec(rate: &u32) -> String {
        format!("{:>3}.{:02} Hz", rate / 1000, rate % 1000)
    }

    for (i, rate) in rates.iter().enumerate() {
        let prev = match i.checked_sub(1) {
            Some(i) => rates.get(i),
            None => None,
        };

        match (prev, rates.get(i + 1)) {
            (None, None) => cached_rates.push(format!("{} Hz", round(rate))),
            (None, Some(next)) => {
                if round(rate) == round(next) {
                    cached_rates.push(format_dec(rate))
                } else {
                    cached_rates.push(format!("{} Hz", round(rate)))
                }
            }
            (Some(prev), None) => {
                if round(rate) == round(prev) {
                    cached_rates.push(format_dec(rate))
                } else {
                    cached_rates.push(format!("{} Hz", round(rate)))
                }
            }
            (Some(prev), Some(next)) => {
                if round(rate) == round(prev) || round(rate) == round(next) {
                    cached_rates.push(format_dec(rate))
                } else {
                    cached_rates.push(format!("{} Hz", round(rate)))
                }
            }
        }
    }
}

pub async fn on_enter() -> crate::pages::Message {
    let randr_fut = crate::display_settings::list();

    crate::pages::Message::Displays(Message::Update {
        randr: Arc::new(randr_fut.await),
    })
}

#[cfg(test)]
include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/test/unit/pages/display.rs"
));
