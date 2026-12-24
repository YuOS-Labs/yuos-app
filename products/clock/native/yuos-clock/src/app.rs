// SPDX-License-Identifier: GPL-3.0-only

use std::fs;
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::fl;
use crate::state::{self, Alarm, City, State};
use cosmic::app::{Core, Task};
use cosmic::iced::widget::{canvas, column, container, row, scrollable};
use cosmic::iced::{Alignment, Color, Length, Point, Rectangle, Subscription, time};
use cosmic::widget::{button, text, text_input, toggler};
use cosmic::{Application, Element, font, theme};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    World,
    Alarms,
    Timer,
    Stopwatch,
}

#[derive(Debug, Clone)]
pub enum Message {
    Tick,
    SelectTab(Tab),
    AddCity(usize),
    RemoveCity(usize),
    AlarmHour(String),
    AlarmMinute(String),
    AlarmLabel(String),
    AddAlarm,
    ToggleAlarm(u64, bool),
    DeleteAlarm(u64),
    TimerPreset(u64),
    TimerHours(String),
    TimerMinutes(String),
    TimerSeconds(String),
    TimerToggle,
    TimerReset,
    StopwatchToggle,
    StopwatchLap,
    StopwatchReset,
}

const CITY_CATALOG: &[&str] = &[
    "Asia/Shanghai",
    "Asia/Tokyo",
    "Asia/Singapore",
    "Europe/London",
    "Europe/Paris",
    "America/New_York",
    "America/Los_Angeles",
    "Australia/Sydney",
];

fn city_name(tz: &str) -> Option<String> {
    Some(match tz {
        "Asia/Shanghai" => fl!("city-beijing"),
        "Asia/Tokyo" => fl!("city-tokyo"),
        "Asia/Singapore" => fl!("city-singapore"),
        "Europe/London" => fl!("city-london"),
        "Europe/Paris" => fl!("city-paris"),
        "America/New_York" => fl!("city-new-york"),
        "America/Los_Angeles" => fl!("city-los-angeles"),
        "Australia/Sydney" => fl!("city-sydney"),
        _ => return None,
    })
}

pub struct ClockApp {
    core: Core,
    tab: Tab,
    now_unix: u64,
    local_offset_secs: i64,
    cities: Vec<City>,
    city_offsets: Vec<i64>,
    alarms: Vec<Alarm>,
    state_changed: Option<std::time::SystemTime>,
    alarm_hour: String,
    alarm_minute: String,
    alarm_label: String,
    timer_h: String,
    timer_m: String,
    timer_s: String,
    timer_total_ms: u64,
    timer_remaining_ms: u64,
    /// Unix milliseconds; 0 while the timer is stopped.
    timer_ends_at: u64,
    sw_elapsed_ms: u64,
    sw_running: bool,
    sw_last_tick: Option<Instant>,
    sw_laps: Vec<u64>,
}

fn tz_offset_secs(tz: Option<&str>) -> i64 {
    let mut cmd = Command::new("/usr/bin/date");
    cmd.arg("+%z");
    if let Some(zone) = tz {
        cmd.env("TZ", zone);
    }
    let Ok(out) = cmd.output() else {
        return 0;
    };
    let s = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if s.len() != 5 {
        return 0;
    }
    let sign = if s.starts_with('-') { -1 } else { 1 };
    let hours: i64 = s[1..3].parse().unwrap_or(0);
    let mins: i64 = s[3..5].parse().unwrap_or(0);
    sign * (hours * 3600 + mins * 60)
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn unix_now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn hms_for_offset(unix: u64, offset_secs: i64) -> (u8, u8, u8) {
    let shifted = (unix as i64 + offset_secs).rem_euclid(86_400) as u64;
    let h = (shifted / 3600) as u8;
    let m = ((shifted % 3600) / 60) as u8;
    let s = (shifted % 60) as u8;
    (h, m, s)
}

pub fn format_ms_clock(ms: u64, show_centis: bool) -> String {
    let total_secs = ms / 1000;
    let h = total_secs / 3600;
    let m = (total_secs % 3600) / 60;
    let s = total_secs % 60;
    if show_centis {
        let cs = (ms % 1000) / 10;
        if h > 0 {
            format!("{h:02}:{m:02}:{s:02}.{cs:02}")
        } else {
            format!("{m:02}:{s:02}.{cs:02}")
        }
    } else if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

struct TimerRing {
    fraction: f32,
}

impl canvas::Program<Message, cosmic::Theme, cosmic::Renderer> for TimerRing {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &cosmic::Renderer,
        _theme: &cosmic::Theme,
        bounds: Rectangle,
        _cursor: cosmic::iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry<cosmic::Renderer>> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let center = Point::new(bounds.width * 0.5, bounds.height * 0.5);
        let radius = (bounds.width.min(bounds.height) * 0.5 - 10.0).max(20.0);
        let bg = canvas::Path::circle(center, radius);
        frame.stroke(
            &bg,
            canvas::Stroke::default()
                .with_color(Color::from_rgba(0.5, 0.54, 0.62, 0.25))
                .with_width(8.0),
        );
        let steps = (self.fraction.clamp(0.0, 1.0) * 120.0).round() as usize;
        if steps > 1 {
            let mut builder = canvas::path::Builder::new();
            for i in 0..=steps {
                let angle = -std::f32::consts::FRAC_PI_2
                    + (i as f32 / 120.0) * std::f32::consts::TAU;
                let p = Point::new(center.x + radius * angle.cos(), center.y + radius * angle.sin());
                if i == 0 {
                    builder.move_to(p);
                } else {
                    builder.line_to(p);
                }
            }
            frame.stroke(
                &builder.build(),
                canvas::Stroke::default()
                    .with_color(Color::from_rgb8(255, 159, 10))
                    .with_width(8.0),
            );
        }
        vec![frame.into_geometry()]
    }
}

impl ClockApp {
    /// Picks up alarms changed outside this window, such as from the desktop widget.
    fn reload_alarms(&mut self) {
        let changed = fs::metadata(state::path()).and_then(|meta| meta.modified()).ok();
        if changed == self.state_changed {
            return;
        }
        self.state_changed = changed;
        if let Some(saved) = state::load() {
            self.alarms = saved.alarms;
        }
    }

    fn save(&self) {
        let state = State {
            cities: self.cities.clone(),
            alarms: self.alarms.clone(),
            timer_ends_at: self.timer_ends_at,
            timer_total_ms: self.timer_total_ms,
        };
        if let Err(error) = state.save() {
            eprintln!("yuos-clock: {error}");
        }
    }

    fn refresh_offsets(&mut self) {
        self.local_offset_secs = tz_offset_secs(None);
        self.city_offsets = self
            .cities
            .iter()
            .map(|c| tz_offset_secs(Some(&c.tz)))
            .collect();
    }

    fn timer_running(&self) -> bool {
        self.timer_ends_at != 0 && self.timer_remaining_ms > 0
    }

    fn set_timer(&mut self, secs: u64) {
        self.timer_h = (secs / 3600).to_string();
        self.timer_m = ((secs % 3600) / 60).to_string();
        self.timer_s = (secs % 60).to_string();
        self.timer_ends_at = 0;
        self.timer_total_ms = secs * 1000;
        self.timer_remaining_ms = secs * 1000;
    }

    fn set_timer_from_inputs(&mut self) {
        let h: u64 = self.timer_h.trim().parse().unwrap_or(0).min(99);
        let m: u64 = self.timer_m.trim().parse().unwrap_or(0).min(59);
        let s: u64 = self.timer_s.trim().parse().unwrap_or(0).min(59);
        let total = (h * 3600 + m * 60 + s) * 1000;
        self.timer_ends_at = 0;
        self.timer_total_ms = total;
        self.timer_remaining_ms = total;
    }
}

impl Application for ClockApp {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;

    const APP_ID: &'static str = "com.yuos.Clock";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, _flags: ()) -> (Self, Task<Message>) {
        let saved = state::load().unwrap_or_else(|| State {
            cities: ["Asia/Shanghai", "America/New_York", "Europe/London"]
                .into_iter()
                .map(|tz| City {
                    label: city_name(tz).unwrap_or_default(),
                    tz: tz.into(),
                })
                .collect(),
            ..State::default()
        });
        let mut app = Self {
            core,
            tab: if std::env::args().any(|arg| arg == "yuos-app://yuos-clock/alarms") {
                Tab::Alarms
            } else {
                Tab::World
            },
            now_unix: unix_now(),
            local_offset_secs: 0,
            cities: saved.cities,
            city_offsets: Vec::new(),
            alarms: saved.alarms,
            state_changed: None,
            alarm_hour: "08".into(),
            alarm_minute: "00".into(),
            alarm_label: String::new(),
            timer_h: "0".into(),
            timer_m: "5".into(),
            timer_s: "0".into(),
            timer_total_ms: 5 * 60 * 1000,
            timer_remaining_ms: 5 * 60 * 1000,
            timer_ends_at: 0,
            sw_elapsed_ms: 0,
            sw_running: false,
            sw_last_tick: None,
            sw_laps: Vec::new(),
        };
        if saved.timer_ends_at > unix_now_ms() {
            app.set_timer(saved.timer_total_ms / 1000);
            app.timer_ends_at = saved.timer_ends_at;
        }
        app.refresh_offsets();
        (app, Task::none())
    }

    fn subscription(&self) -> Subscription<Message> {
        let ms = if self.sw_running || self.timer_running() {
            50
        } else {
            500
        };
        time::every(Duration::from_millis(ms)).map(|_| Message::Tick)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick => {
                let now = Instant::now();
                self.now_unix = unix_now();
                self.reload_alarms();
                if self.timer_ends_at != 0 {
                    self.timer_remaining_ms = self.timer_ends_at.saturating_sub(unix_now_ms());
                }
                if self.sw_running {
                    if let Some(prev) = self.sw_last_tick.replace(now) {
                        self.sw_elapsed_ms += now.duration_since(prev).as_millis() as u64;
                    }
                }
            }
            Message::SelectTab(tab) => self.tab = tab,
            Message::AddCity(idx) => {
                if let Some(&tz) = CITY_CATALOG.get(idx) {
                    if !self.cities.iter().any(|c| c.tz == tz) {
                        self.cities.push(City {
                            label: city_name(tz).unwrap_or_default(),
                            tz: tz.into(),
                        });
                        self.refresh_offsets();
                        self.save();
                    }
                }
            }
            Message::RemoveCity(idx) => {
                if idx < self.cities.len() {
                    self.cities.remove(idx);
                    self.refresh_offsets();
                    self.save();
                }
            }
            Message::AlarmHour(v) => self.alarm_hour = v,
            Message::AlarmMinute(v) => self.alarm_minute = v,
            Message::AlarmLabel(v) => self.alarm_label = v,
            Message::AddAlarm => {
                let h: u8 = self.alarm_hour.trim().parse().unwrap_or(8).min(23);
                let m: u8 = self.alarm_minute.trim().parse().unwrap_or(0).min(59);
                let id = self.alarms.iter().map(|a| a.id).max().unwrap_or(0) + 1;
                self.alarms.push(Alarm {
                    id,
                    hour: h,
                    minute: m,
                    label: self.alarm_label.trim().to_owned(),
                    enabled: true,
                });
                self.alarms.sort_by_key(|a| (a.hour, a.minute, a.id));
                self.alarm_label.clear();
                self.save();
            }
            Message::ToggleAlarm(id, on) => {
                if let Some(alarm) = self.alarms.iter_mut().find(|a| a.id == id) {
                    alarm.enabled = on;
                    self.save();
                }
            }
            Message::DeleteAlarm(id) => {
                self.alarms.retain(|a| a.id != id);
                self.save();
            }
            Message::TimerPreset(secs) => {
                self.set_timer(secs);
                self.save();
            }
            Message::TimerHours(v) => {
                self.timer_h = v;
                if !self.timer_running() {
                    self.set_timer_from_inputs();
                }
            }
            Message::TimerMinutes(v) => {
                self.timer_m = v;
                if !self.timer_running() {
                    self.set_timer_from_inputs();
                }
            }
            Message::TimerSeconds(v) => {
                self.timer_s = v;
                if !self.timer_running() {
                    self.set_timer_from_inputs();
                }
            }
            Message::TimerToggle => {
                if self.timer_running() {
                    self.timer_ends_at = 0;
                } else {
                    if self.timer_remaining_ms == 0 {
                        self.set_timer_from_inputs();
                    }
                    if self.timer_remaining_ms > 0 {
                        self.timer_ends_at = unix_now_ms() + self.timer_remaining_ms;
                    }
                }
                self.save();
            }
            Message::TimerReset => {
                self.set_timer_from_inputs();
                self.save();
            }
            Message::StopwatchToggle => {
                if self.sw_running {
                    self.sw_running = false;
                    self.sw_last_tick = None;
                } else {
                    self.sw_running = true;
                    self.sw_last_tick = Some(Instant::now());
                }
            }
            Message::StopwatchLap => {
                if self.sw_elapsed_ms > 0 {
                    self.sw_laps.insert(0, self.sw_elapsed_ms);
                }
            }
            Message::StopwatchReset => {
                self.sw_running = false;
                self.sw_last_tick = None;
                self.sw_elapsed_ms = 0;
                self.sw_laps.clear();
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let tabs = [
            (Tab::World, fl!("world-clock")),
            (Tab::Alarms, fl!("alarms")),
            (Tab::Timer, fl!("timer")),
            (Tab::Stopwatch, fl!("stopwatch")),
        ];
        let mut tab_bar = row![].spacing(8).align_y(Alignment::Center);
        for (tab, label) in tabs {
            let btn = if self.tab == tab {
                button::suggested(label)
            } else {
                button::standard(label)
            }
            .on_press(Message::SelectTab(tab));
            tab_bar = tab_bar.push(btn);
        }

        let body: Element<'_, Message> = match self.tab {
            Tab::World => {
                let (lh, lm, ls) = hms_for_offset(self.now_unix, self.local_offset_secs);
                let mut list = column![
                    container(
                        column![
                            text::title1(format!("{lh:02}:{lm:02}:{ls:02}")).font(font::semibold()),
                        ]
                        .align_x(Alignment::Center)
                    )
                    .width(Length::Fill)
                    .padding(18)
                    .center_x(Length::Fill)
                    .class(theme::Container::Card),
                ]
                .spacing(10);

                for (idx, city) in self.cities.iter().enumerate() {
                    let off = self.city_offsets.get(idx).copied().unwrap_or(0);
                    let (ch, cm, _) = hms_for_offset(self.now_unix, off);
                    let diff_h = (off - self.local_offset_secs) as f32 / 3600.0;
                    let diff_str = if (diff_h - diff_h.round()).abs() < 0.01 {
                        fl!("offset-hours", hours = format!("{diff_h:+.0}"))
                    } else {
                        fl!("offset-hours", hours = format!("{diff_h:+.1}"))
                    };
                    list = list.push(
                        container(
                            row![
                                column![
                                    text::title4(
                                        city_name(&city.tz).unwrap_or_else(|| city.label.clone()),
                                    ),
                                    text::caption(diff_str),
                                ]
                                .width(Length::Fill),
                                text::title2(format!("{ch:02}:{cm:02}")).font(font::semibold()),
                                button::text("×").on_press(Message::RemoveCity(idx)),
                            ]
                            .spacing(12)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding([10, 14])
                        .class(theme::Container::Card),
                    );
                }

                let mut add_row = row![].spacing(6);
                for (i, &tz) in CITY_CATALOG.iter().enumerate() {
                    if self.cities.iter().any(|c| c.tz == tz) {
                        continue;
                    }
                    add_row = add_row.push(
                        button::standard(format!("+ {}", city_name(tz).unwrap_or_default()))
                            .on_press(Message::AddCity(i)),
                    );
                }
                list = list.push(scrollable(add_row).direction(scrollable::Direction::Horizontal(
                    scrollable::Scrollbar::default(),
                )));
                scrollable(list).height(Length::Fill).into()
            }
            Tab::Alarms => {
                let mut col = column![
                    row![
                        text_input::text_input(fl!("hour-placeholder"), &self.alarm_hour)
                            .on_input(Message::AlarmHour)
                            .width(Length::Fixed(56.0)),
                        text::title4(":"),
                        text_input::text_input(fl!("minute-placeholder"), &self.alarm_minute)
                            .on_input(Message::AlarmMinute)
                            .width(Length::Fixed(56.0)),
                        text_input::text_input(fl!("label"), &self.alarm_label)
                            .on_input(Message::AlarmLabel)
                            .width(Length::Fill),
                        button::suggested(fl!("add")).on_press(Message::AddAlarm),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ]
                .spacing(10);

                for alarm in &self.alarms {
                    let id = alarm.id;
                    col = col.push(
                        container(
                            row![
                                column![
                                    text::title2(alarm.time())
                                        .font(font::semibold()),
                                    text::caption(if alarm.label.is_empty() {
                                        String::new()
                                    } else {
                                        alarm.name()
                                    }),
                                ]
                                .width(Length::Fill),
                                toggler(alarm.enabled)
                                    .on_toggle(move |on| Message::ToggleAlarm(id, on)),
                                button::text("×").on_press(Message::DeleteAlarm(id)),
                            ]
                            .spacing(12)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding([10, 14])
                        .class(theme::Container::Card),
                    );
                }
                scrollable(col).height(Length::Fill).into()
            }
            Tab::Timer => {
                let fraction = if self.timer_total_ms > 0 {
                    self.timer_remaining_ms as f32 / self.timer_total_ms as f32
                } else {
                    0.0
                };
                let presets = row![
                    button::standard(fl!("timer-minutes", count = 1)).on_press(Message::TimerPreset(60)),
                    button::standard(fl!("timer-minutes", count = 5)).on_press(Message::TimerPreset(5 * 60)),
                    button::standard(fl!("timer-minutes", count = 15)).on_press(Message::TimerPreset(15 * 60)),
                    button::standard(fl!("timer-minutes", count = 25)).on_press(Message::TimerPreset(25 * 60)),
                ]
                .spacing(8);

                let inputs = row![
                    text_input::text_input(fl!("hours-placeholder"), &self.timer_h)
                        .on_input(Message::TimerHours)
                        .width(Length::Fixed(56.0)),
                    text::body(":"),
                    text_input::text_input(fl!("minutes-placeholder"), &self.timer_m)
                        .on_input(Message::TimerMinutes)
                        .width(Length::Fixed(56.0)),
                    text::body(":"),
                    text_input::text_input(fl!("seconds-placeholder"), &self.timer_s)
                        .on_input(Message::TimerSeconds)
                        .width(Length::Fixed(56.0)),
                ]
                .spacing(6)
                .align_y(Alignment::Center);

                let start_label = if self.timer_running() {
                    fl!("pause")
                } else {
                    fl!("start")
                };

                column![
                    canvas(TimerRing { fraction })
                        .width(Length::Fixed(180.0))
                        .height(Length::Fixed(180.0)),
                    text::title1(format_ms_clock(self.timer_remaining_ms, false))
                        .font(font::semibold()),
                    inputs,
                    presets,
                    row![
                        button::suggested(start_label).on_press(Message::TimerToggle),
                        button::standard(fl!("reset")).on_press(Message::TimerReset),
                    ]
                    .spacing(12),
                ]
                .spacing(14)
                .align_x(Alignment::Center)
                .width(Length::Fill)
                .into()
            }
            Tab::Stopwatch => {
                let start_label = if self.sw_running {
                    fl!("pause")
                } else {
                    fl!("start")
                };
                let mut laps = column![].spacing(6);
                let total = self.sw_laps.len();
                for (i, &ms) in self.sw_laps.iter().enumerate() {
                    laps = laps.push(
                        row![
                            text::body(format!("#{}", total - i)).width(Length::Fill),
                            text::body(format_ms_clock(ms, true)).font(font::semibold()),
                        ]
                        .padding([4, 12]),
                    );
                }
                column![
                    text::title1(format_ms_clock(self.sw_elapsed_ms, true))
                        .font(font::semibold()),
                    row![
                        button::suggested(start_label).on_press(Message::StopwatchToggle),
                        button::standard(fl!("lap")).on_press_maybe(
                            (self.sw_elapsed_ms > 0).then_some(Message::StopwatchLap)
                        ),
                        button::standard(fl!("reset")).on_press(Message::StopwatchReset),
                    ]
                    .spacing(12),
                    scrollable(laps).height(Length::Fill),
                ]
                .spacing(16)
                .align_x(Alignment::Center)
                .width(Length::Fill)
                .into()
            }
        };

        column![
            container(tab_bar)
                .width(Length::Fill)
                .center_x(Length::Fill),
            body,
        ]
        .spacing(16)
        .padding(18)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}
