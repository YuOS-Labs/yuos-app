// Copyright 2023 System76 <info@system76.com>
// SPDX-License-Identifier: GPL-3.0-only

use std::borrow::Cow;
use std::rc::Rc;

use cosmic::app::ContextDrawer;
use cosmic::iced::core::text::Wrapping;
use cosmic::iced::{Alignment, Length};
use cosmic::widget::color_picker::ColorPickerUpdate;
use cosmic::widget::{
    self, ColorPickerModel, button, column, container, divider, icon, list, list_column, row,
    settings,
    space::{horizontal, vertical},
};
use cosmic::{Apply, Element, theme};
use yuos_settings_page as page;

pub mod text;
pub use text::text;

pub fn color_picker_context_view<'a, Message: Clone + 'static>(
    description: Option<Cow<'static, str>>,
    reset: Cow<'static, str>,
    on_update: fn(ColorPickerUpdate) -> Message,
    model: &'a ColorPickerModel,
) -> Element<'a, Message> {
    let theme = theme::active();
    let spacing = &theme.cosmic().spacing;

    let description = description
        .map(|description| text::caption(description).class(crate::theme::secondary_text()));

    let color_picker = model
        .builder(on_update)
        .height(Length::Fixed(158.0))
        .build(
            fl!("recent-colors"),
            fl!("copy-to-clipboard"),
            fl!("copied-to-clipboard"),
        )
        .apply(container)
        .center_x(Length::Fixed(248.0))
        .apply(container)
        .center_x(Length::Fill);

    column::with_capacity(3)
        .push_maybe(description)
        .push(color_picker)
        .push(standard_button(reset).on_press(on_update(ColorPickerUpdate::Reset)))
        .align_x(Alignment::Center)
        .spacing(spacing.space_m)
        .width(Length::Fill)
        .apply(Element::from)
}

fn compact_button<'a, Message>(
    button: button::TextButton<'a, Message>,
) -> button::TextButton<'a, Message> {
    button.height(26.0).padding([0, 14]).font_size(13)
}

/// Buttons placed under a card, aligned to the trailing edge like macOS.
pub fn button_bar<'a, Message: 'static>(
    buttons: impl IntoIterator<Item = Element<'a, Message>>,
) -> Element<'a, Message> {
    buttons
        .into_iter()
        .fold(row::with_capacity(4).push(horizontal()), |bar, button| bar.push(button))
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

/// The Yu OS mark on its 48pt tile, as in the System overview.
pub fn yuos_mark_tile<'a, Message: 'a>() -> Element<'a, Message> {
    container(yuos_mark(26.0))
        .width(Length::Fixed(48.0))
        .height(Length::Fixed(48.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .class(crate::theme::device_mark_box())
        .into()
}

pub fn yuos_mark<'a, Message: 'a>(size: f32) -> Element<'a, Message> {
    widget::svg(widget::svg::Handle::from_memory(
        if cosmic::theme::is_dark() {
            include_bytes!("../../res/yuos-symbol-dark.svg").as_slice()
        } else {
            include_bytes!("../../res/yuos-symbol.svg").as_slice()
        },
    ))
    .width(Length::Fixed(size))
    .height(Length::Fixed(size))
    .into()
}

pub fn standard_button<'a, Message>(
    label: impl Into<Cow<'a, str>>,
) -> button::TextButton<'a, Message> {
    compact_button(button::standard(label)).class(crate::theme::secondary_button())
}

pub fn suggested_button<'a, Message>(
    label: impl Into<Cow<'a, str>>,
) -> button::TextButton<'a, Message> {
    compact_button(button::suggested(label)).class(crate::theme::primary_button())
}

pub fn destructive_button<'a, Message>(
    label: impl Into<Cow<'a, str>>,
) -> button::TextButton<'a, Message> {
    compact_button(button::destructive(label)).class(crate::theme::danger_soft_button())
}

pub fn text_field<'a, Message: Clone + 'static>(
    placeholder: impl Into<Cow<'a, str>>,
    value: impl Into<Cow<'a, str>>,
) -> widget::TextInput<'a, Message> {
    widget::text_input(placeholder, value)
        .style(crate::theme::text_input())
        .size(13.0)
}

pub fn search_field<'a, Message: Clone + 'static>(
    placeholder: impl Into<Cow<'a, str>>,
    value: impl Into<Cow<'a, str>>,
) -> widget::TextInput<'a, Message> {
    widget::search_input(placeholder, value)
        .style(crate::theme::text_input())
        .size(13.0)
}

pub fn secure_field<'a, Message: Clone + 'static>(
    placeholder: impl Into<Cow<'a, str>>,
    value: impl Into<Cow<'a, str>>,
    on_visible_toggle: Option<Message>,
    hidden: bool,
) -> widget::TextInput<'a, Message> {
    widget::secure_input(placeholder, value, on_visible_toggle, hidden)
        .style(crate::theme::text_input())
        .size(13.0)
}

/// Frames a control that takes a value, such as a spin button, like a text field.
pub fn input_box<'a, Message: 'static>(
    control: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    container(control).class(crate::theme::input_box()).into()
}

/// Ghost icon button for row actions.
pub fn icon_action<'a, Message>(icon_name: &'static str) -> button::IconButton<'a, Message> {
    button::icon(icon::from_name(icon_name).symbolic(true)).class(crate::theme::tool_button())
}

/// A row's "…" button and, while `open`, the menu below it.
pub fn more_menu<'a, Message: Clone + 'static>(
    open: bool,
    toggle: impl Fn(bool) -> Message,
    items: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let button = icon_action("view-more-symbolic").on_press(toggle(!open));
    if !open {
        return button.into();
    }
    widget::popover(button)
        .position(widget::popover::Position::Bottom)
        .on_close(toggle(false))
        .popup(
            container(column::with_children(items).width(Length::Fixed(200.0)))
                .padding(4)
                .class(theme::Container::Dropdown),
        )
        .into()
}

pub fn menu_item<'a, Message: Clone + 'static>(
    label: impl Into<Cow<'a, str>> + 'a,
    destructive: bool,
    message: Message,
) -> Element<'a, Message> {
    button::custom(text::body(label))
        .width(Length::Fill)
        .padding([5, 10])
        .class(crate::theme::menu_item_button(destructive))
        .on_press(message)
        .into()
}

pub fn menu_rule<'a, Message: 'static>() -> Element<'a, Message> {
    container(cosmic::iced::widget::rule::horizontal(1).class(crate::theme::rule()))
        .padding([3, 6])
        .into()
}

/// Marks a row that opens something.
pub fn chevron<'a, Message: 'static>() -> Element<'a, Message> {
    icon::from_name("go-next-symbolic")
        .size(15)
        .symbolic(true)
        .icon()
        .class(crate::theme::tertiary_icon())
        .into()
}

/// A scrollable with the slim scrollbar used across Settings.
pub fn scroll_area<'a, Message>(
    content: impl Into<Element<'a, Message>>,
) -> cosmic::iced::widget::Scrollable<'a, Message, cosmic::Theme, cosmic::Renderer> {
    widget::scrollable(content)
        .spacing(4.0)
        .scrollbar_width(4.0)
        .scroller_width(4.0)
        .scrollbar_padding(0.0)
        .class(cosmic::style::iced::Scrollable::Minimal)
}

/// Rounded tile holding a row's leading glyph.
pub fn row_tile<'a, Message: 'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .width(Length::Fixed(32.0))
        .height(Length::Fixed(32.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .class(crate::theme::icon_tile())
        .into()
}

#[must_use]
pub fn yuos_section<'a, Message: Clone + 'static>() -> SettingsSection<'a, Message> {
    yuos_section_with_capacity(4)
}

#[must_use]
pub fn yuos_section_with_capacity<'a, Message: Clone + 'static>(
    capacity: usize,
) -> SettingsSection<'a, Message> {
    SettingsSection(settings::section::with_column(
        list::list_column::with_capacity(capacity)
            .list_item_padding([5, 12])
            .divider_padding(12)
            .style(crate::theme::section_card()),
    ))
}

pub struct SettingsSection<'a, Message>(settings::Section<'a, Message>);

impl<'a, Message: Clone + 'static> SettingsSection<'a, Message> {
    pub fn title(self, title: impl Into<Cow<'a, str>> + 'a) -> Self {
        Self(
            self.0.header(
                container(text::heading(title).size(13.0)).padding([0, 4]),
            ),
        )
    }

    pub fn add(self, item: impl list::list_column::IntoListItem<'a, Message>) -> Self {
        Self(self.0.add(item))
    }

    pub fn add_maybe(
        self,
        item: Option<impl list::list_column::IntoListItem<'a, Message>>,
    ) -> Self {
        Self(self.0.add_maybe(item))
    }

    pub fn extend(
        self,
        items: impl IntoIterator<Item = impl list::list_column::IntoListItem<'a, Message>>,
    ) -> Self {
        Self(self.0.extend(items))
    }
}

impl<'a, Message: Clone + 'static> From<SettingsSection<'a, Message>> for Element<'a, Message> {
    fn from(section: SettingsSection<'a, Message>) -> Self {
        section.0.into()
    }
}

#[must_use]
pub fn yuos_list_column<'a, Message: Clone + 'static>() -> widget::ListColumn<'a, Message> {
    list_column()
        .list_item_padding([5, 12])
        .divider_padding(12)
        .style(crate::theme::section_card())
}

pub fn segmented_control<'a, Message: Clone + 'static, Label: Into<Cow<'a, str>> + 'a>(
    choices: impl IntoIterator<Item = (Label, bool, Message)>,
) -> Element<'a, Message> {
    let buttons = choices.into_iter().map(|(label, selected, message)| {
        button::custom(text::caption(label))
            .padding([3, 10])
            .selected(selected)
            .class(crate::theme::segment_button(selected))
            .on_press(message)
            .into()
    });
    container(row::with_children(buttons).spacing(2))
        .padding(2)
        .class(crate::theme::segment_track())
        .into()
}

/// [`segmented_control`] for choices kept in a toolkit model.
pub fn segmented_model<'a, Message: Clone + 'static>(
    model: &'a widget::segmented_button::SingleSelectModel,
    on_select: impl Fn(widget::segmented_button::Entity) -> Message,
) -> Element<'a, Message> {
    segmented_control(model.iter().map(|id| {
        (
            model.text(id).unwrap_or_default(),
            model.is_active(id),
            on_select(id),
        )
    }))
}

#[must_use]
pub fn search_header<Message>(
    pages: &page::Binder<Message>,
    page: page::Entity,
) -> cosmic::Element<'_, crate::Message> {
    let page_meta = &pages.info[page];

    let mut column_children = Vec::with_capacity(4);

    if let Some(parent) = page_meta.parent {
        let parent_meta = &pages.info[parent];

        column_children.push(
            text::body(parent_meta.title.as_str())
                .apply(container)
                .padding([0, 0, 0, 6])
                .into(),
        );
    }

    column_children.push(
        crate::widget::search_page_link(&page_meta.title)
            .on_press(crate::Message::Page(page))
            .into(),
    );

    column_children.push(vertical().height(Length::Fixed(8.)).into());
    column_children.push(divider::horizontal::heavy().into());

    column::with_children(column_children).into()
}

pub fn search_page_link<Message: 'static>(title: &str) -> button::TextButton<'_, Message> {
    button::text(title).class(button::ButtonClass::Link)
}

#[must_use]
pub fn page_title<Message: 'static>(page: &page::Info) -> Element<'_, Message> {
    row::with_capacity(2)
        .push(text::title3(page.title.as_str()))
        .push(horizontal())
        .into()
}

#[must_use]
pub fn display_container<'a, Message: 'a>(widget: Element<'a, Message>) -> Element<'a, Message> {
    container(widget)
        .class(crate::theme::display_container_screen())
        .apply(container)
        .padding(4)
        .class(crate::theme::display_container_frame())
        .apply(container)
        .center_x(Length::Fill)
        .into()
}

#[must_use]
pub fn page_list_item<'a, Message: 'static + Clone>(
    title: impl Into<Cow<'a, str>> + 'a,
    _description: impl Into<Cow<'a, str>> + 'a,
    info: impl Into<Cow<'a, str>> + 'a,
    icon: icon::Handle,
    message: Message,
) -> list::list_column::ListButton<'a, Message> {
    let info = info.into();

    let glyph = container(icon.icon().size(17).class(crate::theme::row_icon()))
    .width(Length::Fixed(20.0))
    .align_x(Alignment::Center);

    let mut trailing = row::with_capacity(2)
        .align_y(Alignment::Center)
        .spacing(8);

    if !info.is_empty() {
        trailing = trailing.push(text::body(info).class(crate::theme::secondary_text()));
    }

    trailing = trailing.push(chevron());

    list::list_column::button(
        row::with_capacity(3)
            .push(glyph)
            .push(text::body(title).width(Length::Fill))
            .push(trailing)
            .align_y(Alignment::Center)
            .spacing(12),
    )
    .on_press(message)
}

#[must_use]
pub fn sub_page_header<'a, Message: 'static + Clone>(
    sub_page: &'a str,
    parent_page: &'a str,
    on_press: Message,
) -> Element<'a, Message> {
    let previous_button = button::icon(icon::from_name("go-previous-symbolic"))
        .extra_small()
        .padding(0)
        .label(parent_page)
        .spacing(4)
        .class(button::ButtonClass::Link)
        .on_press(on_press);

    row::with_capacity(2)
        .push(text::title3(sub_page))
        .push(previous_button)
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
}

pub fn go_next_item<Msg: 'static>(
    description: &str,
    msg_opt: impl Into<Option<Msg>>,
) -> list::ListButton<'_, Msg> {
    settings::item_row(vec![
        text::body(description)
            .width(Length::Fill)
            .wrapping(Wrapping::Word)
            .into(),
        chevron(),
    ])
    .apply(list::button)
    .on_press_maybe(msg_opt.into())
}

pub fn go_next_with_item<'a, Msg: 'static>(
    description: &'a str,
    item: impl Into<cosmic::Element<'a, Msg>>,
    msg_opt: impl Into<Option<Msg>>,
) -> list::ListButton<'a, Msg> {
    settings::item_row(vec![
        text::body(description)
            .width(Length::Fill)
            .wrapping(Wrapping::Word)
            .into(),
        row::with_capacity(2)
            .push(item)
            .push(chevron())
            .align_y(Alignment::Center)
            .spacing(theme::spacing().space_s)
            .into(),
    ])
    .apply(list::button)
    .on_press_maybe(msg_opt.into())
}

pub fn selection_context_item<'a, Msg: 'static>(
    name: &'a str,
    selected: bool,
    msg_opt: impl Into<Option<Msg>>,
) -> list::ListButton<'a, Msg> {
    let svg_accent = Rc::new(|theme: &cosmic::Theme| widget::svg::Style {
        color: Some(theme.cosmic().accent_text_color().into()),
    });

    settings::item_row(vec![
        text::body(name)
            .class(if selected {
                theme::Text::Accent
            } else {
                theme::Text::Default
            })
            .wrapping(Wrapping::Word)
            .width(Length::Fill)
            .into(),
        if selected {
            icon::from_name("object-select-symbolic")
                .size(16)
                .icon()
                .class(theme::Svg::Custom(svg_accent.clone()))
                .into()
        } else {
            horizontal().width(16.).into()
        },
    ])
    .apply(list::button)
    .on_press_maybe(msg_opt.into())
}

/// The only popup Settings opens; same builder API as `cosmic::widget::dialog`.
pub fn dialog<'a, Message>() -> Dialog<'a, Message> {
    Dialog {
        title: None,
        icon: None,
        body: None,
        controls: Vec::new(),
        primary: None,
        secondary: None,
        tertiary: None,
        width: Length::Fixed(440.0),
    }
}

pub struct Dialog<'a, Message> {
    title: Option<Cow<'a, str>>,
    icon: Option<Element<'a, Message>>,
    body: Option<Cow<'a, str>>,
    controls: Vec<Element<'a, Message>>,
    primary: Option<Element<'a, Message>>,
    secondary: Option<Element<'a, Message>>,
    tertiary: Option<Element<'a, Message>>,
    width: Length,
}

impl<'a, Message> Dialog<'a, Message> {
    pub fn title(mut self, title: impl Into<Cow<'a, str>>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<Element<'a, Message>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn body(mut self, body: impl Into<Cow<'a, str>>) -> Self {
        self.body = Some(body.into());
        self
    }

    pub fn control(mut self, control: impl Into<Element<'a, Message>>) -> Self {
        self.controls.push(control.into());
        self
    }

    pub fn primary_action(mut self, button: impl Into<Element<'a, Message>>) -> Self {
        self.primary = Some(button.into());
        self
    }

    pub fn secondary_action(mut self, button: impl Into<Element<'a, Message>>) -> Self {
        self.secondary = Some(button.into());
        self
    }

    pub fn tertiary_action(mut self, button: impl Into<Element<'a, Message>>) -> Self {
        self.tertiary = Some(button.into());
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }
}

impl<'a, Message: Clone + 'static> From<Dialog<'a, Message>> for Element<'a, Message> {
    fn from(dialog: Dialog<'a, Message>) -> Self {
        let text = column::with_capacity(2)
            .spacing(8)
            .width(Length::Fill)
            .push_maybe(dialog.title.map(|title| text::title3(title).size(18.0)))
            .push_maybe(dialog.body.map(|body| {
                container(scroll_area(
                    text::body(body)
                        .class(crate::theme::secondary_text())
                        .wrapping(Wrapping::Word),
                ))
                .max_height(240.0)
            }));
        let header = row::with_capacity(2)
            .spacing(16)
            .push_maybe(dialog.icon)
            .push(text);
        let content = dialog.controls.into_iter().fold(
            column::with_capacity(4)
                .spacing(16)
                .width(Length::Fill)
                .push(header),
            |content, control| content.push(control),
        );
        let buttons = row::with_capacity(4)
            .spacing(8)
            .width(Length::Fill)
            .align_y(Alignment::Center)
            .push_maybe(dialog.tertiary)
            .push(horizontal())
            .push_maybe(dialog.secondary)
            .push_maybe(dialog.primary);
        container(
            column::with_capacity(3)
                .width(Length::Fill)
                .push(container(content).padding(24).width(Length::Fill))
                .push(cosmic::iced::widget::rule::horizontal(1).class(crate::theme::rule()))
                .push(
                    container(buttons)
                        .padding([14, 24])
                        .width(Length::Fill)
                        .class(crate::theme::dialog_buttons()),
                ),
        )
        .padding(1)
        .width(dialog.width)
        .class(crate::theme::dialog_surface())
        .into()
    }
}

/// A page's context drawer, shown as a dialog. The title and the search field
/// stay in place while the content scrolls within `max_height`.
pub fn sheet<'a, Message: Clone + 'static>(
    drawer: ContextDrawer<'a, Message>,
    max_height: f32,
) -> Element<'a, Message> {
    let mut sheet = dialog().width(Length::Fixed(480.0));
    sheet.title = drawer.title;
    sheet.controls.extend(drawer.header);
    sheet
        .control(container(scroll_area(drawer.content)).max_height(max_height))
        .primary_action(standard_button(fl!("close")).on_press(drawer.on_close))
        .into()
}
