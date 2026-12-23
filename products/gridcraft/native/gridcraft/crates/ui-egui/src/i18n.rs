//! Interface translations. Command ids and document text stay stable; only interface chrome is
//! translated, looked up by its English text. Text without a translation stays in English.
//!
//! The system decides the language, as on macOS: the desktop app asks for it once at start
//! ([`Language::system`]) and keeps it in [`crate::SheetApp::language`]. There is no setting for it.
//!
//! CJK fonts stay system-provided: [`crate::theme`] appends available CJK faces to every family so
//! Chinese labels and workbook text can render without bundling font files.

mod zh;
mod zh_functions;
mod zh_messages;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    En,
    Zh,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::En, Self::Zh];

    #[cfg(not(target_arch = "wasm32"))]
    fn from_tag(tag: &str) -> Option<Self> {
        match tag.trim().split(['-', '_', '.', '@']).next()?.to_ascii_lowercase().as_str() {
            "en" | "c" | "posix" => Some(Self::En),
            "zh" => Some(Self::Zh),
            _ => None,
        }
    }

    /// The first of the user's preferred languages GridCraft has, English when it has none.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn system() -> Self {
        sys_locale::get_locales().find_map(|tag| Self::from_tag(&tag)).unwrap_or_default()
    }

    pub fn formula_locale(self) -> gridcraft_engine::formula::FormulaLocale {
        gridcraft_engine::formula::FormulaLocale::En
    }

    /// Translates an interface label; untranslated labels fall back to English.
    ///
    /// A label that needs two translations (Home's text "Orientation" vs Page Layout's print
    /// "Orientation") is keyed `context|label`: English shows only the part after the `|`.
    pub fn tr(self, text: &str) -> &str {
        self.translated(text).unwrap_or_else(|| text.rsplit_once('|').map_or(text, |(_, label)| label))
    }

    /// A ribbon tab's name: the catalog's `Tab|name` row, else the plain label.
    pub fn tr_tab(self, tab: &str) -> &str {
        self.translated(&format!("Tab|{tab}")).unwrap_or_else(|| self.tr(tab))
    }

    /// The catalog entry for `text`, if this language has one.
    fn translated(self, text: &str) -> Option<&'static str> {
        #[cfg(test)]
        if let Some(t) = TEST_CATALOG.with(|c| c.borrow().iter().find(|(k, _)| *k == text).map(|(_, v)| *v)) {
            return Some(t);
        }
        match self {
            Self::En => None,
            Self::Zh => zh::translate(text),
        }
    }

    /// Translates `template`, then fills in its `{name}` placeholders (see [`fill`]).
    pub fn tr_fill(self, template: &str, values: &[(&str, &str)]) -> String {
        fill(self.tr(template), values)
    }

    /// An error, notice or toast in this language. Messages are kept in English (the control
    /// channel and scripts read them) and translated where they are shown: by their catalog row, or
    /// by the template they were filled in from ([`zh_messages`]).
    pub(crate) fn tr_error(self, message: &str) -> String {
        let message = if message.starts_with("command `") { crate::clean_error(message) } else { message.to_owned() };
        if let Some(text) = self.translated(&message) {
            return text.to_owned();
        }
        match self {
            Self::En => message,
            Self::Zh => zh_messages::translate(&message).unwrap_or(message),
        }
    }

    /// An undo step's name: the label of the command that made it, without the "…".
    pub(crate) fn tr_step(self, label: &str) -> String {
        match self.translated(&format!("{label}…")) {
            Some(text) => text.trim_end_matches('…').to_owned(),
            None => self.tr_error(&self.tr_object(label)),
        }
    }

    /// An object's name. The engine names an object without a name of its own after its kind and
    /// number ("Chart 3", "Spin Button 5"); the kind is translated.
    pub(crate) fn tr_object(self, name: &str) -> String {
        let numbered = name.rsplit_once(' ').filter(|(_, number)| number.bytes().all(|b| b.is_ascii_digit()));
        match numbered.and_then(|(kind, number)| Some((self.translated(&format!("Object|{kind}"))?, number))) {
            Some((kind, number)) => format!("{kind} {number}"),
            None => name.to_owned(),
        }
    }

    /// A worksheet function's description in this language, looked up by the English text of the
    /// function catalog; `None` when untranslated, and the help shows the English.
    pub fn function_description(self, english: &str) -> Option<&'static str> {
        match self {
            Self::En => None,
            Self::Zh => zh_functions::description(english),
        }
    }
}

/// Fills in the `{name}` placeholders of a translated template in one pass, so a value that itself
/// holds `{…}` (a macro or sheet name) is shown as it is and never filled again. A placeholder
/// without a value stays as written.
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        let value = after.split_once('}').and_then(|(name, tail)| values.iter().find(|(key, _)| *key == name).map(|(_, value)| (*value, tail)));
        match value {
            Some((value, tail)) => {
                out.push_str(value);
                rest = tail;
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The values that [`fill`] puts into `template` to give `text`, or `None` when `text` has
/// another shape. A `{name}` of lowercase letters and `_` is a placeholder; any other `{` is
/// text. Each placeholder takes the text up to the first copy of the literal after it (the last
/// one takes the rest), and a match counts only when filling the values back in gives `text`.
pub fn unfill<'a>(template: &'a str, text: &'a str) -> Option<Vec<(&'a str, &'a str)>> {
    enum Part<'a> {
        Text(String),
        Value(&'a str),
    }
    let mut parts = Vec::new();
    let mut literal = String::new();
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('{') {
        literal.push_str(before);
        match after.split_once('}').filter(|(name, _)| !name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')) {
            Some((name, tail)) => {
                parts.push(Part::Text(std::mem::take(&mut literal)));
                parts.push(Part::Value(name));
                rest = tail;
            }
            None => {
                literal.push('{');
                rest = after;
            }
        }
    }
    literal.push_str(rest);
    parts.push(Part::Text(literal));

    // `parts` alternates text and placeholder, starting and ending with (maybe empty) text.
    let mut values = Vec::new();
    let mut rest = text;
    for (i, part) in parts.iter().enumerate() {
        match part {
            Part::Text(literal) => rest = rest.strip_prefix(literal.as_str())?,
            Part::Value(name) => {
                let Some(Part::Text(next)) = parts.get(i + 1) else { return None };
                let len = if i + 2 == parts.len() { rest.strip_suffix(next.as_str())?.len() } else { rest.find(next.as_str())? };
                values.push((*name, &rest[..len]));
                rest = &rest[len..];
            }
        }
    }
    (rest.is_empty() && fill(template, &values) == text).then_some(values)
}

#[cfg(test)]
thread_local! {
    static TEST_CATALOG: std::cell::RefCell<Vec<(&'static str, &'static str)>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
pub(crate) fn set_test_catalog(rows: &[(&'static str, &'static str)]) {
    TEST_CATALOG.with(|c| *c.borrow_mut() = rows.to_vec());
}

/// egui context-data key holding the language of the frame being drawn. Widgets that only get a
/// `Ui` (not the app) read it to translate their labels; [`set_current`] writes it once per frame.
fn lang_key() -> egui::Id {
    egui::Id::unique("gridcraft.language")
}

/// The language the current frame is drawing in. `En` when unset.
pub fn current(ctx: &egui::Context) -> Language {
    ctx.data(|d| d.get_temp(lang_key())).unwrap_or_default()
}

/// Translates `text` into the language of the frame being drawn.
pub(crate) fn tr<'a>(ui: &egui::Ui, text: &'a str) -> &'a str {
    current(ui.ctx()).tr(text)
}

/// Translates `template` into the language of the frame being drawn and fills it in (see [`fill`]).
pub(crate) fn tr_fill(ui: &egui::Ui, template: &str, values: &[(&str, &str)]) -> String {
    current(ui.ctx()).tr_fill(template, values)
}

/// Sets the language for the current frame; call once per frame before anything is drawn.
pub fn set_current(ctx: &egui::Context, language: Language) {
    ctx.data_mut(|d| d.insert_temp(lang_key(), language));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every shipped catalog names GridCraft's own Diagram and Decorative Text features, and
    /// Diagram never repeats that catalog's chart word (both sit on the Insert tab).
    #[test]
    fn every_catalog_has_distinct_diagram_and_decorative_text() {
        for language in Language::ALL.into_iter().filter(|l| *l != Language::En) {
            let diagram = language.translated("Diagram");
            assert!(diagram.is_some(), "{language:?}: Diagram");
            assert!(language.translated("Decorative Text").is_some(), "{language:?}: Decorative Text");
            for chart in ["Chart", "Charts"] {
                if let Some(chart_text) = language.translated(chart) {
                    assert_ne!(diagram, Some(chart_text), "{language:?}: Diagram equals {chart}");
                }
            }
        }
    }

    #[test]
    fn untranslated_text_falls_back_to_english() {
        for language in Language::ALL {
            assert_eq!(language.tr("Sheet1!A1"), "Sheet1!A1");
            assert_eq!(language.tr("Not in any catalog|Untranslated"), "Untranslated");
        }
        assert_eq!(Language::En.tr_tab("Insert"), "Insert");
        // A `context|label` key shows only its label in English.
        assert_eq!(Language::En.tr("Page Layout|Orientation"), "Orientation");
        // Errors drop the `command `id`:` prefix before translating; an untranslated one stays whole.
        assert_eq!(Language::Zh.tr_error("command `chart`: Select a chart first."), Language::Zh.tr("Select a chart first."));
        assert_eq!(Language::Zh.tr_error("Sheet|Unknown failure"), "Sheet|Unknown failure");
        assert_eq!(Language::Zh.tr_error("Printer Office: permission denied"), "Printer Office: permission denied");
    }

    /// The screen-reader names for the formula-bar controls must be translated in every catalog
    /// (no silent English fallback) and stay single-line labels.
    #[test]
    fn accessible_control_names_are_translated_in_every_catalog() {
        for key in ["Name Box", "Cell Editor", "Font Size", "Sheet Name", "Text Box"] {
            for language in Language::ALL {
                let shown = language.tr(key);
                assert!(!shown.contains('\n'), "{language:?}: {key:?} is not a single-line label: {shown:?}");
                if language != Language::En {
                    assert_ne!(shown, key, "{language:?} falls back to English for {key:?}");
                }
            }
        }
    }

    /// The right-drag fill menu's Linear Trend and Growth Trend have a row in every catalog, with
    /// no English fallback.
    #[test]
    fn trend_fill_labels_are_translated_in_every_catalog() {
        for key in ["Linear Trend", "Growth Trend"] {
            assert_eq!(Language::En.tr(key), key);
            for language in Language::ALL.into_iter().filter(|l| *l != Language::En) {
                let shown = language.translated(key).unwrap_or_else(|| panic!("{language:?}: no row for {key:?}"));
                assert!(!shown.trim().is_empty() && !shown.contains('\n'), "{language:?}: bad translation of {key:?}: {shown:?}");
                assert_ne!(shown, key, "{language:?}: the row for {key:?} is still English");
            }
        }
    }

    /// The note under a validation list that was cut short is a sentence, not a feature name: a
    /// catalog without it shows the English sentence in the middle of a translated interface.
    #[test]
    fn the_cut_short_list_note_is_translated_in_every_catalog() {
        let key = crate::grid::editor::LIST_MORE_NOTE;
        for language in Language::ALL {
            let shown = language.tr(key);
            assert!(!shown.contains('\n'), "{language:?}: {key:?} is not a single line: {shown:?}");
            if language != Language::En {
                assert_ne!(shown, key, "{language:?} falls back to English for {key:?}");
            }
        }
    }

    /// The Custom Sort dialog's own strings have a row in every catalog (no silent English
    /// fallback), keep the `{letters}` placeholder, and read as plain English in English.
    #[test]
    fn custom_sort_strings_are_translated_in_every_catalog() {
        let keys = [
            "Sort by",
            "Then by",
            "My list has headers",
            "Cell Values",
            "Cell Color",
            "Font Color",
            "A to Z",
            "Z to A",
            "Add Level",
            "Delete Level",
            "Copy Level",
            "Move Up",
            "Move Down",
            "Order",
            "Sort On",
            "Sort|Column",
            "Column {letters}",
            "Smallest to Largest",
            "Largest to Smallest",
            "Close the Sort dialog before switching or changing worksheets.",
            "Return to the original worksheet to sort, or cancel.",
        ];
        for key in keys {
            let english = key.rsplit_once('|').map_or(key, |(_, label)| label);
            assert_eq!(Language::En.tr(key), english);
            for language in Language::ALL.into_iter().filter(|l| *l != Language::En) {
                let shown = language.translated(key).unwrap_or_else(|| panic!("{language:?}: no row for {key:?}"));
                assert!(!shown.trim().is_empty() && !shown.contains('|'), "{language:?}: bad translation of {key:?}: {shown:?}");
                assert_eq!(shown.contains("{letters}"), key.contains("{letters}"), "{language:?}: placeholder of {key:?}: {shown:?}");
            }
        }
    }

    /// The fill-handle menus (the right-drag menu and the Auto Fill Options button) and the
    /// Home › Fill menu have a row in every catalog, with no silent English fallback (#4458).
    #[test]
    fn fill_menu_labels_are_translated_in_every_catalog() {
        let keys = [
            "Copy Cells",
            "Fill Series",
            "Fill Formatting Only",
            "Fill Without Formatting",
            "Fill Days",
            "Fill Weekdays",
            "Fill Months",
            "Fill Years",
            "Auto Fill Options",
            "Series…",
            "Down",
            "Up",
        ];
        for key in keys {
            assert_eq!(Language::En.tr(key), key);
            for language in Language::ALL.into_iter().filter(|l| *l != Language::En) {
                let shown = language.translated(key).unwrap_or_else(|| panic!("{language:?}: no row for {key:?}"));
                assert!(!shown.trim().is_empty() && !shown.contains('\n'), "{language:?}: bad translation of {key:?}: {shown:?}");
                assert_ne!(shown, key, "{language:?}: the row for {key:?} is still English");
            }
        }
    }

    #[test]
    fn fill_puts_each_value_in_once() {
        // A value holding a placeholder (a macro named `{steps}`) is shown as it is.
        assert_eq!(fill("Ran macro “{name}” ({steps} steps)", &[("name", "{steps}"), ("steps", "3")]), "Ran macro “{steps}” (3 steps)");
        assert_eq!(fill("{a} and {b}, {a}", &[("a", "1")]), "1 and {b}, 1", "a placeholder without a value stays");
        assert_eq!(fill("{ unclosed", &[("unclosed", "x")]), "{ unclosed");
        assert_eq!(fill("50% {}", &[]), "50% {}");
        assert_eq!(Language::En.tr_fill("Sheets: {sheets}", &[("sheets", "Sheet1, Sheet2")]), "Sheets: Sheet1, Sheet2");
    }

    #[test]
    fn unfill_reads_back_what_fill_put_in() {
        assert_eq!(unfill("Expected '{expected}', got '{got}'", "Expected '}', got 'EOF'"), Some(vec![("expected", "}"), ("got", "EOF")]));
        assert_eq!(
            unfill("Mismatch: \\begin{{begin}} matched by \\end{{end}}", "Mismatch: \\begin{a} matched by \\end{b}"),
            Some(vec![("begin", "a"), ("end", "b")])
        );
        assert_eq!(unfill("{command} valid only here", "\\hline valid only here"), Some(vec![("command", "\\hline")]));
        assert_eq!(unfill("Undefined control sequence: {name}", "Undefined control sequence: \\foo"), Some(vec![("name", "\\foo")]));
        assert_eq!(unfill("Double superscript", "Double superscript"), Some(vec![]));
        // The last placeholder runs to the closing literal, so a longer message is read whole.
        assert_eq!(unfill("Invalid type '{type}'", "Invalid type 'a' after 'b'"), Some(vec![("type", "a' after 'b")]));
        assert_eq!(unfill("Expected '{expected}', got '{got}'", "Expected } here"), None);
        assert_eq!(unfill("Expected '{expected}'", "Expected 'x' later"), None);
        assert_eq!(unfill("Mismatched {command}", "Mismatch: x"), None);
    }

    /// The templates the UI translates first and fills in after (status bar, toasts, dialog
    /// notes and titles) keep their placeholders in every catalog, so no value goes missing.
    #[test]
    fn filled_in_templates_keep_their_placeholders() {
        let placeholders = |s: &str| {
            let mut names = s.split('{').skip(1).filter_map(|rest| rest.split_once('}').map(|(name, _)| name.to_string())).collect::<Vec<_>>();
            names.sort();
            names
        };
        for template in [
            "Circular References: {cell}",
            "Goal Seeking found a solution: {value}",
            "Width: {chars} ({pixels} pixels)",
            "Height: {points} ({pixels} pixels)",
            "Picture: {alt}",
            "Sheets: {sheets}",
            "Hidden: {sheets}",
            "Format Control: {name}",
            "Error at character {position}: {message}",
            "Saved macro “{name}” ({steps} step)",
            "Saved macro “{name}” ({steps} steps)",
            "without {key}: another macro took it while recording",
            "Macro “{name}” stopped: {message}",
            "Ran macro “{name}” ({steps} step)",
            "Ran macro “{name}” ({steps} steps)",
        ] {
            for language in Language::ALL {
                let text = language.tr(template);
                assert_eq!(placeholders(text), placeholders(template), "{language:?}: {template:?} => {text:?}");
                assert!(!text.contains('\n'), "{language:?}: {template:?} => {text:?}");
            }
        }
    }

    #[test]
    fn paste_special_add_and_text_to_columns_comma_have_their_own_keys() {
        // "Add" is also the Solver button and "Comma" also the cell style (Chinese Excel: 加 vs
        // 添加, 逗号 vs 千位分隔), so the two dialog options are keyed by context. English
        // shows the plain label, and a catalog that translates the plain label translates the
        // keyed one too, so the dialog option doesn't fall back to English.
        for (keyed, plain) in [("Paste Special|Add", "Add"), ("Text to Columns|Comma", "Comma")] {
            assert_eq!(Language::En.tr(keyed), plain);
            for language in Language::ALL {
                let shown = language.tr(keyed);
                assert!(!shown.contains('|'), "{language:?} shows a context prefix for {keyed}: {shown}");
                if language.tr(plain) != plain {
                    assert_ne!(shown, plain, "{language:?} translates {plain:?} but not {keyed:?}");
                }
            }
        }
    }

    #[test]
    fn translations_never_show_the_context_prefix() {
        // `tr` returns a found translation as it is, so a catalog that keeps `context|` in its
        // value shows it on screen.
        let keys = ["Page Layout|Orientation", "Options|General", "Options|Save", "Sheet Options|View"];
        for english in keys {
            for language in Language::ALL {
                let shown = language.tr(english);
                assert!(!shown.contains('|'), "{language:?} shows a context prefix for {english}: {shown}");
            }
        }
    }

    #[test]
    fn a_language_saved_by_an_older_version_is_ignored() {
        let ui: crate::UiState = serde_json::from_str(r#"{"dark": true, "language": "zh"}"#).unwrap();
        assert!(ui.dark);
        assert!(!serde_json::to_string(&ui).unwrap().contains("language"));
    }

    #[test]
    fn tags_reduce_to_supported_languages() {
        for (tag, language) in [
            ("en_US", Some(Language::En)),
            ("zh", Some(Language::Zh)),
            ("ZH_cn.UTF-8", Some(Language::Zh)),
            ("zh-Hans-CN", Some(Language::Zh)),
            ("zh-TW", Some(Language::Zh)),
            ("C.UTF-8", Some(Language::En)),
            ("ja", None),
        ] {
            assert_eq!(Language::from_tag(tag), language, "{tag}");
        }
    }
}
