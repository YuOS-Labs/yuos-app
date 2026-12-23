# Capture Product

| Path | Responsibility |
| --- | --- |
| `apps/yuos-screenshot/app.json` | One MCP tool, fixed native identity and separate screen/output grants |
| `web/` | English and Simplified Chinese Host views for a new non-interactive capture and the latest 20 completed responses on that page |
| `native/yuos-screenshot/src/main.rs` | Original interactive/modal/notify CLI: xdg-desktop-portal Screenshot via ashpd, non-interactive capture with grim, save into Pictures, `org.freedesktop.Notifications` Notify |
| `native/yuos-screenshot/src/mcp.rs` | MCP tool: the same non-interactive grim capture |
| `native/yuos-screenshot/src/localize.rs` | Original embedded notifications in 72 locales |
| `native/yuos-screenshot/test/unit/` | CLI, argument validation and localization regressions |
| `native/yuos-screenshot/test/support/portal.rs` | Fixture-only private D-Bus portal; no display or live capture |
| `package.json` | Descriptor, native source and payload declarations |

The original standalone ashpd/zbus/Tokio graph, release profile and lock remain
independent of the shell toolkit. This crate has no libcosmic renderer,
file-chooser dependency, bundled font or optional Cargo feature to substitute.
SDK bindings come from the checked-in `yuos-sdk/rust`.
Generated inputs belong under `build/capture-native`, not another checkout.

The Web interface uses the browser's language and inherits the Host theme.
Its mode tiles do not enable region, window or clipboard capture. It calls
the existing screenshot tool exactly once per submission with, if supplied,
an authorized absolute output directory.
The view does not manage native window controls, request additional grants,
preview files, or persist response history.

The App runs as the logged-in user. Like upstream COSMIC Screenshot, the
interactive CLI asks xdg-desktop-portal (`org.freedesktop.portal.Screenshot`)
for the image and keeps the portal's own destination/clipboard choice. The
non-interactive CLI and MCP run `/usr/bin/grim`, which Hyprland's portal backend
also runs, and write `Screenshot_<date>.png` into the chosen directory
(default: XDG Pictures). They do not use the portal: it keeps its own screen
permission and would ask the owner again after Yu OS has allowed the App.
`--notify` calls `org.freedesktop.Notifications.Notify`
on the session bus with the original localized text, icon, transient hint and
five-second timeout.

From the repository root on Linux/WSL:

```sh
python3 tools/test.py capture
python3 tools/native_build.py capture test
python3 tools/native_build.py capture build
```

Capture and notifications need a real desktop session.

The native payload binds both declared surfaces to real
`bin/yuos-screenshot`, retaining resources/licenses. Its compatibility
command enters `yu app yuos-screenshot --gui`, never the ELF directly.
The native Clap parser consumes one leading Host selector only in GUI mode,
preserving its original defaults, boolean/value syntax, save-path bytes,
help/version, errors and MCP-first ordering. CLI early exits precede localization;
MCP retains its existing localization initialization. The focused parser filter is
`native_gui_argv_` in `test/unit/main.rs`.
This does not establish physical portal/display, installed-package or whole
native acceptance; see [native payloads](../../docs/native-payloads.md).
