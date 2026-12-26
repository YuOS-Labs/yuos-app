//! Terminal's compiled-in command library.

use std::io::{self, Write};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

const BACKEND: &str = include_str!("../exec_backend.py");
const BRIDGE: &str = include_str!("../product_bridge.py");

pub fn command(operation: &str, arguments: Value) -> io::Result<Value> {
    let backend = serde_json::to_string(BACKEND)?;
    let bridge = serde_json::to_string(BRIDGE)?;
    let mut child = Command::new("/usr/bin/python3")
        .args(["-I", "-c", &format!(
            "import sys,os,json,types\n\
             sys.path[:0] = ['/usr/lib/yuos/python']\n\
             os.environ['YUOS_BIN'] = '/usr/local/bin/yu'\n\
             os.environ['YUOS_KERNEL_BIN'] = '/usr/local/bin/yu'\n\
             backend = types.ModuleType('terminal_commands')\n\
             backend.__file__ = '/usr/lib/yuos/apps/yuos-term/embedded.py'\n\
             exec(compile({backend}, '<terminal-commands>', 'exec'), backend.__dict__)\n\
             exec(compile({bridge}, '<terminal-bridge>', 'exec'))\n"
        )])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn()?;
    let request = serde_json::to_vec(&json!({
        "operation": operation, "arguments": arguments,
    }))?;
    let input = child.stdin.take().expect("piped input");
    let (output, written) = std::thread::scope(|scope| {
        let writer = scope.spawn(move || {
            let mut input = input;
            input.write_all(&request)
        });
        let output = child.wait_with_output();
        let written = writer.join().unwrap_or_else(|_| Err(io::Error::other("input writer panicked")));
        (output, written)
    });
    let output = output?;
    let value: Value = serde_json::from_slice(&output.stdout).map_err(|error| {
        io::Error::other(format!("Terminal helper: {error}: {}", String::from_utf8_lossy(&output.stderr)))
    })?;
    if !output.status.success() {
        return Err(io::Error::other(value["error"].as_str().unwrap_or("Terminal helper failed")));
    }
    written?;
    Ok(value)
}

/// Open another Terminal window.
pub fn open(cwd: Option<&str>) -> io::Result<()> {
    let mut command = Command::new(std::env::current_exe()?);
    if let Some(cwd) = cwd {
        command.args(["--working-directory", cwd]);
    }
    command.env_remove("YUOS_MCP_SERVER").stdin(Stdio::null()).spawn()?;
    Ok(())
}
