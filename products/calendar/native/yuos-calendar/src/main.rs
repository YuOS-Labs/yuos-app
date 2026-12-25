//! The tool server, which also reminds and syncs. Started any other way, it opens the window.

use std::{env, io, os::unix::process::CommandExt, path::PathBuf, process::Command};

use calendar::{api, background};
use serde_json::Value;
use yuos_sdk::mcp::{App, AppError, CallContext, ToolResult};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if env::var("YUOS_MCP_SERVER").as_deref() != Ok("1") {
        return Err(Command::new(window()?).args(env::args_os().skip(1)).exec().into());
    }
    background::start();
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build()?;
    Ok(runtime.block_on(serve())?)
}

/// Beside this program when just built, among the App's resources once installed.
fn window() -> io::Result<PathBuf> {
    let own = env::current_exe()?;
    let built = own.with_file_name("yuos-calendar-window");
    let installed = own.with_file_name("../resources/usr/share/yuos-calendar/yuos-calendar-window");
    Ok(if built.exists() { built } else { installed })
}

async fn serve() -> Result<(), AppError> {
    let mut app = App::from_environment()?;
    for (name, _) in api::TOOLS {
        app.bind_typed(name, move |args: Value, context| answer(name, args, context))?;
    }
    app.serve_stdio().await
}

async fn answer(name: &'static str, mut args: Value, context: CallContext) -> ToolResult {
    // Mail vouches for these about an invitation.
    for fact in ["source_mailbox", "organizer"] {
        if let Some(value) = context.assertion(fact) {
            args[fact] = value.into();
        }
    }
    match tokio::task::spawn_blocking(move || api::call(name, args)).await {
        Ok(Ok(value)) => ToolResult::structured(value).unwrap_or_else(|error| ToolResult::error(error.to_string())),
        Ok(Err(error)) => ToolResult::error(error),
        Err(error) => ToolResult::error(error.to_string()),
    }
}
