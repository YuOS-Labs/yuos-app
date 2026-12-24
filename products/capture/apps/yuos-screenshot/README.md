# yuos-screenshot — native Capture MCP

This is the manifest half of [Capture](../../README.md). The complete native
implementation is in `../../native/yuos-screenshot/` and installs to the
unchanged `/usr/bin/yuos-screenshot`.

The App Host selects that fixed root-owned vendor binary with `YUOS_MCP_SERVER=1`.
The SDK validates the manifest/tool/call-context contract. The only MCP tool,
`screenshot.capture`, uses `desktop.capture:screen` and an exact
`fs.write:save_dir` grant. `save_dir` retains its owner-resolved `~/Pictures`
default. Interactive selection and clipboard actions are human-only, never an
MCP output-policy bypass.

The MCP worker runs grim as the logged-in user and returns `{path}`. Capture and
output errors are surfaced.
No Files/Terminal/notification App, borrowed identity, generic command bridge,
live screenshot or state migration is involved.
