// SPDX-License-Identifier: GPL-3.0-only

//! Text the owner writes: light Markdown formatting, recipients and `mailto:` links.

use crate::backend::Contact;
use crate::glass;
use cosmic::Theme;
use cosmic::iced::Font;
use cosmic::iced::core::text::Highlighter;
use cosmic::iced::core::text::highlighter::Format;
use cosmic::iced::widget::text_editor::{Action, Content, Edit, Motion};
use pulldown_cmark::{Event, Options, Parser, Tag, html};
use std::ops::Range;
use std::sync::Arc;

/// The text as HTML when it uses formatting, so plain messages stay plain.
pub fn formatted(text: &str) -> Option<String> {
    let mut used = false;
    let events: Vec<_> = Parser::new_ext(text, Options::ENABLE_STRIKETHROUGH)
        .map(|event| {
            used |= matches!(
                event,
                Event::Start(
                    Tag::Strong
                        | Tag::Emphasis
                        | Tag::Strikethrough
                        | Tag::List(_)
                        | Tag::Link { .. }
                )
            );
            match event {
                Event::SoftBreak => Event::HardBreak,
                Event::Html(raw) | Event::InlineHtml(raw) => Event::Text(raw),
                event => event,
            }
        })
        .collect();
    used.then(|| {
        let mut output = String::new();
        html::push_html(&mut output, events.into_iter());
        output
    })
}

pub fn paste(content: &mut Content, text: String) {
    content.perform(Action::Edit(Edit::Paste(Arc::new(text))));
}

fn step_left(content: &mut Content, count: usize) {
    for _ in 0..count {
        content.perform(Action::Move(Motion::Left));
    }
}

/// Put `mark` around the selection, or take it away again.
pub fn emphasize(content: &mut Content, mark: &str) {
    let Some(chosen) = content.selection().filter(|text| !text.is_empty()) else {
        paste(content, mark.repeat(2));
        step_left(content, mark.len());
        return;
    };
    let inner = chosen
        .strip_prefix(mark)
        .and_then(|text| text.strip_suffix(mark));
    let text = inner.map_or_else(|| format!("{mark}{chosen}{mark}"), str::to_string);
    paste(content, text);
}

pub fn link(content: &mut Content) {
    let chosen = content.selection().unwrap_or_default();
    if chosen.starts_with("https://") || chosen.starts_with("http://") {
        paste(content, format!("[]({chosen})"));
        step_left(content, chosen.chars().count() + 3);
    } else {
        paste(content, format!("[{chosen}](https://)"));
        step_left(content, 1);
    }
}

pub fn list(content: &mut Content) {
    match content.selection().filter(|text| !text.is_empty()) {
        Some(chosen) => {
            let lines: Vec<_> = chosen.lines().map(|line| format!("- {line}")).collect();
            paste(content, lines.join("\n"));
        }
        None => {
            content.perform(Action::Move(Motion::Home));
            paste(content, "- ".into());
            content.perform(Action::Move(Motion::End));
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Markup {
    Mark,
    Strong,
    Emphasis,
    Link,
}

/// Formatted stretches of one line, in order.
fn markup(line: &str) -> Vec<(Range<usize>, Markup)> {
    let mut found = Vec::new();
    let mut at = 0;
    if line.trim_start().starts_with("- ") {
        let start = line.len() - line.trim_start().len();
        found.push((start..start + 1, Markup::Mark));
        at = start + 2;
    }
    while let Some(offset) = line[at..].find(['*', '[']) {
        let start = at + offset;
        let rest = &line[start..];
        if rest.starts_with('[') {
            if let Some(middle) = rest.find("](")
                && let Some(end) = rest[middle..].find(')')
            {
                found.push((start..start + 1, Markup::Mark));
                found.push((start + 1..start + middle, Markup::Link));
                found.push((start + middle..start + middle + end + 1, Markup::Mark));
                at = start + middle + end + 1;
                continue;
            }
            at = start + 1;
            continue;
        }
        let (mark, kind) = if rest.starts_with("**") {
            ("**", Markup::Strong)
        } else {
            ("*", Markup::Emphasis)
        };
        let inner = start + mark.len();
        match line[inner..].find(mark) {
            Some(length) if length > 0 && !line[inner..].starts_with(' ') => {
                found.push((start..inner, Markup::Mark));
                found.push((inner..inner + length, kind));
                found.push((inner + length..inner + length + mark.len(), Markup::Mark));
                at = inner + length + mark.len();
            }
            _ => at = inner,
        }
    }
    found
}

/// Shows formatting while the owner writes.
pub struct Formatting(usize);

impl Highlighter for Formatting {
    type Settings = ();
    type Highlight = Markup;
    type Iterator<'a> = std::vec::IntoIter<(Range<usize>, Markup)>;

    fn new((): &()) -> Self {
        Self(0)
    }

    fn update(&mut self, (): &()) {}

    fn change_line(&mut self, line: usize) {
        self.0 = self.0.min(line);
    }

    fn highlight_line(&mut self, line: &str) -> Self::Iterator<'_> {
        self.0 += 1;
        markup(line).into_iter()
    }

    fn current_line(&self) -> usize {
        self.0
    }
}

pub fn format(markup: &Markup, theme: &Theme) -> Format<Font> {
    let font = match markup {
        Markup::Strong => Some(cosmic::font::semibold()),
        Markup::Emphasis => Some(Font {
            style: cosmic::iced::font::Style::Italic,
            ..cosmic::font::default()
        }),
        _ => None,
    };
    let color = match markup {
        Markup::Mark => Some(glass::secondary(theme).scale_alpha(0.55)),
        Markup::Link => Some(glass::ACCENT),
        _ => None,
    };
    Format { color, font }
}

/// The recipient being typed: everything after the last comma.
fn unfinished(field: &str) -> (&str, &str) {
    let at = field.rfind(',').map_or(0, |comma| comma + 1);
    (&field[..at], field[at..].trim())
}

/// People that fit the recipient being typed.
pub fn suggestions<'a>(contacts: &'a [Contact], field: &str) -> Vec<&'a Contact> {
    let (finished, typed) = unfinished(field);
    let typed = typed.to_lowercase();
    if typed.is_empty()
        || contacts
            .iter()
            .any(|person| typed.contains(&person.address.to_lowercase()))
    {
        return Vec::new();
    }
    contacts
        .iter()
        .filter(|person| {
            (person.name.to_lowercase().contains(&typed)
                || person.address.to_lowercase().contains(&typed))
                && !finished.contains(&person.address)
        })
        .take(5)
        .collect()
}

/// The field with the typed recipient replaced by a chosen person.
pub fn complete(field: &str, person: &Contact) -> String {
    let (finished, _) = unfinished(field);
    let space = if finished.is_empty() { "" } else { " " };
    let name = person.name.replace('"', "");
    if name.is_empty() {
        format!("{finished}{space}{}, ", person.address)
    } else if name.contains([',', '.', '@', '(', ')', ';', ':']) {
        format!("{finished}{space}\"{name}\" <{}>, ", person.address)
    } else {
        format!("{finished}{space}{name} <{}>, ", person.address)
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct MailTo {
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub subject: String,
    pub body: String,
}

pub fn mailto(link: &str) -> MailTo {
    let decode = |text: &str| {
        percent_encoding::percent_decode_str(text)
            .decode_utf8_lossy()
            .into_owned()
    };
    let address = link.trim_start_matches("mailto:");
    let (to, fields) = address.split_once('?').unwrap_or((address, ""));
    let mut letter = MailTo {
        to: decode(to),
        ..MailTo::default()
    };
    for (name, value) in fields.split('&').filter_map(|field| field.split_once('=')) {
        let value = decode(value);
        match name.to_ascii_lowercase().as_str() {
            "cc" => letter.cc = value,
            "bcc" => letter.bcc = value,
            "subject" => letter.subject = value.replace(['\r', '\n'], " "),
            "body" => letter.body = value.replace("\r\n", "\n"),
            _ => {}
        }
    }
    letter
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_formatted_text_becomes_html() {
        assert_eq!(formatted("Hello,\nsee you at 5 * 3.\n\n-- \nMe"), None);
        assert_eq!(
            formatted("a **b**\nc <i>").as_deref(),
            Some("<p>a <strong>b</strong><br />\nc &lt;i&gt;</p>\n")
        );
    }

    #[test]
    fn markup_ranges_cover_marks_and_text() {
        assert_eq!(
            markup("王 **重要** [a](b)"),
            [
                (4..6, Markup::Mark),
                (6..12, Markup::Strong),
                (12..14, Markup::Mark),
                (15..16, Markup::Mark),
                (16..17, Markup::Link),
                (17..21, Markup::Mark),
            ]
        );
        assert!(markup("2 * 3 * 4").is_empty());
    }

    #[test]
    fn mailto_fields_are_decoded() {
        assert_eq!(
            mailto("mailto:a@x.org?subject=Hi%20there&cc=b@x.org&body=1%0D%0A2"),
            MailTo {
                to: "a@x.org".into(),
                cc: "b@x.org".into(),
                subject: "Hi there".into(),
                body: "1\n2".into(),
                ..MailTo::default()
            }
        );
    }
}
