// Copyright 2023 System76 <info@system76.com>
// SPDX-License-Identifier: MPL-2.0

use cosmic::Renderer;
use cosmic::iced::core::renderer::Quad;
use cosmic::iced::core::widget::{Tree, tree};
use cosmic::iced::core::{
    self, Border, Clipboard, Element, Layout, Length, Point, Rectangle, Renderer as IcedRenderer,
    Shell, Size, Widget, alignment, layout, mouse, renderer, text::{self, Paragraph as _}, touch,
};
use cosmic::widget::segmented_button::{self, SingleSelectModel};
use cosmic_randr_shell::{self as randr, OutputKey, Transform};

pub type OnPlacementFunc<Message> = Box<dyn Fn(String, i32, i32) -> Message>;
pub type OnSelectFunc<Message> = Box<dyn Fn(segmented_button::Entity) -> Message>;

#[must_use]
#[derive(derive_setters::Setters)]
pub struct Arrangement<'a, Message> {
    #[setters(skip)]
    list: &'a randr::List,
    #[setters(skip)]
    tab_model: &'a SingleSelectModel,
    #[setters(skip)]
    on_placement: Option<OnPlacementFunc<Message>>,
    #[setters(skip)]
    on_select: Option<OnSelectFunc<Message>>,
    #[setters(skip)]
    on_drag: Option<Box<dyn Fn(bool) -> Message>>,
    interactive: bool,
}

impl<'a, Message> Arrangement<'a, Message> {
    pub fn new(list: &'a randr::List, tab_model: &'a SingleSelectModel) -> Self {
        Self {
            list,
            tab_model,
            on_placement: None,
            on_select: None,
            on_drag: None,
            interactive: true,
        }
    }

    pub fn on_placement(
        mut self,
        callback: impl Fn(String, i32, i32) -> Message + 'static,
    ) -> Self {
        self.on_placement = Some(Box::new(callback));
        self
    }

    pub fn on_select(
        mut self,
        callback: impl Fn(segmented_button::Entity) -> Message + 'static,
    ) -> Self {
        self.on_select = Some(Box::new(callback));
        self
    }

    pub fn on_drag(mut self, callback: impl Fn(bool) -> Message + 'static) -> Self {
        self.on_drag = Some(Box::new(callback));
        self
    }
}

#[derive(Clone, Copy, Default)]
struct View {
    scale: f32,
    origin: Point,
}

impl View {
    fn project(self, region: Rectangle, bounds: Rectangle) -> Rectangle {
        Rectangle {
            x: bounds.x + self.origin.x + region.x * self.scale,
            y: bounds.y + self.origin.y + region.y * self.scale,
            width: region.width * self.scale,
            height: region.height * self.scale,
        }
    }

    fn unproject(self, point: Point, bounds: Rectangle) -> Point {
        Point::new(
            (point.x - bounds.x - self.origin.x) / self.scale,
            (point.y - bounds.y - self.origin.y) / self.scale,
        )
    }
}

#[derive(Default)]
struct State {
    view: View,
    dragging: Option<(String, Rectangle)>,
    offset: Point,
}

pub fn logical_region(list: &randr::List, key: OutputKey) -> Option<Rectangle> {
    let output = list.outputs.get(key)?;
    if !output.enabled || output.mirroring.is_some() {
        return None;
    }
    let mode = list.modes.get(output.current?)?;
    let (width, height) = match output.transform.unwrap_or(Transform::Normal) {
        Transform::Rotate90
        | Transform::Rotate270
        | Transform::Flipped90
        | Transform::Flipped270 => (mode.size.1, mode.size.0),
        _ => mode.size,
    };
    Some(Rectangle {
        x: output.position.0 as f32,
        y: output.position.1 as f32,
        width: (f64::from(width) / output.scale).round() as f32,
        height: (f64::from(height) / output.scale).round() as f32,
    })
}

impl<Message: Clone> Widget<Message, cosmic::Theme, Renderer> for Arrangement<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(280.0))
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let size = limits.resolve(Length::Fill, Length::Fixed(280.0), Size::new(700.0, 280.0));
        let state = tree.state.downcast_mut::<State>();
        // Keep the coordinate system fixed for the entire pointer gesture.
        if state.dragging.is_none() {
            let regions: Vec<_> = self
                .list
                .outputs
                .keys()
                .filter_map(|key| logical_region(self.list, key))
                .collect();
            if let Some(first) = regions.first() {
                let area = regions.iter().skip(1).fold(*first, |area, r| area.union(r));
                let scale = ((size.width - 80.0).max(1.0) / area.width.max(1.0))
                    .min((size.height - 80.0).max(1.0) / area.height.max(1.0));
                state.view = View {
                    scale,
                    origin: Point::new(
                        (size.width - area.width * scale) / 2.0 - area.x * scale,
                        (size.height - area.height * scale) / 2.0 - area.y * scale,
                    ),
                };
            }
        }
        layout::Node::new(size)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &cosmic::iced::Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let state = tree.state.downcast_mut::<State>();
        if !self.interactive || state.view.scale <= 0.0 {
            return;
        }
        match event {
            core::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | core::Event::Touch(touch::Event::FingerPressed { .. }) => {
                let position = match event {
                    core::Event::Touch(touch::Event::FingerPressed { position, .. }) => {
                        Some(*position)
                    }
                    _ => cursor.position(),
                };
                let Some(position) =
                    position.filter(|p| bounds.contains(*p) && viewport.contains(*p))
                else {
                    return;
                };
                let logical = state.view.unproject(position, bounds);
                for id in self.tab_model.iter() {
                    let Some(&key) = self.tab_model.data::<OutputKey>(id) else {
                        continue;
                    };
                    let Some(region) = logical_region(self.list, key) else {
                        continue;
                    };
                    if region.contains(logical) {
                        let Some(output) = self.list.outputs.get(key) else {
                            continue;
                        };
                        state.offset = Point::new(logical.x - region.x, logical.y - region.y);
                        state.dragging = Some((output.name.clone(), region));
                        if let Some(select) = &self.on_select {
                            shell.publish(select(id));
                        }
                        if let Some(drag) = &self.on_drag {
                            shell.publish(drag(true));
                        }
                        shell.capture_event();
                        shell.request_redraw();
                        break;
                    }
                }
            }
            core::Event::Mouse(mouse::Event::CursorMoved { position, .. })
            | core::Event::Touch(touch::Event::FingerMoved { position, .. }) => {
                let view = state.view;
                if let Some((_, region)) = &mut state.dragging {
                    let logical = view.unproject(*position, bounds);
                    let start = view.unproject(Point::new(bounds.x, bounds.y), bounds);
                    let end = view.unproject(
                        Point::new(bounds.x + bounds.width, bounds.y + bounds.height),
                        bounds,
                    );
                    let visible = 24.0 / view.scale;
                    let min_x = start.x - region.width + visible;
                    let max_x = end.x - visible;
                    let min_y = start.y - region.height + visible;
                    let max_y = end.y - visible;
                    region.x =
                        (logical.x - state.offset.x).clamp(min_x.min(max_x), min_x.max(max_x));
                    region.y =
                        (logical.y - state.offset.y).clamp(min_y.min(max_y), min_y.max(max_y));
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            core::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | core::Event::Touch(touch::Event::FingerLifted { .. }) => {
                if let Some((name, region)) = state.dragging.take() {
                    let key = self.list.outputs.iter().find_map(|(key, output)| {
                        (output.name.as_str() == name.as_str()).then_some(key)
                    });
                    let original = key.and_then(|key| logical_region(self.list, key));
                    let moved = original.is_some_and(|r| {
                        Point::new(r.x, r.y).distance(Point::new(region.x, region.y))
                            * state.view.scale
                            >= 4.0
                    });
                    if moved && let Some(key) = key {
                        if let Some(region) =
                            snap_region(self.list, key, region, 8.0 / state.view.scale)
                            && let Some(place) = &self.on_placement
                        {
                            shell.publish(place(
                                name.clone(),
                                region.x.round() as i32,
                                region.y.round() as i32,
                            ));
                        }
                    }
                    if let Some(drag) = &self.on_drag {
                        shell.publish(drag(false));
                    }
                    shell.capture_event();
                    shell.request_redraw();
                    shell.invalidate_layout();
                }
            }
            core::Event::Touch(touch::Event::FingerLost { .. })
            | core::Event::Window(cosmic::iced::window::Event::Unfocused) => {
                if state.dragging.take().is_some() {
                    if let Some(drag) = &self.on_drag {
                        shell.publish(drag(false));
                    }
                    shell.capture_event();
                    shell.request_redraw();
                    shell.invalidate_layout();
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if !self.interactive {
            return mouse::Interaction::Idle;
        }
        let state = tree.state.downcast_ref::<State>();
        if state.dragging.is_some() {
            return mouse::Interaction::Grabbing;
        }
        if cursor.position().is_some_and(|p| viewport.contains(p))
            && self
                .list
                .outputs
                .keys()
                .filter_map(|key| logical_region(self.list, key))
                .any(|r| cursor.is_over(state.view.project(r, layout.bounds())))
        {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::Idle
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &cosmic::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let theme = theme.cosmic();
        let (block, ink, dim) = if theme.is_dark {
            (
                core::Color::from_rgb8(0x45, 0x45, 0x48),
                core::Color::from_rgb8(0xF5, 0xF5, 0xF7),
                core::Color::from_rgb8(0xA0, 0xA0, 0xA5),
            )
        } else {
            (
                core::Color::from_rgb8(0xDA, 0xDA, 0xDA),
                core::Color::from_rgb8(0x1D, 0x1D, 0x1F),
                core::Color::from_rgb8(0x5D, 0x5D, 0x62),
            )
        };
        let active = self.tab_model.active_data::<OutputKey>();
        let mut regions: Vec<_> = self
            .tab_model
            .iter()
            .enumerate()
            .filter_map(|(index, id)| {
                let &key = self.tab_model.data::<OutputKey>(id)?;
                let region = logical_region(self.list, key)?;
                Some((index + 1, key, self.tab_model.text(id).unwrap_or_default(), region))
            })
            .collect();
        regions.sort_by_key(|(_, key, _, _)| {
            state.dragging.as_ref().is_some_and(|(dragged, _)| {
                self.list
                    .outputs
                    .get(*key)
                    .is_some_and(|output| output.name.as_str() == dragged.as_str())
            })
        });
        for (number, key, label, mut region) in regions {
            if let Some((dragged, preview)) = state.dragging.as_ref()
                && self
                    .list
                    .outputs
                    .get(key)
                    .is_some_and(|output| output.name.as_str() == dragged.as_str())
            {
                region = *preview;
            }
            // Inset so neighbouring displays read as separate tiles.
            let region = state.view.project(region, layout.bounds()).shrink(1.0);
            let Some(clip) = region.intersection(viewport) else {
                continue;
            };
            let selected = Some(&key) == active;
            let (fill, number_color, label_color): (core::Color, core::Color, core::Color) = if selected {
                let on_accent: core::Color = theme.on_accent_color().into();
                (
                    theme.accent_color().into(),
                    on_accent,
                    core::Color { a: 0.85, ..on_accent },
                )
            } else {
                (block, ink, dim)
            };
            renderer.fill_quad(
                Quad {
                    bounds: region,
                    border: Border {
                        radius: 4.0.into(),
                        ..Border::default()
                    },
                    shadow: Default::default(),
                    snap: true,
                },
                core::Background::Color(fill),
            );
            let number_size = 28.0_f32.min(region.height * 0.4);
            // `fill_text` always word-wraps to `bounds`, so draw the name on one
            // unbounded line and only when it fits inside the tile.
            let label = core::Text {
                content: label,
                size: core::Pixels(12.0),
                line_height: core::text::LineHeight::Relative(1.2),
                font: cosmic::font::default(),
                bounds: Size::new(f32::INFINITY, 16.0),
                align_x: text::Alignment::Center,
                align_y: alignment::Vertical::Center,
                shaping: text::Shaping::Advanced,
                wrapping: text::Wrapping::None,
                ellipsize: text::Ellipsize::None,
            };
            let show_label = region.height >= 56.0
                && <Renderer as core::text::Renderer>::Paragraph::with_text(label).min_width()
                    <= region.width - 12.0;
            let center = region.center();
            let number_y = if show_label { center.y - 8.0 } else { center.y };
            core::text::Renderer::fill_text(
                renderer,
                core::Text {
                    content: number.to_string(),
                    size: core::Pixels(number_size),
                    line_height: core::text::LineHeight::Relative(1.2),
                    font: cosmic::font::default(),
                    bounds: region.size(),
                    align_x: text::Alignment::Center,
                    align_y: alignment::Vertical::Center,
                    shaping: text::Shaping::Basic,
                    wrapping: text::Wrapping::None,
                    ellipsize: text::Ellipsize::None,
                },
                Point::new(center.x, number_y),
                number_color,
                clip,
            );
            if show_label {
                core::text::Renderer::fill_text(
                    renderer,
                    label.with_content(label.content.to_string()),
                    Point::new(center.x, number_y + number_size * 0.6 + 10.0),
                    label_color,
                    clip,
                );
            }
        }
    }
}

impl<'a, Message: 'static + Clone> From<Arrangement<'a, Message>> for cosmic::Element<'a, Message> {
    fn from(arrangement: Arrangement<'a, Message>) -> Self {
        Element::new(arrangement)
    }
}

fn overlaps(a: Rectangle, b: Rectangle) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

fn touches(a: Rectangle, b: Rectangle) -> bool {
    let vertical = (a.y + a.height).min(b.y + b.height) - a.y.max(b.y);
    let horizontal = (a.x + a.width).min(b.x + b.width) - a.x.max(b.x);
    ((a.x + a.width == b.x || b.x + b.width == a.x) && vertical > 0.0)
        || ((a.y + a.height == b.y || b.y + b.height == a.y) && horizontal > 0.0)
}

// Snap only on release; every accepted position keeps the layout connected.
pub(super) fn snap_region(
    list: &randr::List,
    key: OutputKey,
    dragged: Rectangle,
    threshold: f32,
) -> Option<Rectangle> {
    let others: Vec<_> = list
        .outputs
        .keys()
        .filter(|other| *other != key)
        .filter_map(|other| logical_region(list, other))
        .collect();
    let mut candidates = Vec::new();
    for other in &others {
        let mut x = dragged
            .x
            .clamp(other.x - dragged.width + 32.0, other.x + other.width - 32.0);
        let mut y = dragged.y.clamp(
            other.y - dragged.height + 32.0,
            other.y + other.height - 32.0,
        );
        for target in [
            other.x,
            other.x + other.width - dragged.width,
            other.center_x() - dragged.width / 2.0,
        ] {
            if (x - target).abs() <= threshold {
                x = target;
                break;
            }
        }
        for target in [
            other.y,
            other.y + other.height - dragged.height,
            other.center_y() - dragged.height / 2.0,
        ] {
            if (y - target).abs() <= threshold {
                y = target;
                break;
            }
        }
        candidates.extend([
            Rectangle {
                x: other.x - dragged.width,
                y: y.round(),
                ..dragged
            },
            Rectangle {
                x: other.x + other.width,
                y: y.round(),
                ..dragged
            },
            Rectangle {
                x: x.round(),
                y: other.y - dragged.height,
                ..dragged
            },
            Rectangle {
                x: x.round(),
                y: other.y + other.height,
                ..dragged
            },
        ]);
    }
    candidates
        .into_iter()
        .filter(|candidate| {
            !others.iter().any(|other| overlaps(*candidate, *other))
                && connected_at(list, key, *candidate)
        })
        .min_by(|a, b| {
            let distance = |r: &Rectangle| (r.x - dragged.x).powi(2) + (r.y - dragged.y).powi(2);
            distance(a).total_cmp(&distance(b))
        })
}

fn connected_at(list: &randr::List, key: OutputKey, placement: Rectangle) -> bool {
    let regions: Vec<_> = list
        .outputs
        .keys()
        .filter_map(|other| {
            let mut region = logical_region(list, other)?;
            if other == key {
                region.x = placement.x;
                region.y = placement.y;
            }
            Some(region)
        })
        .collect();
    connected_regions(&regions)
}

fn connected_regions(regions: &[Rectangle]) -> bool {
    if regions.is_empty() {
        return false;
    }
    let mut reached = vec![false; regions.len()];
    reached[0] = true;
    loop {
        let mut changed = false;
        for (i, a) in regions.iter().enumerate() {
            for (j, b) in regions.iter().enumerate().skip(i + 1) {
                if overlaps(*a, *b) {
                    return false;
                }
                if reached[i] != reached[j] && touches(*a, *b) {
                    reached[i] = true;
                    reached[j] = true;
                    changed = true;
                }
            }
        }

        if !changed {
            return reached.into_iter().all(|value| value);
        }
    }
}

pub fn connected(list: &randr::List) -> bool {
    let regions: Vec<_> = list
        .outputs
        .keys()
        .filter_map(|key| logical_region(list, key))
        .collect();
    connected_regions(&regions)
}
