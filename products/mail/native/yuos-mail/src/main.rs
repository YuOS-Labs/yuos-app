// SPDX-License-Identifier: GPL-3.0-only

mod app;
mod assistant;
mod backend;
mod clip;
mod glass;
mod icons;
mod localize;
mod mcp;
mod page;
mod panes;
mod prefs;
mod service;
mod time;
mod writing;

use cosmic::app::Settings;
use cosmic::iced::{Limits, Size};

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let command = std::env::var("YUOS_COMMAND").unwrap_or_default();
    let result = if std::env::var("YUOS_MCP_SERVER").as_deref() == Ok("1") {
        mcp::run()
    } else if arguments.iter().any(|argument| argument == "--background") {
        Err(service::run_worker().to_string())
    } else if yuos_sdk::gui::is_gui_launch()
        || (command.is_empty()
            && arguments
                .iter()
                .all(|argument| argument == "--gui" || is_link(argument)))
    {
        open_window(arguments)
    } else {
        run_command()
    };
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

/// `yu app yuos-mail <operation>`.
fn run_command() -> Result<(), String> {
    let mut app = yuos_sdk::app::App::new();
    for name in service::operation_names()? {
        let operation = name.clone();
        app = app.command(&name, move |arguments| {
            Ok(service::operation(&operation, &arguments))
        });
    }
    app.run().map_err(|error| error.to_string())
}

fn is_link(argument: &str) -> bool {
    ["app://", "yuos-app://", "mailto:"]
        .iter()
        .any(|scheme| argument.starts_with(scheme))
}

fn open_window(arguments: Vec<String>) -> Result<(), String> {
    localize::localize();
    let flags = app::Flags {
        link: arguments.into_iter().find(|argument| is_link(argument)),
    };
    let settings = Settings::default()
        .antialiasing(true)
        .client_decorations(true)
        .size(Size::new(1080.0, 680.0))
        .size_limits(Limits::NONE.min_width(760.0).min_height(480.0))
        .default_text_size(14.0);
    cosmic::app::run_single_instance::<app::MailApp>(settings, flags)
        .map_err(|error| error.to_string())
}
