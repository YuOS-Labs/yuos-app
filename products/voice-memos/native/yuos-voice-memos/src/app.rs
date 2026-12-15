// SPDX-License-Identifier: GPL-3.0-only

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use cosmic::app::{Core, Task};
use cosmic::iced::widget::{canvas, column, container, row, scrollable};
use cosmic::iced::{Alignment, Color, Length, Point, Rectangle, Size, Subscription, time};
use cosmic::widget::{button, text, text_input};
use cosmic::{Application, Element, font, theme};

const SAMPLE_RATE: u32 = 16_000;

#[derive(Debug, Clone)]
struct Memo {
    id: String,
    title: String,
    path: PathBuf,
    created_secs: u64,
    duration_secs: f32,
    peaks: Vec<f32>,
    transcript: String,
}

#[derive(Debug, Clone)]
pub enum Message {
    Tick,
    SearchChanged(String),
    Select(String),
    TitleChanged(String),
    ToggleRecord,
    TogglePlay,
    DeleteSelected,
    Transcribe,
    Transcribed(String, Result<String, String>),
}

pub struct VoiceMemosApp {
    core: Core,
    zh: bool,
    dir: PathBuf,
    memos: Vec<Memo>,
    selected: Option<String>,
    search: String,
    title_draft: String,
    recording: Option<ActiveChild>,
    playing: Option<ActiveChild>,
    transcribing: Option<String>,
    error: Option<String>,
}

struct ActiveChild {
    child: Child,
    started: Instant,
    memo_id: String,
}

impl Drop for VoiceMemosApp {
    fn drop(&mut self) {
        stop_child(&mut self.recording);
        stop_child(&mut self.playing);
    }
}

fn is_zh() -> bool {
    std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_default()
        .to_ascii_lowercase()
        .starts_with("zh")
}

fn memos_dir() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")
        });
    base.join("yuos").join("voice-memos")
}

fn stop_child(slot: &mut Option<ActiveChild>) -> Option<ActiveChild> {
    let mut active = slot.take()?;
    let _ = Command::new("/usr/bin/kill")
        .args(["-INT", &active.child.id().to_string()])
        .status();
    for _ in 0..20 {
        if matches!(active.child.try_wait(), Ok(Some(_))) {
            return Some(active);
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let _ = active.child.kill();
    let _ = active.child.wait();
    Some(active)
}

fn parse_wav_peaks(path: &Path, bars: usize) -> (f32, Vec<f32>) {
    let Ok(bytes) = fs::read(path) else {
        return (0.0, vec![0.08; bars]);
    };
    if bytes.len() <= 44 {
        return (0.0, vec![0.08; bars]);
    }
    let pcm = &bytes[44..];
    let samples = pcm.len() / 2;
    let duration = samples as f32 / SAMPLE_RATE as f32;
    if samples == 0 || bars == 0 {
        return (duration, vec![0.08; bars]);
    }
    let step = (samples / bars).max(1);
    let mut peaks = Vec::with_capacity(bars);
    for i in 0..bars {
        let start = i * step;
        let end = ((i + 1) * step).min(samples);
        let mut max_amp: f32 = 0.0;
        let stride = ((end - start) / 64).max(1);
        let mut s = start;
        while s < end {
            let idx = s * 2;
            let sample = i16::from_le_bytes([pcm[idx], pcm[idx + 1]]) as f32 / 32768.0;
            let amp = sample.abs();
            if amp > max_amp {
                max_amp = amp;
            }
            s += stride;
        }
        peaks.push(max_amp.clamp(0.06, 1.0));
    }
    (duration, peaks)
}

fn load_memos(dir: &Path) -> Vec<Memo> {
    let _ = fs::create_dir_all(dir);
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut list = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("wav") {
            continue;
        }
        let Some(id) = path.file_stem().and_then(|s| s.to_str()).map(str::to_owned) else {
            continue;
        };
        let created_secs = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let title_path = path.with_extension("title");
        let title = fs::read_to_string(&title_path)
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| id.clone());
        let transcript = fs::read_to_string(path.with_extension("txt")).unwrap_or_default();
        let (duration_secs, peaks) = parse_wav_peaks(&path, 72);
        list.push(Memo {
            id,
            title,
            path,
            created_secs,
            duration_secs,
            peaks,
            transcript,
        });
    }
    list.sort_by(|a, b| b.created_secs.cmp(&a.created_secs));
    list
}

fn format_duration(secs: f32) -> String {
    let total = secs.max(0.0).round() as u64;
    let mins = total / 60;
    let rem = total % 60;
    format!("{mins:02}:{rem:02}")
}

async fn run_transcribe(path: PathBuf) -> Result<String, String> {
    let output = tokio::process::Command::new("/usr/local/bin/yu")
        .args(["model", "transcribe"])
        .arg(&path)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if err.is_empty() {
            "Transcription failed".into()
        } else {
            err
        });
    }
    let val: serde_json::Value =
        serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    let text = val["text"]
        .as_str()
        .or_else(|| val["transcript"].as_str())
        .unwrap_or_default()
        .trim()
        .to_owned();
    let _ = fs::write(path.with_extension("txt"), &text);
    Ok(text)
}

struct WaveformCanvas {
    peaks: Vec<f32>,
    progress: f32,
    recording: bool,
}

impl canvas::Program<Message, cosmic::Theme, cosmic::Renderer> for WaveformCanvas {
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
        let count = self.peaks.len().max(1);
        let gap = 3.0;
        let bar_w = ((bounds.width - gap * (count as f32 - 1.0)) / count as f32).max(2.0);
        let mid_y = bounds.height * 0.5;
        for (i, &peak) in self.peaks.iter().enumerate() {
            let x = i as f32 * (bar_w + gap);
            let h = (peak * bounds.height * 0.86).max(4.0);
            let ratio = i as f32 / count as f32;
            let color = if self.recording {
                Color::from_rgb8(255, 69, 58)
            } else if ratio <= self.progress {
                Color::from_rgb8(10, 132, 255)
            } else {
                Color::from_rgba(0.55, 0.58, 0.65, 0.45)
            };
            frame.fill_rectangle(
                Point::new(x, mid_y - h * 0.5),
                Size::new(bar_w, h),
                color,
            );
        }
        vec![frame.into_geometry()]
    }
}

impl VoiceMemosApp {
    fn current_memo(&self) -> Option<&Memo> {
        let id = self.selected.as_deref()?;
        self.memos.iter().find(|m| m.id == id)
    }

    fn reload(&mut self, select_id: Option<String>) {
        self.memos = load_memos(&self.dir);
        self.selected = select_id
            .filter(|id| self.memos.iter().any(|m| &m.id == id))
            .or_else(|| self.memos.first().map(|m| m.id.clone()));
        self.title_draft = self
            .current_memo()
            .map(|m| m.title.clone())
            .unwrap_or_default();
    }
}

impl Application for VoiceMemosApp {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;

    const APP_ID: &'static str = "com.yuos.VoiceMemos";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, _flags: ()) -> (Self, Task<Message>) {
        let dir = memos_dir();
        let memos = load_memos(&dir);
        let selected = memos.first().map(|m| m.id.clone());
        let title_draft = memos.first().map(|m| m.title.clone()).unwrap_or_default();
        (
            Self {
                core,
                zh: is_zh(),
                dir,
                memos,
                selected,
                search: String::new(),
                title_draft,
                recording: None,
                playing: None,
                transcribing: None,
                error: None,
            },
            Task::none(),
        )
    }

    fn subscription(&self) -> Subscription<Message> {
        if self.recording.is_some() || self.playing.is_some() {
            time::every(Duration::from_millis(120)).map(|_| Message::Tick)
        } else {
            Subscription::none()
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick => {
                if let Some(play) = self.playing.as_mut() {
                    if matches!(play.child.try_wait(), Ok(Some(_))) {
                        self.playing = None;
                    }
                }
            }
            Message::SearchChanged(q) => self.search = q,
            Message::Select(id) => {
                stop_child(&mut self.playing);
                self.selected = Some(id);
                self.title_draft = self
                    .current_memo()
                    .map(|m| m.title.clone())
                    .unwrap_or_default();
                self.error = None;
            }
            Message::TitleChanged(title) => {
                self.title_draft = title.clone();
                if let Some(memo) = self.memos.iter_mut().find(|m| Some(&m.id) == self.selected.as_ref()) {
                    memo.title = title.clone();
                    let _ = fs::write(memo.path.with_extension("title"), title.trim());
                }
            }
            Message::ToggleRecord => {
                self.error = None;
                stop_child(&mut self.playing);
                if let Some(active) = stop_child(&mut self.recording) {
                    self.reload(Some(active.memo_id));
                } else {
                    let _ = fs::create_dir_all(&self.dir);
                    let ts = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    let id = format!("memo-{ts}");
                    let path = self.dir.join(format!("{id}.wav"));
                    let title = if self.zh {
                        format!("录音 {}", self.memos.len() + 1)
                    } else {
                        format!("Recording {}", self.memos.len() + 1)
                    };
                    let _ = fs::write(path.with_extension("title"), &title);
                    match Command::new("/usr/bin/pw-record")
                        .args(["--rate", "16000", "--channels", "1", "--format", "s16"])
                        .arg(&path)
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                    {
                        Ok(child) => {
                            self.recording = Some(ActiveChild {
                                child,
                                started: Instant::now(),
                                memo_id: id,
                            });
                        }
                        Err(e) => self.error = Some(e.to_string()),
                    }
                }
            }
            Message::TogglePlay => {
                self.error = None;
                if self.recording.is_some() {
                    return Task::none();
                }
                if self.playing.is_some() {
                    stop_child(&mut self.playing);
                    return Task::none();
                }
                if let Some(memo) = self.current_memo().cloned() {
                    match Command::new("/usr/bin/pw-play")
                        .arg(&memo.path)
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                    {
                        Ok(child) => {
                            self.playing = Some(ActiveChild {
                                child,
                                started: Instant::now(),
                                memo_id: memo.id,
                            });
                        }
                        Err(e) => self.error = Some(e.to_string()),
                    }
                }
            }
            Message::DeleteSelected => {
                stop_child(&mut self.playing);
                if let Some(memo) = self.current_memo().cloned() {
                    let _ = fs::remove_file(&memo.path);
                    let _ = fs::remove_file(memo.path.with_extension("title"));
                    let _ = fs::remove_file(memo.path.with_extension("txt"));
                    self.reload(None);
                }
            }
            Message::Transcribe => {
                if self.transcribing.is_some() || self.recording.is_some() {
                    return Task::none();
                }
                if let Some(memo) = self.current_memo().cloned() {
                    self.error = None;
                    self.transcribing = Some(memo.id.clone());
                    let id = memo.id;
                    let path = memo.path;
                    return Task::perform(run_transcribe(path), move |res| {
                        cosmic::action::app(Message::Transcribed(id.clone(), res))
                    });
                }
            }
            Message::Transcribed(id, res) => {
                self.transcribing = None;
                match res {
                    Ok(transcript) => {
                        if let Some(memo) = self.memos.iter_mut().find(|m| m.id == id) {
                            memo.transcript = transcript;
                        }
                    }
                    Err(err) => self.error = Some(err),
                }
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let q = self.search.trim().to_ascii_lowercase();
        let mut list_col = column![].spacing(4);
        for memo in &self.memos {
            if !q.is_empty()
                && !memo.title.to_ascii_lowercase().contains(&q)
                && !memo.transcript.to_ascii_lowercase().contains(&q)
            {
                continue;
            }
            let selected = self.selected.as_deref() == Some(memo.id.as_str());
            let item_content = column![
                text::body(&memo.title).font(if selected { font::semibold() } else { font::default() }),
                text::caption(format_duration(memo.duration_secs)),
            ]
            .spacing(2);
            let id = memo.id.clone();
            let btn = button::custom(item_content)
                .class(if selected {
                    theme::Button::Suggested
                } else {
                    theme::Button::Text
                })
                .width(Length::Fill)
                .padding([8, 12])
                .on_press(Message::Select(id));
            list_col = list_col.push(btn);
        }

        let rec_label = if let Some(rec) = &self.recording {
            let secs = rec.started.elapsed().as_secs_f32();
            if self.zh {
                format!("停止录音  {}", format_duration(secs))
            } else {
                format!("Stop  {}", format_duration(secs))
            }
        } else if self.zh {
            "开始录音".into()
        } else {
            "Record".into()
        };

        let rec_btn = if self.recording.is_some() {
            button::destructive(rec_label)
        } else {
            button::suggested(rec_label)
        }
        .width(Length::Fill)
        .on_press(Message::ToggleRecord);

        let sidebar = container(
            column![
                text_input::search_input(if self.zh { "搜索录音" } else { "Search" }, &self.search)
                    .on_input(Message::SearchChanged),
                scrollable(list_col).height(Length::Fill),
                rec_btn,
            ]
            .spacing(12),
        )
        .width(Length::Fixed(260.0))
        .height(Length::Fill)
        .padding(14)
        .class(theme::Container::Card);

        let main_stage: Element<'_, Message> = if let Some(rec) = &self.recording {
            let elapsed = rec.started.elapsed().as_secs_f32();
            let live_peaks: Vec<f32> = (0..64)
                .map(|i| {
                    let phase = elapsed * 6.0 + i as f32 * 0.35;
                    (phase.sin().abs() * 0.65 + 0.15).clamp(0.1, 0.95)
                })
                .collect();
            column![
                text::title2(format_duration(elapsed)),
                canvas(WaveformCanvas {
                    peaks: live_peaks,
                    progress: 1.0,
                    recording: true,
                })
                .width(Length::Fill)
                .height(Length::Fixed(180.0)),
            ]
            .spacing(24)
            .align_x(Alignment::Center)
            .into()
        } else if let Some(memo) = self.current_memo() {
            let progress = self
                .playing
                .as_ref()
                .filter(|p| p.memo_id == memo.id)
                .map(|p| {
                    if memo.duration_secs > 0.0 {
                        (p.started.elapsed().as_secs_f32() / memo.duration_secs).clamp(0.0, 1.0)
                    } else {
                        0.0
                    }
                })
                .unwrap_or(0.0);
            let play_label = if self.playing.as_ref().is_some_and(|p| p.memo_id == memo.id) {
                if self.zh { "停止" } else { "Stop" }
            } else if self.zh {
                "播放"
            } else {
                "Play"
            };
            let transcribe_label = if self.transcribing.as_deref() == Some(memo.id.as_str()) {
                if self.zh { "正在转写…" } else { "Transcribing…" }
            } else if self.zh {
                "语音转文字"
            } else {
                "Transcribe"
            };
            let mut detail = column![
                row![
                    text_input::text_input("", &self.title_draft)
                        .on_input(Message::TitleChanged)
                        .width(Length::Fill),
                    button::destructive(if self.zh { "删除" } else { "Delete" })
                        .on_press(Message::DeleteSelected),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                canvas(WaveformCanvas {
                    peaks: memo.peaks.clone(),
                    progress,
                    recording: false,
                })
                .width(Length::Fill)
                .height(Length::Fixed(150.0)),
                row![
                    button::suggested(play_label).on_press(Message::TogglePlay),
                    button::standard(transcribe_label).on_press_maybe(
                        self.transcribing.is_none().then_some(Message::Transcribe)
                    ),
                    text::caption(format_duration(memo.duration_secs)),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            ]
            .spacing(16);
            if let Some(err) = &self.error {
                detail = detail.push(text::body(err));
            }
            if !memo.transcript.is_empty() {
                detail = detail.push(
                    container(scrollable(text::body(&memo.transcript)))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .padding(12)
                        .class(theme::Container::Card),
                );
            }
            detail.into()
        } else {
            container(text::title4(if self.zh {
                "点击左侧“开始录音”创建语音备忘录"
            } else {
                "Press Record to create a voice memo"
            }))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into()
        };

        row![
            sidebar,
            container(main_stage)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(20),
        ]
        .spacing(12)
        .padding(12)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}
