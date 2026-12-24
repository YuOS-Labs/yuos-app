// SPDX-License-Identifier: GPL-3.0-only

mod app;
mod localize;
mod mcp;
mod ringer;
mod state;

use cosmic::app::Settings;
use cosmic::iced::{Limits, Size};

fn main() -> cosmic::iced::Result {
    localize::localize();
    if std::env::var("YUOS_MCP_SERVER").as_deref() == Ok("1") {
        if let Err(error) = mcp::run() {
            eprintln!("yuos-clock MCP error: {error}");
            std::process::exit(1);
        }
        return Ok(());
    }
    ringer::start();
    let _args: Vec<String> = std::env::args()
        .skip(1)
        .skip_while(|arg| arg == "--gui")
        .collect();
    let settings = Settings::default()
        .antialiasing(true)
        .client_decorations(true)
        .size(Size::new(760.0, 560.0))
        .size_limits(Limits::NONE.min_width(580.0).min_height(440.0))
        .default_text_size(13.5);
    cosmic::app::run::<app::ClockApp>(settings, ())
}
