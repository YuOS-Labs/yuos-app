// SPDX-License-Identifier: GPL-3.0-only

//! The home page: Yu's briefing and what waits for the owner.

use super::view::{
    BAR, avatar, copy_button, event_time, group_card, label, list_date, one_line, pill, prose,
    scroll, strong, subject_or_placeholder, tool,
};
use super::{MailApp, Message, parse_sender};
use crate::backend::{self, Briefing, HOME, Invited, MessageSummary, Overview, Todo};
use crate::{fl, glass, icons, time};
use cosmic::app::Task;
use cosmic::iced::widget::{Column, column, container, row};
use cosmic::iced::{Alignment, Length};
use cosmic::widget::space::horizontal as h_space;
use cosmic::widget::{Id, button};
use cosmic::{Application as _, Element, action, font, theme};

/// Minutes before new mail brings another briefing.
const REST: i64 = 30;

#[derive(Debug, Default)]
pub struct Home {
    overview: Overview,
    briefing: Briefing,
    loaded: bool,
    making: bool,
    error: Option<String>,
}

#[derive(Clone, Debug)]
pub enum Change {
    Loaded(u64, Result<(Overview, Briefing), String>),
    /// Let Yu AI write the briefing, whatever its age.
    Brief,
    Briefed(Result<Briefing, String>),
    /// Something to do is off the list. It goes into Calendar when the flag is set.
    Finish(Todo, bool),
    Finished(bool, Result<Briefing, String>),
    Settle(String),
    Reply(String),
    /// The inbox with unread messages only.
    Unread,
}

fn send(change: Change) -> Message {
    Message::Home(change)
}

impl MailApp {
    pub(super) fn at_home(&self) -> bool {
        self.active_folder == HOME && !self.searching()
    }

    pub(super) fn change_home(&mut self, change: Change) -> Task<Message> {
        match change {
            Change::Loaded(listing, _) if listing != self.listing => {}
            Change::Loaded(_, Ok((overview, briefing))) => {
                self.home.overview = overview;
                self.home.loaded = true;
                if !self.home.making {
                    self.home.briefing = briefing;
                }
                let home = &self.home;
                let due = home.briefing.made.is_empty()
                    || (home.briefing.newest < home.overview.newest
                        && !time::within(&home.briefing.made, REST));
                if due
                    && self.prefs.briefing
                    && home.overview.newest > 0
                    && home.error.is_none()
                    && !home.making
                {
                    return self.change_home(Change::Brief);
                }
            }
            Change::Loaded(_, Err(error)) => {
                self.home.loaded = true;
                self.tell(error);
            }
            Change::Brief => {
                let Some(account) = self.active_account.clone() else {
                    return Task::none();
                };
                self.home.making = true;
                self.home.error = None;
                return Task::perform(backend::make_briefing(account), |result| {
                    action::app(send(Change::Briefed(result)))
                });
            }
            Change::Briefed(result) => {
                self.home.making = false;
                match result {
                    Ok(briefing) => self.home.briefing = briefing,
                    Err(error) => self.home.error = Some(error),
                }
            }
            Change::Finish(todo, add) => {
                let Some(account) = self.active_account.clone() else {
                    return Task::none();
                };
                return Task::perform(backend::finish_todo(account, todo, add), move |result| {
                    action::app(send(Change::Finished(add, result)))
                });
            }
            Change::Finished(added, Ok(briefing)) => {
                self.home.briefing = briefing;
                if added {
                    self.tell(fl!("added"));
                }
            }
            Change::Finished(_, Err(error)) => self.tell(error),
            Change::Settle(id) => {
                self.home.overview.waiting.retain(|mail| mail.id != id);
                return Task::perform(backend::settle(id), |result| {
                    action::app(Message::Changed(result))
                });
            }
            Change::Reply(id) => return self.answer(id, false, String::new()),
            Change::Unread => {
                self.unread_only = true;
                return self.update(Message::FolderSelected("INBOX".into()));
            }
        }
        Task::none()
    }

    pub(super) fn home_page(&self) -> Element<'_, Message> {
        let bar = row![h_space(), self.window_controls()]
            .height(Length::Fixed(BAR))
            .align_y(Alignment::Center);
        let page = container(self.waiting_things().max_width(640.0))
            .center_x(Length::Fill)
            .padding([4, 32, 24, 32]);
        column![
            container(bar).padding([0, 8]),
            scroll(Id::new("home"), page),
            container(container(self.ask_field()).max_width(640.0))
                .center_x(Length::Fill)
                .padding([8, 32, 20, 32]),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn waiting_things(&self) -> Column<'_, Message, cosmic::Theme> {
        let mut page = column![strong(today(), 22.0)]
            .spacing(26)
            .width(Length::Fill);
        let home = &self.home;
        if !home.loaded {
            return page;
        }
        let overview = &home.overview;
        for mail in &overview.codes {
            page = page.push(code_card(mail));
        }
        page = page.push_maybe(self.briefing());

        if !overview.invitations.is_empty() || !home.briefing.todos.is_empty() {
            let list = overview
                .invitations
                .iter()
                .map(invited)
                .chain(home.briefing.todos.iter().map(todo));
            page = page.push(section(fl!("home-todos"), list));
        }
        if !overview.waiting.is_empty() {
            page = page.push(section(
                fl!("home-waiting"),
                overview.waiting.iter().map(|mail| self.waiting_mail(mail)),
            ));
        }
        if !overview.latest.is_empty() {
            let mut list = section(
                fl!("home-new"),
                overview.latest.iter().map(|mail| mail_line(mail, None)),
            );
            if overview.unread > overview.latest.len() as u64 {
                list = list.push(
                    button::custom(label(fl!("home-unread", count = overview.unread), 13.0))
                        .padding([6, 10])
                        .class(glass::ghost(false))
                        .on_press(send(Change::Unread)),
                );
            }
            page = page.push(list);
        }
        let quiet = overview.codes.is_empty()
            && overview.invitations.is_empty()
            && overview.waiting.is_empty()
            && overview.latest.is_empty()
            && home.briefing.points.is_empty()
            && home.briefing.todos.is_empty()
            && !home.making;
        if quiet {
            page = page.push(
                container(
                    column![
                        icons::line(icons::CHECK, 30).class(glass::faint_icon()),
                        label(fl!("home-quiet"), 13.5).class(glass::muted()),
                    ]
                    .spacing(12)
                    .align_x(Alignment::Center),
                )
                .center_x(Length::Fill)
                .padding([72, 0]),
            );
        }
        page
    }

    /// What Yu AI says about the recent mail.
    fn briefing(&self) -> Option<Element<'_, Message>> {
        let home = &self.home;
        let mut lines = Column::new().spacing(4).width(Length::Fill);
        if home.making && home.briefing.points.is_empty() {
            lines = lines.push(
                container(label(fl!("briefing-making"), 13.5).class(glass::muted()))
                    .padding([3, 8]),
            );
        } else if home.briefing.points.is_empty() {
            let error = home.error.as_ref()?;
            lines = lines
                .push(container(label(error.as_str(), 13.5).class(glass::muted())).padding([3, 8]));
        }
        for point in &home.briefing.points {
            let text = prose(point.text.clone()).width(Length::Fill);
            lines = lines.push(match point.mails.first() {
                Some(id) => Element::from(
                    button::custom(text)
                        .width(Length::Fill)
                        .padding([3, 8])
                        .class(glass::item(false))
                        .on_press(Message::MessageSelected(id.clone())),
                ),
                None => container(text).padding([3, 8]).into(),
            });
        }
        let again: Element<'_, Message> = tool(
            icons::REFRESH,
            fl!("briefing-again"),
            (!home.making).then_some(send(Change::Brief)),
        );
        Some(
            container(
                row![
                    container(icons::line(icons::SPARKLE, 16).class(glass::accent_icon()))
                        .padding([6, 0]),
                    lines,
                    again,
                ]
                .spacing(6),
            )
            .padding([12, 10, 12, 16])
            .width(Length::Fill)
            .class(theme::Container::custom(glass::assistant))
            .into(),
        )
    }

    fn waiting_mail<'a>(&self, mail: &'a MessageSummary) -> Element<'a, Message> {
        let actions = row![
            tool(
                icons::REPLY,
                fl!("reply"),
                send(Change::Reply(mail.id.clone())),
            ),
            tool(
                icons::CLOSE,
                fl!("no-reply"),
                send(Change::Settle(mail.id.clone())),
            ),
        ];
        mail_line(mail, Some(actions.into()))
    }
}

fn today() -> String {
    let now = jiff::Zoned::now();
    let weekday = usize::from(now.weekday().to_monday_zero_offset().unsigned_abs());
    let names = fl!("weekday-names");
    fl!(
        "home-date",
        date = fl!(
            "short-date",
            month = i32::from(now.month()),
            day = i32::from(now.day())
        ),
        weekday = names
            .split_whitespace()
            .nth(weekday)
            .unwrap_or_default()
            .to_string()
    )
}

fn section<'a>(
    name: String,
    lines: impl Iterator<Item = Element<'a, Message>>,
) -> Column<'a, Message, cosmic::Theme> {
    lines.fold(
        column![container(label(name, 12.5).class(glass::muted())).padding([0, 10, 6, 10])]
            .spacing(1)
            .width(Length::Fill),
        |list, line| list.push(line),
    )
}

fn mail_line<'a>(
    mail: &'a MessageSummary,
    actions: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let (name, address) = parse_sender(&mail.sender);
    let line = row![
        avatar(&name, &address, 28.0),
        one_line(strong(name, 13.5)).width(Length::Fixed(132.0)),
        one_line(label(subject_or_placeholder(&mail.subject), 13.5)).width(Length::Fill),
        label(list_date(&mail.date, time::today()), 12.5).class(glass::muted()),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .push_maybe(actions);
    button::custom(line)
        .width(Length::Fill)
        .padding([6, 10])
        .class(glass::item(false))
        .on_press(Message::MessageSelected(mail.id.clone()))
        .into()
}

/// A code large enough to read from across the desk.
fn code_card(mail: &MessageSummary) -> Element<'_, Message> {
    group_card(
        row![
            label(mail.code.as_str(), 24.0).font(font::mono()),
            one_line(label(parse_sender(&mail.sender).0, 13.5).class(glass::muted()))
                .width(Length::Fill),
            copy_button(&mail.code),
        ]
        .spacing(16)
        .align_y(Alignment::Center),
    )
}

fn thing<'a>(
    icon: &'static [u8],
    title: String,
    detail: String,
    mail: String,
    actions: Element<'a, Message>,
) -> Element<'a, Message> {
    button_line(
        row![
            container(icons::line(icon, 16).class(glass::muted_icon()))
                .center_x(Length::Fixed(28.0)),
            column![
                one_line(strong(title, 13.5)),
                one_line(label(detail, 12.5).class(glass::muted())),
            ]
            .width(Length::Fill),
            actions,
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .into(),
        mail,
    )
}

fn button_line(content: Element<'_, Message>, mail: String) -> Element<'_, Message> {
    button::custom(content)
        .width(Length::Fill)
        .padding([7, 10])
        .class(glass::item(false))
        .on_press(Message::MessageSelected(mail))
        .into()
}

fn joined(parts: [&str; 3]) -> String {
    let parts: Vec<_> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    parts.join(" · ")
}

fn invited(invited: &Invited) -> Element<'_, Message> {
    let event = &invited.event;
    let when = event_time(&event.start, &event.end, event.all_day);
    let sender = parse_sender(&invited.mail.sender).0;
    thing(
        icons::CALENDAR,
        subject_or_placeholder(&event.title),
        joined([&when, &event.location, &sender]),
        invited.mail.id.clone(),
        pill(
            icons::CHECK,
            fl!("answer-invitation"),
            Message::MessageSelected(invited.mail.id.clone()),
        ),
    )
}

fn todo(todo: &Todo) -> Element<'_, Message> {
    let when = if todo.event {
        event_time(&todo.start, &todo.end, todo.start.len() == 10)
    } else if todo.due.is_empty() {
        String::new()
    } else {
        event_time(&todo.due, "", todo.due.len() == 10)
    };
    let (icon, add) = if todo.event {
        (icons::CALENDAR, fl!("add-to-calendar"))
    } else {
        (icons::TASK, fl!("add-task"))
    };
    thing(
        icon,
        todo.title.clone(),
        joined([&when, &todo.location, &todo.sender]),
        todo.mail.clone(),
        row![
            tool(icons::PLUS, add, send(Change::Finish(todo.clone(), true)),),
            tool(
                icons::CLOSE,
                fl!("dismiss"),
                send(Change::Finish(todo.clone(), false)),
            ),
        ]
        .into(),
    )
}
