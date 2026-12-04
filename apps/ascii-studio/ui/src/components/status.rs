//! Barra de estado inferior.

use leptos::*;

use crate::editor::Ctx;
use crate::engine;

#[component]
pub fn StatusBar() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;
    let ctx_left = ctx.clone();
    let left = move || {
        let _ = ver.get();
        ctx_left.read(|ed| {
            let sel = ed.selection_summary();
            format!("{} · {} · {}", ed.tool.label(), sel, ed.status)
        })
    };
    let ctx_right = ctx.clone();
    let right = move || {
        let _ = ver.get();
        let (w, h, zoom, grid, fg, undo, redo) = ctx_right.read(|ed| {
            (
                ed.doc.width,
                ed.doc.height,
                ed.view.zoom,
                ed.view.show_grid,
                ed.opts.fg,
                ed.history.can_undo(),
                ed.history.can_redo(),
            )
        });
        let fg_hex = engine::hex(fg);
        view! {
            <span class="status-item">{format!("{w} × {h} celdas")}</span>
            <span class="status-item">
                {format!("{:.0}% · rejilla {}", zoom * 100.0, if grid { "on" } else { "off" })}
            </span>
            <span class="status-item">
                <span class="status-swatch" style=format!("background:{fg_hex}")></span>
            </span>
            <span class="status-item history-state">
                {format!(
                    "{} deshacer · {} rehacer",
                    if undo { "1" } else { "0" },
                    if redo { "1" } else { "0" }
                )}
            </span>
        }
    };

    view! {
        <footer class="statusbar">
            <div class="status-left">
                <span class="status-pulse"></span>
                <span>{left}</span>
            </div>
            <div class="status-right">{right}</div>
        </footer>
    }
}
