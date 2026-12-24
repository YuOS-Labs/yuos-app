// SPDX-License-Identifier: GPL-3.0-only

//! Choosing a later time: for a message to come back, or for a letter to go out.

use super::view::{
    bare_field, field_id, label, menu, menu_line, one_line, overlay, short_moment, strong,
};
use super::{MailApp, Message};
use crate::{fl, glass, icons};
use cosmic::Element;
use cosmic::app::Task;
use cosmic::iced::alignment::Horizontal;
use cosmic::iced::widget::{Column, Row, column, container, row};
use cosmic::iced::{Alignment, Length};
use cosmic::theme;
use cosmic::widget::{button, calendar::get_calendar_first};
use jiff::civil::{Date, DateTime, Weekday};
use jiff::{ToSpan, Zoned};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// Bring back the open message.
    Message,
    /// Bring back the picked messages.
    Picked,
    /// Send the letter.
    Letter,
}

#[derive(Clone, Debug)]
pub enum Change {
    Open(Purpose),
    Chosen(Purpose, DateTime),
    Month(i32),
    Day(Date),
    Clock(String),
    Done,
    Close,
}

#[derive(Debug)]
pub struct Later {
    purpose: Purpose,
    month: Date,
    day: Date,
    clock: String,
    wrong: bool,
}

/// Times worth one click.
fn suggestions(now: DateTime) -> Vec<(String, DateTime)> {
    let today = now.date();
    let ahead = |days: i32| today.checked_add(days.days()).unwrap_or(today);
    let weekday = i32::from(today.weekday().to_monday_zero_offset());
    let mut found = Vec::new();
    if now.hour() < 17 {
        found.push((fl!("this-evening"), today.at(18, 0, 0, 0)));
    }
    found.push((fl!("tomorrow"), ahead(1).at(8, 0, 0, 0)));
    if weekday < 4 {
        found.push((fl!("weekend"), ahead(5 - weekday).at(9, 0, 0, 0)));
    }
    if weekday < 6 {
        found.push((fl!("next-week"), ahead(7 - weekday).at(8, 0, 0, 0)));
    }
    found
}

/// The menu of suggested times.
pub fn choices<'a>(purpose: Purpose) -> Element<'a, Message> {
    let line = |name: String, hint: String, change: Change| {
        button::custom(
            row![
                one_line(label(name, 13.5)).width(Length::Fill),
                label(hint, 12.5).class(glass::muted()),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([7, 10])
        .class(glass::item(false))
        .on_press(Message::Later(change))
    };
    let items = suggestions(Zoned::now().datetime())
        .into_iter()
        .fold(Column::new(), |items, (name, at)| {
            items.push(line(name, short_moment(at), Change::Chosen(purpose, at)))
        })
        .push(menu_line())
        .push(line(
            fl!("choose-time"),
            String::new(),
            Change::Open(purpose),
        ));
    menu(items, 232.0)
}

fn clock(text: &str) -> Option<(i8, i8)> {
    let (hour, minute) = text.trim().split_once([':', '：'])?;
    let (hour, minute) = (hour.trim().parse().ok()?, minute.trim().parse().ok()?);
    ((0..24).contains(&hour) && (0..60).contains(&minute)).then_some((hour, minute))
}

impl MailApp {
    pub(super) fn change_later(&mut self, change: Change) -> Task<Message> {
        match change {
            Change::Open(purpose) => {
                self.menu = None;
                let now = Zoned::now().datetime();
                let first = suggestions(now).first().map_or(now, |(_, at)| *at);
                let day = first.date();
                self.later = Some(Later {
                    purpose,
                    month: day.first_of_month(),
                    day,
                    clock: format!("{:02}:{:02}", first.hour(), first.minute()),
                    wrong: false,
                });
            }
            Change::Chosen(purpose, at) => {
                self.menu = None;
                self.later = None;
                return match purpose {
                    Purpose::Letter => self.send_letter(Some(at)),
                    purpose => self.snooze(purpose == Purpose::Picked, Some(at)),
                };
            }
            Change::Month(step) => {
                if let Some(later) = &mut self.later {
                    later.month = later
                        .month
                        .checked_add(step.months())
                        .unwrap_or(later.month);
                }
            }
            Change::Day(day) => {
                if let Some(later) = &mut self.later {
                    later.day = day;
                    later.month = day.first_of_month();
                    later.wrong = false;
                }
            }
            Change::Clock(text) => {
                if let Some(later) = &mut self.later {
                    later.clock = text;
                    later.wrong = false;
                }
            }
            Change::Done => {
                if let Some(later) = &mut self.later {
                    let at = clock(&later.clock)
                        .map(|(hour, minute)| later.day.at(hour, minute, 0, 0))
                        .filter(|at| *at > Zoned::now().datetime());
                    if let Some(at) = at {
                        let purpose = later.purpose;
                        return self.change_later(Change::Chosen(purpose, at));
                    }
                    later.wrong = true;
                }
            }
            Change::Close => self.later = None,
        }
        Task::none()
    }

    pub(super) fn later_dialog<'a>(&'a self, later: &'a Later) -> Element<'a, Message> {
        let step = |icon: &'static [u8], step: i32| {
            button::custom(icons::line(icon, 16))
                .padding(6)
                .class(glass::ghost(false))
                .on_press(Message::Later(Change::Month(step)))
        };
        let cell = |content: Element<'a, Message>| {
            container(content)
                .center_x(Length::Fixed(40.0))
                .center_y(Length::Fixed(36.0))
        };
        let names = fl!("weekdays");
        let mut grid = Column::new().push(Row::with_children(
            names
                .split_whitespace()
                .map(|name| cell(label(name.to_string(), 12.0).class(glass::muted()).into()).into())
                .collect::<Vec<_>>(),
        ));
        let first = get_calendar_first(later.month.year(), later.month.month(), Weekday::Monday);
        let today = Zoned::now().date();
        for week in 0..6 {
            let days = (0..7).filter_map(|day| first.checked_add((week * 7 + day).days()).ok());
            grid = grid.push(Row::with_children(
                days.map(|day| {
                    let chosen = day == later.day;
                    let inside = day.month() == later.month.month();
                    let number = label(day.day().to_string(), 13.5)
                        .align_x(Horizontal::Center)
                        .width(Length::Fill);
                    cell(
                        button::custom(if inside || chosen {
                            number
                        } else {
                            number.class(glass::muted())
                        })
                        .width(Length::Fixed(34.0))
                        .padding([6, 0])
                        .class(if chosen {
                            glass::primary(999.0)
                        } else {
                            glass::round(day == today)
                        })
                        .on_press_maybe((day >= today).then_some(Message::Later(Change::Day(day))))
                        .into(),
                    )
                    .into()
                })
                .collect::<Vec<_>>(),
            ));
        }
        let mut body = column![
            row![
                strong(
                    fl!(
                        "month",
                        month = i32::from(later.month.month()),
                        year = later.month.year().to_string()
                    ),
                    15.0
                )
                .width(Length::Fill),
                step(icons::CHEVRON_LEFT, -1),
                step(icons::CHEVRON_RIGHT, 1),
            ]
            .padding([0, 4, 0, 10])
            .align_y(Alignment::Center),
            grid,
            row![
                container(
                    bare_field("08:00", &later.clock)
                        .id(field_id("later-clock"))
                        .on_input(|text| Message::Later(Change::Clock(text)))
                        .on_submit(|_| Message::Later(Change::Done))
                )
                .width(Length::Fill)
                .class(theme::Container::custom(glass::group)),
                button::custom(label(
                    if later.purpose == Purpose::Letter {
                        fl!("send-then")
                    } else {
                        fl!("remind-then")
                    },
                    14.0
                ))
                .padding([10, 22])
                .class(glass::primary(12.0))
                .on_press(Message::Later(Change::Done)),
            ]
            .spacing(10)
            .padding([0, 6])
            .align_y(Alignment::Center),
        ]
        .spacing(12);
        if later.wrong {
            body = body.push(
                container(label(fl!("error-time"), 13.0).class(glass::danger())).padding([0, 8]),
            );
        }
        overlay(
            container(body)
                .width(Length::Fixed(320.0))
                .padding(20)
                .class(theme::Container::custom(glass::dialog)),
            Message::Later(Change::Close),
        )
    }
}

/// The engine reads a time without a zone as the owner's own.
pub fn plain(at: DateTime) -> String {
    at.strftime("%Y-%m-%dT%H:%M").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn suggested_times_lie_ahead() {
        let times = |at: DateTime| {
            suggestions(at)
                .into_iter()
                .map(|(_, at)| at)
                .collect::<Vec<_>>()
        };
        // A Thursday morning, and a Sunday night.
        assert_eq!(
            times(date(2026, 12, 24).at(9, 0, 0, 0)),
            [
                date(2026, 12, 24).at(18, 0, 0, 0),
                date(2026, 12, 25).at(8, 0, 0, 0),
                date(2026, 12, 26).at(9, 0, 0, 0),
                date(2026, 12, 28).at(8, 0, 0, 0),
            ]
        );
        assert_eq!(
            times(date(2026, 12, 27).at(22, 0, 0, 0)),
            [date(2026, 12, 28).at(8, 0, 0, 0)]
        );
        assert_eq!(clock("9：05"), Some((9, 5)));
        assert_eq!(clock("24:00"), None);
    }
}
