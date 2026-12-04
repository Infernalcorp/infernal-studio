//! Comandos de menú, atajos y acciones del editor.

use wasm_bindgen::JsCast;

use crate::editor::{Ctx, DragKind, Modal, PanelTab, SelectMode};
use crate::engine::PALETTES;
use crate::io;
use crate::model::Blend;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    NewDoc,
    OpenImage,
    OpenProject,
    SaveProject,
    ExportPng,
    ExportTxt,
    ExportHtml,
    ExportSvg,
    ExportAnsi,
    ImportSettings,
    Reconvert,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    CopyAscii,
    Delete,
    SelectAll,
    Deselect,
    InvertSelection,
    FeatherSelection,
    SmoothSelection,
    RemoveBackground,
    SelectBackground,
    AutoLevels,
    Grayscale,
    InvertColors,
    NewLayer,
    DuplicateLayer,
    DeleteLayer,
    MergeDown,
    Flatten,
    LayerUp,
    LayerDown,
    ToggleGrid,
    ToggleRulers,
    ToggleChecker,
    Fit,
    ZoomIn,
    ZoomOut,
    Zoom100,
    ResizeCanvas,
    About,
    Shortcuts,
    CloseModal,
    FocusCanvas,
}

pub fn exec(ctx: &Ctx, cmd: Command) {
    match cmd {
        Command::NewDoc => ctx.with(|ed| ed.modal = Modal::NewDoc),
        Command::OpenImage => click_input("file-image"),
        Command::OpenProject => click_input("file-project"),
        Command::SaveProject => {
            io::save_project(&ctx.ed.borrow());
            ctx.with(|ed| ed.status = "Proyecto guardado (.ascs.json)".into());
        }
        Command::ExportPng => {
            let (scale, transparent) = ctx.read(|ed| (ed.export_scale, ed.export_transparent));
            let ed_ptr = ctx.ed.borrow();
            io::export_png(&ed_ptr, scale, transparent, |res| {
                if let Err(e) = res {
                    web_sys::console::error_1(&wasm_bindgen::JsValue::from_str(&e));
                }
            });
            drop(ed_ptr);
            ctx.with(|ed| ed.status = format!("PNG exportado a {scale}x"));
        }
        Command::ExportTxt => {
            io::export_txt(&ctx.ed.borrow());
            ctx.with(|ed| ed.status = "TXT exportado".into());
        }
        Command::ExportHtml => {
            io::export_html(&ctx.ed.borrow());
            ctx.with(|ed| ed.status = "HTML exportado".into());
        }
        Command::ExportSvg => {
            io::export_svg(&ctx.ed.borrow());
            ctx.with(|ed| ed.status = "SVG exportado".into());
        }
        Command::ExportAnsi => {
            io::export_ansi(&ctx.ed.borrow());
            ctx.with(|ed| ed.status = "ANSI exportado".into());
        }
        Command::ImportSettings => {
            ctx.with(|ed| {
                if ed.source.is_some() {
                    ed.modal = Modal::Import;
                } else {
                    ed.status = "Carga una imagen para ajustar la conversión".into();
                }
            });
        }
        Command::Reconvert => {
            let r = ctx.ed.borrow_mut().reconvert();
            ctx.with(|ed| {
                if let Err(e) = r {
                    ed.status = e;
                }
            });
            ctx.fit();
        }
        Command::Undo => {
            ctx.ed.borrow_mut().undo();
            ctx.bump();
        }
        Command::Redo => {
            ctx.ed.borrow_mut().redo();
            ctx.bump();
        }
        Command::Cut => {
            ctx.ed.borrow_mut().copy_selection(true);
            ctx.bump();
        }
        Command::Copy => {
            ctx.ed.borrow_mut().copy_selection(false);
            ctx.bump();
        }
        Command::Paste => {
            ctx.ed.borrow_mut().paste();
            ctx.bump();
        }
        Command::CopyAscii => {
            io::copy_ascii(&ctx.ed.borrow());
            ctx.with(|ed| ed.status = "ASCII copiado al portapapeles".into());
        }
        Command::Delete => {
            ctx.ed.borrow_mut().delete_selection();
            ctx.bump();
        }
        Command::SelectAll => {
            ctx.ed.borrow_mut().select_all();
            ctx.bump();
        }
        Command::Deselect => {
            ctx.ed.borrow_mut().deselect();
            ctx.bump();
        }
        Command::InvertSelection => {
            ctx.ed.borrow_mut().selection.invert();
            ctx.with(|ed| ed.status = "Selección invertida".into());
        }
        Command::FeatherSelection => {
            ctx.with(|ed| {
                let (w, h) = (ed.doc.width, ed.doc.height);
                let f = ed.opts.feather.max(1);
                ed.selection.feather(w, h, f as usize);
                ed.status = format!("Selección suavizada ({f})");
            });
        }
        Command::SmoothSelection => {
            ctx.with(|ed| {
                let (w, h) = (ed.doc.width, ed.doc.height);
                ed.selection.smooth(w, h, 1);
                ed.status = "Selección cerrada".into();
            });
        }
        Command::RemoveBackground => {
            ctx.ed.borrow_mut().remove_background();
            ctx.bump();
        }
        Command::SelectBackground => {
            ctx.ed.borrow_mut().select_background();
            ctx.bump();
        }
        Command::AutoLevels => {
            ctx.ed.borrow_mut().auto_levels();
            ctx.bump();
        }
        Command::Grayscale => {
            ctx.ed.borrow_mut().grayscale();
            ctx.bump();
        }
        Command::InvertColors => {
            ctx.ed.borrow_mut().invert_colors();
            ctx.bump();
        }
        Command::NewLayer => {
            ctx.with(|ed| {
                ed.record("Nueva capa");
                let n = ed.doc.layers.len() + 1;
                ed.doc.add_layer(&format!("Capa {n}"));
                ed.panel = PanelTab::Layers;
                ed.status = "Capa nueva".into();
            });
        }
        Command::DuplicateLayer => {
            ctx.with(|ed| {
                ed.record("Duplicar capa");
                let idx = ed.doc.active;
                ed.doc.duplicate_layer(idx);
                ed.status = "Capa duplicada".into();
            });
        }
        Command::DeleteLayer => {
            ctx.with(|ed| {
                if ed.doc.layers.len() <= 1 {
                    ed.status = "No se puede borrar la única capa".into();
                    return;
                }
                ed.record("Borrar capa");
                let idx = ed.doc.active;
                ed.doc.remove_layer(idx);
                ed.status = "Capa eliminada".into();
            });
        }
        Command::MergeDown => {
            ctx.with(|ed| {
                ed.record("Fusionar hacia abajo");
                let idx = ed.doc.active;
                if ed.doc.merge_down(idx) {
                    ed.status = "Capas fusionadas".into();
                } else {
                    ed.status = "No hay capa debajo".into();
                }
            });
        }
        Command::Flatten => {
            ctx.with(|ed| {
                ed.record("Aplanar imagen");
                ed.doc.flatten();
                ed.status = "Imagen aplanada".into();
            });
        }
        Command::LayerUp => {
            ctx.with(|ed| {
                let i = ed.doc.active;
                if i + 1 < ed.doc.layers.len() {
                    ed.record("Subir capa");
                    ed.doc.layers.swap(i, i + 1);
                    ed.doc.active = i + 1;
                }
            });
        }
        Command::LayerDown => {
            ctx.with(|ed| {
                let i = ed.doc.active;
                if i > 0 {
                    ed.record("Bajar capa");
                    ed.doc.layers.swap(i, i - 1);
                    ed.doc.active = i - 1;
                }
            });
        }
        Command::ToggleGrid => {
            ctx.with(|ed| {
                ed.view.show_grid = !ed.view.show_grid;
                ed.status = format!(
                    "Rejilla {}",
                    if ed.view.show_grid {
                        "activada"
                    } else {
                        "desactivada"
                    }
                );
            });
        }
        Command::ToggleRulers => {
            ctx.with(|ed| {
                ed.view.show_rulers = !ed.view.show_rulers;
            });
        }
        Command::ToggleChecker => {
            ctx.with(|ed| ed.view.checker = !ed.view.checker);
        }
        Command::Fit => ctx.fit(),
        Command::ZoomIn => {
            let (w, h) = ctx.canvas_size();
            ctx.with(|ed| ed.zoom_at(1.25, w / 2.0, h / 2.0));
        }
        Command::ZoomOut => {
            let (w, h) = ctx.canvas_size();
            ctx.with(|ed| ed.zoom_at(0.8, w / 2.0, h / 2.0));
        }
        Command::Zoom100 => {
            let (w, h) = ctx.canvas_size();
            ctx.with(|ed| {
                ed.view.zoom = 1.0;
                ed.center_view(w, h);
            });
        }
        Command::ResizeCanvas => ctx.with(|ed| ed.modal = Modal::CanvasSize),
        Command::About => ctx.with(|ed| ed.modal = Modal::About),
        Command::Shortcuts => ctx.with(|ed| ed.modal = Modal::Shortcuts),
        Command::CloseModal => ctx.with(|ed| ed.modal = Modal::None),
        Command::FocusCanvas => {
            if let Some(el) = web_sys::window()
                .and_then(|w| w.document())
                .and_then(|d| d.get_element_by_id("workspace-canvas"))
            {
                if let Some(el) = el.dyn_ref::<web_sys::HtmlElement>() {
                    let _ = el.focus();
                }
            }
        }
    }
    ctx.bump();
}

fn click_input(id: &str) {
    if let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(id))
    {
        if let Some(input) = el.dyn_ref::<web_sys::HtmlInputElement>() {
            input.click();
        }
    }
}

pub fn apply_tool_shortcut(ctx: &Ctx, key: &str) -> bool {
    let tool = match key.to_ascii_lowercase().as_str() {
        "v" => crate::tools::Tool::Move,
        "b" => crate::tools::Tool::Pencil,
        "e" => crate::tools::Tool::Eraser,
        "g" => crate::tools::Tool::Fill,
        "r" => crate::tools::Tool::Gradient,
        "t" => crate::tools::Tool::Text,
        "u" => crate::tools::Tool::Shape,
        "m" => crate::tools::Tool::RectSelect,
        "l" => crate::tools::Tool::Lasso,
        "w" => crate::tools::Tool::Wand,
        "o" => crate::tools::Tool::Object,
        "i" => crate::tools::Tool::Eyedropper,
        "h" => crate::tools::Tool::Hand,
        "z" => crate::tools::Tool::Zoom,
        _ => return false,
    };
    ctx.with(|ed| {
        ed.tool = tool;
        ed.status = format!("{} ({})", tool.label(), tool.shortcut());
    });
    true
}

pub fn cycle_palette(ctx: &Ctx, delta: i32) {
    ctx.with(|ed| {
        let n = PALETTES.len() as i32;
        let next = (ed.import.palette as i32 + delta).rem_euclid(n) as usize;
        ed.import.palette = next;
        ed.status = format!("Paleta: {}", PALETTES[next].name);
    });
}

pub fn set_select_mode(ctx: &Ctx, mode: SelectMode) {
    ctx.with(|ed| ed.opts.select_mode = mode);
}

pub fn set_blend(ctx: &Ctx, blend: Blend) {
    ctx.with(|ed| {
        if let Some(layer) = ed.doc.active_layer_mut() {
            layer.blend = blend;
        }
    });
}

pub fn set_layer_visibility(ctx: &Ctx, index: usize, visible: bool) {
    ctx.with(|ed| {
        if let Some(layer) = ed.doc.layers.get_mut(index) {
            layer.visible = visible;
        }
    });
}

pub fn set_layer_locked(ctx: &Ctx, index: usize, locked: bool) {
    ctx.with(|ed| {
        if let Some(layer) = ed.doc.layers.get_mut(index) {
            layer.locked = locked;
        }
    });
}

pub fn toggle_modal(ctx: &Ctx, modal: Modal) {
    ctx.with(|ed| {
        ed.modal = if ed.modal == modal {
            Modal::None
        } else {
            modal
        };
    });
}

pub fn cancel_drag(ctx: &Ctx) {
    ctx.with(|ed| {
        if let Some(drag) = ed.drag.take() {
            if drag.kind == DragKind::Move {
                if let Some(snapshot) = drag.layer_snapshot {
                    if let Some(layer) = ed.doc.active_layer_mut() {
                        layer.cells = snapshot;
                    }
                }
            }
        }
        ed.status = "Cancelado".into();
    });
}
