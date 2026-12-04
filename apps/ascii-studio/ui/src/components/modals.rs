//! Modales: importación, documento nuevo, tamaño de lienzo, acerca de y atajos.

use leptos::*;

use crate::components::{check_box, color_field, icon, select_field, slider, text_field};
use crate::editor::{Ctx, Modal};
use crate::engine::{ColorMode, ConvertMode, Dither, CHARSETS, PALETTES};

fn shell(
    ctx: &Ctx,
    modal: Modal,
    title: &'static str,
    subtitle: &'static str,
    size: &'static str,
    body: View,
    footer: View,
) -> View {
    let ctx_close = ctx.clone();
    let ctx_close2 = ctx.clone();
    view! {
        <div
            class="modal-backdrop"
            class:hidden=move || {
                let _ = ctx_close2.ver.get();
                ctx_close2.read(|ed| ed.modal != modal)
            }
            on:click=move |_| ctx_close.with(|ed| ed.modal = Modal::None)
        >
            <div class=format!("modal {size}") on:click=move |ev| ev.stop_propagation()>
                <header class="modal-head">
                    <div class="modal-title-block">
                        <h2>{title}</h2>
                        <span class="modal-sub">{subtitle}</span>
                    </div>
                    <button class="modal-close" title="Cerrar" on:click={
                        let ctx = ctx.clone();
                        move |_| ctx.with(|ed| ed.modal = Modal::None)
                    }>{icon("close")}</button>
                </header>
                <div class="modal-body">{body}</div>
                <footer class="modal-foot">{footer}</footer>
            </div>
        </div>
    }
    .into_view()
}

#[component]
pub fn Modals() -> impl IntoView {
    view! {
        <ImportModal/>
        <NewDocModal/>
        <CanvasSizeModal/>
        <AboutModal/>
        <ShortcutsModal/>
    }
}

#[component]
fn ImportModal() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;
    let node = create_node_ref::<html::Canvas>();

    // Registra el lienzo de vista previa; el bucle global lo repinta cuando
    // cambia la versión del editor. Evita efectos reactivos dentro de modales.
    let node_reg = node;
    let ctx_reg = ctx.clone();
    request_animation_frame(move || {
        let node2 = node_reg;
        let ctx2 = ctx_reg.clone();
        request_animation_frame(move || {
            if let Some(canvas) = node2.get() {
                let el: web_sys::HtmlCanvasElement = (*canvas).clone();
                *ctx2.preview_canvas.borrow_mut() = Some(el);
            }
        });
    });

    let ctx_meta = ctx.clone();
    let meta = move || {
        let _ = ver.get();
        ctx_meta.read(|ed| match &ed.source {
            Some(s) => {
                let aspect = s.data.width() as f32 / s.data.height().max(1) as f32;
                let cols = ed.import.columns;
                let rows = (cols as f32 / aspect * ed.doc.aspect).round().max(4.0) as u32;
                format!("{} · {} × {} celdas", s.name, cols, rows)
            }
            None => "Sin imagen".into(),
        })
    };

    let ctx_form = ctx.clone();
    let form = move || {
        let _ = ver.get();
        let (import, is_custom) =
            ctx_form.read(|ed| (ed.import.clone(), ed.import.charset == usize::MAX));
        let ctx_cs = ctx_form.clone();
        let charset_select = view! {
            <label class="ctl ctl-select">
                <span class="ctl-label">Juego de glifos</span>
                <select on:change=move |ev| {
                    let value = event_target_value(&ev);
                    ctx_cs.with(|ed| {
                        ed.import.charset = if value == "custom" {
                            usize::MAX
                        } else {
                            value.parse::<usize>().unwrap_or(0)
                        };
                    });
                }>
                    {CHARSETS.iter().enumerate().map(|(i, c)| {
                        let selected = import.charset == i;
                        view! { <option value=i.to_string() selected=selected>{c.name}</option> }
                    }).collect_view()}
                    <option value="custom" selected=is_custom>"Personalizado…"</option>
                </select>
            </label>
        };
        let custom = if is_custom {
            text_field(&ctx_form, "Glifos", import.custom.clone(), true, |ed, v| {
                ed.import.custom = v
            })
        } else {
            ().into_view()
        };
        let mode_index = ConvertMode::ALL
            .iter()
            .position(|m| *m == import.mode)
            .unwrap_or(0) as i32;
        let dither_index = Dither::ALL
            .iter()
            .position(|d| *d == import.dither)
            .unwrap_or(0) as i32;
        let color_index = ColorMode::ALL
            .iter()
            .position(|c| *c == import.color_mode)
            .unwrap_or(0) as i32;

        view! {
            <div class="import-form">
                {charset_select}
                {custom}
                {select_field(
                    &ctx_form,
                    "Modo",
                    ConvertMode::ALL.iter().enumerate().map(|(i, m)| (m.label(), i as i32)).collect(),
                    mode_index,
                    |ed, v| ed.import.mode = ConvertMode::ALL[v.clamp(0, 4) as usize],
                )}
                <div class="form-note">{import.mode.hint()}</div>
                {select_field(
                    &ctx_form,
                    "Dithering",
                    Dither::ALL.iter().enumerate().map(|(i, d)| (d.label(), i as i32)).collect(),
                    dither_index,
                    |ed, v| ed.import.dither = Dither::ALL[v.clamp(0, 2) as usize],
                )}
                {select_field(
                    &ctx_form,
                    "Color",
                    ColorMode::ALL.iter().enumerate().map(|(i, c)| (c.label(), i as i32)).collect(),
                    color_index,
                    |ed, v| ed.import.color_mode = ColorMode::ALL[v.clamp(0, 4) as usize],
                )}
                {select_field(
                    &ctx_form,
                    "Paleta",
                    PALETTES.iter().enumerate().map(|(i, p)| (p.name, i as i32)).collect(),
                    import.palette as i32,
                    |ed, v| ed.import.palette = v.max(0) as usize,
                )}
                {slider(&ctx_form, "Columnas", import.columns as i32, 40, 320, |ed, v| ed.import.columns = v as u32)}
                <div class="slider-row">
                    {slider(&ctx_form, "Brillo", import.brightness, -100, 100, |ed, v| ed.import.brightness = v)}
                    {slider(&ctx_form, "Contraste", import.contrast, -100, 100, |ed, v| ed.import.contrast = v)}
                </div>
                <div class="slider-row">
                    {slider(&ctx_form, "Saturación", import.saturation, -100, 100, |ed, v| ed.import.saturation = v)}
                    {slider(&ctx_form, "Gamma", import.gamma, 20, 300, |ed, v| ed.import.gamma = v)}
                </div>
                <div class="check-row">
                    {check_box(&ctx_form, "Invertir tonos", import.invert, |ed, v| ed.import.invert = v)}
                    {check_box(&ctx_form, "Quitar fondo", import.remove_bg, |ed, v| ed.import.remove_bg = v)}
                </div>
                {slider(&ctx_form, "Tolerancia de fondo", import.bg_tolerance as i32, 0, 100, |ed, v| ed.import.bg_tolerance = v as u32)}
                <div class="check-row">
                    {color_field(&ctx_form, "Tinta mono", import.mono_fg, |ed, c| ed.import.mono_fg = c)}
                    {color_field(&ctx_form, "Fondo doc", import.bg, |ed, c| ed.import.bg = c)}
                </div>
            </div>
        }
        .into_view()
    };

    let ctx_apply = ctx.clone();
    let apply = move |as_new: bool| {
        let result = ctx_apply.ed.borrow_mut().import_source(as_new);
        match result {
            Ok(()) => {
                ctx_apply.fit();
            }
            Err(e) => ctx_apply.with(|ed| ed.status = e),
        }
    };
    let apply_new = apply.clone();
    let apply_layer = apply.clone();

    let preview_meta = meta.clone();
    let body = view! {
        <div class="import-layout">
            <div class="preview-pane">
                <div class="preview-canvas-wrap">
                    <canvas class="preview-canvas" node_ref=node></canvas>
                </div>
                <div class="preview-meta">{preview_meta}</div>
                <div class="preview-foot">"Vista previa en vivo del motor calibrado"</div>
            </div>
            <div class="form-pane">{form}</div>
        </div>
    }
    .into_view();

    let footer = view! {
        <div class="modal-foot-row">
            <span class="modal-hint">"El documento nuevo reemplaza el actual. Como capa conserva el lienzo."</span>
            <button class="btn" on:click={
                let ctx = ctx.clone();
                move |_| ctx.with(|ed| ed.modal = Modal::None)
            }>"Cancelar"</button>
            <button class="btn" on:click=move |_| apply_layer(false)>"Colocar como capa"</button>
            <button class="btn primary" on:click=move |_| apply_new(true)>
                {icon("sparkles")}
                <span>"Nuevo documento"</span>
            </button>
        </div>
    }
    .into_view();

    shell(
        &ctx,
        Modal::Import,
        "Importar imagen",
        "Motor shape-match · rampa calibrada · selección por contraste",
        "modal-import",
        body,
        footer,
    )
}

#[component]
fn NewDocModal() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let (width, set_width) = create_signal(120i32);
    let (height, set_height) = create_signal(70i32);
    let (name, set_name) = create_signal(String::from("Sin título"));

    let presets: [(i32, i32, &'static str); 4] = [
        (80, 50, "README"),
        (120, 70, "Editor"),
        (160, 90, "HD"),
        (200, 120, "Print"),
    ];

    let ctx_create = ctx.clone();
    let create = move |_| {
        let w = width.get().clamp(8, 400) as usize;
        let h = height.get().clamp(8, 400) as usize;
        let n = name.get();
        ctx_create.with(|ed| {
            ed.new_document(w, h, n);
            ed.modal = Modal::None;
        });
        ctx_create.fit();
    };

    let body = view! {
        <div class="newdoc-body">
            <div class="newdoc-fields">
                <label class="field">
                    <span>"Nombre"</span>
                    <input type="text" prop:value=move || name.get() on:input=move |ev| set_name.set(event_target_value(&ev))/>
                </label>
                <div class="field-row">
                    <label class="field">
                        <span>"Columnas"</span>
                        <input type="number" min="8" max="400" prop:value=move || width.get().to_string()
                            on:input=move |ev| {
                                if let Ok(v) = event_target_value(&ev).parse::<i32>() { set_width.set(v); }
                            }/>
                    </label>
                    <label class="field">
                        <span>"Filas"</span>
                        <input type="number" min="8" max="400" prop:value=move || height.get().to_string()
                            on:input=move |ev| {
                                if let Ok(v) = event_target_value(&ev).parse::<i32>() { set_height.set(v); }
                            }/>
                    </label>
                </div>
                <div class="preset-row">
                    {presets.into_iter().map(|(w, h, label)| {
                        let set_w = set_width;
                        let set_h = set_height;
                        view! {
                            <button class="preset" on:click=move |_| { set_w.set(w); set_h.set(h); }>
                                <span class="preset-name">{label}</span>
                                <span class="preset-size">{format!("{w}×{h}")}</span>
                            </button>
                        }
                    }).collect_view()}
                </div>
            </div>
            <div class="newdoc-preview">
                <div class="newdoc-grid"></div>
                <span class="newdoc-tag">{move || format!("{} × {} celdas", width.get(), height.get())}</span>
            </div>
        </div>
    }
    .into_view();

    let footer = view! {
        <div class="modal-foot-row">
            <span class="modal-hint">"El fondo se puede cambiar en Ajustes → Documento."</span>
            <button class="btn" on:click={
                let ctx = ctx.clone();
                move |_| ctx.with(|ed| ed.modal = Modal::None)
            }>"Cancelar"</button>
            <button class="btn primary" on:click=create>"Crear documento"</button>
        </div>
    }
    .into_view();

    shell(
        &ctx,
        Modal::NewDoc,
        "Nuevo documento",
        "Lienzo ASCII · elige el tamaño en celdas",
        "modal-small",
        body,
        footer,
    )
}

#[component]
fn CanvasSizeModal() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let initial = ctx.read(|ed| (ed.doc.width as i32, ed.doc.height as i32));
    let (width, set_width) = create_signal(initial.0);
    let (height, set_height) = create_signal(initial.1);
    let ctx_apply = ctx.clone();
    let apply = move |_| {
        let w = width.get().clamp(8, 400) as usize;
        let h = height.get().clamp(8, 400) as usize;
        ctx_apply.with(|ed| {
            ed.resize_canvas(w, h);
            ed.modal = Modal::None;
        });
        ctx_apply.fit();
    };

    let body = view! {
        <div class="newdoc-body">
            <div class="newdoc-fields">
                <div class="field-row">
                    <label class="field">
                        <span>"Columnas"</span>
                        <input type="number" min="8" max="400" prop:value=move || width.get().to_string()
                            on:input=move |ev| { if let Ok(v) = event_target_value(&ev).parse::<i32>() { set_width.set(v); } }/>
                    </label>
                    <label class="field">
                        <span>"Filas"</span>
                        <input type="number" min="8" max="400" prop:value=move || height.get().to_string()
                            on:input=move |ev| { if let Ok(v) = event_target_value(&ev).parse::<i32>() { set_height.set(v); } }/>
                    </label>
                </div>
                <div class="form-note">"Recortar conserva la esquina superior izquierda; ampliar rellena con celdas vacías."</div>
            </div>
        </div>
    }
    .into_view();

    let footer = view! {
        <div class="modal-foot-row">
            <button class="btn" on:click={
                let ctx = ctx.clone();
                move |_| ctx.with(|ed| ed.modal = Modal::None)
            }>"Cancelar"</button>
            <button class="btn primary" on:click=apply>"Aplicar tamaño"</button>
        </div>
    }
    .into_view();

    shell(
        &ctx,
        Modal::CanvasSize,
        "Tamaño del lienzo",
        "Redimensiona todas las capas",
        "modal-small",
        body,
        footer,
    )
}

#[component]
fn AboutModal() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let body = view! {
        <div class="about">
            <pre class="about-logo">{crate::icons::logo_ascii()}</pre>
            <div class="about-version">"Versión 3.0.0 · edición profesional"</div>
            <p class="about-text">
                "ASCII Studio convierte imagen en arte ASCII editable celda a celda. El motor rasteriza cada glifo con la fuente real, mide su tinta y elige la forma que mejor encaja con la imagen."
            </p>
            <div class="about-grid">
                <div><span class="about-key">"Motor"</span><span>"Rust + WebAssembly"</span></div>
                <div><span class="about-key">"Interfaz"</span><span>"Leptos CSR + Canvas2D"</span></div>
                <div><span class="about-key">"Fuente"</span><span>"JetBrains Mono"</span></div>
                <div><span class="about-key">"Formatos"</span><span>"PNG · SVG · HTML · ANSI · TXT"</span></div>
            </div>
            <p class="about-foot">"Parte de la suite Infernal Studio. Hecho para durar."</p>
        </div>
    }
    .into_view();
    let footer = view! {
        <div class="modal-foot-row">
            <span class="modal-hint">"© 2026 Infernal Corp"</span>
            <button class="btn primary" on:click={
                let ctx = ctx.clone();
                move |_| ctx.with(|ed| ed.modal = Modal::None)
            }>"Cerrar"</button>
        </div>
    }
    .into_view();
    shell(
        &ctx,
        Modal::About,
        "Acerca de ASCII Studio",
        "Un editor, no un conversor",
        "modal-small",
        body,
        footer,
    )
}

#[component]
fn ShortcutsModal() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let rows: [(&str, &str); 22] = [
        ("V / B / E", "Mover · lápiz · borrador"),
        ("G / R", "Relleno · degradado"),
        ("T / U", "Texto · formas"),
        ("M / L", "Selección rectangular · lazo"),
        ("W / O", "Varita mágica · selección de objeto"),
        ("I / H / Z", "Cuentagotas · mano · zoom"),
        ("Espacio + arrastrar", "Mover la vista"),
        ("Rueda", "Zoom centrado en el cursor"),
        ("Ctrl+Z / Ctrl+Y", "Deshacer · rehacer"),
        ("Ctrl+A / Ctrl+D", "Seleccionar todo · deseleccionar"),
        ("Ctrl+C / X / V", "Copiar · cortar · pegar capa"),
        ("Supr", "Borrar selección"),
        ("Ctrl+Shift+N", "Nueva capa"),
        ("Ctrl+J", "Duplicar capa"),
        ("Ctrl+M", "Fusionar hacia abajo"),
        ("Ctrl+] / [", "Subir · bajar capa"),
        ("[ / ]", "Grosor del pincel"),
        ("+ / −", "Acercar · alejar"),
        ("Ctrl+0 / Ctrl+1", "Ajustar · 100%"),
        ("Ctrl+O / Ctrl+S", "Abrir imagen · guardar proyecto"),
        ("Ctrl+E", "Exportar PNG"),
        ("Esc", "Cerrar modal o cancelar selección"),
    ];
    let body = view! {
        <div class="shortcuts">
            <div class="shortcut-head">
                <span>"Atajo"</span>
                <span>"Acción"</span>
            </div>
            {rows.into_iter().map(|(key, action)| view! {
                <div class="shortcut-row">
                    <span class="shortcut-key">{key}</span>
                    <span class="shortcut-action">{action}</span>
                </div>
            }).collect_view()}
        </div>
    }
    .into_view();
    let footer = view! {
        <div class="modal-foot-row">
            <span class="modal-hint">"Los atajos no se activan mientras escribes en un campo."</span>
            <button class="btn primary" on:click={
                let ctx = ctx.clone();
                move |_| ctx.with(|ed| ed.modal = Modal::None)
            }>"Entendido"</button>
        </div>
    }
    .into_view();
    shell(
        &ctx,
        Modal::Shortcuts,
        "Atajos de teclado",
        "Flujo de trabajo tipo Photoshop",
        "modal-shortcuts",
        body,
        footer,
    )
}
