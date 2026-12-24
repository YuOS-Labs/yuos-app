# Notes Product

Notes with checklists, tables and photos, in folders and OS Workspaces. The
native window, the Agent Web interface and the phone use the same tools and
the same data, so a change on one shows on the others.

| Path | Responsibility |
| --- | --- |
| `apps/yuos-notes/main.py` | SQLite store for notes, folders and images; Workspace links through `yuos_sdk.workspaces`; line-based bridge for the native window |
| `apps/yuos-notes/server.py` | The same functions as MCP tools |
| `editor/` | The rich text editor (ProseMirror) and its Markdown reader and writer; `npm ci && node build.mjs` writes `web/editor.*` |
| `web/` | The interface; `editor.js`, `editor.css` and `editor-licenses.txt` are built files |
| `web/locales/`, `apps/yuos-notes/locales/` | Simplified Chinese for the page and its window, and for the service; see [App language](../../AGENTS.md#app-language) |
| `native/yuos-notes/` | Qt WebEngine window for `web/`, and the MCP entrypoint |

A note is Markdown whose first line is its title. Checklists are `- [ ]` items,
underline is `++text++`, and an image is `![](image:ID)`.

A Workspace holds a note as `app://yuos-notes/note?id=ID`. The OS keeps that
membership; Notes stores no copy of it. `yuos-notes 'app://yuos-notes/note?id=ID'`
opens Notes at a note.

The `recent` desktop widget lists pinned and recent notes through
`yuos-notes.widget_recent`; `yuos-app://yuos-notes/new-note` opens Notes at a
new note.

A change sent with the `revision` it was based on never overwrites a newer one:
the newer text stays and the change becomes a note of its own.

The phone app embeds the same editor. After changing `editor/`, rebuild both:

```bash
node products/notes/editor/build.mjs --phone ../yuos-mobile/components/notes/editorPage.ts
python3 tools/test.py notes
python3 tools/native_build.py notes build --release --install-root build/notes-install
```

To run the window from this checkout, build it and set `YUOS_NOTES_SOURCE` to
the repository root.
