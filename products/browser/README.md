# Browser

The `yuos-browser` App combines the Helium desktop browser with 19 MCP tools
in three namespaces:

- `search.*` searches the web and images through the OS browser bridge, using
  automatic, Google, DuckDuckGo, or Bing selection without search-provider API
  credentials.
- `web.*` reads and renders pages in an isolated Helium process, takes
  screenshots, submits explicitly authorized forms, and provides gated AI
  summaries.
- `browser-attached.*` operates logged-in Helium tabs through the Yu OS Agent
  extension and Native Messaging host.

The desktop browser and headless renderer use the same installed Helium binary
but separate profiles and cookies. The OS controls renderer isolation, page
origins and privileged browser capabilities.
The Web UI switches among these modes under the same App entry.

See [MODULE.md](MODULE.md) for source navigation and product commands.
