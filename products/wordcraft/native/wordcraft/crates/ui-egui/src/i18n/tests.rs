//! Interface language tests (#8).

use craft::ui::fonts::{Sample, assert_covers};

use super::*;

fn lang(code: &str) -> Lang {
    Lang::from_code(code).unwrap_or_else(|| panic!("{code} registered"))
}

/// Skips a test that needs the embedded catalogs when none were embedded (`CRAFT_I18N_DIR`
/// unset): the interface is then English only.
macro_rules! needs_catalogs {
    () => {
        if !catalogs_embedded() {
            return;
        }
    };
}

/// Every Chinese locale gets Simplified Chinese, and the first supported tag of the user's list wins.
#[test]
fn system_locales_map_to_languages() {
    needs_catalogs!();
    let zh = lang("zh-hans");
    let cases = [
        ("zh", Some(zh)),
        ("zh-CN", Some(zh)),
        ("zh_CN.UTF-8", Some(zh)),
        ("zh-Hant-TW", Some(zh)),
        ("en-GB", Some(Lang::EN)),
        ("C", Some(Lang::EN)),
        ("fr-FR", None),
        ("", None),
    ];
    for (tag, expected) in cases {
        assert_eq!(lang_from_tag(tag), expected, "locale {tag}");
    }
    let first = |tags: &[&str]| first_supported(tags.iter().map(|t| t.to_string()));
    assert_eq!(first(&["fr-FR", "zh-CN", "en-US"]), zh);
    assert_eq!(first(&["en-US", "zh-CN"]), Lang::EN);
    assert_eq!(first(&["fr-FR"]), Lang::EN);
    assert_eq!(first(&[]), Lang::EN);
}

/// The parallel test threads must not change each other's language: the language view is per thread.
#[test]
fn current_language_is_per_thread() {
    let ctx = egui::Context::default();
    fixture_host(
        &ctx,
        "x-fixture",
        "\tInsert\tInsert-FX\n\tHome\tHome-FX\n\tFont\tFont-FX\n\tUndo\tUndo-FX\n\tUndo {action}\tUndo-FX: {action}\n\tBold\tBold-FX\n",
    );
    assert_eq!(t("Insert"), "Insert-FX");
    assert_eq!(location("Home › Font"), "Home-FX › Font-FX");
    assert_eq!(prefixed("Undo", "Bold"), "Undo-FX: Bold-FX");
    assert_eq!(prefixed("Undo", ""), "Undo-FX");
    // An action without a translation keeps its English inside the translated template.
    assert_eq!(prefixed("Undo", "Typing"), "Undo-FX: Typing");
    std::thread::spawn(|| assert_eq!(current(), Lang::EN)).join().unwrap();
    apply_language(Lang::EN);
    assert_eq!(t("Insert"), "Insert");
    assert_eq!(prefixed("Undo", "Typing"), "Undo Typing");
}

/// The interface language used to be a setting: preferences saved with it still load.
#[test]
fn preferences_saved_with_a_language_still_load() {
    let saved: crate::prefs::Prefs = serde_json::from_str(r#"{"tab":"Insert","language":"zh-hant"}"#).unwrap();
    assert_eq!(saved.tab, "Insert");
}

/// The framework's coverage check is each app's to run over its own catalogs: every shipped
/// translation is drawn by the interface fonts, with no installed font to fall back on.
#[test]
fn every_shipped_translation_is_drawn_by_the_interface_fonts() {
    needs_catalogs!();
    // The interface fonts are the craft-fonts faces; with none embedded (no `CRAFT_FONTS_DIR`) the stack is
    // egui's bundled fallback, which lacks letters the catalogs use, so there is nothing to check.
    if crate::app::fonts::CRAFT_FONTS.is_empty() {
        eprintln!("skipped: no craft-fonts face is embedded (set CRAFT_FONTS_DIR)");
        return;
    }
    for l in Lang::all().filter(|l| *l != Lang::EN) {
        let code = l.code();
        // A Han language is drawn by its craft-fonts face alone; a build without that face (no
        // `CRAFT_FONTS_DIR`, or a directory lacking it) has nothing to check, as in the caption test.
        if !crate::app::fonts::CRAFT_FONTS.iter().any(|f| f.has_script("Hans")) {
            eprintln!("skipped {code}: no embedded Hans face (set CRAFT_FONTS_DIR)");
            continue;
        }
        // A symbol a translation keeps from its English source (the `ⁿ` of "(x+a)ⁿ") is the source's to
        // draw, as in English; the check is of the letters the translation adds.
        let rows: Vec<(String, String)> = CRAFT_I18N
            .iter()
            .filter(|(c, ..)| *c == code)
            .flat_map(|(_, shared, app)| [*shared, *app])
            .flat_map(str::lines)
            .filter(|row| !row.starts_with('#'))
            .filter_map(|row| {
                let mut columns = row.split('\t');
                let key = columns.nth(1)?;
                let text = columns.next()?;
                Some((key.to_string(), text.chars().filter(|c| c.is_ascii() || !key.contains(*c)).collect()))
            })
            .collect();
        let samples: Vec<Sample<'_>> = rows.iter().map(|(key, text)| Sample::new(code, key, text)).collect();
        // PLAN(shell-w11): sh.A10 `ui_fonts(lang) -> UiFonts<'static>`; `stack()` is its edit-first view.
        assert_covers(&crate::app::fonts::ui_fonts(l).stack(), samples);
    }
}

#[test]
fn built_in_style_names_are_translated_for_display_and_user_styles_are_not() {
    let ctx = egui::Context::default();
    let sheet = wordcraft_doc::StyleSheet::builtin();
    let name = |id: &str| style_name(sheet.get(id).unwrap());
    fixture_host(
        &ctx,
        "x-fixture",
        "\tNormal\tNormal-FX\n\tHeading 1\tHeading-one-FX\n\tHeading {n}\tHeading-FX {n}\n\tTOC {n}\tTOC-FX {n}\n\tIndex {n}\tIndex-FX {n}\n",
    );
    assert_eq!(name("Normal"), "Normal-FX");
    // An explicit entry wins over its family's template.
    assert_eq!(name("Heading1"), "Heading-one-FX");
    // Numbered families beyond the catalog's explicit entries go through one template.
    assert_eq!(name("Heading7"), "Heading-FX 7");
    assert_eq!(name("TOC9"), "TOC-FX 9");
    assert_eq!(builtin_style_name("Index 2"), "Index-FX 2");
    // A style the author made keeps its name, even when it matches a built-in one.
    let mine = wordcraft_doc::Style { name: "Normal".into(), builtin: false, ..Default::default() };
    assert_eq!(style_name(&mine), "Normal");
    // A built-in name without a translation stays English.
    assert_eq!(builtin_style_name("Some Future Style"), "Some Future Style");
    assert_eq!(builtin_style_name("Heading x"), "Heading x");
    apply_language(Lang::EN);
    assert_eq!(name("Heading7"), "Heading 7");
    // The document itself never changes.
    assert_eq!(sheet.get("Normal").unwrap().name, "Normal");
}

/// #3317: the spooler's English receipt is not spliced into a translated sentence.
#[test]
fn spooled_print_receipt_is_translated() {
    use crate::printing::{Feedback, feedback};
    let fx = fixture_lang(
        "x-fixture",
        "\tPrint job submitted: spooled {count} sheet(s)\tSpooled-FX: {count}\n\tPrint job submitted: {receipt}\tSubmitted-FX: {receipt}\n",
    );
    let receipt = || Feedback::Submitted("spooled 2 sheet(s)".into());
    assert_eq!(feedback(&receipt(), |s| tr(fx, s).to_owned()), "Spooled-FX: 2");
    assert_eq!(feedback(&receipt(), str::to_owned), "Print job submitted: spooled 2 sheet(s)");
}

/// WordCraft offers exactly the languages in `LANGUAGES` when craft-i18n is embedded, and English
/// alone when it isn't: a missing catalog never fails, it shows English.
#[test]
fn the_languages_offered_are_the_embedded_ones_of_the_list() {
    let all: Vec<&str> = Lang::all().map(Lang::code).collect();
    if CRAFT_I18N.is_empty() {
        assert_eq!(all, ["en"]);
        assert_eq!(Lang::from_code("zh-hans"), None);
        assert_eq!(tr(Lang::EN, "File"), "File");
        return;
    }
    assert_eq!(all, LANGUAGES, "every language WordCraft lists has its catalog in craft-i18n");
    assert!(Lang::from_code("pseudo").is_none(), "the pseudo locale is never offered");
}

/// The macOS bundle declares the registered UI languages for AppKit's system dialogs.
#[test]
fn the_macos_bundle_declares_the_registered_languages() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let plist = std::fs::read_to_string(root.join("packaging/macos/Info.plist.in")).unwrap();
    let (_, localizations) = plist.split_once("<key>CFBundleLocalizations</key>").expect("CFBundleLocalizations key");
    let localizations = localizations.trim_start().strip_prefix("<array>").expect("CFBundleLocalizations array");
    let (localizations, _) = localizations.split_once("</array>").expect("end of CFBundleLocalizations array");
    let mut declared = std::collections::BTreeSet::new();
    for entry in localizations.split("<string>").skip(1) {
        let (tag, _) = entry.split_once("</string>").expect("end of localization tag");
        assert!(declared.insert(tag), "duplicate CFBundleLocalizations entry: {tag}");
    }
    let expected: std::collections::BTreeSet<_> = LANGUAGES
        .iter()
        .map(|code| match *code {
            "zh-hans" => "zh-Hans",
            code => code,
        })
        .collect();
    assert_eq!(declared, expected, "CFBundleLocalizations must match LANGUAGES");
}

/// Placeholders are filled in place, text for the document stays as typed, and a label keeps its
/// two lines.
#[test]
fn chinese_lookups_fill_placeholders_in_place() {
    let zh = fixture_lang(
        "zh-hans",
        "\tTable of\\nContents\t目\\n录\n\tPage {page} of {pages}\t第 {page} 页，共 {pages} 页\n\tExported {path}\t已导出 {path}\npreview\tTitle\t标题\n",
    );
    assert_eq!(tr(zh, "Table of\nContents"), "目\n录");
    assert_eq!(fmt_plain(tr(zh, "Page {page} of {pages}"), &[("page", "3"), ("pages", "9")]), "第 3 页，共 9 页");
    assert_eq!(fmt_plain(tr(zh, "Exported {path}"), &[("path", "draft-{words}.docx")]), "已导出 draft-{words}.docx");
    assert_eq!(trc(zh, "preview", "Title"), "标题");
    assert_eq!(tr(zh, "unknown future label"), "unknown future label");
}

#[test]
fn diagram_tab_display_keeps_the_legacy_identity() {
    assert!(wordcraft_engine::ribbon::CONTEXTUAL_TABS.contains(&"SmartArt Design"));
    assert_eq!(tr(Lang::EN, "SmartArt Design"), "Diagram Design");
    assert_eq!(trc(Lang::EN, "preview", "SmartArt Design"), "Diagram Design");
    assert_eq!(tr(Lang::EN, "Home"), "Home");
    let fx = fixture_lang("x-fixture", "\tDiagram Design\tDiagram-FX\npreview\tDiagram Design\tDiagram-Preview-FX\n\tDiagram Styles\tStyles-FX\n");
    assert!(has(fx, "SmartArt Design"));
    assert_eq!(tr(fx, "SmartArt Design"), "Diagram-FX");
    assert_eq!(trc(fx, "preview", "SmartArt Design"), "Diagram-Preview-FX");
    let ctx = egui::Context::default();
    let fx =
        fixture_host(&ctx, "x-fixture", "\tDiagram Design\tDiagram-FX\npreview\tDiagram Design\tDiagram-Preview-FX\n\tDiagram Styles\tStyles-FX\n");
    assert_eq!(current(), fx);
    assert_eq!(get("preview", "SmartArt Design"), Some("Diagram-Preview-FX"));
    assert_eq!(location("SmartArt Design › Diagram Styles"), "Diagram-FX › Styles-FX");
    apply_language(Lang::EN);
}
