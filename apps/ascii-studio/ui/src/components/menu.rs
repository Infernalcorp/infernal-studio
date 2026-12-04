//! Barra de menús y menús desplegables.

use leptos::*;

use crate::actions::{self, Command};
use crate::components::{icon, sep};
use crate::editor::{Ctx, Editor};

fn item(ctx: &Ctx, label: &'static str, key: &'static str, cmd: Command) -> View {
    let ctx = ctx.clone();
    view! {
        <button class="menu-item" on:click=move |_| actions::exec(&ctx, cmd)>
            <span class="mi-check"></span>
            <span class="mi-label">{label}</span>
            <span class="mi-key">{key}</span>
        </button>
    }
    .into_view()
}

fn check_item(
    ctx: &Ctx,
    label: &'static str,
    key: &'static str,
    cmd: Command,
    is_on: fn(&Editor) -> bool,
) -> View {
    let ctx2 = ctx.clone();
    let ctx3 = ctx.clone();
    let check = move || {
        let _ = ctx3.ver.get();
        if ctx3.read(is_on) {
            "✓"
        } else {
            ""
        }
    };
    view! {
        <button class="menu-item" on:click=move |_| actions::exec(&ctx2, cmd)>
            <span class="mi-check">{check}</span>
            <span class="mi-label">{label}</span>
            <span class="mi-key">{key}</span>
        </button>
    }
    .into_view()
}

fn menu_root(name: &'static str, open: RwSignal<Option<&'static str>>, items: Vec<View>) -> View {
    view! {
        <div
            class="menu"
            on:mouseenter=move |_| {
                if open.get_untracked().is_some() {
                    open.set(Some(name));
                }
            }
        >
            <button
                class="menu-btn"
                class:active=move || open.get() == Some(name)
                on:click=move |_| {
                    open.update(|o| *o = if *o == Some(name) { None } else { Some(name) });
                }
            >
                {name}
            </button>
            <div class="dropdown" class:hidden=move || open.get() != Some(name) on:click=move |_| open.set(None)>{items}</div>
        </div>
    }
    .into_view()
}

#[component]
pub fn MenuBar() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let open = create_rw_signal::<Option<&'static str>>(None);

    let ctx_file = ctx.clone();
    let file_items = vec![
        item(&ctx_file, "Nuevo documento…", "Ctrl+N", Command::NewDoc),
        item(&ctx_file, "Abrir imagen…", "Ctrl+O", Command::OpenImage),
        item(
            &ctx_file,
            "Abrir proyecto…",
            "Ctrl+Shift+O",
            Command::OpenProject,
        ),
        sep(),
        item(
            &ctx_file,
            "Guardar proyecto",
            "Ctrl+S",
            Command::SaveProject,
        ),
        item(
            &ctx_file,
            "Ajustes de importación…",
            "",
            Command::ImportSettings,
        ),
        sep(),
        item(&ctx_file, "Exportar PNG", "Ctrl+E", Command::ExportPng),
        item(&ctx_file, "Exportar TXT", "", Command::ExportTxt),
        item(&ctx_file, "Exportar HTML", "", Command::ExportHtml),
        sep(),
        item(&ctx_file, "Tamaño del lienzo…", "", Command::ResizeCanvas),
    ];

    let ctx_edit = ctx.clone();
    let edit_items = vec![
        item(&ctx_edit, "Deshacer", "Ctrl+Z", Command::Undo),
        item(&ctx_edit, "Rehacer", "Ctrl+Y", Command::Redo),
        sep(),
        item(&ctx_edit, "Cortar", "Ctrl+X", Command::Cut),
        item(&ctx_edit, "Copiar", "Ctrl+C", Command::Copy),
        item(&ctx_edit, "Pegar como capa", "Ctrl+V", Command::Paste),
        item(
            &ctx_edit,
            "Copiar ASCII",
            "Ctrl+Shift+C",
            Command::CopyAscii,
        ),
        sep(),
        item(&ctx_edit, "Borrar selección", "Supr", Command::Delete),
        item(&ctx_edit, "Seleccionar todo", "Ctrl+A", Command::SelectAll),
        item(&ctx_edit, "Deseleccionar", "Ctrl+D", Command::Deselect),
    ];

    let ctx_img = ctx.clone();
    let image_items = vec![
        item(
            &ctx_img,
            "Ajustes de importación…",
            "",
            Command::ImportSettings,
        ),
        item(
            &ctx_img,
            "Reconvertir desde la fuente",
            "",
            Command::Reconvert,
        ),
        sep(),
        item(&ctx_img, "Auto niveles", "", Command::AutoLevels),
        item(&ctx_img, "Escala de grises", "", Command::Grayscale),
        item(&ctx_img, "Invertir colores", "", Command::InvertColors),
        sep(),
        item(&ctx_img, "Tamaño del lienzo…", "", Command::ResizeCanvas),
    ];

    let ctx_layer = ctx.clone();
    let layer_items = vec![
        item(&ctx_layer, "Nueva capa", "Ctrl+Shift+N", Command::NewLayer),
        item(
            &ctx_layer,
            "Duplicar capa",
            "Ctrl+J",
            Command::DuplicateLayer,
        ),
        item(&ctx_layer, "Eliminar capa", "", Command::DeleteLayer),
        sep(),
        item(
            &ctx_layer,
            "Fusionar hacia abajo",
            "Ctrl+M",
            Command::MergeDown,
        ),
        item(&ctx_layer, "Aplanar imagen", "", Command::Flatten),
        sep(),
        item(&ctx_layer, "Subir capa", "Ctrl+]", Command::LayerUp),
        item(&ctx_layer, "Bajar capa", "Ctrl+[", Command::LayerDown),
    ];

    let ctx_sel = ctx.clone();
    let sel_items = vec![
        item(&ctx_sel, "Seleccionar todo", "Ctrl+A", Command::SelectAll),
        item(&ctx_sel, "Deseleccionar", "Ctrl+D", Command::Deselect),
        item(
            &ctx_sel,
            "Invertir selección",
            "Ctrl+Shift+I",
            Command::InvertSelection,
        ),
        sep(),
        item(&ctx_sel, "Suavizar borde", "", Command::FeatherSelection),
        item(&ctx_sel, "Cerrar huecos", "", Command::SmoothSelection),
        sep(),
        item(
            &ctx_sel,
            "Quitar fondo de la capa",
            "",
            Command::RemoveBackground,
        ),
        item(&ctx_sel, "Seleccionar fondo", "", Command::SelectBackground),
    ];

    let ctx_view = ctx.clone();
    let view_items = vec![
        check_item(&ctx_view, "Rejilla", "Ctrl+'", Command::ToggleGrid, |ed| {
            ed.view.show_grid
        }),
        check_item(&ctx_view, "Reglas", "", Command::ToggleRulers, |ed| {
            ed.view.show_rulers
        }),
        check_item(&ctx_view, "Damero", "", Command::ToggleChecker, |ed| {
            ed.view.checker
        }),
        sep(),
        item(&ctx_view, "Ajustar a ventana", "Ctrl+0", Command::Fit),
        item(&ctx_view, "Zoom 100%", "Ctrl+1", Command::Zoom100),
        item(&ctx_view, "Acercar", "Ctrl++", Command::ZoomIn),
        item(&ctx_view, "Alejar", "Ctrl+-", Command::ZoomOut),
    ];

    let ctx_exp = ctx.clone();
    let export_items = vec![
        item(
            &ctx_exp,
            "PNG de alta resolución",
            "Ctrl+E",
            Command::ExportPng,
        ),
        item(&ctx_exp, "Texto plano (.txt)", "", Command::ExportTxt),
        item(&ctx_exp, "HTML coloreado", "", Command::ExportHtml),
        item(&ctx_exp, "SVG vectorial", "", Command::ExportSvg),
        item(&ctx_exp, "ANSI para terminal", "", Command::ExportAnsi),
        sep(),
        item(
            &ctx_exp,
            "Proyecto .ascs.json",
            "Ctrl+S",
            Command::SaveProject,
        ),
        item(
            &ctx_exp,
            "Copiar ASCII al portapapeles",
            "Ctrl+Shift+C",
            Command::CopyAscii,
        ),
    ];

    let ctx_help = ctx.clone();
    let help_items = vec![
        item(&ctx_help, "Atajos de teclado", "F1", Command::Shortcuts),
        item(&ctx_help, "Acerca de ASCII Studio", "", Command::About),
    ];

    let menu_files = menu_root("Archivo", open, file_items);
    let menu_edit = menu_root("Edición", open, edit_items);
    let menu_image = menu_root("Imagen", open, image_items);
    let menu_layer = menu_root("Capa", open, layer_items);
    let menu_sel = menu_root("Selección", open, sel_items);
    let menu_view = menu_root("Ver", open, view_items);
    let menu_exp = menu_root("Exportar", open, export_items);
    let menu_help = menu_root("Ayuda", open, help_items);

    let ctx_doc = ctx.clone();
    let doc_label = move || {
        let _ = ctx_doc.ver.get();
        ctx_doc.read(|ed| format!("{} · {}×{}", ed.doc.name, ed.doc.width, ed.doc.height))
    };

    view! {
        <header class="menubar" on:mouseleave=move |_| open.set(None)>
            <div class="brand">
                <span class="brand-mark">{icon("sparkles")}</span>
                <span class="brand-name">"ASCII STUDIO"</span>
                <span class="brand-ver">"3.0"</span>
            </div>
            <nav class="menus">
                {menu_files}
                {menu_edit}
                {menu_image}
                {menu_layer}
                {menu_sel}
                {menu_view}
                {menu_exp}
                {menu_help}
            </nav>
            <div class="menubar-right">
                <span class="doc-tag">{doc_label}</span>
                <span class="chip">"WASM · CANVAS2D"</span>
            </div>
        </header>
    }
}
