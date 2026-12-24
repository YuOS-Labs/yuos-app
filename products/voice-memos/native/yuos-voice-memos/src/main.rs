// SPDX-License-Identifier: GPL-3.0-only

mod app;
mod localize;
mod mcp;

use cosmic::app::Settings;
use cosmic::iced::{Limits, Size};

fn main() -> cosmic::iced::Result {
    localize::localize();
    if std::env::var("YUOS_MCP_SERVER").as_deref() == Ok("1") {
        if let Err(error) = mcp::run() {
            eprintln!("yuos-voice-memos MCP error: {error}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let _args: Vec<String> = std::env::args()
        .skip(1)
        .skip_while(|arg| arg == "--gui")
        .collect();
    let settings = Settings::default()
        .antialiasing(true)
        .client_decorations(true)
        .size(Size::new(920.0, 600.0))
        .size_limits(Limits::NONE.min_width(680.0).min_height(440.0))
        .default_text_size(13.5);
    cosmic::app::run::<app::VoiceMemosApp>(settings, ())
}
