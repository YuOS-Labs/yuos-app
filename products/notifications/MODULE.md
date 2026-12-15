# Notifications Product

| Path | Responsibility |
| --- | --- |
| `apps/yuos-notifications/app.json` | Unified App identity and four MCP tools: `notify.post`, `notify.close`, `notify.send` and `notify.list` |
| `apps/yuos-notifications/test_main.py` | Manifest/tool contract regressions |
| `web/` | English/Chinese send and native-receipt UI under the same authenticated App entry |
| `native/yuos-notifications/src/app.rs` | Layer Shell banner layout, popup timers, configuration and presentation |
| `native/yuos-notifications/src/mcp.rs` | `notify.post`/`notify.close` call `org.freedesktop.Notifications` Notify/CloseNotification on the session bus |
| `native/yuos-notifications/src/subscriptions/` | Freedesktop server (owns `org.freedesktop.Notifications`), sender-bound numeric handles and panel interaction |
| `native/yuos-notifications/cosmic-notifications-config/` | Private product preferences and existing storage schema |
| `native/yuos-notifications/cosmic-notifications-util/` | Private notification, markup and image presentation implementation |
| `native/yuos-notifications/src/presentation.rs` | App-owned adaptation to the OS-defined rendering/preferences contract |
| `native/yuos-notifications/src/presentation/images.rs` | App-owned theme lookup, bounded raster/vector preparation and normalized pixels/masks |
| `native/yuos-notifications/test/unit/` | UI model/timers and sender ownership |
| `native/yuos-notifications/examples/notification-presentation-fixture.rs` | Headless use of the real native subscription on an explicit private bus |
| `package.json` | Complete standalone workspace, separately built private packages and installed descriptor |

The config/util libraries remain private App implementation; they are no
longer exported for OS compilation. The OS owns the lightweight versioned
`yuos-notification-presentation` contract in the public SDK artifact. The App
converts its existing markup, image and action behavior to bounded records
over the OS-controlled presentation resource and shell descriptor. Legacy
private interfaces remain explicit compatibility-fixture inputs, not an
unconfined production fallback. No unrelated renderer is imposed.

The new preference methods map only to the existing `do_not_disturb` key.
They preserve product defaults, reject malformed updates before writes and
leave anchor/count/timeout/theme settings untouched. This remains the existing
additional popup mute, not OS durable DND policy. No preference/data migration,
permission store or installation acknowledgement is introduced. The new
contract has explicit text/image limits and reports projection failure rather
than returning empty success or an App-provided host path.

The image wire accepts only decoded RGBA8 or symbolic alpha masks, at most
512 by 512 and 1 MiB when materialized. Theme names are resolved here rather
than passed through to an OS decoder. Raster input is limited to 1 MiB encoded,
4096 per dimension and 4,194,304 source pixels before pixel decode; output is
downsampled as needed. Decoder allocation limits are additional best-effort
controls, not a hard App memory/CPU quota or a substitute for Host isolation.
SVG input is uncompressed UTF-8 without DTDs, with 4096 XML nodes, bounded
geometry and at most 16 embedded raster images. External file/URI references
and nested encoded SVG are rejected explicitly; approved embedded rasters
are decoded/normalized here before rendering. Symbolic SVGs become alpha
masks, and regular SVGs retain their colors. The panel never decodes these
source formats. Vector snapshots preserve the existing square icon viewport
and non-square SVG cropping instead of stretching the artwork. A genuinely
missing theme icon retains the former no-icon
presentation with a specific warning; corrupt/excessive images are errors.
Resource images are snapshots at projection time; symbolic foreground color
still follows the OS theme and inherited button/icon state at render time.

The authoritative Notification Service, owner/App identity, consent, audit,
SQLite history, retention, DND, channel preferences and delivery leases/retries
remain in `yuos`. The native App, like upstream COSMIC Notifications, owns
`org.freedesktop.Notifications` on the user's session bus and never reads the
core database or duplicates durable state. External freedesktop presentations remain untrusted and do not gain authority
from hints or display labels. The original preference schema remains private
to App HOME; no owner configuration mount or implicit legacy import is
introduced. Historical JSON from the former `notify` App is preserved in
place and excluded from new service lists, not imported or replayed. The
`notify.*` tool names are now served by the single `yuos-notifications`
identity; each tool retains its declared capability checks. Other
authenticated Apps may use the OS service with their own explicit
capabilities. See [README.md](README.md) for current and historical interfaces.

Run on Linux/WSL from the repository root:

```sh
python3 tools/test.py notifications
python3 tools/native_build.py notifications test
python3 tools/native_build.py notifications build
```

The native unit tests exercise presentation, configuration and sender
ownership using fixtures; they do not establish interactive visual acceptance.
Standard builds use the existing companion and stdin transport from verified
published platform 0.2.1, never a sibling OS source dependency or new pin.

`native_payload` prepares the real `bin/yuos-notifications` as the signed
primary/MCP entry with original licenses and all installer resources.
The legacy primary command enters the common Host. Like upstream COSMIC
Notifications, the GUI owns `org.freedesktop.Notifications` on the session bus,
renders markup and shows non-default actions.
See [native payloads](../../docs/native-payloads.md).

Notifications has no CLI argument parser: ordinary argv, including `--gui`,
`--help` and `--version`, remains ignored rather than becoming a new option
grammar or a harmless GUI-free command. No unused normalization dependency is
added. The existing MCP-first branch remains the private no-desktop command
mode. Ordinary argv remains ignored rather than becoming a new option grammar.
