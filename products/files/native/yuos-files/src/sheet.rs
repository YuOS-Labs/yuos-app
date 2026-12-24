// SPDX-License-Identifier: GPL-3.0-only

//! Yu OS standard sheet shared by every Files dialog.

use std::path::{Path, PathBuf};

use cosmic::iced::{Alignment, Length};
use cosmic::{Element, theme, widget};

use crate::fl;

const PADDING: f32 = 20.0;

/// A dialog card: icon, title, message, controls, then the buttons.
pub struct Sheet<'a, Message> {
    title: String,
    icon: Option<widget::Icon>,
    body: Option<String>,
    controls: Vec<Element<'a, Message>>,
    note: Option<(String, bool)>,
    primary: Option<Element<'a, Message>>,
    secondary: Option<Element<'a, Message>>,
    tertiary: Option<Element<'a, Message>>,
    width: f32,
}

pub fn dialog<'a, Message>(title: String) -> Sheet<'a, Message> {
    Sheet {
        title,
        icon: None,
        body: None,
        controls: Vec::new(),
        note: None,
        primary: None,
        secondary: None,
        tertiary: None,
        width: 340.0,
    }
}

impl<'a, Message> Sheet<'a, Message> {
    pub fn icon(mut self, name: &'static str) -> Self {
        self.icon = Some(widget::icon::from_name(name).size(40).icon());
        self
    }

    pub fn body(mut self, body: impl Into<String>) -> Self {
        let body: String = body.into();
        self.body = (!body.is_empty()).then_some(body);
        self
    }

    pub fn control(mut self, control: impl Into<Element<'a, Message>>) -> Self {
        self.controls.push(control.into());
        self
    }

    /// Text shown between the controls and the buttons.
    pub fn note(mut self, text: String, error: bool) -> Self {
        self.note = Some((text, error));
        self
    }

    pub fn primary_action(mut self, button: impl Into<Element<'a, Message>>) -> Self {
        self.primary = Some(button.into());
        self
    }

    pub fn secondary_action(mut self, button: impl Into<Element<'a, Message>>) -> Self {
        self.secondary = Some(button.into());
        self
    }

    pub fn tertiary_action(mut self, button: impl Into<Element<'a, Message>>) -> Self {
        self.tertiary = Some(button.into());
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
}

impl<'a, Message: Clone + 'static> From<Sheet<'a, Message>> for Element<'a, Message> {
    fn from(sheet: Sheet<'a, Message>) -> Self {
        let mut heading = widget::column::with_capacity(2).spacing(6).push(
            widget::text::text(sheet.title)
                .size(14.0)
                .wrapping(cosmic::iced::widget::text::Wrapping::WordOrGlyph)
                .font(cosmic::font::semibold()),
        );
        if let Some(body) = sheet.body {
            heading = heading.push(
                widget::container(widget::scrollable(
                    widget::text::text(body)
                        .size(13.0)
                        .wrapping(cosmic::iced::widget::text::Wrapping::WordOrGlyph)
                        .class(crate::glass::text_secondary())
                        .width(Length::Fill),
                ))
                .max_height(300.0),
            );
        }
        let mut header = widget::row::with_capacity(2).spacing(14);
        if let Some(icon) = sheet.icon {
            header = header.push(icon);
        }

        let mut column = widget::column::with_capacity(sheet.controls.len() + 3)
            .spacing(12)
            .push(header.push(heading.width(Length::Fill)));
        for control in sheet.controls {
            column = column.push(control);
        }
        if let Some((text, error)) = sheet.note {
            column = column.push(
                widget::text::text(text)
                    .size(11.5)
                    .class(crate::glass::sheet_note(error)),
            );
        }

        let mut buttons = widget::row::with_capacity(4)
            .spacing(8)
            .align_y(Alignment::Center);
        if let Some(button) = sheet.tertiary {
            buttons = buttons.push(button);
        }
        buttons = buttons.push(widget::space::horizontal().width(Length::Fill));
        if let Some(button) = sheet.secondary {
            buttons = buttons.push(button);
        }
        if let Some(button) = sheet.primary {
            buttons = buttons.push(button);
        }

        widget::container(column.push(buttons))
            .width(Length::Fixed(sheet.width))
            .padding(PADDING)
            .class(theme::Container::custom(crate::glass::sheet_card))
            .into()
    }
}

fn button<'a, Message: Clone + 'static>(
    label: String,
    class: theme::Button,
) -> widget::Button<'a, Message> {
    widget::button::custom(widget::text::text(label).size(13.0))
        .padding([5, 14])
        .class(class)
}

pub fn primary_button<'a, Message: Clone + 'static>(label: String) -> widget::Button<'a, Message> {
    button(label, crate::glass::sheet_primary_button())
}

pub fn secondary_button<'a, Message: Clone + 'static>(
    label: String,
) -> widget::Button<'a, Message> {
    button(label, crate::glass::sheet_secondary_button())
}

pub fn destructive_button<'a, Message: Clone + 'static>(
    label: String,
) -> widget::Button<'a, Message> {
    button(label, crate::glass::sheet_destructive_button())
}

/// Text field sized for a sheet.
pub fn input<'a, Message: Clone + 'static>(
    placeholder: String,
    value: &str,
) -> widget::TextInput<'a, Message> {
    widget::text_input(placeholder, value.to_string())
        .size(13.0)
        .padding([6, 9])
        .style(crate::glass::sheet_input())
}

/// Longer text to read, which scrolls once it outgrows the sheet.
pub fn reading<'a, Message: Clone + 'static>(text: String) -> Element<'a, Message> {
    widget::container(widget::scrollable(
        widget::container(widget::text::text(text).size(13.0).width(Length::Fill))
            .width(Length::Fill)
            .padding([0, 12, 0, 0]),
    ))
    .max_height(320.0)
    .into()
}

/// A control with its caption above it.
pub fn field<'a, Message: 'a>(
    caption: String,
    control: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    widget::column::with_children([
        widget::text::text(caption)
            .size(12.0)
            .class(crate::glass::text_secondary())
            .into(),
        control.into(),
    ])
    .spacing(5)
    .into()
}

/// Finder-style default name: `untitled folder`, `untitled folder 2`, ...
pub fn untitled_name(parent: &Path, dir: bool) -> String {
    let base = if dir {
        fl!("untitled-folder")
    } else {
        fl!("untitled-file")
    };
    let mut name = base.clone();
    let mut n = 2;
    while parent.join(&name).exists() {
        name = format!("{base} {n}");
        n += 1;
    }
    name
}

/// Note to show under the field (text, is_error) and whether the name can be used.
/// `current` is the item being renamed, which does not conflict with itself.
pub fn name_status(
    parent: &Path,
    name: &str,
    current: Option<&Path>,
) -> (Option<(String, bool)>, bool) {
    if name.is_empty() {
        return (None, false);
    }
    if name == "." || name == ".." {
        return (Some((fl!("name-invalid", filename = name), true)), false);
    }
    if name.contains('/') {
        return (Some((fl!("name-no-slashes"), true)), false);
    }
    let path: PathBuf = parent.join(name);
    if current != Some(path.as_path()) && path.exists() {
        let note = if path.is_dir() {
            fl!("folder-already-exists")
        } else {
            fl!("file-already-exists")
        };
        return (Some((note, true)), false);
    }
    if name.starts_with('.') {
        return (Some((fl!("name-hidden"), false)), true);
    }
    (None, true)
}

#[allow(clippy::too_many_arguments)]
pub fn name_sheet<'a, Message: Clone + 'static>(
    title: String,
    confirm: String,
    name: &str,
    input_id: widget::Id,
    note: Option<(String, bool)>,
    on_input: impl Fn(String) -> Message + 'a,
    submit: Option<Message>,
    cancel: Message,
) -> Element<'a, Message> {
    let mut field = input(String::new(), name)
        .id(input_id)
        .double_click_select_delimiter('.')
        .on_input(on_input);
    if let Some(submit) = submit.clone() {
        field = field.on_submit(move |_| submit.clone());
    }

    let mut sheet = dialog(title)
        .control(field)
        .primary_action(primary_button(confirm).on_press_maybe(submit))
        .secondary_action(secondary_button(fl!("cancel")).on_press(cancel));
    if let Some((text, error)) = note {
        sheet = sheet.note(text, error);
    }
    sheet.into()
}
