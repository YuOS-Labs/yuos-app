//! The first program of an App that is made of a Web page and Rust.
//!
//! It serves the tools that `app.json` declares. Started any other way it becomes the App's second
//! program, its window; see `yuos-window`. They are apart so that the tools, which may always run,
//! don't load Qt.

use std::{
    env,
    os::unix::process::CommandExt,
    path::PathBuf,
    process::{Command, exit},
};

use serde_json::Value;
use yuos_sdk::mcp::{App, AppError, ToolResult};

pub type Result<T> = std::result::Result<T, String>;

pub fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// The path in a `file:` address.
pub fn decoded(address: &str) -> String {
    let (mut bytes, mut rest) = (Vec::with_capacity(address.len()), address.as_bytes());
    while let [first, after @ ..] = rest {
        let code = after.get(..2).filter(|_| *first == b'%').and_then(|code| std::str::from_utf8(code).ok());
        let byte = code.and_then(|code| u8::from_str_radix(code, 16).ok());
        bytes.push(byte.unwrap_or(*first));
        rest = if byte.is_some() { &after[2..] } else { after };
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Serves `tools`, the names that `answer` knows, or becomes the window.
pub fn main(program: &str, tools: &[&'static str], answer: fn(&str, Value) -> Result<Value>) {
    let done = if env::var("YUOS_MCP_SERVER").as_deref() == Ok("1") {
        serve(tools, answer)
    } else {
        window_program(program).and_then(|window| Err(text(Command::new(window).args(env::args_os().skip(1)).exec())))
    };
    if let Err(error) = done {
        eprintln!("{program}: {error}");
        exit(1);
    }
}

/// Beside this program when just built, among the App's resources once installed.
fn window_program(program: &str) -> Result<PathBuf> {
    let own = env::current_exe().map_err(text)?;
    let built = own.with_file_name(format!("{program}-window"));
    let installed = own.with_file_name(format!("../resources/usr/share/{program}/{program}-window"));
    Ok(if built.exists() { built } else { installed })
}

fn serve(tools: &[&'static str], answer: fn(&str, Value) -> Result<Value>) -> Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().map_err(text)?;
    let serving = async {
        let mut app = App::from_environment()?;
        for &name in tools {
            app.bind_typed(name, move |args: Value, _| async move {
                match tokio::task::spawn_blocking(move || answer(name, args)).await {
                    Ok(Ok(value)) => ToolResult::structured(value).unwrap_or_else(|error| ToolResult::error(text(error))),
                    Ok(Err(error)) => ToolResult::error(error),
                    Err(error) => ToolResult::error(text(error)),
                }
            })?;
        }
        app.serve_stdio().await
    };
    runtime.block_on(serving).map_err(|error: AppError| text(error))
}
