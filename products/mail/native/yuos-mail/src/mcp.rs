// SPDX-License-Identifier: GPL-3.0-only

use serde_json::Value;
use yuos_sdk::mcp::{App, ToolResult};

use crate::service;

const TOOLS: &[&str] = &[
    "email.widget_unread",
    "email.accounts",
    "email.account_update",
    "email.account_remove",
    "email.folders",
    "email.folder_create",
    "email.folder_rename",
    "email.folder_remove",
    "email.folder_empty",
    "email.list",
    "email.search",
    "email.read",
    "email.native_message",
    "email.native_draft",
    "email.send",
    "email.outbox_cancel",
    "email.outbox_send",
    "email.draft_save",
    "email.draft_send",
    "email.move",
    "email.mark",
    "email.delete",
    "email.batch",
    "email.batch_delete",
    "email.snooze",
    "email.unsubscribe",
    "email.block",
    "email.rules",
    "email.rule_add",
    "email.rule_remove",
    "email.pgp_keys",
    "email.pgp_create",
    "email.pgp_import",
    "email.pgp_export",
    "email.pgp_remove",
    "email.invite_reply",
    "email.invite_respond",
    "email.attachment_download",
    "email.attachment_file",
    "email.upload",
    "email.message_images",
    "email.sync",
    "email.draft",
    "email.summarize",
    "email.smart_reply",
    "email.smart_compose",
    "email.translate",
    "email.triage",
    "email.chat",
];

pub fn run() -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    runtime.block_on(async {
        let mut app = App::from_manifest(service::manifest_path()).map_err(|e| e.to_string())?;
        let declared = service::tool_names()?
            .into_iter()
            .collect::<std::collections::HashSet<_>>();
        let bound = TOOLS
            .iter()
            .map(|name| (*name).to_string())
            .collect::<std::collections::HashSet<_>>();
        if declared != bound {
            return Err("Yu Mail MCP tool names do not match the Rust bindings".into());
        }
        for &name in TOOLS {
            app.bind_typed::<Value, _, _>(name, move |input, context| async move {
                if let Err(error) = context.check_cancelled() {
                    return ToolResult::error(error.to_string());
                }
                match tokio::task::spawn_blocking(move || service::tool(name, input)).await {
                    Ok(Ok(value)) => ToolResult::structured(value)
                        .unwrap_or_else(|error| ToolResult::error(error.to_string())),
                    Ok(Err(error)) => ToolResult::error(error),
                    Err(error) => ToolResult::error(error.to_string()),
                }
            })
            .map_err(|error| error.to_string())?;
        }
        app.serve_stdio().await.map_err(|error| error.to_string())
    })
}
