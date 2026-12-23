//! The document's pages as the page view's source: sizes from the layout, pictures rendered by the raster
//! renderer and versioned by what the pages show.

use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use craft::behavior::kurbo::Size;
use craft::pages::ui::PageSource;
use craft::ui::primitives::textures::{LoadedPicture, Revision, ThumbRender, ThumbRequest, ThumbSource};
use wordcraft_doc::{Document, Pos};
use wordcraft_layout::DocLayout;

use super::WordApp;
use super::pages::{PageKeys, page_render_options, page_shows, view_key};

/// How far a request's side can lie above the size on screen it was made for: `ThumbRequest` rounds sides up to
/// multiples of 16 pixels.
const SIDE_STEP: f64 = 17.0;

/// A page dimension (points) safe to lay out: finite, at least 1 pt, at most `cap`.
fn dim(v: f32, cap: f32) -> f64 {
    f64::from(if v.is_finite() { v.clamp(1.0, cap) } else { 72.0 })
}

/// The pages of one pass's layout. It owns what it reads (the page view holds it while the body edits the app), so
/// the document is a copy taken for the pass: its blocks, styles and numbering are shared, not duplicated.
pub(super) struct WordPages {
    doc: Arc<Document>,
    layout: Arc<DocLayout>,
    keys: RefCell<PageKeys>,
    view: u64,
    options: wordcraft_render::RenderOptions,
    /// The page a drag took an object off, and the object: rendered without it.
    hidden: Option<(usize, Pos)>,
    /// Device pixels per page point on screen, when the view's scale is known.
    pixels: Option<f64>,
    /// Page sizes are whole device pixels at `pixels`.
    whole_pixels: bool,
}

impl WordPages {
    /// The source of `layout` for this pass. The page fingerprints move out of the app for the pass; give them back
    /// with [`WordPages::into_keys`].
    pub(super) fn new(app: &mut WordApp, layout: &Arc<DocLayout>, dim_body: bool, hidden: Option<(usize, Pos)>) -> Self {
        let view = view_key(app, dim_body, hidden.as_ref().map(|(_, p)| p));
        let options = page_render_options(app, dim_body);
        let doc = if let Some((_, preview, _, _)) = &app.canvas.table_preview_layout {
            Arc::new(preview.clone())
        } else {
            let key = (app.session.document_id(), app.session.rev());
            match &app.canvas.doc_snapshot {
                Some((k, snap)) if *k == key => Arc::clone(snap),
                _ => {
                    let snap = Arc::new(app.session.doc.clone());
                    app.canvas.doc_snapshot = Some((key, Arc::clone(&snap)));
                    snap
                }
            }
        };
        WordPages {
            doc,
            layout: layout.clone(),
            keys: RefCell::new(std::mem::take(&mut app.canvas.page_keys)),
            view,
            options,
            hidden,
            pixels: None,
            whole_pixels: false,
        }
    }

    /// The pages show at `pixels` device pixels per point: their pictures are drawn pixel for pixel, not resampled from
    /// the request's rounded side, which blurs text. `whole` also rounds the page sizes to whole pixels; a fitted view
    /// must not, as its zoom follows from the sizes.
    pub(super) fn at_scale(mut self, pixels: f64, whole: bool) -> Self {
        self.pixels = Some(pixels).filter(|px| px.is_finite() && *px > 0.0);
        self.whole_pixels = whole;
        self
    }

    /// Page `page`'s size in points as the view lays it out.
    fn size(&self, page: usize) -> Size {
        let Some(p) = self.layout.pages.get(page) else { return Size::new(72.0, 72.0) };
        let size = Size::new(dim(p.w, 1e5), dim(p.h, 1e6));
        match self.pixels {
            Some(px) if self.whole_pixels => {
                let whole = |v: f64| (v * px).round().max(1.0) / px;
                Size::new(whole(size.width), whole(size.height))
            }
            _ => size,
        }
    }

    /// The part of a page of `size` between the fractions `from` and `to`, as the area (points) and scale that draw it
    /// pixel for pixel; `None` when `side` is not the request for it at the view's scale.
    fn exact(&self, size: Size, from: (f32, f32), to: (f32, f32), side: u32) -> Option<(wordcraft_geom::Rect, f32)> {
        let px = self.pixels?;
        let at = |fraction: f32, length: f64| (f64::from(fraction) * length * px).round();
        let (x, y) = (at(from.0, size.width), at(from.1, size.height));
        let (w, h) = (at(to.0, size.width) - x, at(to.1, size.height) - y);
        let longest = w.max(h);
        if w < 1.0 || h < 1.0 || !(longest - 1.0..=longest + SIDE_STEP).contains(&f64::from(side)) {
            return None;
        }
        // The renderer rounds a picture's size up, so half a pixel less gives exactly `w` by `h`.
        let points = |v: f64| (v / px) as f32;
        Some((wordcraft_geom::Rect::new(points(x), points(y), points(w - 0.5), points(h - 0.5)), px as f32))
    }

    /// The pass's document snapshot, shared with the accessibility describer so the pass holds one copy.
    pub(super) fn doc(&self) -> Arc<Document> {
        Arc::clone(&self.doc)
    }

    /// The page fingerprints, to put back into the canvas state.
    pub(super) fn into_keys(self) -> PageKeys {
        self.keys.into_inner()
    }
}

impl ThumbSource<usize> for WordPages {
    fn revision(&self, page: &usize, _request: &ThumbRequest) -> Revision {
        let mut h = DefaultHasher::new();
        page_shows(&mut self.keys.borrow_mut(), &self.layout, *page, self.view).hash(&mut h);
        self.pixels.map(f64::to_bits).hash(&mut h);
        Revision::new(h.finish())
    }

    fn render(&self, page: &usize, request: &ThumbRequest) -> ThumbRender {
        let index = *page;
        if self.layout.pages.get(index).is_none() {
            return ThumbRender::Blank;
        }
        let size = self.size(index);
        let (pw, ph) = (size.width as f32, size.height as f32);
        let (x0, y0, x1, y1) = match request.region {
            Some(r) => (r.min.x.clamp(0.0, 1.0), r.min.y.clamp(0.0, 1.0), r.max.x.clamp(0.0, 1.0), r.max.y.clamp(0.0, 1.0)),
            None => (0.0, 0.0, 1.0, 1.0),
        };
        let area = wordcraft_geom::Rect::new(x0 * pw, y0 * ph, ((x1 - x0) * pw).max(0.01), ((y1 - y0) * ph).max(0.01));
        let longest = area.w.max(area.h);
        let cap = wordcraft_render::MAX_SIDE as f32 / longest;
        let scale = request.side as f32 / longest;
        let scale = if scale.is_finite() { scale.clamp(0.01, cap.max(0.01)) } else { 1.0 };
        let (area, scale) = self.exact(size, (x0, y0), (x1, y1), request.side).unwrap_or((area, scale));
        let (doc, layout) = (Arc::clone(&self.doc), Arc::clone(&self.layout));
        let mut options = self.options.clone();
        options.display.hide_object = self.hidden.as_ref().filter(|(hidden, _)| *hidden == index).map(|(_, pos)| pos.clone());
        ThumbRender::Later(Box::new(move |_cancel| {
            let Some(page) = layout.pages.get(index) else { return Ok(LoadedPicture::Blank) };
            let img = wordcraft_render::render_area(&doc, page, area, scale, &options);
            // Both are premultiplied RGBA8, so the pixels go across as they are.
            Ok(LoadedPicture::Image(egui::ColorImage::from_rgba_premultiplied([img.width as usize, img.height as usize], &img.pixels)))
        }))
    }
}

impl PageSource for WordPages {
    fn page_count(&self) -> usize {
        self.layout.pages.len()
    }

    fn page_size(&self, page: usize) -> Size {
        self.size(page)
    }
}
