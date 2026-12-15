# Files

The `yuos-files` App provides filesystem and document-search MCP tools under
the `fs.*`, `docs.*` and `files.*` namespaces. The filesystem tools support
bounded text/binary reads, metadata, search and reviewed file plans.
Preparation creates private drafts and real diffs without writing target
files; applying a plan requires explicit confirmation and exact OS file
authority. Object references and effect/recovery declarations are metadata,
not existence, permission or rollback guarantees. See
[the plan contract and platform requirements](MODULE.md#reviewed-file-plans-and-object-metadata).

Document search, indexing, status and configuration use Recoll and the
owner's existing `~/.recoll` state, with `YUOS_OWNER_HOME` supplied by the OS
host. Recoll remains an external system dependency; its background index
service is OS-owned. The product does not duplicate that service or add
semantic search.

The complete native `yuos-files` UI, file-chooser library and
`yuos-files-applet` companion now live under `native/yuos-files`.
Their source, assets, localization, licenses and original locked toolkit
graph are preserved. UI and MCP share embedded filesystem/Recoll business
libraries, shared multi-format document parsing and the SDK AI gate, never
another App. Native reveal launches the `com.yuos.Files` desktop entry with
`gtk4-launch`.
Metadata explicitly requires the sibling tag directory read scope; summary
memory uses only `self:yuos-files`, not another App's namespace.

The shared parser is staged into `yuos-app-files` as `yuos_files.document`
for the separate Document Engine capability client. Native binaries embed it at build time.
SDK/runtime libraries are system-owned and no mutable product script is
loaded at runtime. Existing native hot-path file operations, thumbnail caches,
and settings are not consolidated with MCP metadata. Recoll still owns its
existing index. Files and the Document Engine capability client retain
separate identities and grants; this move does not migrate user data or claim
visual acceptance.

```bash
python3 tools/test.py files
python3 tools/native_build.py files test
python3 tools/native_build.py files build
```

The native runner selects the two workspace packages in separate Cargo calls,
matching the upstream justfile without unifying the companion's
`desktop-applet` feature into the main Files executable.
The native workspace build includes both executables.

See [MODULE.md](MODULE.md) for source navigation and commands. Development
depends on the pinned OS SDK/runtime and shared libraries, not a sibling checkout.
Search also requires the `rg` executable (`sudo apt-get install ripgrep` on
Debian/Ubuntu), including when running the product's search regressions.
