// SPDX-License-Identifier: GPL-3.0-only

//! HTML message bodies, laid out and painted by Blitz.
//!
//! Nothing in a message can run or reach the network: Blitz has no scripts, and
//! [`Images`] is the only source it can load from.

use anyrender::render_to_buffer;
use anyrender_vello_cpu::VelloCpuImageRenderer;
use blitz_dom::{
    DocumentConfig, FontContext, NodeId, Point as DocPoint, UserAgentStylesheet, local_name,
};
use blitz_html::HtmlDocument;
use blitz_paint::paint_scene;
use blitz_traits::net::{NetHandler, NetProvider, Request};
use blitz_traits::shell::{ColorScheme, Viewport};
use cosmic::iced::advanced::image::{Handle, Image, Renderer as _};
use cosmic::iced::advanced::widget::{Tree, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, clipboard, layout, renderer};
use cosmic::iced::keyboard::{self, Key};
use cosmic::iced::{Event, Length, Point, Rectangle, Size, mouse};
use cosmic::{Element, Renderer, Theme};
use data_url::DataUrl;
use flate2::{Compression, write::ZlibEncoder};
use parley::fontique::{FontInfoOverride, GenericFamily};
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Write;
use std::sync::Arc;

/// Image content as `data:` URLs, by the address the message uses.
pub type Images = HashMap<String, String>;

/// Side of a painted tile in physical pixels; only visible tiles are painted.
const TILE: u32 = 512;

/// Sans-serif fonts that messages ask for by name and Yu OS does not ship.
const STAND_INS: &[&str] = &[
    "-apple-system",
    "BlinkMacSystemFont",
    "Segoe UI",
    "Arial",
    "Helvetica",
    "Helvetica Neue",
    "Roboto",
    "Open Sans",
    "Verdana",
    "Tahoma",
    "Calibri",
    "Trebuchet MS",
    "PingFang SC",
    "Hiragino Sans GB",
    "Microsoft YaHei",
    "微软雅黑",
    "SimHei",
    "黑体",
];

thread_local! {
    static FONTS: FontContext = fonts();
}

/// System fonts, with the interface font standing in for missing sans-serif ones.
fn fonts() -> FontContext {
    let mut fonts = FontContext::new();
    let collection = &mut fonts.collection;
    let Some(interface) = collection.family_by_name("Inter") else {
        return fonts;
    };
    for generic in [GenericFamily::SansSerif, GenericFamily::SystemUi] {
        let others: Vec<_> = collection.generic_families(generic).collect();
        collection.set_generic_families(generic, [interface.id()].into_iter().chain(others));
    }
    // Blitz ends every list of missing fonts with serif; Chinese should still read as sans-serif.
    let serif: Vec<_> = ["Noto Serif", "Noto Sans CJK SC"]
        .into_iter()
        .filter_map(|name| collection.family_id(name))
        .collect();
    let others: Vec<_> = collection.generic_families(GenericFamily::Serif).collect();
    collection.set_generic_families(GenericFamily::Serif, serif.into_iter().chain(others));
    let faces: Vec<_> = interface
        .fonts()
        .iter()
        .filter(|font| [400.0, 600.0, 700.0].contains(&font.weight().value()))
        .filter_map(|font| font.load(None))
        .collect();
    for name in STAND_INS {
        if collection.family_id(name).is_none() {
            for face in &faces {
                collection.register_fonts(
                    face.clone(),
                    Some(FontInfoOverride {
                        family_name: Some(name),
                        ..Default::default()
                    }),
                );
            }
        }
    }
    fonts
}

#[derive(Default)]
pub struct Offline(Images);

/// Images a page already has.
pub type Pictures = Arc<Offline>;

impl NetProvider for Offline {
    fn fetch(&self, _document: usize, request: Request, handler: Box<dyn NetHandler>) {
        let url = request.url.to_string();
        let source = if url.starts_with("data:") {
            Some(&url)
        } else {
            self.0.get(&url)
        };
        let content = source
            .and_then(|source| DataUrl::process(source).ok())
            .and_then(|data| data.decode_to_vec().ok());
        match content {
            Some((bytes, _)) => handler.bytes(url, bytes.into()),
            None => handler.error(url, "not available offline".into()),
        }
    }
}

pub struct Page {
    html: String,
    images: Arc<Offline>,
    styled: bool,
    adapts: bool,
    canvas: RefCell<Option<Canvas>>,
}

struct Canvas {
    document: HtmlDocument,
    dark: bool,
    width: f32,
    scale: f32,
    /// Logical pixels per CSS pixel; below 1 when a wide layout is shrunk to fit.
    zoom: f32,
    height: f32,
    tiles: HashMap<u32, Handle>,
}

/// An A4 sheet in points, and the margin around its content.
const SHEET: (f32, f32) = (595.0, 842.0);
const MARGIN: f32 = 42.0;

/// The message as a PDF, to print it.
pub fn pdf(html: &str, images: Pictures) -> Vec<u8> {
    const WIDTH: f32 = 700.0;
    const SCALE: f32 = 2.0;
    let mut canvas = Page::with(html, images).open(false);
    canvas.fit(WIDTH, SCALE);
    let across = (WIDTH * SCALE) as usize;
    let point = (SHEET.0 - 2.0 * MARGIN) / across as f32;
    let sheet = ((SHEET.1 - 2.0 * MARGIN) / point) as usize;
    let total = ((canvas.height * SCALE).ceil() as usize).max(1);

    let mut objects = Vec::<Vec<u8>>::new();
    let mut pages = Vec::new();
    let mut top = 0;
    while top < total {
        let mut rows = sheet.min(total - top);
        let pixels = canvas.paint(top as u32, rows as u32);
        if top + rows < total {
            // Break between lines, where a row of pixels has one color.
            let blank = |row: &usize| {
                let row = &pixels[(row - 1) * across * 4..row * across * 4];
                row.chunks_exact(4).all(|pixel| pixel == &row[..4])
            };
            rows = (rows * 3 / 4..=rows).rev().find(blank).unwrap_or(rows);
        }
        let mut colors = ZlibEncoder::new(Vec::new(), Compression::default());
        for pixel in pixels[..rows * across * 4].chunks_exact(4) {
            colors
                .write_all(&pixel[..3])
                .expect("memory takes every write");
        }
        let colors = colors.finish().expect("memory takes every write");
        let (width, height) = (across as f32 * point, rows as f32 * point);
        let content = format!(
            "q {width} 0 0 {height} {MARGIN} {} cm /P Do Q",
            SHEET.1 - MARGIN - height
        );
        // The first two objects are the catalog and the list of pages.
        let at = objects.len() + 3;
        pages.push(at);
        objects.push(
            format!(
                "<</Type/Page/Parent 2 0 R/MediaBox[0 0 {} {}]/Contents {} 0 R/Resources<</XObject<</P {} 0 R>>>>>>",
                SHEET.0, SHEET.1, at + 1, at + 2
            )
            .into_bytes(),
        );
        objects.push(
            format!("<</Length {}>>stream\n{content}\nendstream", content.len()).into_bytes(),
        );
        let mut picture = format!(
            "<</Type/XObject/Subtype/Image/Width {across}/Height {rows}/ColorSpace/DeviceRGB/BitsPerComponent 8/Filter/FlateDecode/Length {}>>stream\n",
            colors.len()
        )
        .into_bytes();
        picture.extend(colors);
        picture.extend(b"\nendstream");
        objects.push(picture);
        top += rows;
    }
    let kids: String = pages.iter().map(|page| format!("{page} 0 R ")).collect();
    let front = [
        "<</Type/Catalog/Pages 2 0 R>>".to_string(),
        format!("<</Type/Pages/Count {}/Kids[{kids}]>>", pages.len()),
    ];

    let mut file = b"%PDF-1.4\n".to_vec();
    let mut places = Vec::new();
    let all = front.into_iter().map(String::into_bytes).chain(objects);
    for (index, object) in all.enumerate() {
        places.push(file.len());
        file.extend(format!("{} 0 obj\n", index + 1).into_bytes());
        file.extend(object);
        file.extend(b"\nendobj\n");
    }
    let table = file.len();
    file.extend(format!("xref\n0 {}\n0000000000 65535 f \n", places.len() + 1).into_bytes());
    for place in &places {
        file.extend(format!("{place:010} 00000 n \n").into_bytes());
    }
    let size = places.len() + 1;
    file.extend(
        format!("trailer\n<</Size {size}/Root 1 0 R>>\nstartxref\n{table}\n%%EOF\n").into_bytes(),
    );
    file
}

impl Page {
    pub fn new(html: &str, images: Images) -> Self {
        let images = images
            .into_iter()
            .filter_map(|(url, data)| {
                Some((blitz_traits::net::Url::parse(&url).ok()?.into(), data))
            })
            .collect();
        Self::with(html, Arc::new(Offline(images)))
    }

    /// Other HTML with the same images.
    pub fn with_html(&self, html: &str) -> Self {
        Self::with(html, self.images.clone())
    }

    /// The same HTML with other images.
    pub fn with_images(&self, images: Images) -> Self {
        Self::new(&self.html, images)
    }

    pub fn pictures(&self) -> Pictures {
        self.images.clone()
    }

    fn with(html: &str, images: Pictures) -> Self {
        let lower = html.to_ascii_lowercase();
        Self {
            html: html.to_string(),
            images,
            styled: ["bgcolor", "background", "color:", "color="]
                .iter()
                .any(|mark| lower.contains(mark)),
            adapts: lower.contains("prefers-color-scheme"),
            canvas: RefCell::new(None),
        }
    }

    /// Whether the message brings light-only colors that need a white sheet in the dark theme.
    pub fn needs_paper(&self, dark: bool) -> bool {
        dark && self.styled && !self.adapts
    }

    pub fn view<'a, Message: 'a>(
        &'a self,
        scale: f32,
        dark: bool,
        on_link: fn(String) -> Message,
    ) -> Element<'a, Message> {
        Element::new(PageView {
            page: self,
            scale,
            dark: dark && !self.needs_paper(dark),
            on_link,
        })
    }

    fn open(&self, dark: bool) -> Canvas {
        let (background, ink, line, link) = if dark {
            ("#1f1f22", "#f4f4f5", "#3f3f46", "#6cb6ff")
        } else {
            ("#fff", "#18181b", "#e4e4e7", "#0a6fd6")
        };
        let text = if self.styled {
            "font-size:14px;line-height:1.5"
        } else {
            "font-size:14.5px;line-height:1.65"
        };
        let style = format!(
            "html{{background:{background};color:{ink};{text};\
             font-family:sans-serif}}\
             body{{margin:0;overflow-wrap:break-word}}\
             img:not([height]){{max-width:100%}}\
             a[href]{{color:{link}}}\
             table[align=center i],:is(center,[align=center i])>table{{margin-inline:auto}}\
             table[border]:not([border='0']),\
             table[border]:not([border='0'])>*>tr>:is(td,th){{border:1px solid #a1a1aa}}\
             blockquote{{margin:.6em 0;padding-left:1em;border-left:2px solid {line}}}"
        );
        let document = HtmlDocument::from_html(
            &self.html,
            DocumentConfig {
                base_url: Some("https://message.invalid/".into()),
                net_provider: Some(self.images.clone()),
                ua_stylesheets: vec![
                    UserAgentStylesheet::default_sheet(),
                    UserAgentStylesheet::parse(&style),
                ],
                font_ctx: Some(FONTS.with(Clone::clone)),
                ..Default::default()
            },
        );
        Canvas {
            document,
            dark,
            width: 0.0,
            scale: 0.0,
            zoom: 1.0,
            height: 0.0,
            tiles: HashMap::new(),
        }
    }

    fn fit(&self, width: f32, scale: f32, dark: bool) -> f32 {
        let mut slot = self.canvas.borrow_mut();
        if slot.as_ref().is_none_or(|canvas| canvas.dark != dark) {
            *slot = Some(self.open(dark));
        }
        let canvas = slot.as_mut().expect("canvas was just opened");
        if canvas.width != width || canvas.scale != scale {
            canvas.fit(width, scale);
        }
        canvas.height
    }
}

impl Canvas {
    fn fit(&mut self, width: f32, scale: f32) {
        self.width = width;
        self.scale = scale;
        self.tiles.clear();
        self.lay_out(1.0);
        let content = self
            .document
            .root_element()
            .final_layout()
            .scrollable_overflow_rect
            .right();
        if content > width + 1.0 {
            self.lay_out((width / content).max(0.4));
        }
        self.height = self.document.root_element().final_layout().size.height * self.zoom;
    }

    fn lay_out(&mut self, zoom: f32) {
        self.zoom = zoom;
        self.document.set_viewport(Viewport::new(
            (self.width * self.scale).round() as u32,
            (800.0 * self.scale).round() as u32,
            self.scale * zoom,
            if self.dark {
                ColorScheme::Dark
            } else {
                ColorScheme::Light
            },
        ));
        self.document.resolve_at_time_origin();
        // Images found in style sheets arrive after the first pass asked for them.
        self.document.resolve_at_time_origin();
    }

    fn tile(&mut self, index: u32) -> Handle {
        if let Some(tile) = self.tiles.get(&index) {
            return tile.clone();
        }
        let width = (self.width * self.scale).round() as u32;
        let tile = Handle::from_rgba(width, TILE, self.paint(index * TILE, TILE));
        self.tiles.insert(index, tile.clone());
        tile
    }

    /// Pixels of a strip across the page, `top` and `height` in physical pixels.
    fn paint(&mut self, top: u32, height: u32) -> Vec<u8> {
        let width = (self.width * self.scale).round() as u32;
        let (document, scale) = (&mut self.document, self.scale * self.zoom);
        document.set_viewport_scroll(DocPoint {
            x: 0.0,
            y: f64::from(top) / f64::from(scale),
        });
        let pixels = render_to_buffer::<VelloCpuImageRenderer, _>(
            |scene| paint_scene(scene, document, 1.0, width, height, 0, 0),
            width,
            height,
        );
        document.set_viewport_scroll(DocPoint { x: 0.0, y: 0.0 });
        pixels
    }

    fn link(&self, at: Point) -> Option<String> {
        let mut node = self
            .document
            .hit(at.x / self.zoom, at.y / self.zoom)?
            .node_id;
        loop {
            let current = self.document.get_node(node)?;
            if let Some(element) = current.element_data()
                && element.name.local == local_name!("a")
                && let Some(href) = element.attr(local_name!("href"))
            {
                return Some(href.trim().to_string());
            }
            node = current.parent?;
        }
    }

    fn text_at(&self, at: Point) -> Option<(NodeId, usize)> {
        self.document
            .find_text_position(at.x / self.zoom, at.y / self.zoom)
    }
}

struct PageView<'a, Message> {
    page: &'a Page,
    scale: f32,
    dark: bool,
    on_link: fn(String) -> Message,
}

#[derive(Default)]
struct Pressed {
    active: bool,
    link: Option<String>,
}

impl<Message> Widget<Message, Theme, Renderer> for PageView<'_, Message> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Pressed>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Pressed::default())
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let width = limits.max().width.max(1.0);
        layout::Node::new(Size::new(
            width,
            self.page.fit(width, self.scale, self.dark),
        ))
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let (Some(visible), Some(canvas)) = (
            bounds.intersection(viewport),
            &mut *self.page.canvas.borrow_mut(),
        ) else {
            return;
        };
        let side = TILE as f32 / self.scale;
        let first = ((visible.y - bounds.y) / side).floor() as u32;
        let last = ((visible.y + visible.height - bounds.y) / side).ceil() as u32;
        canvas
            .tiles
            .retain(|index, _| (first.saturating_sub(4)..last + 4).contains(index));
        for index in first..last {
            let handle = canvas.tile(index);
            renderer.draw_image(
                Image::new(handle).snap(true),
                Rectangle {
                    y: bounds.y + index as f32 * side,
                    height: side,
                    ..bounds
                },
                visible,
            );
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let pressed = tree.state.downcast_mut::<Pressed>();
        let Some(canvas) = &mut *self.page.canvas.borrow_mut() else {
            return;
        };
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if canvas.document.has_text_selection() {
                    canvas.document.clear_text_selection();
                    canvas.tiles.clear();
                    shell.request_redraw();
                }
                if let Some(at) = cursor.position_in(layout.bounds()) {
                    *pressed = Pressed {
                        active: true,
                        link: canvas.link(at),
                    };
                    if let Some((node, offset)) = canvas.text_at(at) {
                        canvas
                            .document
                            .set_text_selection(node, offset, node, offset);
                    }
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if pressed.active => {
                if let Some(at) = cursor.position_from(layout.bounds().position())
                    && canvas
                        .document
                        .extend_text_selection_to_point(at.x / canvas.zoom, at.y / canvas.zoom)
                {
                    canvas.tiles.clear();
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if pressed.active => {
                let Pressed { link, .. } = std::mem::take(pressed);
                let selected = canvas
                    .document
                    .get_selected_text()
                    .is_some_and(|text| !text.is_empty());
                if let (false, Some(link), Some(at)) =
                    (selected, link, cursor.position_in(layout.bounds()))
                    && canvas.link(at).as_ref() == Some(&link)
                {
                    shell.publish((self.on_link)(link));
                }
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Character(key),
                modifiers,
                ..
            }) if key == "c" && modifiers.command() => {
                if let Some(text) = canvas.document.get_selected_text()
                    && !text.is_empty()
                {
                    clipboard.write(clipboard::Kind::Standard, text);
                    shell.capture_event();
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let (Some(at), Some(canvas)) = (
            cursor.position_in(layout.bounds()),
            &*self.page.canvas.borrow(),
        ) else {
            return mouse::Interaction::None;
        };
        if canvas.link(at).is_some() {
            mouse::Interaction::Pointer
        } else if canvas.text_at(at).is_some() {
            mouse::Interaction::Text
        } else {
            mouse::Interaction::None
        }
    }
}
