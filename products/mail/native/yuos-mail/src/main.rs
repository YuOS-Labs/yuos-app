// SPDX-License-Identifier: GPL-3.0-only

mod app;
mod backend;
mod glass;
mod localize;

use cosmic::app::Settings;
use cosmic::iced::{Limits, Size};
use std::os::unix::process::CommandExt;

fn exec_mcp_server() -> ! {
    let app_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().and_then(|p| p.parent()).map(|p| p.to_path_buf()))
        .unwrap_or_else(|| std::path::PathBuf::from("/usr/lib/yuos/apps/yuos-mail"));
    let script = app_dir.join("server.py");
    let py_path = format!("/usr/lib/yuos/python:{}", app_dir.display());
    let err = std::process::Command::new("/usr/bin/python3")
        .args(["-I", "-B"])
        .arg(&script)
        .current_dir(&app_dir)
        .env("PYTHONPATH", py_path)
        .env("YUOS_BIN", "/usr/local/bin/yu")
        .env("YUOS_KERNEL_BIN", "/usr/local/bin/yu")
        .exec();
    eprintln!("yuos-mail MCP exec failed: {err}");
    std::process::exit(127);
}

fn main() -> cosmic::iced::Result {
    if std::env::var("YUOS_MCP_SERVER").as_deref() == Ok("1") {
        exec_mcp_server();
    }
    localize::localize();
    let open_uri = std::env::args()
        .skip(1)
        .find(|arg| arg.starts_with("app://") || arg.starts_with("yuos-app://"));

    let mut settings = Settings::default()
        .antialiasing(true)
        .client_decorations(true)
        .size(Size::new(1080.0, 680.0))
        .size_limits(Limits::NONE.min_width(760.0).min_height(480.0));
    settings = settings.default_text_size(14.0);
    cosmic::app::run::<app::MailApp>(settings, open_uri)
}
