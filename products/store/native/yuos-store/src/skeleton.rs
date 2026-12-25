// SPDX-License-Identifier: GPL-3.0-only

//! Placeholders in the shape of what is loading, with light passing over them.

use std::f32::consts::FRAC_PI_2;
use std::time::{Duration, Instant};

use cosmic::iced::advanced::widget::{Tree, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Renderer as _, Shell, Widget, layout, renderer};
use cosmic::iced::gradient::Linear;
use cosmic::iced::{
    Background, Border, Event, Gradient, Length, Point, Radians, Rectangle, Shadow, Size, Vector,
    mouse, window,
};
use cosmic::{Element, Renderer, Theme};

use crate::search::GridMetrics;

/// How often the light passes, and how far it shines to each side.
const PERIOD: Duration = Duration::from_millis(1700);
const REACH: f32 = 260.0;
const ROW: f32 = 93.0;

struct Skeleton {
    size: Size,
    /// Rounded rectangles and their radius.
    shapes: Vec<(Rectangle, f32)>,
}

fn shape(x: f32, y: f32, width: f32, height: f32, radius: f32) -> (Rectangle, f32) {
    (Rectangle::new(Point::new(x, y), Size::new(width, height)), radius)
}

/// App rows down to the end of a page this high, below a banner if the page has one.
pub fn apps<'a, M: 'a>(metrics: &GridMetrics, height: f32, banner: bool) -> Element<'a, M> {
    let item = metrics.item_width as f32;
    let step = item + f32::from(metrics.column_spacing);
    let width = step * metrics.cols as f32 - f32::from(metrics.column_spacing);
    let mut shapes = Vec::new();
    let mut top = 0.0;
    if banner {
        shapes.push(shape(0.0, 0.0, width, 286.0, 16.0));
        top = 286.0 + 22.0;
    }
    let rows = ((height - top) / ROW).ceil().max(1.0) as usize;
    let room = item - 67.0 - 84.0;
    for i in 0..rows * metrics.cols {
        let x = (i % metrics.cols) as f32 * step;
        let y = top + (i / metrics.cols) as f32 * ROW;
        let (name, summary) = [(0.45, 0.85), (0.62, 0.7), (0.38, 0.95), (0.54, 0.6)][i % 4];
        shapes.push(shape(x, y + 18.0, 56.0, 56.0, 13.0));
        shapes.push(shape(x + 67.0, y + 31.0, room * name, 12.0, 6.0));
        shapes.push(shape(x + 67.0, y + 51.0, room * summary, 9.0, 4.5));
        shapes.push(shape(x + item - 72.0, y + 31.0, 72.0, 30.0, 15.0));
    }
    Element::new(Skeleton {
        size: Size::new(width, top + rows as f32 * ROW),
        shapes,
    })
}

/// One picture.
pub fn picture<'a, M: 'a>(width: f32, height: f32) -> Element<'a, M> {
    Element::new(Skeleton {
        size: Size::new(width, height),
        shapes: vec![shape(0.0, 0.0, width, height, 9.0)],
    })
}

impl<M> Widget<M, Theme, Renderer> for Skeleton {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Instant>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Instant::now())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.size.width), Length::Fixed(self.size.height))
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(self.size)
    }

    fn update(
        &mut self,
        _tree: &mut Tree,
        event: &Event,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _viewport: &Rectangle,
    ) {
        if matches!(event, Event::Window(window::Event::RedrawRequested(_))) && !cosmic::anim::reduced() {
            shell.request_redraw();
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
        viewport: &Rectangle,
    ) {
        let elapsed = tree.state.downcast_ref::<Instant>().elapsed().as_secs_f32();
        // What loads at once needs no placeholder.
        let shown = ((elapsed - 0.08) / 0.2).clamp(0.0, 1.0);
        let pass = (elapsed / PERIOD.as_secs_f32()).fract();
        let light = pass * (self.size.width + 2.0 * REACH) - REACH;
        let origin = layout.position();
        for (rectangle, radius) in &self.shapes {
            let bounds = *rectangle + Vector::new(origin.x, origin.y);
            if !bounds.intersects(viewport) {
                continue;
            }
            let color = |at: f32| {
                let distance = (rectangle.x + rectangle.width * at - light).abs() / REACH;
                let lit = (1.0 - distance.min(1.0)).powi(2);
                crate::glass::placeholder(theme, lit).scale_alpha(shown)
            };
            let sheen = (0..=6).fold(Linear::new(Radians(FRAC_PI_2)), |gradient, i| {
                let at = i as f32 / 6.0;
                gradient.add_stop(at, color(at))
            });
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: Border {
                        radius: (*radius).into(),
                        ..Default::default()
                    },
                    shadow: Shadow::default(),
                    snap: true,
                },
                Background::Gradient(Gradient::Linear(sheen)),
            );
        }
    }
}
