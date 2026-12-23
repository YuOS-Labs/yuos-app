//! The interface fonts with and without the optional craft-fonts build input (`CRAFT_FONTS_DIR`).
//! Installed-face search and its order are the framework's `OnDemandFonts`; these tests guard
//! PdfCraft's own catalogs against its `UiFonts` input.

use egui::epaint::text::{FontDefinitions, Fonts, TextOptions};
use egui::{Color32, FontFamily, FontId};
use pdfcraft_ui_egui::fonts::ui_fonts;
use pdfcraft_ui_egui::i18n::Lang;

const JAPANESE: &str = "日本語の文字";
const CHINESE: &str = "简体中文欢迎";

/// The English interface's stack as one set of definitions: each family's chain, including the
/// faces asked after the system fonts.
fn definitions() -> FontDefinitions {
    ui_fonts(Lang::EN).stack().flat_definitions()
}

fn families() -> Vec<FontId> {
    vec![FontId::proportional(13.0), FontId::monospace(13.0)]
}

/// The bundled faces, with no craft-fonts and no installed system face: text symbols must keep
/// working with `PDFCRAFT_SYSTEM_FONTS=0`.
#[test]
fn bundled_monochrome_symbols_have_glyphs() {
    let mut fonts = Fonts::new(TextOptions::default(), definitions());
    for id in families() {
        for text in ["✔", "▲", "▼"] {
            assert!(fonts.has_glyphs(&id, text), "{id:?} lacks {text} in the interface stack");
        }
    }
}

/// Lays `text` out in every interface family and returns each galley's width.
fn layout_widths(fonts: &mut Fonts, text: &str) -> Vec<f32> {
    let mut view = fonts.with_pixels_per_point(2.0);
    families().into_iter().map(|id| view.layout_no_wrap(text.to_owned(), id, Color32::BLACK).size().x).collect()
}

/// Built with craft-fonts, Japanese text renders with real glyphs (no tofu) in every family,
/// from a craft-fonts face placed after the app's own fonts.
#[test]
fn japanese_ui_text_uses_craft_fonts() {
    if pdfcraft_fonts::ui_japanese_fonts().is_empty() {
        eprintln!("skipping japanese_ui_text_uses_craft_fonts: built without craft-fonts (set CRAFT_FONTS_DIR to run it)");
        return;
    }
    let defs = definitions();
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        let stack = &defs.families[&family];
        let first_jp = stack.iter().position(|n| n.starts_with("BIZ UDPGothic")).expect("BIZ UDPGothic is a fallback");
        let app_name = if family == FontFamily::Proportional { "Inter" } else { "JetBrainsMono" };
        let own = stack.iter().position(|n| n == app_name).expect("the app's own font");
        assert!(own < first_jp, "{family:?}: {stack:?}");
        assert!(pdfcraft_fonts::ui_japanese_fonts().iter().any(|face| face.name() == stack[first_jp]), "{stack:?}");
        for fallback in ["Hack", "emoji-monochrome", "Ubuntu-Light", "egui-icons"] {
            if let Some(index) = stack.iter().position(|name| name == fallback) {
                assert!(first_jp < index, "{family:?}: {stack:?}");
            }
        }
    }
    let mut fonts = Fonts::new(TextOptions::default(), defs);
    for id in families() {
        assert!(fonts.has_glyphs(&id, JAPANESE), "{id:?} lacks {JAPANESE}");
    }
    // Real glyphs are about a full em wide each; tofu boxes and missing glyphs are not.
    for w in layout_widths(&mut fonts, JAPANESE) {
        assert!(w > 13.0 * 0.8 * JAPANESE.chars().count() as f32, "{w}");
    }
}

/// Chinese mode orders the CJK fallback with the `Hans` group first, so one line never
/// mixes faces with different vertical metrics. Without a `Hans` face in the build input the
/// order part still holds; glyph coverage follows the craft-fonts checkout.
#[test]
fn chinese_ui_text_prefers_the_chinese_face() {
    if pdfcraft_fonts::ui_chinese_fonts().is_empty() {
        eprintln!("skipping chinese_ui_text_prefers_the_chinese_face: no Hans face bundled (set CRAFT_FONTS_DIR with a Chinese face to run it)");
        return;
    }
    if crate::support::skip_without_catalogs("chinese_ui_text_prefers_the_chinese_face") {
        return;
    }
    let Some(zh_hans) = Lang::from_code("zh-hans") else {
        eprintln!("skipping chinese_ui_text_prefers_the_chinese_face: zh-hans interface language is not available");
        return;
    };
    let defs = ui_fonts(zh_hans).stack().flat_definitions();
    let hans: Vec<String> = pdfcraft_fonts::ui_chinese_fonts().iter().map(|f| f.name()).collect();
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        let stack = &defs.families[&family];
        let first_zh = stack.iter().position(|n| hans.iter().any(|h| h == n)).expect("a Hans face is a fallback");
        let first_ja = stack.iter().position(|n| n.starts_with("BIZ UDPGothic")).expect("BIZ UDPGothic is a fallback");
        let own = stack.iter().position(|n| n == "Inter" || n == "JetBrainsMono").expect("the app's own font");
        assert!(own < first_zh && first_zh < first_ja, "{family:?}: {stack:?}");
    }
    let mut fonts = Fonts::new(TextOptions::default(), defs);
    for id in families() {
        assert!(fonts.has_glyphs(&id, CHINESE), "{id:?} lacks {CHINESE}");
    }
    for w in layout_widths(&mut fonts, CHINESE) {
        assert!(w > 13.0 * 0.8 * CHINESE.chars().count() as f32, "{w}");
    }
}

/// Without craft-fonts the interface fonts still install and lay out any text (Japanese falls
/// back to egui's replacement glyph) without panicking; Latin text is unaffected.
#[test]
fn ui_fonts_work_without_craft_fonts() {
    let mut fonts = Fonts::new(TextOptions::default(), definitions());
    for id in families() {
        assert!(fonts.has_glyphs(&id, "PdfCraft"), "{id:?}");
        assert_eq!(fonts.has_glyphs(&id, JAPANESE), !pdfcraft_fonts::ui_japanese_fonts().is_empty(), "{id:?}");
    }
    assert!(layout_widths(&mut fonts, JAPANESE).iter().all(|w| w.is_finite() && *w > 0.0));
    assert!(layout_widths(&mut fonts, "PdfCraft").iter().all(|w| *w > 20.0));
    let ctx = egui::Context::default();
    ui_fonts(Lang::EN).install(&ctx);
}
