//! Interface languages (#8). Strings in the code stay English and are the lookup keys; the
//! craft-i18n catalogs map them to display text when the UI is drawn. Command ids, document text,
//! file names, the control channel, the CLI and MCP never see translated text, so scripts and
//! agents are unaffected. A string without a translation shows in English, so coverage can grow
//! one entry at a time, and a missing translation never fails a build, a test or a release.
//!
//! The interface speaks English and Simplified Chinese. The Chinese catalogs are
//! `shared/craft-i18n/locales/zh-hans/{common,wordcraft}.tsv` in the yuos-app repository;
//! `build.rs` embeds them from `CRAFT_I18N_DIR`, which `tools/native_build.py` sets. Lookup and
//! plurals are the `craft-i18n` crate's (craft-libs).
//!
//! The system decides the language, as for every Yu OS App: WordCraft reads the user's preferred
//! languages once at start ([`system_lang`]) and has no setting of its own.
//!
//! # Adding or changing a translation
//! Edit `shared/craft-i18n/locales/zh-hans/wordcraft.tsv`: every English string added here gets its
//! Chinese row in the same change.
//!
//! # Looking strings up
//! - [`tl!`](crate::tl) / [`t`]: a string in the current language. [`tr`]: in a given one.
//! - [`tc`] / [`trc`]: worded for a context (`preview`), for text that must fit a tight spot.
//! - [`get`]: one context's translation only, never the plain row (`spacing`'s "Open").
//! - [`message`]: a filled-in English message (a command's error), through the `@msg` rows.
//! - [`location`]: a ribbon location such as `Home › Font`, segment by segment.
//! - [`fmt`]: fill `{name}` placeholders after a lookup; translators may reorder them.
//! - [`fmt_plain`]: [`fmt`] without bidi isolate marks, for text that goes into the document.

use std::cell::Cell;
use std::sync::{LazyLock, OnceLock};

use craft::i18n::I18n;

pub use craft::i18n::{fmt, fmt_plain};

include!(concat!(env!("OUT_DIR"), "/craft_i18n.rs"));

/// The embedded catalogs, offering exactly the languages in [`LANGUAGES`]. Built on first use;
/// a locale is parsed on its first lookup.
static I18N: LazyLock<std::sync::Arc<I18n>> = LazyLock::new(|| {
    let (i18n, problems) = I18n::new(CRAFT_I18N, &LANGUAGES);
    problems.iter().for_each(|p| log::warn!("interface catalogs: {p}"));
    std::sync::Arc::new(i18n)
});

/// The embedded catalogs as the Host carries them: the framework's own words (dialogs, menus, panes) are looked up
/// in the Host's catalogs, so a Host without them shows every framework word in English whatever the language.
/// The same catalogs [`Lang`] resolves in, so a language's [`Lang::craft_lang`] names the same language there.
pub fn catalogs() -> std::sync::Arc<I18n> {
    std::sync::Arc::clone(&I18N)
}

/// The interface languages, as craft-i18n locale codes. English is the source language and the
/// fallback.
pub static LANGUAGES: [&str; 2] = ["en", "zh-hans"];

/// A language the UI can be shown in: English, or an offered language whose catalogs are embedded.
#[derive(Clone, Copy)]
pub struct Lang {
    lang: craft::i18n::Lang,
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
    pub const EN: Lang = Lang { lang: craft::i18n::Lang::EN, catalogs: None };

    /// The pseudo locale: every looked-up string comes back marked `⟦…⟧`, so the audit can tell
    /// text that skipped translation. It resolves in the embedded catalogs ([`I18N`]).
    #[cfg(test)]
    pub(crate) const PSEUDO: Lang = Lang { lang: craft::i18n::Lang::PSEUDO, catalogs: None };

    fn i18n(self) -> &'static I18n {
        self.catalogs.unwrap_or_else(|| &**LazyLock::force(&I18N))
    }

    /// The framework language this one is bound as, for the host.
    pub fn craft_lang(self) -> craft::i18n::Lang {
        self.lang
    }

    pub fn code(self) -> &'static str {
        self.i18n().code(self.lang)
    }

    /// A language by its exact code (any case): one of [`LANGUAGES`] whose catalogs are embedded.
    pub fn from_code(code: &str) -> Option<Lang> {
        let code = LANGUAGES.iter().find(|l| l.eq_ignore_ascii_case(code))?;
        I18N.from_code(code).map(|lang| Lang { lang, catalogs: None })
    }

    /// Every language the interface can be shown in: [`LANGUAGES`] in order, those with embedded
    /// catalogs (English only in a build without craft-i18n).
    pub fn all() -> impl Iterator<Item = Lang> {
        LANGUAGES.iter().filter_map(|l| Lang::from_code(l))
    }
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

/// The first of the user's preferred languages WordCraft has, in their order: someone who
/// prefers French, then Chinese, gets Chinese rather than English. English when there is none.
pub fn first_supported(tags: impl IntoIterator<Item = String>) -> Lang {
    tags.into_iter().find_map(|tag| lang_from_tag(&tag)).unwrap_or(Lang::EN)
}

/// The system language, read once: the desktop's locale variables (`LANGUAGE`, `LC_ALL`,
/// `LC_MESSAGES`, `LANG`), the macOS and Windows preferred languages, the browser's on the web.
pub fn system_lang() -> Lang {
    // Tests drive the UI by its English labels whatever the machine's language is.
    if cfg!(test) {
        return Lang::EN;
    }
    static SYSTEM: OnceLock<Lang> = OnceLock::new();
    *SYSTEM.get_or_init(|| first_supported(sys_locale::get_locales()))
}

/// The system region (#838): it picks the paper File › New starts on, the default measurement
/// unit and the decimal separator, independently of the interface language (an English
/// interface in Germany still gets A4 and centimetres). `en-US` in tests.
pub fn system_region() -> wordcraft_engine::Region {
    if cfg!(test) {
        return wordcraft_engine::Region::default();
    }
    // craft-i18n reads the platform's own settings (locale variables, the OS's region and
    // paper); the engine's region carries the same answers.
    let system = craft::i18n::Region::system();
    let mut region = wordcraft_engine::Region::from_tag(&system.numbers);
    region.letter = Some(system.paper == craft::i18n::Paper::Letter);
    region.inches = Some(system.measurement == craft::i18n::Measurement::Us);
    region
}

thread_local! {
    // Per thread: parallel test harnesses must not change each other's language.
    static CURRENT: Cell<Lang> = const { Cell::new(Lang::EN) };
}

/// Bind the language the UI is drawn in: the per-thread view that [`t`] and the other lookups
/// read. The app calls it every frame and builds its Host for the same language; a language
/// already bound (same catalogs) changes nothing.
pub fn apply_language(lang: Lang) {
    let bound = CURRENT.get();
    let catalogs = |l: Lang| l.catalogs.map(|c| c as *const I18n);
    if bound.lang == lang.lang && catalogs(bound) == catalogs(lang) {
        return;
    }
    CURRENT.set(lang);
}

/// The language the UI is drawn in.
pub fn current() -> Lang {
    CURRENT.get()
}

/// The contextual tab has an existing saved/control-channel identity. Keep it separate from
/// the source text displayed to users, so saved layouts and ui.tab calls keep working.
fn display_source(source: &str) -> &str {
    if source == "SmartArt Design" { "Diagram Design" } else { source }
}

/// Does `lang` have a translation for this string? (English never does: it is the source.)
pub fn has(lang: Lang, s: &str) -> bool {
    let s = display_source(s);
    lang.i18n().get(lang.lang, "", s).is_some()
}

/// `s` in the current language ([`tr`] with [`current`]).
pub fn t(s: &str) -> &str {
    tr(current(), s)
}

/// A count's wording in the current language: `one` and `other` are the English forms with `{n}`
/// for the count, and the key of the catalog's `@plural` row, which gives each form the language
/// has.
pub fn tn(n: u64, one: &str, other: &str) -> String {
    let lang = current();
    lang.i18n().trn(lang.lang, n, one, other)
}

/// `s` in the current language as worded for `context` (`preview`, `template`), falling back to
/// the plain translation and then to English.
pub fn tc<'a>(context: &str, s: &'a str) -> &'a str {
    trc(current(), context, s)
}

/// [`tc`] in a given language.
pub fn trc<'a>(lang: Lang, context: &str, s: &'a str) -> &'a str {
    let s = display_source(s);
    lang.i18n().tc(lang.lang, context, s)
}

/// `s`'s translation for `context` in the current language, with no fallback to the plain row
/// or English: for a word whose plain translation means something else here (the "Open"
/// paragraph-spacing preset is not the file verb).
pub fn get<'a>(context: &str, s: &'a str) -> Option<&'a str> {
    let s = display_source(s);
    let lang = current();
    lang.i18n().get(lang.lang, context, s)
}

/// `s` in `lang`; strings without a translation come back unchanged.
pub fn tr(lang: Lang, s: &str) -> &str {
    let s = display_source(s);
    lang.i18n().t(lang.lang, s)
}

/// A filled-in English message (a command's error or status line, a check's finding) in the current
/// language: its plain row, else the `@msg` row it matches, with its values translated the same
/// way. Commands answer scripts and MCP too, so they say it in English and it is translated where
/// it is shown. A message without a row stays English.
pub fn message(s: &str) -> String {
    let lang = current();
    let plain = |s: &str| lang.i18n().get(lang.lang, "", s).map(str::to_string);
    plain(s).unwrap_or_else(|| lang.i18n().message_with(lang.lang, s, &|_, _, value| plain(value)))
}

/// `name: value` with the current language's colon.
pub fn labelled(name: &str, value: &str) -> String {
    fmt(t("{name}: {value}"), &[("name", name), ("value", value)])
}

/// A style's name as the interface shows it: built-in styles (`Normal`, `Heading 2`, `TOC 3`) in
/// the current language, styles the author made exactly as named. Display only: the document,
/// commands and saved files keep the English name.
pub fn style_name(style: &wordcraft_doc::Style) -> String {
    if style.builtin { builtin_style_name(&style.name) } else { style.name.clone() }
}

/// A built-in style's English name in the current language; numbered families go through one
/// template each (`Heading {n}`), and names without a translation stay English.
pub fn builtin_style_name(name: &str) -> String {
    let direct = t(name);
    if direct != name {
        return direct.to_string();
    }
    for (prefix, template) in [("Heading ", "Heading {n}"), ("TOC ", "TOC {n}"), ("Index ", "Index {n}")] {
        if let Some(n) = name.strip_prefix(prefix)
            && !n.is_empty()
            && n.chars().all(|c| c.is_ascii_digit())
        {
            return fmt(t(template), &[("n", n)]);
        }
    }
    name.to_string()
}

/// A ribbon location (`Home › Font`) in the current language, segment by segment.
pub fn location(loc: &str) -> String {
    let segments: Vec<&str> = loc.split(" › ").map(t).collect();
    segments.join(" › ")
}

/// A label with an action after a fixed English prefix, e.g. `Undo Typing`: both parts translated
/// where the catalog has them.
pub fn prefixed(prefix: &str, rest: &str) -> String {
    if rest.is_empty() {
        return t(prefix).to_string();
    }
    fmt(t(&format!("{prefix} {{action}}")), &[("action", t(rest))])
}

/// A test language whose WordCraft catalog is `source` (catalog format), so tests of lookup code
/// don't depend on the embedded catalogs' wording. `code` selects code-specific rules such as
/// line breaking.
#[cfg(test)]
pub(crate) fn fixture_lang(code: &'static str, source: &'static str) -> Lang {
    let embedded: &'static craft::i18n::Embedded = Box::leak(Box::new([(code, "", source)]));
    let (i18n, _) = I18n::new(embedded, &[code]);
    let i18n: &'static I18n = Box::leak(Box::new(i18n));
    let lang = i18n.from_code(code).unwrap_or(craft::i18n::Lang::EN);
    Lang { lang, catalogs: Some(i18n) }
}

/// Installs a Host over a one-locale catalog whose WordCraft rows are `source`, binds that
/// language, and returns it. A fixture's language index belongs to its own `I18n`, so the Host
/// the framework reads must be built over that same catalog.
#[cfg(test)]
pub(crate) fn fixture_host(ctx: &egui::Context, code: &'static str, source: &'static str) -> Lang {
    let embedded: &'static craft::i18n::Embedded = Box::leak(Box::new([(code, "", source)]));
    let (i18n, _) = I18n::new(embedded, &[code]);
    let shared: &'static std::sync::Arc<I18n> = Box::leak(Box::new(std::sync::Arc::new(i18n)));
    let lang = shared.from_code(code).unwrap_or(craft::i18n::Lang::EN);
    install_test_host(ctx, std::sync::Arc::clone(shared), lang);
    let lang = Lang { lang, catalogs: Some(&**shared) };
    apply_language(lang);
    lang
}

/// Installs a Host over the embedded catalogs, speaking English: the Host a test of
/// [`Lang::EN`], [`Lang::PSEUDO`] or an embedded language binds its language on.
#[cfg(test)]
pub(crate) fn embedded_host(ctx: &egui::Context) {
    install_test_host(ctx, catalogs(), craft::i18n::Lang::EN);
}

#[cfg(test)]
fn install_test_host(ctx: &egui::Context, i18n: std::sync::Arc<I18n>, lang: craft::i18n::Lang) {
    craft::host::Host::builder(craft::host::AppInfo { id: "wordcraft", name: "WordCraft", version: "0" }).i18n(i18n).lang(lang).install(ctx);
}

/// For a test that needs the embedded catalogs: `false`, with a note, when none were embedded
/// (`CRAFT_I18N_DIR` unset), so the test can skip; the interface is then English only.
#[cfg(test)]
pub(crate) fn catalogs_embedded() -> bool {
    if CRAFT_I18N.is_empty() {
        eprintln!("skipped: built without craft-i18n (CRAFT_I18N_DIR); the interface is English only");
    }
    !CRAFT_I18N.is_empty()
}

#[cfg(test)]
mod audit;
#[cfg(test)]
mod tests;
