// Copyright 2023 System76 <info@system76.com>
// SPDX-License-Identifier: GPL-3.0-only

use i18n_embed::{
    DefaultLocalizer, LanguageLoader, Localizer,
    fluent::{FluentLanguageLoader, fluent_language_loader},
};
use rust_embed::RustEmbed;
use std::sync::LazyLock;

#[derive(RustEmbed)]
#[folder = "../i18n/"]
struct Localizations;

pub static LANGUAGE_LOADER: LazyLock<FluentLanguageLoader> = LazyLock::new(|| {
    let loader: FluentLanguageLoader = fluent_language_loader!();

    loader
        .load_fallback_language(&Localizations)
        .expect("Error while loading fallback language");

    loader.set_use_isolating(false);

    loader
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

/// A text that an App's manifest gives per language, in the user's language.
pub fn manifest_text(text: &serde_json::Value) -> Option<&str> {
    text.as_str()
        .or_else(|| {
            yuos_sdk::i18n::preferred_languages()
                .iter()
                .find_map(|tag| text[tag.as_str()].as_str())
        })
        .or_else(|| text["en"].as_str())
}

/// The user's languages as desktop entries write them, such as `zh_CN`.
pub fn desktop_languages() -> Vec<String> {
    yuos_sdk::i18n::preferred_languages()
        .iter()
        .map(|tag| tag.replace('-', "_"))
        .collect()
}

// Get the `Localizer` to be used for localizing this library.
#[must_use]
#[inline(always)]
pub fn localizer() -> Box<dyn Localizer> {
    Box::from(DefaultLocalizer::new(&*LANGUAGE_LOADER, &Localizations))
}
