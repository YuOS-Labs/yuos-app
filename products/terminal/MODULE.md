# Terminal Product

Own the single `yuos-term` App, its native Terminal UI and the `exec.*`
command tools.
The OS owns process authority, sandbox enforcement, filesystem snapshots and
fixed native desktop activation. Interactive PTYs and the `exec` process
registry remain separate; this source move does not consolidate sessions.

| Path | Responsibility |
| --- | --- |
| `apps/yuos-term/app.json` | Unified App identity and `term.*`/`exec.*` MCP contracts |
| `apps/yuos-term/exec_backend.py` | Bounded capture, script invocation and background process registry |
| `apps/yuos-term/test_main.py` | Scratch isolation, shell scope, execution and service regressions |
| `apps/yuos-term/` | Native descriptor and Terminal tool contracts |
| `native/yuos-term/` | The product around ATerm: name and id, MCP server, desktop entry, icon |
| `native/yuos-term/Cargo.toml` | The pinned ATerm commit, built against the SDK in this repository |
| `native/yuos-term/src/product.rs` | Compiled-in command adapter and New Window (spawns itself) |
| `package.json` | Product-owned staging and test inputs |

The single `yuos-term` identity owns both terminal and command tools; the
`term.*` and `exec.*` tool names, output shapes and `YUOS_DATA_DIR/proc` state
are preserved. Shared environment scrubbing and atomic writes come from
`yuos-sdk`. Native MCP embeds the canonical command backend as a private
library, not an App call; its native adapter uses bounded run and PATH lookup,
never the background registry. The worker's authenticated broker session stays
intact: caller metadata never replaces it or manufactures snapshot authority.
Command children retain environment scrubbing and the native Host
sandbox/grants.

Windows, tabs, PTYs, settings and the agent behind `@` live in ATerm. Change
them there, then move the pinned commit here and refresh `Cargo.lock`:

```bash
python3 tools/native_build.py terminal check   # reports the outdated lock
cd build/terminal-native && cargo generate-lockfile
cp Cargo.lock ../../products/terminal/native/yuos-term/
```

ATerm decides at run time that it is on Yu OS (`/etc/os-release` and `yu`). It
then calls `yuos_sdk::ai::chat_stream`, so credentials, model selection,
consent, budget and audit remain OS-owned. The agent is the same binary, started
by the shell as `yuos-term --agent <id>`; every tab and split has its own
conversation, kept for the terminal session. Shells start without any `YUOS_*`
variable, so `yu` typed by the user runs as a direct user CLI session.
Settings are in `~/.config/yuos-term/config.toml`.

```bash
python3 tools/test.py terminal
python3 tools/stage.py terminal --root build/terminal-stage
python3 tools/native_build.py terminal test
python3 tools/native_build.py terminal build
```

Run on Linux/WSL. Background-process tests use mock processes and temporary
registries; the direct execution regression runs a short-lived Python child.

`--gui` and `--no-daemon` are accepted and ignored. `-e`, `--command` and `--`
stop option scanning; every suffix token stays in the command.
`-w`/`--working-directory` or a plain directory sets where the shell starts.

The native payload now selects one real `bin/yuos-term` for primary GUI and
MCP, with original resources/licenses in the App snapshot. Its legacy command
routes through `yu app yuos-term --gui`, preserving argument boundaries and
Host errors. PTY, argument and resource acceptance remains separate; see
[native payloads](../../docs/native-payloads.md).
