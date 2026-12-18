# PdfCraft

PDF reader and editor for Yu OS and its default PDF App, vendored from
[storytold/pdfcraft](https://github.com/storytold/pdfcraft) at `191fa21bd3d35fa2d14e20da9a86fcddbd205493`
(MIT OR Apache-2.0). Upstream icons, `NOTICE` and `ATTRIBUTION.md` are kept;
ArtCraft brand marks are removed as upstream requires for forks.

| Path | Responsibility |
| --- | --- |
| `apps/pdfcraft/app.json` | Installed identity and desktop launch |
| `native/pdfcraft/` | Complete upstream workspace; Yu OS adds the `justfile` installer, skips the Host `--gui` selector in `apps/pdfcraft/src/main.rs` and draws the PdfCraft mark instead of the ArtCraft brand in `crates/ui-egui` |
| `native/LICENSE` | Upstream MIT and Apache-2.0 texts |

Build: `python3 tools/native_build.py pdfcraft build`.
