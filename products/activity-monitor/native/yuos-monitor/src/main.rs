// SPDX-License-Identifier: GPL-3.0-only

mod app;
mod charts;
mod localize;
mod mcp;
mod theme;

use cosmic::app::Settings;
use cosmic::iced::{Limits, Size};

fn main() -> cosmic::iced::Result {
    if std::env::var("YUOS_MCP_SERVER").as_deref() == Ok("1") {
        if let Err(error) = mcp::run() {
            eprintln!("yuos-monitor MCP error: {error}");
            std::process::exit(1);
        }
        return Ok(());
    }
    localize::localize();
    let mut settings = Settings::default()
        .antialiasing(true)
        .client_decorations(true)
        .size(Size::new(1080.0, 700.0))
        .size_limits(Limits::NONE.min_width(820.0).min_height(520.0));
    settings = settings.default_text_size(13.0);
    cosmic::app::run::<app::MonitorApp>(settings, ())
}
