# Yu Mail (`yuos-mail`)

`yuos-mail` is the authenticated App identity for Yu Mail, serving CLI
commands, `email.*` MCP tools, and the three-pane Web UI (`../../web/`).

## Operations and MCP tools

- **Accounts**: `accounts`, `account_update`, `account_remove`
- **Mailbox**: `folders`, `list`, `search`, `read`, `native_message`,
  `native_draft`, `send`, `draft_save`, `draft_send`, `move`, `mark`, `delete`,
  `batch`, `batch_delete`, `attachment_download`, `message_images`,
  `attachment_file`, `upload`, `sync`
- **Outbox**: `outbox_cancel`, `outbox_send`
- **Folders**: `folder_create`, `folder_rename`, `folder_remove`, `folder_empty`
- **Less mail**: `snooze`, `unsubscribe`, `block`, `rules`, `rule_add`,
  `rule_remove`
- **PGP**: `pgp_keys`, `pgp_create`, `pgp_import`, `pgp_export`, `pgp_remove`
- **Invitations**: `invite_respond` (Calendar), `invite_reply` (the organizer)
- **AI assistance**: `draft`, `summarize`, `smart_reply`, `smart_compose`,
  `translate`, `triage`, `chat`

## Validation

```bash
python3 tools/test.py mail
```
