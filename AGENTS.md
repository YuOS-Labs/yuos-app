# Yu OS Applications

This repository owns application products and explicitly declared shared
capability clients, not the operating system. Read `ARCHITECTURE.md` and the
source group's `MODULE.md` before changing its boundary.

- Keep each product's UI, business implementation, MCP, manifests and tests
  together under `products/<product>/`.
- Keep shared-capability facades under `capabilities/<group>/`, with
  `kind: "shared-capability-client"` in `package.json`. They are not business
  products, new installed identities, or privileged SDK/provider implementations.
- Apps invoke other Apps only through the OS Gateway's mutually declared
  `app_calls`/`app_access` contract. The system Agent retains cross-product
  orchestration. Use the versioned SDK/runtime for controlled OS and AI access.
- Every App uses one authenticated manifest/Host/capability/sandbox model.
  Origin, language, UI and delivery format never confer runtime privilege.
  Identity binds authenticated ownership/session/audit, not business-name
  entitlements. Preserve existing protections until generic replacements and
  regressions are verified; unresolved special integration blocks publication.
- Keep authority, credentials, consent, audit, App Host and system services in
  `YuOS-Labs/Yu-OS`. Do not copy their implementations here.
- Apps must run independently of an active AI Agent, Agent UI or model request.
  Their lifecycle belongs to the OS service `yuosd`, not the AI runtime.
  Root is not a standalone lifecycle bypass. Keep the OS cutover status
  explicit; this contract does not itself complete runtime integration.
- Build against the checked-in `yuos-sdk/rust`, `yuos-sdk/python/src` and
  `shared/rust/toolkit`; never import from a sibling OS checkout.
  Each native App strips its own leading `--gui` selector in GUI mode without
  a shared crate.
  Native preparation resolves only declared shared libraries and product-owned
  inputs; run `python3 tools/native_build.py <product> test` and
  `python3 tools/native_build.py <product> build` for native validation.
- Give every text a person reads in English and Simplified Chinese; see
  [App language](#app-language).
- Preserve upstream licenses, source pins, executable modes and symlinks.
  Build native products on Linux/WSL's Linux filesystem.
- Keep installed identities and permissions unchanged during repository moves.
  Product identity/data migrations are separate, explicit changes.
- Stage explicit paths and preserve unrelated work. Coordinate each completed
  App migration commit with its matching OS consumption/removal commit.
- Releases, release tags, version bumps and platform/App pin adoption require
  explicit owner approval. A request to commit or push source is not permission
  to publish. See [platform publication status](docs/releases.md#platform-publication-status).
- Use existing pytest, Node and upstream native test runners. Do not run the
  entire vendored source tree as a generic Python test suite.
- Declare product Apps and extra tests in `package.json`; add each new product
  to the product CI matrix. Shared capability groups use the separate capability
  matrix and explicit `--capability` test / `--kind capability` stage selection.
  Apps without the default `test_main.py` must explicitly declare an App-local
  test file (for example KV's `apps/kv/test_server.py`). Do not invent a
  production `main.py` or empty test just to satisfy a filename convention.
  GUI-only native Apps with no operations or MCP do not need a Python test
  module; their real native build and managed GUI remain separate requirements.
- Declare shared Python dependencies by source kind, source name, exported
  library name and consuming App IDs. Tests and staging resolve the same export;
  do not add sibling-source imports or copy another parser into an App.
- Declare extra package payloads with product-owned `installed_assets` and
  consuming App IDs. Canonical staging invokes `tools/package_assets.py` once;
  release and fixture builders must not repeat it. Common support remains
  separately staged and separately owned.
- Native App payload/launcher work starts at `tools/native_payload.py`, the
  product's `native_payload` declaration, and `docs/native-payloads.md`.
  Source staging is not a compiled App. Preserve real ELF/resource/license
  bytes, use the existing signer and common Host, and keep unsupported
  resource/argument/authority integration explicitly gated.

```bash
python3 tools/test.py mail
python3 tools/test.py mail calendar
python3 tools/stage.py mail --root build/stage
python3 tools/test.py files --capability document-engine
python3 tools/stage.py document-engine --kind capability --root build/doc-stage
```

These tests do not replace the native product's build or UI acceptance.

Current manifests declare 58 App identities: 53 product App IDs and five
capability App IDs across four groups (28 Agent and 29 desktop). Eleven
messaging connectors, the legacy `gateway-email` App, `widget-rail` and `pkg`
were explicitly retired; do not restore them as source fallbacks. Keep source
completion separate from pending backend/state/identity consolidation or new
UI work. AI Helpers owns only the `summarize` client; other products use SDK AI
directly. Its tests must use isolated synthetic public AI/policy/memory wire
fixtures, never paid/live models or another product's consent/budget.
The Desktop Shell is an OS component built and sealed in `YuOS-Labs/Yu-OS`;
do not restore it here as an App product or build input.

Independent release work starts at [`packaging/MODULE.md`](packaging/MODULE.md)
and [`docs/releases.md`](docs/releases.md). `tools/release.py plan --select ...`
defines the selected package/architecture matrix; release workflows build real
Debian payloads and publish the separate signed App APT channel, never an OS
checkout/build. Preserve one dpkg owner per shared library, the bounded OS
ownership transfer, immutable versions and authenticated metadata freshness.

## App language

Apps come in English and Simplified Chinese (`zh-CN`), and only these two. As
on macOS, the system decides which one an App shows: the language of the
system, or the one the owner chose for this App in Settings › Region &
language. An App has no language setting of its own and picks up a change when
it is opened again. The English text in the source is the key and the fallback.

| Text | Translation |
| --- | --- |
| `app.json` names, descriptions and purposes | `{"en": "…", "zh-CN": "…"}` in place |
| Python | `yuos_sdk.i18n.localized("…")` and `locales/zh-CN.json` beside `app.json` |
| Web page | `localized("…")` and `web/locales/zh-CN.json`; see [Released Web Apps](docs/web-apps.md) |
| libcosmic App | Fluent files in `i18n/en/` and `i18n/zh-CN/`, chosen with `yuos_sdk::i18n::preferred_languages()` |
| WordCraft, PdfCraft | `shared/craft-i18n/locales/zh-hans/` |
| `.desktop` file | `Name[zh_CN]`, `Comment[zh_CN]`, `Keywords[zh_CN]` |

Keep log lines, command-line output and everything else that only the Agent
reads in English.
