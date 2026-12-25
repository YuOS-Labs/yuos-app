# Calendar Product

Events and tasks. The window, the Agent Web interface, the phone, the desktop
widgets, other Apps and Yu all call the same functions on the same data, so a
change in one shows in the others.

| Path | Responsibility |
| --- | --- |
| `apps/calendar/app.json` | Identity, permissions, tools, objects and widgets |
| `native/yuos-calendar/src/api.rs` | Every tool by name |
| `native/yuos-calendar/src/events.rs`, `repeat.rs`, `ics.rs`, `tasks.rs` | Events, how they repeat, iCalendar text, and tasks |
| `native/yuos-calendar/src/store.rs` | One SQLite database, `calendar.db`, with a version that grows with every change |
| `native/yuos-calendar/src/online/` | Google, Outlook, CalDAV and followed addresses |
| `native/yuos-calendar/src/apps.rs`, `invitations.rs`, `assistant.rs` | Workspaces, Notes and Mail; invitations; Yu |
| `native/yuos-calendar/src/background.rs` | Reminders and syncing, done by whichever process holds the lock |
| `native/yuos-calendar/src/window.rs`, `window/` | The window: Qt WebEngine around `web/` |
| `ui/` | The interface (React and Motion); `npm ci && npm run build` writes `web/app.*`, `web/geist.woff2` and `web/licenses.txt` |
| `web/locales/`, `apps/calendar/locales/` | Simplified Chinese for the page, and for the service; see [App language](../../AGENTS.md#app-language) |

`yuos-calendar` serves the tools. Started any other way it becomes
`yuos-calendar-window`, a program of its own so that the service, which always
runs, doesn't load Qt.

## Data

An event keeps its id for life, also when it moves to another calendar, so
`app://calendar/local-event?id=ID` stays valid in Workspaces, notes and mail.
`app://calendar/task?id=ID` is a task. `yuos-calendar LINK` opens the window at
either, and at `yuos-app://calendar/new-event`, `new-task`, `agenda` and
`tasks`. It also opens `.ics` files and `webcal:` addresses.

Times carry an offset and a whole day is a date; a whole-day event ends on the
day after its last one. A repeating event is one event: its tools take the
`occurrence` that is meant and a `scope` of `this`, `following` or `all`.

`calendar.lists` with the `version` it last returned says whether anything
changed. The page and the phone ask that instead of reading everything again.

What is deleted in the page can be undone for five seconds, and only then goes.
A window that closes before that deletes it on its way out.

The JSON files of the first Calendar are read once and left where they are.

## Accounts

The OS signs in to Google and Microsoft and keeps the tokens; Calendar reads
`GOOGLE_ACCESS_TOKEN` and `MICROSOFT_ACCESS_TOKEN`. A CalDAV password can only
be entered in Calendar's window, and the OS keeps it with Calendar's
credentials.

A change goes to the server first and is stored once the server has taken it.
Outlook lists every occurrence of a series by itself, so its series can be
changed one by one or as a whole, but not from one occurrence on.

## With other Apps

- **Yu** answers in `calendar.ask` with the owner's model. What it wants to
  change comes back as proposals, which the page makes once the owner accepts.
- **Mail** passes on the answers to invitations through the OS, which vouches
  for the mailbox and the organizer: `yuos_sdk.calendar.apply_invitation`.
- **Notes**: `calendar.note` starts a note about an event and links the two.
- **Workspaces**: the OS keeps what belongs to a Workspace. Workspace reads its
  events with `calendar.list` and their `ids`.
- **Other Apps** add events and tasks through `yuos_sdk.calendar`.

## Working on it

```bash
python3 tools/native_build.py calendar build
YUOS_CALENDAR_SOURCE=. build/native-target/debug/yuos-calendar
```

`YUOS_CALENDAR_SOURCE` is the checkout to take the page from. Debug builds also
take `YUOS_DEV_GOOGLE_URL` and `YUOS_DEV_MICROSOFT_URL` in place of the real
services.
