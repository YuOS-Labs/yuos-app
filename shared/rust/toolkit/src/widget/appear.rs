//! Content that rises into place when it is new.

use std::time::{Duration, Instant};

use iced_core::event::Event;
use iced_core::widget::{Id, Operation, Tree, tree};
use iced_core::{
    Clipboard, Color, Layout, Length, Rectangle, Renderer as _, Shell, Size, Vector, Widget,
    layout, mouse, overlay, renderer, window,
};

use crate::anim::ease_out;
use crate::{Element, Renderer, Theme};

const RISE: Duration = Duration::from_millis(380);
const DISTANCE: f32 = 16.0;
/// How much later each piece of content starts than the one before.
const DELAY: Duration = Duration::from_millis(32);

/// Lets `content` rise when it is first shown and whenever `key` changes, after the `order`
/// pieces before it. It comes out of `ground`, the colour behind it.
pub fn appear<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    key: u64,
    order: usize,
    ground: fn(&Theme) -> Color,
) -> Element<'a, Message> {
    Element::new(Appear {
        content: content.into(),
        key,
        order: order.min(8) as u32,
        ground,
    })
}

struct Appear<'a, Message> {
    content: Element<'a, Message>,
    key: u64,
    order: u32,
    ground: fn(&Theme) -> Color,
}

struct State {
    key: u64,
    started: Option<Instant>,
}

impl State {
    fn new(key: u64) -> Self {
        Self {
            key,
            started: (!crate::anim::reduced()).then(Instant::now),
        }
    }
}

impl<Message> Appear<'_, Message> {
    /// From 0 to 1.
    fn progress(&self, state: &State) -> f32 {
        state.started.map_or(1.0, |started| {
            let elapsed = started.elapsed().saturating_sub(DELAY * self.order);
            (elapsed.as_secs_f32() / RISE.as_secs_f32()).min(1.0)
        })
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Appear<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::new(self.key))
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<State>();
        if state.key != self.key {
            *state = State::new(self.key);
        }
        tree.diff_children(std::slice::from_mut(&mut self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if matches!(event, Event::Window(window::Event::RedrawRequested(_))) {
            let state = tree.state.downcast_mut::<State>();
            if self.progress(state) < 1.0 {
                shell.request_redraw();
            } else {
                state.started = None;
            }
        }
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let content = self.content.as_widget();
        let progress = self.progress(tree.state.downcast_ref::<State>());
        if progress >= 1.0 {
            content.draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                layout,
                cursor,
                viewport,
            );
            return;
        }
        let way = DISTANCE * (1.0 - ease_out(progress));
        // The ground covers the content, its shadow included, and gives way.
        let cover = layout.bounds().expand(24.0) + Vector::new(0.0, way);
        let Some(clip) = cover.intersection(viewport) else {
            return;
        };
        renderer.with_translation(Vector::new(0.0, way), |renderer| {
            content.draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                layout,
                cursor,
                &(*viewport - Vector::new(0.0, way)),
            );
        });
        let veil = 1.0 - (progress * 1.6).min(1.0);
        if veil > 0.0 {
            renderer.with_layer(clip, |renderer| {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: cover,
                        ..renderer::Quad::default()
                    },
                    (self.ground)(theme).scale_alpha(veil),
                );
            });
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }

    fn drag_destinations(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        rectangles: &mut iced_core::clipboard::DndDestinationRectangles,
    ) {
        self.content
            .as_widget()
            .drag_destinations(&tree.children[0], layout, renderer, rectangles);
    }

    fn id(&self) -> Option<Id> {
        self.content.as_widget().id()
    }

    fn set_id(&mut self, id: Id) {
        self.content.as_widget_mut().set_id(id);
    }

    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        self.content
            .as_widget()
            .a11y_nodes(layout, &tree.children[0], cursor)
    }
}
