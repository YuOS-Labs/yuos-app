// SPDX-License-Identifier: GPL-3.0-only

//! Mail's surfaces: sidebar, message list, reader, composer, and account setup.

use super::compose::{Change, ComposeState, Field, Style};
use super::{
    AccountField, AccountForm, AddAccountState, Assistant, MailApp, Menu, Message, Provider,
    Question, parse_sender,
};
use crate::backend::{
    Account, AiAction, AttachmentSummary, EVERY, Folder, FullMessage, Invitation, MessageSummary,
    Proposal, STARRED, json_in,
};
use crate::{fl, glass, icons, time, writing};
use cosmic::iced::alignment::Horizontal;
use cosmic::iced::core::text::{Ellipsize, EllipsizeHeightLimit};
use cosmic::iced::widget::{
    Column, Row, column, container, mouse_area, row, scrollable as iced_scrollable, stack,
    text_editor,
};
use cosmic::iced::{Alignment, Length, Padding};
use cosmic::widget::popover::{Position, popover};
use cosmic::widget::space::{horizontal as h_space, vertical as v_space};
use cosmic::widget::{Id, button, text, text_input, tooltip};
use cosmic::{Element, Renderer, Theme, font, theme};

type Text<'a> = cosmic::iced::widget::Text<'a, Theme, Renderer>;

const BAR: f32 = 52.0;
const SIDEBAR: f32 = 228.0;
const LIST: f32 = 324.0;
const READING_WIDTH: f32 = 700.0;
/// Below this the reader takes the place of the list instead of sitting beside it.
pub const SPLIT_WIDTH: f32 = 960.0;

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

fn label<'a>(content: impl Into<std::borrow::Cow<'a, str>> + 'a, size: f32) -> Text<'a> {
    text::body(content)
        .size(size)
        .line_height(cosmic::iced::core::text::LineHeight::Relative(1.4))
}

fn one_line(content: Text<'_>) -> Text<'_> {
    content.ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
}

fn strong<'a>(content: impl Into<std::borrow::Cow<'a, str>> + 'a, size: f32) -> Text<'a> {
    label(content, size).font(font::semibold())
}

/// Overlay scrollbar that stays hidden until the pointer is over the content.
fn scroll<'a>(id: Id, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    scroller(id, content).into()
}

fn scroller<'a>(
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

fn drag<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    mouse_area(content)
        .on_drag(Message::WindowDrag)
        .on_double_click(Message::WindowToggleMaximize)
        .into()
}

fn drag_space<'a>() -> Element<'a, Message> {
    drag(
        container(h_space())
            .width(Length::Fill)
            .height(Length::Fill),
    )
}

fn tool<'a>(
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

fn avatar<'a>(name: &str, key: &str, size: f32) -> Element<'a, Message> {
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

fn pill<'a>(icon: &'static [u8], content: String, message: Message) -> Element<'a, Message> {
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

fn segments<'a>(options: Vec<(String, Message)>, selected: usize) -> Element<'a, Message> {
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

fn menu<'a>(items: Column<'a, Message, Theme>, width: f32) -> Element<'a, Message> {
    container(
        container(items.spacing(1))
            .width(Length::Fixed(width))
            .padding(6)
            .class(theme::Container::custom(glass::menu)),
    )
    .padding([6, 10, 24, 10])
    .into()
}

fn menu_item<'a>(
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

fn menu_line<'a>() -> Element<'a, Message> {
    container(glass::hairline()).padding([5, 8]).into()
}

fn folder_label(folder: &Folder) -> String {
    match folder.id.as_str() {
        "INBOX" => fl!("folder-inbox"),
        "Drafts" => fl!("folder-drafts"),
        "Sent" => fl!("folder-sent"),
        "Archive" => fl!("folder-archive"),
        "Trash" => fl!("folder-trash"),
        "Junk" | "Spam" => fl!("folder-junk"),
        _ if folder.name.is_empty() => folder.id.clone(),
        _ => folder.name.clone(),
    }
}

fn folder_icon(folder: &Folder) -> &'static [u8] {
    if folder.id == STARRED {
        return icons::STAR;
    }
    let by_name = |name: &str| match name {
        "inbox" => Some(icons::INBOX),
        "drafts" => Some(icons::DRAFTS),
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

fn list_date(iso: &str, today: i64) -> String {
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

/// When an event takes place, without repeating the date for its end.
fn event_time(start: &str, end: &str, all_day: bool) -> String {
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

/// Shows a structured triage reply as tags and one reason instead of raw JSON.
fn triage_view<'a>(output: &str) -> Option<Element<'a, Message>> {
    let value = json_in(output, '{', '}')?;
    let category = value.get("category")?.as_str()?;
    let mut tags = vec![category.to_string()];
    tags.extend(
        value
            .get("priority")
            .and_then(|priority| priority.as_str())
            .map(str::to_string),
    );
    if let Some(extra) = value.get("tags").and_then(|tags| tags.as_array()) {
        tags.extend(
            extra
                .iter()
                .filter_map(|tag| tag.as_str())
                .map(str::to_string),
        );
    }
    let tags = Row::with_children(
        tags.into_iter()
            .map(|tag| {
                container(label(tag, 12.5))
                    .padding([2, 8])
                    .class(theme::Container::custom(glass::tag))
                    .into()
            })
            .collect::<Vec<_>>(),
    )
    .spacing(6)
    .wrap();
    let mut content = column![tags].spacing(8);
    if let Some(reason) = value.get("reason").and_then(|reason| reason.as_str()) {
        content = content.push(label(reason.to_string(), 13.5));
    }
    Some(content.into())
}

/// Suggested replies to pick from.
fn replies_view<'a>(output: &str) -> Option<Element<'a, Message>> {
    let value = json_in(output, '[', ']')?;
    let replies = value.as_array()?.iter().filter_map(|reply| reply.as_str());
    Some(
        Column::with_children(
            replies
                .map(|reply| {
                    button::custom(label(reply.to_string(), 13.5))
                        .width(Length::Fill)
                        .padding([10, 14])
                        .class(glass::tile())
                        .on_press(Message::ReplyWith(reply.to_string()))
                        .into()
                })
                .collect::<Vec<_>>(),
        )
        .spacing(8)
        .into(),
    )
}

/// An event Yu AI found, ready for Calendar.
fn proposal_view<'a>(output: &str) -> Option<Element<'a, Message>> {
    let value = json_in(output, '{', '}')?;
    let proposal: Proposal = serde_json::from_value(value).ok()?;
    if proposal.start.is_empty() {
        return Some(label(fl!("no-event"), 13.5).into());
    }
    let mut details = column![
        strong(proposal.title.clone(), 14.0),
        label(
            event_time(&proposal.start, &proposal.end, proposal.start.len() == 10),
            13.0
        )
        .class(glass::muted()),
    ]
    .spacing(2)
    .width(Length::Fill);
    if !proposal.location.is_empty() {
        details = details.push(label(proposal.location.clone(), 13.0).class(glass::muted()));
    }
    Some(
        row![
            details,
            pill(
                icons::CALENDAR,
                fl!("add-to-calendar"),
                Message::AddProposal(proposal)
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .into(),
    )
}

/// A quiet card for what Yu AI wrote.
fn assistant_card<'a>(
    content: impl Into<Element<'a, Message>>,
    close: Message,
) -> Element<'a, Message> {
    container(
        row![
            container(icons::line(icons::SPARKLE, 16).class(glass::accent_icon())).padding([2, 0]),
            container(content).width(Length::Fill),
            button::custom(icons::line(icons::CLOSE, 14))
                .padding(3)
                .class(glass::ghost(false))
                .on_press(close),
        ]
        .spacing(12),
    )
    .padding([14, 14, 14, 16])
    .width(Length::Fill)
    .class(theme::Container::custom(glass::assistant))
    .into()
}

fn prose<'a>(content: String) -> Text<'a> {
    label(content, 13.5).line_height(cosmic::iced::core::text::LineHeight::Relative(1.6))
}

impl MailApp {
    pub(super) fn root(&self) -> Element<'_, Message> {
        let base: Element<'_, Message> = if self.accounts.is_empty() && !self.loading_accounts {
            self.welcome()
        } else {
            let split = self.width >= SPLIT_WIDTH;
            let content: Element<'_, Message> = match (self.selected_id.is_some(), split) {
                (false, _) => self.list(true),
                (true, false) => self.reader(false),
                (true, true) => {
                    row![self.list(false), glass::v_hairline(), self.reader(true)].into()
                }
            };
            container(row![
                self.sidebar(),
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
            ])
            .width(Length::Fill)
            .height(Length::Fill)
            .class(theme::Container::custom(glass::ground))
            .into()
        };

        let mut layers = stack![base];
        if let Some(state) = &self.compose {
            layers = layers.push(self.composer(state));
        } else if let Some(state) = &self.add_account
            && !self.accounts.is_empty()
        {
            layers = layers.push(self.account_dialog(state));
        } else if let Some(form) = &self.account_form {
            layers = layers.push(self.account_settings(form));
        }
        if let Some(notice) = self.notice.as_ref().filter(|_| self.compose.is_none()) {
            let undo = self.undo.clone().map(Message::UndoMove);
            layers = layers.push(toast(notice, undo));
        }
        layers.into()
    }

    fn window_controls(&self) -> Element<'_, Message> {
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
        let trigger = button::custom(
            row![
                self.account_avatar(account, 24.0),
                one_line(strong(
                    if account.name.is_empty() {
                        account_title(account)
                    } else {
                        account.name.clone()
                    },
                    13.5
                )),
                icons::line(icons::CHEVRON_DOWN, 14).class(glass::faint_icon()),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([5, 7])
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
                    Message::EditAccount(candidate.id.clone()),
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
            container(self.account_switcher()).max_width(SIDEBAR - 60.0),
            drag_space(),
            tooltip(
                button::custom(icons::line(icons::COMPOSE, 16))
                    .padding(8)
                    .class(glass::primary(9.0))
                    .on_press(Message::Compose),
                text::caption(fl!("compose")),
                tooltip::Position::Bottom,
            ),
        ]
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
            if folder.unread_count > 0 {
                line =
                    line.push(label(folder.unread_count.to_string(), 12.0).class(glass::muted()));
            }
            folders = folders.push(
                button::custom(line)
                    .width(Length::Fill)
                    .padding([7, 10])
                    .class(glass::item(active))
                    .on_press(Message::FolderSelected(folder.id.clone())),
            );
        }

        let mut content = column![
            top,
            container(search).class(theme::Container::custom(glass::segment_track)),
            scroll(Id::new("folders"), folders),
        ]
        .spacing(12);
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
        container(content)
            .width(Length::Fixed(SIDEBAR))
            .height(Length::Fill)
            .padding([4, 12, 12, 12])
            .into()
    }

    fn list_title(&self) -> (String, u64) {
        if self.searching() {
            return (fl!("search"), 0);
        }
        self.folders
            .iter()
            .find(|folder| folder.id == self.active_folder)
            .map_or_else(
                || (String::new(), 0),
                |folder| (folder_label(folder), folder.unread_count),
            )
    }

    fn list(&self, full: bool) -> Element<'_, Message> {
        let (title, unread) = self.list_title();
        let mut heading = row![one_line(strong(title, 16.0))]
            .spacing(8)
            .align_y(Alignment::Center);
        if unread > 0 {
            heading = heading.push(label(unread.to_string(), 13.0).class(glass::muted()));
        }
        let mut bar = row![heading, drag_space()]
            .spacing(4)
            .height(Length::Fixed(BAR))
            .align_y(Alignment::Center);
        if !self.searching() {
            bar = bar.push(segments(
                vec![
                    (fl!("filter-all"), Message::SetUnreadOnly(false)),
                    (fl!("filter-unread"), Message::SetUnreadOnly(true)),
                ],
                usize::from(self.unread_only),
            ));
        }
        bar = bar.push(tool(
            icons::REFRESH,
            fl!("sync"),
            (!self.syncing).then_some(Message::Sync),
        ));
        if full {
            bar = bar.push(self.window_controls());
        }

        let mut rows = Column::new().spacing(1).padding([0, 8, 12, 8]);
        if self.searching() {
            rows = rows.push(self.mailbox_question());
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
                let next = day_group(&message.date, today);
                if next != group {
                    let top = if group.is_empty() { 4 } else { 18 };
                    rows = rows.push(
                        container(label(next.clone(), 12.0).class(glass::muted()))
                            .padding([top, 12, 6, 12]),
                    );
                    group = next;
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

        container(column![container(bar).padding([0, 8, 0, 20]), body])
            .width(if full {
                Length::Fill
            } else {
                Length::Fixed(LIST)
            })
            .height(Length::Fill)
            .into()
    }

    /// Lets the owner ask about their mail, and shows the answer with its sources.
    fn mailbox_question(&self) -> Element<'_, Message> {
        let Some(Question {
            answer,
            sources,
            running,
            ..
        }) = &self.question
        else {
            return button::custom(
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
            .on_press(Message::AskMailbox)
            .into();
        };
        let mut content = Column::new().spacing(10);
        content = content.push(if answer.is_empty() {
            prose(fl!("thinking")).class(glass::muted())
        } else {
            prose(answer.trim().to_string())
        });
        if !running {
            for (index, message) in sources.iter().enumerate() {
                let mark = format!("[{}]", index + 1);
                if !answer.contains(&mark) {
                    continue;
                }
                content = content.push(
                    button::custom(
                        row![
                            label(mark, 12.5).class(glass::muted()),
                            one_line(label(subject_or_placeholder(&message.subject), 13.0))
                                .width(Length::Fill),
                        ]
                        .spacing(8),
                    )
                    .width(Length::Fill)
                    .padding([5, 8])
                    .class(glass::item(false))
                    .on_press(Message::MessageSelected(message.id.clone())),
                );
            }
        }
        container(assistant_card(content, Message::CloseAnswer))
            .padding([2, 4, 10, 4])
            .into()
    }

    /// The other side of the conversation: recipients for mail the owner wrote.
    fn correspondent(&self, message: &MessageSummary) -> (String, String) {
        match message.recipients.first() {
            Some(recipient) if matches!(message.folder.as_str(), "Drafts" | "Sent") => {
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
            avatar(&name, &address, 28.0),
            weight(name).width(Length::Fixed(if self.width < SPLIT_WIDTH {
                120.0
            } else {
                170.0
            })),
            row![
                weight(subject),
                one_line(label(message.snippet.as_str(), 13.5).class(glass::muted()))
                    .width(Length::Fill),
            ]
            .spacing(12)
            .width(Length::Fill),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        if message.starred {
            line = line.push(icons::line(icons::STAR_FULL, 14).class(glass::star_icon()));
        }
        if message.has_attachments {
            line = line.push(icons::line(icons::PAPERCLIP, 14).class(glass::faint_icon()));
        }
        line = line.push(label(list_date(&message.date, today), 12.5).class(glass::muted()));
        button::custom(line)
            .width(Length::Fill)
            .padding([8, 12])
            .class(glass::item(false))
            .on_press(Message::MessageSelected(message.id.clone()))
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
            .align_y(Alignment::Center);
        if message.starred {
            second = second.push(icons::line(icons::STAR_FULL, 13).class(glass::star_icon()));
        }
        if message.has_attachments {
            second = second.push(icons::line(icons::PAPERCLIP, 13).class(glass::faint_icon()));
        }
        button::custom(
            row![
                container(dot(message.unread)).padding([13, 0, 0, 0]),
                avatar(&name, &address, 32.0),
                column![
                    row![
                        weight(name, 13.5),
                        label(list_date(&message.date, today), 12.0).class(glass::muted()),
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
            self.selected_id.as_deref() == Some(message.id.as_str()),
        ))
        .on_press(Message::MessageSelected(message.id.clone()))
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
        if let Some(message) = &self.selected {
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
                .push(self.star(message.summary.starred))
                .push(self.more_menu(message))
                .push(self.assistant_menu());
        }
        bar = bar.push(drag_space()).push(self.window_controls());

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

        let actions = if message.summary.folder == "Drafts" {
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
            row![
                pill(icons::REPLY, fl!("reply"), Message::Reply { all: false }),
                pill(
                    icons::REPLY_ALL,
                    fl!("reply-all"),
                    Message::Reply { all: true }
                ),
                pill(icons::FORWARD, fl!("forward"), Message::Forward),
            ]
        };
        page.push(glass::hairline())
            .push(
                container(
                    container(actions.spacing(8))
                        .width(Length::Fill)
                        .max_width(READING_WIDTH),
                )
                .width(Length::Fill)
                .center_x(Length::Fill)
                .padding([12, 32]),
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
        if message.summary.folder != "Drafts" {
            items = items.push(menu_line()).push(
                container(label(fl!("move-to"), 12.0).class(glass::muted())).padding([2, 10]),
            );
            for folder in self.folders.iter().filter(|folder| {
                !matches!(folder.id.as_str(), STARRED | "Drafts" | "Sent")
                    && folder.id != message.summary.folder
            }) {
                items = items.push(menu_item(
                    Some(folder_icon(folder)),
                    folder_label(folder),
                    Message::MoveSelected(folder.id.clone()),
                ));
            }
        }
        anchor.popup(menu(items, 208.0)).into()
    }

    fn assistant_menu(&self) -> Element<'_, Message> {
        let open = self.menu == Some(Menu::Assistant);
        let trigger = button::custom(
            row![icons::line(icons::SPARKLE, 16), label("Yu AI", 13.0)]
                .spacing(6)
                .align_y(Alignment::Center),
        )
        .padding([7, 10])
        .class(glass::ghost(open))
        .on_press(Message::ToggleMenu(Menu::Assistant));
        let anchor = popover(trigger)
            .position(Position::Bottom)
            .on_close(Message::CloseMenus);
        if !open {
            return anchor.into();
        }
        let items = [
            (fl!("summarize"), AiAction::Summarize),
            (fl!("smart-reply"), AiAction::Reply),
            (fl!("triage"), AiAction::Triage),
            (fl!("find-event"), AiAction::Event),
            (fl!("translate-en"), AiAction::TranslateEn),
            (fl!("translate-zh"), AiAction::TranslateZh),
        ]
        .into_iter()
        .fold(Column::new(), |items, (name, action)| {
            items.push(menu_item(None, name, Message::RunAi(action)))
        })
        .push(menu_line())
        .push(menu_item(None, fl!("ask-yu"), Message::AskYu));
        anchor.popup(menu(items, 184.0)).into()
    }

    fn assistant<'a>(&self, assistant: &'a Assistant) -> Element<'a, Message> {
        let text = assistant.text.trim();
        let structured = matches!(
            assistant.action,
            AiAction::Reply | AiAction::Triage | AiAction::Event
        );
        let content: Element<'a, Message> = if text.is_empty() || (structured && assistant.running)
        {
            label(fl!("thinking"), 13.5).class(glass::muted()).into()
        } else {
            match assistant.action {
                AiAction::Reply => replies_view(text),
                AiAction::Triage => triage_view(text),
                AiAction::Event => proposal_view(text),
                _ => None,
            }
            .unwrap_or_else(|| prose(text.to_string()).into())
        };
        assistant_card(content, Message::CloseAssistant)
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

    /// The rest of the conversation, each message one line.
    fn conversation<'a>(&self, messages: &'a [MessageSummary]) -> Element<'a, Message> {
        let today = time::today();
        container(
            Column::with_children(
                messages
                    .iter()
                    .map(|message| {
                        let (name, address) = parse_sender(&message.sender);
                        button::custom(
                            row![
                                avatar(&name, &address, 22.0),
                                one_line(strong(name, 13.0)),
                                one_line(
                                    label(message.snippet.as_str(), 13.0).class(glass::muted())
                                )
                                .width(Length::Fill),
                                label(list_date(&message.date, today), 12.0).class(glass::muted()),
                            ]
                            .spacing(10)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding([7, 10])
                        .class(glass::item(false))
                        .on_press(Message::MessageSelected(message.id.clone()))
                        .into()
                    })
                    .collect::<Vec<_>>(),
            )
            .spacing(1),
        )
        .padding(4)
        .width(Length::Fill)
        .class(theme::Container::custom(glass::group))
        .into()
    }

    fn letter<'a>(&'a self, message: &'a FullMessage) -> Column<'a, Message, Theme> {
        let (name, address) = parse_sender(&message.summary.sender);
        let everyone = message.summary.recipients.iter().chain(&message.cc);
        let recipients = everyone.map(String::as_str).collect::<Vec<_>>().join(", ");
        let mut identity = row![one_line(strong(name.clone(), 14.0))]
            .spacing(8)
            .align_y(Alignment::Center);
        if !address.is_empty() && address != name {
            identity = identity.push(
                one_line(label(address.clone(), 12.5).class(glass::muted())).width(Length::Fill),
            );
        }
        let mut people = column![identity].spacing(1).width(Length::Fill);
        if !recipients.is_empty() {
            people = people.push(
                one_line(label(format!("{} {recipients}", fl!("to")), 12.5)).class(glass::muted()),
            );
        }

        let mut letter = column![
            strong(subject_or_placeholder(&message.summary.subject), 22.0)
                .line_height(cosmic::iced::core::text::LineHeight::Relative(1.3)),
            row![
                avatar(&name, &address, 38.0),
                people,
                label(full_date(&message.summary.date), 12.5).class(glass::muted()),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        ]
        .spacing(20)
        .width(Length::Fill);

        if !message.conversation.is_empty() {
            letter = letter.push(self.conversation(&message.conversation));
        }
        if let Some(assistant) = &self.assistant {
            letter = letter.push(self.assistant(assistant));
        }
        if let Some(invitation) = &message.invitation {
            letter = letter.push(self.invitation(invitation));
        }

        if message.remote_images > 0 && !self.images_shown {
            letter = letter.push(pill(
                icons::PICTURE,
                fl!("show-images"),
                Message::ShowImages,
            ));
        }
        let dark = theme::is_dark();
        let body: Element<'_, Message> = match &self.page {
            Some(page) if page.needs_paper(dark) => {
                container(page.view(self.scale, dark, Message::OpenLink))
                    .padding(16)
                    .class(theme::Container::custom(glass::paper))
                    .into()
            }
            Some(page) => page.view(self.scale, dark, Message::OpenLink),
            None => label(message.body.as_str(), 14.5)
                .line_height(cosmic::iced::core::text::LineHeight::Relative(1.65))
                .into(),
        };
        letter = letter.push(body);

        if message.attachments.iter().any(|file| !file.inline) {
            letter = letter.push(
                Row::with_children(
                    message
                        .attachments
                        .iter()
                        .filter(|file| !file.inline)
                        .map(attachment_card)
                        .collect::<Vec<_>>(),
                )
                .spacing(10)
                .wrap(),
            );
        }
        letter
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
        if self.own_accounts().count() > 1 {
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
                    edit(icons::PAPERCLIP, fl!("attach-file"), Change::Attach),
                    edit(icons::BOLD, fl!("bold"), Change::Format(Style::Bold)),
                    edit(icons::ITALIC, fl!("italic"), Change::Format(Style::Italic)),
                    edit(icons::LIST, fl!("list"), Change::Format(Style::List)),
                    edit(icons::LINK, fl!("link"), Change::Format(Style::Link)),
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

        overlay(
            container(card)
                .width(Length::Fill)
                .max_width(680.0)
                .height(Length::Fill)
                .max_height(640.0)
                .padding([16, 20, 18, 24])
                .class(theme::Container::custom(glass::dialog)),
            Message::Noop,
        )
    }

    fn sender_picker<'a>(&'a self, state: &'a ComposeState) -> Element<'a, Message> {
        let open = self.menu == Some(Menu::Senders);
        let current = self
            .account(&state.account)
            .map(account_title)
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
            let items = self.own_accounts().fold(Column::new(), |items, account| {
                items.push(
                    button::custom(
                        row![
                            self.account_avatar(account, 22.0),
                            one_line(label(account_title(account), 13.5)),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([7, 8])
                    .class(glass::item(false))
                    .on_press(Message::Letter(Change::Sender(account.id.clone()))),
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
            container(row![drag_space(), self.window_controls()].align_y(Alignment::Center))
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
    fn dialog<'a>(&'a self, content: Element<'a, Message>) -> Element<'a, Message> {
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

    fn account_settings<'a>(&'a self, form: &'a AccountForm) -> Element<'a, Message> {
        let divider = || container(glass::hairline()).padding([0, 0, 0, 16]);
        let input = |hint: String, value: &'a str, field: AccountField| {
            text_input::text_input(hint, value)
                .on_input(move |text| Message::EditFieldChanged(field, text))
                .style(glass::bare_input())
                .size(14.0)
                .padding([13, 16])
                .width(Length::Fill)
        };
        let mut fields = column![
            input(fl!("display-name"), &form.name, AccountField::Name),
            divider(),
            text_editor(&form.signature)
                .placeholder(fl!("signature"))
                .on_action(Message::EditSignature)
                .size(14.0)
                .line_height(cosmic::iced::core::text::LineHeight::Relative(1.5))
                .padding([13, 16])
                .height(Length::Fixed(112.0))
                .class(theme::iced::TextEditor::Custom(Box::new(
                    glass::bare_editor
                ))),
        ];
        if form.account.backend == "imap" {
            fields = fields.push(divider()).push(
                input(fl!("new-password"), &form.password, AccountField::Password).password(),
            );
        }
        let centered = |content: String, size: f32| {
            label(content, size)
                .align_x(Horizontal::Center)
                .width(Length::Fill)
        };
        let mut content = column![
            container(avatar(&form.account.email, &form.account.email, 64.0))
                .center_x(Length::Fill),
            centered(form.account.email.clone(), 14.0),
            container(fields).class(theme::Container::custom(glass::group)),
            button::custom(centered(fl!("save"), 14.0))
                .width(Length::Fill)
                .padding([11, 14])
                .class(glass::primary(12.0))
                .on_press_maybe((!form.busy).then_some(Message::SaveAccount)),
            button::custom(
                centered(
                    if form.removing {
                        fl!("remove-account-confirm")
                    } else {
                        fl!("remove-account")
                    },
                    13.0
                )
                .class(glass::danger())
            )
            .width(Length::Fill)
            .padding([7, 14])
            .class(glass::ghost(false))
            .on_press_maybe((!form.busy).then_some(Message::RemoveAccount)),
        ]
        .spacing(12);
        if let Some(error) = &form.error {
            content = content.push(centered(error.clone(), 13.0).class(glass::danger()));
        }
        self.dialog(content.into())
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

fn subject_or_placeholder(subject: &str) -> String {
    if subject.trim().is_empty() {
        fl!("no-subject")
    } else {
        subject.to_string()
    }
}

fn attachment_card(attachment: &AttachmentSummary) -> Element<'_, Message> {
    let extension = attachment
        .name
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .filter(|extension| extension.len() <= 4)
        .unwrap_or_default();
    button::custom(
        row![
            container(strong(extension.to_uppercase(), 9.5))
                .center_x(Length::Fixed(36.0))
                .center_y(Length::Fixed(36.0))
                .class(glass::file_tile(&extension)),
            column![
                one_line(label(attachment.name.as_str(), 13.0)),
                label(file_size(attachment.size), 12.0).class(glass::muted()),
            ]
            .width(Length::Fill),
            icons::line(icons::DOWNLOAD, 15).class(glass::muted_icon()),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .width(Length::Fixed(236.0))
    .padding([8, 14, 8, 8])
    .class(glass::tile())
    .on_press(Message::SaveAttachment(
        attachment.id.clone(),
        attachment.name.clone(),
    ))
    .into()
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

fn overlay<'a>(card: impl Into<Element<'a, Message>>, outside: Message) -> Element<'a, Message> {
    mouse_area(
        container(mouse_area(card).on_press(Message::Noop))
            .center(Length::Fill)
            .padding(32)
            .class(theme::Container::custom(glass::backdrop)),
    )
    .on_press(outside)
    .into()
}
