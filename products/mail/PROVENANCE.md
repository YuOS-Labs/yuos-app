# Mail Source Provenance

`products/mail/` is a first-party standalone Yu OS application covered by the
repository root [LICENSE](../../LICENSE).

The historical vendored Mozilla/Thunderbird source tree and XPI extension were
retired and removed in favor of a lightweight, headless-capable Python/SQLite
mailbox engine (`apps/yuos-mail/`), brokered-first IMAP/SMTP and optional
[pimalaya/himalaya](https://github.com/pimalaya/himalaya) CLI compatibility,
plus a first-party three-pane Web UI (`web/`) and desktop launcher (`desktop/`).
The App ID is `yuos-mail`; mailbox MCP tools use the `email.*` namespace.

The native window's line icons (`native/yuos-mail/src/icons.rs`) follow
[Lucide](https://lucide.dev) (ISC). In `native/yuos-mail/res/brands/` and its copy
`web/brands/`, the QQ
and iCloud glyphs come from [Simple Icons](https://simpleicons.org) (CC0 1.0);
the other tiles are drawn for this App. Provider names and logos are trademarks
of their owners and only identify the mail service being connected.

HTML messages in the native window are laid out by
[Blitz](https://github.com/DioxusLabs/blitz) (MIT OR Apache-2.0), which includes
Stylo (MPL-2.0).
