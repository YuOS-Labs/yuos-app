use super::arrange::arrange_group;
use super::galleries::cref_param;
use super::picture_format::style_grid;
use super::states;
use crate::i18n::{tr, trf};
use crate::panels::color_row::{color_menu, take_color_answer};
use crate::{SlideApp, icons::Icon};
use craft::menu::ribbon::{Gallery, GalleryFace, GalleryItem, GalleryMore, RibbonGroup, RibbonRow};
use craft::ui::buttons::{Arrangement, Button, SplitButton, SplitMenu, ToggleButton};
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, BodyCx, Entry, Props as _, Show as _, ShowContainer as _, Trigger};
use craft::ui::controls::disclosure::DisclosureGlyph;
use craft::ui::display::Divider;
use craft::ui::layout_components::{Row, Stack};
use craft::ui::list::{ThumbAspect, ThumbSize};
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::primitives::{ContentPainterCx, DataWidth, IconMark, IconSpec, PaintShape};
use craft::ui::runtime::access::PopupKind;
use craft::ui::runtime::commands::CommandRef;
use craft::ui::style::DataColor;
use craft::ui::tile_grid::{ColumnRule, TileGrid};
use deckcraft_model::{ColorRef, ShapeKind};
use egui::{Color32, CornerRadius, Rect, pos2, vec2};
use serde_json::{Value, json};

/// Opens table style options, shading, borders and drawing tools.
pub(crate) fn table_design(app: &mut SlideApp, row: &mut RibbonRow<'_>) {
    let table = app.session.active().and_then(|doc| {
        doc.selected_shapes().into_iter().find_map(|shape| match &shape.kind {
            ShapeKind::Table(table) => Some(table.clone()),
            _ => None,
        })
    });
    row.group(RibbonGroup::new("table.options", tr("Table Style Options"), Icon::Borders.id().into()), |ui| {
        let flags = table.as_ref().map(|t| [t.first_row, t.first_col, t.last_row, t.last_col, t.band_row, t.band_col]).unwrap_or_default();
        let options = [
            (tr("Header Row"), "headerRow", flags[0]),
            (tr("First Column"), "firstColumn", flags[1]),
            (tr("Total Row"), "totalRow", flags[2]),
            (tr("Last Column"), "lastColumn", flags[3]),
            (tr("Banded Rows"), "bandedRows", flags[4]),
            (tr("Banded Columns"), "bandedColumns", flags[5]),
        ];
        Stack::new().show(ui, |ui, _| {
            for pair in options.chunks(2) {
                Row::new().show(ui, |ui, _| {
                    for &(label, key, flag) in pair {
                        if let Some(&value) = Checkbox::new(Bind::given(flag)).label(label).show(ui).value() {
                            let _ = app.run("table.options", json!({(key): value}));
                        }
                    }
                });
            }
        });
    });
    row.group(RibbonGroup::new("table.styles", tr("Table Styles"), Icon::QuickStyles.id().into()), |ui| {
        let styles = deckcraft_model::table::table_styles();
        let sc = app.color_scheme();
        let current = table.as_ref().map(|t| t.style.clone()).unwrap_or_default();
        let quick: Vec<_> = styles.iter().filter(|(id, _)| id.starts_with("medium2") || id == "none" || id == "grid").take(8).collect();
        let paints: Vec<_> = quick
            .iter()
            .map(|(id, _)| {
                let sc = &sc;
                move |cx: &ContentPainterCx<'_>, rect| paint_table_style(cx, rect, id, sc)
            })
            .collect();
        let items: Vec<_> = quick
            .iter()
            .zip(&paints)
            .map(|((id, label), paint)| GalleryItem { key: id.clone(), label: tr(label).to_owned().into(), face: GalleryFace::Paint(paint) })
            .collect();
        let mut more_pick = None;
        let mut body = |ui: &mut egui::Ui, cx: &mut BodyCx<'_>| {
            // Every style as a grid of swatches the size of the ribbon's, six to a row.
            let grid = TileGrid::new(tr("Table Styles"))
                .card_columns(6)
                .column_rule(ColumnRule::Exactly(6))
                .thumb_size(ThumbSize::Large)
                .natural_height(true);
            if let Some(style) =
                style_grid(ui, grid, &styles, Some(&current), ThumbAspect::new(48, 36), |cx, rect, id| paint_table_style(cx, rect, id, &sc))
            {
                more_pick = Some(style);
                cx.request_close();
            }
        };
        let out = Gallery::<String>::new(tr("Table Styles"), &items, Some(&current))
            .tiles(8, 4)
            .aspect(ThumbAspect::new(48, 40))
            .more(GalleryMore::Body(&mut body))
            .show(ui);
        if let Some(style) = out.picked.or(more_pick) {
            let _ = app.run("table.style", json!({"style": style}));
        }
    });
    let shading_key = "ribbon.tableDesign.shading";
    // Answers outlive the menu body. Taking them outside group measurement consumes each once across repeated passes.
    if let Some(pick) = take_color_answer(app, shading_key) {
        apply_shading(app, pick);
    }
    row.group(RibbonGroup::new("table.shading", tr("Shading"), Icon::Shading.id().into()), |ui| {
        let accent = app.color_scheme().get(deckcraft_color::SchemeSlot::Accent1);
        let accent = Color32::from_rgb(accent.r, accent.g, accent.b);
        // A small swatch split on the group's top row, as the font colour's.
        Stack::new().show(ui, |ui, _| {
            SplitButton::<()>::command(
                CommandRef::with_params("table.cellFill", json!({"color": "accent1"})),
                SplitMenu::Body(Box::new(|ui, cx| {
                    if let Some(pick) = color_menu(app, ui, cx, shading_key, Some(tr("No Fill"))) {
                        apply_shading(app, pick);
                    }
                })),
            )
            .label(tr("Shading"))
            .icon(IconSpec::svg(Icon::Shading.id()).with_mark(IconMark::bar(DataColor::from(accent))))
            .icon_only()
            .show(ui);
        });
    });
    let pen_key = "ribbon.tableDesign.penColor";
    if let Some(Some(color)) = take_color_answer(app, pen_key) {
        app.table_pen["color"] = cref_param(&color);
    }
    row.group(RibbonGroup::new("table.borders", tr("Borders"), Icon::Borders.id().into()), |ui| {
        let opener = Button::new(tr("Borders"))
            .icon(Icon::Borders.id())
            .arrangement(Arrangement::Stacked)
            .trailing_icon(DisclosureGlyph::menu_button())
            .popup(PopupKind::Menu)
            .show(ui);
        Menu::new(tr("Borders")).opened_by(&opener.response, Trigger::Click).show(ui, |ui, cx| {
            let pen = app.table_pen.clone();
            for (label, which) in [
                (tr("No Border"), "none"),
                (tr("All Borders"), "all"),
                (tr("Outside Borders"), "outside"),
                (tr("Inside Borders"), "inside"),
                (tr("Top Border"), "top"),
                (tr("Bottom Border"), "bottom"),
                (tr("Left Border"), "left"),
                (tr("Right Border"), "right"),
                (tr("Inside Horizontal Border"), "insideH"),
                (tr("Inside Vertical Border"), "insideV"),
                (tr("Diagonal Down Border"), "diagDown"),
                (tr("Diagonal Up Border"), "diagUp"),
            ] {
                let mut params = pen.clone();
                params["which"] = json!(which);
                if MenuItem::command(CommandRef::with_params("table.borders", params)).icon(Icon::Borders.id()).label(label).show(ui).ran {
                    cx.request_close();
                }
            }
            Divider::horizontal().show(ui);
            Menu::submenu_row(ui, tr("Pen Weight"), |ui, _| {
                let entries: Vec<_> = [0.25, 0.5, 0.75, 1.0, 1.5, 2.25, 3.0, 4.5, 6.0]
                    .into_iter()
                    .map(|width| Entry::new(width, trf!("{n} pt", n = width)).checked(pen.get("width").and_then(Value::as_f64) == Some(width)))
                    .collect();
                if let Some(width) = Menu::inline(tr("Pen Weight")).values().pick(ui, &entries).picked {
                    app.table_pen["width"] = json!(width);
                }
            });
            Menu::submenu_row(ui, tr("Pen Style"), |ui, _| {
                let entries: Vec<_> =
                    [(tr("Solid"), "solid"), (tr("Dash"), "dash"), (tr("Dot"), "sysDot"), (tr("Dash Dot"), "dashDot"), (tr("Long Dash"), "lgDash")]
                        .into_iter()
                        .map(|(label, dash)| {
                            Entry::new(dash.to_owned(), label).checked(pen.get("dash").and_then(Value::as_str).unwrap_or("solid") == dash)
                        })
                        .collect();
                if let Some(dash) = Menu::inline(tr("Pen Style")).values().pick(ui, &entries).picked {
                    app.table_pen["dash"] = json!(dash);
                }
            });
            Menu::submenu_row(ui, tr("Pen Color"), |ui, cx| {
                if let Some(Some(color)) = color_menu(app, ui, cx, pen_key, None) {
                    app.table_pen["color"] = cref_param(&color);
                }
            });
        });
    });
    row.group(RibbonGroup::new("table.draw", tr("Draw Borders"), Icon::Pencil.id().into()), |ui| {
        for (icon, label, kind) in draw_borders() {
            ToggleButton::command(states::tool_ref(&kind, true)).icon(icon.id()).label(label).arrangement(Arrangement::Stacked).show(ui);
        }
    });
}

/// The Draw Borders group's toggles.
pub(super) fn draw_borders() -> [(Icon, &'static str, deckcraft_engine::ToolKind); 2] {
    use deckcraft_engine::ToolKind;
    use deckcraft_engine::tools::{DRAW_TABLE, TABLE_ERASER};
    [
        (Icon::Pencil, tr("Draw Table"), ToolKind::Shape { preset: DRAW_TABLE.into() }),
        (Icon::Eraser, tr("Table Eraser"), ToolKind::Shape { preset: TABLE_ERASER.into() }),
    ]
}

fn apply_shading(app: &mut SlideApp, pick: Option<ColorRef>) {
    let params = pick.map_or_else(|| json!({"none": true}), |color| json!({"color": cref_param(&color)}));
    let _ = app.run("table.cellFill", params);
}

fn paint_table_style(cx: &ContentPainterCx<'_>, r: Rect, id: &str, sc: &deckcraft_color::ColorScheme) {
    let slot = match id.rsplit('-').next().unwrap_or("accent1") {
        "accent2" => deckcraft_color::SchemeSlot::Accent2,
        "accent3" => deckcraft_color::SchemeSlot::Accent3,
        "accent4" => deckcraft_color::SchemeSlot::Accent4,
        "accent5" => deckcraft_color::SchemeSlot::Accent5,
        "accent6" => deckcraft_color::SchemeSlot::Accent6,
        "tx1" => deckcraft_color::SchemeSlot::Dk1,
        _ => deckcraft_color::SchemeSlot::Accent1,
    };
    let accent = sc.get(slot);
    let a = Color32::from_rgb(accent.r, accent.g, accent.b);
    let kind = id.split('-').next().unwrap_or("");
    cx.with_draw(|d| {
        for row in 0..4 {
            let y = r.min.y + row as f32 * r.height() / 4.0;
            let rr = Rect::from_min_size(pos2(r.min.x, y), vec2(r.width(), r.height() / 4.0));
            let c = match (kind, row) {
                ("none", _) | ("grid", _) => Color32::WHITE,
                ("light1", 0) | ("light2", _) => Color32::WHITE,
                ("dark1", 0) => Color32::BLACK,
                ("dark1", _) => a.lerp_to_gamma(Color32::BLACK, 0.3),
                (_, 0) => a,
                (_, k) if k % 2 == 1 => a.lerp_to_gamma(Color32::WHITE, 0.6),
                _ => a.lerp_to_gamma(Color32::WHITE, 0.8),
            };
            d.data_fill(&PaintShape::Rect(rr, CornerRadius::ZERO), DataColor::from(c));
            d.stroke(
                &PaintShape::Path(vec![rr.left_bottom(), rr.right_bottom()]),
                DataWidth::points(0.5),
                DataColor::from(if kind == "grid" { Color32::GRAY } else { Color32::WHITE }),
            );
        }
        if kind == "grid" || kind == "light2" {
            d.stroke(
                &PaintShape::Rect(r, CornerRadius::ZERO),
                DataWidth::points(0.8),
                DataColor::from(if kind == "grid" { Color32::GRAY } else { a }),
            );
        }
    });
}

/// Opens table row, column, merge, distribution and cell alignment controls.
pub(crate) fn table_layout(app: &mut SlideApp, row: &mut RibbonRow<'_>) {
    row.group(RibbonGroup::new("table.rows", tr("Rows & Columns"), Icon::InsertAbove.id().into()), |ui| {
        let opener = Button::new(tr("Delete"))
            .icon(Icon::DeleteTable.id())
            .arrangement(Arrangement::Stacked)
            .trailing_icon(DisclosureGlyph::menu_button())
            .popup(PopupKind::Menu)
            .show(ui);
        Menu::new(tr("Delete")).opened_by(&opener.response, Trigger::Click).show(ui, |ui, cx| {
            for (label, id) in
                [(tr("Delete Columns"), "table.deleteColumn"), (tr("Delete Rows"), "table.deleteRow"), (tr("Delete Table"), "edit.delete")]
            {
                if MenuItem::command(id).icon(Icon::DeleteTable.id()).label(label).show(ui).ran {
                    cx.request_close();
                }
            }
        });
        for (icon, label, id) in [
            (Icon::InsertAbove, tr("Insert\nAbove"), "table.insertRowAbove"),
            (Icon::InsertBelow, tr("Insert\nBelow"), "table.insertRowBelow"),
            (Icon::InsertLeft, tr("Insert\nLeft"), "table.insertColumnLeft"),
            (Icon::InsertRight, tr("Insert\nRight"), "table.insertColumnRight"),
        ] {
            Button::command(id).icon(icon.id()).label(label).arrangement(Arrangement::Stacked).show(ui);
        }
    });
    row.group(RibbonGroup::new("table.merge", tr("Merge"), Icon::MergeCells.id().into()), |ui| {
        for (icon, label, id) in [(Icon::MergeCells, tr("Merge\nCells"), "table.merge"), (Icon::SplitCells, tr("Split\nCells"), "table.split")] {
            Button::command(id).icon(icon.id()).label(label).arrangement(Arrangement::Stacked).show(ui);
        }
    });
    row.group(RibbonGroup::new("table.distribute", tr("Cell Size"), Icon::DistributeV.id().into()), |ui| {
        Stack::new().show(ui, |ui, _| {
            Button::command("table.distributeRows").icon(Icon::DistributeV.id()).label(tr("Distribute Rows")).show(ui);
            Button::command("table.distributeColumns").icon(Icon::DistributeH.id()).label(tr("Distribute Columns")).show(ui);
        });
    });
    row.group(RibbonGroup::new("table.alignment", tr("Alignment"), Icon::AlignLeft.id().into()), |ui| {
        Stack::new().show(ui, |ui, _| {
            Row::new().show(ui, |ui, _| {
                for (icon, label, id) in [
                    (Icon::AlignLeft, tr("Align Left"), "format.alignLeft"),
                    (Icon::AlignCenter, tr("Center"), "format.alignCenter"),
                    (Icon::AlignRight, tr("Align Right"), "format.alignRight"),
                ] {
                    ToggleButton::command(id).icon(icon.id()).label(label).icon_only().show(ui);
                }
            });
            Row::new().show(ui, |ui, _| {
                for (label, anchor, tip) in [
                    (tr("Top"), "top", tr("Align text to the top of the cell")),
                    (tr("Center"), "middle", tr("Align text to the center of the cell")),
                    (tr("Bottom"), "bottom", tr("Align text to the bottom of the cell")),
                ] {
                    Button::command(CommandRef::with_params("table.cellAlign", json!({"anchor": anchor}))).label(label).tooltip(tip).show(ui);
                }
                let opener = Button::new(tr("Cell Margins")).trailing_icon(DisclosureGlyph::menu_button()).popup(PopupKind::Menu).show(ui);
                Menu::new(tr("Cell Margins")).opened_by(&opener.response, Trigger::Click).show(ui, |ui, cx| {
                    for (label, preset) in [(tr("Normal"), "normal"), (tr("None"), "none"), (tr("Narrow"), "narrow"), (tr("Wide"), "wide")] {
                        if MenuItem::command(CommandRef::with_params("table.cellMargins", json!({"preset": preset}))).label(label).show(ui).ran {
                            cx.request_close();
                        }
                    }
                });
            });
        });
    });
    arrange_group(app, row);
}
