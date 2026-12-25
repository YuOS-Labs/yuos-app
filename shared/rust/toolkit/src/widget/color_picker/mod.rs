// Copyright 2023 System76 <info@system76.com>
// SPDX-License-Identifier: MPL-2.0

//! Widgets for selecting colors with a color picker.

use std::borrow::Cow;
use std::f32::consts::{FRAC_PI_2, PI};
use std::rc::Rc;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use crate::Element;
use crate::theme::iced::Slider;
use crate::theme::{Button, THEME};
use crate::widget::button::Catalog;
use crate::widget::segmented_button::Entity;
use crate::widget::{container, slider};
use derive_setters::Setters;
use iced::Task;
use iced_core::event::{self, Event};
use iced_core::gradient::{ColorStop, Linear};
use iced_core::renderer::Quad;
use iced_core::widget::{Tree, tree};
use iced_core::{
    Background, Border, Clipboard, Color, Layout, Length, Radians, Rectangle, Renderer, Shadow,
    Shell, Size, Vector, Widget, layout, mouse, renderer,
};

use iced_widget::slider::HandleShape;
use iced_widget::space::{horizontal, vertical};
use iced_widget::{Row, column, row, scrollable};
use palette::{FromColor, RgbHue};

use super::divider::horizontal;
use super::icon;
use super::segmented_button::{self, SingleSelect};
use super::{Icon, button, segmented_control, text, text_input, tooltip};

#[doc(inline)]
pub use ColorPickerModel as Model;

// TODO is this going to look correct enough?
pub static HSV_RAINBOW: LazyLock<Vec<Color>> = LazyLock::new(|| {
    (0u16..8)
        .map(|h| {
            Color::from(palette::Srgba::from_color(palette::Hsv::new_srgb_const(
                RgbHue::new(f32::from(h) * 360.0 / 7.0),
                1.0,
                1.0,
            )))
        })
        .collect()
});

const COPY: &[u8] = include_bytes!("../../../res/lucide/copy.svg");

/// The rings that are dragged to choose a color.
const HANDLE_RADIUS: f32 = 8.0;
const HANDLE_RING: f32 = 3.0;

/// The strongest color of a hue.
fn pure(hue: RgbHue) -> Color {
    Color::from(palette::Srgb::from_color(palette::Hsv::new_srgb(
        hue, 1.0, 1.0,
    )))
}

fn hsv_rainbow(low_hue: f32, high_hue: f32) -> Vec<ColorStop> {
    let mut colors = Vec::new();
    let steps: u8 = 7;
    let step_size = (high_hue - low_hue) / f32::from(steps);
    for i in 0..=steps {
        let hue = low_hue + step_size * f32::from(i);
        colors.push(ColorStop {
            color: Color::from(palette::Srgba::from_color(palette::Hsv::new_srgb_const(
                RgbHue::new(hue),
                1.0,
                1.0,
            ))),
            offset: f32::from(i) / f32::from(steps),
        });
    }
    colors
}

const MAX_RECENT: usize = 20;

#[derive(Debug, Clone)]
pub enum ColorPickerUpdate {
    ActiveColor(palette::Hsv),
    ActionFinished,
    Input(String),
    AppliedColor,
    Reset,
    ActivateSegmented(Entity),
    Copied(Instant),
    Cancel,
    ToggleColorPicker,
}

#[derive(Setters)]
pub struct ColorPickerModel {
    #[setters(skip)]
    segmented_model: segmented_button::Model<SingleSelect>,
    #[setters(skip)]
    active_color: palette::Hsv,
    #[setters(skip)]
    input_color: String,
    #[setters(skip)]
    applied_color: Option<Color>,
    #[setters(skip)]
    fallback_color: Option<Color>,
    #[setters(skip)]
    recent_colors: Vec<Color>,
    active: bool,
    width: Length,
    height: Length,
    #[setters(skip)]
    copied_at: Option<Instant>,
}

impl ColorPickerModel {
    #[must_use]
    pub fn new(
        hex: impl Into<Cow<'static, str>> + Clone,
        rgb: impl Into<Cow<'static, str>> + Clone,
        fallback_color: Option<Color>,
        initial_color: Option<Color>,
    ) -> Self {
        let initial = initial_color.or(fallback_color);
        let initial_srgb = palette::Srgb::from(initial.unwrap_or(Color::BLACK));
        let hsv = palette::Hsv::from_color(initial_srgb);
        Self {
            segmented_model: segmented_button::Model::builder()
                .insert(move |b| b.text(hex.clone()).activate())
                .insert(move |b| b.text(rgb.clone()))
                .build(),
            active_color: hsv,
            input_color: color_to_string(hsv, true),
            applied_color: initial,
            fallback_color,
            recent_colors: Vec::new(), // TODO should all color pickers show the same recent colors?
            active: false,
            width: Length::Fixed(300.0),
            height: Length::Fixed(200.0),
            copied_at: None,
        }
    }

    /// Get a color picker button that displays the applied color
    ///
    pub fn picker_button<
        'a,
        Message: 'static + std::clone::Clone,
        T: Fn(ColorPickerUpdate) -> Message,
    >(
        &self,
        f: T,
        icon_portion: Option<u16>,
    ) -> crate::widget::Button<'a, Message> {
        color_button(
            Some(f(ColorPickerUpdate::ToggleColorPicker)),
            self.applied_color,
            Length::FillPortion(icon_portion.unwrap_or(12)),
        )
    }

    fn update_recent_colors(&mut self, new_color: Color) {
        if let Some(pos) = self.recent_colors.iter().position(|c| *c == new_color) {
            self.recent_colors.remove(pos);
        }
        self.recent_colors.insert(0, new_color);
        self.recent_colors.truncate(MAX_RECENT);
    }

    pub fn update<Message>(&mut self, update: ColorPickerUpdate) -> Task<Message> {
        match update {
            ColorPickerUpdate::ActiveColor(c) => {
                self.input_color = color_to_string(c, self.is_hex());
                self.active_color = c;
                self.copied_at = None;
            }
            ColorPickerUpdate::AppliedColor | ColorPickerUpdate::ActionFinished => {
                let srgb = palette::Srgb::from_color(self.active_color);
                if let Some(applied_color) = self.applied_color.take() {
                    self.update_recent_colors(applied_color);
                }
                self.applied_color = Some(Color::from(srgb));
                self.active = false;
            }
            ColorPickerUpdate::ActivateSegmented(e) => {
                self.segmented_model.activate(e);
                self.input_color = color_to_string(self.active_color, self.is_hex());
                self.copied_at = None;
            }
            ColorPickerUpdate::Copied(t) => {
                self.copied_at = Some(t);

                return iced::clipboard::write(self.input_color.clone());
            }
            ColorPickerUpdate::Reset => {
                let initial_srgb = palette::Srgb::from(self.fallback_color.unwrap_or(Color::BLACK));
                let hsv = palette::Hsv::from_color(initial_srgb);
                self.active_color = hsv;
                self.applied_color = self.fallback_color;
                self.copied_at = None;
            }
            ColorPickerUpdate::Cancel => {
                self.active = false;
                self.copied_at = None;
            }
            ColorPickerUpdate::Input(c) => {
                self.input_color = c;
                self.copied_at = None;
                // parse as rgba or hex and update active color
                if let Ok(c) = self.input_color.parse::<css_color::Srgb>() {
                    self.active_color =
                        palette::Hsv::from_color(palette::Srgb::new(c.red, c.green, c.blue));
                }
            }
            ColorPickerUpdate::ToggleColorPicker => {
                self.active = !self.active;
                self.copied_at = None;
            }
        }
        Task::none()
    }

    #[must_use]
    pub fn is_hex(&self) -> bool {
        self.segmented_model.position(self.segmented_model.active()) == Some(0)
    }

    /// Get whether or not the picker should be visible
    #[must_use]
    pub fn get_is_active(&self) -> bool {
        self.active
    }

    /// Get the applied color of the picker
    #[must_use]
    pub fn get_applied_color(&self) -> Option<Color> {
        self.applied_color
    }

    #[must_use]
    pub fn builder<Message>(
        &self,
        on_update: fn(ColorPickerUpdate) -> Message,
    ) -> ColorPickerBuilder<'_, Message> {
        ColorPickerBuilder {
            model: &self.segmented_model,
            active_color: self.active_color,
            recent_colors: &self.recent_colors,
            on_update,
            width: self.width,
            height: self.height,
            input_color: &self.input_color,
            reset_label: None,
            save_label: None,
            cancel_label: None,
            copied_at: self.copied_at,
        }
    }
}

#[derive(Setters, Clone)]
pub struct ColorPickerBuilder<'a, Message> {
    #[setters(skip)]
    model: &'a segmented_button::Model<SingleSelect>,
    #[setters(skip)]
    active_color: palette::Hsv,
    #[setters(skip)]
    input_color: &'a str,
    #[setters(skip)]
    on_update: fn(ColorPickerUpdate) -> Message,
    #[setters(skip)]
    recent_colors: &'a Vec<Color>,
    #[setters(skip)]
    copied_at: Option<Instant>,
    // can be set
    width: Length,
    height: Length,
    #[setters(strip_option, into)]
    reset_label: Option<Cow<'a, str>>,
    #[setters(strip_option, into)]
    save_label: Option<Cow<'a, str>>,
    #[setters(strip_option, into)]
    cancel_label: Option<Cow<'a, str>>,
}

impl<'a, Message> ColorPickerBuilder<'a, Message>
where
    Message: Clone + 'static,
{
    #[allow(clippy::too_many_lines)]
    pub fn build<T: Into<Cow<'a, str>> + 'a>(
        mut self,
        recent_colors_label: T,
        copy_to_clipboard_label: T,
        copied_to_clipboard_label: T,
    ) -> ColorPicker<'a, Message> {
        let on_update = self.on_update;
        let spacing = THEME.lock().unwrap().cosmic().spacing;

        let hue = self.active_color.hue.into_positive_degrees();
        let hue_slider = move |theme: &crate::Theme| {
            let rail = |from: f32, to: f32| {
                Background::Gradient(iced::Gradient::Linear(
                    Linear::new(Radians(FRAC_PI_2)).add_stops(hsv_rainbow(from, to)),
                ))
            };
            let mut style =
                slider::Catalog::style(theme, &Slider::default(), slider::Status::Active);
            style.rail.backgrounds = (rail(0., hue), rail(hue, 360.));
            style.rail.width = 10.0;
            style.handle.background = pure(self.active_color.hue).into();
            style.handle.shape = HandleShape::Circle {
                radius: HANDLE_RADIUS,
            };
            style.handle.border_color = Color::WHITE;
            style.handle.border_width = HANDLE_RING;
            style
        };

        let hint: Option<Cow<'a, str>> = match self.copied_at {
            Some(copied) if copied.elapsed() > Duration::from_secs(2) => None,
            Some(_) => Some(copied_to_clipboard_label.into()),
            None => Some(copy_to_clipboard_label.into()),
        };
        let copy = button::icon(icon::from_svg_bytes(COPY).symbolic(true))
            .icon_size(14)
            .padding(4)
            .on_press(on_update(ColorPickerUpdate::Copied(Instant::now())));
        let copy: Element<'a, Message> = match hint {
            Some(hint) => {
                tooltip(copy, text(hint), iced_widget::tooltip::Position::Bottom).into()
            }
            None => copy.into(),
        };

        let mut inner = column![
            container(segmented_control::choices(self.model.iter().map(|id| (
                self.model.text(id).unwrap_or_default(),
                self.model.is_active(id),
                on_update(ColorPickerUpdate::ActivateSegmented(id)),
            ))))
            .center_x(self.width),
            // The saturation and the value of the color, drawn below.
            container(vertical().height(self.height))
                .width(self.width)
                .height(self.height),
            slider(0.001..=359.99, hue, move |v| {
                let mut new = self.active_color;
                new.hue = v.into();
                on_update(ColorPickerUpdate::ActiveColor(new))
            })
            .on_release(on_update(ColorPickerUpdate::ActionFinished))
            .class(Slider::Custom {
                active: Rc::new(hue_slider),
                hovered: Rc::new(hue_slider),
                dragging: Rc::new(hue_slider),
            })
            .width(self.width),
            text_input("", self.input_color)
                .on_input(move |s| on_update(ColorPickerUpdate::Input(s)))
                .on_paste(move |s| on_update(ColorPickerUpdate::Input(s)))
                .on_submit(move |_| on_update(ColorPickerUpdate::ActionFinished))
                // .on_unfocus(on_update(ColorPickerUpdate::ActionFinished)) Somehow this is called even when the field wasn't previously focused
                .leading_icon(
                    color_button(
                        None,
                        Some(Color::from(palette::Srgb::from_color(self.active_color))),
                        Length::FillPortion(12)
                    )
                    .into()
                )
                .trailing_icon(copy)
                .padding([4, 4, 4, 8])
                .size(13.0)
                .width(self.width),
        ]
        // Should we ensure the side padding is at least half the width of the handle?
        .padding([
            spacing.space_none,
            spacing.space_s,
            spacing.space_s,
            spacing.space_s,
        ])
        .spacing(spacing.space_s);

        if !self.recent_colors.is_empty() {
            inner = inner.push(horizontal::light().width(self.width));
            inner = inner.push(
                column![text(recent_colors_label), {
                    // TODO get global colors from some cache?
                    // TODO how to handle overflow? should this use a grid widget for the list or a horizontal scroll and a limit for the max?
                    crate::widget::scrollable(
                        Row::with_children(self.recent_colors.iter().map(|c| {
                            let initial_srgb = palette::Srgb::from(*c);
                            let hsv = palette::Hsv::from_color(initial_srgb);
                            color_button(
                                Some(on_update(ColorPickerUpdate::ActiveColor(hsv))),
                                Some(*c),
                                Length::FillPortion(12),
                            )
                            .into()
                        }))
                        .padding([0.0, 0.0, f32::from(spacing.space_m), 0.0])
                        .spacing(spacing.space_xxs),
                    )
                    .width(self.width)
                    .direction(iced_widget::scrollable::Direction::Horizontal(
                        scrollable::Scrollbar::new().anchor(scrollable::Anchor::End),
                    ))
                }]
                .spacing(spacing.space_xxs),
            );
        }

        if let Some(reset_to_default) = self.reset_label.take() {
            inner = inner.push(
                column![
                    horizontal::light().width(self.width),
                    button::custom(
                        text(reset_to_default)
                            .width(self.width)
                            .align_x(iced_core::Alignment::Center)
                    )
                    .width(self.width)
                    .on_press(on_update(ColorPickerUpdate::Reset))
                ]
                .spacing(spacing.space_xs)
                .width(self.width),
            );
        }
        if let (Some(save), Some(cancel)) = (self.save_label.take(), self.cancel_label.take()) {
            inner = inner.push(
                column![
                    horizontal::light().width(self.width),
                    button::custom(
                        text(cancel)
                            .width(self.width)
                            .align_x(iced_core::Alignment::Center)
                    )
                    .width(self.width)
                    .on_press(on_update(ColorPickerUpdate::Cancel)),
                    button::custom(
                        text(save)
                            .width(self.width)
                            .align_x(iced_core::Alignment::Center)
                    )
                    .width(self.width)
                    .on_press(on_update(ColorPickerUpdate::AppliedColor))
                    .class(Button::Suggested)
                ]
                .spacing(spacing.space_xs)
                .width(self.width),
            );
        }

        ColorPicker {
            on_update,
            inner: inner.into(),
            width: self.width,
            active_color: self.active_color,
        }
    }
}

#[must_use]
pub struct ColorPicker<'a, Message> {
    pub(crate) on_update: fn(ColorPickerUpdate) -> Message,
    width: Length,
    active_color: palette::Hsv,
    inner: Element<'a, Message>,
}

impl<Message> Widget<Message, crate::Theme, crate::Renderer> for ColorPicker<'_, Message>
where
    Message: Clone + 'static,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::new())
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.inner));
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.inner)]
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &crate::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.inner
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut crate::Renderer,
        theme: &crate::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let column_layout = layout;
        // First draw children
        self.inner.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
        let bounds = column_layout.children().nth(1).unwrap().bounds();
        let gradient = |angle, from, to| {
            Background::Gradient(iced::Gradient::Linear(
                Linear::new(Radians(angle))
                    .add_stop(0.0, from)
                    .add_stop(1.0, to),
            ))
        };
        for wash in [
            gradient(FRAC_PI_2, Color::WHITE, pure(self.active_color.hue)),
            gradient(PI, Color::TRANSPARENT, Color::BLACK),
        ] {
            renderer.fill_quad(
                Quad {
                    bounds,
                    border: Border {
                        radius: crate::theme::FIELD_RADIUS.into(),
                        ..Default::default()
                    },
                    shadow: Shadow::default(),
                    snap: true,
                },
                wash,
            );
        }

        renderer.fill_quad(
            Quad {
                bounds: Rectangle {
                    x: self
                        .active_color
                        .saturation
                        .mul_add(bounds.width, bounds.x - HANDLE_RADIUS),
                    y: (1.0 - self.active_color.value)
                        .mul_add(bounds.height, bounds.y - HANDLE_RADIUS),
                    width: HANDLE_RADIUS * 2.0,
                    height: HANDLE_RADIUS * 2.0,
                },
                border: Border {
                    width: HANDLE_RING,
                    color: Color::WHITE,
                    radius: HANDLE_RADIUS.into(),
                },
                shadow: Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
                    offset: Vector::new(0.0, 1.0),
                    blur_radius: 4.0,
                },
                snap: false,
            },
            Color::from(palette::Srgb::from_color(self.active_color)),
        );
    }

    fn overlay<'b>(
        &'b mut self,
        state: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &crate::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<iced_core::overlay::Element<'b, Message, crate::Theme, crate::Renderer>> {
        self.inner.as_widget_mut().overlay(
            &mut state.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &crate::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        // if the pointer is performing a drag, intercept pointer motion and button events
        // else check if event is handled by child elements
        // if the event is not handled by a child element, check if it is over the canvas when pressing a button
        let state: &mut State = tree.state.downcast_mut();
        let column_layout = layout;
        if state.dragging {
            let bounds = column_layout.children().nth(1).unwrap().bounds();
            match event {
                Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorEntered) => {
                    if let Some(mut clamped) = cursor.position() {
                        clamped.x = clamped.x.clamp(bounds.x, bounds.x + bounds.width);
                        clamped.y = clamped.y.clamp(bounds.y, bounds.y + bounds.height);
                        let relative_pos = clamped - bounds.position();
                        let (s, v) = (
                            relative_pos.x / bounds.width,
                            1.0 - relative_pos.y / bounds.height,
                        );

                        let hsv: palette::Hsv = palette::Hsv::new(self.active_color.hue, s, v);
                        shell.publish((self.on_update)(ColorPickerUpdate::ActiveColor(hsv)));
                    }
                }
                Event::Mouse(
                    mouse::Event::ButtonReleased(mouse::Button::Left) | mouse::Event::CursorLeft,
                ) => {
                    shell.publish((self.on_update)(ColorPickerUpdate::ActionFinished));
                    state.dragging = false;
                }
                _ => return,
            };
            shell.capture_event();
            return;
        }

        let column_tree = &mut tree.children[0];
        self.inner.as_widget_mut().update(
            column_tree,
            &event,
            column_layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        if shell.is_event_captured() {
            shell.capture_event();
            return;
        }

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let bounds = column_layout.children().nth(1).unwrap().bounds();
                if let Some(point) = cursor.position_over(bounds) {
                    let relative_pos = point - bounds.position();
                    let (s, v) = (
                        relative_pos.x / bounds.width,
                        1.0 - relative_pos.y / bounds.height,
                    );
                    state.dragging = true;
                    let hsv: palette::Hsv = palette::Hsv::new(self.active_color.hue, s, v);
                    shell.publish((self.on_update)(ColorPickerUpdate::ActiveColor(hsv)));
                    shell.capture_event();
                }
            }
            _ => {}
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, Length::Shrink)
    }
}

#[derive(Debug, Default)]
pub struct State {
    dragging: bool,
}

impl State {
    fn new() -> Self {
        Self::default()
    }
}

impl<Message> ColorPicker<'_, Message> where Message: Clone + 'static {}
// TODO convert active color to hex or rgba
fn color_to_string(c: palette::Hsv, is_hex: bool) -> String {
    let srgb = palette::Srgb::from_color(c);
    let hex = srgb.into_format::<u8>();
    if is_hex {
        format!("#{:02X}{:02X}{:02X}", hex.red, hex.green, hex.blue)
    } else {
        format!("rgb({}, {}, {})", hex.red, hex.green, hex.blue)
    }
}

#[allow(clippy::too_many_lines)]
/// A button for selecting a color from a color picker.
pub fn color_button<'a, Message: Clone + 'static>(
    on_press: Option<Message>,
    color: Option<Color>,
    icon_portion: Length,
) -> crate::widget::Button<'a, Message> {
    let spacing = THEME.lock().unwrap().cosmic().spacing;

    button::custom(if color.is_some() {
        Element::from(vertical().height(Length::Fixed(f32::from(spacing.space_s))))
    } else {
        Element::from(column![
            vertical().height(Length::FillPortion(6)),
            row![
                horizontal().width(Length::FillPortion(6)),
                Icon::from(
                    icon::from_name("list-add-symbolic")
                        .prefer_svg(true)
                        .symbolic(true)
                        .size(64)
                )
                .width(icon_portion)
                .height(Length::Fill)
                .content_fit(iced_core::ContentFit::Contain),
                horizontal().width(Length::FillPortion(6)),
            ]
            .height(icon_portion)
            .width(Length::Fill),
            vertical().height(Length::FillPortion(6)),
        ])
    })
    .width(Length::Fixed(f32::from(spacing.space_s)))
    .height(Length::Fixed(f32::from(spacing.space_s)))
    .on_press_maybe(on_press)
    .class({
        let style = move |theme: &crate::Theme, focused: bool, standard: button::Style| {
            button::Style {
                shadow_offset: Vector::default(),
                background: color.map(Background::from).or(standard.background),
                border_radius: (crate::theme::FIELD_RADIUS - 2.0).into(),
                border_width: 1.0,
                border_color: crate::theme::ink(theme, 0.14),
                outline_width: if focused { 1.5 } else { 0.0 },
                outline_color: theme.cosmic().accent_color().into(),
                icon_color: None,
                text_color: None,
                overlay: None,
            }
        };
        crate::theme::Button::Custom {
            active: Box::new(move |focused, theme| {
                style(theme, focused, theme.active(focused, false, &Button::Standard))
            }),
            disabled: Box::new(move |theme| {
                style(theme, false, theme.disabled(&Button::Standard))
            }),
            hovered: Box::new(move |focused, theme| {
                style(theme, focused, theme.hovered(focused, false, &Button::Standard))
            }),
            pressed: Box::new(move |focused, theme| {
                style(theme, focused, theme.pressed(focused, false, &Button::Standard))
            }),
        }
    })
}

impl<'a, Message> From<ColorPicker<'a, Message>>
    for iced::Element<'a, Message, crate::Theme, crate::Renderer>
where
    Message: 'static + Clone,
{
    fn from(
        picker: ColorPicker<'a, Message>,
    ) -> iced::Element<'a, Message, crate::Theme, crate::Renderer> {
        Element::new(picker)
    }
}
