# Interface language

PdfCraft speaks English and Simplified Chinese. The system decides: PdfCraft reads the user's preferred
languages once at start (`LANGUAGE`, `LC_ALL`, `LC_MESSAGES` and `LANG` on Linux, the preferred languages on
macOS and Windows) and has no setting of its own. `ui.state` reports the language as `language`. Date names in
documents, OCR languages and document languages are separate settings.

- Strings in the code stay in English and are the lookup keys: `tl!("Save")` returns the text in the current
  language, or the English when there is no row.
- The Chinese rows are `shared/craft-i18n/locales/zh-hans/{common,pdfcraft}.tsv` in the yuos-app repository, one
  per line: `context<TAB>English<TAB>translation`. PdfCraft's rows win over the shared ones.
- `tools/native_build.py` passes that folder as `CRAFT_I18N_DIR` with `CRAFT_I18N_REQUIRED=1`; a direct Cargo
  build without it is English only.
- Placeholders (`{name}`) must appear in both columns, and a trailing `…` is kept.
- Errors the engine words in English are translated where they are shown (`i18n::message`): a plain row, or an
  `@msg` row for one with values in it.

## Sentences the engine words

Some sentences are not the interface's own. The accessibility checker, the PDF/A verifier, the signature reader, the page-range parser and the edit history all word their own findings, and matching that wording in the UI with a `tl!` literal would break silently whenever the engine changed it. So those layers hand the wording over instead, apart from the document's own words:

- Each of them has a `WORDINGS` constant listing every sentence it can say, as `&'static str` with holes in it (`{n}`, `{p}`, `{}`). The sentence is written once, in the layer that means it.
- `said(&words)` says one of them: the layer looks its own wording up through the closure it is given, then fills the holes with the document's values — a page number, a font name, what the person typed — in one pass, so a value containing `{n}` is inserted as written.
- The UI passes `&crate::i18n::words`, which is a catalog lookup, so the sentence reads in the interface language. `in_english` is the same thing in English, and a wording with no entry comes back as it stands, which is the English — a catalog missing one shows an English sentence rather than a gap.
- The lists are `a11y::{WORDINGS, REPORT_WORDS}`, `preflight::WORDINGS`, `sign::pdf::{WORDINGS, kind::ALL}`, `print::WORDINGS` and the engine's `{EDIT_LABELS, BATCH_LABELS}`. `a11y::report_html` takes a language tag and a `words` closure, so a saved report reads the way the panel read, down to its `lang` attribute.
- The translation gaps report (`cargo xtask i18n-report`) counts every wording in those lists, so a catalog that lacks one shows there; until it is added, that sentence shows in English. Catalog validation requires each translation to keep the same holes, and `spanish_keeps_the_holes_in_what_the_engine_says` checks the Spanish ones against the lists themselves.

Errors without a row, and text that comes from the operating system, are shown as they are.
