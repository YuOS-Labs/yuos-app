// SPDX-License-Identifier: GPL-3.0-only

use i18n_embed::fluent::{FluentLanguageLoader, fluent_language_loader};
use i18n_embed::{DefaultLocalizer, LanguageLoader, Localizer};
use icu::collator::options::CollatorOptions;
use icu::collator::preferences::CollationNumericOrdering;
use icu::collator::{Collator, CollatorBorrowed, CollatorPreferences};
use icu::locale::Locale;
use rust_embed::RustEmbed;
use std::sync::LazyLock;

#[derive(RustEmbed)]
#[folder = "i18n/"]
struct Localizations;

pub static LANGUAGE_LOADER: LazyLock<FluentLanguageLoader> = LazyLock::new(|| {
    let loader: FluentLanguageLoader = fluent_language_loader!();

    loader
        .load_fallback_language(&Localizations)
        .expect("Error while loading fallback language");

    loader
});

pub static LANGUAGE_SORTER: LazyLock<CollatorBorrowed> = LazyLock::new(|| {
    let create_collator = |locale: Locale| {
        let mut prefs = CollatorPreferences::from(locale);
        prefs.numeric_ordering = Some(CollationNumericOrdering::True);
        Collator::try_new(prefs, CollatorOptions::default()).ok()
    };

    Locale::try_from_str(&LANGUAGE_LOADER.current_language().to_string())
            .ok()
            .and_then(create_collator)
            .or_else(|| {
                Locale::try_from_str(&LANGUAGE_LOADER.fallback_language().to_string())
                    .ok()
                    .and_then(create_collator)
            })
            .unwrap_or_else(|| {
                let locale = Locale::try_from_str("en-US").expect("en-US is a valid BCP-47 tag");
                create_collator(locale)
                    .expect("Creating a collator from the system's current language, the fallback language, or American English should succeed")
            })
});

/// The App's language with the region of the date format, for dates and times.
pub static LOCALE: LazyLock<Locale> = LazyLock::new(|| {
    let mut locale = Locale::try_from_str(&LANGUAGE_LOADER.current_language().to_string())
        .expect("Fluent languages are valid BCP-47 tags");
    let region = ["LC_ALL", "LC_TIME", "LANG"]
        .iter()
        .filter_map(|var| std::env::var(var).ok())
        .find(|value| !value.is_empty())
        .and_then(|value| {
            let tag = value.split(['.', '@']).next()?.replace('_', "-");
            Locale::try_from_str(&tag).ok()?.id.region
        });
    if region.is_some() {
        locale.id.region = region;
    }
    locale
});

#[macro_export]
macro_rules! fl {
    ($message_id:literal) => {{
        i18n_embed_fl::fl!($crate::localize::LANGUAGE_LOADER, $message_id)
    }};

    ($message_id:literal, $($args:expr),*) => {{
        i18n_embed_fl::fl!($crate::localize::LANGUAGE_LOADER, $message_id, $($args), *)
    }};
}

// Get the `Localizer` to be used for localizing this library.
pub fn localizer() -> Box<dyn Localizer> {
    Box::from(DefaultLocalizer::new(&*LANGUAGE_LOADER, &Localizations))
}

/// The user's languages as desktop entries write them, such as `zh_CN`.
#[cfg(feature = "desktop")]
pub fn desktop_languages() -> Vec<String> {
    yuos_sdk::i18n::preferred_languages()
        .iter()
        .map(|tag| tag.replace('-', "_"))
        .collect()
}

pub fn localize() {
    let localizer = localizer();
    let requested: Vec<_> = yuos_sdk::i18n::preferred_languages()
        .iter()
        .filter_map(|tag| tag.parse().ok())
        .collect();

    if let Err(error) = localizer.select(&requested) {
        eprintln!("Error while loading language for Files {error}");
    }
    LANGUAGE_LOADER.set_use_isolating(false);
}
