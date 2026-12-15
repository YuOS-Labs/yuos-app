//! MCP notifications check the Yu OS `ui.notify` App permission, then call
//! `org.freedesktop.Notifications` on the session bus.

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{Value, json};
use yuos_sdk::mcp::{App, AppError, CallContext, Tool, ToolResult};
use zbus::zvariant;

#[zbus::proxy(
    interface = "org.freedesktop.Notifications",
    default_service = "org.freedesktop.Notifications",
    default_path = "/org/freedesktop/Notifications"
)]
trait Notifications {
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: &[&str],
        hints: HashMap<&str, zvariant::Value<'_>>,
        expire_timeout: i32,
    ) -> zbus::Result<u32>;

    fn close_notification(&self, id: u32) -> zbus::Result<()>;
}

fn default_sender() -> String {
    "Yu OS Agent".into()
}
fn default_icon() -> String {
    "com.yuos.Notifications".into()
}
fn default_expiry() -> i32 {
    -1
}

#[derive(Deserialize)]
struct Post {
    summary: String,
    #[serde(default)]
    body: String,
    #[serde(default = "default_sender")]
    app_name: String,
    #[serde(default = "default_icon")]
    icon: String,
    #[serde(default = "default_expiry")]
    expire_ms: i32,
    #[serde(default)]
    transient: bool,
}

#[derive(Deserialize)]
struct Close {
    id: String,
}

async fn os_notification_service(payload: Value) -> Result<Value, String> {
    let body = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
    let deadline = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_millis() as u64
        + 10_000;
    let bin = std::env::var("YUOS_KERNEL_BIN").unwrap_or_else(|_| "/usr/local/bin/yu".into());
    tokio::task::spawn_blocking(move || {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let mut child = Command::new(&bin)
            .args([
                "__notifications",
                "request",
                "--request-stdin",
                "--deadline",
                &deadline.to_string(),
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("spawn {bin}: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(&body).map_err(|e| e.to_string())?;
        }
        let output = child.wait_with_output().map_err(|e| e.to_string())?;
        let value: Value = serde_json::from_slice(&output.stdout).map_err(|e| {
            format!(
                "notification service decode failed: {e}: {}",
                String::from_utf8_lossy(&output.stderr)
            )
        })?;
        if !output.status.success() || value.get("error").is_some() {
            return Err(value
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("notification service failed")
                .to_string());
        }
        Ok(value)
    })
    .await
    .map_err(|e| e.to_string())?
}

async fn request(name: &str, input: Value) -> Result<Value, String> {
    if name == "notify.send" {
        let message = input
            .get("message")
            .and_then(Value::as_str)
            .ok_or("message is required")?;
        if message.trim().is_empty() || message.chars().count() > 4000 {
            return Err("message must contain 1..4000 non-blank characters".into());
        }
        let urgent = input.get("urgent").and_then(Value::as_bool).unwrap_or(false);
        return os_notification_service(json!({"action": "send", "message": message, "urgent": urgent})).await;
    }
    if name == "notify.list" {
        let limit = input.get("limit").and_then(Value::as_i64).unwrap_or(20);
        if !(1..=100).contains(&limit) {
            return Err("limit must be 1..100".into());
        }
        return os_notification_service(json!({"action": "list", "limit": limit})).await;
    }
    // Notification ids are bound to the D-Bus connection that posted them.
    static CONNECTION: tokio::sync::OnceCell<zbus::Connection> =
        tokio::sync::OnceCell::const_new();
    let connection = CONNECTION
        .get_or_try_init(zbus::Connection::session)
        .await
        .map_err(|e| e.to_string())?;
    let proxy = NotificationsProxy::new(connection).await.map_err(|e| e.to_string())?;
    if name == "notify.post" {
        let post: Post = serde_json::from_value(input).map_err(|e| e.to_string())?;
        let app_name = if post.app_name.is_empty() { default_sender() } else { post.app_name };
        let hints = HashMap::from([("transient", zvariant::Value::Bool(post.transient))]);
        let id = proxy
            .notify(&app_name, 0, &post.icon, &post.summary, &post.body, &[], hints, post.expire_ms)
            .await
            .map_err(|e| e.to_string())?;
        Ok(json!({"id": id.to_string()}))
    } else {
        let close: Close = serde_json::from_value(input).map_err(|e| e.to_string())?;
        let id = close.id.parse::<u32>().map_err(|e| format!("invalid notification id: {e}"))?;
        proxy.close_notification(id).await.map_err(|e| e.to_string())?;
        Ok(json!({"closed": true}))
    }
}

struct NotificationTool(&'static str);

#[async_trait]
impl Tool for NotificationTool {
    fn name(&self) -> &'static str {
        self.0
    }

    async fn handle(&self, input: Value, context: CallContext) -> ToolResult {
        if let Err(error) = context.check_cancelled() {
            return ToolResult::error(error.to_string());
        }
        tokio::select! {
            biased;
            _ = context.cancelled() => ToolResult::error("notification call cancelled"),
            result = request(self.0, input) => match result {
                Ok(value) => ToolResult::text(value.to_string()),
                Err(error) => ToolResult::error(error),
            },
        }
    }
}

pub(crate) fn run() -> anyhow::Result<()> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let mut app = App::from_environment()?;
            if app.id() != "yuos-notifications" {
                return Err(AppError::Manifest(
                    "Notifications requires the yuos-notifications identity".into(),
                ));
            }
            for name in ["notify.post", "notify.close", "notify.send", "notify.list"] {
                app.bind(Arc::new(NotificationTool(name)))?;
            }
            app.serve_stdio().await
        })
        .map_err(|error| anyhow::anyhow!("MCP server exited: {error}"))
}
