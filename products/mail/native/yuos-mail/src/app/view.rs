// SPDX-License-Identifier: GPL-3.0-only

//! Mail's surfaces: sidebar, message list, reader, composer, and account setup.

use super::compose::{Change, ComposeState, Field, Style};
use super::{
    AccountField, AddAccountState, FolderForm, MailApp, Menu, Message, Provider, Translated, chat,
    foreign, later, parse_sender, settings, until,
};
use crate::backend::{
    self, Account, AttachmentSummary, Category, EVERY, Folder, FullMessage, HOME, Invitation,
    MessageSummary, STARRED,
};
use crate::clip::Clip;
use crate::panes::{Divider, GAP};
use crate::{fl, glass, icons, time, writing};
use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::clipboard::dnd::DndAction;
use cosmic::iced::core::text::{Ellipsize, EllipsizeHeightLimit};
use cosmic::iced::widget::text_editor::Binding;
use cosmic::iced::widget::{
    Column, Row, column, container, mouse_area, row, scrollable as iced_scrollable, stack,
    text_editor,
};
use cosmic::iced::{Alignment, Length, Padding, mouse};
use cosmic::widget::dnd_destination::dnd_destination_for_data;
use cosmic::widget::popover::{Position, popover};
use cosmic::widget::space::{horizontal as h_space, vertical as v_space};
use cosmic::widget::{Id, button, text, text_input, tooltip};
use cosmic::{Element, Renderer, Theme, font, theme};

type Text<'a> = cosmic::iced::widget::Text<'a, Theme, Renderer>;

pub(super) const BAR: f32 = 52.0;
const READING_WIDTH: f32 = 700.0;
/// Width of the strip that takes hold of a divider.
const GRIP: f32 = 8.0;

pub fn compose_to_id() -> Id {
    Id::new("compose-to")
}

pub fn compose_cc_id() -> Id {
    Id::new("compose-cc")
}

pub fn compose_body_id() -> Id {
    Id::new("compose-body")
}

pub fn compose_intent_id() -> Id {
    Id::new("compose-intent")
}

pub fn search_id() -> Id {
    Id::new("search")
}

pub fn list_id() -> Id {
    Id::new("messages")
}

pub fn reader_id() -> Id {
    Id::new("reader")
}

pub fn account_email_id() -> Id {
    Id::new("account-email")
}

pub fn account_password_id() -> Id {
    Id::new("account-password")
}

pub fn field_id(name: &'static str) -> Id {
    Id::new(name)
}

/// A text field inside a tinted block.
pub(super) fn bare_field<'a>(
    hint: impl Into<std::borrow::Cow<'a, str>>,
    value: &'a str,
) -> text_input::TextInput<'a, Message> {
    text_input::text_input(hint, value)
        .style(glass::bare_input())
        .size(14.0)
        .padding([13, 16])
        .width(Length::Fill)
}

pub(super) fn label<'a>(content: impl Into<std::borrow::Cow<'a, str>> + 'a, size: f32) -> Text<'a> {
    text::body(content)
        .size(size)
        .line_height(cosmic::iced::core::text::LineHeight::Relative(1.4))
}

pub(super) fn one_line(content: Text<'_>) -> Text<'_> {
    content.ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
}

pub(super) fn strong<'a>(
    content: impl Into<std::borrow::Cow<'a, str>> + 'a,
    size: f32,
) -> Text<'a> {
    label(content, size).font(font::semibold())
}

/// Overlay scrollbar that stays hidden until the pointer is over the content.
pub(super) fn scroll<'a>(id: Id, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    scroller(id, content).into()
}

pub(super) fn scroller<'a>(
    id: Id,
    content: impl Into<Element<'a, Message>>,
) -> iced_scrollable::Scrollable<'a, Message, Theme, Renderer> {
    iced_scrollable(content)
        .id(id)
        .direction(iced_scrollable::Direction::Vertical(
            iced_scrollable::Scrollbar::new()
                .width(4)
                .scroller_width(4)
                .margin(3),
        ))
        .class(theme::iced::Scrollable::Minimal)
        .width(Length::Fill)
        .height(Length::Fill)
}

/// The top of the window. It lies under everything else and moves the window
/// wherever nothing above it takes the press.
fn title_bar<'a>() -> Element<'a, Message> {
    mouse_area(
        container(h_space())
            .width(Length::Fill)
            .height(Length::Fixed(BAR + 9.0)),
    )
    .on_drag(Message::WindowDrag)
    .on_double_click(Message::WindowToggleMaximize)
    .into()
}

fn grip<'a>(divider: Divider) -> Element<'a, Message> {
    mouse_area(
        container(v_space())
            .width(Length::Fixed(GRIP))
            .height(Length::Fill),
    )
    .interaction(mouse::Interaction::ResizingHorizontally)
    .on_press(Message::DividerPressed(divider))
    .on_release(Message::DividerReleased)
    .on_double_press(Message::DividerReset(divider))
    .into()
}

pub(super) fn tool<'a>(
    icon: &'static [u8],
    hint: String,
    message: impl Into<Option<Message>>,
) -> Element<'a, Message> {
    tooltip(
        button::custom(icons::line(icon, 16))
            .padding(8)
            .class(glass::ghost(false))
            .on_press_maybe(message.into()),
        text::caption(hint),
        tooltip::Position::Bottom,
    )
    .into()
}

pub(super) fn avatar<'a>(name: &str, key: &str, size: f32) -> Element<'a, Message> {
    let initial = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map_or_else(|| "?".to_string(), |c| c.to_uppercase().to_string());
    container(strong(initial, size * 0.42))
        .center_x(Length::Fixed(size))
        .center_y(Length::Fixed(size))
        .class(glass::avatar(key))
        .into()
}

fn dot<'a>(visible: bool) -> Element<'a, Message> {
    let space = container(v_space().height(Length::Fixed(7.0)))
        .width(Length::Fixed(7.0))
        .height(Length::Fixed(7.0));
    if visible {
        space
            .class(theme::Container::custom(glass::unread_dot))
            .into()
    } else {
        space.into()
    }
}

fn compose_button<'a>() -> Element<'a, Message> {
    tooltip(
        button::custom(icons::line(icons::COMPOSE, 16))
            .padding(8)
            .class(glass::primary(9.0))
            .on_press(Message::Compose),
        text::caption(fl!("compose")),
        tooltip::Position::Bottom,
    )
    .into()
}

/// A place in the folded sidebar, with a dot where unread mail waits.
fn rail_item<'a>(
    icon: &'static [u8],
    name: String,
    active: bool,
    unread: bool,
    message: Message,
) -> Element<'a, Message> {
    let icon = icons::line(icon, 16);
    let icon = if active {
        icon
    } else {
        icon.class(glass::muted_icon())
    };
    tooltip(
        button::custom(stack![
            container(icon)
                .center_x(Length::Fixed(24.0))
                .center_y(Length::Fixed(23.0)),
            container(dot(unread))
                .width(Length::Fill)
                .align_x(Horizontal::Right),
        ])
        .padding([5, 6])
        .class(glass::item(active))
        .on_press(message),
        text::caption(name),
        tooltip::Position::Right,
    )
    .into()
}

pub(super) fn pill<'a>(
    icon: &'static [u8],
    content: String,
    message: Message,
) -> Element<'a, Message> {
    button::custom(
        row![icons::line(icon, 15), label(content, 13.0)]
            .spacing(7)
            .align_y(Alignment::Center),
    )
    .padding([7, 14])
    .class(glass::soft())
    .on_press(message)
    .into()
}

pub(super) fn segments<'a>(
    options: Vec<(String, Message)>,
    selected: usize,
) -> Element<'a, Message> {
    container(Row::with_children(
        options
            .into_iter()
            .enumerate()
            .map(|(index, (content, message))| {
                button::custom(label(content, 12.5))
                    .padding([3, 10])
                    .class(glass::segment(index == selected))
                    .on_press(message)
                    .into()
            })
            .collect::<Vec<_>>(),
    ))
    .padding(2)
    .class(theme::Container::custom(glass::segment_track))
    .into()
}

pub(super) fn menu<'a>(items: Column<'a, Message, Theme>, width: f32) -> Element<'a, Message> {
    container(
        container(items.spacing(1))
            .width(Length::Fixed(width))
            .padding(6)
            .class(theme::Container::custom(glass::menu)),
    )
    .padding([6, 10, 24, 10])
    .into()
}

pub(super) fn menu_item<'a>(
    icon: Option<&'static [u8]>,
    name: String,
    message: Message,
) -> Element<'a, Message> {
    let mut line = Row::new().spacing(10).align_y(Alignment::Center);
    if let Some(icon) = icon {
        line = line.push(icons::line(icon, 16).class(glass::muted_icon()));
    }
    button::custom(line.push(one_line(label(name, 13.5))))
        .width(Length::Fill)
        .padding([7, 10])
        .class(glass::item(false))
        .on_press(message)
        .into()
}

pub(super) fn menu_line<'a>() -> Element<'a, Message> {
    container(glass::hairline()).padding([5, 8]).into()
}

pub(super) fn folder_label(folder: &Folder) -> String {
    match folder.id.as_str() {
        "INBOX" => fl!("folder-inbox"),
        "Drafts" => fl!("folder-drafts"),
        "Outbox" => fl!("folder-outbox"),
        "Snoozed" => fl!("folder-snoozed"),
        "Sent" => fl!("folder-sent"),
        "Archive" => fl!("folder-archive"),
        "Trash" => fl!("folder-trash"),
        "Junk" | "Spam" => fl!("folder-junk"),
        _ if folder.name.is_empty() => folder.id.clone(),
        _ => folder.name.clone(),
    }
}

/// What the owner reads for the inbox's notices or newsletters.
fn category_name(id: &str) -> String {
    match id {
        "notice" => fl!("notices"),
        "newsletter" => fl!("newsletters"),
        _ => fl!("personal"),
    }
}

pub(super) fn folder_icon(folder: &Folder) -> &'static [u8] {
    if folder.id == STARRED {
        return icons::STAR;
    }
    if folder.id == HOME {
        return icons::HOME;
    }
    let by_name = |name: &str| match name {
        "inbox" => Some(icons::INBOX),
        "drafts" => Some(icons::DRAFTS),
        "outbox" => Some(icons::OUTBOX),
        "snoozed" => Some(icons::CLOCK),
        "sent" => Some(icons::SENT),
        "archive" | "archives" => Some(icons::ARCHIVE),
        "trash" => Some(icons::TRASH),
        "junk" | "spam" => Some(icons::JUNK),
        _ => None,
    };
    folder
        .special_use
        .iter()
        .find_map(|name| by_name(name))
        .or_else(|| by_name(&folder.id.to_ascii_lowercase()))
        .unwrap_or(icons::FOLDER)
}

fn provider_icon(provider: Provider) -> &'static [u8] {
    match provider {
        Provider::Google => icons::GOOGLE,
        Provider::Outlook => icons::OUTLOOK,
        Provider::ICloud => icons::ICLOUD,
        Provider::Qq => icons::QQ,
        Provider::NetEase => icons::NETEASE,
        Provider::Other => icons::IMAP,
    }
}

fn account_title(account: &Account) -> String {
    if account.email.is_empty() {
        account.name.clone()
    } else {
        account.email.clone()
    }
}

fn clock(at: &time::Local) -> String {
    format!("{:02}:{:02}", at.hour, at.minute)
}

pub(super) fn list_date(iso: &str, today: i64) -> String {
    let Some(at) = time::local(iso) else {
        return iso.chars().take(10).collect();
    };
    if today - at.day_number <= 1 {
        clock(&at)
    } else if today - at.day_number < 300 {
        fl!("short-date", month = at.month, day = at.day)
    } else {
        format!("{}/{}/{}", at.year, at.month, at.day)
    }
}

fn day(at: &time::Local) -> String {
    if (time::today() - at.day_number).abs() < 300 {
        fl!("short-date", month = at.month, day = at.day)
    } else {
        format!("{}/{}/{}", at.year, at.month, at.day)
    }
}

fn full_date(iso: &str) -> String {
    let Some(at) = time::local(iso) else {
        return iso.chars().take(16).collect();
    };
    format!("{} {}", day(&at), clock(&at))
}

/// A chosen time, without the date when it is today.
pub(super) fn short_moment(at: jiff::civil::DateTime) -> String {
    let clock = format!("{:02}:{:02}", at.hour(), at.minute());
    let today = jiff::Zoned::now().date();
    if at.date() == today {
        return clock;
    }
    if at.year() != today.year() {
        return format!("{}/{}/{} {clock}", at.year(), at.month(), at.day());
    }
    let day = fl!(
        "short-date",
        month = i32::from(at.month()),
        day = i32::from(at.day())
    );
    format!("{day} {clock}")
}

/// Files that a double click would run as a program.
pub(super) fn runs(name: &str) -> bool {
    let extension = name.rsplit('.').next().unwrap_or_default();
    [
        "appimage",
        "bat",
        "com",
        "deb",
        "desktop",
        "exe",
        "flatpakref",
        "jar",
        "js",
        "msi",
        "pl",
        "ps1",
        "py",
        "rpm",
        "run",
        "scr",
        "sh",
        "vbs",
    ]
    .contains(&extension.to_ascii_lowercase().as_str())
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The message as one HTML page with its heading.
pub(super) fn printed(message: &FullMessage) -> String {
    let summary = &message.summary;
    let everyone = summary.recipients.iter().chain(&message.cc);
    let recipients = everyone.map(String::as_str).collect::<Vec<_>>().join(", ");
    let body = if message.html.trim().is_empty() {
        format!(
            "<div style=\"white-space:pre-wrap\">{}</div>",
            escaped(&message.body)
        )
    } else {
        message.html.clone()
    };
    format!(
        "<h2 style=\"margin:0 0 12px\">{}</h2><div style=\"color:#52525b;font-size:13px\">{}<br>{} {}<br>{}</div>\
         <div style=\"border-top:1px solid #d4d4d8;margin:14px 0 20px\"></div>{body}",
        escaped(&subject_or_placeholder(&summary.subject)),
        escaped(&summary.sender),
        fl!("to"),
        escaped(&recipients),
        full_date(&summary.date),
    )
}

/// When an event takes place, without repeating the date for its end.
pub(super) fn event_time(start: &str, end: &str, all_day: bool) -> String {
    match (time::local(start), time::local(end)) {
        (Some(from), _) if all_day => day(&from),
        (Some(from), Some(to)) if from.day_number == to.day_number => {
            format!("{} – {}", full_date(start), clock(&to))
        }
        (_, Some(_)) => format!("{} – {}", full_date(start), full_date(end)),
        _ => full_date(start),
    }
}

fn day_group(iso: &str, today: i64) -> String {
    match time::local(iso).map(|at| today - at.day_number) {
        Some(..=0) => fl!("group-today"),
        Some(1) => fl!("group-yesterday"),
        Some(2..=6) => fl!("group-week"),
        _ => fl!("group-earlier"),
    }
}

fn file_size(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{} KB", bytes / 1024),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

/// Content on a tinted tile that opens something.
pub(super) fn button_row<'a>(
    content: impl Into<Element<'a, Message>>,
    message: Message,
) -> Element<'a, Message> {
    button::custom(content)
        .width(Length::Fill)
        .padding([8, 12])
        .class(glass::tile())
        .on_press(message)
        .into()
}

/// A tinted block of its own.
pub(super) fn group_card<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .padding([12, 16])
        .width(Length::Fill)
        .class(theme::Container::custom(glass::group))
        .into()
}

pub(super) fn copy_button<'a>(code: &str) -> Element<'a, Message> {
    pill(icons::COPY, fl!("copy"), Message::Copy(code.to_string()))
}

/// The code of a message that just arrived, to copy it without opening the message.
fn code_chip(message: &MessageSummary) -> Option<Element<'_, Message>> {
    (!message.code.is_empty() && time::within(&message.date, 30)).then(|| {
        button::custom(
            row![
                icons::line(icons::COPY, 12),
                label(message.code.as_str(), 12.0)
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([1, 8])
        .class(glass::soft())
        .on_press(Message::Copy(message.code.clone()))
        .into()
    })
}

pub(super) fn prose<'a>(content: String) -> Text<'a> {
    label(content, 13.5).line_height(cosmic::iced::core::text::LineHeight::Relative(1.6))
}

impl MailApp {
    pub(super) fn root(&self) -> Element<'_, Message> {
        let mut layers = if self.accounts.is_empty() && !self.loading_accounts {
            stack![self.welcome()]
        } else {
            let room = self.room();
            let split = self.panes.split(room);
            let beside = self.chat_beside();
            let content: Element<'_, Message> = if self.chat.open && beside.is_none() {
                self.chat_pane(false)
            } else {
                match (self.selected_id.is_some(), split && !self.at_home()) {
                    (false, _) if self.at_home() => self.home_page(),
                    (false, _) => self.list(true),
                    (true, false) => self.reader(false),
                    (true, true) => {
                        row![self.list(false), glass::v_hairline(), self.reader(true)].into()
                    }
                }
            };
            let base = container(
                row![
                    if self.panes.folded {
                        self.rail()
                    } else {
                        self.sidebar()
                    },
                    container(
                        container(content)
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .padding(1)
                            .class(theme::Container::custom(glass::sheet)),
                    )
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .padding([8, 8, 8, 0]),
                ]
                .push_maybe(beside.map(|width| {
                    container(
                        container(self.chat_pane(true))
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .padding(1)
                            .class(theme::Container::custom(glass::sheet)),
                    )
                    .width(Length::Fixed(width + GAP))
                    .height(Length::Fill)
                    .padding([8, 8, 8, 0])
                })),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .class(theme::Container::custom(glass::ground));
            let listed = split && self.selected_id.is_some() && !self.at_home();
            stack![base, self.dividers(listed)]
        };
        if self.dragging.is_some() {
            layers = layers.push(
                mouse_area(
                    container(h_space())
                        .width(Length::Fill)
                        .height(Length::Fill),
                )
                .interaction(mouse::Interaction::ResizingHorizontally),
            );
        }
        if let Some(state) = &self.compose {
            layers = layers.push(self.composer(state));
        } else if let Some(state) = &self.add_account
            && !self.accounts.is_empty()
        {
            layers = layers.push(self.account_dialog(state));
        } else if let Some(form) = &self.account_form {
            layers = layers.push(self.settings_window(form));
        } else if let Some(form) = &self.folder_form {
            layers = layers.push(folder_dialog(form));
        }
        if let Some(later) = &self.later {
            layers = layers.push(self.later_dialog(later));
        }
        if let Some(notice) = self.notice.as_ref().filter(|_| self.compose.is_none()) {
            let undo = self.undo.is_some().then_some(Message::Undo);
            layers = layers.push(toast(notice, undo));
        }
        layers.push_under(title_bar()).into()
    }

    /// Strips over the lines between the panes, to move them by.
    fn dividers(&self, split: bool) -> Element<'_, Message> {
        let room = self.room();
        let mut places = vec![(Divider::Sidebar, self.panes.at(Divider::Sidebar, room))];
        if split {
            // Clear of the list's scrollbar.
            places.push((Divider::List, self.panes.at(Divider::List, room) + 3.0));
        }
        if self.chat_beside().is_some() {
            places.push((Divider::Chat, self.panes.at(Divider::Chat, self.width)));
        }
        let mut line = Row::new();
        let mut end = 0.0;
        for (divider, at) in places {
            let start = at - GRIP / 2.0;
            line = line
                .push(h_space().width(Length::Fixed(start - end)))
                .push(grip(divider));
            end = start + GRIP;
        }
        line.into()
    }

    pub(super) fn window_controls(&self) -> Element<'_, Message> {
        let control = |bytes: &'static [u8], message: Message, class: theme::Button| {
            button::custom(icons::line(bytes, 16))
                .padding(8)
                .class(class)
                .on_press(message)
        };
        row![
            control(
                icons::WINDOW_MINIMIZE,
                Message::WindowMinimize,
                glass::ghost(false)
            ),
            control(
                if self.core.window.is_maximized {
                    icons::WINDOW_RESTORE
                } else {
                    icons::WINDOW_MAXIMIZE
                },
                Message::WindowToggleMaximize,
                glass::ghost(false),
            ),
            control(
                icons::WINDOW_CLOSE,
                Message::WindowClose,
                glass::window_close()
            ),
        ]
        .align_y(Alignment::Center)
        .into()
    }

    fn account_avatar<'a>(&self, account: &Account, size: f32) -> Element<'a, Message> {
        if account.id == EVERY {
            container(icons::line(icons::INBOX, (size * 0.55) as u16))
                .center_x(Length::Fixed(size))
                .center_y(Length::Fixed(size))
                .class(theme::Container::custom(glass::all_accounts))
                .into()
        } else {
            let name = if account.name.is_empty() {
                &account.email
            } else {
                &account.name
            };
            avatar(name, &account.email, size)
        }
    }

    fn account_switcher(&self) -> Element<'_, Message> {
        let Some(account) = self
            .active_account
            .as_ref()
            .and_then(|id| self.accounts.iter().find(|account| &account.id == id))
        else {
            return h_space().into();
        };
        let mut face = row![self.account_avatar(account, 24.0)]
            .spacing(8)
            .align_y(Alignment::Center);
        if !self.panes.folded {
            let name = if account.name.is_empty() {
                account_title(account)
            } else {
                account.name.clone()
            };
            face = face
                .push(
                    container(one_line(strong(name, 13.5)))
                        .max_width(self.panes.sidebar(self.room()) - 166.0),
                )
                .push(icons::line(icons::CHEVRON_DOWN, 14).class(glass::faint_icon()));
        }
        let trigger = button::custom(face)
            .padding([5, 6])
            .class(glass::item(self.menu == Some(Menu::Accounts)))
            .on_press(Message::ToggleMenu(Menu::Accounts));

        let anchor = popover(trigger)
            .position(Position::Bottom)
            .on_close(Message::CloseMenus);
        if self.menu != Some(Menu::Accounts) {
            return anchor.into();
        }

        let mut items = Column::new();
        for candidate in &self.accounts {
            let mut line = row![
                self.account_avatar(candidate, 22.0),
                one_line(label(account_title(candidate), 13.5)).width(Length::Fill),
            ]
            .spacing(10)
            .align_y(Alignment::Center);
            if candidate.id == account.id {
                line = line.push(icons::line(icons::CHECK, 15).class(glass::accent_icon()));
            }
            let mut entry = row![
                button::custom(line)
                    .width(Length::Fill)
                    .padding([7, 8])
                    .class(glass::item(false))
                    .on_press(Message::AccountSelected(candidate.id.clone()))
            ]
            .align_y(Alignment::Center);
            if candidate.id != EVERY {
                entry = entry.push(tool(
                    icons::SETTINGS,
                    fl!("account-settings"),
                    Message::Settings(settings::Change::Open(candidate.id.clone())),
                ));
            }
            items = items.push(entry);
        }
        items = items.push(menu_line()).push(
            button::custom(
                row![
                    container(icons::line(icons::PLUS, 16).class(glass::muted_icon()))
                        .center_x(Length::Fixed(22.0)),
                    label(fl!("add-account"), 13.5),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([7, 8])
            .class(glass::item(false))
            .on_press(Message::OpenAddAccount),
        );
        anchor.popup(menu(items, 264.0)).into()
    }

    fn sidebar(&self) -> Element<'_, Message> {
        let top = row![
            self.account_switcher(),
            h_space(),
            tool(icons::SIDEBAR, fl!("hide-sidebar"), Message::FoldSidebar),
            compose_button(),
        ]
        .spacing(4)
        .height(Length::Fixed(BAR))
        .align_y(Alignment::Center);

        let mut search = text_input::text_input(fl!("search"), &self.search)
            .id(search_id())
            .on_input(Message::SearchChanged)
            .on_submit(|_| Message::SearchEverywhere)
            .leading_icon(
                icons::line(icons::SEARCH, 15)
                    .class(glass::muted_icon())
                    .into(),
            )
            .style(glass::bare_input())
            .size(13.5)
            .padding([7, 10])
            .width(Length::Fill);
        if !self.search.is_empty() {
            search = search.trailing_icon(
                button::custom(icons::line(icons::CLOSE, 13))
                    .padding(2)
                    .class(glass::ghost(false))
                    .on_press(Message::SearchChanged(String::new()))
                    .into(),
            );
        }

        let searching = self.searching();
        let mut folders = Column::new().spacing(2);
        for folder in &self.folders {
            let active = folder.id == self.active_folder && !searching;
            let icon = icons::line(folder_icon(folder), 16);
            let name = one_line(if active {
                strong(folder_label(folder), 13.5)
            } else {
                label(folder_label(folder), 13.5)
            })
            .width(Length::Fill);
            let mut line = row![
                if active {
                    icon
                } else {
                    icon.class(glass::muted_icon())
                },
                name
            ]
            .spacing(10)
            .align_y(Alignment::Center);
            let count = folder.waiting();
            if count > 0 {
                line = line.push(label(count.to_string(), 12.0).class(glass::muted()));
            }
            folders = folders.push(
                button::custom(line)
                    .width(Length::Fill)
                    .padding([7, 10])
                    .class(glass::item(active))
                    .on_press(Message::FolderSelected(folder.id.clone())),
            );
        }

        if self.active_account.as_deref().is_some_and(|id| id != EVERY) {
            folders = folders.push(
                button::custom(
                    row![icons::line(icons::PLUS, 16), label(fl!("new-folder"), 13.5)]
                        .spacing(10)
                        .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([7, 10])
                .class(glass::ghost(false))
                .on_press(Message::NameFolder(None)),
            );
        }

        let mut content = column![
            top,
            container(search).class(theme::Container::custom(glass::segment_track)),
            scroll(Id::new("folders"), folders),
        ]
        .spacing(12);
        let settings = button::custom(
            row![
                icons::line(icons::SETTINGS, 16).class(glass::muted_icon()),
                label(fl!("settings"), 13.5)
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([7, 10])
        .class(glass::item(false))
        .on_press(Message::Settings(settings::Change::Start));
        if let Some(error) = self.sync_error() {
            content = content.push(tooltip(
                button::custom(
                    row![
                        icons::line(icons::OFFLINE, 15),
                        one_line(label(fl!("sync-failed"), 12.5)),
                    ]
                    .spacing(9)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([7, 10])
                .class(glass::ghost(false))
                .on_press_maybe((!self.syncing).then_some(Message::Sync)),
                text::caption(error),
                tooltip::Position::Top,
            ));
        }
        container(content.push(settings))
            .width(Length::Fixed(self.panes.sidebar(self.room())))
            .height(Length::Fill)
            .padding([4, 12, 12, 12])
            .into()
    }

    /// The sidebar as icons alone.
    fn rail(&self) -> Element<'_, Message> {
        let searching = self.searching();
        let folders = self
            .folders
            .iter()
            .fold(Column::new().spacing(2), |folders, folder| {
                folders.push(rail_item(
                    folder_icon(folder),
                    folder_label(folder),
                    folder.id == self.active_folder && !searching,
                    folder.waiting() > 0,
                    Message::FolderSelected(folder.id.clone()),
                ))
            });
        let mut content = column![
            container(self.account_switcher()).center_y(Length::Fixed(BAR)),
            tool(icons::SIDEBAR, fl!("show-sidebar"), Message::FoldSidebar),
            compose_button(),
            rail_item(
                icons::SEARCH,
                fl!("search"),
                searching,
                false,
                Message::Shortcut('/'),
            ),
            scroll(Id::new("folders"), folders),
        ]
        .spacing(8)
        .align_x(Alignment::Center);
        if let Some(error) = self.sync_error() {
            content = content.push(tool(
                icons::OFFLINE,
                error.to_string(),
                (!self.syncing).then_some(Message::Sync),
            ));
        }
        let settings = tool(
            icons::SETTINGS,
            fl!("settings"),
            Message::Settings(settings::Change::Start),
        );
        container(content.push(settings))
            .width(Length::Fixed(self.panes.sidebar(self.room())))
            .height(Length::Fill)
            .padding([4, 12, 12, 12])
            .into()
    }

    fn list_title(&self) -> (String, u64) {
        if self.searching() {
            return (fl!("search"), 0);
        }
        if let Some(category) = backend::aside(&self.active_folder) {
            let known = self.inbox_categories().find(|item| item.id == category);
            return (
                category_name(category),
                known.map_or(0, |item| item.unread_count),
            );
        }
        self.folders
            .iter()
            .find(|folder| folder.id == self.active_folder)
            .map_or_else(
                || (String::new(), 0),
                |folder| (folder_label(folder), folder.unread_count),
            )
    }

    fn inbox_categories(&self) -> impl Iterator<Item = &Category> {
        self.folders
            .iter()
            .filter(|folder| folder.id == "INBOX")
            .flat_map(|folder| &folder.categories)
    }

    fn list_bar(&self) -> Row<'_, Message, Theme> {
        let aside = backend::aside(&self.active_folder).is_some() && !self.searching();
        let (title, unread) = self.list_title();
        let mut heading = row![one_line(strong(title, 16.0))]
            .spacing(8)
            .align_y(Alignment::Center);
        if unread > 0 {
            heading = heading.push(label(unread.to_string(), 13.0).class(glass::muted()));
        }
        let mut bar = Row::new()
            .spacing(4)
            .height(Length::Fixed(BAR))
            .align_y(Alignment::Center);
        if aside {
            bar = bar.push(tool(
                icons::BACK,
                fl!("folder-inbox"),
                Message::FolderSelected("INBOX".into()),
            ));
        }
        bar = bar.push(heading);
        if !self.searching() {
            bar = bar.push_maybe(self.folder_actions());
        }
        bar = bar.push(h_space());
        if !self.searching() && self.active_folder != "Outbox" {
            bar = bar.push(segments(
                vec![
                    (fl!("filter-all"), Message::SetUnreadOnly(false)),
                    (fl!("filter-unread"), Message::SetUnreadOnly(true)),
                ],
                usize::from(self.unread_only),
            ));
        }
        if aside && self.messages.iter().any(|message| message.unread) {
            bar = bar.push(tool(icons::READ, fl!("read-all"), Message::ReadAll));
        }
        bar.push(tool(
            icons::REFRESH,
            fl!("sync"),
            (!self.syncing).then_some(Message::Sync),
        ))
    }

    /// What the owner can do with the folder in view.
    fn folder_actions(&self) -> Option<Element<'_, Message>> {
        let folder = self
            .folders
            .iter()
            .find(|folder| folder.id == self.active_folder)?;
        if matches!(folder.id.as_str(), "Trash" | "Junk") {
            if self.messages.is_empty() {
                return None;
            }
            let name = if self.sure {
                label(fl!("empty-sure"), 12.5).class(glass::danger())
            } else {
                label(fl!("empty"), 12.5)
            };
            return Some(
                button::custom(name)
                    .padding([5, 8])
                    .class(glass::ghost(false))
                    .on_press(Message::EmptyFolder)
                    .into(),
            );
        }
        let own = folder.special_use.is_empty() && folder.id != STARRED;
        if !own || self.active_account.as_deref() == Some(EVERY) {
            return None;
        }
        let open = self.menu == Some(Menu::Folder);
        let anchor = popover(
            button::custom(icons::line(icons::MORE, 16))
                .padding(6)
                .class(glass::ghost(open))
                .on_press(Message::ToggleMenu(Menu::Folder)),
        )
        .position(Position::Bottom)
        .on_close(Message::CloseMenus);
        if !open {
            return Some(anchor.into());
        }
        let remove = if self.sure {
            fl!("delete-folder-sure")
        } else {
            fl!("delete-folder")
        };
        let items = Column::new()
            .push(menu_item(
                Some(icons::COMPOSE),
                fl!("rename-folder"),
                Message::NameFolder(Some(folder.id.clone())),
            ))
            .push(menu_item(Some(icons::TRASH), remove, Message::RemoveFolder));
        Some(anchor.popup(menu(items, 224.0)).into())
    }

    /// Actions for the picked messages, in place of the list's own.
    fn picked_bar(&self, full: bool) -> Row<'_, Message, Theme> {
        let picked = |test: fn(&MessageSummary) -> bool| {
            let mut chosen = self
                .messages
                .iter()
                .filter(|message| self.picked.contains(&message.id));
            chosen.all(test)
        };
        let mut bar = row![
            tool(icons::CLOSE, fl!("close"), Message::ClearPicked),
            one_line(strong(fl!("picked", count = self.picked.len()), 14.0)),
        ]
        .spacing(2)
        .height(Length::Fixed(BAR))
        .align_y(Alignment::Center);
        if full && self.picked.len() < self.messages.len() {
            bar = bar.push(
                button::custom(label(fl!("pick-all"), 12.5))
                    .padding([5, 8])
                    .class(glass::ghost(false))
                    .on_press(Message::PickAll),
            );
        }
        bar = bar.push(h_space());
        if picked(|message| message.folder == "Outbox") {
            return bar;
        }
        let read = if picked(|message| !message.unread) {
            tool(
                icons::UNREAD,
                fl!("mark-unread"),
                Message::MarkPicked("unread"),
            )
        } else {
            tool(icons::READ, fl!("mark-read"), Message::MarkPicked("read"))
        };
        let star = if picked(|message| message.starred) {
            tool(icons::STAR, fl!("unstar"), Message::MarkPicked("unstarred"))
        } else {
            tool(icons::STAR, fl!("star"), Message::MarkPicked("starred"))
        };
        bar = bar.push(read).push(star);
        if picked(|message| message.folder == "INBOX") {
            bar = bar.push(self.later_button(Menu::PickedLater, later::Purpose::Picked));
        }
        if !picked(|message| message.folder == "Archive") {
            bar = bar.push(tool(
                icons::ARCHIVE,
                fl!("archive"),
                Message::MovePicked("Archive".into()),
            ));
        }
        bar.push(self.move_button())
            .push(tool(icons::TRASH, fl!("delete"), Message::DeletePicked))
    }

    fn later_button(&self, name: Menu, purpose: later::Purpose) -> Element<'_, Message> {
        let open = self.menu == Some(name);
        let hint = if purpose == later::Purpose::Letter {
            fl!("send-later")
        } else {
            fl!("snooze")
        };
        let anchor = popover(tooltip(
            button::custom(icons::line(icons::CLOCK, 16))
                .padding(8)
                .class(glass::ghost(open))
                .on_press(Message::ToggleMenu(name)),
            text::caption(hint),
            tooltip::Position::Bottom,
        ))
        .position(Position::Bottom)
        .on_close(Message::CloseMenus);
        if open {
            anchor.popup(later::choices(purpose)).into()
        } else {
            anchor.into()
        }
    }

    fn move_button(&self) -> Element<'_, Message> {
        let open = self.menu == Some(Menu::PickedMove);
        let anchor = popover(tooltip(
            button::custom(icons::line(icons::FOLDER, 16))
                .padding(8)
                .class(glass::ghost(open))
                .on_press(Message::ToggleMenu(Menu::PickedMove)),
            text::caption(fl!("move-to")),
            tooltip::Position::Bottom,
        ))
        .position(Position::Bottom)
        .on_close(Message::CloseMenus);
        if !open {
            return anchor.into();
        }
        let mut chosen = self
            .messages
            .iter()
            .filter(|message| self.picked.contains(&message.id));
        let from = chosen.next().map_or("", |first| first.folder.as_str());
        let from = if chosen.all(|message| message.folder == from) {
            from
        } else {
            ""
        };
        let items = self.targets(from).fold(Column::new(), |items, folder| {
            items.push(menu_item(
                Some(folder_icon(folder)),
                folder_label(folder),
                Message::MovePicked(folder.id.clone()),
            ))
        });
        anchor.popup(menu(items, 208.0)).into()
    }

    /// Folders that take messages from another one.
    fn targets<'a>(&'a self, from: &'a str) -> impl Iterator<Item = &'a Folder> {
        self.folders.iter().filter(move |folder| {
            !matches!(
                folder.id.as_str(),
                HOME | STARRED | "Drafts" | "Sent" | "Outbox" | "Snoozed"
            ) && folder.id != from
        })
    }

    /// The avatar picks its message, and shows so under the pointer.
    fn picker<'a>(
        &self,
        message: &MessageSummary,
        name: &str,
        address: &str,
        size: f32,
    ) -> Element<'a, Message> {
        let badge = |icon: cosmic::widget::icon::Icon| {
            container(icon)
                .center_x(Length::Fixed(size))
                .center_y(Length::Fixed(size))
        };
        let face: Element<'a, Message> = if self.picked.contains(&message.id) {
            badge(icons::line(icons::CHECK, (size * 0.5) as u16))
                .class(theme::Container::custom(glass::picked))
                .into()
        } else if self.pointed.as_ref() == Some(&message.id) || !self.picked.is_empty() {
            badge(icons::line(icons::CHECK, (size * 0.5) as u16).class(glass::muted_icon()))
                .class(theme::Container::custom(glass::tag_round))
                .into()
        } else {
            avatar(name, address, size)
        };
        mouse_area(face)
            .on_enter(Message::Pointed(message.id.clone(), true))
            .on_exit(Message::Pointed(message.id.clone(), false))
            .on_press(Message::TogglePicked(message.id.clone()))
            .into()
    }

    /// The time a list shows: when a letter leaves or a message returned, else its date.
    fn row_date(&self, message: &MessageSummary, today: i64) -> String {
        if message.due.is_empty() {
            return list_date(&message.date, today);
        }
        match message.folder.as_str() {
            "Outbox" => full_date(&message.due),
            _ if self.active_folder == "Snoozed" => full_date(&message.due),
            _ => list_date(message.when(), today),
        }
    }

    fn list(&self, full: bool) -> Element<'_, Message> {
        let mut bar = if self.picked.is_empty() {
            self.list_bar()
        } else {
            self.picked_bar(full)
        };
        if full && self.chat_beside().is_none() {
            bar = bar.push(self.window_controls());
        }

        // The last message can scroll clear of the field that floats over the list.
        let below = if full && !self.chat.open { 72 } else { 12 };
        let mut rows = Column::new().spacing(1).padding([0, 8, below, 8]);
        // The space above the next group.
        let mut top = 4;
        if self.searching() {
            rows = rows.push(
                button::custom(
                    row![
                        icons::line(icons::SPARKLE, 16).class(glass::accent_icon()),
                        one_line(label(
                            fl!("ask-mailbox", question = self.search.trim()),
                            13.5
                        )),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([10, 12])
                .class(glass::item(false))
                .on_press(Message::Chat(chat::Change::Ask(self.search.clone()))),
            );
        } else if self.active_folder == "INBOX" && self.prefs.aside {
            top = 14;
            for category in self.inbox_categories() {
                let any = if self.unread_only {
                    category.unread_count
                } else {
                    category.total_count
                };
                if any > 0 {
                    rows = rows.push(self.aside_row(category, full));
                }
            }
        }
        let body: Element<'_, Message> = if self.messages.is_empty() {
            let content: Element<'_, Message> = if self.loading_messages {
                v_space().height(Length::Fill).into()
            } else {
                let message = if self.syncing {
                    fl!("syncing")
                } else if self.searching() {
                    fl!("empty-search")
                } else {
                    fl!("empty-folder")
                };
                let mut empty = column![
                    icons::line(icons::INBOX, 30).class(glass::faint_icon()),
                    label(message, 13.5).class(glass::muted()),
                ]
                .spacing(12)
                .align_x(Alignment::Center);
                if self.searching() && !self.searched_everywhere {
                    empty = empty.push(pill(
                        icons::SEARCH,
                        fl!("search-server"),
                        Message::SearchEverywhere,
                    ));
                }
                container(empty).center(Length::Fill).into()
            };
            column![rows, content].into()
        } else {
            let today = time::today();
            let mut group = String::new();
            for message in &self.messages {
                let next = day_group(message.when(), today);
                // Waiting messages are in the order of their time, which each one shows.
                let grouped = !matches!(self.active_folder.as_str(), "Outbox" | "Snoozed");
                if next != group && (grouped || self.searching()) {
                    rows = rows.push(
                        container(label(next.clone(), 12.0).class(glass::muted()))
                            .padding([top, 12, 6, 12]),
                    );
                    group = next;
                    top = 18;
                }
                rows = rows.push(if full {
                    self.wide_row(message, today)
                } else {
                    self.narrow_row(message, today)
                });
            }
            if self.searching() && !self.searched_everywhere {
                rows = rows.push(
                    container(pill(
                        icons::SEARCH,
                        fl!("search-server"),
                        Message::SearchEverywhere,
                    ))
                    .center_x(Length::Fill)
                    .padding([14, 0]),
                );
            } else if self.loading_older {
                rows = rows.push(
                    container(label(fl!("syncing"), 12.5).class(glass::muted()))
                        .center_x(Length::Fill)
                        .padding([14, 0]),
                );
            }
            scroller(list_id(), rows)
                .on_scroll(|view| {
                    let left = view.content_bounds().height
                        - view.bounds().height
                        - view.absolute_offset().y;
                    if left < 200.0 {
                        Message::ReachedEnd
                    } else {
                        Message::Noop
                    }
                })
                .into()
        };

        let flush = !self.picked.is_empty() || backend::aside(&self.active_folder).is_some();
        let left = if flush { 10 } else { 20 };
        let list = container(column![container(bar).padding([0, 8, 0, left]), body])
            .width(if full {
                Length::Fill
            } else {
                Length::Fixed(self.panes.list(self.room()))
            })
            .height(Length::Fill);
        if !full || self.chat.open {
            return list.into();
        }
        stack![
            list,
            container(container(self.ask_field()).max_width(560.0))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Horizontal::Center)
                .align_y(Vertical::Bottom)
                .padding([0, 20, 16, 20])
        ]
        .into()
    }

    /// The inbox's notices or newsletters in one line.
    fn aside_row<'a>(&self, category: &'a Category, full: bool) -> Element<'a, Message> {
        let size = if full { 28.0 } else { 32.0 };
        let icon = if category.id == "notice" {
            icons::BELL
        } else {
            icons::NEWS
        };
        let name = category_name(&category.id);
        let unread = category.unread_count > 0;
        let name = if unread {
            strong(name, 13.5)
        } else {
            label(name, 13.5)
        };
        let mut line = row![
            dot(false),
            container(icons::line(icon, 15).class(glass::muted_icon()))
                .center_x(Length::Fixed(size))
                .center_y(Length::Fixed(size))
                .class(theme::Container::custom(glass::tag_round)),
            name,
            one_line(label(category.senders.join(", "), 13.0).class(glass::muted()))
                .width(Length::Fill),
        ]
        .spacing(if full { 12 } else { 10 })
        .align_y(Alignment::Center);
        if unread {
            line = line.push(label(category.unread_count.to_string(), 12.5).class(glass::muted()));
        }
        button::custom(line)
            .width(Length::Fill)
            .padding(if full { [8, 12] } else { [7, 10] })
            .class(glass::item(false))
            .on_press(Message::FolderSelected(backend::aside_view(&category.id)))
            .into()
    }

    /// The other side of the conversation: recipients for mail the owner wrote.
    fn correspondent(&self, message: &MessageSummary) -> (String, String) {
        match message.recipients.first() {
            Some(recipient) if matches!(message.folder.as_str(), "Drafts" | "Outbox" | "Sent") => {
                parse_sender(recipient)
            }
            _ => parse_sender(&message.sender),
        }
    }

    fn wide_row<'a>(&self, message: &'a MessageSummary, today: i64) -> Element<'a, Message> {
        let (name, address) = self.correspondent(message);
        let subject = subject_or_placeholder(&message.subject);
        let weight = |content: String| {
            one_line(if message.unread {
                strong(content, 13.5)
            } else {
                label(content, 13.5)
            })
        };
        let mut line = row![
            dot(message.unread),
            self.picker(message, &name, &address, 28.0),
            weight(name).width(Length::Fixed(
                if self.room() - self.panes.sidebar(self.room()) < 730.0 {
                    120.0
                } else {
                    170.0
                }
            )),
            row![
                weight(subject),
                one_line(label(message.snippet.as_str(), 13.5).class(glass::muted()))
                    .width(Length::Fill),
            ]
            .spacing(12)
            .width(Length::Fill),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .push_maybe(code_chip(message));
        if message.starred {
            line = line.push(icons::line(icons::STAR_FULL, 14).class(glass::star_icon()));
        }
        if message.has_attachments {
            line = line.push(icons::line(icons::PAPERCLIP, 14).class(glass::faint_icon()));
        }
        line = line.push(label(self.row_date(message, today), 12.5).class(glass::muted()));
        button::custom(line)
            .width(Length::Fill)
            .padding([8, 12])
            .class(glass::item(self.picked.contains(&message.id)))
            .on_press(Message::RowPressed(message.id.clone()))
            .into()
    }

    fn narrow_row<'a>(&self, message: &'a MessageSummary, today: i64) -> Element<'a, Message> {
        let (name, address) = self.correspondent(message);
        let subject = subject_or_placeholder(&message.subject);
        let weight = |content: String, size: f32| {
            one_line(if message.unread {
                strong(content, size)
            } else {
                label(content, size)
            })
            .width(Length::Fill)
        };
        let mut second = row![weight(subject, 13.0)]
            .spacing(6)
            .align_y(Alignment::Center)
            .push_maybe(code_chip(message));
        if message.starred {
            second = second.push(icons::line(icons::STAR_FULL, 13).class(glass::star_icon()));
        }
        if message.has_attachments {
            second = second.push(icons::line(icons::PAPERCLIP, 13).class(glass::faint_icon()));
        }
        button::custom(
            row![
                container(dot(message.unread)).padding([13, 0, 0, 0]),
                self.picker(message, &name, &address, 32.0),
                column![
                    row![
                        weight(name, 13.5),
                        label(self.row_date(message, today), 12.0).class(glass::muted()),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    second,
                    one_line(label(message.snippet.as_str(), 12.5).class(glass::muted())),
                ]
                .spacing(1)
                .width(Length::Fill),
            ]
            .spacing(10),
        )
        .width(Length::Fill)
        .padding([9, 10])
        .class(glass::item(
            self.selected_id.as_deref() == Some(message.id.as_str())
                || self.picked.contains(&message.id),
        ))
        .on_press(Message::RowPressed(message.id.clone()))
        .into()
    }

    fn reader(&self, split: bool) -> Element<'_, Message> {
        let mut bar = row![tool(
            if split { icons::CLOSE } else { icons::BACK },
            fl!("close"),
            Message::CloseReader,
        )]
        .height(Length::Fixed(BAR))
        .align_y(Alignment::Center);
        if let Some(message) = &self.selected
            && !self.in_outbox()
        {
            let folder = message.summary.folder.as_str();
            if !matches!(folder, "Archive" | "Drafts") {
                bar = bar.push(tool(
                    icons::ARCHIVE,
                    fl!("archive"),
                    Message::MoveSelected("Archive".into()),
                ));
            }
            let for_good = matches!(folder, "Trash" | "Junk" | "Drafts");
            bar = bar
                .push(tool(
                    icons::TRASH,
                    if for_good {
                        fl!("delete-forever")
                    } else {
                        fl!("delete")
                    },
                    Message::DeleteSelected,
                ))
                .push(self.star(message.summary.starred));
            if folder == "INBOX" {
                bar = bar.push(self.later_button(Menu::Later, later::Purpose::Message));
            }
            bar = bar.push(self.more_menu(message));
        }
        bar = bar.push(h_space());
        if self.chat_beside().is_none() {
            bar = bar.push(self.window_controls());
        }

        let mut page = column![container(bar).padding([0, 8])]
            .width(Length::Fill)
            .height(Length::Fill);
        let Some(message) = &self.selected else {
            return page.into();
        };
        page = page.push(scroll(
            reader_id(),
            container(self.letter(message).max_width(READING_WIDTH))
                .width(Length::Fill)
                .center_x(Length::Fill)
                .padding([12, 32, 32, 32]),
        ));

        let actions = if self.in_outbox() {
            row![
                pill(icons::COMPOSE, fl!("edit-draft"), Message::EditQueued),
                button::custom(
                    row![icons::line(icons::SENT, 15), label(fl!("send-now"), 13.0)]
                        .spacing(7)
                        .align_y(Alignment::Center),
                )
                .padding([7, 16])
                .class(glass::primary(999.0))
                .on_press(Message::SendQueued),
            ]
        } else if message.summary.folder == "Drafts" {
            row![
                pill(icons::COMPOSE, fl!("edit-draft"), Message::EditDraft),
                button::custom(
                    row![icons::line(icons::SENT, 15), label(fl!("send"), 13.0)]
                        .spacing(7)
                        .align_y(Alignment::Center),
                )
                .padding([7, 16])
                .class(glass::primary(999.0))
                .on_press(Message::SendDraft),
            ]
        } else {
            let more = |icon: &'static [u8], hint: String, message: Message| {
                tooltip(
                    button::custom(icons::line(icon, 15))
                        .padding(9)
                        .class(glass::soft())
                        .on_press(message),
                    text::caption(hint),
                    tooltip::Position::Top,
                )
            };
            let mut answers = row![
                pill(icons::REPLY, fl!("reply"), Message::Reply { all: false }),
                more(
                    icons::REPLY_ALL,
                    fl!("reply-all"),
                    Message::Reply { all: true }
                ),
                more(icons::FORWARD, fl!("forward"), Message::Forward),
            ];
            if !self.chat.open {
                answers = answers.push(self.ask_field());
            }
            answers
        };
        page.push(glass::hairline())
            .push(
                container(
                    container(actions.spacing(8).align_y(Alignment::Center))
                        .width(Length::Fill)
                        .max_width(READING_WIDTH),
                )
                .width(Length::Fill)
                .center_x(Length::Fill)
                .padding([10, 32]),
            )
            .into()
    }

    fn star(&self, starred: bool) -> Element<'_, Message> {
        let (icon, class) = if starred {
            (icons::STAR_FULL, glass::star_icon())
        } else {
            (icons::STAR, theme::Svg::default())
        };
        tooltip(
            button::custom(icons::line(icon, 16).class(class))
                .padding(8)
                .class(glass::ghost(false))
                .on_press(Message::ToggleStar),
            text::caption(if starred { fl!("unstar") } else { fl!("star") }),
            tooltip::Position::Bottom,
        )
        .into()
    }

    fn more_menu(&self, message: &FullMessage) -> Element<'_, Message> {
        let open = self.menu == Some(Menu::More);
        let anchor = popover(
            button::custom(icons::line(icons::MORE, 16))
                .padding(8)
                .class(glass::ghost(open))
                .on_press(Message::ToggleMenu(Menu::More)),
        )
        .position(Position::Bottom)
        .on_close(Message::CloseMenus);
        if !open {
            return anchor.into();
        }
        let mut items = Column::new()
            .push(menu_item(
                Some(icons::UNREAD),
                fl!("mark-unread"),
                Message::MarkUnread,
            ))
            .push(menu_item(
                Some(icons::WORKSPACE),
                fl!("add-to-workspace"),
                Message::AddToWorkspace,
            ))
            .push(menu_item(
                Some(icons::TASK),
                fl!("add-task"),
                Message::AddTask,
            ));
        items = items.push(menu_item(Some(icons::PRINT), fl!("print"), Message::Print));
        if message.summary.folder != "Drafts" {
            if !matches!(message.summary.folder.as_str(), "Sent" | "Junk") {
                items = items.push(menu_item(Some(icons::BLOCK), fl!("block"), Message::Block));
            }
            if message.summary.folder == "INBOX" {
                items = items.push(menu_line()).push(
                    container(label(fl!("sort-sender"), 12.0).class(glass::muted()))
                        .padding([2, 10]),
                );
                for (category, icon) in [
                    ("personal", icons::INBOX),
                    ("notice", icons::BELL),
                    ("newsletter", icons::NEWS),
                ] {
                    if message.summary.category != category {
                        items = items.push(menu_item(
                            Some(icon),
                            category_name(category),
                            Message::SortSender(category),
                        ));
                    }
                }
            }
            items = items.push(menu_line()).push(
                container(label(fl!("move-to"), 12.0).class(glass::muted())).padding([2, 10]),
            );
            for folder in self.targets(&message.summary.folder) {
                items = items.push(menu_item(
                    Some(folder_icon(folder)),
                    folder_label(folder),
                    Message::MoveSelected(folder.id.clone()),
                ));
            }
        }
        anchor.popup(menu(items, 208.0)).into()
    }

    fn invitation<'a>(&self, invitation: &'a Invitation) -> Element<'a, Message> {
        let mut when = event_time(&invitation.start, &invitation.end, invitation.all_day);
        if invitation.repeats {
            when = format!("{when} · {}", fl!("repeats"));
        }
        let mut details = column![
            strong(subject_or_placeholder(&invitation.title), 14.5),
            label(when, 13.0).class(glass::muted()),
        ]
        .spacing(2);
        if !invitation.location.is_empty() {
            details = details.push(label(invitation.location.as_str(), 13.0).class(glass::muted()));
        }
        let mut card = column![details].spacing(12);
        if invitation.method == "CANCEL" {
            card = card.push(label(fl!("event-cancelled"), 13.0).class(glass::danger()));
        } else if invitation.method == "REQUEST" {
            let chosen = invitation.response.as_deref();
            card = card.push(
                Row::with_children(
                    [
                        ("accept", fl!("accept")),
                        ("tentative", fl!("maybe")),
                        ("decline", fl!("decline")),
                    ]
                    .into_iter()
                    .map(|(response, name)| {
                        let picked = chosen == Some(response);
                        button::custom(label(name, 13.0))
                            .padding([6, 14])
                            .class(if picked {
                                glass::primary(999.0)
                            } else {
                                glass::soft()
                            })
                            .on_press(if picked {
                                Message::Noop
                            } else {
                                Message::AnswerInvitation(response)
                            })
                            .into()
                    })
                    .collect::<Vec<_>>(),
                )
                .spacing(8),
            );
        }
        container(
            row![
                icons::line(icons::CALENDAR, 18).class(glass::accent_icon()),
                card.width(Length::Fill),
            ]
            .spacing(14),
        )
        .padding([16, 18])
        .width(Length::Fill)
        .class(theme::Container::custom(glass::group))
        .into()
    }

    fn letter<'a>(&'a self, message: &'a FullMessage) -> Column<'a, Message, Theme> {
        let subject = match &self.translated {
            Translated::Shown(translation) => &translation.subject,
            _ => &message.summary.subject,
        };
        let mut letter = column![
            strong(subject_or_placeholder(subject), 22.0)
                .line_height(cosmic::iced::core::text::LineHeight::Relative(1.3)),
        ]
        .spacing(20)
        .width(Length::Fill)
        .push_maybe(self.waiting(message))
        .push(self.open_part(message, true));
        for part in message.conversation.iter().rev() {
            letter =
                letter
                    .push(glass::hairline())
                    .push(if self.folded.contains(&part.summary.id) {
                        folded_part(part)
                    } else {
                        self.open_part(part, false)
                    });
        }
        letter
    }

    /// One message of the conversation. The `first` is the one the owner opened.
    fn open_part<'a>(&'a self, message: &'a FullMessage, first: bool) -> Element<'a, Message> {
        let summary = &message.summary;
        let (name, address) = parse_sender(&summary.sender);
        let everyone = summary.recipients.iter().chain(&message.cc);
        let recipients = everyone.map(String::as_str).collect::<Vec<_>>().join(", ");
        let mut identity = row![one_line(strong(name.clone(), 14.0))]
            .spacing(8)
            .align_y(Alignment::Center);
        if !address.is_empty() && address != name {
            identity = identity.push(one_line(label(address.clone(), 12.5).class(glass::muted())));
        }
        for seal in &message.security {
            identity = identity.push_maybe(security_seal(seal));
        }
        if first && !message.unsubscribe.is_empty() {
            identity = identity.push(
                button::custom(label(fl!("unsubscribe"), 12.0))
                    .padding([1, 8])
                    .class(glass::soft())
                    .on_press(Message::Unsubscribe),
            );
        }
        let mut people = column![identity].spacing(1).width(Length::Fill);
        if !recipients.is_empty() {
            people = people.push(
                one_line(label(format!("{} {recipients}", fl!("to")), 12.5)).class(glass::muted()),
            );
        }
        let head = row![
            avatar(&name, &address, 38.0),
            people,
            label(full_date(&summary.date), 12.5).class(glass::muted()),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        let head: Element<'_, Message> = if first {
            head.into()
        } else {
            mouse_area(head)
                .interaction(mouse::Interaction::Pointer)
                .on_press(Message::FoldMessage(summary.id.clone()))
                .into()
        };

        let mut part = column![head].spacing(20).width(Length::Fill);
        if first && !summary.code.is_empty() && time::within(&summary.date, 24 * 60) {
            part = part.push(group_card(
                row![
                    label(summary.code.as_str(), 22.0)
                        .font(font::mono())
                        .width(Length::Fill),
                    copy_button(&summary.code),
                ]
                .align_y(Alignment::Center),
            ));
        }
        if let Some(invitation) = &message.invitation {
            part = part.push(self.invitation(invitation));
        }
        if first && !self.images_shown && self.has_remote_images(message) {
            part = part.push(pill(
                icons::PICTURE,
                fl!("show-images"),
                Message::ShowImages,
            ));
        }

        let translation = match &self.translated {
            Translated::Shown(translation) if first => Some(translation),
            _ => None,
        };
        if first {
            part = part.push_maybe(self.language_help(message));
        }
        let (text, quote) = translation.map_or((&message.body, &message.quote), |translation| {
            (&translation.body, &translation.quote)
        });
        // What it repeats is right below, unless the owner wants to see it here too.
        let alone = first && message.conversation.is_empty();
        let hides = !alone && !self.quoting.contains(&summary.id);
        let dark = theme::is_dark();
        let page = self.pages.get(&summary.id);
        let body: Element<'_, Message> = match page {
            Some(page) if page.needs_paper(dark) => {
                container(page.view(self.scale, dark, Message::OpenLink))
                    .padding(16)
                    .class(theme::Container::custom(glass::paper))
                    .into()
            }
            Some(page) => page.view(self.scale, dark, Message::OpenLink),
            None => label(until(text, quote.body.filter(|_| hides)), 14.5)
                .line_height(cosmic::iced::core::text::LineHeight::Relative(1.65))
                .into(),
        };
        part = part.push(body);
        let quoted = if page.is_some() {
            quote.html
        } else {
            quote.body
        };
        if hides && quoted.is_some() {
            part = part.push(
                button::custom(icons::line(icons::MORE, 14))
                    .padding([2, 10])
                    .class(glass::soft())
                    .on_press(Message::ShowQuote(summary.id.clone())),
            );
        }

        if message.attachments.iter().any(|file| !file.inline) {
            part = part.push(
                Row::with_children(
                    message
                        .attachments
                        .iter()
                        .filter(|file| !file.inline)
                        .map(|file| attachment_card(&summary.id, file))
                        .collect::<Vec<_>>(),
                )
                .spacing(10)
                .wrap(),
            );
        }
        part.into()
    }

    /// Offers a translation, but only of what the owner may not understand.
    fn language_help(&self, message: &FullMessage) -> Option<Element<'_, Message>> {
        let name = match &self.translated {
            Translated::No | Translated::Hidden(_) if foreign(&message.body) => fl!("translate"),
            Translated::Shown(_) => fl!("show-original"),
            Translated::Running => {
                return Some(label(fl!("translating"), 13.5).class(glass::muted()).into());
            }
            _ => return None,
        };
        Some(pill(icons::TRANSLATE, name, Message::Translate))
    }

    fn has_remote_images(&self, message: &FullMessage) -> bool {
        std::iter::once(message)
            .chain(&message.conversation)
            .any(|part| part.remote_images > 0)
    }

    /// Why a letter has not left yet, or when a message comes back.
    fn waiting<'a>(&self, message: &'a FullMessage) -> Option<Element<'a, Message>> {
        let summary = &message.summary;
        let mut content = Row::new().spacing(12).align_y(Alignment::Center);
        if summary.folder == "Outbox" {
            content = if message.problem.is_empty() {
                let text = if message.waiting {
                    fl!("trying-again")
                } else {
                    fl!("goes-out", time = full_date(&summary.due))
                };
                content
                    .push(icons::line(icons::CLOCK, 16).class(glass::muted_icon()))
                    .push(label(text, 13.5))
            } else {
                content
                    .push(icons::line(icons::JUNK, 16).class(glass::danger_icon()))
                    .push(
                        label(message.problem.as_str(), 13.5)
                            .class(glass::danger())
                            .width(Length::Fill),
                    )
            };
        } else if summary.folder == "INBOX" && time::is_ahead(&summary.due) {
            content = content
                .push(icons::line(icons::CLOCK, 16).class(glass::muted_icon()))
                .push(
                    label(fl!("comes-back", time = full_date(&summary.due)), 13.5)
                        .width(Length::Fill),
                )
                .push(pill(icons::INBOX, fl!("return-now"), Message::ReturnNow));
        } else {
            return None;
        }
        Some(
            container(content)
                .padding([12, 16])
                .width(Length::Fill)
                .class(theme::Container::custom(glass::group))
                .into(),
        )
    }

    fn composer<'a>(&'a self, state: &'a ComposeState) -> Element<'a, Message> {
        let field = |name: String, input: Element<'a, Message>| {
            row![
                label(name, 13.5)
                    .class(glass::muted())
                    .width(Length::Fixed(52.0)),
                input
            ]
            .spacing(8)
            .height(Length::Fixed(42.0))
            .align_y(Alignment::Center)
        };
        let input = |field: Field, value: &'a str| {
            text_input::text_input("", value)
                .on_input(move |text| Message::Letter(Change::Field(field, text)))
                .style(glass::bare_input())
                .size(14.0)
                .padding([6, 0])
                .width(Length::Fill)
        };
        // People who fit what is typed appear right under the field.
        let people = |field: Field, value: &'a str| -> Option<Element<'a, Message>> {
            let found = writing::suggestions(&self.contacts, value);
            (state.typing == Some(field) && !found.is_empty()).then(|| {
                let items = found.into_iter().fold(Column::new(), |items, person| {
                    let name = if person.name.is_empty() {
                        &person.address
                    } else {
                        &person.name
                    };
                    items.push(
                        button::custom(
                            row![
                                avatar(name, &person.address, 22.0),
                                one_line(label(name.as_str(), 13.5)),
                                one_line(
                                    label(person.address.as_str(), 12.5).class(glass::muted())
                                ),
                            ]
                            .spacing(10)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding([6, 8])
                        .class(glass::item(false))
                        .on_press(Message::Letter(Change::Person(field, person.clone()))),
                    )
                });
                container(items.spacing(1)).padding([4, 0, 6, 52]).into()
            })
        };

        let mut to = field(
            fl!("to"),
            input(Field::To, &state.to).id(compose_to_id()).into(),
        );
        if !state.copies {
            to = to.push(
                button::custom(label(fl!("copies"), 13.0))
                    .padding([4, 8])
                    .class(glass::ghost(false))
                    .on_press(Message::Letter(Change::ShowCopies)),
            );
        }
        let mut fields = column![to]
            .push_maybe(people(Field::To, &state.to))
            .push(glass::hairline());
        if state.copies {
            fields = fields
                .push(field(
                    fl!("cc"),
                    input(Field::Cc, &state.cc).id(compose_cc_id()).into(),
                ))
                .push_maybe(people(Field::Cc, &state.cc))
                .push(glass::hairline())
                .push(field(fl!("bcc"), input(Field::Bcc, &state.bcc).into()))
                .push_maybe(people(Field::Bcc, &state.bcc))
                .push(glass::hairline());
        }
        if self.identities().len() > 1 {
            fields = fields
                .push(field(fl!("from"), self.sender_picker(state)))
                .push(glass::hairline());
        }
        fields = fields
            .push(field(
                fl!("subject"),
                input(Field::Subject, &state.subject).into(),
            ))
            .push(glass::hairline());

        let mut card = column![
            row![
                strong(fl!("new-message"), 14.5).width(Length::Fill),
                button::custom(icons::line(icons::CLOSE, 16))
                    .padding(7)
                    .class(glass::ghost(false))
                    .on_press_maybe((!state.busy).then_some(Message::Letter(Change::Save))),
            ]
            .align_y(Alignment::Center),
            fields,
            container(
                text_editor(&state.body)
                    .id(compose_body_id())
                    .placeholder(fl!("write-message"))
                    .on_action(|action| Message::Letter(Change::Body(action)))
                    .key_binding(|press| match Binding::from_key_press(press) {
                        // A picture or files become attachments.
                        Some(Binding::Paste) => {
                            Some(Binding::Custom(Message::Letter(Change::Paste)))
                        }
                        binding => binding,
                    })
                    .size(14.5)
                    .line_height(cosmic::iced::core::text::LineHeight::Relative(1.6))
                    .padding([12, 0])
                    .height(Length::Fill)
                    .class(theme::iced::TextEditor::Custom(Box::new(
                        glass::bare_editor
                    )))
                    .highlight_with::<writing::Formatting>((), writing::format),
            )
            .height(Length::Fill),
        ]
        .spacing(4);

        if !state.quote.is_empty() {
            card = card.push(
                row![
                    container(v_space().height(Length::Fixed(20.0)))
                        .width(Length::Fixed(2.0))
                        .class(theme::Container::custom(glass::quote_bar)),
                    one_line(label(state.quote.as_str(), 13.0).class(glass::muted()))
                        .width(Length::Fill),
                    button::custom(icons::line(icons::CLOSE, 13))
                        .padding(4)
                        .class(glass::ghost(false))
                        .on_press(Message::Letter(Change::DropQuote)),
                ]
                .spacing(10)
                .padding([6, 0])
                .align_y(Alignment::Center),
            );
        }
        if !state.files.is_empty() || !state.kept.is_empty() {
            let kept = state.kept.iter().map(|file| {
                let remove = Change::RemoveKept(file.id.clone());
                file_chip(&file.name, file.size, remove)
            });
            let added =
                state.files.iter().enumerate().map(|(index, file)| {
                    file_chip(&file.name, file.size, Change::RemoveFile(index))
                });
            card = card.push(
                container(
                    Row::with_children(kept.chain(added).collect::<Vec<_>>())
                        .spacing(8)
                        .wrap(),
                )
                .padding([4, 0]),
            );
        }

        if state.show_ai {
            let ready = state.writing.is_none() && !state.intent.trim().is_empty();
            let tone = |tone: usize| Message::Letter(Change::Tone(tone));
            card = card.push(
                container(
                    row![
                        icons::line(icons::SPARKLE, 16).class(glass::accent_icon()),
                        text_input::text_input(fl!("ai-intent"), &state.intent)
                            .id(compose_intent_id())
                            .on_input(|text| Message::Letter(Change::Intent(text)))
                            .on_submit(|_| Message::Letter(Change::Write))
                            .style(glass::bare_input())
                            .size(13.5)
                            .padding([4, 0])
                            .width(Length::Fill),
                        segments(
                            vec![
                                (fl!("style-formal"), tone(0)),
                                (fl!("style-casual"), tone(1)),
                                (fl!("style-short"), tone(2)),
                            ],
                            state.tone,
                        ),
                        button::custom(icons::line(icons::ARROW_UP, 15))
                            .padding(7)
                            .class(glass::primary(999.0))
                            .on_press_maybe(ready.then_some(Message::Letter(Change::Write))),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .padding([6, 6, 6, 14])
                .class(theme::Container::custom(glass::assistant)),
            );
        }
        if let Some(error) = &state.error {
            card = card.push(
                container(label(error.as_str(), 13.0).class(glass::danger())).padding([6, 0]),
            );
        }
        let edit = |icon: &'static [u8], hint: String, change: Change| {
            tooltip(
                button::custom(icons::line(icon, 16))
                    .padding(8)
                    .class(glass::ghost(false))
                    .on_press_maybe((!state.busy).then_some(Message::Letter(change))),
                text::caption(hint),
                tooltip::Position::Top,
            )
        };
        let security = if self.has_key(state) || state.sign || state.encrypt {
            let choice = |icon: &'static [u8], hint: String, on: bool, change: Change| {
                let icon = icons::line(icon, 16);
                tooltip(
                    button::custom(if on {
                        icon.class(glass::accent_icon())
                    } else {
                        icon
                    })
                    .padding(8)
                    .class(glass::ghost(on))
                    .on_press(Message::Letter(change)),
                    text::caption(hint),
                    tooltip::Position::Top,
                )
            };
            row![
                choice(icons::SEAL, fl!("sign"), state.sign, Change::Sign),
                choice(icons::LOCK, fl!("encrypt"), state.encrypt, Change::Encrypt),
            ]
            .spacing(2)
        } else {
            Row::new()
        };
        card = card.push(
            container(
                row![
                    button::custom(
                        row![
                            icons::line(icons::SENT, 15),
                            label(
                                if state.busy {
                                    fl!("sending")
                                } else {
                                    fl!("send")
                                },
                                13.5
                            )
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .padding([8, 18])
                    .class(glass::primary(999.0))
                    .on_press_maybe((!state.busy).then_some(Message::Letter(Change::Send))),
                    h_space().width(Length::Fixed(4.0)),
                    self.later_button(Menu::SendLater, later::Purpose::Letter),
                    edit(icons::PAPERCLIP, fl!("attach-file"), Change::Attach),
                    edit(icons::BOLD, fl!("bold"), Change::Format(Style::Bold)),
                    edit(icons::ITALIC, fl!("italic"), Change::Format(Style::Italic)),
                    edit(icons::LIST, fl!("list"), Change::Format(Style::List)),
                    edit(icons::LINK, fl!("link"), Change::Format(Style::Link)),
                    security,
                    h_space().width(Length::Fill),
                    button::custom(
                        row![icons::line(icons::SPARKLE, 16), label("Yu AI", 13.5)]
                            .spacing(7)
                            .align_y(Alignment::Center),
                    )
                    .padding([8, 12])
                    .class(glass::ghost(state.show_ai))
                    .on_press(Message::Letter(Change::ToggleAi)),
                    edit(icons::TRASH, fl!("discard"), Change::Discard),
                ]
                .spacing(2)
                .align_y(Alignment::Center),
            )
            .padding([10, 0, 0, 0]),
        );

        let sheet = container(card)
            .width(Length::Fill)
            .max_width(680.0)
            .height(Length::Fill)
            .max_height(640.0)
            .padding([16, 20, 18, 24])
            .class(theme::Container::custom(glass::dialog));
        overlay(
            dnd_destination_for_data::<Clip, _>(sheet, |clip, _| {
                Message::Letter(Change::Pasted(clip))
            })
            .action(DndAction::Copy)
            .preferred_action(DndAction::Copy),
            Message::Noop,
        )
    }

    fn sender_picker<'a>(&'a self, state: &'a ComposeState) -> Element<'a, Message> {
        let open = self.menu == Some(Menu::Senders);
        let title = |account: &Account, alias: &str| {
            if alias.is_empty() {
                account_title(account)
            } else {
                parse_sender(alias).1
            }
        };
        let current = self
            .account(&state.account)
            .map(|account| title(account, &state.from))
            .unwrap_or_default();
        let anchor = popover(
            button::custom(
                row![
                    label(current, 14.0),
                    icons::line(icons::CHEVRON_DOWN, 14).class(glass::faint_icon()),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([4, 8])
            .class(glass::item(open))
            .on_press(Message::ToggleMenu(Menu::Senders)),
        )
        .position(Position::Bottom)
        .on_close(Message::CloseMenus);
        let picker: Element<'_, Message> = if open {
            let choices = self.identities().into_iter();
            let items = choices.fold(Column::new(), |items, (account, alias)| {
                items.push(
                    button::custom(
                        row![
                            self.account_avatar(account, 22.0),
                            one_line(label(title(account, alias), 13.5)),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([7, 8])
                    .class(glass::item(false))
                    .on_press(Message::Letter(Change::Sender(
                        account.id.clone(),
                        alias.to_string(),
                    ))),
                )
            });
            anchor.popup(menu(items, 264.0)).into()
        } else {
            anchor.into()
        };
        container(picker)
            .width(Length::Fill)
            .padding(Padding {
                left: -8.0,
                ..Padding::ZERO
            })
            .into()
    }

    fn welcome(&self) -> Element<'_, Message> {
        let setup: Element<'_, Message> = match &self.add_account {
            Some(state) => self.account_setup(state),
            None => v_space().into(),
        };
        let page = column![
            container(row![h_space(), self.window_controls()].align_y(Alignment::Center))
                .height(Length::Fixed(BAR))
                .padding([0, 8]),
            container(container(setup).width(Length::Fixed(340.0)))
                .center(Length::Fill)
                .padding(Padding {
                    bottom: BAR,
                    ..Padding::ZERO
                }),
        ];
        container(
            container(page)
                .width(Length::Fill)
                .height(Length::Fill)
                .class(theme::Container::custom(glass::sheet)),
        )
        .padding(8)
        .width(Length::Fill)
        .height(Length::Fill)
        .class(theme::Container::custom(glass::ground))
        .into()
    }

    /// A dialog of one column with its close button in the corner.
    pub(super) fn dialog<'a>(&'a self, content: Element<'a, Message>) -> Element<'a, Message> {
        let close = container(
            button::custom(icons::line(icons::CLOSE, 16))
                .padding(7)
                .class(glass::ghost(false))
                .on_press(Message::CloseDialog),
        )
        .width(Length::Fill)
        .align_x(Horizontal::Right)
        .padding(12);
        overlay(
            container(stack![container(content).padding([40, 36, 36, 36]), close,])
                .width(Length::Fixed(412.0))
                .class(theme::Container::custom(glass::dialog)),
            Message::CloseDialog,
        )
    }

    fn account_dialog<'a>(&'a self, state: &'a AddAccountState) -> Element<'a, Message> {
        self.dialog(self.account_setup(state))
    }

    /// One field for the address; the rest appears only when the service needs it.
    fn account_setup<'a>(&'a self, state: &'a AddAccountState) -> Element<'a, Message> {
        let provider = Provider::of(&state.email);
        let field = |hint: String, value: &'a str, field: AccountField| {
            text_input::text_input(hint, value)
                .on_input(move |text| Message::AddFieldChanged(field, text))
                .style(glass::bare_input())
                .size(14.0)
                .padding([13, 16])
                .width(Length::Fill)
        };
        let divider = || container(glass::hairline()).padding([0, 0, 0, 16]);

        let mut fields = column![
            field(fl!("email-address"), &state.email, AccountField::Email)
                .on_submit(|_| Message::SubmitAddress)
                .id(account_email_id())
        ];
        if state.details {
            let secret = match provider {
                Some(Provider::Qq | Provider::NetEase) => fl!("authorization-code"),
                Some(Provider::Google | Provider::ICloud) => fl!("app-password"),
                _ => fl!("password"),
            };
            fields = fields
                .push(divider())
                .push(
                    field(secret, &state.password, AccountField::Password)
                        .password()
                        .on_submit(|_| Message::SubmitPassword)
                        .id(account_password_id()),
                )
                .push(divider())
                .push(field(fl!("display-name"), &state.name, AccountField::Name));
            if provider == Some(Provider::Other) {
                fields = fields
                    .push(divider())
                    .push(field(fl!("imap-host"), &state.imap, AccountField::Imap))
                    .push(divider())
                    .push(field(fl!("smtp-host"), &state.smtp, AccountField::Smtp));
            }
        }

        let oauth = provider
            .filter(|provider| !state.details && !state.use_password && self.signs_in(*provider));
        let (action, message) = match (state.busy, oauth) {
            (true, Some(_)) => (fl!("signing-in"), None),
            (true, None) => (fl!("connecting"), None),
            (false, Some(Provider::Google)) => {
                (fl!("sign-in-google"), Some(Message::SubmitAddress))
            }
            (false, Some(_)) => (fl!("sign-in-microsoft"), Some(Message::SubmitAddress)),
            (false, None) if state.details => (fl!("connect"), Some(Message::SubmitPassword)),
            (false, None) => (
                fl!("continue"),
                provider.is_some().then_some(Message::SubmitAddress),
            ),
        };
        let quiet = |content: String, message: Message| {
            button::custom(
                label(content, 13.0)
                    .align_x(Horizontal::Center)
                    .width(Length::Fill),
            )
            .width(Length::Fill)
            .padding([7, 14])
            .class(glass::ghost(false))
            .on_press_maybe((!state.busy).then_some(message))
        };

        let mut form = column![
            container(fields).class(theme::Container::custom(glass::group)),
            button::custom(
                label(action, 14.0)
                    .align_x(Horizontal::Center)
                    .width(Length::Fill),
            )
            .width(Length::Fill)
            .padding([11, 14])
            .class(glass::primary(12.0))
            .on_press_maybe(message),
        ]
        .spacing(12)
        .width(Length::Fill);
        if oauth == Some(Provider::Google) {
            form = form.push(quiet(fl!("use-app-password"), Message::UseAppPassword));
        }
        // Work and school addresses can live at Google or Microsoft under any domain.
        if state.details && provider == Some(Provider::Other) {
            for (service, name) in [
                (Provider::Google, fl!("sign-in-google")),
                (Provider::Outlook, fl!("sign-in-microsoft")),
            ] {
                if self.signs_in(service) {
                    form = form.push(quiet(name, Message::SignIn(service)));
                }
            }
        }
        if let Some(error) = &state.error {
            form = form.push(
                label(error.as_str(), 13.0)
                    .class(glass::danger())
                    .align_x(Horizontal::Center)
                    .width(Length::Fill),
            );
        }
        column![
            container(match provider {
                Some(provider) => icons::image(provider_icon(provider), 64),
                None => icons::image(icons::APP, 88),
            })
            .center_x(Length::Fill)
            .center_y(Length::Fixed(88.0)),
            form,
        ]
        .spacing(20)
        .width(Length::Fill)
        .into()
    }
}

/// A message of the conversation in one line.
fn folded_part(message: &FullMessage) -> Element<'_, Message> {
    let summary = &message.summary;
    let (name, address) = parse_sender(&summary.sender);
    button::custom(
        row![
            avatar(&name, &address, 22.0),
            one_line(strong(name, 13.0)),
            one_line(label(summary.snippet.as_str(), 13.0).class(glass::muted()))
                .width(Length::Fill),
            label(list_date(&summary.date, time::today()), 12.0).class(glass::muted()),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([7, 10])
    .class(glass::item(false))
    .on_press(Message::FoldMessage(summary.id.clone()))
    .into()
}

pub(super) fn subject_or_placeholder(subject: &str) -> String {
    if subject.trim().is_empty() {
        fl!("no-subject")
    } else {
        subject.to_string()
    }
}

/// Opens the file; the arrow saves it.
fn attachment_card<'a>(message: &str, attachment: &'a AttachmentSummary) -> Element<'a, Message> {
    let extension = attachment
        .name
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .filter(|extension| extension.len() <= 4)
        .unwrap_or_default();
    let is_key = attachment.content_type == "application/pgp-keys";
    let tile: Element<'_, Message> = if is_key {
        icons::line(icons::KEY, 16).into()
    } else {
        strong(extension.to_uppercase(), 9.5).into()
    };
    button::custom(
        row![
            container(tile)
                .center_x(Length::Fixed(36.0))
                .center_y(Length::Fixed(36.0))
                .class(glass::file_tile(&extension)),
            column![
                one_line(label(attachment.name.as_str(), 13.0)),
                label(
                    if is_key {
                        fl!("add-key")
                    } else {
                        file_size(attachment.size)
                    },
                    12.0
                )
                .class(glass::muted()),
            ]
            .width(Length::Fill),
            tool(
                icons::DOWNLOAD,
                fl!("save-attachment"),
                Message::SaveAttachment(
                    message.to_string(),
                    attachment.id.clone(),
                    attachment.name.clone()
                ),
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .width(Length::Fixed(236.0))
    .padding([8, 6, 8, 8])
    .class(glass::tile())
    .on_press(Message::OpenAttachment(
        message.to_string(),
        attachment.id.clone(),
    ))
    .into()
}

/// What PGP says about a message, or was asked to do for a letter.
fn security_seal<'a>(seal: &str) -> Option<Element<'a, Message>> {
    let (icon, class, hint) = match seal {
        "signed" => (icons::SEAL, glass::accent_icon(), fl!("seal-signed")),
        "sign" => (icons::SEAL, glass::accent_icon(), fl!("sign")),
        "unverified" => (icons::SEAL, glass::muted_icon(), fl!("seal-unverified")),
        "invalid" => (icons::JUNK, glass::danger_icon(), fl!("seal-invalid")),
        "encrypted" => (icons::LOCK, glass::accent_icon(), fl!("seal-encrypted")),
        "encrypt" => (icons::LOCK, glass::accent_icon(), fl!("encrypt")),
        "locked" => (icons::LOCK, glass::danger_icon(), fl!("seal-locked")),
        _ => return None,
    };
    Some(
        tooltip(
            icons::line(icon, 15).class(class),
            text::caption(hint),
            tooltip::Position::Bottom,
        )
        .into(),
    )
}

fn folder_dialog(form: &FolderForm) -> Element<'_, Message> {
    let ready = !form.busy && !form.name.trim().is_empty();
    let mut content = column![
        strong(
            if form.folder.is_some() {
                fl!("rename-folder")
            } else {
                fl!("new-folder")
            },
            15.0
        ),
        container(
            bare_field(fl!("folder-name"), &form.name)
                .id(field_id("folder-name"))
                .on_input(Message::FolderName)
                .on_submit(|_| Message::SaveFolder)
        )
        .class(theme::Container::custom(glass::group)),
        button::custom(
            label(fl!("save"), 14.0)
                .align_x(Horizontal::Center)
                .width(Length::Fill)
        )
        .width(Length::Fill)
        .padding([11, 14])
        .class(glass::primary(12.0))
        .on_press_maybe(ready.then_some(Message::SaveFolder)),
    ]
    .spacing(14);
    if let Some(error) = &form.error {
        content = content.push(label(error.as_str(), 13.0).class(glass::danger()));
    }
    overlay(
        container(content)
            .width(Length::Fixed(340.0))
            .padding(24)
            .class(theme::Container::custom(glass::dialog)),
        Message::Escape,
    )
}

/// A file in the composer, with a way to take it off again.
fn file_chip<'a>(name: &str, size: u64, remove: Change) -> Element<'a, Message> {
    container(
        row![
            icons::line(icons::PAPERCLIP, 13).class(glass::muted_icon()),
            container(one_line(label(name.to_string(), 13.0))).max_width(200.0),
            label(file_size(size), 12.0).class(glass::muted()),
            button::custom(icons::line(icons::CLOSE, 12))
                .padding(3)
                .class(glass::ghost(false))
                .on_press(Message::Letter(remove)),
        ]
        .spacing(7)
        .align_y(Alignment::Center),
    )
    .padding([4, 6, 4, 10])
    .class(theme::Container::custom(glass::tag))
    .into()
}

fn toast(notice: &str, undo: Option<Message>) -> Element<'_, Message> {
    let mut line =
        row![label(notice, 13.0).ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(3)))]
            .spacing(14)
            .align_y(Alignment::Center);
    if let Some(undo) = undo {
        line = line.push(mouse_area(strong(fl!("undo"), 13.0)).on_press(undo));
    }
    container(
        container(
            line.push(mouse_area(icons::line(icons::CLOSE, 14)).on_press(Message::DismissNotice)),
        )
        .max_width(520.0)
        .padding([10, 14, 10, 18])
        .class(theme::Container::custom(glass::toast)),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .center_x(Length::Fill)
    .align_bottom(Length::Fill)
    .padding(Padding {
        // Clear of the reader's reply buttons.
        bottom: 76.0,
        ..Padding::new(28.0)
    })
    .into()
}

pub(super) fn overlay<'a>(
    card: impl Into<Element<'a, Message>>,
    outside: Message,
) -> Element<'a, Message> {
    mouse_area(
        container(mouse_area(card).on_press(Message::Noop))
            .center(Length::Fill)
            .padding(32)
            .class(theme::Container::custom(glass::backdrop)),
    )
    .interaction(mouse::Interaction::Idle)
    .on_press(outside)
    .into()
}
