# Launcher

The single `yuos-launcher` App provides the native Launcher UI and five
`launcher.*` MCP tools for listing, finding and opening desktop entries,
recent files and running applications. The native UI and MCP tools share this
App identity.

The product owns catalog parsing, search and recent-file logic. The OS
authorizes desktop launch; the App never executes desktop `Exec=` commands
directly. See [MODULE.md](MODULE.md) for source navigation and validation.

See [MODULE.md](MODULE.md) for responsibilities and commands.
