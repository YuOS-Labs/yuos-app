//! The interface language: English source text plus one Simplified Chinese catalog.
//!
//! The system decides the language. An entry point reads it once, when it builds its window's host with
//! [`localize`]; tests build theirs without it and stay English. Text is translated where it is shown: command ids, the
//! control channel, logs and presentation content stay English, and a missing row shows the English source.

use std::sync::{Arc, OnceLock};

use craft::host::HostBuilder;
use craft::i18n::{I18n, Lang};

const ZH_HANS: &str = "zh-hans";

/// The words shared by every Craft app, then DeckCraft's own.
static CATALOG: [(&str, &str, &str); 1] = [(ZH_HANS, include_str!("../locales/zh-hans-common.tsv"), include_str!("../locales/zh-hans.tsv"))];

/// The system's language, once an entry point has asked for it.
static LANG: OnceLock<Lang> = OnceLock::new();

fn catalogs() -> &'static Arc<I18n> {
    static CATALOGS: OnceLock<Arc<I18n>> = OnceLock::new();
    CATALOGS.get_or_init(|| {
        let (i18n, problems) = I18n::new(&CATALOG, &[ZH_HANS]);
        for problem in problems {
            log::error!("translation catalog: {problem}");
        }
        Arc::new(i18n)
    })
}

fn lang() -> Lang {
    LANG.get().copied().unwrap_or(Lang::EN)
}

/// Gives a window's host the catalogs in the system's language, the one [`tr`] shows from then on.
pub fn localize(host: HostBuilder) -> HostBuilder {
    let lang = *LANG.get_or_init(|| catalogs().system_lang());
    host.i18n(catalogs().clone()).lang(lang)
}

/// `source` in the interface language.
pub fn tr(source: &str) -> &str {
    catalogs().t(lang(), source)
}

/// [`tr`] for a word whose translation depends on where it stands, such as "Cut" among the transitions.
pub fn tr_in<'a>(context: &str, source: &'a str) -> &'a str {
    catalogs().tc(lang(), context, source)
}

/// A finished English message (an engine error, a status line) in the interface language: its own row, else the `@msg`
/// template it was filled from.
pub fn message(text: &str) -> String {
    let translated = tr(text);
    if translated == text { catalogs().message(lang(), text) } else { translated.to_owned() }
}

/// A presentation's title as shown: one without a file is named in the interface language.
pub(crate) fn shown_title(doc: &deckcraft_engine::DocState) -> String {
    let title = doc.title();
    if doc.path.is_none() { message(&title) } else { title }
}

/// Fills the `{name}` placeholders of a translated template.
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    craft::i18n::fmt_plain(tr(template), values)
}

/// `trf!("Slide {n} of {count}", n, count = total)`: a translated template with its values filled in.
macro_rules! trf {
    (@value $name:ident = $value:expr) => { $value };
    (@value $name:ident) => { $name };
    ($template:literal, $($name:ident $(= $value:expr)?),+ $(,)?) => {
        $crate::i18n::fill($template, &[$((stringify!($name), &$crate::i18n::trf!(@value $name $(= $value)?).to_string())),+])
    };
}
pub(crate) use trf;
