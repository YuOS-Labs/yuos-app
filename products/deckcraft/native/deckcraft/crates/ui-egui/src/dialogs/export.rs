use craft::ui::contract::Bind;
use craft::ui::dialog::DialogHost;
use craft::ui::patterns::form_dialogs::{DialogFields, HostedParamDialog, Param, ParamDialog, ParamKind, ParamLayout, ParamResult, RadioLayout};
use craft::ui::runtime::env::Label;
use deckcraft_engine::gif_export::{DEFAULT_SECONDS, DEFAULT_WIDTH, MAX_SECONDS, MAX_WIDTH, MIN_SECONDS, MIN_WIDTH, SIZE_PRESETS, check_seconds};
use egui::Context;
use serde_json::{Value, json};

use crate::SlideApp;
use crate::i18n::tr;

fn options<const N: usize>(values: [(&'static str, &'static str); N]) -> Vec<(String, Label)> {
    values.into_iter().map(|(key, label)| (key.into(), label.into())).collect()
}

/// Opens export format and format-specific options on the document form.
pub(crate) fn open(app: &SlideApp, ctx: &Context, _params: &Value) -> HostedParamDialog {
    let n = app.session.active().map_or(0, |state| state.doc.slides.len()) as i64;
    let mut sizes: Vec<_> = SIZE_PRESETS
        .into_iter()
        .map(|(key, _)| {
            let label = match key {
                "small" => tr("Small (640 px wide)"),
                "large" => tr("Large (1280 px wide)"),
                "extraLarge" => tr("Extra Large (1920 px wide)"),
                _ => tr("Medium (960 px wide)"),
            };
            (key.to_owned(), Label::from(label))
        })
        .collect();
    sizes.push(("custom".into(), tr("Custom width").into()));
    let rows = vec![
        Param::new(
            "fmt",
            tr("Export the presentation as:"),
            ParamKind::radio(
                options([
                    ("pdf", tr("PDF document (.pdf)")),
                    ("png", tr("PNG images (current slide)")),
                    ("pngAll", tr("PNG images (all slides)")),
                    ("jpeg", tr("JPEG image (current slide)")),
                    ("jpegAll", tr("JPEG images (all slides)")),
                    ("pptx", tr("PowerPoint Presentation (.pptx)")),
                    ("outline", tr("Outline (.txt)")),
                    ("gif", tr("Animated GIF (.gif)")),
                    ("rtf", tr("Outline/RTF (.rtf)")),
                ]),
                Some("pdf".into()),
            ),
        ),
        Param::new(
            "layout",
            tr("Print layout:"),
            ParamKind::choice(
                options([
                    ("slides", tr("Full Page Slides")),
                    ("notes", tr("Notes Pages")),
                    ("h1", tr("Handouts (1 slide per page)")),
                    ("h2", tr("Handouts (2 slides per page)")),
                    ("h3", tr("Handouts (3 slides per page)")),
                    ("h4", tr("Handouts (4 slides per page)")),
                    ("h6", tr("Handouts (6 slides per page)")),
                    ("h9", tr("Handouts (9 slides per page)")),
                ]),
                Some("slides".into()),
            ),
        )
        .visible_when("fmt", "pdf"),
        Param::new("hidden", tr("Include hidden slides"), ParamKind::bool(false)).visible_when("fmt", "pdf"),
        Param::new("pngTransparent", tr("Transparent background"), ParamKind::bool(false))
            .visible_when_in("fmt", ["png", "pngAll"])
            .tooltip(tr("Leave the slide background out: only what is on the slide is drawn")),
        Param::new("gifSize", tr("Size:"), ParamKind::choice(sizes, Some("medium".into()))).visible_when("fmt", "gif"),
        Param::new(
            "gifWidth",
            tr("Width (pixels):"),
            ParamKind::int(Some(i64::from(MIN_WIDTH)), Some(i64::from(MAX_WIDTH)), i64::from(DEFAULT_WIDTH)),
        )
        .visible_when("fmt", "gif")
        .visible_when("gifSize", "custom"),
        Param::number("gifSeconds", tr("Seconds per slide:"), DEFAULT_SECONDS, 0.1, 1)
            .bounds(Some(MIN_SECONDS), Some(MAX_SECONDS))
            .visible_when("fmt", "gif"),
        Param::new("gifFrom", tr("From slide:"), ParamKind::int(Some(1), Some(n), 1)).visible_when("fmt", "gif"),
        Param::new("gifTo", tr("To slide:"), ParamKind::int(Some(1), Some(n), n)).visible_when("fmt", "gif"),
        Param::new("gifLoop", tr("Loop forever"), ParamKind::bool(true)).visible_when("fmt", "gif"),
        Param::new("gifHidden", tr("Include hidden slides"), ParamKind::bool(false)).visible_when("fmt", "gif"),
    ];
    HostedParamDialog::new(ctx, "export", DialogFields::new(), move |fields| {
        ParamDialog::new("export", tr("Export"), rows.clone())
            .values(Bind::bound(fields))
            .layout(ParamLayout::Document)
            .caption_column(true)
            .radios(RadioLayout::Column)
            .ok_label(Label::from(tr("Export")))
    })
}

/// Validates the slide range and exports with the accepted format's options.
pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _host: &mut DialogHost) -> Result<(), String> {
    let fields = &result.fields;
    let fmt = fields.text("fmt").unwrap_or("pdf");
    let extra = match fmt {
        "pdf" => {
            let (layout, per_page) = match fields.text("layout").unwrap_or("slides") {
                "notes" => ("notes", 0),
                "h1" => ("handouts", 1),
                "h2" => ("handouts", 2),
                "h3" => ("handouts", 3),
                "h4" => ("handouts", 4),
                "h6" => ("handouts", 6),
                "h9" => ("handouts", 9),
                _ => ("slides", 0),
            };
            json!({"layout": layout, "perPage": per_page, "includeHidden": fields.bool("hidden").unwrap_or(false)})
        }
        "png" | "pngAll" => {
            json!({"transparentBackground": fields.bool("pngTransparent").unwrap_or(false)})
        }
        "gif" => {
            let n = app.session.active().map_or(0, |state| state.doc.slides.len()) as i64;
            let (from, to) = (fields.int("gifFrom").unwrap_or(1), fields.int("gifTo").unwrap_or(n));
            if !(1 <= from && from <= to && to <= n) {
                return Err(format!("Slides: choose a range from 1 to {n}"));
            }
            let size = fields.text("gifSize").unwrap_or("medium");
            let width = if size == "custom" { json!(fields.int("gifWidth").unwrap_or(i64::from(DEFAULT_WIDTH))) } else { json!(size) };
            let seconds = check_seconds(fields.number("gifSeconds").unwrap_or(DEFAULT_SECONDS)).map_err(|error| error.to_string())?;
            let mut params = json!({
                "width": width, "secondsPerSlide": seconds,
                "loop": fields.bool("gifLoop").unwrap_or(true), "includeHidden": fields.bool("gifHidden").unwrap_or(false),
            });
            // The UI's inclusive 1..2 is the engine's indices [0, 1]; a full range uses its all-slides default.
            if from != 1 || to != n {
                params["slides"] = json!(((from - 1)..to).collect::<Vec<_>>());
            }
            params
        }
        _ => json!({}),
    };
    app.export_as(fmt, extra);
    Ok(())
}
