use super::*;

const ZH: fn() -> Lang = || Lang::from_code("zh-hans").expect("zh-hans registered");

/// Skips a test that needs the embedded catalogs when none were embedded (`CRAFT_I18N_DIR`
/// unset): the interface is then English only.
macro_rules! needs_catalogs {
    () => {
        if !needs_catalogs() {
            return;
        }
    };
}

/// The rows of `text` (catalog format) as (context, English source, translation), escapes
/// undone; comments, blank and malformed lines left out.
fn rows(text: &str) -> Vec<(String, String, String)> {
    let unescape = |s: &str| s.replace("\\\\", "\u{0}").replace("\\n", "\n").replace("\\t", "\t").replace('\u{0}', "\\");
    text.lines()
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let mut c = l.split('\t');
            let (Some(context), Some(source), Some(translation), None) = (c.next(), c.next(), c.next(), c.next()) else { return None };
            Some((unescape(context), unescape(source), unescape(translation)))
        })
        .collect()
}

/// The embedded PdfCraft catalog of `code` (not the shared one), `""` without one.
fn app_catalog(code: &str) -> &'static str {
    CRAFT_I18N.iter().find(|(c, ..)| *c == code).map_or("", |(_, _, app)| *app)
}

#[test]
fn the_macos_bundle_declares_every_interface_language() {
    // AppKit translates its own dialogs (open and save panels) only into the languages the app
    // bundle declares, so `CFBundleLocalizations` must list every entry of `LANGUAGES`.
    let plist = include_str!("../../../../packaging/macos/Info.plist.in");
    let block = plist.split("<key>CFBundleLocalizations</key>").nth(1).expect("the template declares CFBundleLocalizations");
    let block = block.split("</array>").next().expect("the declaration is an array");
    let declared: Vec<String> = block.split("<string>").skip(1).filter_map(|s| s.split("</string>").next()).map(str::to_lowercase).collect();
    assert_eq!(declared, LANGUAGES, "packaging/macos/Info.plist.in and LANGUAGES list different languages");
}

#[test]
fn keyboard_key_names_have_a_separate_context_and_english_fallback() {
    let keys = fixture_lang("x-keys", "key\tDelete\tEntf\n\tDelete\tLöschen\n\tOpen\tÖffnen\n");
    let previous = current();
    set_current(keys);
    assert_eq!(key_name("Delete"), "Entf");
    assert_eq!(t("Delete"), "Löschen");
    assert_eq!(key_name("Open"), "Open", "a missing key name must not borrow a command translation");
    set_current(Lang::EN);
    assert_eq!(key_name("Delete"), "Delete");
    set_current(previous);
}

#[test]
fn shortcuts_are_written_with_the_key_names_of_the_current_language() {
    use pdfcraft_engine::commands::Shortcut;
    let chord = Shortcut::cmd_shift("S");
    let german = fixture_lang("x-chords", "key\tCtrl\tStrg\nkey\tShift\tUmschalt\nkey\tDelete\tEntf\n");
    let previous = current();
    set_current(german);
    assert_eq!(crate::commands::shortcut_text(chord, false), "Strg+Umschalt+S");
    assert_eq!(crate::commands::shortcut_text(Shortcut::cmd("Delete"), false), "Strg+Entf");
    assert_eq!(crate::commands::shortcut_text(chord, true), "⇧⌘S", "macOS keeps its symbols");
    set_current(Lang::EN);
    assert_eq!(crate::commands::shortcut_text(chord, false), "Ctrl+Shift+S");
    set_current(previous);
}

/// Every Chinese locale gets Simplified Chinese, and the first supported tag of the user's list wins.
#[test]
fn system_locales_map_to_languages() {
    assert_eq!(lang_from_tag("en_US.UTF-8"), Some(Lang::EN));
    assert_eq!(lang_from_tag("C"), Some(Lang::EN));
    assert_eq!(lang_from_tag("fr-FR"), None);
    assert_eq!(lang_from_tag(""), None);
    let first = |tags: &[&str]| first_supported(tags.iter().map(|t| t.to_string()));
    assert_eq!(first(&["fr-FR"]), Lang::EN);
    assert_eq!(first(&[]), Lang::EN);
    needs_catalogs!();
    for tag in ["zh", "zh-CN", "zh_CN.UTF-8", "zh-Hant-TW"] {
        assert_eq!(lang_from_tag(tag), Some(ZH()), "{tag}");
    }
    assert_eq!(first(&["fr-FR", "zh-CN", "en-US"]), ZH());
    assert_eq!(first(&["en-US", "zh-CN"]), Lang::EN);
}

/// PdfCraft offers exactly the languages in `LANGUAGES` when craft-i18n is embedded, and English
/// alone when it isn't: a missing catalog never fails, it shows English.
#[test]
fn the_languages_offered_are_the_embedded_ones_of_the_list() {
    let all: Vec<&str> = Lang::all().map(Lang::code).collect();
    if !catalogs_embedded() {
        assert_eq!(all, ["en"]);
        assert_eq!(Lang::from_code("zh-hans"), None);
        assert_eq!(tr(Lang::EN, "File"), "File");
        return;
    }
    assert_eq!(all, LANGUAGES, "every language PdfCraft lists has its catalog in craft-i18n");
    assert!(Lang::from_code("pseudo").is_none(), "the pseudo locale is never offered");
}

/// Every literal passed to `tl!(…)` or `crate::i18n::t(…)` in the UI source (test modules
/// aside), unescaped, including literals on a line of their own.
fn ui_literals() -> std::collections::BTreeSet<String> {
    let mut stack = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    let mut literals = std::collections::BTreeSet::new();
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(dir).expect("UI source directory") {
            let path = entry.expect("UI source entry").path();
            if path.is_dir() {
                if path.file_name().is_some_and(|name| name != "i18n") {
                    stack.push(path);
                }
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let source = std::fs::read_to_string(path).expect("UI source file").replace("\r\n", "\n");
                let source = source.replace("crate::i18n::t(", "tl!(");
                let mut rest = source.split("#[cfg(test)]\nmod ").next().unwrap_or_default();
                while let Some((_, after)) = rest.split_once("tl!(") {
                    let after = after.trim_start();
                    let Some(after) = after.strip_prefix('"') else {
                        rest = after;
                        continue;
                    };
                    let mut escaped = false;
                    let end = after
                        .char_indices()
                        .find_map(|(i, c)| {
                            if c == '"' && !escaped {
                                return Some(i);
                            }
                            escaped = c == '\\' && !escaped;
                            None
                        })
                        .expect("closed tl! literal");
                    let (raw, tail) = after.split_at(end);
                    let argument_end = tail.strip_prefix('"').expect("closing quote").trim_start();
                    let literal_call =
                        argument_end.starts_with(')') || argument_end.strip_prefix(',').is_some_and(|rest| rest.trim_start().starts_with(')'));
                    if literal_call {
                        let label: String = serde_json::from_str(&format!("\"{raw}\"")).expect("UI literal escapes");
                        literals.insert(label);
                    }
                    rest = tail.strip_prefix('"').expect("closing quote");
                }
            }
        }
    }
    literals
}

/// Each translated label of a visible signature that runs into its value keeps a separator
/// at its end.
#[test]
fn signature_appearance_labels_keep_their_separator() {
    needs_catalogs!();
    let english = pdfcraft_engine::sign::AppearanceLabels::default();
    for lang in Lang::all().filter(|l| *l != Lang::EN) {
        for (field, label) in english.fields() {
            let said = tr(lang, label);
            if field != "signed_by" {
                assert!(said.ends_with(' ') || said.ends_with('：'), "{}: the {field} label runs into its value: {said:?}", lang.code());
            }
        }
    }
}

#[test]
fn history_labels_keep_captured_names() {
    set_current(Lang::EN);
    assert_eq!(command_label("Undo Fill in Save {e}"), "Undo Fill in Save {e}");
    needs_catalogs!();
    set_current(ZH());
    assert_eq!(action_label("Insert pages from Save {e}.pdf"), "从 Save {e}.pdf 插入页面");
    assert_eq!(command_label("Undo Insert pages from Save {e}.pdf"), "撤销从 Save {e}.pdf 插入页面");
    assert_eq!(action_label("Untranslated custom action"), "Untranslated custom action");
    assert_eq!(menu_label("file.open", "Open…"), "打开…");
    set_current(Lang::EN);
}

/// An `@id` row that drops the English label's trailing `…` or changes its `{placeholders}` is not
/// used, by the menus or by `tr_id`: the label's translation shows instead. craft-i18n checks
/// neither for `@id` rows, whose source is the command id.
#[test]
fn an_id_row_that_changes_the_label_s_shape_is_not_used() {
    let l = fixture_lang(
        "x-shape",
        "@id\tfile.open\tÖffnen\n@id\tfile.close\tSchließen {name}\n@id\tfile.save\tSichern…\n\tOpen…\tÖffnen…\n\tClose\tSchließen\n",
    );
    assert_eq!(tr_id(l, "file.open", "Open…"), "Öffnen…", "the row drops the ellipsis");
    assert_eq!(tr_id(l, "file.close", "Close"), "Schließen", "the row adds a placeholder");
    assert_eq!(tr_id(l, "file.save", "Save…"), "Sichern…", "a row that keeps the shape is used");
    set_current(l);
    assert_eq!(menu_label("file.open", "Open…"), "Öffnen…");
    assert_eq!(menu_label("file.close", "Close"), "Schließen");
    assert_eq!(menu_label("file.save", "Save…"), "Sichern…");
    set_current(Lang::EN);
    assert!(same_shape("{b} und {a}", "{a} and {b}"), "placeholders may be reordered");
    assert!(!same_shape("Öffnen {name…", "Open…"), "a placeholder left open");
    assert!(!same_shape("Öffnen name}…", "Open…"), "a closing brace without its opening one");
    assert!(!same_shape("{name}} öffnen", "Open {name}"), "a second closing brace");
}

/// Command ids go by PdfCraft's own `@id` rows only: the shared catalog's are keyed by the other
/// apps' command ids. The Undo/Redo phrases
/// are used only as a pair: a shared "Undo {action}" comes without its "Redo {action}".
#[test]
fn command_ids_and_undo_phrases_come_from_pdfcraft_s_own_rows() {
    let fx = fixture_lang(
        "x-own",
        "@id\tfile.close\tClose-FX\n\tUndo {action}\tFX-undo: {action}\n\tClose file\tClose file-FX\n\tUndo\tFX-U\n\tRedo\tFX-R\n",
    );
    assert_eq!(tr_id(fx, "file.close", "Close file"), "Close-FX", "a row of its own is used");
    set_current(fx);
    assert_eq!(menu_label("file.close", "Close file"), "Close-FX");
    assert_eq!(command_label("Undo Something"), "FX-U Something", "one phrase without its pair is not used");
    let pair = fixture_lang("x-pair", "\tUndo {action}\tFX-undo: {action}\n\tRedo {action}\tFX-redo: {action}\n");
    set_current(pair);
    assert_eq!(command_label("Undo Something"), "FX-undo: Something");
    assert_eq!(command_label("Redo Something"), "FX-redo: Something");
    set_current(Lang::EN);
}

/// The interface language used to be a setting: settings saved with it still load.
#[test]
fn settings_saved_with_a_language_still_load() {
    let mut app = crate::PdfCraftApp::for_unit_tests();
    app.apply_settings(&crate::settings::import_json(r#"{"language":"ja","default_zoom":"fit-page"}"#).0);
    assert_eq!(app.view_defaults.zoom_name(), "fit-page");
}

/// `{}` would read as a sentence about nothing in particular.
#[test]
fn chinese_keeps_the_holes_in_what_the_engine_says() {
    needs_catalogs!();
    let lists: [&[&str]; 5] = [
        pdfcraft_engine::a11y::WORDINGS,
        pdfcraft_engine::pdfa::WORDINGS,
        pdfcraft_engine::sign::pdf::WORDINGS,
        pdfcraft_engine::print::WORDINGS,
        pdfcraft_engine::field_table::WORDINGS,
    ];
    for wording in lists.into_iter().flatten() {
        let said = tr(ZH(), wording);
        // `{}` is one hole; `{name}` holes are named, and each name must survive by itself.
        assert_eq!(wording.matches("{}").count(), said.matches("{}").count(), "the Chinese of {wording:?} loses a hole: {said:?}");
        for hole in wording.split('{').skip(1).filter_map(|rest| rest.split_once('}')).map(|(name, _)| name).filter(|n| !n.is_empty()) {
            assert!(said.contains(&format!("{{{hole}}}")), "the Chinese of {wording:?} loses {{{hole}}}: {said:?}");
        }
    }
}

/// The language list is well-formed. Problems in the embedded catalogs are not failed: craft-i18n
/// checks its rows, a row PdfCraft can't use shows in English, and `translation_gaps_report`
/// lists the `@id` rows PdfCraft doesn't use ([`unused_id_rows`]).
#[test]
fn bundled_catalogs_are_consistent() {
    let mut codes = std::collections::HashSet::new();
    for code in LANGUAGES {
        assert!(codes.insert(code), "duplicate code {code}");
        assert!(code == code.to_ascii_lowercase() && !code.is_empty(), "{code}");
    }
    assert_eq!(LANGUAGES.first(), Some(&"en"), "English first: the source and the fallback");
    if !needs_catalogs() {
        return;
    }
    let problems = I18N.check_all();
    if !problems.is_empty() {
        println!("{} catalog rows are skipped (they show in English):\n{problems:#?}", problems.len());
    }
}

/// The `@id` rows of the embedded PdfCraft catalogs that are never shown, for the translation gaps
/// report: a row for a command PdfCraft doesn't have, and one that doesn't keep its label's
/// placeholders or trailing `…` ([`same_shape`]), whose label's translation shows instead. One
/// line each under a heading; empty when there are none.
fn unused_id_rows() -> String {
    let mut out = Vec::new();
    for lang in Lang::all().filter(|l| *l != Lang::EN) {
        for (_, id, translation) in rows(app_catalog(lang.code())).into_iter().filter(|(c, ..)| c == "@id") {
            if id == "language.name" {
                continue;
            }
            let Some(command) = pdfcraft_engine::commands::command(&id) else {
                out.push(format!("{}: @id {id:?} names a command PdfCraft doesn't have", lang.code()));
                continue;
            };
            if !same_shape(&translation, command.label) {
                let label = command.label;
                out.push(format!("{}: @id {id:?} doesn't keep the placeholders or ellipsis of {label:?}: {translation:?}", lang.code()));
            }
        }
    }
    if out.is_empty() {
        return String::new();
    }
    format!("{} @id rows not used (their label's translation shows):\n{}", out.len(), out.iter().map(|row| format!("  {row}\n")).collect::<String>())
}

/// The (context, English source) keys PdfCraft looks up: the UI source's literals, the commands,
/// All tools, the engine's own wordings, and every key of every embedded PdfCraft catalog (which
/// covers contextual, plural and dynamically looked-up strings the scan can't see).
fn english_keys() -> std::collections::BTreeSet<(String, String)> {
    use std::collections::BTreeSet;
    let mut plain: BTreeSet<String> = ui_literals();
    let mut add = |s: &str| {
        plain.insert(s.to_string());
    };
    for command in pdfcraft_engine::commands::COMMANDS {
        add(command.label);
        command.menu.into_iter().for_each(&mut add);
    }
    for group in pdfcraft_engine::catalog::TOOL_GROUPS {
        add(group.label);
        for section in group.sections {
            add(section.title);
            section.items.iter().for_each(|item| add(item.label));
        }
    }
    pdfcraft_engine::catalog::TOOL_CATEGORIES.iter().for_each(|category| add(category.label));
    let engine: [&[&str]; 9] = [
        pdfcraft_engine::a11y::WORDINGS,
        pdfcraft_engine::a11y::REPORT_WORDS,
        pdfcraft_engine::pdfa::WORDINGS,
        pdfcraft_engine::sign::pdf::WORDINGS,
        pdfcraft_engine::sign::pdf::kind::ALL,
        pdfcraft_engine::print::WORDINGS,
        pdfcraft_engine::EDIT_LABELS,
        pdfcraft_engine::BATCH_LABELS,
        pdfcraft_engine::field_table::WORDINGS,
    ];
    engine.into_iter().flatten().for_each(|s| add(s));
    pdfcraft_engine::sign::AppearanceLabels::default().fields().into_iter().for_each(|(_, label)| add(label));
    // (context, source) keys; `@id` rows only reword a command label, which is in `plain`.
    let mut keys: BTreeSet<(String, String)> = plain.into_iter().map(|s| (String::new(), s)).collect();
    for (_, _, app) in CRAFT_I18N {
        keys.extend(rows(app).into_iter().filter(|(context, ..)| context != "@id").map(|(context, source, _)| (context, source)));
    }
    keys
}

/// The translation gaps report (`cargo xtask i18n-report`, a step of `cargo xtask ci`): for
/// each language, how many English strings it has no translation for, and the first few, and how
/// many are kept in English (a row whose translation is the English itself). It never fails: a
/// missing string shows in English, and its row goes into `shared/craft-i18n`. Without embedded
/// catalogs it says so.
///
/// The English strings are the UI source's literals, the commands, All tools, the engine's
/// own wordings, and every key of every embedded PdfCraft catalog (which covers contextual,
/// plural and dynamically looked-up strings the scan can't see).
#[test]
fn translation_gaps_report() {
    const SHOWN: usize = 3;
    if !catalogs_embedded() {
        println!("{REPORT_START}\nTranslation gaps: skipped, built without craft-i18n (set CRAFT_I18N_DIR to shared/craft-i18n)\n{REPORT_END}");
        return;
    }
    let keys = english_keys();
    let problems = I18N.check_all();
    let mut report = format!("Translation gaps: {} English strings; {} catalog rows skipped (they show in English)\n", keys.len(), problems.len());
    for lang in Lang::all().filter(|l| *l != Lang::EN) {
        let found = |context: &str, source: &str| lang.i18n().get(lang.lang, context, source).map(str::to_owned);
        let missing: Vec<&(String, String)> = keys
            .iter()
            .filter(|(context, source)| match context.as_str() {
                "" => found("", source).is_none(),
                // A contextual lookup falls back to the plain translation.
                context => found(context, source).is_none() && (context == "@plural" || found("", source).is_none()),
            })
            .collect();
        let kept = keys.iter().filter(|(context, source)| context.is_empty() && found("", source).as_ref() == Some(source)).count();
        let mut line = format!("  {:<8} {:>5} missing, {kept:>4} kept in English", lang.code(), missing.len());
        for (i, (context, source)) in missing.iter().take(SHOWN).enumerate() {
            let mut shown: String = source.chars().take(48).collect();
            if shown.len() < source.len() {
                shown.push('…');
            }
            let key = if context.is_empty() { format!("{shown:?}") } else { format!("{context} / {shown:?}") };
            line.push_str(if i == 0 { ": " } else { ", " });
            line.push_str(&key);
        }
        if missing.len() > SHOWN {
            line.push_str(", …");
        }
        report.push_str(&line);
        report.push('\n');
    }
    report.push_str(&unused_id_rows());
    println!("{REPORT_START}\n{report}{REPORT_END}");
}

/// The lines `cargo xtask i18n-report` prints from the test output lie between these.
const REPORT_START: &str = "=== translation gaps ===";
const REPORT_END: &str = "=== end of translation gaps ===";

/// The stale-draft notice remains discoverable after the UI modules are reorganized.
#[test]
fn properties_stale_notice_is_in_translation_scan() {
    assert!(ui_literals().contains("The document changed. Reopen Document Properties to edit the current version."));
}
