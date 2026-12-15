// SPDX-License-Identifier: GPL-3.0-only

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use cosmic::app::{Core, Task};
use cosmic::iced::widget::{column, container, row, scrollable, text_editor};
use cosmic::iced::{Alignment, Background, Border, Color, Length};
use cosmic::widget::{button, text, text_input};
use cosmic::{Application, Element, font, theme};

#[derive(Debug, Clone, Default)]
pub struct Flags {
    pub sticky: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StickyColor {
    Yellow,
    Blue,
    Green,
    Pink,
}

impl StickyColor {
    const ALL: [Self; 4] = [Self::Yellow, Self::Blue, Self::Green, Self::Pink];

    fn tint(self) -> Color {
        match self {
            Self::Yellow => Color::from_rgba(1.0, 0.93, 0.56, 0.22),
            Self::Blue => Color::from_rgba(0.42, 0.72, 1.0, 0.20),
            Self::Green => Color::from_rgba(0.45, 0.88, 0.58, 0.20),
            Self::Pink => Color::from_rgba(1.0, 0.55, 0.72, 0.20),
        }
    }

    fn dot(self) -> Color {
        match self {
            Self::Yellow => Color::from_rgb8(255, 214, 10),
            Self::Blue => Color::from_rgb8(10, 132, 255),
            Self::Green => Color::from_rgb8(48, 209, 88),
            Self::Pink => Color::from_rgb8(255, 55, 95),
        }
    }
}

#[derive(Debug, Clone)]
struct NoteItem {
    path: PathBuf,
    folder: String,
    title: String,
    preview: String,
    pinned: bool,
    modified_secs: u64,
}

#[derive(Debug, Clone)]
pub enum Message {
    SearchChanged(String),
    SelectFolder(Option<String>),
    SelectNote(PathBuf),
    NewNote,
    DeleteSelected,
    TogglePin,
    PopOutSticky,
    SetStickyColor(StickyColor),
    EditorAction(text_editor::Action),
}

pub struct NotesApp {
    core: Core,
    zh: bool,
    root_dir: PathBuf,
    sticky_mode: bool,
    sticky_color: StickyColor,
    folders: Vec<String>,
    selected_folder: Option<String>,
    notes: Vec<NoteItem>,
    selected_path: Option<PathBuf>,
    search: String,
    editor: text_editor::Content,
}

fn is_zh() -> bool {
    std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_default()
        .to_ascii_lowercase()
        .starts_with("zh")
}

fn notes_root() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")
        });
    base.join("yuos").join("notes")
}

fn parse_note_meta(path: &Path, folder: &str) -> NoteItem {
    let content = fs::read_to_string(path).unwrap_or_default();
    let pinned = content.starts_with("<!-- pinned -->");
    let body = content
        .strip_prefix("<!-- pinned -->\n")
        .or_else(|| content.strip_prefix("<!-- pinned -->"))
        .unwrap_or(&content);
    let mut lines = body.lines().map(str::trim).filter(|l| !l.is_empty());
    let first = lines.next().unwrap_or("Untitled");
    let title = first.trim_start_matches('#').trim().to_owned();
    let preview = lines.next().unwrap_or_default().chars().take(60).collect();
    let modified_secs = fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    NoteItem {
        path: path.to_path_buf(),
        folder: folder.to_owned(),
        title: if title.is_empty() { "Untitled".into() } else { title },
        preview,
        pinned,
        modified_secs,
    }
}

fn strip_pin_header(raw: &str) -> (bool, &str) {
    if let Some(rest) = raw.strip_prefix("<!-- pinned -->\n") {
        (true, rest)
    } else if let Some(rest) = raw.strip_prefix("<!-- pinned -->") {
        (true, rest)
    } else {
        (false, raw)
    }
}

fn scan_notes(root: &Path, zh: bool) -> (Vec<String>, Vec<NoteItem>) {
    let default_folders = if zh {
        ["备忘录", "待办", "灵感"]
    } else {
        ["Notes", "Tasks", "Ideas"]
    };
    for f in default_folders {
        let _ = fs::create_dir_all(root.join(f));
    }
    let mut folders = BTreeSet::new();
    let mut items = Vec::new();
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let folder = entry.file_name().to_string_lossy().into_owned();
                folders.insert(folder.clone());
                if let Ok(files) = fs::read_dir(&path) {
                    for f in files.flatten() {
                        let fp = f.path();
                        if fp.extension().and_then(|e| e.to_str()) == Some("md") {
                            items.push(parse_note_meta(&fp, &folder));
                        }
                    }
                }
            }
        }
    }
    items.sort_by(|a, b| {
        b.pinned
            .cmp(&a.pinned)
            .then_with(|| b.modified_secs.cmp(&a.modified_secs))
    });
    (folders.into_iter().collect(), items)
}

impl NotesApp {
    fn open_note(&mut self, path: PathBuf) {
        let raw = fs::read_to_string(&path).unwrap_or_default();
        let (_, body) = strip_pin_header(&raw);
        self.editor = text_editor::Content::with_text(body);
        self.selected_path = Some(path);
    }

    fn save_current(&mut self) {
        let Some(path) = self.selected_path.clone() else {
            return;
        };
        let pinned = self
            .notes
            .iter()
            .find(|n| n.path == path)
            .is_some_and(|n| n.pinned);
        let text = self.editor.text();
        let full = if pinned {
            format!("<!-- pinned -->\n{text}")
        } else {
            text
        };
        let _ = fs::write(&path, full);
        if let Some(item) = self.notes.iter_mut().find(|n| n.path == path) {
            let folder = item.folder.clone();
            *item = parse_note_meta(&path, &folder);
        }
    }

    fn create_note(&mut self) {
        let folder = self
            .selected_folder
            .clone()
            .or_else(|| self.folders.first().cloned())
            .unwrap_or_else(|| if self.zh { "备忘录" } else { "Notes" }.into());
        let dir = self.root_dir.join(&folder);
        let _ = fs::create_dir_all(&dir);
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let path = dir.join(format!("note-{ts}.md"));
        let initial = if self.zh { "# 新备忘录\n\n" } else { "# New Note\n\n" };
        let _ = fs::write(&path, initial);
        let (folders, notes) = scan_notes(&self.root_dir, self.zh);
        self.folders = folders;
        self.notes = notes;
        self.open_note(path);
    }
}

impl Application for NotesApp {
    type Executor = cosmic::executor::Default;
    type Flags = Flags;
    type Message = Message;

    const APP_ID: &'static str = "com.yuos.Notes";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, flags: Flags) -> (Self, Task<Message>) {
        let zh = is_zh();
        let root_dir = notes_root();
        let (folders, notes) = scan_notes(&root_dir, zh);
        let sticky_mode = flags.sticky.is_some();
        let mut app = Self {
            core,
            zh,
            root_dir,
            sticky_mode,
            sticky_color: StickyColor::Yellow,
            folders,
            selected_folder: None,
            notes,
            selected_path: None,
            search: String::new(),
            editor: text_editor::Content::new(),
        };
        if let Some(path) = flags.sticky {
            app.open_note(path);
        } else if let Some(first) = app.notes.first().map(|n| n.path.clone()) {
            app.open_note(first);
        } else {
            app.create_note();
        }
        (app, Task::none())
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SearchChanged(q) => self.search = q,
            Message::SelectFolder(folder) => self.selected_folder = folder,
            Message::SelectNote(path) => {
                self.save_current();
                self.open_note(path);
            }
            Message::NewNote => {
                self.save_current();
                self.create_note();
            }
            Message::DeleteSelected => {
                if let Some(path) = self.selected_path.take() {
                    let _ = fs::remove_file(&path);
                    let (folders, notes) = scan_notes(&self.root_dir, self.zh);
                    self.folders = folders;
                    self.notes = notes;
                    if let Some(next) = self.notes.first().map(|n| n.path.clone()) {
                        self.open_note(next);
                    } else {
                        self.editor = text_editor::Content::new();
                    }
                }
            }
            Message::TogglePin => {
                if let Some(path) = self.selected_path.clone() {
                    if let Some(item) = self.notes.iter_mut().find(|n| n.path == path) {
                        item.pinned = !item.pinned;
                    }
                    self.save_current();
                    self.notes.sort_by(|a, b| {
                        b.pinned
                            .cmp(&a.pinned)
                            .then_with(|| b.modified_secs.cmp(&a.modified_secs))
                    });
                }
            }
            Message::PopOutSticky => {
                self.save_current();
                if let Some(path) = &self.selected_path {
                    if let Ok(exe) = std::env::current_exe() {
                        let _ = Command::new(exe)
                            .arg("--sticky")
                            .arg(path)
                            .stdin(Stdio::null())
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .spawn();
                    }
                }
            }
            Message::SetStickyColor(c) => self.sticky_color = c,
            Message::EditorAction(action) => {
                let is_edit = action.is_edit();
                self.editor.perform(action);
                if is_edit {
                    self.save_current();
                }
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        if self.sticky_mode {
            let mut swatch_row = row![].spacing(6).align_y(Alignment::Center);
            for color in StickyColor::ALL {
                let active = self.sticky_color == color;
                let dot = container(text::body(""))
                    .width(Length::Fixed(16.0))
                    .height(Length::Fixed(16.0))
                    .class(theme::Container::custom(move |_| container::Style {
                        background: Some(Background::Color(color.dot())),
                        border: Border {
                            radius: 8.0.into(),
                            width: if active { 2.0 } else { 0.0 },
                            color: Color::WHITE,
                        },
                        ..Default::default()
                    }));
                swatch_row = swatch_row.push(
                    button::custom(dot)
                        .padding(2)
                        .class(theme::Button::Text)
                        .on_press(Message::SetStickyColor(color)),
                );
            }
            let tint = self.sticky_color.tint();
            return container(
                column![
                    swatch_row,
                    text_editor(&self.editor)
                        .on_action(Message::EditorAction)
                        .height(Length::Fill),
                ]
                .spacing(8),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(12)
            .class(theme::Container::custom(move |_| container::Style {
                background: Some(Background::Color(tint)),
                ..Default::default()
            }))
            .into();
        }

        let mut folder_bar = row![
            if self.selected_folder.is_none() {
                button::suggested(if self.zh { "全部" } else { "All" })
            } else {
                button::standard(if self.zh { "全部" } else { "All" })
            }
            .on_press(Message::SelectFolder(None)),
        ]
        .spacing(6);
        for f in &self.folders {
            let active = self.selected_folder.as_deref() == Some(f.as_str());
            let btn = if active {
                button::suggested(f.as_str())
            } else {
                button::standard(f.as_str())
            }
            .on_press(Message::SelectFolder(Some(f.clone())));
            folder_bar = folder_bar.push(btn);
        }

        let q = self.search.trim().to_ascii_lowercase();
        let mut list = column![].spacing(4);
        for note in &self.notes {
            if let Some(folder) = &self.selected_folder {
                if &note.folder != folder {
                    continue;
                }
            }
            if !q.is_empty()
                && !note.title.to_ascii_lowercase().contains(&q)
                && !note.preview.to_ascii_lowercase().contains(&q)
            {
                continue;
            }
            let selected = self.selected_path.as_ref() == Some(&note.path);
            let title_text = if note.pinned {
                format!("★ {}", note.title)
            } else {
                note.title.clone()
            };
            let item = column![
                text::body(title_text).font(if selected { font::semibold() } else { font::default() }),
                text::caption(&note.preview),
            ]
            .spacing(2);
            list = list.push(
                button::custom(item)
                    .class(if selected {
                        theme::Button::Suggested
                    } else {
                        theme::Button::Text
                    })
                    .width(Length::Fill)
                    .padding([8, 10])
                    .on_press(Message::SelectNote(note.path.clone())),
            );
        }

        let sidebar = container(
            column![
                row![
                    text_input::search_input(if self.zh { "搜索" } else { "Search" }, &self.search)
                        .on_input(Message::SearchChanged)
                        .width(Length::Fill),
                    button::suggested("+").on_press(Message::NewNote),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                scrollable(folder_bar).direction(scrollable::Direction::Horizontal(
                    scrollable::Scrollbar::default(),
                )),
                scrollable(list).height(Length::Fill),
            ]
            .spacing(10),
        )
        .width(Length::Fixed(276.0))
        .height(Length::Fill)
        .padding(12)
        .class(theme::Container::Card);

        let is_pinned = self
            .selected_path
            .as_ref()
            .and_then(|p| self.notes.iter().find(|n| &n.path == p))
            .is_some_and(|n| n.pinned);
        let toolbar = row![
            button::standard(if is_pinned {
                if self.zh { "取消置顶" } else { "Unpin" }
            } else if self.zh {
                "置顶"
            } else {
                "Pin"
            })
            .on_press_maybe(self.selected_path.is_some().then_some(Message::TogglePin)),
            button::standard(if self.zh { "弹出便签" } else { "Sticky" })
                .on_press_maybe(self.selected_path.is_some().then_some(Message::PopOutSticky)),
            button::destructive(if self.zh { "删除" } else { "Delete" })
                .on_press_maybe(self.selected_path.is_some().then_some(Message::DeleteSelected)),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let editor_pane = container(
            column![
                toolbar,
                text_editor(&self.editor)
                    .on_action(Message::EditorAction)
                    .height(Length::Fill),
            ]
            .spacing(10),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(14);

        row![sidebar, editor_pane]
            .spacing(12)
            .padding(12)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}
