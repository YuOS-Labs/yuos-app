# Yu OS Browser AI — WebExtension

The Helium extension provides an independent Browser AI side panel and
permission-gated controls for the user's logged-in tabs. Its AI conversation
is separate from the system Yu OS Agent.

## Layout

| File | Purpose |
|------|---------|
| `manifest.json` | MV3 manifest; the side panel is unavailable in private windows and uses Chromium tab groups. |
| `background.js` | Service worker. Owns the native messaging port to `com.yuos.browser`. Translates verbs into `chrome.tabs.*` / `chrome.scripting.*` and forwards to `content.js`. |
| `content.js`    | Top-frame DOM helper. Owns the per-page element ref table, executes `query` / `click` / `fill` / `snapshot`. |
| `passwords.js`  | Password manager, in every frame: autofill dropdown, and the save/update prompt on the page itself. |
| `popup.html` + `popup.js` | Side panel: one conversation per tab with streamed rich replies, collapsible action steps, page/tab-group/all-tab context, saved history, and Stop. |
| `marked.min.js` | [marked](https://github.com/markedjs/marked) 15.0.12, unmodified (`LICENSE-marked.md`). It only splits a reply into Markdown tokens; `popup.js` builds every node from them, with the blocks, colors and code highlighting of the Yu OS Agent App. |
| `_locales/` | Every text a person sees, in English (`en`) and Simplified Chinese (`zh_CN`). The browser picks the language of its own interface; there is no setting in the extension. |
| `icons/` | Toolbar and extension-page icons referenced by `manifest.json`. |

Click the toolbar button to open the side panel alongside the current page.
The panel talks to the separate `com.yuos.browser_chat` host installed by
Yu OS Core. That host sends Browser AI requests to the configured model through
`yu ai chat`; it does not call the system Agent or its bridge. Every
conversation, whether a question or a browser task, is saved in the extension's
local storage and listed under History; each tab shows its own conversation.
Tabs the AI opens or moves to, and links followed from a reply, stay in that
conversation; only a tab the user opens, or New chat, starts a new one.
The AI controls the browser with `navigate_tab`, `open_tab`, `switch_tab`,
`close_tab`, `click_element`, `fill_input`, `press_key`, `select_option`,
`scroll_page`, `go_back`, `wait`, `read_page`, `group_tabs`, and `ungroup_tabs`.
Tasks execute while the panel remains open; stopping or closing the panel
interrupts an active browser task. A restored side panel is closed on browser
startup.

The panel can scope a conversation to one tab, a tab group, or all web tabs in
the current window. It sends selected page text to the AI gate; `@` references
attach additional tabs. Browser control actions still run through the
extension's origin-checked content helpers.

The composer input-mode button switches between Paste (default) and Keyboard
for `fill_input` and `press_key`. Paste mode uses the page's paste handler for
rich editors; Keyboard mode sends trusted key events and uses Chromium's
debugger interface, so Helium displays its browser-debugging notice while it
types. Rich editors may handle automatic indentation or paired characters
differently; paste mode remains available per action by switching the setting.

DOM messages are sent only to frame `0`, and the content script exits if it is
ever injected into a child frame. Element refs therefore cannot collide across
iframes or authorize actions against a different embedded origin. A random
per-document ref nonce also makes refs fail closed after navigation.

Every tab-content request carries an `expected_origin` injected by `yuosd`
after exact capability authorization. It includes the scheme, host, and
effective port. `background.js` checks it against the selected tab and
`content.js` checks it again in the page immediately before the DOM action.
Screenshot capture also rejects activation or navigation changes during the
capture interval. Callers cannot supply `allow_secret` or `allow_eval`; the
daemon injects those flags only after spending the corresponding capability.

DOM read operations deliberately omit current values from editable controls.
Responses contain labels, refs, sensitivity classification, and a
`value_present` boolean, but never password, OTP, payment, hidden-token, or
ordinary typed input values.

Yu AI also offers local password saving and user-initiated autofill on
HTTP/HTTPS pages, including logins embedded in an iframe. Credentials are
stored in the signed-in user's GNOME Keyring through the OS Native Messaging
host; they are not sent to Browser AI. Incognito windows are excluded, and
saved credentials are matched to the exact origin of the page or iframe before
they can be filled.

A login is recognized by its outcome, not by how it was submitted: once a
password was typed and its field is gone, because the page was left or the
form was removed or hidden, the page offers to save it. Until that is answered,
what was typed stays in the extension's in-memory session storage, is offered
for at most five minutes, and is dropped with the tab.

## Loading

The `yuos-app-browser` package installs the extension at
`/usr/share/yuos/extensions/yuos-agent-browser`. `yuos-core` installs the
separate chat Native Messaging host and its registration at
`/usr/lib/yuos/browser-chat-native-host` and
`/etc/chromium/native-messaging-hosts/com.yuos.browser_chat.json`. The
registration authorizes the extension ID derived from this manifest's key.
It also installs `com.yuos.passwords`, which uses `secret-tool` to save and
retrieve credentials from GNOME Keyring.
Browser APT upgrades update the extension and its launcher together; reload
the extension/browser normally after an update. Browsers keep running a cached
`background.js` until the extension's version and the script's file name both
change, so `tools/release.py` gives every release new ones.

Load the installed directory unpacked, or this source directory during development:

```
helium --no-default-browser-check
# helium://extensions → Developer mode → Load unpacked
# Installed package: /usr/share/yuos/extensions/yuos-agent-browser
```

Note the resulting extension ID and put it into
`/etc/chromium/native-messaging-hosts/com.yuos.browser.json`'s
`allowed_origins` array so Helium will start the native host. This is the
upstream-compatible Linux path the Helium binary resolves.
The separate chat registration is installed by `yuos-core`; its host accepts
only Browser AI assist requests and has no Agent-bridge route.

## Wire protocol

Same JSON envelope on both NM stdio and the AF_UNIX socket:

```
request:  { id, verb, args }
response: { id, ok: true,  result }
response: { id, ok: false, error }
```

The socket lives at `$XDG_RUNTIME_DIR/yuos-browser.sock`, has mode `0600`, and
accepts only a root peer. Sandboxed Apps never receive the socket; they call the
typed `system.browser.control` provider through the private runtime bridge.

See [`yuos/docs/browser-attached-design.md`](https://github.com/YuOS-Labs/Yu-OS/blob/main/docs/browser-attached-design.md) for the full architecture diagram and
the capability matrix.
