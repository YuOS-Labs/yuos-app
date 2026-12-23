//! UI localisation. Strings in code stay English and are the default lookup keys; the craft-i18n
//! catalogs map them to display text at render time. Command ids, document text, file names, the
//! control channel, the CLI and MCP never see translated text, so agents and scripts are
//! unaffected. A string without a translation is shown in English, so coverage can grow
//! incrementally, and a missing translation never fails a build, a test or a release.
//!
//! The interface speaks English and Simplified Chinese. The Chinese catalogs are
//! `shared/craft-i18n/locales/zh-hans/{common,pdfcraft}.tsv` in the yuos-app repository;
//! `build.rs` embeds them from `CRAFT_I18N_DIR`, which `tools/native_build.py` sets. Lookup,
//! fallback (PdfCraft's rows over shared ones) and plurals are the `craft-i18n` crate's
//! (craft-libs).
//!
//! The system decides the language, as for every Yu OS App: PdfCraft reads the user's preferred
//! languages once at start ([`system_lang`]) and has no setting of its own.
//!
//! # Adding or changing a translation
//! Edit `shared/craft-i18n/locales/zh-hans/pdfcraft.tsv`: every English string added here gets its
//! Chinese row in the same change.
//!
//! # Looking strings up
//! - `tl!` / [`t`]: a plain string in the current language. [`tr`]: in a given one.
//! - [`tr_ctx`] (`tl_ctx!` in UI code): when one English word needs different translations.
//! - [`tr_id`]: a command-id keyed string with the English label as fallback (menu items), so a
//!   translation survives rewording of the English text and can differ per command.
//! - [`trn`]: plural-aware (`{n}` is filled in). [`fmt`]: fill `{name}` placeholders after [`tr`];
//!   translators may reorder placeholders freely.
//! - [`message`]: a filled-in English message (an engine error), through the `@msg` rows.

use std::cell::Cell;
use std::collections::HashSet;
use std::sync::{Arc, LazyLock, OnceLock};

use craft_i18n::I18n;

include!(concat!(env!("OUT_DIR"), "/craft_i18n.rs"));

/// The embedded catalogs, offering exactly the languages in [`LANGUAGES`]. Built on first use; a
/// locale is parsed on its first lookup.
static I18N: LazyLock<Arc<I18n>> = LazyLock::new(host_catalogs);

/// A catalog instance for one app host. Its date format follows that app's preferences without
/// changing another app's date format, or the process-wide catalogs used for app text.
pub fn host_catalogs() -> Arc<I18n> {
    let offered: Vec<&str> = LANGUAGES.to_vec();
    let (i18n, problems) = I18n::new(CRAFT_I18N, &offered);
    for problem in problems {
        log::warn!("interface catalogs: {problem}");
    }
    Arc::new(i18n)
}

/// The embedded catalogs, shared with the framework's host.
pub fn shared() -> Arc<I18n> {
    Arc::clone(&I18N)
}

/// The interface languages, as craft-i18n locale codes. English is the source language and the
/// fallback.
pub static LANGUAGES: [&str; 2] = ["en", "zh-hans"];

/// The (context, source) keys of PdfCraft's own Simplified Chinese catalog as written (escaped),
/// read on first use ([`Lang::has_own`]).
static OWN_ROWS: LazyLock<HashSet<(&'static str, &'static str)>> = LazyLock::new(|| {
    CRAFT_I18N
        .iter()
        .flat_map(|(_, _, app)| app.lines())
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let mut columns = l.split('\t');
            Some((columns.next()?, columns.next()?))
        })
        .collect()
});

/// A language the UI can be shown in: English, or one of [`LANGUAGES`] whose catalogs are
/// embedded.
#[derive(Clone, Copy)]
pub struct Lang {
    lang: craft_i18n::Lang,
    /// The catalogs it is looked up in: the embedded ones ([`I18N`]), or a test fixture's.
    catalogs: Option<&'static I18n>,
}

impl std::fmt::Debug for Lang {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Lang({})", self.code())
    }
}

impl PartialEq for Lang {
    fn eq(&self, other: &Self) -> bool {
        self.code() == other.code()
    }
}

impl Eq for Lang {}

impl Lang {
    pub const EN: Lang = Lang { lang: craft_i18n::Lang::EN, catalogs: None };

    fn i18n(self) -> &'static I18n {
        self.catalogs.unwrap_or_else(|| &**LazyLock::force(&I18N))
    }

    pub fn code(self) -> &'static str {
        self.i18n().code(self.lang)
    }

    /// A language by its exact code (any case): one of [`LANGUAGES`] whose catalogs are embedded.
    pub fn from_code(code: &str) -> Option<Lang> {
        let code = LANGUAGES.iter().find(|l| l.eq_ignore_ascii_case(code))?;
        I18N.from_code(code).map(|lang| Lang { lang, catalogs: None })
    }

    /// Every language the interface can be shown in: [`LANGUAGES`] in order, those whose catalogs
    /// are embedded (English alone in a build without craft-i18n).
    pub fn all() -> impl Iterator<Item = Lang> {
        LANGUAGES.iter().filter_map(|l| Lang::from_code(l))
    }

    /// The language's name in itself (its `@id language.name` row).
    pub fn name(self) -> &'static str {
        self.i18n().name(self.lang)
    }

    /// Whether PdfCraft's own catalog (`pdfcraft.tsv`, not the shared `common.tsv`) has the row
    /// (`context`, `source`). The shared catalog's `@id` rows are keyed by the other apps' command
    /// ids, which can name another command, so command-id lookups ask this; every `@id` row PdfCraft had is
    /// in its own catalog. A test fixture has no shared catalog: its rows are its own.
    fn has_own(self, context: &str, source: &str) -> bool {
        if let Some(fixture) = self.catalogs {
            return fixture.get(self.lang, context, source).is_some();
        }
        if self == Lang::EN {
            return false;
        }
        let escape = |s: &str| s.replace('\\', "\\\\").replace('\n', "\\n").replace('\t', "\\t");
        let rows: &HashSet<(&str, &str)> = &OWN_ROWS;
        rows.contains(&(escape(context).as_str(), escape(source).as_str()))
    }

    /// The embedded catalog texts this language reads, the shared one then PdfCraft's; none for
    /// English. For checks that the interface fonts draw every translation.
    pub fn catalog_texts(self) -> impl Iterator<Item = &'static str> {
        let code = self.code();
        CRAFT_I18N.iter().filter(move |(c, ..)| c.eq_ignore_ascii_case(code)).flat_map(|(_, shared, app)| [*shared, *app])
    }
}

/// Whether this build embeds the craft-i18n catalogs (`CRAFT_I18N_DIR` was set). Without them the
/// interface is English only; tests that need a translation skip with a note.
pub fn catalogs_embedded() -> bool {
    !CRAFT_I18N.is_empty()
}

/// The interface language for a locale tag such as `zh-CN`; `None` when there is none. Every
/// Chinese locale gets Simplified Chinese, and `C`/`POSIX` mean English.
pub fn lang_from_tag(tag: &str) -> Option<Lang> {
    match tag.split(['-', '_', '.', '@']).next()?.to_ascii_lowercase().as_str() {
        "zh" => Lang::from_code("zh-hans"),
        "en" | "c" | "posix" => Some(Lang::EN),
        _ => None,
    }
}

/// The first of the user's preferred languages PdfCraft has, in their order: someone who
/// prefers French, then Chinese, gets Chinese rather than English. English when there is none.
pub fn first_supported(tags: impl IntoIterator<Item = String>) -> Lang {
    tags.into_iter().find_map(|tag| lang_from_tag(&tag)).unwrap_or(Lang::EN)
}

/// The system language, read once: the desktop's locale variables (`LANGUAGE`, `LC_ALL`,
/// `LC_MESSAGES`, `LANG`), the macOS and Windows preferred languages, the browser's on the web.
pub fn system_lang() -> Lang {
    // Unit tests drive the UI by its English labels whatever the machine's language is. The
    // integration tests link the library as it ships and follow the environment.
    if cfg!(test) {
        return Lang::EN;
    }
    static SYSTEM: OnceLock<Lang> = OnceLock::new();
    *SYSTEM.get_or_init(|| first_supported(sys_locale::get_locales()))
}

thread_local! {
    // Per thread, as in PhotoCraft: independent app and test threads (kittest harnesses run in
    // parallel) must not change each other's drawing language.
    static CURRENT: Cell<Lang> = const { Cell::new(Lang::EN) };
}

/// Set the UI language for drawing (the shell calls this once per frame), so widgets can translate
/// without every call site carrying a language around.
pub fn set_current(lang: Lang) {
    CURRENT.set(lang);
}

/// An English `label` as it reads inside a sentence ("add a text box"): lowercased.
pub fn in_sentence(label: &str) -> String {
    label.to_lowercase()
}

/// The language the UI is drawn in.
pub fn current() -> Lang {
    CURRENT.get()
}

/// Does `lang` have a catalog entry for this plain string? (English never does: it is the source.)
pub fn has(lang: Lang, s: &str) -> bool {
    lang.i18n().get(lang.lang, "", s).is_some()
}

/// Translate an English UI string into the current language ([`tr`] with [`current`]).
pub fn t(s: &str) -> &str {
    tr(current(), s)
}

/// The name of a keyboard key, distinct from a command such as Delete. Missing key-name
/// translations use the English key name, never a plain command translation.
pub fn key_name(s: &str) -> &str {
    let lang = current();
    lang.i18n().get(lang.lang, "key", s).unwrap_or(s)
}

/// Translate an English UI string; unknown strings come back unchanged.
pub fn tr(lang: Lang, s: &str) -> &str {
    lang.i18n().t(lang.lang, s)
}

/// A filled-in English message (an engine error, a notice) in the current language: its plain row,
/// else the `@msg` row it matches, with its values translated the same way. The engine answers
/// scripts and agents too, so it says them in English and they are translated where they are shown.
/// A message without a row stays English.
pub fn message(s: &str) -> String {
    let lang = current();
    let plain = |s: &str| lang.i18n().get(lang.lang, "", s).map(str::to_owned);
    plain(s).unwrap_or_else(|| lang.i18n().message_with(lang.lang, s, &|_, _, value| plain(value)))
}

/// `name: value` with the current language's colon.
pub fn labelled(name: &str, value: &str) -> String {
    fmt(t("{name}: {value}"), &[("name", name), ("value", value)])
}

/// How the layers below say their own sentences in the current language.
///
/// The checker, the preflight profiles and the signature panel hand over a whole English wording
/// — holes and all — and the document's own words apart from it, so this is all they need of us:
/// `f.said(&i18n::words)` says the sentence here, and `in_english` says it in English. An unknown
/// wording comes back as it stands, which is the English, so a catalog that is missing one is a
/// sentence in English rather than a gap.
pub fn words(wording: &str) -> String {
    t(wording).to_owned()
}

/// Like [`tr`], for an English string that needs a disambiguating `context`.
pub fn tr_ctx<'a>(lang: Lang, context: &str, s: &'a str) -> &'a str {
    lang.i18n().tc(lang.lang, context, s)
}

/// A string keyed by its command id, falling back to the translation of the English `label`. Only
/// PdfCraft's own `@id` rows count ([`own_id`]).
pub fn tr_id<'a>(lang: Lang, id: &str, label: &'a str) -> &'a str {
    if own_id(lang, id, label) { lang.i18n().tid(lang.lang, id, label) } else { tr(lang, label) }
}

/// A platform service's message in the current language: its catalog id's row, else the translation of its English.
pub fn platform_text(text: craft::platform::PlatformText) -> String {
    let lang = current();
    lang.i18n().tid(lang.lang, text.key(), text.english).to_owned()
}

/// Whether `lang` has PdfCraft's own `@id` row for `id` ([`Lang::has_own`]: command ids are each
/// app's own) and it keeps the `{placeholders}` and trailing `…` of the English `label`. craft-i18n
/// can't check that, because an `@id` row's source is the id, so a row that doesn't is skipped
/// here and the label's translation shows instead.
fn own_id(lang: Lang, id: &str, label: &str) -> bool {
    lang.has_own("@id", id) && lang.i18n().get(lang.lang, "@id", id).is_some_and(|translated| same_shape(translated, label))
}

/// Whether `translated` has the `{placeholders}` (in any order) and the trailing `…` of `english`,
/// the check craft-i18n makes on every row whose source is English text, and no `{` left open or
/// `}` without its `{`.
fn same_shape(translated: &str, english: &str) -> bool {
    let placeholders = |text: &str| -> Option<Vec<String>> {
        let mut names = text.split('{').skip(1).map(|p| p.split_once('}').map(|(name, _)| name.to_owned())).collect::<Option<Vec<_>>>()?;
        if text.matches('}').count() != names.len() {
            return None;
        }
        names.sort_unstable();
        Some(names)
    };
    translated.ends_with('…') == english.ends_with('…') && placeholders(translated).is_some_and(|names| Some(names) == placeholders(english))
}

/// Fill `{name}` placeholders in one pass. Unknown placeholders are left as written, and inserted
/// values are never read as templates again. `{e}`, `{why}`, `{reason}` and `{msg}` hold what the
/// engine or the system said, shown through [`message`].
pub fn fmt(template: &str, args: &[(&str, &str)]) -> String {
    let said: Vec<(&str, String)> = args
        .iter()
        .map(|&(key, value)| (key, if matches!(key, "e" | "why" | "reason" | "msg") { message(value) } else { value.to_owned() }))
        .collect();
    let args: Vec<(&str, &str)> = said.iter().map(|(key, value)| (*key, value.as_str())).collect();
    craft_i18n::fmt_plain(template, &args)
}

/// A generated history label (the action part of "Undo …") in the current language. Captured
/// values (file and field names) are inserted as they are; unknown labels are looked up whole.
pub fn action_label(text: &str) -> String {
    for (prefix, template) in [
        ("Insert pages from ", "Insert pages from {name}"),
        ("Fill in ", "Fill in {name}"),
        ("Set the image of ", "Set the image of {name}"),
        ("Edit script of ", "Edit script of {name}"),
        ("Import ", "Import {name}"),
    ] {
        if let Some(value) = text.strip_prefix(prefix) {
            return fmt(t(template), &[("name", value)]);
        }
    }
    if let Some(key) = text.strip_prefix("Change ")
        && ["Title", "Author", "Subject", "Keywords", "Creator", "Producer"].contains(&key)
    {
        return fmt(t("Change {key}"), &[("key", t(key))]);
    }
    if let Some(n) = text.strip_prefix("Delete ").and_then(|rest| rest.strip_suffix(" fields")).and_then(|n| n.parse::<u64>().ok()) {
        return trn(current(), n, "Delete {n} field", "Delete {n} fields");
    }
    t(text).to_owned()
}

/// A history label in the current language, out of the engine's own two parts: the wording is
/// looked up whole and the document's own word goes into its `{}` afterwards, so a file or field
/// name is never read as part of the wording. This is exact where [`action_label`] has to guess
/// from the English text, and is what the engine's own labels go through.
pub fn edit_label(label: &pdfcraft_engine::Label) -> String {
    // A batch's wording is only the hole: it carries its name as text, which from below L7 is one
    // of `BATCH_LABELS` and so is looked up too.
    if let Some(name) = label.value.as_deref().filter(|_| label.wording == "{batch}") {
        return t(name).to_owned();
    }
    label.said(t(label.wording))
}

/// A command label such as "Undo Insert pages from a.pdf" in the current language. A catalog
/// whose word order doesn't put the verb first translates "Undo {action}" and "Redo {action}"
/// as whole phrases, both of them; otherwise the translated verb goes before the action. (The
/// shared catalog has "Undo {action}" without "Redo {action}" in some languages, where one phrase
/// alone would word Undo and Redo differently.)
pub fn command_label(text: &str) -> String {
    for (prefix, template) in [("Undo", "Undo {action}"), ("Redo", "Redo {action}")] {
        if let Some(action) = text.strip_prefix(prefix).and_then(|tail| tail.strip_prefix(' ')) {
            let action = action_label(action);
            if has(current(), "Undo {action}") && has(current(), "Redo {action}") {
                return fmt(t(template), &[("action", &action)]);
            }
            return format!("{} {action}", t(prefix));
        }
    }
    t(text).to_owned()
}

/// A registered command's menu label: its `@id` entry in PdfCraft's own catalog if there is one
/// that keeps the label's shape ([`own_id`]), otherwise [`command_label`] of the current English
/// label.
pub fn menu_label(id: &str, label: &str) -> String {
    let lang = current();
    match own_id(lang, id, label).then(|| lang.i18n().get(lang.lang, "@id", id)).flatten() {
        Some(translated) => translated.to_owned(),
        None => command_label(label),
    }
}

/// A plural-aware message: `one`/`other` are the English forms (with `{n}` where the count goes).
/// The form is the language's CLDR category; `{n}` is written in `0`–`9` without grouping or
/// isolate marks, as PdfCraft always has.
pub fn trn(lang: Lang, n: u64, one: &str, other: &str) -> String {
    lang.i18n().trn_plain(lang.lang, n, one, other)
}

/// A test language whose PdfCraft catalog is `source` (catalog format), so tests of lookup code
/// don't depend on the embedded catalogs' wording. `code` picks the CLDR plural rules.
#[cfg(test)]
pub(crate) fn fixture_lang(code: &'static str, source: &'static str) -> Lang {
    let embedded: &'static craft_i18n::Embedded = Box::leak(Box::new([(code, "", source)]));
    let (i18n, _) = I18n::new(embedded, &[code]);
    let i18n: &'static I18n = Box::leak(Box::new(i18n));
    let lang = i18n.from_code(code).unwrap_or(craft_i18n::Lang::EN);
    Lang { lang, catalogs: Some(i18n) }
}

/// For a test that needs the embedded catalogs: `false`, with a note, when none were embedded
/// (`CRAFT_I18N_DIR` unset), so the test can skip; the interface is then English only.
#[cfg(test)]
pub(crate) fn needs_catalogs() -> bool {
    if !catalogs_embedded() {
        eprintln!("skipped: built without craft-i18n (set CRAFT_I18N_DIR to shared/craft-i18n); the interface is English only");
    }
    catalogs_embedded()
}

#[cfg(test)]
mod tests;
