//! How far the App is with what it is doing, for its icon in the Dock.
//!
//! The Dock reads the `com.canonical.Unity.LauncherEntry` signal, which other docks know as well.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use zbus::zvariant::Value;

static SIGNALS: LazyLock<UnboundedSender<(String, Option<u8>)>> = LazyLock::new(|| {
    let (sender, mut receiver) = unbounded_channel::<(String, Option<u8>)>();
    tokio::spawn(async move {
        let Ok(bus) = zbus::Connection::session().await else {
            return;
        };
        while let Some((uri, percent)) = receiver.recv().await {
            let details = HashMap::from([
                ("progress-visible", Value::from(percent.is_some())),
                ("progress", Value::from(f64::from(percent.unwrap_or(0)) / 100.0)),
            ]);
            _ = bus
                .emit_signal(
                    None::<&str>,
                    "/com/canonical/Unity/LauncherEntry",
                    "com.canonical.Unity.LauncherEntry",
                    "Update",
                    &(uri, details),
                )
                .await;
        }
    });
    sender
});

/// Shows `progress`, from 0 to 1, on the icon of the App, or nothing. Another call with the same
/// progress does nothing. Must run inside the Tokio runtime, as every `update` does.
pub fn set_progress(app_id: &str, progress: Option<f32>) {
    static SHOWN: Mutex<Option<u8>> = Mutex::new(None);
    let percent = progress.map(|progress| (progress.clamp(0.0, 1.0) * 100.0) as u8);
    let mut shown = SHOWN.lock().unwrap();
    if *shown != percent {
        *shown = percent;
        _ = SIGNALS.send((format!("application://{app_id}.desktop"), percent));
    }
}
