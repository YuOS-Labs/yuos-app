# Yu OS Apps

Application products and shared-capability clients for [Yu OS](https://github.com/YuOS-Labs/Yu-OS). Apps own their UI, business logic, MCP, manifests, resources, and tests; the OS owns runtime authority, credentials, consent, and system services.

## Products

- **Core:** [Mail](products/mail/README.md) · [Calendar](products/calendar/README.md) · [Files](products/files/README.md) · [Browser](products/browser/README.md) · [Terminal](products/terminal/README.md) · [Launcher](products/launcher/README.md) · [Editor](products/editor/README.md)
- **System:** [Settings](products/settings/README.md) · [Store](products/store/README.md) · [Security](products/security/README.md) · [Diagnostics](products/diagnostics/README.md) · [Maintenance](products/maintenance/README.md) · [Storage](products/storage/README.md) · [Backup and Recovery](products/backup-recovery/README.md) · [Containers](products/containers/README.md) · [Events and Audit](products/events-audit/README.md)
- **Desktop:** [Capture](products/capture/README.md) · [Clipboard](products/clipboard/README.md) · [Notifications](products/notifications/README.md) · [Notification Delivery](products/notification-delivery/README.md) · [Media Player](products/media-player/README.md) · [Home Integration](products/home-integration/README.md) · [Workspace](products/workspace/README.md)
- **Craft Office:** [WordCraft](products/wordcraft/README.md) · [GridCraft](products/gridcraft/README.md) · [DeckCraft](products/deckcraft/README.md)
- **Messaging clients:** [Discord, Telegram, Slack, and WhatsApp](products/messaging-channels/README.md)
- **More Apps:** [Activity Monitor](products/activity-monitor) · [Clock](products/clock) · [Notes](products/notes) · [Voice Memos](products/voice-memos)

Shared-capability clients are separate from business products: [Document Engine](capabilities/document-engine/MODULE.md), [Storage SDK](capabilities/storage-sdk/MODULE.md), [HTTP](capabilities/http/MODULE.md), and [AI Helpers](capabilities/ai-helpers/MODULE.md).

## Development

Read [ARCHITECTURE.md](ARCHITECTURE.md) and [AGENTS.md](AGENTS.md) before making changes. Product and capability tests are scoped:

```bash
python3 tools/test.py mail calendar
python3 tools/test.py files --capability document-engine
python3 tools/test.py --capability storage-sdk
python3 tools/test.py --capability http
python3 tools/test.py --capability ai-helpers
```

See each product's README for its native build and UI requirements. For release and packaging guidance, see [docs/releases.md](docs/releases.md) and [submissions/README.md](submissions/README.md).

## Craft Office licenses

These are pinned upstream sources, not official ArtCraft releases. Their upstream licenses and notices are preserved:

| App | Upstream revision | License |
| --- | --- | --- |
| [WordCraft](products/wordcraft/native/wordcraft) | [0600244](https://github.com/storytold/wordcraft/tree/0600244e11d454020ce0e836a6922d190ab8d492) | [MIT](products/wordcraft/native/wordcraft/LICENSE-MIT) or [Apache-2.0](products/wordcraft/native/wordcraft/LICENSE-APACHE) |
| [GridCraft](products/gridcraft/native/gridcraft) | [6230613](https://github.com/storytold/gridcraft/tree/623061303f437ed91124d44fb1a092b3aeeb18ac) | [MIT](products/gridcraft/native/gridcraft/LICENSE-MIT) or [Apache-2.0](products/gridcraft/native/gridcraft/LICENSE-APACHE) |
| [DeckCraft](products/deckcraft/native/deckcraft) | [c405f40](https://github.com/storytold/deckcraft/tree/c405f4005f61c3f914d9abedd8eb870f5de6a92c) | [MIT](products/deckcraft/native/deckcraft/LICENSE-MIT) or [Apache-2.0](products/deckcraft/native/deckcraft/LICENSE-APACHE) |

ArtCraft logos and marks are excluded; see each product's attribution files.
