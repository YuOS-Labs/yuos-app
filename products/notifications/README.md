# Notifications

The single `yuos-notifications` App owns the native notification UI and all
four MCP tools: `notify.post`, `notify.close`, `notify.send` and `notify.list`.
The tool names describe actions, not separate App identities.

`notify.post` and `notify.close` use the desktop notification service.
`notify.send` and `notify.list` use the OS Notification Service with their
existing, separately declared capabilities. Durable history, retention,
delivery and DND remain OS-owned.

The Web UI provides send and native-receipt actions under the same App entry.
The native GUI owns `org.freedesktop.Notifications` on the user's session bus.
See [MODULE.md](MODULE.md) for implementation and validation details.

Historical JSON created by the former `notify` App remains in place. It is not
read, imported, rewritten or replayed by the current App and is excluded from
new notification-service lists. The former `notify` App ID is retired; current
calls use the `notify.*` tool namespace under `yuos-notifications`.
