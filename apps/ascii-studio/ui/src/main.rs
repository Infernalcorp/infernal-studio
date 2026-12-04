//! ASCII Studio 3.0 — editor profesional de arte ASCII.
//!
//! Toda la lógica vive en Rust: motor de conversión, modelo de celdas/capas,
//! selecciones, historial y exportadores. La UI es Leptos CSR y dibuja con
//! Canvas2D. No hay backend: la app es portable y funciona en cualquier navegador
//! moderno (y dentro de Tauri para el escritorio).

#![allow(dead_code)]
#![allow(unused_braces)]
#![allow(clippy::too_many_arguments)]

mod actions;
mod components;
mod editor;
mod engine;
mod icons;
mod io;
mod model;
mod render;
mod tools;

use std::cell::RefCell;
use std::rc::Rc;

use leptos::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{HtmlElement, HtmlInputElement};

use components::menu::MenuBar;
use components::modals::Modals;
use components::options::OptionsBar;
use components::panels::SidePanels;
use components::status::StatusBar;
use components::toolbox::Toolbox;
use components::workspace::{handle_file, Workspace};
use editor::{Ctx, Editor, Modal};

fn is_editing(target: Option<web_sys::EventTarget>) -> bool {
    let Some(target) = target else { return false };
    let Ok(el) = target.dyn_into::<web_sys::Element>() else {
        return false;
    };
    let tag = el.tag_name();
    if tag == "INPUT" || tag == "TEXTAREA" || tag == "SELECT" {
        return true;
    }
    el.dyn_ref::<HtmlElement>()
        .map(|h| h.is_content_editable())
        .unwrap_or(false)
}

fn install_keyboard(ctx: Ctx) {
    let ctx_key = ctx.clone();
    window_event_listener(ev::keydown, move |ev| {
        let key = ev.key();
        let ctrl = ev.ctrl_key() || ev.meta_key();
        let shift = ev.shift_key();

        if ctrl && key.eq_ignore_ascii_case("s") {
            ev.prevent_default();
            actions::exec(&ctx_key, actions::Command::SaveProject);
            return;
        }
        if ctrl && key.eq_ignore_ascii_case("o") {
            ev.prevent_default();
            actions::exec(
                &ctx_key,
                if shift {
                    actions::Command::OpenProject
                } else {
                    actions::Command::OpenImage
                },
            );
            return;
        }
        if is_editing(ev.target()) {
            if key == "Escape" {
                if let Some(target) = ev.target() {
                    if let Ok(el) = target.dyn_into::<HtmlElement>() {
                        let _ = el.blur();
                    }
                }
            }
            return;
        }

        if key == " " {
            ev.prevent_default();
            ctx_key.with(|ed| ed.panning_space = true);
            return;
        }

        if ctrl {
            let handled = match key.to_ascii_lowercase().as_str() {
                "z" => {
                    actions::exec(
                        &ctx_key,
                        if shift {
                            actions::Command::Redo
                        } else {
                            actions::Command::Undo
                        },
                    );
                    true
                }
                "y" => {
                    actions::exec(&ctx_key, actions::Command::Redo);
                    true
                }
                "n" => {
                    actions::exec(
                        &ctx_key,
                        if shift {
                            actions::Command::NewLayer
                        } else {
                            actions::Command::NewDoc
                        },
                    );
                    true
                }
                "e" => {
                    actions::exec(&ctx_key, actions::Command::ExportPng);
                    true
                }
                "a" => {
                    actions::exec(&ctx_key, actions::Command::SelectAll);
                    true
                }
                "d" => {
                    actions::exec(&ctx_key, actions::Command::Deselect);
                    true
                }
                "c" => {
                    actions::exec(
                        &ctx_key,
                        if shift {
                            actions::Command::CopyAscii
                        } else {
                            actions::Command::Copy
                        },
                    );
                    true
                }
                "x" => {
                    actions::exec(&ctx_key, actions::Command::Cut);
                    true
                }
                "v" => {
                    actions::exec(&ctx_key, actions::Command::Paste);
                    true
                }
                "j" => {
                    actions::exec(&ctx_key, actions::Command::DuplicateLayer);
                    true
                }
                "m" => {
                    actions::exec(&ctx_key, actions::Command::MergeDown);
                    true
                }
                "i" if shift => {
                    actions::exec(&ctx_key, actions::Command::InvertSelection);
                    true
                }
                "]" => {
                    actions::exec(&ctx_key, actions::Command::LayerUp);
                    true
                }
                "[" => {
                    actions::exec(&ctx_key, actions::Command::LayerDown);
                    true
                }
                "0" => {
                    actions::exec(&ctx_key, actions::Command::Fit);
                    true
                }
                "1" => {
                    actions::exec(&ctx_key, actions::Command::Zoom100);
                    true
                }
                "=" | "+" => {
                    actions::exec(&ctx_key, actions::Command::ZoomIn);
                    true
                }
                "-" => {
                    actions::exec(&ctx_key, actions::Command::ZoomOut);
                    true
                }
                "'" => {
                    actions::exec(&ctx_key, actions::Command::ToggleGrid);
                    true
                }
                _ => false,
            };
            if handled {
                ev.prevent_default();
            }
            return;
        }

        match key.as_str() {
            "Escape" => {
                let modal = ctx_key.read(|ed| ed.modal);
                if modal != Modal::None {
                    ctx_key.with(|ed| ed.modal = Modal::None);
                } else {
                    actions::exec(&ctx_key, actions::Command::Deselect);
                }
            }
            "Delete" | "Backspace" => {
                ev.prevent_default();
                actions::exec(&ctx_key, actions::Command::Delete);
            }
            "F1" => {
                ev.prevent_default();
                actions::exec(&ctx_key, actions::Command::Shortcuts);
            }
            "[" => {
                ctx_key.with(|ed| {
                    ed.opts.brush = (ed.opts.brush.saturating_sub(1)).max(1);
                    ed.status = format!("Grosor {}", ed.opts.brush);
                });
            }
            "]" => {
                ctx_key.with(|ed| {
                    ed.opts.brush = (ed.opts.brush + 1).min(12);
                    ed.status = format!("Grosor {}", ed.opts.brush);
                });
            }
            "x" => {
                ctx_key.with(|ed| std::mem::swap(&mut ed.opts.fg, &mut ed.opts.bg));
            }
            "+" | "=" => actions::exec(&ctx_key, actions::Command::ZoomIn),
            "-" => actions::exec(&ctx_key, actions::Command::ZoomOut),
            "0" => actions::exec(&ctx_key, actions::Command::Fit),
            "1" => actions::exec(&ctx_key, actions::Command::Zoom100),
            _ => {
                if actions::apply_tool_shortcut(&ctx_key, &key) {
                    ev.prevent_default();
                }
            }
        }
    });

    let ctx_up = ctx.clone();
    window_event_listener(ev::keyup, move |ev| {
        if ev.key() == " " {
            ctx_up.with(|ed| ed.panning_space = false);
        }
    });
}

#[component]
fn App() -> impl IntoView {
    let editor = Rc::new(RefCell::new(Editor::new()));
    let ctx = Ctx::new(editor);
    provide_context(ctx.clone());

    install_keyboard(ctx.clone());

    // Recalibra los glifos cuando la fuente web ya está disponible.
    let ctx_font = ctx.clone();
    set_timeout(
        move || {
            ctx_font.with(|ed| ed.rebuild_glyphs());
            ctx_font.fit();
        },
        std::time::Duration::from_millis(450),
    );

    // Animación de la selección (hormigas marchando), sin re-render de la UI.
    let ctx_ants = ctx.clone();
    spawn_local(async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(110).await;
            let ver_now = ctx_ants.ver.get_untracked();
            let (animate, is_import) = ctx_ants.read(|ed| {
                (
                    ed.selection.active && ed.view.show_ants,
                    ed.modal == Modal::Import,
                )
            });
            if animate {
                {
                    let mut ed = ctx_ants.ed.borrow_mut();
                    ed.ant = ed.ant.wrapping_add(1);
                }
                ctx_ants.schedule_redraw();
            }
            if is_import && ctx_ants.preview_ver.get() != ver_now {
                let canvas = ctx_ants.preview_canvas.borrow().clone();
                if let Some(canvas) = canvas {
                    {
                        let ed = ctx_ants.ed.borrow();
                        if ed.source.is_some() {
                            render::draw_import_preview(&canvas, &ed);
                        }
                    }
                    ctx_ants.preview_ver.set(ver_now);
                }
            }
        }
    });

    let ctx_img = ctx.clone();
    let on_image = move |ev: web_sys::Event| {
        if let Some(input) = ev
            .target()
            .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
        {
            if let Some(files) = input.files() {
                if let Some(file) = files.get(0) {
                    handle_file(&ctx_img, file);
                }
            }
            input.set_value("");
        }
    };

    let ctx_proj = ctx.clone();
    let on_project = move |ev: web_sys::Event| {
        if let Some(input) = ev
            .target()
            .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
        {
            if let Some(files) = input.files() {
                if let Some(file) = files.get(0) {
                    handle_file(&ctx_proj, file);
                }
            }
            input.set_value("");
        }
    };

    view! {
        <div class="app">
            <MenuBar/>
            <OptionsBar/>
            <div class="main-area">
                <Toolbox/>
                <Workspace/>
                <SidePanels/>
            </div>
            <StatusBar/>
            <Modals/>
            <input id="file-image" class="file-input" type="file" accept="image/*" on:change=on_image/>
            <input id="file-project" class="file-input" type="file" accept=".json,.ascs,application/json" on:change=on_project/>
        </div>
    }
}

fn main() {
    console_error_panic_hook::set_once();
    mount_to_body(App);
}
