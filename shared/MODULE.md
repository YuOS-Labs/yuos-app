# Shared Build Resources

This directory holds only repository-level build/template assets that are copied
or linked into isolated product packages at build/staging time. Each App remains
isolated at runtime with no shared App process or runtime library.

| Source | Role |
| --- | --- |
| `rust/toolkit/` | Vendored `libcosmic`/`iced` GUI toolkit fork used at compile time by native Apps |
| `web/` | Static Web UI presentation helpers (`client.js`, `ui.js`, `ui.css`) copied into each product's own `web/shared/` during staging |
| `rust/tools/`, `rust/window/` | The two programs of an App that is made of a page and Rust |
| `ui/` | What the pages of those Apps are made of (React and Motion), and how they are built |
| `craft-i18n/` | Simplified Chinese interface catalogs and English proofing data that WordCraft and PdfCraft embed when they are built |

The toolkit gives native Apps one look. `theme::{ink, field, lit, accent}` are
what controls are made of, and `widget::{highlight, appear, meter, rolling,
segmented_control::choices}` are what moves; use these before a style of your
own. `launcher_entry::set_progress` shows an App's progress on its Dock icon. Icons in
`rust/toolkit/res/lucide/` are unmodified [Lucide](https://github.com/lucide-icons/lucide)
SVGs at `46b0ba68379558f380c445483f88abd8f7cf736a`, with their licenses beside them.

Calculator, Photos, Camera, Disks, Fonts, Passwords, Scanner, Logs and Clipboard
are made of a page and Rust. `yuos_tools::main` serves the tools of `app.json`; started
any other way the App becomes its second program, `PROGRAM-window`, which calls
`yuos_window::open`. They are apart so that the tools don't load Qt. A window
runs as its owner and may do more than the tools, which are confined; what must
not happen unseen, such as taking a photo or handing out a password, is a tool
that opens the window in front of the owner.

The page is `products/PRODUCT/ui/main.tsx`, made of `@yuos/ui` (`ui/kit.tsx`).
It is built into the folder that holds its `index.html`: `web/` when Yu's Web
interface shows it as well, otherwise `web/` beside the window's program.

```bash
cd shared/ui && npm ci && npm run check && npm run build PRODUCT
python3 tools/native_build.py PRODUCT build
YUOS_APPS_SOURCE=. build/native-target/debug/yuos-PRODUCT
```

`YUOS_APPS_SOURCE` is the checkout to take the page from.

Product-specific dependencies live inside their owning product (for example,
`products/launcher/native/launcher-backend/`), and each native App handles its
own `--gui` argv stripping inline.

The compositor decides how far a touchpad scrolls and how it glides after the
fingers lift, as macOS does. An App moves its content by exactly the logical
pixels it receives (`ScrollDelta::Pixels`): no factor, no display scale and no
glide of its own. Anything that steps, such as a zoom or a volume, steps by
distance (`ScrollDelta::PIXELS_PER_STEP`), never once per event. Apps run on
Wayland for this, because XWayland passes on wheel notches instead of pixels.

The GUI toolkit watches local configuration and state files when the session
bus does not provide a running or activatable COSMIC settings daemon.

