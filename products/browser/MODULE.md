# Browser Product

The single `yuos-browser` App owns Helium desktop browsing and 19 MCP tools
across the `search.*`, `web.*` and `browser-attached.*` namespaces. The OS owns
renderer isolation, network authority, credentials and privileged browser
capabilities. Its Web UI switches between search, headless reads and attached
tabs without creating separate App identities.

| Path | Responsibility |
| --- | --- |
| `apps/yuos-browser/app.json` | Unified App identity, permissions and MCP tool contracts |
| `apps/yuos-browser/search_main.py` | Bounded web and image search through the OS browser bridge |
| `apps/yuos-browser/web_main.py`, `web_operations.json` | Headless reads, scraping, screenshots, forms and gated AI summaries |
| `apps/yuos-browser/attached_main.py`, `native_host.py` | Logged-in Helium tab tools, including opening tabs in the running browser, and Native Messaging host |
| `apps/yuos-browser/server.py` | MCP dispatch for all three tool namespaces |
| `apps/yuos-browser/launch.py` | Desktop Helium launcher |
| `extension/` | MV3 service worker, top-frame DOM helpers and Browser AI side panel |
| `web/` | Unified Browser Web UI for search, headless reads and attached tabs |
| `native/helium/` | Pinned Helium source and Linux build scripts for browser-native UI work |
| `native/yuos/` | [Yu Browser downstream patch and build](native/yuos/README.md) for the native AI toolbar and side panel |
| `packaging/yuos-browser-host` | Unprivileged launcher for `apps/yuos-browser/native_host.py` |
| `package.json` | Product-owned staging and test inputs |

Search uses the OS browser bridge with `auto`, Google, DuckDuckGo or Bing
engines; it does not load search-provider credentials. Web reads use the
isolated Helium renderer. Form submission uses its separately authorized HTTP
path. Attached-tab tools use the installed Helium browser and extension; they
never borrow the desktop browser's profile in headless mode.

```bash
python3 tools/test.py browser
python3 tools/stage.py browser --root build/browser-stage
```

Product tests use synthetic fixtures. OS integration tests exercise the
published source through the real worker sandbox and broker.

The App worker accesses rendering through the runtime bridge to `yuosd`; it
receives no browser socket, display, profile or direct network access. A
missing renderer fails explicitly. Screenshots write only to an approved
output path.

`package.json` binds the extension and Native Messaging host assets to the
`yuos-browser` identity. Canonical staging installs the extension at
`/usr/share/yuos/extensions/yuos-agent-browser` and the executable at
`/usr/lib/yuos/yuos-browser-host`. The launcher runs the canonical
`/usr/lib/yuos/apps/yuos-browser/native_host.py` with isolated system Python.
