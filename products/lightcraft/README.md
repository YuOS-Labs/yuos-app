# LightCraft

Non-destructive photo library and raw developer for Yu OS, vendored from
[storytold/lightcraft](https://github.com/storytold/lightcraft) at
`b1df612eb5b8cbdba92a900ff37c9f363af0aab9` (MIT OR Apache-2.0). Upstream
licenses, notices, attribution and assets are retained.

| Path | Responsibility |
| --- | --- |
| `apps/lightcraft/app.json` | Installed identity, desktop launch and MCP tools |
| `native/lightcraft/` | Complete upstream workspace; Yu OS adds the FHS installer, Host `--gui` handling and in-process headless MCP entry |
| `native/LICENSE` | Upstream MIT license text |

Build: `python3 tools/native_build.py lightcraft build`.
