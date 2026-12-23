//! Missing-font notices posted once per opened presentation.

use crate::SlideApp;
use crate::i18n::trf;

/// The notice for fonts a presentation uses that aren't installed, or `None` when all are.
pub fn missing_fonts_message(fonts: &[String]) -> Option<String> {
    let names = match fonts {
        [] => return None,
        [a] => a.clone(),
        [a, b] => trf!("{a} and {b}", a, b),
        [a, b, c] => trf!("{a}, {b} and {c}", a, b, c),
        [a, b, c, rest @ ..] => trf!("{a}, {b}, {c} and {n} more", a, b, c, n = rest.len()),
    };
    Some(if fonts.len() == 1 {
        trf!("{names} isn't installed on this computer. Text that uses it is shown in a similar font.", names)
    } else {
        trf!("{names} aren't installed on this computer. Text that uses them is shown in a similar font.", names)
    })
}

/// Notify about the active presentation's missing fonts, once per opened document.
pub fn note_missing_fonts(app: &mut SlideApp) {
    let Some(d) = app.session.active() else { return };
    if !app.fonts_noted.insert(d.uid) {
        return;
    }
    if let Some(text) = missing_fonts_message(&d.missing_fonts) {
        app.notify(text);
    }
}
