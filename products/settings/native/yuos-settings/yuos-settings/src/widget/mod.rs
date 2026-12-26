// Copyright 2023 System76 <info@system76.com>
// SPDX-License-Identifier: GPL-3.0-only

use std::borrow::Cow;
use std::rc::Rc;

use cosmic::app::ContextDrawer;
use cosmic::iced::core::text::{LineHeight, Wrapping};
use cosmic::iced::widget::scrollable;
use cosmic::iced::{Alignment, Color, Length};
use cosmic::widget::color_picker::ColorPickerUpdate;
use cosmic::widget::{
    self, ColorPickerModel, button, column, container, list, list_column, row,
    settings,
    space::horizontal,
};
use cosmic::{Apply, Element, theme};
use yuos_settings_page as page;

pub mod icons;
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
    button.height(30.0).padding([0, 14]).font_size(13)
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

/// Between the edge of a field and its text. Fields are as high as buttons.
const FIELD_PADDING: [f32; 2] = [6.0, 10.0];

pub fn text_field<'a, Message: Clone + 'static>(
    placeholder: impl Into<Cow<'a, str>>,
    value: impl Into<Cow<'a, str>>,
) -> widget::TextInput<'a, Message> {
    widget::text_input(placeholder, value)
        .padding(FIELD_PADDING)
        .line_height(LineHeight::Absolute(18.0.into()))
        .size(13.0)
}

/// A field that says what to look for. `on_search` gets nothing when it is cleared.
pub fn search_field<'a, Message: Clone + 'static>(
    value: &'a str,
    on_search: impl Fn(String) -> Message + 'a,
) -> widget::TextInput<'a, Message> {
    let clear = (!value.is_empty()).then(|| on_search(String::new()));
    let field = text_field(fl!("search"), value)
        .padding([4.0, 4.0, 4.0, FIELD_PADDING[1]])
        .leading_icon(
            container(icons::drawing(icons::SEARCH, 16).class(crate::theme::row_icon()))
                .center_y(Length::Fixed(22.0))
                .into(),
        )
        .on_input(on_search);
    match clear {
        Some(clear) => field.trailing_icon(small_button(icons::CLOSE, clear)),
        None => field,
    }
}

pub fn secure_field<'a, Message: Clone + 'static>(
    placeholder: impl Into<Cow<'a, str>>,
    value: impl Into<Cow<'a, str>>,
    on_visible_toggle: Option<Message>,
    hidden: bool,
) -> widget::TextInput<'a, Message> {
    let field = text_field(placeholder, value);
    let field = if hidden { field.password() } else { field };
    match on_visible_toggle {
        Some(toggle) => field
            .padding([4.0, 4.0, 4.0, FIELD_PADDING[1]])
            .trailing_icon(small_button(
                if hidden { icons::SHOW } else { icons::HIDE },
                toggle,
            )),
        None => field,
    }
}

/// A button as high as a line, such as the one at the end of a field.
pub fn small_button<'a, Message: Clone + 'static>(
    svg: &'static [u8],
    on_press: impl Into<Option<Message>>,
) -> Element<'a, Message> {
    button::custom(container(icons::drawing(svg, 14)).center(Length::Fixed(22.0)))
        .padding(0)
        .class(crate::theme::tool_button())
        .on_press_maybe(on_press.into())
        .into()
}

/// Ghost icon button for row actions.
pub fn icon_action<'a, Message>(svg: &'static [u8]) -> button::IconButton<'a, Message> {
    button::icon(icons::handle(svg)).class(crate::theme::tool_button())
}

/// A row's "…" button and, while `open`, the menu below it.
pub fn more_menu<'a, Message: Clone + 'static>(
    open: bool,
    toggle: impl Fn(bool) -> Message,
    items: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let button = button::custom(
        container(icons::drawing(icons::MORE, 16)).center(Length::Fixed(28.0)),
    )
    .padding(0)
    .class(crate::theme::tool_button())
    .on_press(toggle(!open));
    if !open {
        return button.into();
    }
    widget::popover(button)
        .position(widget::popover::Position::BottomEnd)
        .on_close(toggle(false))
        .popup(
            container(column::with_children(items).width(Length::Fixed(200.0)))
                .padding(5)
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
        .padding([7, 10])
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
    icons::drawing(icons::CHEVRON, 16)
        .class(crate::theme::tertiary_icon())
        .into()
}

/// A scrollable with the slim scrollbar used across Settings.
pub fn scroll_area<'a, Message>(
    content: impl Into<Element<'a, Message>>,
) -> cosmic::iced::widget::Scrollable<'a, Message, cosmic::Theme, cosmic::Renderer> {
    widget::scrollable(content)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new()
                .width(5)
                .scroller_width(5)
                .margin(3),
        ))
        .class(cosmic::style::iced::Scrollable::Minimal)
}

/// How large a round thing to choose from is, such as a colour.
pub const SWATCH: u16 = 22;

/// Round things to choose from. An outline slides to the chosen one.
pub fn swatches<'a, Message: Clone + 'static>(
    choices: Vec<Element<'a, Message>>,
    chosen: Option<usize>,
) -> Element<'a, Message> {
    widget::highlight(
        widget::flex_row(choices).column_spacing(13).row_spacing(12),
        chosen.map(|place| (place as u64, place)),
        |theme| crate::theme::chosen_outline(theme, f32::from(SWATCH) / 2.0),
    )
}

/// A colour among [`swatches`].
pub fn swatch<'a, Message: Clone + 'static>(
    color: Color,
    chosen: bool,
    on_press: Message,
) -> Element<'a, Message> {
    button::custom(widget::space().width(SWATCH).height(SWATCH))
        .padding(0)
        .class(crate::theme::color_swatch(color, chosen))
        .on_press(on_press)
        .into()
}

/// A slider, and what it is set to.
pub fn level<'a, Message: 'static>(
    value: impl Into<Cow<'a, str>> + 'a,
    slider: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    row::with_capacity(2)
        .push(slider_end(value).align_x(Alignment::End))
        .push(slider_track(slider))
        .spacing(12)
        .align_y(Alignment::Center)
        .into()
}

/// A slider, and what its two ends mean.
pub fn range<'a, Message: 'static>(
    low: impl Into<Cow<'a, str>> + 'a,
    high: impl Into<Cow<'a, str>> + 'a,
    slider: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    row::with_capacity(3)
        .push(slider_end(low).align_x(Alignment::End))
        .push(slider_track(slider))
        .push(slider_end(high))
        .spacing(12)
        .align_y(Alignment::Center)
        .into()
}

fn slider_end<'a>(label: impl Into<Cow<'a, str>> + 'a) -> text::SettingsText<'a> {
    text::body(label)
        .class(crate::theme::secondary_text())
        .width(Length::Fixed(46.0))
}

/// All sliders are as long, unless the window is too narrow.
fn slider_track<'a, Message: 'static>(
    slider: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    container(slider).max_width(240).into()
}

/// A message that something went wrong.
pub fn notice<'a, Message: 'a>(message: impl Into<Cow<'a, str>> + 'a) -> Element<'a, Message> {
    outcome(message.into(), false)
}

/// A message that something went well.
pub fn done<'a, Message: 'a>(message: impl Into<Cow<'a, str>> + 'a) -> Element<'a, Message> {
    outcome(message.into(), true)
}

fn outcome<'a, Message: 'a>(message: Cow<'a, str>, well: bool) -> Element<'a, Message> {
    container(text::body(message).wrapping(Wrapping::WordOrGlyph))
        .width(Length::Fill)
        .padding([12, 16])
        .class(crate::theme::outcome(well))
        .into()
}

/// The keys of a shortcut, each on a cap of its own.
pub fn keys<'a, Message: 'static>(shortcut: &str) -> Element<'a, Message> {
    let caps = shortcut.split('+').filter(|key| !key.is_empty()).map(|key| {
        container(text::caption(key_name(key)).class(crate::theme::secondary_text()))
            .padding([2, 7])
            .class(crate::theme::key_cap())
            .into()
    });
    row::with_children(caps.collect::<Vec<_>>()).spacing(4).into()
}

fn key_name(key: &str) -> String {
    match key {
        "Left" => "←".into(),
        "Right" => "→".into(),
        "Up" => "↑".into(),
        "Down" => "↓".into(),
        _ => {
            // XF86AudioMute is the key to mute audio.
            let mut name = String::new();
            for letter in key.strip_prefix("XF86").unwrap_or(key).chars() {
                if name.is_empty() {
                    name.extend(letter.to_uppercase());
                    continue;
                }
                if letter.is_uppercase() && name.ends_with(char::is_lowercase) {
                    name.push(' ');
                }
                name.push(letter);
            }
            name
        }
    }
}

/// A card in place of what is not there yet.
pub fn nothing<'a, Message: 'a>(label: impl Into<Cow<'a, str>> + 'a) -> Element<'a, Message> {
    container(text::body(label).class(crate::theme::secondary_text()))
        .center_x(Length::Fill)
        .padding([26, 16])
        .class(crate::theme::section_card())
        .into()
}

/// Below a card: what there is to know about it, and the buttons that act on it.
pub fn footer<'a, Message: 'static>(
    note: impl Into<Cow<'a, str>> + 'a,
    buttons: impl IntoIterator<Item = Element<'a, Message>>,
) -> Element<'a, Message> {
    row::with_capacity(4)
        .push(
            text::caption(note)
                .class(crate::theme::secondary_text())
                .width(Length::Fill),
        )
        .extend(buttons)
        .spacing(8)
        .align_y(Alignment::Center)
        .padding([0, 0, 0, 16])
        .into()
}

/// The title of a card, above it.
pub fn heading<'a, Message: 'a>(title: impl Into<Cow<'a, str>> + 'a) -> Element<'a, Message> {
    container(text::heading(title)).padding([0, 16]).into()
}

/// Around the content of a row in a card.
const ROW_PADDING: [u16; 2] = [8, 16];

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
            .list_item_padding(ROW_PADDING)
            .divider_padding(ROW_PADDING[1])
            .style(crate::theme::section_card()),
    ))
}

pub struct SettingsSection<'a, Message>(settings::Section<'a, Message>);

impl<'a, Message: Clone + 'static> SettingsSection<'a, Message> {
    pub fn title(self, title: impl Into<Cow<'a, str>> + 'a) -> Self {
        let title = title.into();
        if title.is_empty() {
            return self;
        }
        Self(self.0.header(heading(title)))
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
        .list_item_padding(ROW_PADDING)
        .divider_padding(ROW_PADDING[1])
        .style(crate::theme::section_card())
}

/// A menu of choices kept in a toolkit model.
pub fn choice_menu<'a, Message, T>(
    model: &widget::dropdown::multi::Model<String, T>,
    on_select: impl Fn(T) -> Message + Send + Sync + 'static,
) -> Element<'a, Message>
where
    Message: Clone + 'static,
    T: Clone + PartialEq + Send + Sync + 'static,
{
    let (names, values): (Vec<_>, Vec<_>) = model
        .lists
        .iter()
        .flat_map(|list| list.options.iter().cloned())
        .unzip();
    let selected = values
        .iter()
        .position(|value| Some(value) == model.selected.as_ref());
    widget::dropdown(names, selected, move |place| on_select(values[place].clone())).into()
}

pub use widget::segmented_control::choices as segmented_control;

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

/// The page that the results below it are from.
#[must_use]
pub fn search_header<Message>(
    pages: &page::Binder<Message>,
    page: page::Entity,
) -> cosmic::Element<'_, crate::Message> {
    let info = &pages.info[page];
    let title = match info.parent {
        Some(parent) => format!("{} › {}", pages.info[parent].title, info.title),
        None => info.title.clone(),
    };
    button::custom(text::heading(title))
        .padding([3, 8])
        .class(crate::theme::menu_item_button(false))
        .on_press(crate::Message::Page(page))
        .apply(container)
        .padding([0, 8])
        .into()
}

#[must_use]
pub fn display_container<'a, Message: 'a>(widget: Element<'a, Message>) -> Element<'a, Message> {
    container(widget)
        .class(crate::theme::display_container_screen())
        .apply(container)
        .padding(5)
        .class(crate::theme::display_container_frame())
        .apply(container)
        .center_x(Length::Fill)
        .into()
}

/// A row that opens something.
#[must_use]
pub fn page_list_item<'a, Message: 'static + Clone>(
    title: impl Into<Cow<'a, str>> + 'a,
    info: impl Into<Cow<'a, str>> + 'a,
    message: Message,
) -> list::list_column::ListButton<'a, Message> {
    page_list_item_with_icon(title, info, None, message)
}

#[must_use]
pub fn page_list_item_with_icon<'a, Message: 'static + Clone>(
    title: impl Into<Cow<'a, str>> + 'a,
    info: impl Into<Cow<'a, str>> + 'a,
    icon: Option<Element<'a, Message>>,
    message: Message,
) -> list::list_column::ListButton<'a, Message> {
    let info = info.into();
    let info = (!info.is_empty()).then(|| text::body(info).class(crate::theme::secondary_text()));

    list::list_column::button(
        row::with_capacity(4)
            .push_maybe(icon)
            .push(text::body(title).width(Length::Fill))
            .push_maybe(info)
            .push(chevron())
            .align_y(Alignment::Center)
            .spacing(12),
    )
    .on_press(message)
}

/// A row that can be pressed, or is only there to be read.
pub fn pressable<'a, Message: 'static>(
    row: impl Into<Element<'a, Message>>,
    on_press: Option<Message>,
) -> list::ListItem<'a, Message> {
    match on_press {
        Some(message) => list::ListItem::Button(list::button(row).on_press(message)),
        None => list::ListItem::Element(row.into()),
    }
}

/// A row that does something, and says so in nothing but its colour.
pub fn action_item<'a, Message: 'static + Clone>(
    label: impl Into<Cow<'a, str>> + 'a,
    on_press: impl Into<Option<Message>>,
) -> list::ListButton<'a, Message> {
    let on_press = on_press.into();
    let class = if on_press.is_some() {
        crate::theme::accent_text()
    } else {
        crate::theme::tertiary_text()
    };
    list::button(text::body(label).class(class)).on_press_maybe(on_press)
}

/// [`action_item`] for what takes something away.
pub fn danger_item<'a, Message: 'static + Clone>(
    label: impl Into<Cow<'a, str>> + 'a,
    on_press: Message,
) -> list::ListButton<'a, Message> {
    list::button(text::body(label).class(crate::theme::danger_text())).on_press(on_press)
}

/// The title of what a page has opened in its place, and the way back.
pub fn back_header<'a, Message: 'static + Clone>(
    title: impl Into<Cow<'a, str>> + 'a,
    on_back: Message,
) -> Element<'a, Message> {
    row::with_capacity(2)
        .push(round_button(icons::BACK, 28.0, on_back))
        .push(text::title3(title))
        .spacing(12)
        .align_y(Alignment::Center)
        .into()
}

pub fn round_button<'a, Message: 'static + Clone>(
    svg: &'static [u8],
    size: f32,
    on_press: Message,
) -> Element<'a, Message> {
    button::custom(container(icons::drawing(svg, 16)).center(Length::Fixed(size)))
        .padding(0)
        .class(crate::theme::round_button())
        .on_press(on_press)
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
            icons::drawing(icons::CHECK, 16)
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
            column::with_capacity(2)
                .width(Length::Fill)
                .spacing(24)
                .push(content)
                .push(buttons),
        )
        .padding(24)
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
