# Yu Mail (`yuos-mail`)

`yuos-mail` is the authenticated App identity for Yu Mail, serving CLI
commands, `email.*` MCP tools, and the three-pane Web UI (`../../web/`).

## Operations and MCP tools

- **Mailbox**: `accounts`, `folders`, `list`, `search`, `read`,
  `native_message`, `native_draft`, `send`, `draft_save`, `draft_send`, `move`,
  `attachment_download`, `message_images`, `attachment_file`, `sync`
- **AI assistance**: `draft`, `summarize`, `smart_reply`, `smart_compose`,
  `translate`, `triage`, `chat`

## Validation

```bash
python3 tools/test.py mail
```
