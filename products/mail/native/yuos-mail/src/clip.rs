// SPDX-License-Identifier: GPL-3.0-only

//! What the owner pastes into a letter or drops on it.

use cosmic::iced::clipboard::mime::AllowedMimeTypes;
use percent_encoding::percent_decode_str;
use std::borrow::Cow;
use std::convert::Infallible;

#[derive(Clone, Debug)]
pub enum Clip {
    Files(Vec<String>),
    Text(String),
    /// A PNG picture.
    Picture(Vec<u8>),
}

impl AllowedMimeTypes for Clip {
    fn allowed() -> Cow<'static, [String]> {
        // Spreadsheets offer a picture of their cells too, so text comes first.
        [
            "text/uri-list",
            "text/plain;charset=utf-8",
            "UTF8_STRING",
            "text/plain",
            "image/png",
        ]
        .map(String::from)
        .to_vec()
        .into()
    }
}

impl TryFrom<(Vec<u8>, String)> for Clip {
    type Error = Infallible;

    fn try_from((data, kind): (Vec<u8>, String)) -> Result<Self, Infallible> {
        if kind == "image/png" {
            return Ok(Self::Picture(data));
        }
        let text = String::from_utf8_lossy(&data).into_owned();
        let files: Vec<String> = text
            .lines()
            .filter_map(|line| line.trim().strip_prefix("file://"))
            .map(|path| percent_decode_str(path).decode_utf8_lossy().into_owned())
            .filter(|path| path.starts_with('/'))
            .collect();
        Ok(if kind == "text/uri-list" && !files.is_empty() {
            Self::Files(files)
        } else {
            Self::Text(text)
        })
    }
}
