# Yu OS Apps

Application products and shared-capability clients for [Yu OS](https://github.com/YuOS-Labs/Yu-OS). Apps own their UI, business logic, MCP, manifests, resources, and tests; the OS owns runtime authority, credentials, consent, and system services.

## Products

- **Core:** [Mail](products/mail/README.md) · [Calendar](products/calendar/README.md) · [Files](products/files/README.md) · [Browser](products/browser/README.md) · [Terminal](products/terminal/README.md) · [Launcher](products/launcher/README.md) · [Editor](products/editor/README.md)
- **System:** [Settings](products/settings/README.md) · [Store](products/store/README.md) · [Security](products/security/README.md) · [Diagnostics](products/diagnostics/README.md) · [Maintenance](products/maintenance/README.md) · [Storage](products/storage/README.md) · [Backup and Recovery](products/backup-recovery/README.md) · [Containers](products/containers/README.md) · [Events and Audit](products/events-audit/README.md)
- **Desktop:** [Capture](products/capture/README.md) · [Clipboard](products/clipboard/README.md) · [Notifications](products/notifications/README.md) · [Notification Delivery](products/notification-delivery/README.md) · [Media Player](products/media-player/README.md) · [Home Integration](products/home-integration/README.md) · [Workspace](products/workspace/README.md)
- **Craft Office:** [WordCraft](products/wordcraft/README.md) · [GridCraft](products/gridcraft/README.md) · [DeckCraft](products/deckcraft/README.md) · [PdfCraft](products/pdfcraft/README.md)
- **Messaging clients:** [Discord, Telegram, Slack, and WhatsApp](products/messaging-channels/README.md)
- **More Apps:** [Activity Monitor](products/activity-monitor) · [Clock](products/clock) · [Notes](products/notes) · [Voice Memos](products/voice-memos)

Shared-capability clients are separate from business products: [Document Engine](capabilities/document-engine/MODULE.md), [Storage SDK](capabilities/storage-sdk/MODULE.md), [HTTP](capabilities/http/MODULE.md), and [AI Helpers](capabilities/ai-helpers/MODULE.md).

## Development

See [AGENTS.md](AGENTS.md) for development, [ARCHITECTURE.md](ARCHITECTURE.md) for system boundaries, and [docs/releases.md](docs/releases.md) for packaging and releases. Third-party Store submissions are covered in [submissions/README.md](submissions/README.md).

## Source and attribution

Products that include upstream code document its source, pinned revision,
license and attribution in their product README or `PROVENANCE.md`. Each
product retains its applicable license and notices.
