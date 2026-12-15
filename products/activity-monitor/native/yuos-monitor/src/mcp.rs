// SPDX-License-Identifier: GPL-3.0-only

use std::sync::Arc;

use async_trait::async_trait;
use serde_json::{Value, json};
use yuos_sdk::mcp::{App, CallContext, Tool, ToolResult};
use yuos_sdk::process::{self, Signal};

fn parse_signal(name: &str) -> Result<Signal, String> {
    match name {
        "term" => Ok(Signal::Term),
        "kill" => Ok(Signal::Kill),
        "int" => Ok(Signal::Int),
        "stop" => Ok(Signal::Stop),
        "cont" => Ok(Signal::Cont),
        "hup" => Ok(Signal::Hup),
        other => Err(format!("unsupported signal: {other}")),
    }
}

fn handle_tool(name: &str, input: Value) -> Result<Value, String> {
    match name {
        "monitor.summary" => {
            let snap = process::snapshot(None).map_err(|e| e.to_string())?;
            Ok(json!({
                "cpu": snap.cpu,
                "memory": snap.memory,
                "disk": snap.disk,
                "network": snap.network,
                "energy": snap.energy,
                "gpu": snap.gpu,
                "process_count": snap.processes.len(),
            }))
        }
        "monitor.processes" => {
            let sort_by = input.get("sort_by").and_then(Value::as_str).unwrap_or("cpu");
            let query = input
                .get("query")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_lowercase())
                .filter(|s| !s.is_empty());
            let limit = input.get("limit").and_then(Value::as_u64).unwrap_or(25).clamp(1, 200) as usize;
            let snap = process::snapshot(None).map_err(|e| e.to_string())?;
            let mut procs = snap.processes;
            if let Some(ref q) = query {
                procs.retain(|p| p.name.to_lowercase().contains(q) || p.cmdline.to_lowercase().contains(q));
            }
            match sort_by {
                "memory" => procs.sort_by(|a, b| b.rss_bytes.cmp(&a.rss_bytes)),
                "disk_write" => procs.sort_by(|a, b| b.io_write_bytes.cmp(&a.io_write_bytes)),
                "pid" => procs.sort_by(|a, b| a.pid.cmp(&b.pid)),
                _ => procs.sort_by(|a, b| b.cpu_pct.total_cmp(&a.cpu_pct)),
            }
            let total = procs.len();
            procs.truncate(limit);
            Ok(json!({"total": total, "processes": procs}))
        }
        "monitor.kill" => {
            let pid = input.get("pid").and_then(Value::as_u64).ok_or("pid is required")?;
            if pid == 0 || pid > u32::MAX as u64 {
                return Err("pid must be a valid positive integer".into());
            }
            let sig_name = input.get("signal").and_then(Value::as_str).unwrap_or("term");
            let sig = parse_signal(sig_name)?;
            process::signal(pid as u32, sig).map_err(|e| e.to_string())?;
            Ok(json!({"pid": pid, "signal": sig.as_str(), "sent": true}))
        }
        _ => Err(format!("unknown tool: {name}")),
    }
}

struct MonitorTool(&'static str);

#[async_trait]
impl Tool for MonitorTool {
    fn name(&self) -> &'static str {
        self.0
    }

    async fn handle(&self, input: Value, context: CallContext) -> ToolResult {
        if let Err(error) = context.check_cancelled() {
            return ToolResult::error(error.to_string());
        }
        let op = self.0;
        match tokio::task::spawn_blocking(move || handle_tool(op, input)).await {
            Ok(Ok(val)) => ToolResult::structured_with_text(val.clone(), val.to_string())
                .unwrap_or_else(|e| ToolResult::error(e.to_string())),
            Ok(Err(e)) => ToolResult::error(e),
            Err(e) => ToolResult::error(e.to_string()),
        }
    }
}

pub fn run() -> Result<(), String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    rt.block_on(async {
        let mut app = App::from_environment().map_err(|e| e.to_string())?;
        for name in ["monitor.summary", "monitor.processes", "monitor.kill"] {
            app.bind(Arc::new(MonitorTool(name))).map_err(|e| e.to_string())?;
        }
        app.serve_stdio().await.map_err(|e| e.to_string())
    })
}
