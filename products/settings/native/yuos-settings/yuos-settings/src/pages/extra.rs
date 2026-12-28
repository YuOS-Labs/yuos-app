// SPDX-License-Identifier: GPL-3.0-only

//! Declarative settings pages backed by live system state.
//!
//! Each page implements [`Spec`] and lists its rows. Toggles, choices and
//! buttons run off the UI thread and then reload the page.

use std::collections::BTreeMap;
use std::marker::PhantomData;
use std::sync::Arc;

use cosmic::Task;
use cosmic::widget::list::list_column::IntoListItem;
use cosmic::widget::{column, dropdown, row, settings};
use serde_json::Value;
use slotmap::SlotMap;
use yuos_settings_page::{self as page, Section, section};

use crate::pages;
use crate::pages::applications::installed_apps::app_icon;
use crate::shell_config;
use crate::widget::text;

type Run = Arc<dyn Fn() -> Result<String, String> + Send + Sync>;

pub enum Row {
    Heading(String),
    Info(String, String),
    /// Label and value above a usage bar; `fraction` is in `0.0..=1.0`.
    Meter {
        label: String,
        value: String,
        fraction: f32,
    },
    /// Explains the row before it, or says why there is none.
    Note(String),
    Toggle {
        label: String,
        value: bool,
        set: Arc<dyn Fn(bool) -> Result<(), String> + Send + Sync>,
    },
    /// An App with its icon and a switch, which can't be changed without `set`.
    App {
        icon: String,
        label: String,
        value: bool,
        set: Option<Arc<dyn Fn(bool) -> Result<(), String> + Send + Sync>>,
    },
    Choice {
        label: String,
        options: Vec<String>,
        selected: Option<usize>,
        set: Arc<dyn Fn(usize) -> Result<(), String> + Send + Sync>,
    },
    /// A row of its own that does something.
    Button {
        label: String,
        run: Run,
    },
    /// A button at the end of a row about something.
    Action {
        label: String,
        note: String,
        button: String,
        run: Run,
    },
    Text {
        label: String,
        value: String,
        placeholder: String,
        set: Arc<dyn Fn(String) -> Result<(), String> + Send + Sync>,
    },
}

impl Row {
    pub fn info(label: String, value: impl Into<String>) -> Self {
        Self::Info(label, value.into())
    }

    pub fn meter(label: String, value: impl Into<String>, fraction: f32) -> Self {
        Self::Meter {
            label,
            value: value.into(),
            fraction,
        }
    }

    pub fn toggle(
        label: String,
        value: bool,
        set: impl Fn(bool) -> Result<(), String> + Send + Sync + 'static,
    ) -> Self {
        Self::Toggle {
            label,
            value,
            set: Arc::new(set),
        }
    }

    pub fn choice(
        label: String,
        options: Vec<String>,
        selected: Option<usize>,
        set: impl Fn(usize) -> Result<(), String> + Send + Sync + 'static,
    ) -> Self {
        Self::Choice {
            label,
            options,
            selected,
            set: Arc::new(set),
        }
    }

    pub fn button(
        label: String,
        run: impl Fn() -> Result<String, String> + Send + Sync + 'static,
    ) -> Self {
        Self::Button {
            label,
            run: Arc::new(run),
        }
    }

    pub fn action(
        label: String,
        note: String,
        button: String,
        run: impl Fn() -> Result<String, String> + Send + Sync + 'static,
    ) -> Self {
        Self::Action {
            label,
            note,
            button,
            run: Arc::new(run),
        }
    }

    pub fn text(
        label: String,
        value: impl Into<String>,
        placeholder: String,
        set: impl Fn(String) -> Result<(), String> + Send + Sync + 'static,
    ) -> Self {
        Self::Text {
            label,
            value: value.into(),
            placeholder,
            set: Arc::new(set),
        }
    }

    /// Boolean stored in the live shell configuration.
    pub fn shell_toggle(label: String, key: &'static str, default: bool) -> Self {
        Self::toggle(label, shell_config::get_bool(key, default), move |value| {
            shell_config::set(key, Value::Bool(value))
        })
    }

    /// Choice among fixed JSON values stored in the live shell configuration.
    pub fn shell_choice(
        label: String,
        key: &'static str,
        values: Vec<Value>,
        labels: Vec<String>,
        default: Value,
    ) -> Self {
        let current = shell_config::get(key).unwrap_or(default);
        let selected = values.iter().position(|v| {
            v == &current || (v.as_f64().is_some() && v.as_f64() == current.as_f64())
        });
        Self::choice(label, labels, selected, move |index| {
            shell_config::set(key, values[index].clone())
        })
    }
}

pub trait Spec: 'static {
    const ID: &'static str;
    const ICON: &'static str;
    fn title() -> String;
    fn description() -> String;
    fn rows() -> Vec<Row>;
}

#[derive(Clone, Debug)]
pub enum Message {
    Toggle(usize, bool),
    Choose(usize, usize),
    Press(usize),
    Edit(usize, String),
    Apply,
    Done(Result<String, String>),
}

pub struct Page<S: Spec> {
    rows: Vec<Row>,
    busy: bool,
    outcome: Option<Result<String, String>>,
    drafts: BTreeMap<usize, String>,
    spec: PhantomData<S>,
}

impl<S: Spec> Default for Page<S> {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            busy: false,
            outcome: None,
            drafts: BTreeMap::new(),
            spec: PhantomData,
        }
    }
}

impl<S: Spec> page::AutoBind<pages::Message> for Page<S> {}

impl<S: Spec> page::Page<pages::Message> for Page<S> {
    fn info(&self) -> page::Info {
        page::Info::new(S::ID, S::ICON)
            .title(S::title())
            .description(S::description())
    }

    fn content(
        &self,
        sections: &mut SlotMap<section::Entity, Section<pages::Message>>,
    ) -> Option<page::Content> {
        let content = Section::default().view::<Self>(|_, page, _| {
            page.view()
                .map(|message| pages::Message::Extra(S::ID, message))
        });
        Some(vec![sections.insert(content)])
    }

    fn on_enter(&mut self) -> Task<pages::Message> {
        self.rows = S::rows();
        self.outcome = None;
        self.drafts.clear();
        Task::none()
    }
}

impl<S: Spec> Page<S> {
    pub fn update(&mut self, message: Message) -> Task<pages::Message> {
        let run: Run = match message {
            Message::Toggle(index, value) => match self.rows.get(index) {
                Some(Row::Toggle { set, .. } | Row::App { set: Some(set), .. }) => {
                    let set = set.clone();
                    Arc::new(move || set(value).map(|()| String::new()))
                }
                _ => return Task::none(),
            },
            Message::Choose(index, choice) => match self.rows.get(index) {
                Some(Row::Choice { set, .. }) => {
                    let set = set.clone();
                    Arc::new(move || set(choice).map(|()| String::new()))
                }
                _ => return Task::none(),
            },
            Message::Press(index) => match self.rows.get(index) {
                Some(Row::Button { run, .. } | Row::Action { run, .. }) => run.clone(),
                _ => return Task::none(),
            },
            Message::Edit(index, value) => {
                self.drafts.insert(index, value);
                return Task::none();
            }
            Message::Apply => {
                let edits: Vec<_> = std::mem::take(&mut self.drafts)
                    .into_iter()
                    .filter_map(|(index, value)| match self.rows.get(index) {
                        Some(Row::Text { set, .. }) => Some((set.clone(), value)),
                        _ => None,
                    })
                    .collect();
                Arc::new(move || {
                    for (set, value) in &edits {
                        set(value.trim().to_owned())?;
                    }
                    Ok(String::new())
                })
            }
            Message::Done(result) => {
                self.busy = false;
                self.outcome = Some(result).filter(|result| *result != Ok(String::new()));
                self.rows = S::rows();
                self.drafts.clear();
                return Task::none();
            }
        };
        if self.busy {
            return Task::none();
        }
        self.busy = true;
        self.outcome = None;
        Task::future(async move {
            let result = tokio::task::spawn_blocking(move || run())
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            pages::Message::Extra(S::ID, Message::Done(result))
        })
    }

    fn view(&self) -> cosmic::Element<'_, Message> {
        let mut page = column::with_capacity(4).spacing(22);
        let mut group = Group::default();
        let mut rows = self.rows.iter().enumerate().peekable();
        while let Some((index, row)) = rows.next() {
            // What explains a row belongs into it.
            let mut item = |label| {
                let item = settings::item::builder(label);
                match rows.next_if(|(_, next)| matches!(next, Row::Note(_))) {
                    Some((_, Row::Note(note))) => item.description(note),
                    _ => item,
                }
            };
            match row {
                Row::Heading(title) => {
                    page = page.push_maybe(std::mem::take(&mut group).finish());
                    group.heading = Some(title.as_str());
                }
                Row::Button { label, .. } => group.add(crate::widget::action_item(
                    label,
                    (!self.busy).then_some(Message::Press(index)),
                )),
                Row::Action {
                    label,
                    note,
                    button,
                    ..
                } => group.add(
                    item(label).control(
                        row::with_capacity(2)
                            .push(text::body(note).class(crate::theme::secondary_text()))
                            .push(
                                crate::widget::standard_button(button)
                                    .on_press_maybe((!self.busy).then_some(Message::Press(index))),
                            )
                            .spacing(12)
                            .align_y(cosmic::iced::Alignment::Center),
                    ),
                ),
                Row::Info(label, value) => group.add(
                    item(label).control(text::body(value).class(crate::theme::secondary_text())),
                ),
                Row::Meter {
                    label,
                    value,
                    fraction,
                } => group.add(
                    column::with_capacity(2)
                        .spacing(10)
                        .padding([6, 0])
                        .push(settings::item(
                            label,
                            text::body(value).class(crate::theme::secondary_text()),
                        ))
                        .push(cosmic::widget::meter(*fraction, 12, crate::theme::meter)),
                ),
                Row::Note(note) => {
                    group.add(text::body(note).class(crate::theme::secondary_text()));
                }
                Row::Toggle { label, value, .. } => group.add(
                    item(label).toggler(*value, move |value| Message::Toggle(index, value)),
                ),
                Row::App {
                    icon,
                    label,
                    value,
                    set,
                } => group.add(item(label).icon(app_icon(icon, 28)).toggler_maybe(
                    *value,
                    set.is_some()
                        .then_some(move |value| Message::Toggle(index, value)),
                )),
                Row::Choice {
                    label,
                    options,
                    selected,
                    ..
                } => group.add(item(label).control(dropdown(options, *selected, move |choice| {
                    Message::Choose(index, choice)
                }))),
                Row::Text {
                    label,
                    value,
                    placeholder,
                    ..
                } => group.add(
                    item(label).control(
                        crate::widget::text_field(
                            placeholder,
                            self.drafts.get(&index).unwrap_or(value),
                        )
                        .width(cosmic::iced::Length::Fixed(260.0))
                        .on_input(move |value| Message::Edit(index, value))
                        .on_submit(|_| Message::Apply),
                    ),
                ),
            }
        }
        page = page.push_maybe(group.finish());
        if !self.drafts.is_empty() {
            page = page.push(crate::widget::button_bar([crate::widget::suggested_button(
                fl!("apply"),
            )
            .on_press_maybe((!self.busy).then_some(Message::Apply))
            .into()]));
        }
        page.push_maybe(self.outcome.as_ref().map(|outcome| match outcome {
            Ok(text) => crate::widget::done(text),
            Err(text) => crate::widget::notice(text),
        }))
        .into()
    }
}

/// A card and its title.
#[derive(Default)]
struct Group<'a> {
    heading: Option<&'a str>,
    card: Option<cosmic::widget::ListColumn<'a, Message>>,
}

impl<'a> Group<'a> {
    fn add(&mut self, item: impl IntoListItem<'a, Message>) {
        let card = self.card.take().unwrap_or_else(crate::widget::yuos_list_column);
        self.card = Some(card.add(item));
    }

    fn finish(self) -> Option<cosmic::Element<'a, Message>> {
        Some(
            column::with_capacity(2)
                .spacing(8)
                .push_maybe(self.heading.map(crate::widget::heading))
                .push(self.card?)
                .into(),
        )
    }
}
