//! Render del lienzo, reglas, selección y previsualizaciones.

use std::cell::RefCell;

use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

use crate::editor::{Ctx, DragKind, Editor, BASE_CH, BASE_CW};
use crate::engine::{self, GlyphSet, GH, GW};
use crate::model::{Doc, Layer};

const WORKSPACE: &str = "#141414";
const RULER: &str = "#1d1d1d";
const RULER_LINE: &str = "#3a3a3a";
const RULER_TEXT: &str = "#8a8a8a";
const ACCENT: &str = "#ff5a5a";

thread_local! {
    static SCRATCH: RefCell<Option<HtmlCanvasElement>> = const { RefCell::new(None) };
    static EXPORT_SCRATCH: RefCell<Option<HtmlCanvasElement>> = const { RefCell::new(None) };
}

fn document() -> Option<web_sys::Document> {
    web_sys::window()?.document()
}

fn new_canvas(width: u32, height: u32) -> Option<HtmlCanvasElement> {
    let canvas = document()?
        .create_element("canvas")
        .ok()?
        .dyn_into::<HtmlCanvasElement>()
        .ok()?;
    canvas.set_width(width.max(1));
    canvas.set_height(height.max(1));
    Some(canvas)
}

fn ctx2d(canvas: &HtmlCanvasElement) -> Option<CanvasRenderingContext2d> {
    canvas
        .get_context("2d")
        .ok()?
        .and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok())
}

fn scratch(width: u32, height: u32) -> Option<HtmlCanvasElement> {
    SCRATCH.with(|slot| {
        let mut slot = slot.borrow_mut();
        let recreate = slot
            .as_ref()
            .map(|c| c.width() != width || c.height() != height)
            .unwrap_or(true);
        if recreate {
            *slot = new_canvas(width, height);
        }
        slot.clone()
    })
}

fn exp_scratch(width: u32, height: u32) -> Option<HtmlCanvasElement> {
    EXPORT_SCRATCH.with(|slot| {
        let mut slot = slot.borrow_mut();
        let recreate = slot
            .as_ref()
            .map(|c| c.width() != width || c.height() != height)
            .unwrap_or(true);
        if recreate {
            *slot = new_canvas(width, height);
        }
        slot.clone()
    })
}

pub fn paint(ctx: &Ctx) {
    let Some(canvas) = ctx.canvas.get() else {
        return;
    };
    let w = canvas.client_width() as f64;
    let h = canvas.client_height() as f64;
    if w < 2.0 || h < 2.0 {
        return;
    }
    let dpr = web_sys::window()
        .map(|w| w.device_pixel_ratio())
        .unwrap_or(1.0);
    let pw = (w * dpr).round() as u32;
    let ph = (h * dpr).round() as u32;
    if canvas.width() != pw || canvas.height() != ph {
        canvas.set_width(pw);
        canvas.set_height(ph);
    }
    let Some(g) = ctx2d(&canvas) else { return };
    let _ = g.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
    g.set_fill_style_str(WORKSPACE);
    g.fill_rect(0.0, 0.0, w, h);

    let ed = ctx.ed.borrow();
    draw_document(&g, &ed, w, h, dpr, pw, ph);
    if ed.view.show_rulers {
        draw_rulers(&g, &ed, w, h);
    }
}

fn draw_document(
    g: &CanvasRenderingContext2d,
    ed: &Editor,
    w: f64,
    h: f64,
    dpr: f64,
    pw: u32,
    ph: u32,
) {
    let zoom = ed.view.zoom;
    let cw = BASE_CW as f64 * zoom as f64;
    let ch = BASE_CH as f64 * zoom as f64;
    let ox = ed.view.pan_x as f64;
    let oy = ed.view.pan_y as f64;
    let doc_w = ed.doc.width as f64 * cw;
    let doc_h = ed.doc.height as f64 * ch;

    if ed.view.show_border {
        g.save();
        g.set_shadow_color("rgba(0,0,0,0.65)");
        g.set_shadow_blur(28.0);
        g.set_shadow_offset_y(10.0);
        g.set_fill_style_str("#0a0a0a");
        g.fill_rect(ox, oy, doc_w, doc_h);
        g.restore();
    }

    g.set_fill_style_str(&engine::hex(ed.doc.bg));
    g.fill_rect(ox, oy, doc_w, doc_h);

    if ed.view.checker && cw > 2.0 {
        draw_checker(g, ox, oy, doc_w, doc_h, cw.min(ch));
    }

    g.save();
    g.begin_path();
    g.rect(ox, oy, doc_w, doc_h);
    g.clip();

    let visible = visible_range(ed, w, h);
    for (index, layer) in ed.doc.layers.iter().enumerate() {
        if !layer.visible || layer.opacity <= 0.01 {
            continue;
        }
        if layer.blend == crate::model::Blend::Normal {
            g.save();
            g.set_global_alpha(layer.opacity as f64);
            draw_layer(g, ed, layer, &visible, cw, ch, ox, oy, index);
            g.restore();
        } else if let Some(off) = scratch(pw, ph) {
            if let Some(og) = ctx2d(&off) {
                let _ = og.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
                let _ = og.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
                og.clear_rect(0.0, 0.0, w, h);
                draw_layer(&og, ed, layer, &visible, cw, ch, ox, oy, index);
                g.save();
                g.set_global_alpha(layer.opacity as f64);
                g.set_global_composite_operation(layer.blend.canvas_op())
                    .ok();
                g.draw_image_with_html_canvas_element_and_dw_and_dh(&off, 0.0, 0.0, w, h)
                    .ok();
                g.restore();
            }
        }
    }

    draw_drag_preview(g, ed, cw, ch, ox, oy, &visible);
    g.restore();

    if ed.view.show_grid && cw >= 5.0 {
        draw_grid(g, cw, ch, ox, oy, &visible);
    }

    if ed.selection.active {
        draw_selection(g, ed, cw, ch, ox, oy, &visible);
    }

    if let Some((hx, hy)) = ed.hover {
        if ed.drag.is_none() && ed.tool != crate::tools::Tool::Hand {
            let x = ox + hx as f64 * cw;
            let y = oy + hy as f64 * ch;
            g.set_stroke_style_str("rgba(255,255,255,0.55)");
            g.set_line_width(1.0);
            g.stroke_rect(x + 0.5, y + 0.5, cw - 1.0, ch - 1.0);
        }
    }

    if ed.view.show_border {
        g.set_stroke_style_str("rgba(255,255,255,0.22)");
        g.set_line_width(1.0);
        g.stroke_rect(ox - 0.5, oy - 0.5, doc_w + 1.0, doc_h + 1.0);
    }
}

fn visible_range(ed: &Editor, w: f64, h: f64) -> (usize, usize, usize, usize) {
    let cw = BASE_CW as f64 * ed.view.zoom as f64;
    let ch = BASE_CH as f64 * ed.view.zoom as f64;
    let ox = ed.view.pan_x as f64;
    let oy = ed.view.pan_y as f64;
    let x0 = ((-ox / cw).floor() as isize).clamp(0, ed.doc.width as isize) as usize;
    let y0 = ((-oy / ch).floor() as isize).clamp(0, ed.doc.height as isize) as usize;
    let x1 = (((w - ox) / cw).ceil() as isize).clamp(0, ed.doc.width as isize) as usize;
    let y1 = (((h - oy) / ch).ceil() as isize).clamp(0, ed.doc.height as isize) as usize;
    (x0, y0, x1.min(ed.doc.width), y1.min(ed.doc.height))
}

fn draw_checker(g: &CanvasRenderingContext2d, ox: f64, oy: f64, w: f64, h: f64, size: f64) {
    let s = size.max(6.0);
    let cols = (w / s).ceil() as i32;
    let rows = (h / s).ceil() as i32;
    for y in 0..rows {
        for x in 0..cols {
            if (x + y) % 2 == 0 {
                g.set_fill_style_str("#1b1b1b");
            } else {
                g.set_fill_style_str("#161616");
            }
            g.fill_rect(ox + x as f64 * s, oy + y as f64 * s, s, s);
        }
    }
}

fn draw_layer(
    g: &CanvasRenderingContext2d,
    ed: &Editor,
    layer: &Layer,
    visible: &(usize, usize, usize, usize),
    cw: f64,
    ch: f64,
    ox: f64,
    oy: f64,
    _index: usize,
) {
    let (x0, y0, x1, y1) = *visible;
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let font = ((BASE_CH * ed.view.zoom * 1.06) as f64).max(1.0);
    g.set_font(&format!(
        "{font}px 'JetBrains Mono', 'Cascadia Mono', Consolas, monospace"
    ));
    g.set_text_align("center");
    g.set_text_baseline("middle");
    let show_text = font >= 3.0;
    let w = ed.doc.width;
    for y in y0..y1 {
        for x in x0..x1 {
            let cell = layer.at(x, y, w);
            if cell.a == 0 && cell.ba == 0 {
                continue;
            }
            let px = ox + x as f64 * cw;
            let py = oy + y as f64 * ch;
            if cell.ba > 0 {
                g.set_fill_style_str(&rgba(cell.bg, cell.ba as f64 / 255.0));
                g.fill_rect(px, py, cw + 0.4, ch + 0.4);
            }
            if cell.a > 0 && cell.ch != ' ' && show_text {
                g.set_fill_style_str(&rgba(cell.fg, cell.a as f64 / 255.0));
                let _ = g.fill_text(
                    &cell.ch.to_string(),
                    px + cw / 2.0,
                    py + ch / 2.0 + ch * 0.03,
                );
            }
        }
    }
}

fn draw_grid(
    g: &CanvasRenderingContext2d,
    cw: f64,
    ch: f64,
    ox: f64,
    oy: f64,
    visible: &(usize, usize, usize, usize),
) {
    let (x0, y0, x1, y1) = *visible;
    g.set_stroke_style_str("rgba(255,255,255,0.075)");
    g.set_line_width(1.0);
    for x in x0..=x1 {
        let px = (ox + x as f64 * cw).round() + 0.5;
        g.begin_path();
        g.move_to(px, oy + y0 as f64 * ch);
        g.line_to(px, oy + y1 as f64 * ch);
        g.stroke();
    }
    for y in y0..=y1 {
        let py = (oy + y as f64 * ch).round() + 0.5;
        g.begin_path();
        g.move_to(ox + x0 as f64 * cw, py);
        g.line_to(ox + x1 as f64 * cw, py);
        g.stroke();
    }
    // Líneas maestras cada 10 celdas.
    g.set_stroke_style_str("rgba(255,255,255,0.14)");
    for x in (x0..=x1).filter(|v| v % 10 == 0) {
        let px = (ox + x as f64 * cw).round() + 0.5;
        g.begin_path();
        g.move_to(px, oy + y0 as f64 * ch);
        g.line_to(px, oy + y1 as f64 * ch);
        g.stroke();
    }
    for y in (y0..=y1).filter(|v| v % 10 == 0) {
        let py = (oy + y as f64 * ch).round() + 0.5;
        g.begin_path();
        g.move_to(ox + x0 as f64 * cw, py);
        g.line_to(ox + x1 as f64 * cw, py);
        g.stroke();
    }
}

fn draw_selection(
    g: &CanvasRenderingContext2d,
    ed: &Editor,
    cw: f64,
    ch: f64,
    ox: f64,
    oy: f64,
    visible: &(usize, usize, usize, usize),
) {
    let (x0, y0, x1, y1) = *visible;
    let w = ed.doc.width;
    g.set_fill_style_str("rgba(255,255,255,0.085)");
    for y in y0..y1 {
        for x in x0..x1 {
            if ed.selection.mask[y * w + x] > 0 {
                g.fill_rect(ox + x as f64 * cw, oy + y as f64 * ch, cw, ch);
            }
        }
    }
    g.save();
    g.set_line_width(1.0);
    g.set_stroke_style_str("rgba(0,0,0,0.85)");
    build_selection_path(g, ed, cw, ch, ox, oy, visible);
    g.stroke();
    g.set_stroke_style_str("rgba(255,255,255,0.95)");
    let dash = js_sys::Array::of2(
        &wasm_bindgen::JsValue::from_f64(4.0),
        &wasm_bindgen::JsValue::from_f64(4.0),
    );
    let _ = g.set_line_dash(dash.as_ref());
    g.set_line_dash_offset((ed.ant % 8) as f64);
    build_selection_path(g, ed, cw, ch, ox, oy, visible);
    g.stroke();
    let empty = js_sys::Array::new();
    let _ = g.set_line_dash(empty.as_ref());
    g.restore();
}

fn build_selection_path(
    g: &CanvasRenderingContext2d,
    ed: &Editor,
    cw: f64,
    ch: f64,
    ox: f64,
    oy: f64,
    visible: &(usize, usize, usize, usize),
) {
    let (x0, y0, x1, y1) = *visible;
    let w = ed.doc.width;
    let h = ed.doc.height;
    g.begin_path();
    for y in y0..y1 {
        for x in x0..x1 {
            if ed.selection.mask[y * w + x] == 0 {
                continue;
            }
            let px = ox + x as f64 * cw;
            let py = oy + y as f64 * ch;
            let up = y == 0 || ed.selection.mask[(y - 1) * w + x] == 0;
            let down = y + 1 >= h || ed.selection.mask[(y + 1) * w + x] == 0;
            let left = x == 0 || ed.selection.mask[y * w + x - 1] == 0;
            let right = x + 1 >= w || ed.selection.mask[y * w + x + 1] == 0;
            if up {
                g.move_to(px, py);
                g.line_to(px + cw, py);
            }
            if down {
                g.move_to(px, py + ch);
                g.line_to(px + cw, py + ch);
            }
            if left {
                g.move_to(px, py);
                g.line_to(px, py + ch);
            }
            if right {
                g.move_to(px + cw, py);
                g.line_to(px + cw, py + ch);
            }
        }
    }
}

fn draw_drag_preview(
    g: &CanvasRenderingContext2d,
    ed: &Editor,
    cw: f64,
    ch: f64,
    ox: f64,
    oy: f64,
    _visible: &(usize, usize, usize, usize),
) {
    let Some(drag) = &ed.drag else { return };
    let sx = ox + drag.start.0 as f64 * cw + cw / 2.0;
    let sy = oy + drag.start.1 as f64 * ch + ch / 2.0;
    let ex = ox + drag.last.0 as f64 * cw + cw / 2.0;
    let ey = oy + drag.last.1 as f64 * ch + ch / 2.0;
    match drag.kind {
        DragKind::Shape => {
            g.save();
            g.set_stroke_style_str(ACCENT);
            g.set_line_width(1.0);
            let dash = js_sys::Array::of2(
                &wasm_bindgen::JsValue::from_f64(3.0),
                &wasm_bindgen::JsValue::from_f64(3.0),
            );
            let _ = g.set_line_dash(dash.as_ref());
            g.begin_path();
            match ed.opts.shape {
                crate::tools::ShapeKind::Line => {
                    g.move_to(sx, sy);
                    g.line_to(ex, ey);
                }
                crate::tools::ShapeKind::Rect => {
                    let x = sx.min(ex);
                    let y = sy.min(ey);
                    g.rect(x, y, (sx - ex).abs(), (sy - ey).abs());
                }
                crate::tools::ShapeKind::Ellipse => {
                    let cx = (sx + ex) / 2.0;
                    let cy = (sy + ey) / 2.0;
                    let rx = (sx - ex).abs() / 2.0;
                    let ry = (sy - ey).abs() / 2.0;
                    g.ellipse(
                        cx,
                        cy,
                        rx.max(1.0),
                        ry.max(1.0),
                        0.0,
                        0.0,
                        std::f64::consts::TAU,
                    )
                    .ok();
                }
            }
            g.stroke();
            g.restore();
        }
        DragKind::Gradient => {
            g.save();
            g.set_stroke_style_str(ACCENT);
            g.set_line_width(1.0);
            let dash = js_sys::Array::of2(
                &wasm_bindgen::JsValue::from_f64(4.0),
                &wasm_bindgen::JsValue::from_f64(3.0),
            );
            let _ = g.set_line_dash(dash.as_ref());
            g.begin_path();
            g.move_to(sx, sy);
            g.line_to(ex, ey);
            g.stroke();
            g.begin_path();
            g.arc(sx, sy, 3.0, 0.0, std::f64::consts::TAU).ok();
            g.stroke();
            g.begin_path();
            g.arc(ex, ey, 5.0, 0.0, std::f64::consts::TAU).ok();
            g.stroke();
            g.restore();
        }
        DragKind::Lasso => {
            if drag.lasso.len() > 1 {
                g.save();
                g.set_stroke_style_str("rgba(255,255,255,0.9)");
                g.set_line_width(1.0);
                g.begin_path();
                let mut first = true;
                for (x, y) in &drag.lasso {
                    let px = ox + *x as f64 * cw + cw / 2.0;
                    let py = oy + *y as f64 * ch + ch / 2.0;
                    if first {
                        g.move_to(px, py);
                        first = false;
                    } else {
                        g.line_to(px, py);
                    }
                }
                g.stroke();
                g.restore();
            }
        }
        DragKind::Pencil | DragKind::Eraser => {
            let size = ed.opts.brush.max(1) as f64;
            let x = ox + drag.last.0 as f64 * cw - (size - 1.0) / 2.0 * cw;
            let y = oy + drag.last.1 as f64 * ch - (size - 1.0) / 2.0 * ch;
            g.set_stroke_style_str("rgba(255,255,255,0.6)");
            g.set_line_width(1.0);
            g.stroke_rect(x + 0.5, y + 0.5, cw * size - 1.0, ch * size - 1.0);
        }
        _ => {}
    }
}

fn draw_rulers(g: &CanvasRenderingContext2d, ed: &Editor, w: f64, h: f64) {
    let size = 20.0;
    g.set_fill_style_str(RULER);
    g.fill_rect(0.0, 0.0, w, size);
    g.fill_rect(0.0, 0.0, size, h);
    g.set_stroke_style_str(RULER_LINE);
    g.set_line_width(1.0);
    g.begin_path();
    g.move_to(0.0, size + 0.5);
    g.line_to(w, size + 0.5);
    g.move_to(size + 0.5, 0.0);
    g.line_to(size + 0.5, h);
    g.stroke();

    let zoom = ed.view.zoom as f64;
    let cw = BASE_CW as f64 * zoom;
    let ch = BASE_CH as f64 * zoom;
    let ox = ed.view.pan_x as f64;
    let oy = ed.view.pan_y as f64;
    g.set_font("9px 'Segoe UI', system-ui, sans-serif");
    g.set_text_align("left");
    g.set_text_baseline("top");

    let step = if cw >= 18.0 {
        1
    } else if cw >= 8.0 {
        2
    } else if cw >= 3.0 {
        5
    } else {
        10
    };
    let x_start = (((size - ox) / cw).floor() as isize).max(0) as usize;
    let x_end = (((w - ox) / cw).ceil() as usize).min(ed.doc.width);
    g.set_stroke_style_str(RULER_LINE);
    for x in x_start..=x_end {
        let px = ox + x as f64 * cw;
        if px < size {
            continue;
        }
        let major = x % (step * 5) == 0;
        let mid = x % step == 0;
        if !mid {
            continue;
        }
        let len = if major { 9.0 } else { 4.0 };
        g.begin_path();
        g.move_to(px.floor() + 0.5, size - len);
        g.line_to(px.floor() + 0.5, size);
        g.stroke();
        if major {
            g.set_fill_style_str(RULER_TEXT);
            let _ = g.fill_text(&x.to_string(), px + 2.0, 3.0);
        }
    }
    let y_start = (((size - oy) / ch).floor() as isize).max(0) as usize;
    let y_end = (((h - oy) / ch).ceil() as usize).min(ed.doc.height);
    for y in y_start..=y_end {
        let py = oy + y as f64 * ch;
        if py < size {
            continue;
        }
        let major = y % (step * 5) == 0;
        let mid = y % step == 0;
        if !mid {
            continue;
        }
        let len = if major { 9.0 } else { 4.0 };
        g.begin_path();
        g.move_to(size - len, py.floor() + 0.5);
        g.line_to(size, py.floor() + 0.5);
        g.stroke();
        if major {
            g.set_fill_style_str(RULER_TEXT);
            let _ = g.fill_text(&y.to_string(), 2.0, py + 1.0);
        }
    }

    // Marca de la posición del cursor.
    if let Some((hx, hy)) = ed.hover {
        g.set_fill_style_str(ACCENT);
        let px = ox + hx as f64 * cw;
        let py = oy + hy as f64 * ch;
        g.fill_rect(px, 0.0, 1.0, size);
        g.fill_rect(0.0, py, size, 1.0);
    }
    g.set_fill_style_str(RULER);
    g.fill_rect(0.0, 0.0, size, size);
    g.set_stroke_style_str(RULER_LINE);
    g.stroke_rect(0.5, 0.5, size, size);
}

fn rgba(c: [u8; 3], a: f64) -> String {
    format!("rgba({},{},{},{})", c[0], c[1], c[2], a.clamp(0.0, 1.0))
}

// ---------------------------------------------------------------------------
// Previsualización de importación y miniaturas
// ---------------------------------------------------------------------------

pub fn draw_import_preview(canvas: &HtmlCanvasElement, ed: &Editor) {
    let Some(g) = ctx2d(canvas) else { return };
    let dpr = web_sys::window()
        .map(|w| w.device_pixel_ratio())
        .unwrap_or(1.0);
    let cw_px = canvas.client_width().max(10) as f64;
    let ch_px = canvas.client_height().max(10) as f64;
    let pw = (cw_px * dpr) as u32;
    let ph = (ch_px * dpr) as u32;
    if canvas.width() != pw || canvas.height() != ph {
        canvas.set_width(pw);
        canvas.set_height(ph);
    }
    let _ = g.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
    g.set_fill_style_str("#0d0d0d");
    g.fill_rect(0.0, 0.0, cw_px, ch_px);

    let source = match &ed.source {
        Some(s) => s,
        None => return,
    };
    let glyphs = GlyphSet::build(&crate::engine::charset_chars(&ed.import));
    let converted = engine::convert_image(&source.data, &ed.import, &glyphs, ed.doc.aspect);
    if converted.cells.is_empty() {
        return;
    }
    let cols = converted.cols as f64;
    let rows = converted.rows as f64;
    let margin = 16.0;
    let cell_w = ((cw_px - margin * 2.0) / cols)
        .min((ch_px - margin * 2.0) / rows)
        .max(0.5);
    let cell_h = cell_w * 1.5;
    let total_w = cols * cell_w;
    let total_h = rows * cell_h;
    let ox = (cw_px - total_w) / 2.0;
    let oy = (ch_px - total_h) / 2.0;
    g.set_fill_style_str("#050505");
    g.fill_rect(ox - 8.0, oy - 8.0, total_w + 16.0, total_h + 16.0);

    let font = (cell_h * 0.98).max(1.0);
    g.set_font(&format!("{font}px 'JetBrains Mono', monospace"));
    g.set_text_align("center");
    g.set_text_baseline("middle");
    let show_text = font >= 2.0;
    for y in 0..converted.rows {
        for x in 0..converted.cols {
            let cell = converted.cells[y * converted.cols + x];
            if cell.a == 0 || cell.ch == ' ' {
                continue;
            }
            let px = ox + x as f64 * cell_w;
            let py = oy + y as f64 * cell_h;
            if cell.ba > 0 {
                g.set_fill_style_str(&rgba(cell.bg, cell.ba as f64 / 255.0));
                g.fill_rect(px, py, cell_w + 0.3, cell_h + 0.3);
            }
            if show_text {
                g.set_fill_style_str(&rgba(cell.fg, 1.0));
                let _ = g.fill_text(&cell.ch.to_string(), px + cell_w / 2.0, py + cell_h / 2.0);
            }
        }
    }
    g.set_stroke_style_str("rgba(255,255,255,0.16)");
    g.stroke_rect(ox - 8.5, oy - 8.5, total_w + 17.0, total_h + 17.0);
    g.set_font("10px 'Segoe UI', sans-serif");
    g.set_fill_style_str("#777");
    let _ = g.fill_text(
        &format!("{} × {} celdas", converted.cols, converted.rows),
        ox,
        ch_px - 6.0,
    );
}

pub fn draw_layer_thumb(canvas: &HtmlCanvasElement, ed: &Editor, index: usize) {
    let Some(g) = ctx2d(canvas) else { return };
    let w = canvas.client_width().max(24) as f64;
    let h = canvas.client_height().max(18) as f64;
    let dpr = web_sys::window()
        .map(|w| w.device_pixel_ratio())
        .unwrap_or(1.0);
    let pw = (w * dpr) as u32;
    let ph = (h * dpr) as u32;
    if canvas.width() != pw || canvas.height() != ph {
        canvas.set_width(pw);
        canvas.set_height(ph);
    }
    let _ = g.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
    g.set_fill_style_str("#101010");
    g.fill_rect(0.0, 0.0, w, h);
    let Some(layer) = ed.doc.layers.get(index) else {
        return;
    };
    let sx = w / ed.doc.width as f64;
    let sy = h / ed.doc.height as f64;
    let s = sx.min(sy);
    let ox = (w - s * ed.doc.width as f64) / 2.0;
    let oy = (h - s * ed.doc.height as f64) / 2.0;
    for y in 0..ed.doc.height {
        for x in 0..ed.doc.width {
            let c = layer.at(x, y, ed.doc.width);
            if c.a == 0 && c.ba == 0 {
                continue;
            }
            let px = ox + x as f64 * s;
            let py = oy + y as f64 * s;
            if c.ba > 0 {
                g.set_fill_style_str(&rgba(c.bg, c.ba as f64 / 255.0));
                g.fill_rect(px, py, s + 0.4, s + 0.4);
            }
            if c.a > 0 {
                g.set_fill_style_str(&rgba(c.fg, c.a as f64 / 255.0));
                g.fill_rect(px, py, s + 0.4, s + 0.4);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Exportación
// ---------------------------------------------------------------------------

pub fn render_doc_canvas(doc: &Doc, scale: u32, transparent: bool) -> Option<HtmlCanvasElement> {
    let scale = scale.max(1);
    let cell_w = GW as u32 * scale;
    let cell_h = GH as u32 * scale;
    let width = doc.width as u32 * cell_w;
    let height = doc.height as u32 * cell_h;
    let canvas = new_canvas(width, height)?;
    let g = ctx2d(&canvas)?;
    if !transparent {
        g.set_fill_style_str(&engine::hex(doc.bg));
        g.fill_rect(0.0, 0.0, width as f64, height as f64);
    }
    let font = (cell_h as f64 * 0.98).max(1.0);
    g.set_font(&format!(
        "{font}px 'JetBrains Mono', 'Cascadia Mono', Consolas, monospace"
    ));
    g.set_text_align("center");
    g.set_text_baseline("middle");

    let Some(off) = exp_scratch(width, height) else {
        return Some(canvas);
    };
    let Some(og) = ctx2d(&off) else {
        return Some(canvas);
    };

    for layer in &doc.layers {
        if !layer.visible || layer.opacity <= 0.01 {
            continue;
        }
        og.clear_rect(0.0, 0.0, width as f64, height as f64);
        og.set_font(&format!(
            "{font}px 'JetBrains Mono', 'Cascadia Mono', Consolas, monospace"
        ));
        og.set_text_align("center");
        og.set_text_baseline("middle");
        for y in 0..doc.height {
            for x in 0..doc.width {
                let c = layer.at(x, y, doc.width);
                if c.a == 0 && c.ba == 0 {
                    continue;
                }
                let px = x as f64 * cell_w as f64;
                let py = y as f64 * cell_h as f64;
                if c.ba > 0 {
                    og.set_fill_style_str(&rgba(c.bg, c.ba as f64 / 255.0));
                    og.fill_rect(px, py, cell_w as f64 + 0.4, cell_h as f64 + 0.4);
                }
                if c.a > 0 && c.ch != ' ' {
                    og.set_fill_style_str(&rgba(c.fg, c.a as f64 / 255.0));
                    let _ = og.fill_text(
                        &c.ch.to_string(),
                        px + cell_w as f64 / 2.0,
                        py + cell_h as f64 / 2.0,
                    );
                }
            }
        }
        g.save();
        g.set_global_alpha(layer.opacity as f64);
        g.set_global_composite_operation(layer.blend.canvas_op())
            .ok();
        g.draw_image_with_html_canvas_element(&off, 0.0, 0.0).ok();
        g.restore();
    }
    Some(canvas)
}
