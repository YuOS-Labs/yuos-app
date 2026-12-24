// SPDX-License-Identifier: GPL-3.0-only

//! Mail's surfaces: sidebar, message list, reader, composer, and account setup.

use super::{
    AddAccountState, AiAction, ComposeState, MailApp, Message, Provider, format_recipients,
    parse_sender,
};
use crate::backend::{Account, AttachmentSummary, Folder, FullMessage, MessageSummary};
use crate::{fl, glass, icons, time};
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
const SPLIT_WIDTH: f32 = 960.0;

pub fn compose_to_id() -> Id {
    Id::new("compose-to")
}

pub fn account_email_id() -> Id {
    Id::new("account-email")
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
fn scroll<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    iced_scrollable(content)
        .direction(iced_scrollable::Direction::Vertical(
            iced_scrollable::Scrollbar::new()
                .width(4)
                .scroller_width(4)
                .margin(3),
        ))
        .class(theme::iced::Scrollable::Minimal)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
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
        Provider::NetEase163 => icons::NETEASE,
        Provider::Imap => icons::IMAP,
    }
}

fn account_title(account: &Account) -> String {
    if account.id == "*" || account.email.is_empty() {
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

fn full_date(iso: &str) -> String {
    let Some(at) = time::local(iso) else {
        return iso.chars().take(16).collect();
    };
    let date = if time::today() - at.day_number < 300 {
        fl!("short-date", month = at.month, day = at.day)
    } else {
        format!("{}/{}/{}", at.year, at.month, at.day)
    };
    format!("{date} {}", clock(&at))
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
    let body = &output[output.find('{')?..=output.rfind('}')?];
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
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
        }
        if let Some(notice) = &self.notice {
            layers = layers.push(toast(notice));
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
        if account.id == "*" {
            container(icons::line(icons::INBOX, (size * 0.55) as u16))
                .center_x(Length::Fixed(size))
                .center_y(Length::Fixed(size))
                .class(theme::Container::custom(glass::all_accounts))
                .into()
        } else {
            avatar(&account_title(account), &account.email, size)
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
        .class(glass::item(self.account_menu_open))
        .on_press(Message::ToggleAccountMenu);

        let anchor = popover(trigger)
            .position(Position::Bottom)
            .on_close(Message::CloseMenus);
        if !self.account_menu_open {
            return anchor.into();
        }

        let mut items = Column::new();
        for (index, candidate) in self.accounts.iter().enumerate() {
            let mut line = row![
                self.account_avatar(candidate, 22.0),
                one_line(label(account_title(candidate), 13.5)).width(Length::Fill),
            ]
            .spacing(10)
            .align_y(Alignment::Center);
            if candidate.id == account.id {
                line = line.push(icons::line(icons::CHECK, 15).class(glass::accent_icon()));
            }
            items = items.push(
                button::custom(line)
                    .width(Length::Fill)
                    .padding([7, 8])
                    .class(glass::item(false))
                    .on_press(Message::AccountSelected(index)),
            );
        }
        items = items
            .push(container(glass::hairline()).padding([5, 8]))
            .push(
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
                    .on_press(Message::OpenCompose),
                text::caption(fl!("compose")),
                tooltip::Position::Bottom,
            ),
        ]
        .height(Length::Fixed(BAR))
        .align_y(Alignment::Center);

        let mut search = text_input::text_input(fl!("search"), &self.search_query)
            .on_input(Message::SearchChanged)
            .leading_icon(
                icons::line(icons::SEARCH, 15)
                    .class(glass::muted_icon())
                    .into(),
            )
            .style(glass::bare_input())
            .size(13.5)
            .padding([7, 10])
            .width(Length::Fill);
        if !self.search_query.is_empty() {
            search = search.trailing_icon(
                button::custom(icons::line(icons::CLOSE, 13))
                    .padding(2)
                    .class(glass::ghost(false))
                    .on_press(Message::SearchClear)
                    .into(),
            );
        }

        let searching = !self.search_query.trim().is_empty();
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
            scroll(folders),
        ]
        .spacing(12);
        if let Some(error) = &self.sync_error {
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
                .on_press_maybe((!self.syncing).then_some(Message::SyncClicked)),
                text::caption(error.as_str()),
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
        if !self.search_query.trim().is_empty() {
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
        if self.search_query.trim().is_empty() {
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
            (!self.syncing).then_some(Message::SyncClicked),
        ));
        if full {
            bar = bar.push(self.window_controls());
        }

        let body: Element<'_, Message> = if self.messages.is_empty() {
            if self.loading_messages {
                v_space().height(Length::Fill).into()
            } else {
                container(
                    column![
                        icons::line(icons::INBOX, 30).class(glass::faint_icon()),
                        label(
                            if self.search_query.trim().is_empty() {
                                fl!("empty-folder")
                            } else {
                                fl!("empty-search")
                            },
                            13.5
                        )
                        .class(glass::muted()),
                    ]
                    .spacing(12)
                    .align_x(Alignment::Center),
                )
                .center(Length::Fill)
                .into()
            }
        } else {
            let today = time::today();
            let mut rows = Column::new().spacing(1).padding([0, 8, 12, 8]);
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
            scroll(rows)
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

    /// The other side of the conversation: recipients for mail the owner wrote.
    fn correspondent(&self, message: &MessageSummary) -> (String, String) {
        let recipients = format_recipients(&message.recipients);
        if matches!(self.active_folder.as_str(), "Drafts" | "Sent") && !recipients.is_empty() {
            parse_sender(&recipients)
        } else {
            parse_sender(&message.sender)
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
        if self.selected_message.is_some() {
            bar = bar
                .push(tool(
                    icons::ARCHIVE,
                    fl!("archive"),
                    Message::MoveSelected("Archive".into()),
                ))
                .push(tool(
                    icons::TRASH,
                    fl!("delete"),
                    Message::MoveSelected("Trash".into()),
                ))
                .push(self.assistant_menu());
        }
        bar = bar.push(drag_space()).push(self.window_controls());

        let mut page = column![container(bar).padding([0, 8])]
            .width(Length::Fill)
            .height(Length::Fill);
        let Some(message) = &self.selected_message else {
            return page.into();
        };
        page = page.push(scroll(
            container(self.letter(message).max_width(READING_WIDTH))
                .width(Length::Fill)
                .center_x(Length::Fill)
                .padding([12, 32, 32, 32]),
        ));

        let actions = if self.active_folder == "Drafts" {
            row![
                pill(
                    icons::COMPOSE,
                    fl!("edit-draft"),
                    Message::EditSelectedDraft
                ),
                button::custom(
                    row![icons::line(icons::SENT, 15), label(fl!("send"), 13.0)]
                        .spacing(7)
                        .align_y(Alignment::Center),
                )
                .padding([7, 16])
                .class(glass::primary(999.0))
                .on_press(Message::SendSelectedDraft),
            ]
        } else {
            row![
                pill(icons::REPLY, fl!("reply"), Message::ReplySelected),
                pill(
                    icons::REPLY_ALL,
                    fl!("reply-all"),
                    Message::ReplyAllSelected
                ),
                pill(icons::FORWARD, fl!("forward"), Message::ForwardSelected),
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

    fn assistant_menu(&self) -> Element<'_, Message> {
        let trigger = button::custom(
            row![icons::line(icons::SPARKLE, 16), label("Yu AI", 13.0)]
                .spacing(6)
                .align_y(Alignment::Center),
        )
        .padding([7, 10])
        .class(glass::ghost(self.ai_menu_open))
        .on_press(Message::ToggleAiMenu);
        let anchor = popover(trigger)
            .position(Position::Bottom)
            .on_close(Message::CloseMenus);
        if !self.ai_menu_open {
            return anchor.into();
        }
        let items = [
            (fl!("summarize"), AiAction::Summarize),
            (fl!("smart-reply"), AiAction::SmartReply),
            (fl!("triage"), AiAction::Triage),
            (fl!("translate-en"), AiAction::TranslateEn),
            (fl!("translate-zh"), AiAction::TranslateZh),
        ]
        .into_iter()
        .fold(Column::new(), |items, (name, action)| {
            items.push(
                button::custom(label(name, 13.5))
                    .width(Length::Fill)
                    .padding([7, 10])
                    .class(glass::item(false))
                    .on_press(Message::RunAi(action)),
            )
        });
        anchor.popup(menu(items, 176.0)).into()
    }

    fn letter<'a>(&'a self, message: &'a FullMessage) -> Column<'a, Message, Theme> {
        let (name, address) = parse_sender(&message.sender);
        let recipients = format_recipients(&message.recipients);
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
            strong(subject_or_placeholder(&message.subject), 22.0)
                .line_height(cosmic::iced::core::text::LineHeight::Relative(1.3)),
            row![
                avatar(&name, &address, 38.0),
                people,
                label(full_date(&message.date), 12.5).class(glass::muted()),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        ]
        .spacing(20)
        .width(Length::Fill);

        if self.ai_loading || self.ai_output.is_some() {
            let output = self.ai_output.as_deref().unwrap_or_default();
            let content = if self.ai_loading {
                label(fl!("thinking"), 13.5).class(glass::muted()).into()
            } else {
                triage_view(output).unwrap_or_else(|| {
                    label(output.trim(), 13.5)
                        .line_height(cosmic::iced::core::text::LineHeight::Relative(1.6))
                        .into()
                })
            };
            letter = letter.push(
                container(
                    row![
                        container(icons::line(icons::SPARKLE, 16).class(glass::accent_icon()))
                            .padding([2, 0]),
                        container(content).width(Length::Fill),
                        button::custom(icons::line(icons::CLOSE, 14))
                            .padding(3)
                            .class(glass::ghost(false))
                            .on_press(Message::CloseAiPanel),
                    ]
                    .spacing(12),
                )
                .padding([14, 14, 14, 16])
                .width(Length::Fill)
                .class(theme::Container::custom(glass::assistant)),
            );
        }

        let body = if message.body.trim().is_empty() {
            message.snippet.as_str()
        } else {
            message.body.as_str()
        };
        letter = letter.push(
            label(body, 14.5).line_height(cosmic::iced::core::text::LineHeight::Relative(1.65)),
        );

        if !message.attachments.is_empty() {
            letter = letter.push(
                Row::with_children(
                    message
                        .attachments
                        .iter()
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
        let input = |value: &'a str, on_input: fn(String) -> Message| {
            text_input::text_input("", value)
                .on_input(on_input)
                .style(glass::bare_input())
                .size(14.0)
                .padding([6, 0])
                .width(Length::Fill)
        };

        let mut to = field(
            fl!("to"),
            input(&state.to, Message::ComposeToChanged)
                .id(compose_to_id())
                .into(),
        );
        if !state.show_cc {
            to = to.push(
                button::custom(label(fl!("cc"), 13.0))
                    .padding([4, 8])
                    .class(glass::ghost(false))
                    .on_press(Message::ComposeShowCc),
            );
        }
        let mut fields = column![to, glass::hairline()];
        if state.show_cc {
            fields = fields
                .push(field(
                    fl!("cc"),
                    input(&state.cc, Message::ComposeCcChanged).into(),
                ))
                .push(glass::hairline());
        }
        if self.accounts.iter().filter(|a| a.id != "*").count() > 1 {
            fields = fields
                .push(field(fl!("from"), self.sender_picker(state)))
                .push(glass::hairline());
        }
        fields = fields
            .push(field(
                fl!("subject"),
                input(&state.subject, Message::ComposeSubjectChanged).into(),
            ))
            .push(glass::hairline());

        let mut card = column![
            row![
                strong(fl!("new-message"), 14.5).width(Length::Fill),
                button::custom(icons::line(icons::CLOSE, 16))
                    .padding(7)
                    .class(glass::ghost(false))
                    .on_press(Message::CloseModal),
            ]
            .align_y(Alignment::Center),
            fields,
            container(
                text_editor(&state.body)
                    .placeholder(fl!("write-message"))
                    .on_action(Message::ComposeBodyAction)
                    .size(14.5)
                    .line_height(cosmic::iced::core::text::LineHeight::Relative(1.6))
                    .padding([12, 0])
                    .height(Length::Fill)
                    .class(theme::iced::TextEditor::Custom(Box::new(
                        glass::bare_editor
                    ))),
            )
            .height(Length::Fill),
        ]
        .spacing(4);

        if state.show_ai {
            let ready = !state.busy && !state.ai_intent.trim().is_empty();
            card = card.push(
                container(
                    row![
                        icons::line(icons::SPARKLE, 16).class(glass::accent_icon()),
                        text_input::text_input(fl!("ai-intent"), &state.ai_intent)
                            .on_input(Message::ComposeAiIntentChanged)
                            .on_submit(|_| Message::ComposeAiGenerate)
                            .style(glass::bare_input())
                            .size(13.5)
                            .padding([4, 0])
                            .width(Length::Fill),
                        segments(
                            vec![
                                (fl!("style-formal"), Message::ComposeAiStyleChanged(0)),
                                (fl!("style-casual"), Message::ComposeAiStyleChanged(1)),
                                (fl!("style-short"), Message::ComposeAiStyleChanged(2)),
                            ],
                            state.ai_style,
                        ),
                        button::custom(icons::line(icons::ARROW_UP, 15))
                            .padding(7)
                            .class(glass::primary(999.0))
                            .on_press_maybe(ready.then_some(Message::ComposeAiGenerate)),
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
                    .on_press_maybe((!state.busy).then_some(Message::ComposeSend)),
                    button::custom(label(fl!("save-draft"), 13.5))
                        .padding([8, 12])
                        .class(glass::ghost(false))
                        .on_press_maybe((!state.busy).then_some(Message::ComposeSaveDraft)),
                    h_space().width(Length::Fill),
                    button::custom(
                        row![icons::line(icons::SPARKLE, 16), label("Yu AI", 13.5)]
                            .spacing(7)
                            .align_y(Alignment::Center),
                    )
                    .padding([8, 12])
                    .class(glass::ghost(state.show_ai))
                    .on_press(Message::ComposeToggleAi),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([10, 0, 0, 0]),
        );

        overlay(
            container(card)
                .width(Length::Fill)
                .max_width(680.0)
                .height(Length::Fill)
                .max_height(600.0)
                .padding([16, 20, 18, 24])
                .class(theme::Container::custom(glass::dialog)),
            Message::Noop,
        )
    }

    fn sender_picker<'a>(&'a self, state: &'a ComposeState) -> Element<'a, Message> {
        let senders = || self.accounts.iter().filter(|account| account.id != "*");
        let current = senders()
            .find(|account| Some(&account.id) == state.account_id.as_ref())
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
            .class(glass::item(state.show_senders))
            .on_press(Message::ComposeToggleSenders),
        )
        .position(Position::Bottom)
        .on_close(Message::CloseMenus);
        let picker: Element<'_, Message> = if state.show_senders {
            let items = senders().fold(Column::new(), |items, account| {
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
                    .on_press(Message::ComposeSenderSelected(account.id.clone())),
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
            Some(state) if state.provider.is_some() => {
                stack![self.account_setup(state), back_to_providers()].into()
            }
            Some(state) => self.account_setup(state),
            None => v_space().into(),
        };
        let page = column![
            container(row![drag_space(), self.window_controls()].align_y(Alignment::Center))
                .height(Length::Fixed(BAR))
                .padding([0, 8]),
            container(container(setup).width(Length::Fixed(440.0)))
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

    fn account_dialog<'a>(&'a self, state: &'a AddAccountState) -> Element<'a, Message> {
        let mut bar = Row::new();
        if state.provider.is_some() {
            bar = bar.push(back_to_providers());
        }
        let bar = container(
            bar.push(h_space().width(Length::Fill)).push(
                button::custom(icons::line(icons::CLOSE, 16))
                    .padding(7)
                    .class(glass::ghost(false))
                    .on_press(Message::CloseModal),
            ),
        )
        .padding(14);
        overlay(
            container(stack![
                container(self.account_setup(state)).padding(32),
                bar,
            ])
            .width(Length::Fixed(480.0))
            .class(theme::Container::custom(glass::dialog)),
            Message::CloseModal,
        )
    }

    fn account_setup<'a>(&'a self, state: &'a AddAccountState) -> Element<'a, Message> {
        match state.provider {
            None => provider_choice(),
            Some(provider) => self.sign_in(state, provider),
        }
    }

    fn sign_in<'a>(
        &'a self,
        state: &'a AddAccountState,
        provider: Provider,
    ) -> Element<'a, Message> {
        let submit = |content: String, message: Message| {
            button::custom(
                label(content, 14.0)
                    .align_x(Horizontal::Center)
                    .width(Length::Fill),
            )
            .width(Length::Fill)
            .padding([11, 14])
            .class(glass::primary(12.0))
            .on_press_maybe((!state.busy).then_some(message))
        };
        let field = |hint: String, value: &'a str, on_input: fn(String) -> Message| {
            text_input::text_input(hint, value)
                .on_input(on_input)
                .style(glass::bare_input())
                .size(14.0)
                .padding([13, 16])
                .width(Length::Fill)
        };
        let divider = || container(glass::hairline()).padding([0, 0, 0, 16]);

        let oauth = match provider {
            Provider::Google => Some((&self.oauth.google, fl!("sign-in-google"))),
            Provider::Outlook => Some((&self.oauth.microsoft, fl!("sign-in-microsoft"))),
            _ => None,
        }
        .filter(|(status, _)| status.client_configured || status.signed_in)
        .filter(|_| !state.force_imap);

        let mut form = Column::new().spacing(14).width(Length::Fill);
        if let Some((status, sign_in)) = oauth {
            let action = if state.busy {
                fl!("signing-in")
            } else if status.signed_in {
                fl!("connect")
            } else {
                sign_in
            };
            form = form.push(submit(action, Message::SubmitOAuthAccount(provider)));
            if provider == Provider::Google {
                form = form.push(
                    button::custom(
                        label(fl!("use-app-password"), 13.5)
                            .align_x(Horizontal::Center)
                            .width(Length::Fill),
                    )
                    .width(Length::Fill)
                    .padding([9, 14])
                    .class(glass::ghost(false))
                    .on_press(Message::UseAppPassword),
                );
            }
        } else {
            let secret = if matches!(provider, Provider::Qq | Provider::NetEase163) {
                fl!("authorization-code")
            } else if provider == Provider::Imap {
                fl!("password")
            } else {
                fl!("app-password")
            };
            let mut fields = column![
                field(fl!("email-address"), &state.email, Message::AddEmailChanged)
                    .id(account_email_id()),
                divider(),
                field(secret, &state.password, Message::AddPasswordChanged)
                    .password()
                    .on_submit(|_| Message::SubmitImapAccount),
                divider(),
                field(fl!("display-name"), &state.name, Message::AddNameChanged),
            ];
            if provider == Provider::Imap {
                fields = fields
                    .push(divider())
                    .push(field(
                        fl!("imap-host"),
                        &state.imap,
                        Message::AddImapChanged,
                    ))
                    .push(divider())
                    .push(field(
                        fl!("smtp-host"),
                        &state.smtp,
                        Message::AddSmtpChanged,
                    ));
            }
            form = form
                .push(container(fields).class(theme::Container::custom(glass::group)))
                .push(submit(
                    if state.busy {
                        fl!("connecting")
                    } else {
                        fl!("connect")
                    },
                    Message::SubmitImapAccount,
                ));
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
            container(
                column![
                    icons::image(provider_icon(provider), 56),
                    strong(provider.title(), 20.0),
                ]
                .spacing(14)
                .align_x(Alignment::Center),
            )
            .center_x(Length::Fill),
            form,
        ]
        .spacing(26)
        .width(Length::Fill)
        .into()
    }
}

fn back_to_providers<'a>() -> Element<'a, Message> {
    button::custom(icons::line(icons::BACK, 16))
        .padding(7)
        .class(glass::ghost(false))
        .on_press(Message::BackToProviders)
        .into()
}

fn provider_choice<'a>() -> Element<'a, Message> {
    let tile = |provider: Provider| {
        button::custom(
            container(
                column![
                    icons::image(provider_icon(provider), 44),
                    label(provider.title(), 13.5),
                ]
                .spacing(11)
                .align_x(Alignment::Center),
            )
            .center(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fixed(116.0))
        .class(glass::tile())
        .on_press(Message::SelectProvider(provider))
    };
    column![
        strong(fl!("add-account"), 22.0)
            .align_x(Horizontal::Center)
            .width(Length::Fill),
        column![
            row![
                tile(Provider::Google),
                tile(Provider::Outlook),
                tile(Provider::ICloud)
            ]
            .spacing(10),
            row![
                tile(Provider::Qq),
                tile(Provider::NetEase163),
                tile(Provider::Imap)
            ]
            .spacing(10),
        ]
        .spacing(10),
    ]
    .spacing(28)
    .into()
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
    .on_press(Message::DownloadAttachment(
        attachment.id.clone(),
        attachment.name.clone(),
    ))
    .into()
}

fn toast(notice: &str) -> Element<'_, Message> {
    container(
        container(
            row![
                label(notice, 13.0).ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(3))),
                mouse_area(icons::line(icons::CLOSE, 14)).on_press(Message::DismissNotice),
            ]
            .spacing(14)
            .align_y(Alignment::Center),
        )
        .max_width(520.0)
        .padding([10, 14, 10, 18])
        .class(theme::Container::custom(glass::toast)),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .center_x(Length::Fill)
    .align_bottom(Length::Fill)
    .padding(28)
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
