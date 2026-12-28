// SPDX-License-Identifier: GPL-3.0-only

//! Yu's pane: a conversation about the owner's mail.

use super::view::{
    BAR, avatar, button_row, event_time, group_card, label, list_date, one_line, pill, prose,
    scroller, strong, subject_or_placeholder, tool,
};
use super::{MailApp, Message, parse_sender};
use crate::assistant::{self, Offer, Progress, Question, Tidy, cited};
use crate::backend::{self, FullMessage, MessageSummary};
use crate::writing::MailTo;
use crate::{fl, glass, icons, time};
use cosmic::app::Task;
use cosmic::iced::widget::{Column, Row, column, container, mouse_area, row, scrollable};
use cosmic::iced::{Alignment, Length};
use cosmic::widget::space::horizontal as h_space;
use cosmic::widget::{Id, button, text, text_input, tooltip};
use cosmic::{Element, action, theme};

/// Earlier turns that a new question brings along.
const MEMORY: usize = 8;

#[derive(Debug, Default)]
pub struct Chat {
    pub open: bool,
    input: String,
    turns: Vec<Turn>,
    known: Vec<MessageSummary>,
    /// Answers of an earlier run are out of date.
    run: u64,
}

#[derive(Debug, Default)]
struct Turn {
    question: String,
    /// What Yu is doing until the answer starts.
    doing: String,
    answer: String,
    /// What Yu proposed, and whether the owner took it.
    offers: Vec<(Offer, bool)>,
    running: bool,
    failed: bool,
}

#[derive(Clone, Debug)]
pub enum Change {
    Toggle,
    Clear,
    Input(String),
    Ask(String),
    Submit,
    Progress(u64, Progress),
    Accept(usize, usize),
    /// What the owner accepted did not work, so the proposal stands again.
    Refused(usize, usize, String),
    Focus,
    /// The message to answer is here, with Yu's words for it.
    Answering(String, bool, Result<FullMessage, String>),
}

fn chat(change: Change) -> Message {
    Message::Chat(change)
}

pub fn input_id() -> Id {
    Id::new("chat")
}

impl Chat {
    fn running(&self) -> bool {
        self.turns.last().is_some_and(|turn| turn.running)
    }
}

impl MailApp {
    pub(super) fn change_chat(&mut self, change: Change) -> Task<Message> {
        match change {
            Change::Toggle if self.compose.is_some() => {}
            Change::Toggle => {
                self.menu = None;
                self.chat.open = !self.chat.open;
                if self.chat.open {
                    return text_input::focus(input_id());
                }
            }
            Change::Clear => {
                self.chat = Chat {
                    open: true,
                    run: self.chat.run + 1,
                    ..Chat::default()
                };
                return text_input::focus(input_id());
            }
            Change::Input(text) => self.chat.input = text,
            Change::Submit => {
                let text = std::mem::take(&mut self.chat.input);
                return self.change_chat(Change::Ask(text));
            }
            Change::Ask(text) => {
                let text = text.trim().to_string();
                let Some(account) = self.active_account.clone() else {
                    return Task::none();
                };
                if text.is_empty() || self.chat.running() {
                    return Task::none();
                }
                self.chat.open = true;
                self.chat.run += 1;
                let run = self.chat.run;
                let earlier = self.chat.turns.len().saturating_sub(MEMORY);
                let question = Question {
                    text: text.clone(),
                    history: self.chat.turns[earlier..]
                        .iter()
                        .map(|turn| (turn.question.clone(), turn.answer.clone()))
                        .collect(),
                    account,
                    known: self.chat.known.clone(),
                    open: self.selected.clone(),
                };
                self.chat.turns.push(Turn {
                    question: text,
                    running: true,
                    ..Turn::default()
                });
                let answer = Task::run(assistant::ask(question), move |part| {
                    action::app(chat(Change::Progress(run, part)))
                });
                return Task::batch([text_input::focus(input_id()), answer]);
            }
            Change::Progress(run, _) if run != self.chat.run => {}
            Change::Progress(_, Progress::Known(known)) => self.chat.known = known,
            Change::Progress(_, progress) => {
                if let Some(turn) = self.chat.turns.last_mut() {
                    match progress {
                        Progress::Doing(what) => {
                            turn.doing = what;
                            turn.answer.clear();
                        }
                        Progress::Text(text) => turn.answer = text,
                        Progress::Offered(offer) => turn.offers.push((offer, false)),
                        Progress::Known(_) => {}
                        Progress::Done => turn.running = false,
                        Progress::Failed(error) => {
                            turn.running = false;
                            turn.failed = true;
                            turn.answer = error;
                        }
                    }
                }
            }
            Change::Accept(turn, at) => {
                let Some((offer, taken)) = self.offer(turn, at) else {
                    return Task::none();
                };
                *taken = true;
                let offer = offer.clone();
                return self.accept(offer, turn, at);
            }
            Change::Refused(turn, at, error) => {
                if let Some((_, taken)) = self.offer(turn, at) {
                    *taken = false;
                }
                self.tell(error);
            }
            Change::Focus => return text_input::focus(input_id()),
            Change::Answering(text, all, Ok(message)) => {
                let opened = self.open_message(message);
                return Task::batch([opened, self.reply(all, &text)]);
            }
            Change::Answering(_, _, Err(error)) => self.tell(error),
        }
        Task::none()
    }

    /// Open a reply to a message with some words in it.
    pub(super) fn answer(&self, id: String, all: bool, text: String) -> Task<Message> {
        Task::perform(backend::message(id), move |result| {
            action::app(chat(Change::Answering(text.clone(), all, result)))
        })
    }

    fn offer(&mut self, turn: usize, at: usize) -> Option<&mut (Offer, bool)> {
        self.chat.turns.get_mut(turn)?.offers.get_mut(at)
    }

    fn accept(&mut self, offer: Offer, turn: usize, at: usize) -> Task<Message> {
        let added = move |result: Result<(), String>, notice: String| {
            action::app(match result {
                Ok(()) => Message::Handed(Ok(Some(notice))),
                Err(error) => chat(Change::Refused(turn, at, error)),
            })
        };
        match offer {
            Offer::Reply { mail, text, all } => self.answer(mail.id, all, text),
            Offer::Letter { to, subject, text } => self.compose_to(MailTo {
                to,
                subject,
                body: text,
                ..MailTo::default()
            }),
            Offer::Tidy { mails, action } => {
                let state = match action {
                    Tidy::Archive => return self.relocate(mails, "Archive".into()),
                    Tidy::Junk => return self.relocate(mails, "Junk".into()),
                    Tidy::Trash => return self.relocate(mails, "Trash".into()),
                    Tidy::Read => "read",
                    Tidy::Unread => "unread",
                    Tidy::Star => "starred",
                    Tidy::Unstar => "unstarred",
                };
                self.mark_several(mails, state)
            }
            Offer::Event(event) => Task::perform(backend::add_proposal(event), move |result| {
                added(result, fl!("event-added"))
            }),
            Offer::Task { title, due } => {
                Task::perform(backend::add_task_titled(title, due), move |result| {
                    added(result, fl!("task-added"))
                })
            }
        }
    }

    /// The conversation, as a page of its own or beside the mail.
    pub(super) fn chat_pane(&self, beside: bool) -> Element<'_, Message> {
        let mut bar = row![
            tool(
                if beside { icons::PANEL } else { icons::BACK },
                fl!("close"),
                chat(Change::Toggle),
            ),
            h_space(),
        ]
        .height(Length::Fixed(BAR))
        .align_y(Alignment::Center);
        if !self.chat.turns.is_empty() {
            bar = bar.push(tool(icons::PLUS, fl!("new-chat"), chat(Change::Clear)));
        }

        let turns = self
            .chat
            .turns
            .iter()
            .enumerate()
            .fold(Column::new().spacing(22), |turns, (at, turn)| {
                turns.push(self.turn(at, turn))
            });
        let turns = scroller(
            Id::new("chat-turns"),
            container(container(turns).max_width(640.0))
                .center_x(Length::Fill)
                .padding([8, 16, 16, 16]),
        )
        .anchor_y(scrollable::Anchor::End);
        column![
            container(bar.push(self.window_controls())).padding([0, 8]),
            turns,
            container(container(self.ask_field()).max_width(640.0))
                .center_x(Length::Fill)
                .padding([4, 14, 14, 14]),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    /// Where the owner writes to Yu. There is one at a time: below the mail, or in the conversation.
    pub(super) fn ask_field(&self) -> Element<'_, Message> {
        let ready = !self.chat.running() && !self.chat.input.trim().is_empty();
        let sparkle = icons::line(icons::SPARKLE, 16).class(glass::accent_icon());
        // An earlier conversation is one click away.
        let back: Element<'_, Message> = if self.chat.open || self.chat.turns.is_empty() {
            container(sparkle).padding(6).into()
        } else {
            tooltip(
                button::custom(sparkle)
                    .padding(6)
                    .class(glass::ghost(false))
                    .on_press(chat(Change::Toggle)),
                text::caption(fl!("open-chat")),
                tooltip::Position::Top,
            )
            .into()
        };
        let field = container(
            row![
                back,
                text_input::text_input(
                    if self.selected.is_some() {
                        fl!("ask-message")
                    } else {
                        fl!("ask-mail")
                    },
                    &self.chat.input,
                )
                .id(input_id())
                .on_input(|text| chat(Change::Input(text)))
                .on_submit(|_| chat(Change::Submit))
                .style(glass::bare_input())
                .size(14.0)
                .padding([6, 0])
                .width(Length::Fill),
                button::custom(icons::line(icons::ARROW_UP, 15))
                    .padding(7)
                    .class(glass::primary(999.0))
                    .on_press_maybe(ready.then_some(chat(Change::Submit))),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([5, 6, 5, 9])
        .class(theme::Container::custom(glass::ask));
        mouse_area(field).on_press(chat(Change::Focus)).into()
    }

    fn turn<'a>(&'a self, at: usize, turn: &'a Turn) -> Element<'a, Message> {
        let question = container(
            container(prose(turn.question.clone()))
                .padding([8, 14])
                .class(theme::Container::custom(glass::said)),
        )
        .width(Length::Fill)
        .align_x(cosmic::iced::alignment::Horizontal::Right)
        .padding([0, 0, 0, 40]);

        let mut answer = Column::new().spacing(8);
        let mut shown = Vec::new();
        for line in turn.answer.lines().filter(|line| !line.trim().is_empty()) {
            let (text, numbers) = cited(line);
            if turn.failed {
                answer = answer.push(prose(text).class(glass::danger()));
                continue;
            }
            answer = answer.push(prose(text));
            for number in numbers {
                let mail = number.checked_sub(1).and_then(|at| self.chat.known.get(at));
                if let Some(mail) = mail.filter(|_| !shown.contains(&number)) {
                    shown.push(number);
                    answer = answer.push(mail_card(mail));
                }
            }
        }
        if turn.running && turn.answer.is_empty() {
            let doing = if turn.doing.is_empty() {
                fl!("thinking")
            } else {
                turn.doing.clone()
            };
            answer = answer.push(one_line(label(doing, 13.5).class(glass::muted())));
        }
        for (index, (offer, taken)) in turn.offers.iter().enumerate() {
            answer = answer.push(offer_card(offer, *taken, chat(Change::Accept(at, index))));
        }
        column![question, answer.width(Length::Fill)]
            .spacing(14)
            .width(Length::Fill)
            .into()
    }
}

/// A message in few words, which opens it.
fn mail_card(mail: &MessageSummary) -> Element<'_, Message> {
    let (name, address) = parse_sender(&mail.sender);
    button_row(
        row![
            avatar(&name, &address, 24.0),
            column![
                row![
                    one_line(strong(name, 13.0)).width(Length::Fill),
                    label(list_date(&mail.date, time::today()), 12.0).class(glass::muted()),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                one_line(label(subject_or_placeholder(&mail.subject), 12.5).class(glass::muted())),
            ]
            .width(Length::Fill),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        Message::MessageSelected(mail.id.clone()),
    )
}

fn offer_card(offer: &Offer, taken: bool, accept: Message) -> Element<'_, Message> {
    let count = |mails: &[MessageSummary]| fl!("messages", count = mails.len());
    let (icon, title, detail, action) = match offer {
        Offer::Reply { mail, text, .. } => (
            icons::REPLY,
            parse_sender(&mail.sender).0,
            text.clone(),
            fl!("open"),
        ),
        Offer::Letter { to, subject, text } => (
            icons::COMPOSE,
            if to.is_empty() {
                subject.clone()
            } else {
                format!("{subject} · {to}")
            },
            text.clone(),
            fl!("open"),
        ),
        Offer::Tidy { mails, action } => {
            let (icon, action) = match action {
                Tidy::Archive => (icons::ARCHIVE, fl!("archive")),
                Tidy::Trash => (icons::TRASH, fl!("delete")),
                Tidy::Junk => (icons::JUNK, fl!("folder-junk")),
                Tidy::Read => (icons::READ, fl!("mark-read")),
                Tidy::Unread => (icons::UNREAD, fl!("mark-unread")),
                Tidy::Star => (icons::STAR, fl!("star")),
                Tidy::Unstar => (icons::STAR, fl!("unstar")),
            };
            let subjects: Vec<_> = mails
                .iter()
                .take(5)
                .map(|mail| subject_or_placeholder(&mail.subject))
                .collect();
            (icon, count(mails), subjects.join("\n"), action)
        }
        Offer::Event(event) => (
            icons::CALENDAR,
            event.title.clone(),
            [
                event_time(&event.start, &event.end, event.start.len() == 10),
                event.location.clone(),
            ]
            .join("\n")
            .trim_end()
            .to_string(),
            fl!("add-to-calendar"),
        ),
        Offer::Task { title, due } => (
            icons::TASK,
            title.clone(),
            if due.is_empty() {
                String::new()
            } else {
                event_time(due, "", due.len() == 10)
            },
            fl!("add-task"),
        ),
    };
    let mut content = column![
        row![
            icons::line(icon, 16).class(glass::muted_icon()),
            one_line(strong(title, 13.5)).width(Length::Fill),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ]
    .spacing(8);
    if !detail.is_empty() {
        content = content.push(prose(detail));
    }
    let end: Element<'_, Message> = if taken {
        icons::line(icons::CHECK, 16)
            .class(glass::accent_icon())
            .into()
    } else {
        pill(icon, action, accept)
    };
    group_card(content.push(Row::new().push(h_space()).push(end)))
}
