// SPDX-License-Identifier: GPL-3.0-only

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use cosmic::app::{Core, Task};
use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::core::text::{Ellipsize, EllipsizeHeightLimit};
use cosmic::iced::keyboard::{Event as KeyEvent, Key, key::Named};
use cosmic::iced::widget::{Column, canvas, column, container, mouse_area, row, scrollable, stack};
use cosmic::iced::{Alignment, Color, Event, Length, Subscription, event, time, window};
use cosmic::widget::space::horizontal as horizontal_space;
use cosmic::widget::{button, icon, text, text_input};
use cosmic::{Application, ApplicationExt, Element, action, font, theme};
use yuos_sdk::process::{self, ProcessDetail, ProcessEntry, ProcessSnapshot, Signal};

use crate::charts::{CpuLoadGraph, DualRateGraph, PressureGraph};
use crate::fl;
use crate::theme as ui;

const HISTORY_LEN: usize = 60;
const REFRESH_MS: u64 = 1500;

const APP_ICON_SVG: &[u8] = include_bytes!("../data/com.yuos.Monitor.svg");
const WINDOW_MINIMIZE_SVG: &[u8] = include_bytes!("../res/icons/window-minimize-symbolic.svg");
const WINDOW_MAXIMIZE_SVG: &[u8] = include_bytes!("../res/icons/window-maximize-symbolic.svg");
const WINDOW_RESTORE_SVG: &[u8] = include_bytes!("../res/icons/window-restore-symbolic.svg");
const WINDOW_CLOSE_SVG: &[u8] = include_bytes!("../res/icons/window-close-symbolic.svg");

// macOS Activity Monitor toolbar symbolic icons
const ICON_STOP: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><polygon points="7.86 2 16.14 2 22 7.86 22 16.14 16.14 22 7.86 22 2 16.14 2 7.86 7.86 2"/><line x1="15" y1="9" x2="9" y2="15"/><line x1="9" y1="9" x2="15" y2="15"/></svg>"#;
const ICON_INFO: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/></svg>"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Cpu,
    Memory,
    Energy,
    Disk,
    Network,
}

impl Tab {
    const ALL: [Tab; 5] = [
        Tab::Cpu,
        Tab::Memory,
        Tab::Energy,
        Tab::Disk,
        Tab::Network,
    ];

    fn label(self) -> String {
        match self {
            Tab::Cpu => fl!("tab-cpu"),
            Tab::Memory => fl!("memory"),
            Tab::Energy => fl!("energy"),
            Tab::Disk => fl!("disk"),
            Tab::Network => fl!("network"),
        }
    }

    fn default_sort(self) -> SortKey {
        match self {
            Tab::Cpu => SortKey::Cpu,
            Tab::Memory => SortKey::Memory,
            Tab::Energy => SortKey::Energy,
            Tab::Disk => SortKey::DiskWrite,
            Tab::Network => SortKey::Fds,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Cpu,
    CpuTime,
    Threads,
    Memory,
    PrivateMem,
    SharedMem,
    Swap,
    Energy,
    DiskRead,
    DiskWrite,
    DiskReadRate,
    DiskWriteRate,
    Fds,
    Pid,
    User,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectorTab {
    Memory,
    Statistics,
    OpenFiles,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    App(String),
    Process(u32),
}

#[derive(Debug, Clone)]
pub struct QuitTarget {
    pub title: String,
    pub subtitle: String,
    pub pids: Vec<u32>,
}

struct AppGroup<'a> {
    name: String,
    lead_pid: u32,
    user: String,
    cpu_pct: f32,
    cpu_time_secs: f64,
    threads: u32,
    rss_bytes: u64,
    private_bytes: u64,
    shared_bytes: u64,
    swap_bytes: u64,
    energy_impact: f32,
    io_read_bytes: u64,
    io_write_bytes: u64,
    io_read_bps: u64,
    io_write_bps: u64,
    fds: u32,
    children: Vec<&'a ProcessEntry>,
}

#[derive(Debug, Clone)]
pub enum Message {
    Noop,
    WindowDrag,
    WindowMinimize,
    WindowToggleMaximize,
    WindowClose,
    Tick,
    SnapshotLoaded(Result<ProcessSnapshot, String>),
    SelectTab(Tab),
    SearchChanged(String),
    SortBy(SortKey),
    SelectApp(String),
    ToggleAppExpand(String),
    ToggleAppsSection,
    ToggleBackgroundSection,
    SelectPid(u32),
    OpenQuitModal,
    OpenInspector,
    SelectInspectorTab(InspectorTab),
    CloseModal,
    SendSignals(Vec<u32>, Signal),
    SignalFinished(Result<(Vec<u32>, Signal), String>),
    EscapePressed,
    DeletePressed,
}

pub struct MonitorApp {
    core: Core,
    tab: Tab,
    search: String,
    sort_key: SortKey,
    sort_desc: bool,
    snapshot: ProcessSnapshot,
    selection: Option<Selection>,
    last_click: Option<(Selection, Instant)>,
    show_apps: bool,
    show_background: bool,
    expanded_apps: HashSet<String>,
    quit_modal: Option<QuitTarget>,
    inspector_pid: Option<u32>,
    inspector_tab: InspectorTab,
    inspector_detail: Option<ProcessDetail>,
    notice: Option<String>,
    cpu_history: VecDeque<(f32, f32)>,
    mem_history: VecDeque<f32>,
    energy_history: VecDeque<f32>,
    disk_history: VecDeque<(f32, f32)>,
    net_history: VecDeque<(f32, f32)>,
}

fn sym_icon(bytes: &'static [u8], size: u16) -> icon::Icon {
    icon::icon(icon::from_svg_bytes(bytes).symbolic(true)).size(size)
}

async fn fetch_snapshot(detail_pid: Option<u32>) -> Result<ProcessSnapshot, String> {
    tokio::task::spawn_blocking(move || process::snapshot(detail_pid).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

async fn send_process_signals(pids: Vec<u32>, sig: Signal) -> Result<(Vec<u32>, Signal), String> {
    tokio::task::spawn_blocking(move || {
        let mut first_err: Option<String> = None;
        let mut any_ok = false;
        for &pid in &pids {
            match process::signal(pid, sig) {
                Ok(()) => any_ok = true,
                // The password prompt was closed: stop here, nothing to report.
                Err(e) if e.is_denied() => return Ok((Vec::new(), sig)),
                Err(e) => {
                    if first_err.is_none() {
                        first_err = Some(e.to_string());
                    }
                }
            }
        }
        if any_ok || first_err.is_none() {
            Ok((pids, sig))
        } else {
            Err(first_err.unwrap_or_else(|| fl!("error-signal")))
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

fn push_capped<T>(q: &mut VecDeque<T>, item: T) {
    if q.len() >= HISTORY_LEN {
        q.pop_front();
    }
    q.push_back(item);
}

fn process_matches(p: &ProcessEntry, q: &str) -> bool {
    if q.is_empty() {
        return true;
    }
    p.name.to_ascii_lowercase().contains(q)
        || p.comm.to_ascii_lowercase().contains(q)
        || p.user.to_ascii_lowercase().contains(q)
        || p.pid.to_string().contains(q)
        || p.cmdline.to_ascii_lowercase().contains(q)
        || p.app_name
            .as_deref()
            .is_some_and(|a| a.to_ascii_lowercase().contains(q))
}

impl MonitorApp {
    fn sort_processes(&self, list: &mut [&ProcessEntry]) {
        list.sort_by(|a, b| {
            let ord = match self.sort_key {
                SortKey::Name => a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()),
                SortKey::Cpu => a.cpu_pct.total_cmp(&b.cpu_pct),
                SortKey::CpuTime => a.cpu_time_secs.total_cmp(&b.cpu_time_secs),
                SortKey::Threads => a.threads.cmp(&b.threads),
                SortKey::Memory => a.rss_bytes.cmp(&b.rss_bytes),
                SortKey::PrivateMem => a.private_bytes.cmp(&b.private_bytes),
                SortKey::SharedMem => a.shared_bytes.cmp(&b.shared_bytes),
                SortKey::Swap => a.swap_bytes.cmp(&b.swap_bytes),
                SortKey::Energy => a.energy_impact.total_cmp(&b.energy_impact),
                SortKey::DiskRead => a.io_read_bytes.cmp(&b.io_read_bytes),
                SortKey::DiskWrite => a.io_write_bytes.cmp(&b.io_write_bytes),
                SortKey::DiskReadRate => a.io_read_bps.cmp(&b.io_read_bps),
                SortKey::DiskWriteRate => a.io_write_bps.cmp(&b.io_write_bps),
                SortKey::Fds => a.fds.cmp(&b.fds),
                SortKey::Pid => a.pid.cmp(&b.pid),
                SortKey::User => a.user.cmp(&b.user),
            };
            let ord = if self.sort_desc { ord.reverse() } else { ord };
            ord.then_with(|| a.pid.cmp(&b.pid))
        });
    }

    fn build_groups(&self) -> (Vec<AppGroup<'_>>, Vec<&ProcessEntry>) {
        let q = self.search.trim().to_ascii_lowercase();
        let mut by_app: BTreeMap<String, Vec<&ProcessEntry>> = BTreeMap::new();
        let mut background: Vec<&ProcessEntry> = Vec::new();

        for p in &self.snapshot.processes {
            if p.is_gui {
                let key = p
                    .app_name
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .or(p.yuos_app_id.as_deref())
                    .unwrap_or(&p.name)
                    .to_string();
                by_app.entry(key).or_default().push(p);
            } else if process_matches(p, &q) {
                background.push(p);
            }
        }

        let mut apps: Vec<AppGroup<'_>> = Vec::with_capacity(by_app.len());
        for (name, mut children) in by_app {
            if !q.is_empty()
                && !name.to_ascii_lowercase().contains(&q)
                && !children.iter().any(|p| process_matches(p, &q))
            {
                continue;
            }
            let pid_set: HashSet<u32> = children.iter().map(|p| p.pid).collect();
            let lead = children
                .iter()
                .copied()
                .filter(|p| !pid_set.contains(&p.ppid))
                .max_by_key(|p| p.rss_bytes)
                .or_else(|| children.iter().copied().max_by_key(|p| p.rss_bytes))
                .unwrap();

            let mut group = AppGroup {
                name,
                lead_pid: lead.pid,
                user: lead.user.clone(),
                cpu_pct: 0.0,
                cpu_time_secs: 0.0,
                threads: 0,
                rss_bytes: 0,
                private_bytes: 0,
                shared_bytes: 0,
                swap_bytes: 0,
                energy_impact: 0.0,
                io_read_bytes: 0,
                io_write_bytes: 0,
                io_read_bps: 0,
                io_write_bps: 0,
                fds: 0,
                children: Vec::new(),
            };
            for p in &children {
                group.cpu_pct += p.cpu_pct;
                group.cpu_time_secs += p.cpu_time_secs;
                group.threads = group.threads.saturating_add(p.threads);
                group.rss_bytes = group.rss_bytes.saturating_add(p.rss_bytes);
                group.private_bytes = group.private_bytes.saturating_add(p.private_bytes);
                group.shared_bytes = group.shared_bytes.saturating_add(p.shared_bytes);
                group.swap_bytes = group.swap_bytes.saturating_add(p.swap_bytes);
                group.energy_impact += p.energy_impact;
                group.io_read_bytes = group.io_read_bytes.saturating_add(p.io_read_bytes);
                group.io_write_bytes = group.io_write_bytes.saturating_add(p.io_write_bytes);
                group.io_read_bps = group.io_read_bps.saturating_add(p.io_read_bps);
                group.io_write_bps = group.io_write_bps.saturating_add(p.io_write_bps);
                group.fds = group.fds.saturating_add(p.fds);
            }
            self.sort_processes(&mut children);
            group.children = children;
            apps.push(group);
        }

        apps.sort_by(|a, b| {
            let ord = match self.sort_key {
                SortKey::Name => a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()),
                SortKey::Cpu => a.cpu_pct.total_cmp(&b.cpu_pct),
                SortKey::CpuTime => a.cpu_time_secs.total_cmp(&b.cpu_time_secs),
                SortKey::Threads => a.threads.cmp(&b.threads),
                SortKey::Memory => a.rss_bytes.cmp(&b.rss_bytes),
                SortKey::PrivateMem => a.private_bytes.cmp(&b.private_bytes),
                SortKey::SharedMem => a.shared_bytes.cmp(&b.shared_bytes),
                SortKey::Swap => a.swap_bytes.cmp(&b.swap_bytes),
                SortKey::Energy => a.energy_impact.total_cmp(&b.energy_impact),
                SortKey::DiskRead => a.io_read_bytes.cmp(&b.io_read_bytes),
                SortKey::DiskWrite => a.io_write_bytes.cmp(&b.io_write_bytes),
                SortKey::DiskReadRate => a.io_read_bps.cmp(&b.io_read_bps),
                SortKey::DiskWriteRate => a.io_write_bps.cmp(&b.io_write_bps),
                SortKey::Fds => a.fds.cmp(&b.fds),
                SortKey::Pid => a.lead_pid.cmp(&b.lead_pid),
                SortKey::User => a.user.cmp(&b.user),
            };
            let ord = if self.sort_desc { ord.reverse() } else { ord };
            ord.then_with(|| a.lead_pid.cmp(&b.lead_pid))
        });

        self.sort_processes(&mut background);
        (apps, background)
    }

    fn selected_quit_target(&self) -> Option<QuitTarget> {
        match self.selection.as_ref()? {
            Selection::Process(pid) => {
                let p = self.snapshot.processes.iter().find(|p| p.pid == *pid)?;
                Some(QuitTarget {
                    title: p.name.clone(),
                    subtitle: format!("PID {}", p.pid),
                    pids: vec![p.pid],
                })
            }
            Selection::App(name) => {
                let pids: Vec<u32> = self
                    .snapshot
                    .processes
                    .iter()
                    .filter(|p| {
                        p.is_gui
                            && p.app_name
                                .as_deref()
                                .filter(|s| !s.is_empty())
                                .or(p.yuos_app_id.as_deref())
                                .unwrap_or(&p.name)
                                == name
                    })
                    .map(|p| p.pid)
                    .collect();
                if pids.is_empty() {
                    return None;
                }
                let subtitle = if pids.len() == 1 {
                    format!("PID {}", pids[0])
                } else {
                    fl!("process-count", count = pids.len())
                };
                Some(QuitTarget {
                    title: name.clone(),
                    subtitle,
                    pids,
                })
            }
        }
    }

    fn selected_lead_pid(&self) -> Option<u32> {
        match self.selection.as_ref()? {
            Selection::Process(pid) => self
                .snapshot
                .processes
                .iter()
                .any(|p| p.pid == *pid)
                .then_some(*pid),
            Selection::App(name) => {
                let (apps, _) = self.build_groups();
                apps.into_iter().find(|g| g.name == *name).map(|g| g.lead_pid)
            }
        }
    }

    fn trigger_refresh(&self) -> Task<Message> {
        let detail_pid = self.inspector_pid;
        Task::perform(fetch_snapshot(detail_pid), |res| {
            action::app(Message::SnapshotLoaded(res))
        })
    }

    fn window_controls(&self) -> Element<'_, Message> {
        let max_svg = if self.core.window.sharp_corners {
            WINDOW_RESTORE_SVG
        } else {
            WINDOW_MAXIMIZE_SVG
        };
        row![
            button::custom(sym_icon(WINDOW_MINIMIZE_SVG, 13))
                .padding([6, 8])
                .class(ui::tool_button())
                .on_press(Message::WindowMinimize),
            button::custom(sym_icon(max_svg, 13))
                .padding([6, 8])
                .class(ui::tool_button())
                .on_press(Message::WindowToggleMaximize),
            button::custom(sym_icon(WINDOW_CLOSE_SVG, 13))
                .padding([6, 8])
                .class(ui::close_window_button())
                .on_press(Message::WindowClose),
        ]
        .spacing(2)
        .align_y(Alignment::Center)
        .into()
    }

    fn toolbar_view(&self) -> Element<'_, Message> {
        let has_sel = self.selected_lead_pid().is_some();

        let title = mouse_area(
            container(
                text::body(fl!("app-title"))
                    .size(13.5)
                    .font(font::semibold()),
            )
            .padding([0, 10, 0, 2]),
        )
        .on_drag(Message::WindowDrag)
        .on_double_click(Message::WindowToggleMaximize);

        let left = row![
            title,
            button::custom(sym_icon(ICON_STOP, 16))
                .padding([6, 8])
                .class(ui::stop_button())
                .on_press_maybe(has_sel.then_some(Message::OpenQuitModal)),
            button::custom(sym_icon(ICON_INFO, 16))
                .padding([6, 8])
                .class(ui::tool_button())
                .on_press_maybe(has_sel.then_some(Message::OpenInspector)),
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        let mut seg_row = row![].spacing(2).align_y(Alignment::Center);
        for t in Tab::ALL {
            let active = t == self.tab;
            let lbl = if active {
                text::body(t.label()).size(12.5).font(font::semibold())
            } else {
                text::body(t.label()).size(12.5)
            };
            seg_row = seg_row.push(
                button::custom(lbl)
                    .padding([5, 13])
                    .class(ui::segment_button(active))
                    .on_press(Message::SelectTab(t)),
            );
        }
        let segmented = container(seg_row)
            .padding(2)
            .class(theme::Container::custom(ui::segmented_track));

        let search_box = text_input::search_input(fl!("search"), &self.search)
            .on_input(Message::SearchChanged)
            .on_clear(Message::SearchChanged(String::new()))
            .width(Length::Fixed(180.0));

        let drag_l = mouse_area(
            container(horizontal_space().width(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .on_drag(Message::WindowDrag)
        .on_double_click(Message::WindowToggleMaximize);

        let drag_r = mouse_area(
            container(horizontal_space().width(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .on_drag(Message::WindowDrag)
        .on_double_click(Message::WindowToggleMaximize);

        let bar = container(
            row![
                left,
                drag_l,
                segmented,
                drag_r,
                search_box,
                container(ui::v_hairline())
                    .height(Length::Fixed(18.0))
                    .padding([0, 6]),
                self.window_controls(),
            ]
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fixed(52.0))
        .padding([0, 10, 0, 12])
        .class(theme::Container::custom(ui::toolbar));

        column![bar, ui::hairline()].into()
    }

    fn header_cell(
        &self,
        title: String,
        key: SortKey,
        width: Length,
        align: Horizontal,
    ) -> Element<'_, Message> {
        let active = self.sort_key == key;
        let label = if active {
            format!("{} {}", title, if self.sort_desc { "▾" } else { "▴" })
        } else {
            title
        };
        let txt = if active {
            text::caption(label)
                .size(11.5)
                .font(font::semibold())
                .align_x(align)
                .width(Length::Fill)
        } else {
            text::caption(label)
                .size(11.5)
                .align_x(align)
                .width(Length::Fill)
        };
        button::custom(txt)
            .width(width)
            .padding([5, 10])
            .class(ui::header_cell_button(active))
            .on_press(Message::SortBy(key))
            .into()
    }

    fn table_header_view(&self) -> Element<'_, Message> {
        let r = match self.tab {
            Tab::Cpu => row![
                self.header_cell(fl!("process-name"), SortKey::Name, Length::FillPortion(4), Horizontal::Left),
                self.header_cell(fl!("cpu-percent"), SortKey::Cpu, Length::Fixed(90.0), Horizontal::Right),
                self.header_cell(fl!("cpu-time"), SortKey::CpuTime, Length::Fixed(100.0), Horizontal::Right),
                self.header_cell(fl!("threads"), SortKey::Threads, Length::Fixed(80.0), Horizontal::Right),
                self.header_cell(fl!("pid"), SortKey::Pid, Length::Fixed(80.0), Horizontal::Right),
                self.header_cell(fl!("user"), SortKey::User, Length::Fixed(110.0), Horizontal::Left),
            ],
            Tab::Memory => row![
                self.header_cell(fl!("process-name"), SortKey::Name, Length::FillPortion(4), Horizontal::Left),
                self.header_cell(fl!("memory"), SortKey::Memory, Length::Fixed(104.0), Horizontal::Right),
                self.header_cell(fl!("private"), SortKey::PrivateMem, Length::Fixed(96.0), Horizontal::Right),
                self.header_cell(fl!("shared"), SortKey::SharedMem, Length::Fixed(96.0), Horizontal::Right),
                self.header_cell(fl!("swap"), SortKey::Swap, Length::Fixed(82.0), Horizontal::Right),
                self.header_cell(fl!("pid"), SortKey::Pid, Length::Fixed(76.0), Horizontal::Right),
                self.header_cell(fl!("user"), SortKey::User, Length::Fixed(104.0), Horizontal::Left),
            ],
            Tab::Energy => row![
                self.header_cell(fl!("process-name"), SortKey::Name, Length::FillPortion(4), Horizontal::Left),
                self.header_cell(fl!("energy-impact"), SortKey::Energy, Length::Fixed(120.0), Horizontal::Right),
                self.header_cell(fl!("cpu-percent"), SortKey::Cpu, Length::Fixed(90.0), Horizontal::Right),
                self.header_cell(fl!("disk-io"), SortKey::DiskWriteRate, Length::Fixed(110.0), Horizontal::Right),
                self.header_cell(fl!("pid"), SortKey::Pid, Length::Fixed(80.0), Horizontal::Right),
                self.header_cell(fl!("user"), SortKey::User, Length::Fixed(110.0), Horizontal::Left),
            ],
            Tab::Disk => row![
                self.header_cell(fl!("process-name"), SortKey::Name, Length::FillPortion(4), Horizontal::Left),
                self.header_cell(fl!("bytes-written"), SortKey::DiskWrite, Length::Fixed(112.0), Horizontal::Right),
                self.header_cell(fl!("bytes-read"), SortKey::DiskRead, Length::Fixed(108.0), Horizontal::Right),
                self.header_cell(fl!("write-rate"), SortKey::DiskWriteRate, Length::Fixed(96.0), Horizontal::Right),
                self.header_cell(fl!("read-rate"), SortKey::DiskReadRate, Length::Fixed(96.0), Horizontal::Right),
                self.header_cell(fl!("pid"), SortKey::Pid, Length::Fixed(76.0), Horizontal::Right),
                self.header_cell(fl!("user"), SortKey::User, Length::Fixed(100.0), Horizontal::Left),
            ],
            Tab::Network => row![
                self.header_cell(fl!("process-name"), SortKey::Name, Length::FillPortion(4), Horizontal::Left),
                self.header_cell(fl!("open-fds"), SortKey::Fds, Length::Fixed(96.0), Horizontal::Right),
                self.header_cell(fl!("cpu-percent"), SortKey::Cpu, Length::Fixed(90.0), Horizontal::Right),
                self.header_cell(fl!("memory"), SortKey::Memory, Length::Fixed(108.0), Horizontal::Right),
                self.header_cell(fl!("pid"), SortKey::Pid, Length::Fixed(80.0), Horizontal::Right),
                self.header_cell(fl!("user"), SortKey::User, Length::Fixed(110.0), Horizontal::Left),
            ],
        };

        column![
            container(r.align_y(Alignment::Center))
                .width(Length::Fill)
                .height(Length::Fixed(28.0))
                .padding([0, 6])
                .class(theme::Container::custom(ui::table_header)),
            ui::hairline(),
        ]
        .into()
    }

    fn metric_cells<'a>(
        &self,
        selected: bool,
        cpu_pct: f32,
        cpu_time_secs: f64,
        threads: u32,
        rss_bytes: u64,
        private_bytes: u64,
        shared_bytes: u64,
        swap_bytes: u64,
        energy_impact: f32,
        io_write_bytes: u64,
        io_read_bytes: u64,
        io_write_bps: u64,
        io_read_bps: u64,
        fds: u32,
        pid: u32,
        user: String,
        name_cell: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let cell = |val: String, width: f32, align: Horizontal, muted: bool| -> Element<'a, Message> {
            let mut t = text::body(val)
                .size(12.5)
                .align_x(align)
                .width(Length::Fixed(width))
                .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)));
            if selected {
                t = t.class(if muted { ui::white_muted_text() } else { ui::white_text() });
            } else if muted {
                t = t.class(ui::secondary_text());
            }
            container(t).padding([0, 10]).into()
        };

        let line = match self.tab {
            Tab::Cpu => row![
                name_cell,
                cell(format!("{:.1}", cpu_pct), 90.0, Horizontal::Right, false),
                cell(fmt_cpu_time(cpu_time_secs), 100.0, Horizontal::Right, true),
                cell(threads.to_string(), 80.0, Horizontal::Right, true),
                cell(pid.to_string(), 80.0, Horizontal::Right, true),
                cell(user, 110.0, Horizontal::Left, true),
            ],
            Tab::Memory => row![
                name_cell,
                cell(fmt_bytes(rss_bytes), 104.0, Horizontal::Right, false),
                cell(fmt_bytes(private_bytes), 96.0, Horizontal::Right, true),
                cell(fmt_bytes(shared_bytes), 96.0, Horizontal::Right, true),
                cell(fmt_bytes(swap_bytes), 82.0, Horizontal::Right, true),
                cell(pid.to_string(), 76.0, Horizontal::Right, true),
                cell(user, 104.0, Horizontal::Left, true),
            ],
            Tab::Energy => row![
                name_cell,
                cell(format!("{:.1}", energy_impact), 120.0, Horizontal::Right, false),
                cell(format!("{:.1}%", cpu_pct), 90.0, Horizontal::Right, true),
                cell(fmt_rate(io_read_bps.saturating_add(io_write_bps)), 110.0, Horizontal::Right, true),
                cell(pid.to_string(), 80.0, Horizontal::Right, true),
                cell(user, 110.0, Horizontal::Left, true),
            ],
            Tab::Disk => row![
                name_cell,
                cell(fmt_bytes(io_write_bytes), 112.0, Horizontal::Right, false),
                cell(fmt_bytes(io_read_bytes), 108.0, Horizontal::Right, true),
                cell(fmt_rate(io_write_bps), 96.0, Horizontal::Right, true),
                cell(fmt_rate(io_read_bps), 96.0, Horizontal::Right, true),
                cell(pid.to_string(), 76.0, Horizontal::Right, true),
                cell(user, 100.0, Horizontal::Left, true),
            ],
            Tab::Network => row![
                name_cell,
                cell(fds.to_string(), 96.0, Horizontal::Right, false),
                cell(format!("{:.1}%", cpu_pct), 90.0, Horizontal::Right, true),
                cell(fmt_bytes(rss_bytes), 108.0, Horizontal::Right, true),
                cell(pid.to_string(), 80.0, Horizontal::Right, true),
                cell(user, 110.0, Horizontal::Left, true),
            ],
        };

        line.align_y(Alignment::Center).into()
    }

    fn section_header_view(&self, title: String, count: usize, open: bool, msg: Message) -> Element<'_, Message> {
        let arrow = if open { "▾" } else { "▸" };
        let label = format!("{arrow}  {title} ({count})");
        mouse_area(
            container(
                text::caption(label)
                    .size(11.5)
                    .font(font::semibold())
                    .class(ui::secondary_text()),
            )
            .width(Length::Fill)
            .height(Length::Fixed(26.0))
            .padding([0, 14])
            .align_y(Vertical::Center)
            .class(theme::Container::custom(ui::section_header)),
        )
        .on_press(msg)
        .into()
    }

    fn app_group_row_view<'a>(&self, g: &AppGroup<'a>, idx: usize, expanded: bool) -> Element<'a, Message> {
        let selected = self.selection.as_ref() == Some(&Selection::App(g.name.clone()));
        let zebra = idx % 2 == 1;
        let has_children = g.children.len() > 1;

        let mut name_txt = text::body(g.name.clone())
            .size(12.5)
            .font(font::semibold())
            .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)));
        if selected {
            name_txt = name_txt.class(ui::white_text());
        }

        let mut name_row = row![].spacing(4).align_y(Alignment::Center);
        if has_children {
            let arrow = if expanded { "▾" } else { "▸" };
            name_row = name_row.push(
                button::custom(text::caption(arrow).size(11.0))
                    .padding([1, 5])
                    .class(ui::disclosure_button(selected))
                    .on_press(Message::ToggleAppExpand(g.name.clone())),
            );
        } else {
            name_row = name_row.push(horizontal_space().width(Length::Fixed(18.0)));
        }
        name_row = name_row.push(name_txt);
        if has_children {
            let count_txt = text::caption(format!("({})", g.children.len()))
                .size(11.5)
                .class(if selected {
                    ui::white_muted_text()
                } else {
                    ui::secondary_text()
                });
            name_row = name_row.push(count_txt);
        }

        let name_cell: Element<'a, Message> = container(name_row)
            .width(Length::FillPortion(4))
            .padding([0, 8])
            .into();

        let line = self.metric_cells(
            selected,
            g.cpu_pct,
            g.cpu_time_secs,
            g.threads,
            g.rss_bytes,
            g.private_bytes,
            g.shared_bytes,
            g.swap_bytes,
            g.energy_impact,
            g.io_write_bytes,
            g.io_read_bytes,
            g.io_write_bps,
            g.io_read_bps,
            g.fds,
            g.lead_pid,
            g.user.clone(),
            name_cell,
        );

        mouse_area(
            container(line)
                .width(Length::Fill)
                .height(Length::Fixed(28.0))
                .padding([0, 6])
                .class(theme::Container::custom(ui::row_style(selected, zebra))),
        )
        .on_press(Message::SelectApp(g.name.clone()))
        .into()
    }

    fn process_row_view<'a>(&self, p: &'a ProcessEntry, idx: usize, indented: bool) -> Element<'a, Message> {
        let selected = self.selection == Some(Selection::Process(p.pid));
        let zebra = idx % 2 == 1;

        let mut name_txt = text::body(p.name.as_str())
            .size(12.5)
            .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)));
        if selected {
            name_txt = name_txt.class(ui::white_text());
        } else if indented {
            name_txt = name_txt.class(ui::secondary_text());
        }
        let left_pad = if indented { 32 } else { 14 };
        let name_cell: Element<'a, Message> = container(name_txt)
            .width(Length::FillPortion(4))
            .padding([0, 10, 0, left_pad])
            .into();

        let line = self.metric_cells(
            selected,
            p.cpu_pct,
            p.cpu_time_secs,
            p.threads,
            p.rss_bytes,
            p.private_bytes,
            p.shared_bytes,
            p.swap_bytes,
            p.energy_impact,
            p.io_write_bytes,
            p.io_read_bytes,
            p.io_write_bps,
            p.io_read_bps,
            p.fds,
            p.pid,
            p.user.clone(),
            name_cell,
        );

        mouse_area(
            container(line)
                .width(Length::Fill)
                .height(Length::Fixed(26.0))
                .padding([0, 6])
                .class(theme::Container::custom(ui::row_style(selected, zebra))),
        )
        .on_press(Message::SelectPid(p.pid))
        .into()
    }

    fn table_view(&self) -> Element<'_, Message> {
        let (apps, background) = self.build_groups();
        let searching = !self.search.trim().is_empty();
        let apps_open = self.show_apps || searching;
        let bg_open = self.show_background || searching;

        let mut rows = Column::new().width(Length::Fill);
        let mut row_idx = 0usize;

        rows = rows.push(self.section_header_view(
            fl!("apps"),
            apps.len(),
            apps_open,
            Message::ToggleAppsSection,
        ));
        rows = rows.push(ui::hairline());

        if apps_open {
            if apps.is_empty() {
                rows = rows.push(
                    container(
                        text::caption(fl!("no-running-apps"))
                            .size(12.0)
                            .class(ui::secondary_text()),
                    )
                    .padding([10, 26]),
                );
            } else {
                for g in &apps {
                    let expanded = g.children.len() > 1
                        && (self.expanded_apps.contains(&g.name) || searching);
                    rows = rows.push(self.app_group_row_view(g, row_idx, expanded));
                    row_idx += 1;
                    if expanded {
                        for child in &g.children {
                            rows = rows.push(self.process_row_view(child, row_idx, true));
                            row_idx += 1;
                        }
                    }
                }
            }
        }

        rows = rows.push(ui::hairline());
        rows = rows.push(self.section_header_view(
            fl!("background-processes"),
            background.len(),
            bg_open,
            Message::ToggleBackgroundSection,
        ));
        rows = rows.push(ui::hairline());

        if bg_open {
            for p in background {
                rows = rows.push(self.process_row_view(p, row_idx, false));
                row_idx += 1;
            }
        }

        let body = container(scrollable(rows).width(Length::Fill).height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .class(theme::Container::custom(ui::table_body));

        let mut col = column![self.table_header_view(), body]
            .width(Length::Fill)
            .height(Length::Fill);

        if let Some(err) = &self.notice {
            col = col.push(
                container(text::caption(err.as_str()).size(12.0).class(ui::danger_text()))
                    .padding([5, 14])
                    .width(Length::Fill)
                    .class(theme::Container::custom(ui::table_header)),
            );
        }

        col.into()
    }

    fn kv_line<'a>(label: String, value: String, swatch: Option<Color>) -> Element<'a, Message> {
        let mut left = row![].spacing(6).align_y(Alignment::Center);
        if let Some(c) = swatch {
            left = left.push(
                container(horizontal_space().width(Length::Fixed(9.0)))
                    .width(Length::Fixed(9.0))
                    .height(Length::Fixed(9.0))
                    .class(theme::Container::custom(ui::swatch(c))),
            );
        }
        left = left.push(text::caption(label).size(12.0).class(ui::secondary_text()));

        row![
            left,
            horizontal_space().width(Length::Fill),
            text::body(value).size(12.0).font(font::semibold()),
        ]
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
    }

    fn footer_view(&self) -> Element<'_, Message> {
        let content: Element<'_, Message> = match self.tab {
            Tab::Cpu => {
                let c = &self.snapshot.cpu;
                let left = column![
                    Self::kv_line(fl!("label-system"), format!("{:.1}%", c.system_pct), Some(ui::APPLE_RED)),
                    Self::kv_line(fl!("label-user"), format!("{:.1}%", c.user_pct), Some(ui::APPLE_BLUE)),
                    Self::kv_line(fl!("label-idle"), format!("{:.1}%", c.idle_pct), None),
                ]
                .spacing(8)
                .width(Length::Fixed(185.0));

                let samples = self.cpu_history.as_slices().0;
                let graph = column![
                    text::caption(fl!("cpu-load"))
                        .size(10.5)
                        .font(font::semibold())
                        .class(ui::secondary_text())
                        .align_x(Horizontal::Center)
                        .width(Length::Fill),
                    container(
                        canvas(CpuLoadGraph {
                            samples,
                            max_samples: HISTORY_LEN,
                        })
                        .width(Length::Fill)
                        .height(Length::Fill)
                    )
                    .width(Length::Fill)
                    .height(Length::Fixed(78.0))
                    .padding(1)
                    .class(theme::Container::custom(ui::graph_well)),
                ]
                .spacing(6)
                .width(Length::Fill);

                let mut right = column![
                    Self::kv_line(fl!("label-threads"), c.total_threads.to_string(), None),
                    Self::kv_line(fl!("label-processes"), c.total_processes.to_string(), None),
                    Self::kv_line(
                        fl!("label-load-avg"),
                        format!("{:.2}, {:.2}, {:.2}", c.load_avg[0], c.load_avg[1], c.load_avg[2]),
                        None,
                    ),
                    Self::kv_line(fl!("label-uptime"), fmt_uptime(c.uptime_secs), None),
                ]
                .spacing(5)
                .width(Length::Fixed(235.0));

                if let Some(gpu_busy) = self.snapshot.gpu.busy_pct {
                    right = right.push(Self::kv_line(fl!("label-gpu"), format!("{:.0}%", gpu_busy), None));
                }

                row![left, ui::v_hairline(), graph, ui::v_hairline(), right]
                    .spacing(16)
                    .align_y(Alignment::Center)
                    .into()
            }
            Tab::Memory => {
                let m = &self.snapshot.memory;
                let samples = self.mem_history.as_slices().0;
                let graph = column![
                    text::caption(fl!("memory-pressure"))
                        .size(10.5)
                        .font(font::semibold())
                        .class(ui::secondary_text())
                        .align_x(Horizontal::Center)
                        .width(Length::Fill),
                    container(
                        canvas(PressureGraph {
                            samples,
                            max_samples: HISTORY_LEN,
                            dynamic_pressure_color: true,
                            fixed_color: ui::APPLE_GREEN,
                        })
                        .width(Length::Fill)
                        .height(Length::Fill)
                    )
                    .width(Length::Fill)
                    .height(Length::Fixed(78.0))
                    .padding(1)
                    .class(theme::Container::custom(ui::graph_well)),
                ]
                .spacing(6)
                .width(Length::Fill);

                let mid = column![
                    Self::kv_line(fl!("label-physical-memory"), fmt_bytes(m.total_bytes), None),
                    Self::kv_line(fl!("label-memory-used"), fmt_bytes(m.used_bytes), None),
                    Self::kv_line(fl!("label-cached-files"), fmt_bytes(m.cached_bytes), None),
                    Self::kv_line(fl!("label-swap-used"), fmt_bytes(m.swap_used_bytes), None),
                ]
                .spacing(6)
                .width(Length::Fixed(225.0));

                let right = column![
                    Self::kv_line(fl!("label-app-memory"), fmt_bytes(m.app_bytes), None),
                    Self::kv_line(fl!("label-wired-memory"), fmt_bytes(m.wired_bytes), None),
                    Self::kv_line(fl!("label-compressed"), fmt_bytes(m.compressed_bytes), None),
                ]
                .spacing(6)
                .width(Length::Fixed(215.0));

                row![graph, ui::v_hairline(), mid, ui::v_hairline(), right]
                    .spacing(16)
                    .align_y(Alignment::Center)
                    .into()
            }
            Tab::Energy => {
                let e = &self.snapshot.energy;
                let samples = self.energy_history.as_slices().0;
                let graph = column![
                    text::caption(fl!("energy-impact-graph"))
                        .size(10.5)
                        .font(font::semibold())
                        .class(ui::secondary_text())
                        .align_x(Horizontal::Center)
                        .width(Length::Fill),
                    container(
                        canvas(PressureGraph {
                            samples,
                            max_samples: HISTORY_LEN,
                            dynamic_pressure_color: false,
                            fixed_color: ui::APPLE_GREEN,
                        })
                        .width(Length::Fill)
                        .height(Length::Fill)
                    )
                    .width(Length::Fill)
                    .height(Length::Fixed(78.0))
                    .padding(1)
                    .class(theme::Container::custom(ui::graph_well)),
                ]
                .spacing(6)
                .width(Length::Fill);

                let bat_str = match (e.battery_pct, e.charging) {
                    (Some(pct), Some(true)) => fl!("battery-charging", percent = format!("{pct:.0}")),
                    (Some(pct), _) => format!("{:.0}%", pct),
                    (None, _) => fl!("ac-power"),
                };
                let pwr_str = e
                    .power_watts
                    .map(|w| format!("{:.1} W", w))
                    .unwrap_or_else(|| "—".into());

                let mid = column![
                    Self::kv_line(fl!("label-power-source"), bat_str, Some(ui::APPLE_GREEN)),
                    Self::kv_line(fl!("label-power-draw"), pwr_str, None),
                    Self::kv_line(
                        fl!("label-cpu-active"),
                        format!("{:.1}%", self.snapshot.cpu.user_pct + self.snapshot.cpu.system_pct),
                        None,
                    ),
                ]
                .spacing(8)
                .width(Length::Fixed(225.0));

                let top = self
                    .snapshot
                    .processes
                    .iter()
                    .max_by(|a, b| a.energy_impact.total_cmp(&b.energy_impact))
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| "—".into());

                let right = column![
                    Self::kv_line(fl!("label-processes"), self.snapshot.cpu.total_processes.to_string(), None),
                    Self::kv_line(fl!("label-threads"), self.snapshot.cpu.total_threads.to_string(), None),
                    Self::kv_line(fl!("label-top-consumer"), top, None),
                ]
                .spacing(8)
                .width(Length::Fixed(215.0));

                row![graph, ui::v_hairline(), mid, ui::v_hairline(), right]
                    .spacing(16)
                    .align_y(Alignment::Center)
                    .into()
            }
            Tab::Disk => {
                let d = &self.snapshot.disk;
                let left = column![
                    Self::kv_line(fl!("label-reads-in"), fmt_count(d.read_ops_total), None),
                    Self::kv_line(fl!("label-writes-out"), fmt_count(d.write_ops_total), None),
                    Self::kv_line(fl!("label-reads-per-sec"), d.read_ops_per_sec.to_string(), None),
                    Self::kv_line(fl!("label-writes-per-sec"), d.write_ops_per_sec.to_string(), None),
                ]
                .spacing(5)
                .width(Length::Fixed(205.0));

                let samples = self.disk_history.as_slices().0;
                let graph = column![
                    text::caption(fl!("disk-activity"))
                        .size(10.5)
                        .font(font::semibold())
                        .class(ui::secondary_text())
                        .align_x(Horizontal::Center)
                        .width(Length::Fill),
                    container(
                        canvas(DualRateGraph {
                            samples,
                            max_samples: HISTORY_LEN,
                        })
                        .width(Length::Fill)
                        .height(Length::Fill)
                    )
                    .width(Length::Fill)
                    .height(Length::Fixed(78.0))
                    .padding(1)
                    .class(theme::Container::custom(ui::graph_well)),
                ]
                .spacing(6)
                .width(Length::Fill);

                let right = column![
                    Self::kv_line(fl!("label-data-read"), fmt_bytes(d.read_bytes_total), Some(ui::APPLE_BLUE)),
                    Self::kv_line(fl!("label-data-written"), fmt_bytes(d.write_bytes_total), Some(ui::APPLE_RED)),
                    Self::kv_line(fl!("label-data-read-per-sec"), fmt_rate(d.read_bytes_per_sec), None),
                    Self::kv_line(fl!("label-data-written-per-sec"), fmt_rate(d.write_bytes_per_sec), None),
                ]
                .spacing(5)
                .width(Length::Fixed(225.0));

                row![left, ui::v_hairline(), graph, ui::v_hairline(), right]
                    .spacing(16)
                    .align_y(Alignment::Center)
                    .into()
            }
            Tab::Network => {
                let n = &self.snapshot.network;
                let left = column![
                    Self::kv_line(fl!("label-packets-in"), fmt_count(n.rx_packets_total), None),
                    Self::kv_line(fl!("label-packets-out"), fmt_count(n.tx_packets_total), None),
                    Self::kv_line(fl!("label-packets-in-per-sec"), n.rx_packets_per_sec.to_string(), None),
                    Self::kv_line(fl!("label-packets-out-per-sec"), n.tx_packets_per_sec.to_string(), None),
                ]
                .spacing(5)
                .width(Length::Fixed(210.0));

                let samples = self.net_history.as_slices().0;
                let graph = column![
                    text::caption(fl!("network-activity"))
                        .size(10.5)
                        .font(font::semibold())
                        .class(ui::secondary_text())
                        .align_x(Horizontal::Center)
                        .width(Length::Fill),
                    container(
                        canvas(DualRateGraph {
                            samples,
                            max_samples: HISTORY_LEN,
                        })
                        .width(Length::Fill)
                        .height(Length::Fill)
                    )
                    .width(Length::Fill)
                    .height(Length::Fixed(78.0))
                    .padding(1)
                    .class(theme::Container::custom(ui::graph_well)),
                ]
                .spacing(6)
                .width(Length::Fill);

                let right = column![
                    Self::kv_line(fl!("label-data-received"), fmt_bytes(n.rx_bytes_total), Some(ui::APPLE_BLUE)),
                    Self::kv_line(fl!("label-data-sent"), fmt_bytes(n.tx_bytes_total), Some(ui::APPLE_RED)),
                    Self::kv_line(fl!("label-data-received-per-sec"), fmt_rate(n.rx_bytes_per_sec), None),
                    Self::kv_line(fl!("label-data-sent-per-sec"), fmt_rate(n.tx_bytes_per_sec), None),
                ]
                .spacing(5)
                .width(Length::Fixed(235.0));

                row![left, ui::v_hairline(), graph, ui::v_hairline(), right]
                    .spacing(16)
                    .align_y(Alignment::Center)
                    .into()
            }
        };

        column![
            ui::hairline(),
            container(content)
                .width(Length::Fill)
                .height(Length::Fixed(128.0))
                .padding([12, 18])
                .align_y(Vertical::Center)
                .class(theme::Container::custom(ui::footer_dock)),
        ]
        .into()
    }

    fn quit_modal_view(&self, target: &QuitTarget) -> Element<'_, Message> {
        let card = mouse_area(
            container(
                column![
                    row![
                        icon::icon(icon::from_svg_bytes(APP_ICON_SVG)).size(40),
                        column![
                            text::body(fl!("quit-title", name = target.title.as_str()))
                                .size(15.0)
                                .font(font::semibold()),
                            text::caption(target.subtitle.clone())
                                .size(12.5)
                                .class(ui::secondary_text()),
                        ]
                        .spacing(3),
                    ]
                    .spacing(14)
                    .align_y(Alignment::Center),
                    row![
                        button::custom(text::body(fl!("cancel")).size(13.0))
                            .padding([7, 16])
                            .class(ui::secondary_button())
                            .on_press(Message::CloseModal),
                        horizontal_space().width(Length::Fill),
                        button::custom(text::body(fl!("force-quit")).size(13.0))
                            .padding([7, 16])
                            .class(ui::danger_button())
                            .on_press(Message::SendSignals(target.pids.clone(), Signal::Kill)),
                        button::custom(text::body(fl!("quit")).size(13.0))
                            .padding([7, 18])
                            .class(ui::primary_button())
                            .on_press(Message::SendSignals(target.pids.clone(), Signal::Term)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ]
                .spacing(20),
            )
            .width(Length::Fixed(380.0))
            .padding(20)
            .class(theme::Container::custom(ui::modal_card)),
        )
        .on_press(Message::Noop);

        mouse_area(
            container(card)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .class(theme::Container::custom(ui::modal_backdrop)),
        )
        .on_press(Message::CloseModal)
        .into()
    }

    fn inspector_modal_view(&self, pid: u32) -> Element<'_, Message> {
        let proc_name = self
            .snapshot
            .processes
            .iter()
            .find(|p| p.pid == pid)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| format!("PID {pid}"));

        let tabs = container(
            row![
                button::custom(text::caption(fl!("memory")).size(12.0))
                    .padding([4, 14])
                    .class(ui::segment_button(self.inspector_tab == InspectorTab::Memory))
                    .on_press(Message::SelectInspectorTab(InspectorTab::Memory)),
                button::custom(text::caption(fl!("statistics")).size(12.0))
                    .padding([4, 14])
                    .class(ui::segment_button(self.inspector_tab == InspectorTab::Statistics))
                    .on_press(Message::SelectInspectorTab(InspectorTab::Statistics)),
                button::custom(text::caption(fl!("open-files")).size(12.0))
                    .padding([4, 14])
                    .class(ui::segment_button(self.inspector_tab == InspectorTab::OpenFiles))
                    .on_press(Message::SelectInspectorTab(InspectorTab::OpenFiles)),
            ]
            .spacing(2),
        )
        .padding(2)
        .class(theme::Container::custom(ui::segmented_track));

        let body: Element<'_, Message> = if let Some(d) = self.inspector_detail.as_ref().filter(|d| d.pid == pid) {
            match self.inspector_tab {
                InspectorTab::Memory => column![
                    Self::kv_line(fl!("label-real-memory-size"), fmt_bytes(d.rss_bytes), None),
                    Self::kv_line(fl!("label-virtual-memory-size"), fmt_bytes(d.virtual_bytes), None),
                    Self::kv_line(fl!("label-private-memory-size"), fmt_bytes(d.private_bytes), None),
                    Self::kv_line(fl!("label-shared-memory-size"), fmt_bytes(d.shared_bytes), None),
                    Self::kv_line(fl!("label-swap-memory"), fmt_bytes(d.swap_bytes), None),
                    ui::hairline(),
                    Self::kv_line(fl!("label-oom-score"), d.oom_score.to_string(), None),
                ]
                .spacing(9)
                .into(),
                InspectorTab::Statistics => column![
                    Self::kv_line(fl!("label-parent-process"), format!("{} ({})", d.parent_name, d.ppid), None),
                    Self::kv_line(fl!("label-user-group"), format!("{} / {}", d.user, d.group), None),
                    Self::kv_line(fl!("label-state-nice"), format!("{} / {}", d.state, d.nice), None),
                    Self::kv_line(fl!("label-threads"), d.threads.to_string(), None),
                    Self::kv_line(fl!("label-open-file-descriptors"), d.fds.to_string(), None),
                    Self::kv_line(fl!("label-voluntary-context-switches"), fmt_count(d.voluntary_ctxt_switches), None),
                    Self::kv_line(fl!("label-involuntary-context-switches"), fmt_count(d.nonvoluntary_ctxt_switches), None),
                    ui::hairline(),
                    text::caption(if d.exe.is_empty() { "—" } else { d.exe.as_str() })
                        .size(11.5)
                        .class(ui::secondary_text()),
                    text::caption(if d.cmdline.is_empty() { "—" } else { d.cmdline.as_str() })
                        .size(11.5)
                        .class(ui::secondary_text()),
                ]
                .spacing(7)
                .into(),
                InspectorTab::OpenFiles => {
                    let mut list = Column::new().spacing(4).width(Length::Fill);
                    if d.open_files.is_empty() {
                        list = list.push(text::caption("—").size(12.0).class(ui::secondary_text()));
                    } else {
                        for f in &d.open_files {
                            list = list.push(
                                text::caption(f.as_str())
                                    .size(11.5)
                                    .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1))),
                            );
                        }
                    }
                    scrollable(list)
                        .width(Length::Fill)
                        .height(Length::Fixed(210.0))
                        .into()
                }
            }
        } else {
            container(text::caption(fl!("loading")).size(12.5).class(ui::secondary_text()))
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .height(Length::Fixed(210.0))
                .into()
        };

        let card = mouse_area(
            container(
                column![
                    row![
                        icon::icon(icon::from_svg_bytes(APP_ICON_SVG)).size(28),
                        column![
                            text::body(format!("{proc_name} ({pid})"))
                                .size(14.5)
                                .font(font::semibold()),
                        ],
                        horizontal_space().width(Length::Fill),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                    container(tabs).center_x(Length::Fill),
                    container(body)
                        .width(Length::Fill)
                        .height(Length::Fixed(230.0))
                        .padding(14)
                        .class(theme::Container::custom(ui::inspector_well)),
                    row![
                        button::custom(text::body(fl!("force-quit")).size(12.5))
                            .padding([6, 14])
                            .class(ui::danger_button())
                            .on_press(Message::SendSignals(vec![pid], Signal::Kill)),
                        button::custom(text::body(fl!("quit")).size(12.5))
                            .padding([6, 14])
                            .class(ui::secondary_button())
                            .on_press(Message::SendSignals(vec![pid], Signal::Term)),
                        horizontal_space().width(Length::Fill),
                        button::custom(text::body(fl!("done")).size(12.5))
                            .padding([6, 16])
                            .class(ui::primary_button())
                            .on_press(Message::CloseModal),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ]
                .spacing(14),
            )
            .width(Length::Fixed(480.0))
            .padding(20)
            .class(theme::Container::custom(ui::modal_card)),
        )
        .on_press(Message::Noop);

        mouse_area(
            container(card)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .class(theme::Container::custom(ui::modal_backdrop)),
        )
        .on_press(Message::CloseModal)
        .into()
    }
}

impl Application for MonitorApp {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = "com.yuos.Monitor";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(mut core: Core, _flags: Self::Flags) -> (Self, Task<Self::Message>) {
        core.window.show_headerbar = false;
        core.window.content_container = false;
        core.window.show_window_menu = false;

        let mut app = Self {
            core,
            tab: Tab::Cpu,
            search: String::new(),
            sort_key: SortKey::Cpu,
            sort_desc: true,
            snapshot: ProcessSnapshot::default(),
            selection: None,
            last_click: None,
            show_apps: true,
            show_background: false,
            expanded_apps: HashSet::new(),
            quit_modal: None,
            inspector_pid: None,
            inspector_tab: InspectorTab::Memory,
            inspector_detail: None,
            notice: None,
            cpu_history: VecDeque::with_capacity(HISTORY_LEN),
            mem_history: VecDeque::with_capacity(HISTORY_LEN),
            energy_history: VecDeque::with_capacity(HISTORY_LEN),
            disk_history: VecDeque::with_capacity(HISTORY_LEN),
            net_history: VecDeque::with_capacity(HISTORY_LEN),
        };

        let title_task = if let Some(id) = app.core.main_window_id() {
            app.set_window_title(fl!("app-title"), id)
        } else {
            Task::none()
        };

        let initial = app.trigger_refresh();
        (app, Task::batch([title_task, initial]))
    }

    fn subscription(&self) -> Subscription<Self::Message> {
        let timer = time::every(Duration::from_millis(REFRESH_MS)).map(|_| Message::Tick);
        let keys = event::listen_with(|ev, status, _| {
            if status == event::Status::Captured {
                return None;
            }
            if let Event::Keyboard(KeyEvent::KeyPressed { key, .. }) = ev {
                match key {
                    Key::Named(Named::Escape) => return Some(Message::EscapePressed),
                    Key::Named(Named::Delete) => return Some(Message::DeletePressed),
                    _ => {}
                }
            }
            None
        });
        Subscription::batch([timer, keys])
    }

    fn update(&mut self, message: Self::Message) -> Task<Self::Message> {
        match message {
            Message::Noop => {}
            Message::WindowDrag => {
                if let Some(id) = self.core.main_window_id() {
                    return window::drag(id);
                }
            }
            Message::WindowMinimize => {
                if let Some(id) = self.core.main_window_id() {
                    return window::minimize(id, true);
                }
            }
            Message::WindowToggleMaximize => {
                if let Some(id) = self.core.main_window_id() {
                    return window::toggle_maximize(id);
                }
            }
            Message::WindowClose => {
                if let Some(id) = self.core.main_window_id() {
                    return window::close(id);
                }
            }
            Message::Tick => {
                return self.trigger_refresh();
            }
            Message::SnapshotLoaded(Ok(mut snap)) => {
                self.notice = None;
                if let Some(detail) = snap.detail.take() {
                    self.inspector_detail = Some(detail);
                }
                push_capped(&mut self.cpu_history, (snap.cpu.system_pct, snap.cpu.user_pct));
                push_capped(&mut self.mem_history, snap.memory.pressure_pct);
                let total_energy: f32 = snap.processes.iter().map(|p| p.energy_impact).sum();
                push_capped(&mut self.energy_history, total_energy);
                push_capped(
                    &mut self.disk_history,
                    (snap.disk.read_bytes_per_sec as f32, snap.disk.write_bytes_per_sec as f32),
                );
                push_capped(
                    &mut self.net_history,
                    (snap.network.rx_bytes_per_sec as f32, snap.network.tx_bytes_per_sec as f32),
                );
                self.cpu_history.make_contiguous();
                self.mem_history.make_contiguous();
                self.energy_history.make_contiguous();
                self.disk_history.make_contiguous();
                self.net_history.make_contiguous();

                self.snapshot = snap;
                if self.selected_lead_pid().is_none() {
                    self.selection = None;
                }
            }
            Message::SnapshotLoaded(Err(err)) => {
                self.notice = Some(err);
            }
            Message::SelectTab(tab) => {
                self.tab = tab;
                self.sort_key = tab.default_sort();
                self.sort_desc = true;
            }
            Message::SearchChanged(q) => {
                self.search = q;
            }
            Message::SortBy(key) => {
                if self.sort_key == key {
                    self.sort_desc = !self.sort_desc;
                } else {
                    self.sort_key = key;
                    self.sort_desc = !matches!(key, SortKey::Name | SortKey::User);
                }
            }
            Message::ToggleAppsSection => {
                self.show_apps = !self.show_apps;
            }
            Message::ToggleBackgroundSection => {
                self.show_background = !self.show_background;
            }
            Message::ToggleAppExpand(name) => {
                if !self.expanded_apps.remove(&name) {
                    self.expanded_apps.insert(name);
                }
            }
            Message::SelectApp(name) => {
                let now = Instant::now();
                let sel = Selection::App(name);
                let is_double = self
                    .last_click
                    .as_ref()
                    .is_some_and(|(prev, at)| *prev == sel && now.duration_since(*at) < Duration::from_millis(380));
                self.selection = Some(sel.clone());
                self.last_click = Some((sel, now));
                if is_double
                    && let Some(pid) = self.selected_lead_pid()
                {
                    self.quit_modal = None;
                    self.inspector_pid = Some(pid);
                    self.inspector_detail = None;
                    return self.trigger_refresh();
                }
            }
            Message::SelectPid(pid) => {
                let now = Instant::now();
                let sel = Selection::Process(pid);
                let is_double = self
                    .last_click
                    .as_ref()
                    .is_some_and(|(prev, at)| *prev == sel && now.duration_since(*at) < Duration::from_millis(380));
                self.selection = Some(sel.clone());
                self.last_click = Some((sel, now));
                if is_double {
                    self.quit_modal = None;
                    self.inspector_pid = Some(pid);
                    self.inspector_detail = None;
                    return self.trigger_refresh();
                }
            }
            Message::OpenQuitModal => {
                if let Some(target) = self.selected_quit_target() {
                    self.inspector_pid = None;
                    self.quit_modal = Some(target);
                }
            }
            Message::OpenInspector => {
                if let Some(pid) = self.selected_lead_pid() {
                    self.quit_modal = None;
                    self.inspector_pid = Some(pid);
                    self.inspector_detail = None;
                    return self.trigger_refresh();
                }
            }
            Message::SelectInspectorTab(t) => {
                self.inspector_tab = t;
            }
            Message::CloseModal | Message::EscapePressed => {
                self.quit_modal = None;
                self.inspector_pid = None;
            }
            Message::DeletePressed => {
                if self.quit_modal.is_none()
                    && self.inspector_pid.is_none()
                    && let Some(target) = self.selected_quit_target()
                {
                    self.quit_modal = Some(target);
                }
            }
            Message::SendSignals(pids, sig) => {
                self.quit_modal = None;
                return Task::perform(send_process_signals(pids, sig), |res| {
                    action::app(Message::SignalFinished(res))
                });
            }
            Message::SignalFinished(Ok((pids, _))) => {
                self.notice = None;
                if let Some(ip) = self.inspector_pid
                    && pids.contains(&ip)
                {
                    self.inspector_pid = None;
                }
                return self.trigger_refresh();
            }
            Message::SignalFinished(Err(err)) => {
                self.notice = Some(err);
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Self::Message> {
        let main = column![
            self.toolbar_view(),
            self.table_view(),
            self.footer_view(),
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        if let Some(target) = &self.quit_modal {
            stack![main, self.quit_modal_view(target)].into()
        } else if let Some(pid) = self.inspector_pid {
            stack![main, self.inspector_modal_view(pid)].into()
        } else {
            main.into()
        }
    }
}

fn fmt_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    const TB: f64 = GB * 1024.0;
    let b = bytes as f64;
    if bytes == 0 {
        "0 B".into()
    } else if b >= TB {
        format!("{:.2} TB", b / TB)
    } else if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

fn fmt_rate(bps: u64) -> String {
    if bps == 0 {
        "0 B/s".into()
    } else {
        format!("{}/s", fmt_bytes(bps))
    }
}

fn fmt_count(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.2}B", n as f64 / 1e9)
    } else if n >= 1_000_000 {
        format!("{:.2}M", n as f64 / 1e6)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1e3)
    } else {
        n.to_string()
    }
}

fn fmt_cpu_time(secs: f64) -> String {
    let total_tenths = (secs * 10.0) as u64;
    let tenths = total_tenths % 10;
    let total_secs = total_tenths / 10;
    let s = total_secs % 60;
    let total_mins = total_secs / 60;
    let m = total_mins % 60;
    let h = total_mins / 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}.{tenths}")
    }
}

fn fmt_uptime(secs: u64) -> String {
    let d = secs / 86400;
    let h = (secs % 86400) / 3600;
    let m = (secs % 3600) / 60;
    if d > 0 {
        fl!("uptime-days", days = d, hours = h, minutes = m)
    } else if h > 0 {
        fl!("uptime-hours", hours = h, minutes = m)
    } else {
        fl!("uptime-minutes", minutes = m)
    }
}
