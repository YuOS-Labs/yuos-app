# Shared Build Resources

This directory holds only repository-level build/template assets that are copied
or linked into isolated product packages at build/staging time. Each App remains
isolated at runtime with no shared App process or runtime library.

| Source | Role |
| --- | --- |
| `rust/toolkit/` | Vendored `libcosmic`/`iced` GUI toolkit fork used at compile time by native Apps |
| `web/` | Static Web UI presentation helpers (`client.js`, `ui.js`, `ui.css`) copied into each product's own `web/shared/` during staging |
| `craft-i18n/` | Simplified Chinese interface catalogs and English proofing data that WordCraft and PdfCraft embed when they are built |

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

