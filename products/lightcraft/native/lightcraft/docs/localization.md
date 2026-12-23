# Interface languages

LightCraft is shown in English or Simplified Chinese. It follows the system language, read once at
each start (`apps/lightcraft/src/main.rs`); there is no language setting. A change of the system
language applies the next time LightCraft starts.

English text is the key. In `crates/ui-egui/src/i18n.rs`:

- `tr` translates a fixed text from `locales/zh-hans.json`.
- `tr_format!` translates a sentence with values from `locales/zh-hans-formats.json`. The Chinese
  text must use every argument, or the build fails; a plural ending is used up with {0:.0}, which
  prints nothing.
- `tr_message` translates a finished English message of the engine, the host or the system from the
  message shapes in `locales/zh-hans-messages.json`.

A text without a translation is shown in English. Translate only where text is shown: command ids,
preset ids, saved settings, sidecar data, the control protocol, the command line and logs stay
English, and so do photo, album, camera, lens and film names.

Help > What's New shows `docs/whats-new.md`, or `docs/whats-new.zh-hans.md` in Chinese. Add each
release note to both.
