// SPDX-License-Identifier: GPL-3.0-only

//! Yu OS standard "name a new item" sheet used for New Folder / New File.

use std::path::{Path, PathBuf};

use cosmic::iced::{Alignment, Length};
use cosmic::{Element, theme, widget};

use crate::fl;

pub fn dialog<'a, Message>() -> cosmic::widget::Dialog<'a, Message> {
    widget::dialog().class(theme::Container::custom(crate::glass::sheet_card))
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

/// Note to show under the field (text, is_error) and whether the name can be created.
pub fn name_status(parent: &Path, name: &str) -> (Option<(String, bool)>, bool) {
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
    if path.exists() {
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

pub fn name_sheet<'a, Message: Clone + 'static>(
    title: String,
    name: &str,
    input_id: widget::Id,
    note: Option<(String, bool)>,
    on_input: impl Fn(String) -> Message + 'a,
    submit: Option<Message>,
    cancel: Message,
) -> Element<'a, Message> {
    let mut input = widget::text_input("", name.to_string())
        .id(input_id)
        .size(13.0)
        .padding([6, 9])
        .style(crate::glass::sheet_input())
        .on_input(on_input);
    if let Some(submit) = submit.clone() {
        input = input.on_submit(move |_| submit.clone());
    }

    let mut body = widget::column::with_capacity(4)
        .spacing(12)
        .push(
            widget::text::text(title)
                .size(14.0)
                .font(cosmic::font::semibold()),
        )
        .push(input);
    if let Some((text, error)) = note {
        body = body.push(
            widget::text::text(text)
                .size(11.5)
                .class(crate::glass::sheet_note(error)),
        );
    }
    body = body.push(
        widget::row::with_capacity(3)
            .spacing(8)
            .align_y(Alignment::Center)
            .push(widget::space::horizontal().width(Length::Fill))
            .push(
                widget::button::custom(widget::text::text(fl!("cancel")).size(13.0))
                    .padding([5, 14])
                    .class(crate::glass::sheet_secondary_button())
                    .on_press(cancel),
            )
            .push(
                widget::button::custom(widget::text::text(fl!("create")).size(13.0))
                    .padding([5, 16])
                    .class(crate::glass::sheet_primary_button())
                    .on_press_maybe(submit),
            ),
    );

    widget::container(body)
        .width(Length::Fixed(340.0))
        .padding(20)
        .class(theme::Container::custom(crate::glass::sheet_card))
        .into()
}
