//! Entrada/salida: cargar imágenes y proyectos, y exportar en varios formatos.

use std::cell::RefCell;
use std::rc::Rc;

use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{
    Blob, BlobPropertyBag, CanvasRenderingContext2d, File, FileReader, HtmlCanvasElement,
    HtmlImageElement, ImageData,
};

use crate::editor::Editor;
use crate::engine::{self, ImportSettings};
use crate::model::{Cell, Doc};

pub const APP_ID: &str = "infernal-ascii-studio";

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = invoke, catch)]
    async fn tauri_invoke(command: &str, args: JsValue) -> Result<JsValue, JsValue>;
}

fn tauri_available() -> bool {
    web_sys::window()
        .and_then(|w| {
            let win: &JsValue = w.as_ref();
            js_sys::Reflect::get(win, &JsValue::from_str("__TAURI__")).ok()
        })
        .map(|v| !v.is_undefined() && !v.is_null())
        .unwrap_or(false)
}

#[derive(Serialize, Deserialize)]
pub struct ProjectFile {
    pub app: String,
    pub version: u32,
    pub doc: Doc,
    pub import: ImportSettings,
    pub charset: usize,
}

fn document() -> Option<web_sys::Document> {
    web_sys::window()?.document()
}

pub fn download_bytes(name: &str, mime: &str, bytes: &[u8]) {
    if tauri_available() {
        use base64::Engine;
        let name = name.to_string();
        let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
        wasm_bindgen_futures::spawn_local(async move {
            let args = js_sys::Object::new();
            let _ =
                js_sys::Reflect::set(&args, &JsValue::from_str("name"), &JsValue::from_str(&name));
            let _ = js_sys::Reflect::set(
                &args,
                &JsValue::from_str("data"),
                &JsValue::from_str(&encoded),
            );
            match tauri_invoke("save_export", args.into()).await {
                Ok(path) => {
                    if let Some(path) = path.as_string() {
                        web_sys::console::log_1(&JsValue::from_str(&format!("Guardado en {path}")));
                    }
                }
                Err(e) => web_sys::console::error_1(&e),
            }
        });
        return;
    }
    let Some(doc) = document() else { return };
    let arr = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::new();
    parts.push(&arr);
    let opts = BlobPropertyBag::new();
    opts.set_type(mime);
    let Ok(blob) = Blob::new_with_u8_array_sequence_and_options(parts.as_ref(), &opts) else {
        return;
    };
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else {
        return;
    };
    let Ok(a) = doc.create_element("a") else {
        return;
    };
    let a: web_sys::HtmlAnchorElement = a.unchecked_into();
    a.set_href(&url);
    a.set_download(name);
    a.style().set_property("display", "none").ok();
    if let Some(body) = doc.body() {
        body.append_child(&a).ok();
    }
    a.click();
    a.remove();
    let _ = web_sys::Url::revoke_object_url(&url);
}

pub fn download_text(name: &str, mime: &str, text: &str) {
    download_bytes(name, mime, text.as_bytes());
}

pub fn load_image(
    file: File,
    cb: impl FnOnce(Result<(ImageData, u32, u32, String), String>) + 'static,
) {
    let name = file.name();
    let Some(doc) = document() else {
        cb(Err("Sin documento".into()));
        return;
    };
    let blob: &Blob = file.unchecked_ref();
    let Ok(url) = web_sys::Url::create_object_url_with_blob(blob) else {
        cb(Err("No se pudo leer el archivo".into()));
        return;
    };
    let Ok(img) = HtmlImageElement::new() else {
        cb(Err("No se pudo crear la imagen".into()));
        return;
    };
    img.set_cross_origin(Some("anonymous"));
    let img2 = img.clone();
    let url2 = url.clone();
    let cb = Rc::new(RefCell::new(Some(cb)));
    let cb2 = cb.clone();
    let onload = Closure::once(move || {
        let nw = img2.natural_width();
        let nh = img2.natural_height();
        if nw == 0 || nh == 0 {
            if let Some(cb) = cb2.borrow_mut().take() {
                cb(Err("La imagen está vacía".into()));
            }
            let _ = web_sys::Url::revoke_object_url(&url2);
            return;
        }
        // Limitamos el lado mayor para mantener el editor fluido.
        let max_side = 2600.0f64;
        let scale = (max_side / nw.max(nh) as f64).min(1.0);
        let dw = ((nw as f64 * scale).round() as u32).max(1);
        let dh = ((nh as f64 * scale).round() as u32).max(1);
        let Ok(canvas) = doc.create_element("canvas") else {
            if let Some(cb) = cb2.borrow_mut().take() {
                cb(Err("No se pudo preparar el lienzo".into()));
            }
            return;
        };
        let canvas: HtmlCanvasElement = canvas.unchecked_into();
        canvas.set_width(dw);
        canvas.set_height(dh);
        let Ok(Some(ctx_obj)) = canvas.get_context("2d") else {
            if let Some(cb) = cb2.borrow_mut().take() {
                cb(Err("No hay contexto 2D".into()));
            }
            return;
        };
        let Ok(ctx) = ctx_obj.dyn_into::<CanvasRenderingContext2d>() else {
            if let Some(cb) = cb2.borrow_mut().take() {
                cb(Err("No hay contexto 2D".into()));
            }
            return;
        };
        ctx.draw_image_with_html_image_element_and_dw_and_dh(&img2, 0.0, 0.0, dw as f64, dh as f64)
            .ok();
        let data = ctx.get_image_data(0.0, 0.0, dw as f64, dh as f64).ok();
        let _ = web_sys::Url::revoke_object_url(&url2);
        if let Some(cb) = cb2.borrow_mut().take() {
            match data {
                Some(data) => cb(Ok((data, dw, dh, name))),
                None => cb(Err("No se pudieron leer los píxeles".into())),
            }
        }
    });
    img.set_onload(Some(onload.as_ref().unchecked_ref()));
    onload.forget();
    let img3 = img.clone();
    let err = Closure::once(move || {
        img3.remove();
    });
    img.set_onerror(Some(err.as_ref().unchecked_ref()));
    err.forget();
    img.set_src(&url);
}

pub fn read_project(file: File, cb: impl FnOnce(Result<ProjectFile, String>) + 'static) {
    let Ok(reader) = FileReader::new() else {
        cb(Err("No se pudo leer el proyecto".into()));
        return;
    };
    let reader2 = reader.clone();
    let cb = Rc::new(RefCell::new(Some(cb)));
    let cb2 = cb.clone();
    let onload = Closure::once(move || {
        let text = reader2
            .result()
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_default();
        let parsed = serde_json::from_str::<ProjectFile>(&text)
            .map_err(|e| format!("Proyecto inválido: {e}"));
        if let Some(cb) = cb2.borrow_mut().take() {
            cb(parsed);
        }
    });
    reader.set_onload(Some(onload.as_ref().unchecked_ref()));
    onload.forget();
    let _ = reader.read_as_text(&file);
}

pub fn project_json(ed: &Editor) -> Result<String, String> {
    let project = ProjectFile {
        app: APP_ID.into(),
        version: 1,
        doc: ed.doc.clone(),
        import: ed.import.clone(),
        charset: ed.import.charset,
    };
    serde_json::to_string(&project).map_err(|e| e.to_string())
}

pub fn save_project(ed: &Editor) {
    match project_json(ed) {
        Ok(text) => {
            let name = format!("{}.ascs.json", safe_name(&ed.doc.name));
            download_text(&name, "application/json", &text);
        }
        Err(e) => {
            web_sys::console::error_1(&JsValue::from_str(&e));
        }
    }
}

pub fn safe_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "ascii-studio".into()
    } else {
        trimmed.to_string()
    }
}

pub fn composite_cell(doc: &Doc, x: usize, y: usize) -> Cell {
    doc.composite(x, y).unwrap_or_default()
}

pub fn export_txt(ed: &Editor) {
    let doc = &ed.doc;
    let mut out = String::new();
    for y in 0..doc.height {
        for x in 0..doc.width {
            let cell = composite_cell(doc, x, y);
            if cell.a == 0 {
                out.push(' ');
            } else {
                out.push(cell.ch);
            }
        }
        out.push('\n');
    }
    download_text(&format!("{}.txt", safe_name(&doc.name)), "text/plain", &out);
}

pub fn export_ansi(ed: &Editor) {
    let doc = &ed.doc;
    let mut out = String::new();
    for y in 0..doc.height {
        let mut last: Option<[u8; 3]> = None;
        for x in 0..doc.width {
            let cell = composite_cell(doc, x, y);
            if cell.a == 0 {
                out.push(' ');
                continue;
            }
            if last != Some(cell.fg) {
                out.push_str(&format!(
                    "\x1b[38;2;{};{};{}m",
                    cell.fg[0], cell.fg[1], cell.fg[2]
                ));
                last = Some(cell.fg);
            }
            out.push(cell.ch);
        }
        out.push_str("\x1b[0m\n");
    }
    download_text(&format!("{}.ans", safe_name(&doc.name)), "text/plain", &out);
}

pub fn export_html(ed: &Editor) {
    let doc = &ed.doc;
    let mut body = String::new();
    for y in 0..doc.height {
        let mut run_color: Option<[u8; 3]> = None;
        for x in 0..doc.width {
            let cell = composite_cell(doc, x, y);
            let visible = cell.a > 0 && cell.ch != ' ';
            let color = cell.fg;
            if visible && run_color != Some(color) {
                if run_color.is_some() {
                    body.push_str("</span>");
                }
                body.push_str(&format!(
                    "<span style=\"color:#{:02x}{:02x}{:02x}\">",
                    color[0], color[1], color[2]
                ));
                run_color = Some(color);
            } else if !visible && run_color.is_some() {
                body.push_str("</span>");
                run_color = None;
            }
            if !visible {
                body.push(' ');
            } else {
                match cell.ch {
                    '<' => body.push_str("&lt;"),
                    '>' => body.push_str("&gt;"),
                    '&' => body.push_str("&amp;"),
                    _ => body.push(cell.ch),
                }
            }
        }
        if run_color.is_some() {
            body.push_str("</span>");
        }
        body.push('\n');
    }
    let html = format!(
        "<!doctype html>\n<html><head><meta charset=\"utf-8\"><title>{title}</title>\n<style>\nbody{{margin:0;background:#0b0b0b;display:flex;justify-content:center;padding:24px}}\npre{{font:12px/1.2 \"JetBrains Mono\",Consolas,monospace;color:#fff;margin:0}}\n</style></head><body><pre>{body}</pre></body></html>\n",
        title = escape_html(&doc.name)
    );
    download_text(
        &format!("{}.html", safe_name(&doc.name)),
        "text/html",
        &html,
    );
}

pub fn export_svg(ed: &Editor) {
    let doc = &ed.doc;
    let cw = 8usize;
    let ch = 12usize;
    let w = doc.width * cw;
    let h = doc.height * ch;
    let mut body = String::new();
    body.push_str(&format!(
        "<rect width=\"{w}\" height=\"{h}\" fill=\"#{:02x}{:02x}{:02x}\"/>\n",
        doc.bg[0], doc.bg[1], doc.bg[2]
    ));
    body.push_str("<g font-family=\"JetBrains Mono, Consolas, monospace\" font-size=\"11\" dominant-baseline=\"middle\">\n");
    for y in 0..doc.height {
        let mut runs: Vec<(String, [u8; 3], usize)> = Vec::new();
        for x in 0..doc.width {
            let cell = composite_cell(doc, x, y);
            if cell.a == 0 || cell.ch == ' ' {
                runs.push((" ".into(), [255, 255, 255], x));
            } else {
                runs.push((escape_xml(cell.ch), cell.fg, x));
            }
        }
        // Agrupa celdas contiguas del mismo color en un solo <tspan>.
        let mut i = 0;
        while i < runs.len() {
            let color = runs[i].1;
            let mut text = String::new();
            let start = runs[i].2;
            while i < runs.len() && runs[i].1 == color {
                text.push_str(&runs[i].0);
                i += 1;
            }
            if text.trim().is_empty() {
                continue;
            }
            body.push_str(&format!(
                "<tspan x=\"{}\" y=\"{}\" fill=\"#{:02x}{:02x}{:02x}\">{}</tspan>\n",
                start * cw,
                y * ch + ch / 2 + 1,
                color[0],
                color[1],
                color[2],
                text
            ));
        }
    }
    body.push_str("</g>\n");
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">\n{body}</svg>\n"
    );
    download_text(
        &format!("{}.svg", safe_name(&doc.name)),
        "image/svg+xml",
        &svg,
    );
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn escape_xml(c: char) -> String {
    match c {
        '&' => "&amp;".into(),
        '<' => "&lt;".into(),
        '>' => "&gt;".into(),
        '"' => "&quot;".into(),
        '\'' => "&apos;".into(),
        _ => c.to_string(),
    }
}

pub fn export_png(
    ed: &Editor,
    scale: u32,
    transparent: bool,
    cb: impl FnOnce(Result<(), String>) + 'static,
) {
    let Some(canvas) = crate::render::render_doc_canvas(&ed.doc, scale, transparent) else {
        cb(Err("No se pudo dibujar el documento".into()));
        return;
    };
    let name = format!("{}.png", safe_name(&ed.doc.name));
    canvas_to_png(canvas, move |bytes| {
        download_bytes(&name, "image/png", &bytes);
        cb(Ok(()));
    });
}

fn canvas_to_png(canvas: HtmlCanvasElement, cb: impl FnOnce(Vec<u8>) + 'static) {
    let cb = Rc::new(RefCell::new(Some(cb)));
    let cb2 = cb.clone();
    let closure = Closure::once(move |blob: Option<Blob>| {
        let Some(blob) = blob else { return };
        let fut = wasm_bindgen_futures::JsFuture::from(blob.array_buffer());
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(buf) = fut.await {
                let arr = js_sys::Uint8Array::new(&buf);
                let mut bytes = vec![0u8; arr.length() as usize];
                arr.copy_to(&mut bytes);
                if let Some(cb) = cb2.borrow_mut().take() {
                    cb(bytes);
                }
            }
        });
    });
    canvas.to_blob(closure.as_ref().unchecked_ref()).ok();
    closure.forget();
}

pub fn copy_ascii(ed: &Editor) {
    let doc = &ed.doc;
    let mut out = String::new();
    for y in 0..doc.height {
        for x in 0..doc.width {
            let cell = composite_cell(doc, x, y);
            out.push(if cell.a == 0 { ' ' } else { cell.ch });
        }
        out.push('\n');
    }
    if let Some(win) = web_sys::window() {
        let clip = win.navigator().clipboard();
        wasm_bindgen_futures::spawn_local(async move {
            let _ = wasm_bindgen_futures::JsFuture::from(clip.write_text(&out)).await;
        });
    }
}

pub fn import_settings_json(settings: &ImportSettings) -> String {
    serde_json::to_string_pretty(settings).unwrap_or_default()
}

pub fn color_hex(c: [u8; 3]) -> String {
    engine::hex(c)
}
