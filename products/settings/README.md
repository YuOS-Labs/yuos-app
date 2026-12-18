# Settings

The single `yuos-settings` App combines the native Settings UI with MCP tools
for fifteen management domains: accessibility, AI models, appearance, apps,
audio, Bluetooth, camera, display, desktop windows, location, networking,
power, printers, time and users.
The `*-manager.*` names are tool namespaces, not separate App identities.
The manifest retains feature-specific capability requirements; the OS
authorizes each call.

The native workspace, pages, translations and resources live in
`native/yuos-settings`. Its management clients run as the desktop user and
call the relevant system services; privileged actions remain subject to OS
policy and polkit. See [MODULE.md](MODULE.md) for source navigation and
validation.

```bash
python3 tools/test.py settings
python3 tools/native_build.py settings test
python3 tools/native_build.py settings build
```

See [PROVENANCE.md](PROVENANCE.md) for upstream source and licensing details.
