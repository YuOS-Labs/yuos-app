//! A highlight behind one child of a row or column, which slides there from the one before.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Instant;

use iced_core::event::Event;
use iced_core::widget::{Id, Operation, Tree, tree};
use iced_core::{
    Background, Border, Clipboard, Color, Layout, Length, Rectangle, Renderer as _, Shadow, Shell,
    Size, Vector, Widget, layout, mouse, overlay, renderer, window,
};

use crate::anim::{Glide, Slide};
use crate::{Element, Renderer, Theme};

/// What the highlight looks like.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub background: Background,
    pub radius: f32,
    /// Between the child and the edge of its highlight, on the sides and above and below.
    pub inset: [f32; 2],
    pub border: Color,
    pub shadow: Shadow,
}

impl Look {
    pub fn new(background: impl Into<Background>, radius: f32) -> Self {
        Self {
            background: background.into(),
            radius,
            inset: [0.0; 2],
            border: Color::TRANSPARENT,
            shadow: Shadow::default(),
        }
    }
}

/// Tells one child from the others, wherever it is.
pub fn key(value: &(impl Hash + ?Sized)) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

enum Follow {
    /// What tells the chosen child from the others, and its place among them.
    Chosen(Option<(u64, usize)>),
    /// The child under the pointer, if it is at one of these places.
    Pointer(Vec<usize>),
}

/// Draws the highlight below the chosen child of `content`, a row or a column. A child is given
/// by what tells it from the others and by its place among them.
pub fn highlight<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    chosen: Option<(u64, usize)>,
    look: fn(&Theme) -> Look,
) -> Element<'a, Message> {
    Element::new(Highlight {
        content: content.into(),
        follow: Follow::Chosen(chosen),
        look,
    })
}

/// Draws the highlight below the child of `content` under the pointer, if it is at one of `places`.
pub fn under_pointer<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    places: Vec<usize>,
    look: fn(&Theme) -> Look,
) -> Element<'a, Message> {
    Element::new(Highlight {
        content: content.into(),
        follow: Follow::Pointer(places),
        look,
    })
}

struct Highlight<'a, Message> {
    content: Element<'a, Message>,
    follow: Follow,
    look: fn(&Theme) -> Look,
}

#[derive(Default)]
struct State {
    slide: Option<Slide<u64>>,
    shown: Glide,
    under: Option<usize>,
}

fn content(layout: Layout<'_>) -> Layout<'_> {
    layout
        .children()
        .next()
        .unwrap()
        .with_virtual_offset(layout.virtual_offset())
}

impl<Message> Widget<Message, Theme, Renderer> for Highlight<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&mut self, tree: &mut Tree) {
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
        let node = self
            .content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        layout::Node::with_children(node.size(), vec![node])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content.as_widget_mut().operate(
            &mut tree.children[0],
            content(layout),
            renderer,
            operation,
        );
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
        let state = tree.state.downcast_mut::<State>();
        if let (Follow::Pointer(places), Event::Mouse(_)) = (&self.follow, event) {
            let under = cursor
                .position()
                .filter(|position| viewport.contains(*position))
                .and_then(|position| {
                    content(layout)
                        .children()
                        .position(|child| child.bounds().contains(position))
                })
                .filter(|place| places.contains(place));
            if state.under != under {
                state.under = under;
                shell.request_redraw();
            }
        }
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let origin = layout.position();
            let bounds = |place: usize| {
                let child = content(layout).children().nth(place)?;
                Some(child.bounds() - Vector::new(origin.x, origin.y))
            };
            let moving = match &self.follow {
                Follow::Chosen(chosen) => {
                    let chosen = chosen.and_then(|(key, place)| Some((key, bounds(place)?)));
                    Slide::follow(&mut state.slide, chosen, *now)
                }
                Follow::Pointer(_) => {
                    let under = state
                        .under
                        .and_then(|place| Some((place as u64, bounds(place)?)));
                    if state.shown.or(0.0) == 0.0 {
                        state.slide = None;
                    }
                    let sliding =
                        under.is_some() && Slide::follow(&mut state.slide, under, *now);
                    let goal = if under.is_some() { 1.0 } else { 0.0 };
                    if state.slide.is_none() {
                        state.shown = Glide::from(0.0);
                    }
                    state.shown.follow(goal, 22.0, *now) || sliding
                }
            };
            if moving {
                shell.request_redraw();
            }
        }
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            content(layout),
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
            content(layout),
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
        let look = (self.look)(theme);
        let state = tree.state.downcast_ref::<State>();
        let now = Instant::now();
        let shown = match self.follow {
            Follow::Chosen(_) => 1.0,
            Follow::Pointer(_) => state.shown.or(0.0),
        };
        if let Some(slide) = &state.slide
            && shown > 0.0
        {
            let origin = layout.position();
            let [side, end] = look.inset;
            let at = slide.bounds(now);
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: origin.x + at.x + side,
                        y: origin.y + at.y + end,
                        width: at.width - 2.0 * side,
                        height: at.height - 2.0 * end,
                    },
                    border: Border {
                        radius: look.radius.into(),
                        width: if look.border.a > 0.0 { 1.0 } else { 0.0 },
                        color: look.border.scale_alpha(shown),
                    },
                    shadow: Shadow {
                        color: look.shadow.color.scale_alpha(shown),
                        ..look.shadow
                    },
                    snap: slide.progress(now) >= 1.0,
                },
                look.background.scale_alpha(shown),
            );
        }
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            content(layout),
            cursor,
            viewport,
        );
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
            content(layout),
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
        self.content.as_widget().drag_destinations(
            &tree.children[0],
            content(layout),
            renderer,
            rectangles,
        );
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
            .a11y_nodes(content(layout), &tree.children[0], cursor)
    }
}
