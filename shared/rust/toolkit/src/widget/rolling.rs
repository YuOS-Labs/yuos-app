//! A number whose digits roll to their new values, like an odometer.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use iced_core::event::Event;
use iced_core::text::{self, Renderer as _};
use iced_core::widget::{Tree, tree};
use iced_core::{
    Clipboard, Layout, Length, Pixels, Point, Rectangle, Shell, Size, Widget, alignment, layout,
    mouse, renderer, window,
};

use crate::anim::ease_out;
use crate::{Element, Renderer, Theme};

const ROLL: Duration = Duration::from_millis(320);
/// How much later each digit starts than the one to its right.
const DELAY: f32 = 0.08;

/// Shows `text`. The digits that differ from the text before roll up for more and down for less.
pub fn rolling<'a, Message: 'a>(text: impl Into<String>, size: f32) -> Element<'a, Message> {
    Element::new(Rolling {
        text: text.into(),
        size,
    })
}

struct Rolling {
    text: String,
    size: f32,
}

#[derive(Default)]
struct State {
    text: String,
    before: String,
    started: Option<Instant>,
    glyphs: BTreeMap<char, crate::Plain>,
    digit: f32,
    height: f32,
}

impl State {
    fn width(&self, glyph: char) -> f32 {
        if glyph.is_ascii_digit() {
            self.digit
        } else {
            self.glyphs.get(&glyph).map_or(0.0, |glyph| glyph.min_width())
        }
    }
}

fn number(text: &str) -> f64 {
    text.chars()
        .filter(|c| c.is_ascii_digit() || matches!(c, '.' | '-'))
        .collect::<String>()
        .parse()
        .unwrap_or(0.0)
}

impl<Message> Widget<Message, Theme, Renderer> for Rolling {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            text: self.text.clone(),
            ..State::default()
        })
    }

    fn diff(&mut self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<State>();
        if state.text != self.text {
            state.before = std::mem::replace(&mut state.text, self.text.clone());
            state.started = (!crate::anim::reduced()).then(Instant::now);
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let state = tree.state.downcast_mut::<State>();
        for glyph in self.text.chars().chain('0'..='9') {
            state.glyphs.entry(glyph).or_insert_with(|| {
                crate::Plain::new(text::Text {
                    content: glyph.to_string(),
                    bounds: Size::INFINITE,
                    size: Pixels(self.size),
                    line_height: text::LineHeight::Relative(1.4),
                    font: crate::font::default(),
                    align_x: text::Alignment::Left,
                    align_y: alignment::Vertical::Top,
                    shaping: text::Shaping::Advanced,
                    wrapping: text::Wrapping::None,
                    ellipsize: text::Ellipsize::None,
                })
            });
        }
        // Digits stay in line only when all are as wide.
        state.digit = ('0'..='9')
            .filter_map(|digit| state.glyphs.get(&digit))
            .map(|digit| digit.min_width())
            .fold(0.0, f32::max);
        state.height = state.glyphs[&'0'].min_height();
        let width = self.text.chars().map(|glyph| state.width(glyph)).sum();
        layout::Node::new(limits.resolve(
            Length::Shrink,
            Length::Shrink,
            Size::new(width, state.height),
        ))
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        if let Event::Window(window::Event::RedrawRequested(now)) = event
            && let Some(started) = state.started
        {
            if now.saturating_duration_since(started) < ROLL {
                shell.request_redraw();
            } else {
                state.started = None;
            }
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };
        let elapsed = state.started.map_or(1.0, |started| {
            started.elapsed().as_secs_f32() / ROLL.as_secs_f32()
        });
        let up = number(&state.text).total_cmp(&number(&state.before)) != Ordering::Less;
        let glyphs: Vec<char> = state.text.chars().collect();
        let before: Vec<char> = state.before.chars().collect();
        let late = DELAY * glyphs.len().saturating_sub(1) as f32;
        let mut x = bounds.x + bounds.width;
        for (place, &glyph) in glyphs.iter().rev().enumerate() {
            let width = state.width(glyph);
            x -= width;
            let mut put = |glyph: char, offset: f32| {
                if let Some(paragraph) = state.glyphs.get(&glyph) {
                    let slack = (width - paragraph.min_width()) / 2.0;
                    renderer.fill_paragraph(
                        paragraph.raw(),
                        Point::new(x + slack, bounds.y + offset),
                        style.text_color,
                        clip,
                    );
                }
            };
            let old = before.iter().rev().nth(place).copied();
            let arrived = ease_out((elapsed - DELAY * place as f32) / (1.0 - late).max(0.2));
            if arrived >= 1.0 || old == Some(glyph) {
                put(glyph, 0.0);
                continue;
            }
            let way = if up { state.height } else { -state.height };
            if let Some(old) = old {
                put(old, -way * arrived);
            }
            put(glyph, way * (1.0 - arrived));
        }
    }
}
