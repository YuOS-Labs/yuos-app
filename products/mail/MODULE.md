# Mail Product

## Responsibility

Own the standalone headless-capable `yuos-mail` App, its six AI business
operations, three-pane Web UI, and desktop launcher assets. Its MCP namespace
remains `email.*`. Yu OS owns privileged App hosting, sandboxed egress, AI
policy/budgets, and signed package installation.

| Path | Responsibility |
| --- | --- |
| `apps/yuos-mail/main.py` | The mail engine: SQLite mailbox, sync, drafts, sending, and every business operation |
| `apps/yuos-mail/transport.py` | One interface over IMAP/SMTP, Gmail, Outlook and the optional `himalaya` CLI; MIME parsing and building |
| `apps/yuos-mail/worker.py` | Background program: keeps accounts in sync while the owner is signed in |
| `apps/yuos-mail/invite.py` | Reads calendar invitations and writes answers |
| `apps/yuos-mail/html_mail.py` | Readable text and images of HTML messages |
| `apps/yuos-mail/ai_helpers.py` | Six AI operations (`summarize`, `smart_reply`, `smart_compose`, `translate`, `triage`, `chat`) |
| `apps/yuos-mail/bridge.py` | The native program's way into the engine: one JSON request, one JSON answer |
| `apps/yuos-mail/server.py`, `apps/yuos-mail/app.json` | Python MCP service and unified App manifest |
| `native/yuos-mail/` | The installed program: mail window, MCP service, command line and background start. `src/service.rs` runs the engine, `src/backend.rs` is what the window asks for, `src/app.rs` and `src/app/compose.rs` hold state, `src/app/view.rs` surfaces, `src/writing.rs` formatting and recipients, `src/page.rs` HTML messages (Blitz, no scripts or network), `i18n/` text |
| `web/` | Bilingual (`zh-CN` / `en`) Web UI with the same design as the native window; `letter.js` cleans and isolates HTML messages |
| `desktop/`, `package.json` | Desktop launcher (`yuos-mail`, `com.yuos.Mail.desktop`, icon) staged into `yuos-app-mail-desktop` |
| `PROVENANCE.md` | First-party provenance and architectural lineage |

Yu Mail runs completely standalone without Thunderbird, X11/Wayland, or an
active Agent loop. The window, the Agent's MCP tools, `yu app yuos-mail` and
the background program all use the mailbox in `$YUOS_DATA_DIR/mail`, so they
always show the same mail. The first start moves the mailbox that Mail kept
while its App id was `email`.

## Sync

`email.sync` exchanges folders, messages, flags, removals, drafts and sent mail
with the account's service. Every service's special folders get the same ids
(`INBOX`, `Drafts`, `Sent`, `Archive`, `Junk`, `Trash`). Mail keeps the newest
50 messages of each folder; `older` adds 50 more, and `email.search` with
`remote` brings matches from the service. A message without `remote_id` exists
only on this computer.

The window starts `yuos-mail --background` once an account exists and adds it
to the owner's startup applications, where it can be turned off. It listens
with IMAP IDLE, or checks every two minutes where the service has none, and
runs a full sync every 15 minutes. New inbox messages publish
`message.received` and notify the owner; a first sync does neither.

Mailbox passwords live in the system credential store under Mail's own
namespace, never in the mailbox file. Google and Microsoft accounts use the
system sign-in. The system's Google sign-in currently grants reading, sending
and drafts only, so moving, starring and marking Gmail messages needs an
account added with an app password.

## Activity message objects

`yuos-mail` declares `mail-message`, `mail-draft`, and `attachment-file` object
types. Its `email.*` tools resolve message and draft IDs, which encode
`[account_id, folder_id, rfc_message_id]` in URL-safe base64, through
`native_message` and `native_draft`.

```bash
yu app yuos-mail accounts
yu app yuos-mail read --account ACCOUNT_ID --id MESSAGE_REFERENCE_ID
yu activity attach-object ACTIVITY_ID --label "Source email" \
  --app yuos-mail --type mail-message --object-id MESSAGE_REFERENCE_ID
```

## Packaging and validation

`yuos-app-mail` (`Architecture: all`) ships the headless `yuos-mail` App and its
signed `web/` interface with zero GUI dependencies. `yuos-app-mail-desktop`
(`Architecture: all`) depends on `yuos-app-mail (= <version>)` and installs
`/usr/bin/yuos-mail`, `/usr/share/applications/com.yuos.Mail.desktop`, and the
product SVG icon without requiring Thunderbird.

From the repository root, run `python3 tools/test.py mail`.

## HTML messages

Both interfaces show the sender's own layout. Neither runs scripts nor loads
anything by itself: `email.message_images` returns the images attached to the
message, and with `remote` also the web images, which the owner allows once per
sender because loading them can tell the sender that the message was opened.
Web images are limited to public addresses, image content types, and 5 MiB per
message. The Web UI runs in a sandbox that cannot open windows, so it copies a
link instead of opening it.

## Desktop widgets

The `unread` desktop widget uses read-only `email.widget_unread`: the inbox
unread count and the eight newest unread subjects. It returns a bounded
declarative snapshot that the OS validates and renders. Each row links to that
message in the native Mail app, and the Compose action opens a new draft.

## The rest of Yu OS

- **Yu AI**: the window uses `yuos_sdk::ai::chat_stream` for summaries, replies,
  triage, events, translation, writing and questions about the whole mailbox.
- **Ask Yu**: `yuos_sdk::ask_yu` hands the open message to the system Agent.
- **Workspace**: `yuos_sdk::workspaces::offer` asks the owner which Workspace
  gets the message. The Workspace App reads mail and saves drafts through its
  declared App calls.
- **Calendar**: with `calendar-write`, the window adds events and tasks.

## Calendar invitations

`email.invite_respond` declares the `calendar-invitations` permission and calls
`yuos_sdk.calendar.apply_invitation` with the message's calendar attachment,
the selected mailbox address, and the message sender as organizer. `response`
is `accept`, `tentative`, or `decline` for requests and omitted for cancels.
The first call returns `{"status":"approval_required","approval_id":...}`;
after the owner chooses Allow Once, repeat the same call with `approval-id`.
Success returns `{"status":"applied","event_id":...,"response":...}`. This tool
never sends RSVP, reads Calendar, or retries an indeterminate outcome.

`email.invite_reply` is the other half: it sends the organizer the answer. The
window's Accept and Maybe buttons send it and then add the event to Calendar;
Decline only sends it.
