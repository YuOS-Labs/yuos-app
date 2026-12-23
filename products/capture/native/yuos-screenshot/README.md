# yuos-screenshot

Utility for capturing screenshots via XDG Desktop Portal

## Yu OS MCP service

The App Host is the only MCP activation path: it starts
`/usr/bin/yuos-screenshot` with `YUOS_MCP_SERVER=1`. Tool metadata and
capability needs are authoritative in
`../../apps/yuos-screenshot/app.json`, staged beside the generated binary
sources for development. See the [Capture product](../../README.md).

The default native interactive portal UI, localization and notifications remain
unchanged. Non-interactive CLI/MCP captures the entire screen with grim.
Installed paths and portal configuration do not move.
