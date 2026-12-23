//! `cargo xtask i18n-report`: function help the Chinese catalogs in `crates/ui-egui/src/i18n/` don't
//! translate yet. It shows in English, so the report always succeeds; `cargo xtask ci` runs it
//! first so the list shows in the gate log.
//!
//! A catalog's keys are the string literals that start a match arm (`"key" => …`). With the `engine`
//! feature the report compares them with the English in the function catalog: descriptions
//! (`zh_functions.rs`) and the per-argument help of the Function Arguments dialog (`zh.rs`).

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;

/// Keys listed per section; the rest are counted.
const LIST_CAP: usize = 50;

pub fn run(root: &Path) -> Result<(), String> {
    let keys = |file: &str| {
        let path = root.join("crates/ui-egui/src/i18n").join(file);
        std::fs::read_to_string(&path).map(|source| catalog_keys(&source)).map_err(|e| format!("can't read {}: {e}", path.display()))
    };
    print!("{}", function_help(&keys("zh_functions.rs")?));
    print!("{}", argument_help(&keys("zh.rs")?));
    Ok(())
}

fn list<'a>(out: &mut String, keys: impl Iterator<Item = &'a str>, count: usize) {
    for key in keys.take(LIST_CAP) {
        let _ = writeln!(out, "      {key:?}");
    }
    if count > LIST_CAP {
        let _ = writeln!(out, "      … and {} more", count - LIST_CAP);
    }
}

/// Function descriptions without a Chinese row, and rows whose English the function catalog no
/// longer has.
#[cfg(feature = "engine")]
fn function_help(have: &BTreeSet<String>) -> String {
    let catalog = gridcraft_engine::cmd::formulas::function_list();
    let known: BTreeSet<&str> = catalog.iter().filter_map(|f| f["description"].as_str()).collect();
    let missing: Vec<&str> = known.iter().copied().filter(|key| !have.contains(*key)).collect();
    let stale: Vec<&str> = have.iter().map(String::as_str).filter(|key| !known.contains(key)).collect();
    let mut out = String::new();
    for (what, keys) in [("missing", missing), ("keyed by English the function catalog no longer has", stale)] {
        let _ = writeln!(out, "i18n-report: function descriptions: {} {what}", keys.len());
        list(&mut out, keys.iter().copied(), keys.len());
    }
    out
}

/// The English per-argument help sentences of the Function Arguments dialog, each a key that
/// `Language::tr` looks up in the interface catalog.
#[cfg(feature = "engine")]
pub fn argument_help_keys() -> BTreeSet<String> {
    use gridcraft_engine::functions::params;
    params::described().filter_map(|(function, param)| params::describe(function, param)).map(str::to_owned).collect()
}

#[cfg(not(feature = "engine"))]
pub fn argument_help_keys() -> BTreeSet<String> {
    BTreeSet::new()
}

/// The per-argument help sentences without a Chinese row.
fn argument_help(have: &BTreeSet<String>) -> String {
    let keys = argument_help_keys();
    let missing: Vec<&String> = keys.iter().filter(|key| !have.contains(*key)).collect();
    let mut out = format!("i18n-report: function argument help: {} of {} missing\n", missing.len(), keys.len());
    list(&mut out, missing.iter().map(|key| key.as_str()), missing.len());
    out
}

#[cfg(not(feature = "engine"))]
fn function_help(_: &BTreeSet<String>) -> String {
    String::new()
}

/// The keys of one catalog source: string literals that start a match arm.
/// Comments and the test module are skipped.
pub fn catalog_keys(source: &str) -> BTreeSet<String> {
    let source = source.split("#[cfg(test)]").next().unwrap_or(source);
    let mut keys = BTreeSet::new();
    for (value, end) in literals(source) {
        let after = source.get(end..).unwrap_or("").trim_start();
        if after.starts_with("=>") {
            keys.insert(value);
        }
    }
    keys
}

/// The character a `\u{...}` escape stands for, if it names a valid code point.
fn unicode_escape(chars: &mut std::iter::Peekable<std::str::CharIndices<'_>>) -> Option<char> {
    let mut hex = String::new();
    for (_, c) in chars.by_ref() {
        match c {
            '}' => break,
            '{' => {}
            c => hex.push(c),
        }
    }
    u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32)
}

/// The value of a string literal whose opening quote was just read, and the byte offset past
/// its closing quote (`len`, the source's length, when it is never closed).
fn string_literal(chars: &mut std::iter::Peekable<std::str::CharIndices<'_>>, len: usize) -> (String, usize) {
    let mut value = String::new();
    let mut end = len;
    while let Some((j, c)) = chars.next() {
        match c {
            '"' => {
                end = j + 1;
                break;
            }
            '\\' => match chars.next().map(|(_, c)| c) {
                Some('n') => value.push('\n'),
                Some('t') => value.push('\t'),
                Some('r') => value.push('\r'),
                Some('0') => value.push('\0'),
                Some(c @ ('\\' | '"' | '\'')) => value.push(c),
                Some('u') => {
                    if let Some(c) = unicode_escape(chars) {
                        value.push(c);
                    }
                }
                // A line continuation skips the newline and the next line's indentation.
                Some('\n') => {
                    while chars.peek().is_some_and(|(_, c)| c.is_whitespace()) {
                        chars.next();
                    }
                }
                _ => {}
            },
            c => value.push(c),
        }
    }
    (value, end)
}

/// Every string literal outside `//` comments: its decoded value, and the byte offset just
/// past its closing quote.
fn literals(source: &str) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    let mut chars = source.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c == '/' && source.get(i..).is_some_and(|rest| rest.starts_with("//")) {
            for (_, c) in chars.by_ref() {
                if c == '\n' {
                    break;
                }
            }
            continue;
        }
        if c != '"' {
            continue;
        }
        let (value, end) = string_literal(&mut chars, source.len());
        out.push((value, end));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_match_arms() {
        let source = r#"
pub(super) fn translate(text: &str) -> Option<&'static str> {
    Some(match text {
        "Paste" => "粘贴", // "Commented" => "x",
        "Line\nbreak \"quoted\"" => {
            "行"
        }
        _ => return None,
    })
}
#[cfg(test)]
mod tests { fn f() { match "" { "Test only" => {} _ => {} } } }
"#;
        assert_eq!(catalog_keys(source).iter().map(String::as_str).collect::<Vec<_>>(), ["Line\nbreak \"quoted\"", "Paste"]);
    }
}
