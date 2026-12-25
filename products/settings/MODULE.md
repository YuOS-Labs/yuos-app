# Settings Product

Own the single `yuos-settings` App, its native UI and 107 MCP tools across
fifteen management domains. The `*-manager.*` names are tool namespaces, not
separate App identities. The domain implementations remain organized under
`apps/yuos-settings/managers/`; each tool retains its declared capability
requirements. The complete native workspace and resources also live here.
Native presentation is cards on plain white, or neutral grey in dark mode, with
the system blue for what is on or chosen. Only the sidebar has icons. Pages are
made of the parts in `src/widget/mod.rs` and `src/theme.rs`: a row that opens
something ends in a chevron, a row that does something is blue text, and what a
page reports shows as `notice` or `nothing`. What moves (the highlight of the
sidebar and of segments, switches, sliders, steppers and pages that open) comes
from the toolkit in `shared/rust/toolkit`, which stands still under Reduce motion. The
sidebar follows the macOS System Settings groups: General holds About,
Software Update, Storage, Date & Time, Language & Region, Login Items, Sharing
and Backup. These presentation choices do not write owner preferences or add
device authority; all settings still use their existing authenticated clients
and error states.
The native Settings window runs as the logged-in user and, like upstream COSMIC
Settings, talks directly to the standard services; polkit authorizes privileged
changes for the local active session. Desktop preferences are the user's own
cosmic-config files (`com.yuos.*` IDs). Network, Wi-Fi and VPN use
NetworkManager over D-Bus with the NetworkManager secret agent for password
prompts; adding or editing a profile opens `nm-connection-editor`, and VPN
import, username and fallback-cipher changes use `nmcli`. Bluetooth uses BlueZ
(`org.bluez`), starts it through its D-Bus name and enables a disabled
`bluetooth.service` with `systemctl`. Sound uses
PipeWire. Power reads UPower, sets profiles through power-profiles-daemon (or
system76-power), and saves AC/battery lid-close and power-button choices in `com.yuos.Idle`;
the Hyprland session config performs the selected action. Accessibility uses AT-SPI, the
COSMIC accessibility Wayland protocol and the Settings Daemon config. Date,
time zone and NTP use
timedated, and the automatic time zone switch `yu __system-settings`; the
language, the region and the login keyboard layout use localed; the hostname
uses hostnamed. The first preferred language is the system language. Users use
AccountsService, which asks for the current password to change the person's own
and for an administrator's password otherwise. Closing a password prompt leaves
the setting as it was and is not shown as an error. Displays read Hyprland's JSON monitor IPC and apply monitor tables through
Lua IPC, preserving exact refresh rates. Arrangement dragging edits a fitted
preview only; Apply commits the layout in one IPC request, with timed confirmation
and rollback. Confirmed arrangements are saved in `~/.config/hypr/yuos-monitors.lua`
and loaded by the user's `hyprland.lua` at login. Layouts must be non-overlapping
and edge-connected so the pointer can reach every screen. Built-in displays and
external model/connector names use stable matching numbers. Scale/resolution
confirmation still restores the previous settings. The selected main display is
persisted by connector name in the Shell's `quiet-desktop.json` preference; if
that output is unavailable, the first enabled output is used until it returns.
File choosers use the xdg-desktop-portal; selected files are read and written
with ordinary file APIs. Errors show the service's own D-Bus/CLI error text.

The OS-started system Settings window changes lasting App choices through the
private GUI broker. The Applications page shows only choices the OS supports,
binds changes to the displayed App revision, and reloads the actual state
after a change. The shared MCP client cannot submit these owner decisions.
Exact secret and icon-file authority remain separate requirements.

**Users → Sign-in** sets greetd automatic login through `yu __system-settings`
(`yuos-desktop-login`). **General → Software Update** refreshes and lists updates and
downloads them as a prepared offline update through PackageKit; **Restart and
install** calls PackageKit `Offline.Trigger("reboot")` and logind `Reboot`.
The automatic update/restart policy also uses `yu __system-settings`. These
controls are not exposed through MCP.

**Agent → AI Budget** uses the same protected Settings transport
to show the owner's confirmed aggregate App AI usage and edit the monthly
limit in whole units (0 is unlimited). Usage storage, alerts and enforcement
stay in the OS; this page does not change Activity or system Agent budgets
and is not an MCP operation.

**Notifications** uses the protected Settings transport to
edit the owner's notification channels and scheduled quiet hours. Quiet-hour
times are stored and displayed in UTC; durable DND remains separate from
temporary popup mute. The switches of the apps that have notified are kept in the
Shell's `quiet-desktop.json`. One that was muted for a while on its notification
is off and says until when; turning it on ends that. The menu of a notification
opens this page as `notifications/<app>`, with that app first.

Pages declared through `pages/extra.rs` read live state on entry and apply
each change immediately. Desktop behaviour is written to the shell's
`~/.config/caelestia/shell.json`, which the shell watches.

The default themes in `resources/default_schema` fill windows with plain white
and neutral grey. A saved theme that still has the blue of earlier versions is
built again with these when Settings starts; other colours are kept. Auto
in Appearance only saves the choice; the desktop shell switches at sunrise and
sunset.

`yuos-settings --set-wallpaper IMAGE` validates and imports the image into
`~/.local/share/yuos/wallpapers`, registers it in the wallpaper page's custom
images, persists the background choice and updates the shell's watched path.
It exits after applying, without opening Settings. The saved copy is independent
of the original file and duplicate imports reuse the same content-based name.

**Power & battery → Battery** shows capacity health, cycle count and status
from `/sys/class/power_supply`, controls hardware charge limits (`100%`,
Surface `Smart Charging`, `80%`) on both Power and Battery pages through
`yu __system-settings`, and sets the shell's low-battery warning level
and charger toasts.

**Lock Screen** shows the idle lock time, toggles lock before sleep
and the audio inhibitor in the shell configuration, and locks through logind.

**Desktop → Widgets & Alerts** controls the desktop clock, the volume and
brightness indicator and the shell's status alerts.

**Displays → Night light** writes `~/.config/hypr/yuos-night-light.{json,frag,lua}`, adds one `-- yuos-night-light` loader line to the user `hyprland.lua`, and applies it live with Hyprland IPC `eval`. The Lua script sets `decoration.screen_shader` and checks the 19:00–07:00 schedule every minute.

**General → Storage** reads `lsblk`: the startup disk as Yu OS, then drives mounted under `/media`, `/run/media` or `/mnt` by volume label ("Untitled drive" without one), each with a usage bar. System partitions and mount paths are never shown. The Trash row shows its size, and `gio trash --empty` empties it.

**Printers** lists CUPS queues from `lpstat`, sets the user default printer with `lpoptions -d`, prints the CUPS test page with `lp`, and opens `system-config-printer` to add printers.

**Privacy & Security → Device security** reports Secure Boot (`mokutil --sb-state`), TPM (`/sys/class/tpm`), root disk encryption (`lsblk` crypt layer), AppArmor and kernel lockdown, and checks firmware updates with `fwupdmgr get-updates --json`.

**Network → Firewall** generates an inbound-blocking nftables ruleset (optionally allowing SSH and AirDrop on `awdl0`), installs it as `/etc/nftables.conf` with `pkexec`, and enables or disables `nftables.service`. Rows of every generic page now apply off the UI thread, so password prompts do not freeze Settings.

**Online Accounts** shows whether Google and Microsoft are connected (`GOOGLE_REFRESH_TOKEN`/`MICROSOFT_REFRESH_TOKEN` in credential namespace `default`). Sign in opens `yuos-term -e yu credential oauth-login <provider>` through Hyprland; Sign out revokes the access and refresh tokens. Open Mail launches Yu Mail for IMAP/SMTP accounts.

**General → Sharing** turns remote login on or off with `pkexec systemctl enable|disable --now ssh` and shows the `ssh user@address` command for each IPv4 address.

**Privacy & Security** sets GTK file history (`org.gnome.desktop.privacy` `remember-recent-files` and `recent-files-max-age`) and clears `recently-used.xbel` and the thumbnail cache.

**General → Backup** rsyncs the home folder (excluding cache and Trash) to `Yu OS Backup/<user>` on a mounted external drive, shows the last backup time, runs on demand, and can enable a daily `yuos-backup.timer` systemd user timer.

**Sound → System sounds** turns desktop event sounds and the startup sound on or off; the shell (`services/Sounds.qml`) skips playback while `~/.config/yuos/sounds-off` or `startup-sound-off` exists.

**Accessibility → Motion** has Reduce motion: it writes `~/.config/hypr/yuos-reduce-motion.lua` (`animations.enabled`), loads it from the user `hyprland.lua`, applies it live through Hyprland eval, and sets shell `appearance.anim.durations.scale` to 0.

**Accessibility → Text size** offers 90–150%: it sets shell `appearance.font.scale` (fixed shell text sizes follow it) and GTK `text-scaling-factor`.

**Agent → Decision model** is a separate local model page. The system-launched
Settings window reads, saves, tests and resets the owner's Decision selection
through the closed OS Settings interface. The App does not read the owner's
configuration file or run inference inside the sandbox.

**Agent → Speech to text** uses the OS model catalog. Its installed state
includes model files in the active owner's default user model directory, while
the system-level Remove action is shown only for system-managed models.

| Path | Responsibility |
| --- | --- |
| `apps/yuos-settings/app.json` | Unified App identity, MCP tools and declared capabilities |
| `apps/yuos-settings/managers/*/manifest.json` | Per-domain operation definitions and capability requirements |
| `apps/yuos-settings/managers/*/main.py`, `server.py` | Management-domain implementations and tool handlers |
| `apps/yuos-settings/managers/dispatch.py` | Dispatch across management domains |
| `apps/yuos-settings/test_main.py` | Unified manifest and handler regressions |
| `package.json` | Product-owned staging and test inputs |
| `native/yuos-settings/` | Entire independent GPL workspace, lock, all page/subscription crates and resource/config/translation inputs |
| `native/yuos-settings/yuos-settings/src/mcp.rs` | Static page catalog/search and `settings.open`, which starts `/usr/bin/yuos-settings <page>` |
| `native/yuos-settings/yuos-settings/src/permissions.rs`, `src/pages/applications/permissions.rs` | OS permission client and Applications UI for lasting owner choices |
| `native/yuos-settings/yuos-settings/src/pages/time/`, `src/pages/system/about.rs` | timedated, localed and hostnamed |
| `native/yuos-settings/yuos-settings/src/pages/system/users/`, `src/pages/system/machine.rs` | AccountsService users and automatic login; PackageKit updates |
| `native/yuos-settings/yuos-settings/src/pages/system/notifications.rs` | Owner-scoped notification channels, scheduled quiet hours and a switch for each app that has notified |
| `native/yuos-settings/subscriptions/network-manager/`, `yuos-settings/src/pages/networking/` | NetworkManager D-Bus, secret agent, `nm-connection-editor` and `nmcli` |
| `native/yuos-settings/subscriptions/bluetooth/`, `yuos-settings/src/pages/bluetooth/` | BlueZ D-Bus and `bluetooth.service` |
| `native/yuos-settings/yuos-settings/src/pages/power/backend/`, `src/subscription/daytime.rs` | UPower, power-profiles-daemon/system76-power and the location portal |
| `native/yuos-settings/yuos-settings/src/display_settings.rs`, `src/pages/display/` | Hyprland `hyprctl` monitor list and rules |
| `native/yuos-settings/yuos-settings/src/owner_config.rs` | The user's cosmic-config with the `com.yuos.*` config IDs |
| `native/yuos-settings/yuos-settings/src/yuos_glue.rs` | Ask Yu launches for the current page or search |
| `native/test_build.py` | Workspace and default feature-graph checks |

Accessibility tools require `sys.observe` scope `accessibility` for status and
`ui.accessibility` scope `control` for mutations.
The App runs as the desktop user: the screen reader sets AT-SPI
`org.a11y.Status.ScreenReaderEnabled` and starts/stops the OS
`yuos-screen-reader.service`. The magnifier, inversion and color filter are the
Accessibility pages' own `com.yuos.Comp` values; the OS session config applies
them on the Hyprland reload that follows each change.

The `audio-manager.*` tools use
`sys.observe:audio`, output controls use `device.audio:output`, input controls
use `device.microphone:input`, and defaults/routes/profiles use
`device.media-route:pipewire`. The App talks to the user's PipeWire session
directly: `pw-dump` for status, `wpctl` for volume/mute/default/profile and
`pw-cli set-param ... Route` for routes.

`bluetooth-manager` retains `sys.observe:bluetooth` for status and
`device.bluetooth:control` for device operations. It calls BlueZ on the system
bus with `busctl` and keeps one `bluetoothctl` session open for bounded scans.
`pair` completes synchronously; PIN/passkey prompts go to the session's BlueZ
agent, so `pair-status`/`pair-respond`/`pair-cancel` report that no separate
pairing session exists.

`camera-manager` retains `sys.observe:camera` for status. Capture requires both
`device.camera:capture` and `fs.write` on the exact canonical new destination.
The App lists PipeWire `Video/Source` nodes, matches node id and serial, and
captures one frame from the node's V4L2 device with `ffmpeg -n` (never
overwriting).

`display-manager` retains `sys.observe:display` and `device.display:manage`.
Applying a layout also requires `fs.read` on its exact canonical source path.
Apply/restore require explicit confirmation. Outputs are Hyprland monitor
rules applied with `hyprctl keyword monitor`; layout files contain
`monitor = ...` lines. Backlight changes use logind `Session.SetBrightness`.
Every change first saves the previous rules/brightness under a backup token in
the App data directory, which `restore` re-applies.

`desktop-manager` retains `sys.observe:desktop` for listing and
`desktop.window:control` for focus/close/restart. Restart also requires
`desktop.launch` for the exact compositor AppID. Windows come from
`hyprctl -j clients` and are focused/closed with `hyprctl dispatch`; restart
closes the AppID's windows and relaunches it with `gtk-launch`.

`location-manager` keeps the existing `device.location` Wild-scope grant for
both queries, its five accuracy choices and the `city` default. Fixes come
from GeoClue2 through its `where-am-i` client as the desktop user; timezone
suggestions pick the nearest `zone1970.tab` zone offline and do not change the
system timezone.

`network-manager` preserves `sys.observe:network` and separate `net.manage`
scopes for `wifi`, `vpn` and `airplane`. Wi-Fi credentials are optional references
requiring exact `secret.read`; the App loads the password from the Yu OS
secret store and passes it to `nmcli`. All NetworkManager calls run as the
desktop user through `nmcli`; polkit authorizes privileged changes.

`power-manager` retains `sys.observe:power` for status and the existing
`sys.power` Wild-scope grant for six machine-wide actions. Each action requires
the exact boolean `confirm=true`. Status parses `upower --dump`; actions run
`systemctl <action>` so logind and polkit decide. Product tests never issue real
sleep, reboot or shutdown calls.

`printer-manager` retains `sys.observe:printing` for discovery/capabilities
and separate `device.printer` scopes for queue observation, printing and
control. Printing also requires `fs.read` on the exact canonical source;
cancellation requires explicit confirmation. The App runs the CUPS client tools
(`lpstat`, `lpoptions`, `lp`, `cancel`) as the desktop user; CUPS enforces job
ownership. Tests do not submit or cancel real jobs.

`user-manager` retains `sys.observe:identities` for status and
`sys.identity:manage` for mutations. Password changes also require exact
`secret.read` authority on a credential reference. Accounts go through
AccountsService (`CreateUser`, `DeleteUser`, `SetLocked`, `SetShell`,
`SetPassword` with an `openssl passwd -6` hash); groups use `pkexec`
`groupadd`/`groupdel`/`gpasswd`/`usermod`. Deletion keeps the home directory
unless the owner chooses to delete it, as in macOS; there are no identity backups, so `restore` reports that. Tests do not change
real users, groups or passwords.

Settings organizes interfaces, not a union of authority. The fifteen management
domains share the `yuos-settings` App identity, while their tools retain
separate capability requirements checked by the OS. There are no App-to-App
calls. Native MCP also exposes `settings.list_pages`, `settings.search` and
`settings.open`. The first two require no device authority; opening starts
the installed `/usr/bin/yuos-settings` launcher with the page as its argument.
Optional page ids are checked against the native CLI's page commands first,
including its existing magnifier and dock/panel-applet pages.

MCP mirrors the pages' own mechanisms. `display-manager` applies Hyprland-Lua
`hl.monitor` rules through `hyprctl eval`, like the Displays page.
`ai-manager` reads and switches each modality's provider and model through
`yu agent setup`, like the AI pages; keys and sign-in stay in the UI.
The OpenAI API key modes can query the optional Yu OS helper
`/usr/local/bin/yuos-openai-account --show-email` on entry, selection or manual
refresh. This read-only ChatGPT identity stays separate from API credentials,
provider readiness and MCP output.
When OpenAI advertises `chatgpt_plan`, the ChatGPT authentication option uses
`yu agent setup text chatgpt-login`, `chatgpt-models` and `chatgpt-logout`.
On an unconfigured OpenAI form, page entry and refresh check for an existing
Yu OS grant before falling back to Codex identity. A successful discovery
shows the plan and model catalog without saving a provider. Explicit edits
and previously configured credentials take precedence over discovery.
The OS handles browser authorization and token storage. Settings receives
account metadata and available models, then saves the selected slug with
provider `chatgpt`. The language model page shows provider, authentication,
account or credentials, model and connection status in that order. Test
connection probes only the saved selection through Yu OS. A successful
sign-in or a loaded catalog alone never marks the connection as tested.
Changing the selection invalidates old probe results.
`appearance-manager` writes `com.yuos.Theme.Mode` and sets wallpapers with
`yuos-settings --set-wallpaper`. `time-manager` uses timedated and
`power-manager` adds power profiles and lock. `apps-manager` lists installed
Debian, Yu OS and Flatpak apps, searches Flathub and the Debian archive,
installs/uninstalls Flatpak apps with `flatpak`, and Debian packages with
`pkexec apt-get`; it refuses OS packages and removals that would take other
packages with them.

Four new manifest-authoritative tools are `settings.permissions_list`,
`settings.permissions_show`, `settings.permissions_request` and
`settings.permissions_revoke`. They require only `sys.permissions:manage`.
The Applications UI and MCP use the same OS service; identity comes from the
authenticated broker session, never MCP metadata or user-provided owner
fields. Neither client invokes the privileged approval helper, offers grant
durations, or imports the OS review presenter.
Permission clients explicitly select `/usr/local/bin/yu`
through the SDK's shared wire/error transport. A sanitized desktop PATH and absent `YUOS_KERNEL_BIN` are
supported without process-wide environment mutation or another subprocess
implementation.

The OS-started Settings window can save **Always allow** or **Don't allow** for
supported GUI permissions, with no separate review dialog. It sends the shown
revision to the OS, which stores the choice for this owner and checks retirement
of the affected App. The page then reloads the actual state. The saved choice
is used on a later direct launch, not as a reusable execution grant or a way to
expand the verified manifest. Launch with the new setting by reopening the App.
Argument-bound access and sensitive or unsupported scopes are not offered as
lasting choices. Cancellation discards stale results; an in-flight change
may still complete, so refresh before retrying.

MCP cannot submit those direct Settings choices. The existing MCP restoration
request remains pending until it is reviewed through the OS. Its policy
receipt only removes a deny gate; it cannot be redeemed as execution authority.

Installed Desktop depends directly on `yuos-core`, which supplies the OS
permission-management service without a separate virtual package. Source development against an older service fails visibly, without
raw socket/file authority or a silent success fallback. No live device/user
state or independent manager grants are migrated.

The GUI's optional declarations remain independent of MCP and the fifteen
management identities. The keyboard page writes the user's compositor
`xkb_config`; a separate explicit action sets the system/login layout through
localed `SetX11Keyboard`.

Privileged changes are authorized by polkit for the local active session:
`org.freedesktop.NetworkManager.network-control`,
`org.freedesktop.NetworkManager.enable-disable-wifi`,
`org.freedesktop.NetworkManager.settings.modify.system`/`.own`,
`org.bluez` device operations, `org.freedesktop.systemd1.manage-units` and
`manage-unit-files` (Bluetooth service), `org.freedesktop.timedate1.set-timezone`,
`set-ntp`, `org.freedesktop.locale1.set-locale`, `set-keyboard`,
`org.freedesktop.hostname1.set-static-hostname`,
`org.freedesktop.accounts.user-administration`,
`org.freedesktop.accounts.change-own-password`,
`org.freedesktop.accounts.change-own-user-data`,
`org.freedesktop.accounts.set-login-option`,
`net.hadess.PowerProfiles.switch-profile`,
`org.freedesktop.packagekit.system-sources-refresh`,
`org.freedesktop.packagekit.system-update`,
`org.freedesktop.packagekit.trigger-offline-update` and
`org.freedesktop.login1.reboot`.

OS `desktop/initial-setup/src/page/user.rs` still requests
`com.yuos.Settings.Users.Admin` for first-boot account setup; that policy
belongs to the OS initial-setup component. Product install/uninstall and Debian
delivery contain no polkit file; the complete-payload validator still rejects
any App-supplied replacement.

Focused Rust tests include `pages::time::region`, `pages::power::backend` and
`pages::display` in the independent `yuos-settings` binary package. Run
`python3 tools/native_build.py settings test`; preparation uses the checked-in
`yuos-sdk/rust` and `shared/rust/toolkit`. Do not combine upstream native
packages or import an OS tree.

```bash
python3 tools/test.py settings
python3 tools/stage.py settings --root build/settings-stage
python3 tools/native_build.py settings test
python3 tools/native_build.py settings build
```

Native builds require the normal toolkit libraries plus PipeWire, PulseAudio,
xkbregistry, libclang and gettext development inputs. Source/build validation
does not approve the existing polkit payload or establish live Wayland
acceptance.

`native_payload` selects one real `bin/yuos-settings` for signed primary
and MCP entrypoints. The compatibility command uses the existing common Host;
page selectors remain arguments, not executable paths or authority.
The native parser removes one leading `--gui` only in SDK-observed GUI mode,
then retains the existing Clap pages, help/version, errors and OS-string theme
paths. Help/version and parser errors exit before GUI localization/resource
initialization; no debug-source resource mount is needed to parse them.
MCP dispatch remains first. This does not create a GUI operation key or
acquire any missing launch authority.
The focused parser filter is `native_gui_argv_` in the binary's `test/unit/main.rs`.
The original installer's polkit rules/actions remain rejected before output,
never stripped or exempted. Signed ELF/resource fixtures are separate
from that complete-package gate and actual GUI/provider admission; see
[native payloads](../../docs/native-payloads.md).

## Desktop widgets

Desktop widgets: `network-manager` `status` (active connections, Wi-Fi
toggle), `bluetooth-manager` `devices` (paired devices to connect, power
toggle),
`power-manager` `battery` (charge, sleep) and `audio-manager` `sound` (default output and
volume, mute). Each provider is a read-only `*.widget_*`
tool that returns a bounded declarative snapshot that the OS validates and
renders. Widget actions call the App's existing tools with snapshot-supplied
arguments; selecting a widget title opens its matching Settings page.
