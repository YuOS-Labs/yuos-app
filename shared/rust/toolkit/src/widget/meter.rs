//! How much of something is used, in pills that fill one after the other.

use std::time::Instant;

use iced_core::event::Event;
use iced_core::widget::{Tree, tree};
use iced_core::{
    Background, Border, Clipboard, Layout, Length, Rectangle, Renderer as _, Shell, Size, Widget,
    layout, mouse, renderer, window,
};

use crate::anim::Glide;
use crate::{Element, Renderer, Theme};

const HEIGHT: f32 = 8.0;
const GAP: f32 = 4.0;

/// The colours of the used and the free part.
pub type Look = fn(&Theme) -> [Background; 2];

/// Fills `fraction` of `pills`, from 0 to 1. One pill makes a plain bar.
pub fn meter<'a, Message: 'a>(fraction: f32, pills: u16, look: Look) -> Element<'a, Message> {
    Element::new(Meter {
        fraction: fraction.clamp(0.0, 1.0),
        pills: pills.max(1),
        look,
    })
}

struct Meter {
    fraction: f32,
    pills: u16,
    look: Look,
}

impl<Message> Widget<Message, Theme, Renderer> for Meter {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Glide>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Glide::from(0.0))
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(HEIGHT))
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Length::Fill, HEIGHT)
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
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let now: Instant = *now;
            if tree.state.downcast_mut::<Glide>().follow(self.fraction, 7.0, now) {
                shell.request_redraw();
            }
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let [used, free] = (self.look)(theme);
        let bounds = layout.bounds();
        let pills = f32::from(self.pills);
        let step = (bounds.width - GAP * (pills - 1.0)) / pills;
        let filled = tree.state.downcast_ref::<Glide>().or(self.fraction) * pills;
        for pill in 0..self.pills {
            let pill = f32::from(pill);
            let mut fill = |width: f32, background: Background| {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            x: bounds.x + pill * (step + GAP),
                            width,
                            ..bounds
                        },
                        border: Border {
                            radius: (HEIGHT / 2.0).into(),
                            ..Border::default()
                        },
                        snap: false,
                        ..renderer::Quad::default()
                    },
                    background,
                );
            };
            fill(step, free);
            let part = (filled - pill).clamp(0.0, 1.0);
            if part > 0.0 {
                fill((step * part).max(HEIGHT.min(step)), used);
            }
        }
    }
}
