// SPDX-License-Identifier: GPL-3.0-only

mod app;

use std::path::PathBuf;

use cosmic::app::Settings;
use cosmic::iced::{Limits, Size};

fn main() -> cosmic::iced::Result {
    let args: Vec<String> = std::env::args()
        .skip(1)
        .skip_while(|arg| arg == "--gui")
        .collect();
    let sticky = args
        .windows(2)
        .find(|w| w[0] == "--sticky")
        .map(|w| PathBuf::from(&w[1]));

    let settings = if sticky.is_some() {
        Settings::default()
            .antialiasing(true)
            .client_decorations(true)
            .size(Size::new(340.0, 360.0))
            .size_limits(Limits::NONE.min_width(240.0).min_height(220.0))
            .default_text_size(13.5)
    } else {
        Settings::default()
            .antialiasing(true)
            .client_decorations(true)
            .size(Size::new(980.0, 640.0))
            .size_limits(Limits::NONE.min_width(680.0).min_height(460.0))
            .default_text_size(13.5)
    };
    cosmic::app::run::<app::NotesApp>(settings, app::Flags { sticky })
}
