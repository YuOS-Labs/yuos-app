use std::{future::Future, io, process};

use futures::future::select;

/// Installed Yu OS version from os-release, e.g. `0.1.0 (r20261219.10)`.
pub fn os_version() -> Option<String> {
    let release = std::fs::read_to_string("/etc/os-release").ok()?;
    let version = release
        .lines()
        .find_map(|line| line.strip_prefix("VERSION="))?
        .trim_matches('"');
    Some(match version.split_once('+') {
        Some((base, build)) => format!("{base} ({build})"),
        None => version.to_owned(),
    })
}

/// Normalize the labeling of displays across settings pages.
pub fn display_name(name: &str, model: &str) -> String {
    if name.starts_with("eDP-") || name.starts_with("LVDS-") || name.starts_with("DSI-") {
        fl!("display", "built-in")
    } else if model.trim().is_empty() {
        name.to_owned()
    } else {
        format!("{} ({name})", model.trim())
    }
}

/// Did the person close the password prompt, or enter no valid password?
/// Nothing changed then, and the prompt already told them.
pub fn not_authorized(error: &zbus::Error) -> bool {
    matches!(error, zbus::Error::MethodError(name, ..) if matches!(
        name.as_str(),
        "org.freedesktop.DBus.Error.AccessDenied"
            | "org.freedesktop.DBus.Error.InteractiveAuthorizationRequired"
            | "org.freedesktop.Accounts.Error.PermissionDenied"
    ))
}

/// Spawn a background tasks and forward its messages
pub fn forward_event_loop<M: 'static + Send, T: Future<Output = ()> + Send + 'static>(
    event_loop: impl FnOnce(futures::channel::mpsc::Sender<M>) -> T + Send + 'static,
) -> (tokio::sync::oneshot::Sender<()>, cosmic::Task<M>) {
    let (cancel_tx, cancel_rx) = tokio::sync::oneshot::channel::<()>();

    let task = cosmic::Task::stream(cosmic::iced::stream::channel(1, |emitter| async move {
        select(
            std::pin::pin!(cancel_rx),
            std::pin::pin!(event_loop(emitter)),
        )
        .await;
    }));

    (cancel_tx, task)
}

/// On process failure, return stderr as `String`.
pub fn map_stderr_output(result: io::Result<process::Output>) -> Result<(), String> {
    result.map_err(|why| why.to_string()).and_then(|output| {
        if !output.status.success() {
            Err(String::from_utf8(output.stderr).unwrap_or_default())
        } else {
            Ok(())
        }
    })
}

/// Run a command and return its stdout, or its stderr as the error.
pub fn command_stdout(program: &str, args: &[&str]) -> io::Result<String> {
    let output = process::Command::new(program).args(args).output()?;
    if !output.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Creates a slab with predefined items
#[macro_export]
macro_rules! slab {
    ( $descriptions:ident { $( $txt_id:ident = $txt_expr:expr; )+ } ) => {
        let mut $descriptions = slab::Slab::new();

        $(
            let $txt_id = $descriptions.insert($txt_expr);
        )+
    }
}
