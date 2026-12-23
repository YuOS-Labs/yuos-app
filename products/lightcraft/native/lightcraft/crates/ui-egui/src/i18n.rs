//! Presentation-only localization. Command ids, user names and catalog data remain unchanged.
//!
//! The UI is written in English and translated to Simplified Chinese: `locales/zh-hans.json` holds
//! the plain messages (embedded at build time), `locales/zh-hans-formats.json` the ones with
//! values (`build.rs` compiles them into `tr_format!`) and `locales/zh-hans-messages.json` the
//! ones that arrive with their values filled in, such as the engine's errors ([`tr_message`]).
//!
//! The system decides the language: the host reads it once at start and gives it to
//! [`set_language`]. There is no language setting.

use std::{collections::BTreeMap, sync::OnceLock};

/// A UI language.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Locale {
    /// The language the UI is written in.
    #[default]
    En,
    ZhHans,
}

impl Locale {
    pub const ALL: &'static [Self] = &[Self::En, Self::ZhHans];

    pub const fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::ZhHans => "zh-hans",
        }
    }

    /// The language's embedded catalog, parsed once. English has none: its lookups return the
    /// source text itself. An empty translation is a missing one.
    fn catalog(self) -> &'static BTreeMap<String, String> {
        static CHINESE: OnceLock<BTreeMap<String, String>> = OnceLock::new();
        static EMPTY: BTreeMap<String, String> = BTreeMap::new();
        match self {
            Self::En => &EMPTY,
            Self::ZhHans => CHINESE.get_or_init(|| {
                let mut messages: BTreeMap<String, String> = serde_json::from_str(include_str!("../locales/zh-hans.json")).unwrap_or_else(|error| {
                    log::error!("Invalid message catalog for zh-hans: {error}");
                    BTreeMap::new()
                });
                messages.retain(|_, text| !text.is_empty());
                messages
            }),
        }
    }

    /// The language a locale tag names, whatever its script, region or encoding: `en-US`, `zh`,
    /// `zh-TW`, `zh_Hans`, `zh_CN.UTF-8`…
    pub fn parse_tag(tag: &str) -> Option<Self> {
        match tag.split(['-', '_', '.', '@']).next()?.to_ascii_lowercase().as_str() {
            "en" => Some(Self::En),
            "zh" => Some(Self::ZhHans),
            _ => None,
        }
    }

    pub fn tr(self, source: &str) -> &str {
        tr_in(self, source)
    }
}

thread_local! {
    static LOCALE: std::cell::Cell<Locale> = const { std::cell::Cell::new(Locale::En) };
}

/// The language for the system's `tags` (BCP 47, most wanted first): the first one LightCraft
/// ships, else English.
pub fn locale_from_tags(tags: &[String]) -> Locale {
    tags.iter().find_map(|tag| Locale::parse_tag(tag)).unwrap_or_default()
}

/// Show the UI in `language`. The host calls this once at start, on the thread that draws.
pub fn set_language(language: Locale) {
    LOCALE.with(|value| value.set(language));
}

pub fn language() -> Locale {
    LOCALE.with(std::cell::Cell::get)
}

/// The craft framework's own words (its dialogs' titles and buttons, menus, tooltips, table headers, common actions)
/// in LightCraft's language, for the whole window: the framework reads them from the `Host` the app gives each frame
/// (`FrameInput::host`), through craft-i18n catalogs. These are LightCraft's own catalogs, keyed by English text as
/// the framework asks for its words ([`framework_catalogs`]). One host per language, kept: a new host is a new
/// generation to the framework, which builds every view again. English has none, so its words stay the framework's
/// own as before.
pub(crate) fn framework_host(language: Locale) -> Option<std::sync::Arc<craft::host::Host>> {
    use std::sync::{Arc, Mutex, PoisonError};
    static HOSTS: Mutex<BTreeMap<Locale, Option<Arc<craft::host::Host>>>> = Mutex::new(BTreeMap::new());
    if language.catalog().is_empty() {
        return None;
    }
    let mut hosts = HOSTS.lock().unwrap_or_else(PoisonError::into_inner);
    hosts
        .entry(language)
        .or_insert_with(|| {
            let (i18n, lang) = (framework_catalogs(), framework_lang(language)?);
            let app = craft::host::AppInfo { id: "lightcraft", name: APP_NAME, version: env!("CARGO_PKG_VERSION") };
            Some(Arc::new(craft::host::Host::builder(app).i18n(Arc::clone(i18n)).lang(lang).build()))
        })
        .clone()
}

/// The host English frames get: no catalogs, so the framework's words stay its own, but it names the app, so the
/// framework's `{app}` words (Settings › AI Agents: "When LightCraft is closed") don't come out blank. Kept, as
/// [`framework_host`]'s are: a new host is a new generation.
pub(crate) fn english_host() -> std::sync::Arc<craft::host::Host> {
    static HOST: std::sync::OnceLock<std::sync::Arc<craft::host::Host>> = std::sync::OnceLock::new();
    let app = craft::host::AppInfo { id: "lightcraft", name: APP_NAME, version: env!("CARGO_PKG_VERSION") };
    std::sync::Arc::clone(HOST.get_or_init(|| std::sync::Arc::new(craft::host::Host::builder(app).build())))
}

/// The application name the framework's `{app}` words stand for.
const APP_NAME: &str = "LightCraft";

/// `language` in [`framework_catalogs`].
pub(crate) fn framework_lang(language: Locale) -> Option<craft::i18n::Lang> {
    framework_catalogs().from_code(language.code())
}

/// LightCraft's catalogs as craft-i18n catalogs, built once: a row per translated message, and for a message that names the app ("About LightCraft") the same row with
/// `{app}` in its place, as the framework's words write it ("About {app}"). Rows craft-i18n would refuse (different
/// placeholders, a trailing … on one side only, control characters) are left out, so they stay English rather than
/// being logged as broken.
pub(crate) fn framework_catalogs() -> &'static std::sync::Arc<craft::i18n::I18n> {
    static CATALOGS: OnceLock<std::sync::Arc<craft::i18n::I18n>> = OnceLock::new();
    CATALOGS.get_or_init(|| {
        let offered: Vec<&str> = Locale::ALL.iter().filter(|language| !language.catalog().is_empty()).map(|language| language.code()).collect();
        let catalogs = offered
            .iter()
            .filter_map(|code| Locale::parse_tag(code))
            .map(|language| (language.code().to_owned(), String::new(), craft_catalog(language)));
        let (i18n, problems) = craft::i18n::I18n::from_owned(catalogs.collect::<Vec<_>>(), &offered);
        for problem in problems {
            log::debug!("framework words: {problem}");
        }
        std::sync::Arc::new(i18n)
    })
}

/// One language's catalog in craft-i18n's row format: `context<TAB>source<TAB>translation`, escaped.
fn craft_catalog(language: Locale) -> String {
    fn escape(text: &str) -> String {
        text.replace('\\', "\\\\").replace('\n', "\\n").replace('\t', "\\t")
    }
    /// `{name}` placeholders, sorted, as craft-i18n compares them.
    fn placeholders(text: &str) -> Vec<&str> {
        let mut names = Vec::new();
        let mut rest = text;
        while let Some((_, after)) = rest.split_once('{') {
            let Some((name, after)) = after.split_once('}') else { break };
            names.push(name);
            rest = after;
        }
        names.sort_unstable();
        names
    }
    let (mut rows, mut counted) = (String::new(), String::new());
    let mut seen = std::collections::BTreeSet::new();
    let mut add = |source: &str, translation: &str| {
        let hidden = |text: &str| text.chars().any(|c| c != '\n' && c != '\t' && (c.is_control() || c == '\u{feff}'));
        let fits = !source.is_empty()
            && !translation.is_empty()
            && ![source, translation].into_iter().any(hidden)
            && placeholders(source) == placeholders(translation)
            && source.ends_with('…') == translation.ends_with('…');
        if fits && seen.insert(source.to_owned()) {
            rows.push_str(&format!("\t{}\t{}\n", escape(source), escape(translation)));
        }
    };
    for (key, translation) in language.catalog() {
        // a counted word's English forms, "{n} commit|{n} commits": Chinese has the one form of its last half
        if key.starts_with("{n} ") && key.contains("|{n} ") {
            counted.push_str(&format!("@plural\t{}\t{}\n", escape(key), escape(translation.rsplit('|').next().unwrap_or(translation))));
            continue;
        }
        add(key, translation);
        if key.contains(APP_NAME) && translation.contains(APP_NAME) && !key.contains("{app}") {
            add(&key.replace(APP_NAME, "{app}"), &translation.replace(APP_NAME, "{app}"));
        }
    }
    rows + &counted
}

/// Translate a built-in display label, preserving unknown labels verbatim.
/// Never call this on editable user text, filenames or command identifiers.
pub fn tr(source: &str) -> &str {
    tr_in(language(), source)
}

fn tr_in(language: Locale, source: &str) -> &str {
    language.catalog().get(source).map_or(source, String::as_str)
}

/// Translate a message that arrives with its values filled in: an error or a state from the
/// engine, a notice from the host. Those stay English for commands, agents and logs, so they are
/// translated where they are shown, by the shape of their text (`zh-hans-messages.json`:
/// `"{path}: not a folder"`). A value named `{e}` (or `{e2}`) is a message itself, the reason for
/// this one, and is translated too. A message of no known shape is shown as it came.
pub fn tr_message(message: &str) -> String {
    static SHAPES: OnceLock<Vec<Shape>> = OnceLock::new();
    let language = language();
    if language == Locale::En {
        return message.to_owned();
    }
    if let Some(text) = language.catalog().get(message) {
        return text.clone();
    }
    let shapes = SHAPES.get_or_init(|| {
        let messages: BTreeMap<String, String> = serde_json::from_str(include_str!("../locales/zh-hans-messages.json")).unwrap_or_else(|error| {
            log::error!("Invalid message shapes for zh-hans: {error}");
            BTreeMap::new()
        });
        let mut shapes: Vec<Shape> = messages.iter().map(|(source, translation)| Shape::new(source, translation)).collect();
        // the most telling shape first: "{path}: not a folder" before "{path}: {e}"
        shapes.sort_by_key(|shape| std::cmp::Reverse(shape.source.text.iter().map(String::len).sum::<usize>()));
        shapes
    });
    shapes.iter().find_map(|shape| shape.translate(message)).unwrap_or_else(|| message.to_owned())
}

/// A message's text split around its `{…}` values, and the values' names (`{}` is named by its place).
struct Pieces {
    text: Vec<String>,
    names: Vec<String>,
}

impl Pieces {
    fn of(message: &str) -> Self {
        let (mut text, mut names) = (Vec::new(), Vec::new());
        let mut rest = message;
        while let Some((before, after)) = rest.split_once('{')
            && let Some((name, after)) = after.split_once('}')
        {
            text.push(before.to_owned());
            names.push(if name.is_empty() { names.len().to_string() } else { name.to_owned() });
            rest = after;
        }
        text.push(rest.to_owned());
        Self { text, names }
    }
}

/// A message of `zh-hans-messages.json` and its translation.
struct Shape {
    source: Pieces,
    translation: Pieces,
}

impl Shape {
    fn new(source: &str, translation: &str) -> Self {
        Self { source: Pieces::of(source), translation: Pieces::of(translation) }
    }

    /// `message` translated, when it is this message with some values.
    fn translate(&self, message: &str) -> Option<String> {
        let (first, others) = self.source.text.split_first()?;
        let mut rest = message.strip_prefix(first.as_str())?;
        let mut values = Vec::new();
        for (i, text) in others.iter().enumerate() {
            let last = i + 1 == others.len();
            let (value, after) = if last { (rest.strip_suffix(text.as_str())?, "") } else { rest.split_once(text.as_str())? };
            values.push(value);
            rest = after;
        }
        if !rest.is_empty() {
            return None;
        }
        let mut out = String::new();
        for (i, text) in self.translation.text.iter().enumerate() {
            out.push_str(text);
            if let Some(name) = self.translation.names.get(i) {
                let value = values.get(self.source.names.iter().position(|own| own == name)?)?;
                out.push_str(&if matches!(name.as_str(), "e" | "e2") { tr_message(value) } else { (*value).to_owned() });
            }
        }
        Some(out)
    }
}

/// `"s"` for a count other than one: the plural ending of English messages. Computed before a [`tr_format!`] rather
/// than inside it, since the macro repeats its arguments once per language.
pub(crate) fn plural_s(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

// `tr_format!` (one arm per message, one `format!` per language) is generated by `build.rs` from
// `locales/*-formats.json`.
include!(concat!(env!("OUT_DIR"), "/tr-formats.rs"));

/// "Portrait" or "Landscape" for a page. The same English words name photos of people and of scenery (preset groups, a
/// mask), which Chinese calls something else.
pub(crate) fn orientation(landscape: bool) -> &'static str {
    match (language(), landscape) {
        (Locale::En, false) => "Portrait",
        (Locale::En, true) => "Landscape",
        (_, false) => tr("Portrait (tall)"),
        (_, true) => tr("Landscape (wide)"),
    }
}

/// "Title: text", with the language's own colon.
pub(crate) fn titled(title: &str, text: &str) -> String {
    tr_format!("{title}: {text}", title = title, text = text)
}

/// Feedback after the browser confirms a clipboard write.
pub(crate) fn copied_file_paths(count: usize) -> String {
    if count == 1 { tr("Copied one file path").to_owned() } else { tr_format!("Copied {count} file paths", count = count) }
}

/// The web build's notice for a dropped file the browser could not read.
pub fn dropped_file_unreadable(name: &str, error: &str) -> String {
    tr_format!("Could not read {name}: {e}", name = name, e = tr_message(error))
}

/// The web build's notice for dropped files the library refused.
pub fn dropped_import_failed(error: &str) -> String {
    tr_format!("Import failed: {e}", e = tr_message(error))
}

/// The web build's notice for `n` dropped photos that joined the library.
pub fn dropped_photos_added(n: usize) -> String {
    tr_format!("Added {n} photo{}", if n == 1 { "" } else { "s" }, n = n)
}

/// The web build's notice for `n` dropped photos that came back from Recently Deleted.
pub fn dropped_photos_restored(n: usize) -> String {
    tr_format!("Restored {} photo{} from Recently Deleted", n, if n == 1 { "" } else { "s" })
}

/// The web build's notice for what a drop of photos came to, from the `library.import` report: every outcome that
/// happened (added, restored from Recently Deleted, not readable), joined with " · " as the desktop import's notice
/// joins its parts, or `None` when none did (duplicates only).
pub fn dropped_photos_outcome(report: &serde_json::Value) -> Option<String> {
    let count = |k: &str| report[k].as_array().map_or(0, Vec::len);
    let parts: Vec<String> = [
        (count("imported"), dropped_photos_added as fn(usize) -> String),
        (count("restored"), dropped_photos_restored),
        (count("failed"), dropped_photos_unreadable),
    ]
    .into_iter()
    .filter(|(n, _)| *n > 0)
    .map(|(n, say)| say(n))
    .collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// The web build's notice for `n` dropped photos that could not be read.
pub fn dropped_photos_unreadable(n: usize) -> String {
    tr_format!("{} photo{} not readable", n, if n == 1 { "" } else { "s" })
}

/// The title and text of the message box shown when the desktop app's window can't start
/// (issue #260), in the UI language: the error and, when there is one, the log file to look in.
pub fn startup_failed_message(error: &str, log_file: Option<&str>) -> (String, String) {
    let text = match log_file {
        Some(path) => {
            tr_format!("LightCraft could not open its window: {e}\n\nThe log file has the details: {path}", e = tr_message(error), path = path)
        }
        None => tr_format!("LightCraft could not open its window: {e}", e = tr_message(error)),
    };
    (tr("LightCraft could not start").to_string(), text)
}

/// The title and text of the message box shown when LightCraft stopped while its window was up
/// (issue #1337: the window's renderer after the graphics driver reset the GPU), in the UI
/// language: what happened and, when there is one, the log file to look in.
pub fn stopped_message(error: &str, log_file: Option<&str>) -> (String, String) {
    let text = match log_file {
        Some(path) => tr_format!("LightCraft stopped unexpectedly: {e}\n\nThe log file has the details: {path}", e = tr_message(error), path = path),
        None => tr_format!("LightCraft stopped unexpectedly: {e}", e = tr_message(error)),
    };
    (tr("LightCraft stopped").to_string(), text)
}

/// `text` with its first letter upper-cased ("its input" → "Its input").
pub fn upper_first(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// An engine's reason as a sentence for display: "its input is not an image" → "Its input is not an image."
pub(crate) fn sentence(text: &str) -> String {
    let mut out = upper_first(&tr_message(text.trim()));
    if !out.is_empty() && !out.ends_with(['.', '!', '?', '。', '！', '？']) {
        out.push(if language() == Locale::ZhHans { '。' } else { '.' });
    }
    out
}

/// A stock preset's or profile's name in the UI language; an imported or user-edited name stays
/// exactly as its owner wrote it.
pub fn builtin_label(source: &str, builtin: bool) -> &str {
    if builtin { tr(source) } else { source }
}

/// A profile's name for display: a built-in profile's is translated, an imported LUT's is shown as
/// its file named it (it may happen to match a message, like "Vivid").
pub fn profile_label<'a>(id: &str, name: &'a str) -> &'a str {
    builtin_label(name, lightcraft_engine::presets::profile(id).is_some())
}

/// The name of a virtual copy or a mask for display: the one LightCraft gave it ("Copy 1", "Mask 2") in the UI
/// language, one the user gave it as written.
pub fn numbered_name(name: &str) -> String {
    match name.split_once(' ').filter(|(_, number)| number.parse::<u32>().is_ok()) {
        Some(("Copy", number)) => tr_format!("Copy {number}", number = number),
        Some(("Mask", number)) => tr_format!("Mask {number}", number = number),
        _ => name.to_string(),
    }
}

/// An Activity (history) step for display. The step's stored label stays English; generated steps
/// are translated around the names they carry, and a user preset's name is kept verbatim.
pub fn history_label(source: &str, presets: &[lightcraft_develop::Preset]) -> String {
    if let Some(name) = source.strip_prefix("Preset: ") {
        // A user preset may share a stock preset's name: then the step could be either, so it
        // keeps the name as written.
        let builtin = presets.iter().any(|p| p.builtin && p.name == name) && !presets.iter().any(|p| !p.builtin && p.name == name);
        return tr_format!("Preset: {name}", name = builtin_label(name, builtin));
    }
    if let Some(name) = source.strip_prefix("Reset ") {
        return tr_format!("Reset {name}", name = tr(name));
    }
    if let Some(name) = source.strip_prefix("Quick Develop: ") {
        return tr_format!("Quick Develop: {name}", name = tr(name));
    }
    tr_message(source)
}

/// A library source's heading (All Photos, Recently Deleted…) in the UI language; an album's
/// name is the user's and stays verbatim.
pub fn source_label(source: lightcraft_engine::LibrarySource, catalog: &lightcraft_catalog::Catalog) -> String {
    let label = source.label(catalog);
    if matches!(source, lightcraft_engine::LibrarySource::Album(id) if catalog.album(id).is_some()) { label } else { tr(&label).to_string() }
}

/// What the grid is titled for the session's source: [`source_label`], or a library folder's last
/// two names (`photos/travel`; the folder's name is the user's and stays verbatim).
pub fn source_title(session: &lightcraft_engine::Session) -> String {
    match (session.source, session.library_folder.as_deref()) {
        (lightcraft_engine::LibrarySource::LibraryFolder, Some(path)) => lightcraft_catalog::folders::folder_label(path),
        (source, _) => source_label(source, &session.catalog),
    }
}

/// For a smart album on a loop (it includes itself through the albums it tests, so it holds no
/// photos): what the album's empty view says, as its title and what to do about it, naming the
/// album the loop goes through. `None` for an album that is not on a loop.
pub fn album_loop_note(catalog: &lightcraft_catalog::Catalog, id: lightcraft_catalog::AlbumId) -> Option<(String, String)> {
    let through = catalog.album_loops_through(id)?;
    let body = if through == id {
        tr("It tests itself: change its rules (Edit Smart Album…)").to_string()
    } else {
        let name = catalog.album(through).map(|a| a.name.clone()).unwrap_or_default();
        tr_format!("It leads back to itself through “{}”: change the rules of one album on the loop (Edit Smart Album…)", name)
    };
    Some((tr("This album is in a loop, so it shows nothing").to_string(), body))
}

/// A date group heading (`2026-09-20`, `2026-09`, `2026`) in the UI language: the grid's full
/// form, or the date sidebar's `short` one ("Sunday, 20" / "September" / "2026"; a fold of days
/// such as `2026-09-01/2026-09-18` reads "September 2026, 1–18"). English keeps the catalog's own
/// wording; Chinese formats it with its `zh-hans-formats.json` date patterns and weekday names. The grouping keys themselves never change.
pub fn date_group_label(key: &str, short: bool) -> String {
    let label = lightcraft_catalog::dates::group_label(key);
    if language() == Locale::En {
        return if short {
            match key.len() {
                // "September 2026" → "September"
                7 => label.split(' ').next().unwrap_or(&label).to_string(),
                // "Sunday, 20 September 2026" → "Sunday, 20"
                10 => label.rsplitn(3, ' ').nth(2).unwrap_or(&label).to_string(),
                _ => label,
            }
        } else {
            label
        };
    }
    // a fold of sparse days of one month (`2026-09-01/2026-09-18`): the month in this language, then the days
    if key.len() == 21
        && label != key
        && let (Some(month), Some(from), Some(to)) =
            (key.get(..7), key.get(8..10).and_then(|d| d.parse::<u32>().ok()), key.get(19..21).and_then(|d| d.parse::<u32>().ok()))
    {
        let month = date_group_label(month, short);
        return tr_format!("{month}, {from}–{to}", month = month, from = from, to = to);
    }
    let Some(year) = key.get(..4).and_then(|y| y.parse::<u32>().ok()) else { return tr(&label).to_string() };
    if key.len() == 4 {
        return tr_format!("{year}", year = year);
    }
    let Some(month) = key.get(5..7).and_then(|m| m.parse::<u32>().ok()).filter(|m| (1..=12).contains(m)) else {
        return tr(&label).to_string();
    };
    if key.len() == 7 {
        return if short { tr_format!("{month}", month = month) } else { tr_format!("{month} {year}", month = month, year = year) };
    }
    if key.len() == 10
        && let Some(weekday) = lightcraft_catalog::dates::weekday(key)
        && let Some(day) = key.get(8..10).and_then(|d| d.parse::<u32>().ok())
    {
        let weekday = tr(weekday);
        return if short {
            tr_format!("{weekday}, {day}", weekday = weekday, day = day)
        } else {
            tr_format!("{weekday}, {day} {month} {year}", weekday = weekday, day = day, month = month, year = year)
        };
    }
    tr(&label).to_string()
}

/// A capture time for display in the UI language (English: "March 30, 2022 at 10:11:11 PM");
/// the metadata itself is never rewritten, and a value that doesn't parse is shown as it is.
pub fn display_time(iso: &str) -> String {
    if language() == Locale::En || lightcraft_catalog::dates::normalize_iso(iso).is_none() {
        return lightcraft_catalog::dates::display_time(iso);
    }
    let date = date_group_label(iso.get(..10).unwrap_or(iso), false);
    match iso.get(11..).filter(|time| !time.is_empty()) {
        Some(time) => format!("{date} {time}"),
        None => date,
    }
}

/// Built-in colour names are translated; custom label names are user data.
pub fn color_label(catalog: &lightcraft_catalog::Catalog, label: lightcraft_catalog::ColorLabel) -> String {
    catalog.custom_label_name(label).map_or_else(|| tr(&catalog.label_name(label)).to_string(), str::to_string)
}

/// A legacy smart-album filter summary, using the same display labels as filter chips.
pub fn filter_label(filter: &lightcraft_catalog::Filter, catalog: &lightcraft_catalog::Catalog) -> String {
    if filter.only_none {
        return tr("Only 0 photos").to_string();
    }
    if language() == Locale::En {
        filter.describe_with(catalog)
    } else {
        lightcraft_engine::filter_chips(filter, catalog)
            .iter()
            .map(|chip| crate::panels::chips::display_label(chip, filter, catalog))
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// What people read for a smart-album rule's problem, under its row: the field's name and the
/// issue, in the current language ("Title: needs something to look for").
pub fn problem_text(problem: &lightcraft_catalog::rules::Problem) -> String {
    problem_text_in(language(), problem)
}

/// [`problem_text`] with the rule's position first ("#2.1 Rating: …"), for lists away from the
/// editor (the sidebar's tooltip).
pub fn problem_line(problem: &lightcraft_catalog::rules::Problem) -> String {
    problem_line_in(language(), problem)
}

fn problem_text_in(language: Locale, problem: &lightcraft_catalog::rules::Problem) -> String {
    let issue = tr_in(language, problem.issue.text());
    let colon = if language == Locale::ZhHans { "：" } else { ": " };
    match problem.field.as_deref() {
        Some(field) => format!("{}{colon}{issue}", tr_in(language, lightcraft_catalog::rules::field_label(field).unwrap_or(field))),
        None => issue.to_string(),
    }
}

fn problem_line_in(language: Locale, problem: &lightcraft_catalog::rules::Problem) -> String {
    let at: Vec<String> = problem.path.iter().map(|i| i.saturating_add(1).to_string()).collect();
    // a problem with the album filter around the rules has no rule to point at
    if at.is_empty() {
        return problem_text_in(language, problem);
    }
    format!("#{} {}", at.join("."), problem_text_in(language, problem))
}

/// What people read for smart-album choice `id` of `field` ("公共领域" for `publicDomain` in
/// Chinese); an id the field doesn't know, as written.
pub fn choice_text<'a>(field: &str, id: &'a str) -> &'a str {
    choice_text_in(language(), field, id)
}

fn choice_text_in<'a>(language: Locale, field: &str, id: &'a str) -> &'a str {
    lightcraft_catalog::rules::choice_label(field, id).map_or(id, |label| tr_in(language, label))
}

/// What people read for a smart-album yes/no value ("是" / "否" in Chinese).
pub fn bool_text(b: bool) -> &'static str {
    bool_text_in(language(), b)
}

fn bool_text_in(language: Locale, b: bool) -> &'static str {
    tr_in(language, lightcraft_catalog::rules::bool_label(b))
}

/// A rule summary for display, keeping free-text rule values verbatim.
pub fn rules_label(rules: &lightcraft_catalog::RuleSet, catalog: &lightcraft_catalog::Catalog) -> String {
    fn describe(rules: &lightcraft_catalog::RuleSet, catalog: &lightcraft_catalog::Catalog, depth: usize) -> String {
        use lightcraft_catalog::{
            Match, Rule,
            rules::{FIELDS, Kind, ops_for},
        };
        if depth >= 16 {
            return tr("Nested group").to_string();
        }
        let parts: Vec<String> = rules
            .rules
            .iter()
            .map(|rule| match rule {
                Rule::Group { group } => format!("({})", describe(group, catalog, depth + 1)),
                Rule::Field { field, op, value } => {
                    let Some((_, label, kind)) = FIELDS.iter().find(|entry| entry.0 == field) else { return field.clone() };
                    let operator = ops_for(*kind).iter().find(|entry| entry.0 == op).map_or(op.as_str(), |entry| entry.1);
                    let text = match kind {
                        // the album's name, as people know it (a user's name is never translated)
                        Kind::Album => lightcraft_catalog::rules::album_name(value, Some(catalog)),
                        Kind::Choice(_) => value.as_str().map_or_else(|| value.to_string(), |id| choice_text(field, id).to_string()),
                        Kind::Bool => lightcraft_catalog::rules::bool_value(value).map_or_else(|| value.to_string(), |b| bool_text(b).to_string()),
                        Kind::Area => lightcraft_catalog::rules::GpsArea::parse(value).map_or_else(|_| value.to_string(), |a| a.describe()),
                        Kind::Circle => lightcraft_catalog::rules::GpsCircle::parse(value).map_or_else(
                            |_| value.to_string(),
                            |c| {
                                tr_format!(
                                    "within {d} of {lat}, {lon}",
                                    d = lightcraft_catalog::rules::format_distance(c.radius),
                                    lat = c.lat,
                                    lon = c.lon
                                )
                            },
                        ),
                        _ if matches!(op.as_str(), "inLast" | "notInLast") => format!(
                            "{} {}",
                            value.get("n").unwrap_or(&serde_json::Value::Null),
                            tr(value.get("unit").and_then(serde_json::Value::as_str).unwrap_or("days"))
                        ),
                        _ => value.as_str().map(str::to_string).unwrap_or_else(|| if value.is_null() { String::new() } else { value.to_string() }),
                    };
                    format!("{} {} {text}", tr(label), tr(operator)).trim().to_string()
                }
            })
            .collect();
        let join = match rules.mode {
            Match::All => tr("and"),
            Match::Any | Match::None => tr("or"),
        };
        let text = parts.join(&format!(" {join} "));
        if rules.mode == Match::None { format!("{} ({text})", tr("none of")) } else { text }
    }
    // Preserve the established source-language summary.
    if language() == Locale::En { rules.describe_with(catalog) } else { describe(rules, catalog, 0) }
}

#[cfg(test)]
mod gaps;

#[cfg(test)]
mod tests;
