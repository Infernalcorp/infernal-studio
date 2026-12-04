//! Barra de opciones contextual de la herramienta activa.

use leptos::*;

use crate::actions::{self, Command};
use crate::components::{
    char_field, check_box, color_field, icon, select_field, slider, text_field,
};
use crate::editor::{Ctx, SelectMode};
use crate::tools::{ShapeKind, Tool};

fn shape_index(shape: ShapeKind) -> i32 {
    match shape {
        ShapeKind::Line => 0,
        ShapeKind::Rect => 1,
        ShapeKind::Ellipse => 2,
    }
}

fn set_shape(ed: &mut crate::editor::Editor, value: i32) {
    ed.opts.shape = match value {
        1 => ShapeKind::Rect,
        2 => ShapeKind::Ellipse,
        _ => ShapeKind::Line,
    };
}

fn set_select_mode(ed: &mut crate::editor::Editor, value: i32) {
    ed.opts.select_mode = match value {
        1 => SelectMode::Add,
        2 => SelectMode::Subtract,
        3 => SelectMode::Intersect,
        _ => SelectMode::Replace,
    };
}

#[component]
pub fn OptionsBar() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;

    let ctx_body = ctx.clone();
    let body = move || {
        let _ = ver.get();
        let (tool, opts) = ctx_body.read(|ed| (ed.tool, ed.opts.clone()));
        let body: View = match tool {
            Tool::Pencil => view! {
                {char_field(&ctx_body, opts.ch)}
                {slider(&ctx_body, "Grosor", opts.brush as i32, 1, 8, |ed, v| ed.opts.brush = v.max(1) as u32)}
                {color_field(&ctx_body, "Tinta", opts.fg, |ed, c| ed.opts.fg = c)}
                {check_box(&ctx_body, "Pintar fondo", opts.fill_bg, |ed, v| ed.opts.fill_bg = v)}
                <span class="opt-hint">"Arrastra para pintar celdas."</span>
            }.into_view(),
            Tool::Eraser => view! {
                {slider(&ctx_body, "Grosor", opts.brush as i32, 1, 8, |ed, v| ed.opts.brush = v.max(1) as u32)}
                <span class="opt-hint">"Borra glifo y fondo de la celda."</span>
            }.into_view(),
            Tool::Fill => view! {
                {slider(&ctx_body, "Tolerancia", opts.tolerance as i32, 0, 100, |ed, v| ed.opts.tolerance = v as u32)}
                {check_box(&ctx_body, "Contiguo", opts.contiguous, |ed, v| ed.opts.contiguous = v)}
                {char_field(&ctx_body, opts.ch)}
                {color_field(&ctx_body, "Tinta", opts.fg, |ed, c| ed.opts.fg = c)}
            }.into_view(),
            Tool::Gradient => view! {
                {char_field(&ctx_body, opts.ch)}
                {color_field(&ctx_body, "Desde", opts.fg, |ed, c| ed.opts.fg = c)}
                {color_field(&ctx_body, "Hasta", opts.bg, |ed, c| ed.opts.bg = c)}
                <span class="opt-hint">"Arrastra para definir la dirección."</span>
            }.into_view(),
            Tool::Text => view! {
                {text_field(&ctx_body, "Texto", opts.text.clone(), true, |ed, v| ed.opts.text = v)}
                {color_field(&ctx_body, "Tinta", opts.fg, |ed, c| ed.opts.fg = c)}
                <span class="opt-hint">"Haz clic para estampar. Admite varias líneas."</span>
            }.into_view(),
            Tool::Shape => view! {
                {select_field(
                    &ctx_body,
                    "Forma",
                    vec![("Línea", 0), ("Rectángulo", 1), ("Elipse", 2)],
                    shape_index(opts.shape),
                    set_shape,
                )}
                {color_field(&ctx_body, "Tinta", opts.fg, |ed, c| ed.opts.fg = c)}
                {char_field(&ctx_body, opts.ch)}
            }.into_view(),
            Tool::Move => view! {
                {check_box(&ctx_body, "Mover toda la capa", true, |_, _| {})}
                <span class="opt-hint">"Arrastra el lienzo para desplazar el contenido de la capa activa."</span>
            }.into_view(),
            Tool::RectSelect | Tool::Lasso => view! {
                {select_field(
                    &ctx_body,
                    "Modo",
                    vec![("Reemplazar", 0), ("Añadir", 1), ("Restar", 2), ("Intersecar", 3)],
                    opts.select_mode as i32,
                    set_select_mode,
                )}
                {slider(&ctx_body, "Suavizar", opts.feather as i32, 0, 6, |ed, v| ed.opts.feather = v as u32)}
                <button class="opt-btn" on:click={
                    let ctx = ctx_body.clone();
                    move |_| actions::exec(&ctx, Command::SelectAll)
                }>"Todo"</button>
                <button class="opt-btn" on:click={
                    let ctx = ctx_body.clone();
                    move |_| actions::exec(&ctx, Command::Deselect)
                }>"Nada"</button>
            }.into_view(),
            Tool::Wand | Tool::Object => view! {
                {select_field(
                    &ctx_body,
                    "Modo",
                    vec![("Reemplazar", 0), ("Añadir", 1), ("Restar", 2), ("Intersecar", 3)],
                    opts.select_mode as i32,
                    set_select_mode,
                )}
                {slider(&ctx_body, "Tolerancia", opts.tolerance as i32, 0, 100, |ed, v| ed.opts.tolerance = v as u32)}
                {if tool == Tool::Wand {
                    check_box(&ctx_body, "Contiguo", opts.contiguous, |ed, v| ed.opts.contiguous = v).into_view()
                } else {
                    ().into_view()
                }}
                {slider(&ctx_body, "Suavizar", opts.feather as i32, 0, 6, |ed, v| ed.opts.feather = v as u32)}
                <span class="opt-hint">
                    {if tool == Tool::Object { "Detecta bordes y aísla el objeto bajo el clic." } else { "Selecciona por color; contiguo respeta las islas." }}
                </span>
            }.into_view(),
            Tool::Eyedropper => view! {
                <span class="opt-hint">"Haz clic para tomar carácter y color de la celda."</span>
            }.into_view(),
            Tool::Hand => view! {
                <span class="opt-hint">"Arrastra para desplazar la vista. También con la rueda del ratón."</span>
            }.into_view(),
            Tool::Zoom => view! {
                <button class="opt-btn" on:click={
                    let ctx = ctx_body.clone();
                    move |_| actions::exec(&ctx, Command::ZoomIn)
                }>"Acercar"</button>
                <button class="opt-btn" on:click={
                    let ctx = ctx_body.clone();
                    move |_| actions::exec(&ctx, Command::ZoomOut)
                }>"Alejar"</button>
                <button class="opt-btn" on:click={
                    let ctx = ctx_body.clone();
                    move |_| actions::exec(&ctx, Command::Fit)
                }>"Ajustar"</button>
                <span class="opt-hint">"Clic en el lienzo para acercar; Alt+clic para alejar."</span>
            }.into_view(),
        };
        body
    };

    let ctx_zoom = ctx.clone();
    let zoom_label = move || {
        let _ = ver.get();
        let zoom = ctx_zoom.read(|ed| ed.view.zoom);
        format!("{:.0}%", zoom * 100.0)
    };
    let ctx_title = ctx.clone();
    let ctx_grid = ctx.clone();

    view! {
        <div class="optionsbar">
            <div class="tool-title">
                {move || {
                    let _ = ver.get();
                    let tool = ctx_title.read(|ed| ed.tool);
                    view! {
                        <span class="tool-title-icon">{icon(tool.icon())}</span>
                        <span class="tool-title-name">{tool.label()}</span>
                        <span class="tool-title-key">{tool.shortcut()}</span>
                    }
                }}
            </div>
            <div class="opt-divider"></div>
            {body}
            <div class="options-fill"></div>
            <div class="zoom-cluster">
                <button class="zoom-btn" title="Alejar" on:click={
                    let ctx = ctx.clone();
                    move |_| actions::exec(&ctx, Command::ZoomOut)
                }>"−"</button>
                <span class="zoom-value">{zoom_label}</span>
                <button class="zoom-btn" title="Acercar" on:click={
                    let ctx = ctx.clone();
                    move |_| actions::exec(&ctx, Command::ZoomIn)
                }>"+"</button>
                <button class="zoom-btn wide" title="Ajustar a ventana" on:click={
                    let ctx = ctx.clone();
                    move |_| actions::exec(&ctx, Command::Fit)
                }>"Ajustar"</button>
                <button
                    class="zoom-btn"
                    class:on=move || {
                        let _ = ver.get();
                        ctx_grid.read(|ed| ed.view.show_grid)
                    }
                    title="Rejilla"
                    on:click={
                        let ctx = ctx.clone();
                        move |_| actions::exec(&ctx, Command::ToggleGrid)
                    }
                >
                    {icon("grid")}
                </button>
            </div>
        </div>
    }
}
