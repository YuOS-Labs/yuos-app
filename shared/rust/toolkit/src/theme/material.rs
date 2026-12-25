//! What controls are made of, so that all of them look alike.

use iced_core::gradient::{Gradient, Linear};
use iced_core::{Background, Color, Radians};

use super::Theme;

/// The corners of buttons, fields and other controls as high as a line.
pub const FIELD_RADIUS: f32 = 9.0;

/// The colour of text at `alpha`, for washes and hairlines.
#[must_use]
pub fn ink(theme: &Theme, alpha: f32) -> Color {
    if theme.cosmic().is_dark {
        Color::from_rgba(1.0, 1.0, 1.0, alpha)
    } else {
        Color::from_rgba(0.0, 0.0, 0.0, alpha)
    }
}

/// What windows are filled with, as chosen in Settings.
#[must_use]
pub fn ground(theme: &Theme) -> Color {
    theme.cosmic().bg_color().into()
}

/// What lies on the ground, such as cards and dialogs.
#[must_use]
pub fn card(theme: &Theme) -> Color {
    if theme.cosmic().is_dark {
        mix(ground(theme), Color::WHITE, 0.045)
    } else {
        Color::WHITE
    }
}

/// The fill of a control at rest and under the pointer.
#[must_use]
pub fn field(theme: &Theme, hovered: bool) -> Color {
    let dark = theme.cosmic().is_dark;
    ink(
        theme,
        match (dark, hovered) {
            (false, false) => 0.055,
            (false, true) => 0.09,
            (true, false) => 0.085,
            (true, true) => 0.13,
        },
    )
}

/// `color` with some of `other` in it.
#[must_use]
pub fn mix(color: Color, other: Color, part: f32) -> Color {
    let mix = |a: f32, b: f32| a + (b - a) * part;
    Color {
        r: mix(color.r, other.r),
        g: mix(color.g, other.g),
        b: mix(color.b, other.b),
        a: mix(color.a, other.a),
    }
}

/// `color`, lit from above.
#[must_use]
pub fn lit(color: Color) -> Background {
    Background::Gradient(Gradient::Linear(
        Linear::new(Radians::PI)
            .add_stop(0.0, mix(color, Color { a: color.a, ..Color::WHITE }, 0.2))
            .add_stop(1.0, color),
    ))
}

#[must_use]
pub fn accent(theme: &Theme) -> Color {
    theme.cosmic().accent.base.into()
}
