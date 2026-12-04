//! Estado central del editor. Vive detrás de `Rc<RefCell<...>>` y la UI se
//! suscribe a un contador de versión para repintarse.

use std::cell::RefCell;
use std::rc::Rc;

use leptos::*;
use wasm_bindgen::JsCast;
use web_sys::ImageData;

use crate::engine::{
    self, charset_chars, convert_image, ConvertMode, Dither, GlyphSet, ImportSettings, CHARSETS,
    PALETTES,
};
use crate::model::{Blend, Cell, Doc, History, Rgb, Selection, BLACK, WHITE};
use crate::tools::{Tool, ToolOptions};

pub const BASE_CW: f32 = 8.0;
pub const BASE_CH: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelTab {
    Layers,
    Adjust,
    History,
    Export,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectMode {
    Replace,
    Add,
    Subtract,
    Intersect,
}

impl SelectMode {
    pub fn label(self) -> &'static str {
        match self {
            SelectMode::Replace => "Reemplazar",
            SelectMode::Add => "Añadir",
            SelectMode::Subtract => "Restar",
            SelectMode::Intersect => "Intersecar",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modal {
    None,
    Import,
    NewDoc,
    CanvasSize,
    About,
    Shortcuts,
    ConfirmNew,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DragKind {
    Pan,
    Pencil,
    Eraser,
    Shape,
    SelectRect,
    Lasso,
    Move,
    Gradient,
    Eyedropper,
}

pub struct Drag {
    pub kind: DragKind,
    pub start: (i32, i32),
    pub last: (i32, i32),
    pub start_pan: (f32, f32),
    pub start_screen: (f32, f32),
    pub lasso: Vec<(i32, i32)>,
    pub layer_snapshot: Option<Vec<Cell>>,
    pub recorded: bool,
    pub shift: bool,
    pub base_mask: Option<Vec<u8>>,
}

pub struct SourceImage {
    pub data: ImageData,
    pub name: String,
}

pub struct Clipboard {
    pub cells: Vec<Cell>,
    pub width: usize,
    pub height: usize,
    pub x: usize,
    pub y: usize,
}

#[derive(Clone)]
pub struct ViewState {
    pub zoom: f32,
    pub pan_x: f32,
    pub pan_y: f32,
    pub show_grid: bool,
    pub show_rulers: bool,
    pub show_ants: bool,
    pub checker: bool,
    pub show_border: bool,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            show_grid: false,
            show_rulers: true,
            show_ants: true,
            checker: false,
            show_border: true,
        }
    }
}

pub struct Editor {
    pub doc: Doc,
    pub selection: Selection,
    pub history: History,
    pub tool: Tool,
    pub opts: ToolOptions,
    pub view: ViewState,
    pub glyphs: GlyphSet,
    pub chars: Vec<char>,
    pub import: ImportSettings,
    pub source: Option<SourceImage>,
    pub clipboard: Option<Clipboard>,
    pub drag: Option<Drag>,
    pub hover: Option<(usize, usize)>,
    pub status: String,
    pub modal: Modal,
    pub panel: PanelTab,
    pub ant: u32,
    pub pending_import_new: bool,
    pub show_welcome: bool,
    pub autosaved: bool,
    pub panning_space: bool,
    pub export_scale: u32,
    pub export_transparent: bool,
}

impl Editor {
    pub fn new() -> Self {
        let chars = CHARSETS[0].chars();
        let glyphs = GlyphSet::build(&chars);
        let mut ed = Self {
            doc: Doc::new(120, 70),
            selection: Selection::new(120, 70),
            history: History::new(),
            tool: Tool::Pencil,
            opts: ToolOptions::default(),
            view: ViewState::default(),
            glyphs,
            chars,
            import: ImportSettings::default(),
            source: None,
            clipboard: None,
            drag: None,
            hover: None,
            status: "Listo. Arrastra una imagen o usa Archivo → Abrir imagen.".into(),
            modal: Modal::None,
            panel: PanelTab::Layers,
            ant: 0,
            pending_import_new: true,
            show_welcome: true,
            autosaved: false,
            panning_space: false,
            export_scale: 2,
            export_transparent: false,
        };
        ed.seed_welcome();
        ed
    }

    pub fn seed_welcome(&mut self) {
        let w = self.doc.width;
        let h = self.doc.height;
        let palette = &PALETTES[0];
        let chars = self.chars.clone();
        if let Some(layer) = self.doc.active_layer_mut() {
            for y in 0..h {
                for x in 0..w {
                    let fx = x as f32 / w as f32;
                    let fy = y as f32 / h as f32;
                    let v = (fx * 5.2).sin() * (fy * 4.1).cos()
                        + ((fx - 0.5).powi(2) + (fy - 0.5).powi(2)).sqrt() * -2.6
                        + 0.8;
                    let tone = ((v + 1.0) / 2.0).clamp(0.0, 1.0);
                    let idx =
                        ((tone * (chars.len() - 1) as f32).round() as usize).min(chars.len() - 1);
                    let fg = engine::lerp_color(palette.colors[3], palette.colors[1], tone);
                    layer.set(
                        x,
                        y,
                        w,
                        Cell {
                            ch: chars[idx],
                            fg,
                            bg: BLACK,
                            a: 255,
                            ba: 0,
                        },
                    );
                }
            }
        }
    }

    pub fn record(&mut self, label: &str) {
        self.history.record(label, &self.doc, &self.selection);
    }

    pub fn undo(&mut self) -> bool {
        if let Some(label) = self.history.undo(&mut self.doc, &mut self.selection) {
            self.status = format!("Deshecho: {label}");
            true
        } else {
            self.status = "No hay nada que deshacer".into();
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(label) = self.history.redo(&mut self.doc, &mut self.selection) {
            self.status = format!("Rehecho: {label}");
            true
        } else {
            self.status = "No hay nada que rehacer".into();
            false
        }
    }

    pub fn rebuild_glyphs(&mut self) {
        self.chars = charset_chars(&self.import);
        self.glyphs = GlyphSet::build(&self.chars);
        if self.opts.ch == ' ' || !self.chars.contains(&self.opts.ch) {
            self.opts.ch = self.chars.last().copied().unwrap_or('#');
        }
    }

    pub fn set_charset(&mut self, index: usize) {
        self.import.charset = index;
        self.rebuild_glyphs();
    }

    pub fn fit_view(&mut self, canvas_w: f32, canvas_h: f32) {
        if canvas_w < 20.0 || canvas_h < 20.0 {
            return;
        }
        let doc_w = self.doc.width as f32 * BASE_CW;
        let doc_h = self.doc.height as f32 * BASE_CH;
        let margin = 72.0;
        let zoom = ((canvas_w - margin) / doc_w).min((canvas_h - margin) / doc_h);
        self.view.zoom = zoom.clamp(0.05, 32.0);
        self.center_view(canvas_w, canvas_h);
    }

    pub fn center_view(&mut self, canvas_w: f32, canvas_h: f32) {
        let doc_w = self.doc.width as f32 * BASE_CW * self.view.zoom;
        let doc_h = self.doc.height as f32 * BASE_CH * self.view.zoom;
        self.view.pan_x = (canvas_w - doc_w) / 2.0;
        self.view.pan_y = (canvas_h - doc_h) / 2.0;
    }

    pub fn zoom_at(&mut self, factor: f32, sx: f32, sy: f32) {
        let old = self.view.zoom;
        let new = (old * factor).clamp(0.05, 40.0);
        if (new - old).abs() < f32::EPSILON {
            return;
        }
        let wx = (sx - self.view.pan_x) / old;
        let wy = (sy - self.view.pan_y) / old;
        self.view.zoom = new;
        self.view.pan_x = sx - wx * new;
        self.view.pan_y = sy - wy * new;
    }

    pub fn screen_to_cell(&self, sx: f32, sy: f32) -> (i32, i32) {
        let cw = BASE_CW * self.view.zoom;
        let ch = BASE_CH * self.view.zoom;
        let x = ((sx - self.view.pan_x) / cw).floor() as i32;
        let y = ((sy - self.view.pan_y) / ch).floor() as i32;
        (x, y)
    }

    pub fn cell_to_screen(&self, x: usize, y: usize) -> (f32, f32) {
        (
            self.view.pan_x + x as f32 * BASE_CW * self.view.zoom,
            self.view.pan_y + y as f32 * BASE_CH * self.view.zoom,
        )
    }

    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as usize) < self.doc.width && (y as usize) < self.doc.height
    }

    pub fn commit_mask(&mut self, incoming: Vec<u8>, mode: SelectMode) {
        let w = self.doc.width;
        let h = self.doc.height;
        if self.selection.mask.len() != w * h {
            self.selection.reset(w, h);
        }
        match mode {
            SelectMode::Replace => self.selection.mask = incoming,
            SelectMode::Add => {
                for (a, b) in self.selection.mask.iter_mut().zip(incoming.iter()) {
                    *a = (*a).max(*b);
                }
            }
            SelectMode::Subtract => {
                for (a, b) in self.selection.mask.iter_mut().zip(incoming.iter()) {
                    if *b > 0 {
                        *a = 0;
                    }
                }
            }
            SelectMode::Intersect => {
                for (a, b) in self.selection.mask.iter_mut().zip(incoming.iter()) {
                    *a = (*a).min(*b);
                }
            }
        }
        self.selection.active = self.selection.mask.iter().any(|v| *v > 0);
        let n = self.selection.mask.iter().filter(|v| **v > 0).count();
        self.status = format!("Selección: {n} celdas");
    }

    pub fn select_all(&mut self) {
        self.selection.select_all();
        self.status = "Todo seleccionado".into();
    }

    pub fn deselect(&mut self) {
        self.selection.clear();
        self.status = "Selección eliminada".into();
    }

    pub fn set_source(&mut self, data: ImageData, name: String) {
        self.source = Some(SourceImage { data, name });
        self.import.mode = ConvertMode::Shape;
        self.modal = Modal::Import;
        self.pending_import_new = self.doc.layers.len() == 1
            && self
                .doc
                .active_layer()
                .map(|l| l.cells.iter().all(|c| c.a == 0))
                .unwrap_or(false);
    }

    pub fn import_source(&mut self, as_new: bool) -> Result<(), String> {
        let source = self.source.as_ref().ok_or("No hay imagen cargada")?;
        let glyphs = GlyphSet::build(&charset_chars(&self.import));
        let converted = convert_image(&source.data, &self.import, &glyphs, self.doc.aspect);
        if converted.cells.is_empty() {
            return Err("La imagen no tiene tamaño".into());
        }
        self.glyphs = glyphs;
        self.chars = self.glyphs.chars.clone();
        let base_name = source
            .name
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or("imagen")
            .split('.')
            .next()
            .unwrap_or("imagen")
            .to_string();

        if as_new {
            self.record("Importar imagen");
            let mut doc = Doc::new(converted.cols, converted.rows);
            doc.name = base_name.clone();
            doc.bg = self.import.bg;
            if let Some(layer) = doc.active_layer_mut() {
                layer.name = "Imagen".into();
                layer.cells = converted.cells;
            }
            self.doc = doc;
            self.selection.reset(self.doc.width, self.doc.height);
        } else {
            self.record("Colocar imagen");
            if self.doc.width != converted.cols || self.doc.height != converted.rows {
                self.doc.resize(converted.cols, converted.rows);
                self.selection.reset(self.doc.width, self.doc.height);
            }
            let index = self.doc.add_layer("Imagen");
            if let Some(layer) = self.doc.layers.get_mut(index) {
                layer.cells = converted.cells;
            }
        }
        self.modal = Modal::None;
        self.show_welcome = false;
        self.status = if converted.removed > 0 {
            format!(
                "Importado {}x{} celdas · fondo eliminado en {} celdas",
                converted.cols, converted.rows, converted.removed
            )
        } else {
            format!("Importado {}x{} celdas", converted.cols, converted.rows)
        };
        Ok(())
    }

    pub fn reconvert(&mut self) -> Result<(), String> {
        self.import_source(false)
    }

    pub fn delete_selection(&mut self) {
        if !self.selection.active {
            self.status = "No hay selección".into();
            return;
        }
        self.record("Borrar selección");
        let w = self.doc.width;
        let h = self.doc.height;
        let mask = self.selection.mask.clone();
        if let Some(layer) = self.doc.active_layer_mut() {
            if layer.locked {
                self.status = "La capa está bloqueada".into();
                return;
            }
            for y in 0..h {
                for x in 0..w {
                    if mask[y * w + x] > 0 {
                        layer.cells[y * w + x].clear();
                    }
                }
            }
        }
        self.status = "Selección borrada".into();
    }

    pub fn copy_selection(&mut self, cut: bool) {
        if !self.selection.active {
            self.status = "No hay selección".into();
            return;
        }
        let w = self.doc.width;
        let h = self.doc.height;
        let mask = self.selection.mask.clone();
        let (x0, y0, x1, y1) = match self.selection.bounds(w, h) {
            Some(b) => b,
            None => return,
        };
        let layer = match self.doc.active_layer() {
            Some(l) => l,
            None => return,
        };
        let cw = x1 - x0 + 1;
        let ch = y1 - y0 + 1;
        let mut cells = vec![Cell::default(); cw * ch];
        for y in 0..ch {
            for x in 0..cw {
                if mask[(y0 + y) * w + (x0 + x)] > 0 {
                    cells[y * cw + x] = layer.at(x0 + x, y0 + y, w);
                }
            }
        }
        self.clipboard = Some(Clipboard {
            cells,
            width: cw,
            height: ch,
            x: x0,
            y: y0,
        });
        if cut {
            self.record("Cortar");
            let mask2 = mask.clone();
            if let Some(layer) = self.doc.active_layer_mut() {
                for y in 0..h {
                    for x in 0..w {
                        if mask2[y * w + x] > 0 {
                            layer.cells[y * w + x].clear();
                        }
                    }
                }
            }
        }
        self.status = if cut {
            "Cortado".into()
        } else {
            "Copiado".into()
        };
    }

    pub fn paste(&mut self) {
        let (cx, cy, cw, ch) = match &self.clipboard {
            Some(c) => (c.x, c.y, c.width, c.height),
            None => {
                self.status = "El portapapeles está vacío".into();
                return;
            }
        };
        let cells = match &self.clipboard {
            Some(c) => c.cells.clone(),
            None => Vec::new(),
        };
        self.record("Pegar");
        let index = self.doc.add_layer("Pegado");
        let w = self.doc.width;
        let h = self.doc.height;
        if let Some(layer) = self.doc.layers.get_mut(index) {
            for y in 0..ch {
                for x in 0..cw {
                    let dx = cx + x;
                    let dy = cy + y;
                    if dx < w && dy < h {
                        layer.set(dx, dy, w, cells[y * cw + x]);
                    }
                }
            }
        }
        self.status = "Pegado como capa nueva".into();
    }

    pub fn remove_background(&mut self) {
        let w = self.doc.width;
        let h = self.doc.height;
        let tolerance = self.opts.tolerance;
        self.record("Quitar fondo");
        let removed = if let Some(layer) = self.doc.active_layer_mut() {
            engine::clear_background_layer(layer, w, h, tolerance)
        } else {
            0
        };
        self.status = format!("Fondo eliminado: {removed} celdas");
    }

    pub fn select_background(&mut self) {
        let w = self.doc.width;
        let h = self.doc.height;
        let tolerance = self.opts.tolerance;
        let layer = match self.doc.active_layer() {
            Some(l) => l,
            None => return,
        };
        let mut mask = vec![0u8; w * h];
        // Semilla desde la esquina superior izquierda y crecimiento por color.
        let key = layer.at(0, 0, w).fg;
        let tol = (tolerance.clamp(0, 100) as f32 / 100.0 * 255.0).powi(2) as u32;
        let mut visited = vec![false; w * h];
        let mut stack = vec![(0usize, 0usize)];
        while let Some((x, y)) = stack.pop() {
            let idx = y * w + x;
            if visited[idx] {
                continue;
            }
            visited[idx] = true;
            let c = layer.at(x, y, w);
            if c.a == 0 || engine::color_distance(c.fg, key) <= tol {
                mask[idx] = 255;
            } else {
                continue;
            }
            for (nx, ny) in engine::neighbors(x, y, w, h) {
                stack.push((nx, ny));
            }
        }
        self.commit_mask(mask, SelectMode::Replace);
    }

    pub fn auto_levels(&mut self) {
        self.record("Auto niveles");
        if let Some(layer) = self.doc.active_layer_mut() {
            engine::level_cells(&mut layer.cells);
        }
        self.status = "Niveles ajustados".into();
    }

    pub fn grayscale(&mut self) {
        self.record("Escala de grises");
        if let Some(layer) = self.doc.active_layer_mut() {
            engine::grayscale_cells(&mut layer.cells);
        }
        self.status = "Escala de grises aplicada".into();
    }

    pub fn invert_colors(&mut self) {
        self.record("Invertir colores");
        if let Some(layer) = self.doc.active_layer_mut() {
            engine::invert_cells(&mut layer.cells);
        }
        self.status = "Colores invertidos".into();
    }

    pub fn new_document(&mut self, width: usize, height: usize, name: String) {
        self.record("Nuevo documento");
        let mut doc = Doc::new(width, height);
        doc.name = if name.trim().is_empty() {
            "Sin título".into()
        } else {
            name
        };
        doc.bg = self.import.bg;
        self.doc = doc;
        self.selection.reset(self.doc.width, self.doc.height);
        self.show_welcome = false;
        self.status = "Documento nuevo".into();
    }

    pub fn resize_canvas(&mut self, width: usize, height: usize) {
        self.record("Tamaño del lienzo");
        self.doc.resize(width, height);
        self.selection.reset(self.doc.width, self.doc.height);
        self.status = format!("Lienzo: {}x{} celdas", self.doc.width, self.doc.height);
    }

    pub fn selection_summary(&self) -> String {
        if !self.selection.active {
            return "Sin selección".into();
        }
        let n = self.selection.mask.iter().filter(|v| **v > 0).count();
        format!("{n} celdas")
    }

    pub fn active_cell(&self) -> Cell {
        self.hover
            .and_then(|(x, y)| self.doc.active_layer().map(|l| l.at(x, y, self.doc.width)))
            .unwrap_or_default()
    }

    pub fn set_fg(&mut self, rgb: Rgb) {
        self.opts.fg = rgb;
    }

    pub fn shift_layer(&mut self, dx: i32, dy: i32, snapshot: &[Cell]) {
        let w = self.doc.width;
        let h = self.doc.height;
        if let Some(layer) = self.doc.active_layer_mut() {
            layer.cells = vec![Cell::default(); w * h];
            for y in 0..h {
                for x in 0..w {
                    let sx = x as i32 - dx;
                    let sy = y as i32 - dy;
                    if sx >= 0 && sy >= 0 && (sx as usize) < w && (sy as usize) < h {
                        layer.cells[y * w + x] = snapshot[sy as usize * w + sx as usize];
                    }
                }
            }
        }
    }
}

pub struct Ctx {
    pub ed: Rc<RefCell<Editor>>,
    pub ver: leptos::RwSignal<u32>,
    pub canvas: leptos::NodeRef<leptos::html::Canvas>,
    pub redraw_pending: Rc<std::cell::Cell<bool>>,
    pub preview_canvas: Rc<RefCell<Option<web_sys::HtmlCanvasElement>>>,
    pub preview_ver: Rc<std::cell::Cell<u32>>,
}

impl Clone for Ctx {
    fn clone(&self) -> Self {
        Self {
            ed: self.ed.clone(),
            ver: self.ver,
            canvas: self.canvas,
            redraw_pending: self.redraw_pending.clone(),
            preview_canvas: self.preview_canvas.clone(),
            preview_ver: self.preview_ver.clone(),
        }
    }
}

impl Ctx {
    pub fn new(ed: Rc<RefCell<Editor>>) -> Self {
        Self {
            ed,
            ver: leptos::create_rw_signal(0),
            canvas: leptos::create_node_ref(),
            redraw_pending: Rc::new(std::cell::Cell::new(false)),
            preview_canvas: Rc::new(RefCell::new(None)),
            preview_ver: Rc::new(std::cell::Cell::new(u32::MAX)),
        }
    }

    pub fn bump(&self) {
        let next = self.ver.get().wrapping_add(1);
        self.ver.set(next);
        self.schedule_redraw();
    }

    pub fn schedule_redraw(&self) {
        if self.redraw_pending.get() {
            return;
        }
        self.redraw_pending.set(true);
        let ctx = self.clone();
        let cb = wasm_bindgen::closure::Closure::once_into_js(move || {
            ctx.redraw_pending.set(false);
            crate::render::paint(&ctx);
        });
        if let Some(win) = web_sys::window() {
            let _ = win.request_animation_frame(cb.unchecked_ref());
        }
    }

    pub fn with<R>(&self, f: impl FnOnce(&mut Editor) -> R) -> R {
        let out = {
            let mut ed = self.ed.borrow_mut();
            f(&mut ed)
        };
        self.bump();
        out
    }

    pub fn read<R>(&self, f: impl FnOnce(&Editor) -> R) -> R {
        let ed = self.ed.borrow();
        f(&ed)
    }

    pub fn fit(&self) {
        let (w, h) = self.canvas_size();
        self.with(|ed| ed.fit_view(w, h));
    }

    pub fn canvas_size(&self) -> (f32, f32) {
        self.canvas
            .get()
            .map(|c| (c.client_width() as f32, c.client_height() as f32))
            .unwrap_or((1200.0, 800.0))
    }
}

pub fn starter_glyphs() -> GlyphSet {
    GlyphSet::build(&CHARSETS[0].chars())
}

pub fn white() -> Rgb {
    WHITE
}

pub fn _unused(_: Dither, _: Blend) {}
