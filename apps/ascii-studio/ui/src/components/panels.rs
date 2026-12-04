//! Paneles laterales: capas, ajustes, historial y exportación.

use leptos::*;

use crate::actions::{self, Command};
use crate::components::{check_box, color_field, icon, select_field, slider, text_field};
use crate::editor::{Ctx, PanelTab};
use crate::engine::{ColorMode, ConvertMode, Dither, CHARSETS, PALETTES};
use crate::model::Blend;

fn tab_button(ctx: &Ctx, tab: PanelTab, label: &'static str, icon_name: &'static str) -> View {
    let ctx2 = ctx.clone();
    let ctx3 = ctx.clone();
    view! {
        <button
            class="panel-tab"
            class:active=move || {
                let _ = ctx3.ver.get();
                ctx3.read(|ed| ed.panel == tab)
            }
            on:click=move |_| ctx2.with(|ed| ed.panel = tab)
        >
            {icon(icon_name)}
            <span>{label}</span>
        </button>
    }
    .into_view()
}

#[component]
pub fn SidePanels() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;
    let ctx_body = ctx.clone();

    view! {
        <aside class="panels">
            <div class="panel-tabs">
                {tab_button(&ctx, PanelTab::Layers, "Capas", "layers")}
                {tab_button(&ctx, PanelTab::Adjust, "Ajustes", "sliders")}
                {tab_button(&ctx, PanelTab::History, "Historial", "history")}
                {tab_button(&ctx, PanelTab::Export, "Exportar", "download")}
            </div>
            <div class="panel-scroll">
                {move || {
                    let _ = ver.get();
                    match ctx_body.read(|ed| ed.panel) {
                        PanelTab::Layers => view! { <LayersPanel/> }.into_view(),
                        PanelTab::Adjust => view! { <AdjustPanel/> }.into_view(),
                        PanelTab::History => view! { <HistoryPanel/> }.into_view(),
                        PanelTab::Export => view! { <ExportPanel/> }.into_view(),
                    }
                }}
            </div>
            <div class="panel-footer">
                <span class="panel-footer-dot"></span>
                <span>{move || {
                    let _ = ver.get();
                    ctx.read(|ed| ed.status.clone())
                }}</span>
            </div>
        </aside>
    }
}

#[component]
fn LayerThumb(index: usize) -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let _ = ctx.ver.get();
    let (cells, opacity) = ctx.read(|ed| {
        let Some(layer) = ed.doc.layers.get(index) else {
            return (Vec::new(), 1.0f32);
        };
        let cols = 22usize;
        let rows = 15usize;
        let mut out = Vec::new();
        for y in 0..rows {
            for x in 0..cols {
                let sx = x * ed.doc.width / cols;
                let sy = y * ed.doc.height / rows;
                let c = layer.at(
                    sx.min(ed.doc.width - 1),
                    sy.min(ed.doc.height - 1),
                    ed.doc.width,
                );
                if c.a > 0 || c.ba > 0 {
                    out.push((x, y, if c.a > 0 { c.fg } else { c.bg }, c.a.max(c.ba)));
                }
            }
        }
        (out, layer.opacity)
    });
    let rects = cells
        .into_iter()
        .map(|(x, y, fg, a)| {
            view! {
                <rect
                    x=x.to_string()
                    y=y.to_string()
                    width="1.02"
                    height="1.02"
                    fill=crate::engine::hex(fg)
                    opacity=format!("{:.2}", (a as f32 / 255.0) * opacity)
                />
            }
        })
        .collect_view();
    view! {
        <svg class="layer-thumb" viewBox="0 0 22 15" preserveAspectRatio="none">
            {rects}
        </svg>
    }
}

#[component]
fn LayersPanel() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;

    let ctx_list = ctx.clone();
    let list = move || {
        let _ = ver.get();
        let rows = ctx_list.read(|ed| {
            let rows: Vec<(usize, String, bool, bool, f32, Blend)> = ed
                .doc
                .layers
                .iter()
                .enumerate()
                .map(|(i, l)| (i, l.name.clone(), l.visible, l.locked, l.opacity, l.blend))
                .collect();
            rows
        });
        rows.into_iter()
            .rev()
            .map(|(i, name, visible, locked, opacity, blend)| {
                let ctx_row = ctx_list.clone();
                let ctx_row_class = ctx_row.clone();
                let name_cb = name.clone();
                let ctx_eye = ctx_list.clone();
                let ctx_lock = ctx_list.clone();
                let ctx_ver = ver;
                let ctx_name = ctx_list.clone();
                view! {
                    <div
                        class="layer-row"
                        class:active=move || {
                            let _ = ctx_ver.get();
                            ctx_row_class.read(|ed| ed.doc.active == i)
                        }
                        on:click=move |_| ctx_row.with(|ed| ed.doc.active = i)
                    >
                        <button
                            class="layer-icon-btn"
                            title=if visible { "Ocultar capa" } else { "Mostrar capa" }
                            on:click=move |ev| {
                                ev.stop_propagation();
                                actions::set_layer_visibility(&ctx_eye, i, !visible);
                            }
                        >
                            {if visible { icon("eye") } else { icon("eye-off") }}
                        </button>
                        <LayerThumb index=i/>
                        <div class="layer-info">
                            <span
                                class="layer-name"
                                on:dblclick=move |ev| {
                                    ev.stop_propagation();
                                    if let Some(win) = web_sys::window() {
                                        if let Ok(Some(new_name)) = win.prompt_with_message_and_default("Nombre de la capa", &name_cb) {
                                            let trimmed = new_name.trim().to_string();
                                            if !trimmed.is_empty() {
                                                ctx_name.with(|ed| {
                                                    if let Some(l) = ed.doc.layers.get_mut(i) { l.name = trimmed; }
                                                });
                                            }
                                        }
                                    }
                                }
                            >{name}</span>
                            <span class="layer-sub">{format!("{} · {:.0}%", blend.label(), opacity * 100.0)}</span>
                        </div>
                        <button
                            class="layer-icon-btn"
                            title=if locked { "Desbloquear" } else { "Bloquear" }
                            on:click=move |ev| {
                                ev.stop_propagation();
                                actions::set_layer_locked(&ctx_lock, i, !locked);
                            }
                        >
                            {if locked { icon("lock") } else { icon("unlock") }}
                        </button>
                    </div>
                }
            })
            .collect_view()
    };

    let ctx_controls = ctx.clone();
    let controls = move || {
        let _ = ver.get();
        let (active, name, blend, opacity, count) = ctx_controls.read(|ed| {
            let l = ed.doc.active_layer();
            (
                ed.doc.active,
                l.map(|l| l.name.clone()).unwrap_or_default(),
                l.map(|l| l.blend).unwrap_or(Blend::Normal),
                l.map(|l| l.opacity).unwrap_or(1.0),
                ed.doc.layers.len(),
            )
        });
        let ctx_blend = ctx_controls.clone();
        let ctx_opacity = ctx_controls.clone();
        view! {
            <div class="panel-section">
                <div class="section-head">
                    <span>"Capa activa"</span>
                    <span class="section-meta">{format!("{} / {}", active + 1, count)}</span>
                </div>
                <div class="section-name">{name}</div>
                <label class="ctl ctl-select">
                    <span class="ctl-label">Mezcla</span>
                    <select on:change=move |ev| {
                        if let Ok(v) = event_target_value(&ev).parse::<usize>() {
                            if let Some(b) = Blend::ALL.get(v) {
                                ctx_blend.with(|ed| {
                                    if let Some(l) = ed.doc.active_layer_mut() { l.blend = *b; }
                                });
                            }
                        }
                    }>
                        {Blend::ALL.into_iter().enumerate().map(|(i, b)| view! {
                            <option value=i.to_string() selected=b == blend>{b.label()}</option>
                        }).collect_view()}
                    </select>
                </label>
                <label class="ctl ctl-slider">
                    <span class="ctl-label">Opacidad</span>
                    <input
                        type="range"
                        min="0"
                        max="100"
                        prop:value=format!("{:.0}", opacity * 100.0)
                        on:input=move |ev| {
                            if let Ok(v) = event_target_value(&ev).parse::<f32>() {
                                ctx_opacity.with(|ed| {
                                    if let Some(l) = ed.doc.active_layer_mut() { l.opacity = (v / 100.0).clamp(0.0, 1.0); }
                                });
                            }
                        }
                    />
                    <span class="ctl-value">{format!("{:.0}%", opacity * 100.0)}</span>
                </label>
            </div>
        }
    };

    view! {
        <div class="panel-content">
            <div class="layers-toolbar">
                {crate::components::icon_button("plus", "Nueva capa", Command::NewLayer, &ctx)}
                {crate::components::icon_button("copy", "Duplicar capa", Command::DuplicateLayer, &ctx)}
                {crate::components::icon_button("trash", "Eliminar capa", Command::DeleteLayer, &ctx)}
                {crate::components::icon_button("merge", "Fusionar hacia abajo", Command::MergeDown, &ctx)}
                {crate::components::icon_button("flatten", "Aplanar", Command::Flatten, &ctx)}
                {crate::components::icon_button("up", "Subir capa", Command::LayerUp, &ctx)}
                {crate::components::icon_button("down", "Bajar capa", Command::LayerDown, &ctx)}
            </div>
            <div class="layer-list">{list}</div>
            {controls}
        </div>
    }
}

#[component]
fn AdjustPanel() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;
    let ctx_info = ctx.clone();
    let source_info = move || {
        let _ = ver.get();
        ctx_info.read(|ed| match &ed.source {
            Some(s) => format!("{} · {}×{} px", s.name, s.data.width(), s.data.height()),
            None => "Sin imagen fuente. La reconversión no está disponible.".into(),
        })
    };

    let ctx_sel = ctx.clone();
    let charset_options = move || {
        let _ = ver.get();
        let current = ctx_sel.read(|ed| ed.import.charset);
        let mut options: Vec<View> = CHARSETS
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let selected = i == current;
                view! {
                    <option value=i.to_string() selected=selected>{c.name}</option>
                }
                .into_view()
            })
            .collect();
        options.push(
            view! { <option value="custom" selected=current == usize::MAX>"Personalizado…"</option> }
                .into_view(),
        );
        options
    };

    let ctx_charset = ctx.clone();
    let change_charset = move |ev: web_sys::Event| {
        let value = event_target_value(&ev);
        ctx_charset.with(|ed| {
            if value == "custom" {
                ed.import.charset = usize::MAX;
            } else if let Ok(v) = value.parse::<usize>() {
                ed.import.charset = v;
            }
        });
    };

    let ctx_custom = ctx.clone();
    let custom = move || {
        let _ = ver.get();
        let (is_custom, text) =
            ctx_custom.read(|ed| (ed.import.charset == usize::MAX, ed.import.custom.clone()));
        if is_custom {
            view! {
                {text_field(&ctx_custom, "Glifos", text, true, |ed, v| ed.import.custom = v)}
            }
            .into_view()
        } else {
            ().into_view()
        }
    };

    let ctx_doc = ctx.clone();
    let doc_info = move || {
        let _ = ver.get();
        ctx_doc.read(|ed| {
            format!(
                "{} × {} celdas · {} capas",
                ed.doc.width,
                ed.doc.height,
                ed.doc.layers.len()
            )
        })
    };

    view! {
        <div class="panel-content">
            <div class="panel-section">
                <div class="section-head"><span>"Fuente"</span></div>
                <div class="section-note">{source_info}</div>
                <div class="btn-row">
                    <button class="btn small" on:click={
                        let ctx = ctx.clone();
                        move |_| actions::exec(&ctx, Command::ImportSettings)
                    }>"Ajustes…"</button>
                    <button class="btn small" on:click={
                        let ctx = ctx.clone();
                        move |_| actions::exec(&ctx, Command::Reconvert)
                    }>"Reconvertir"</button>
                </div>
            </div>

            <div class="panel-section">
                <div class="section-head"><span>"Motor de conversión"</span></div>
                <label class="ctl ctl-select">
                    <span class="ctl-label">Juego de glifos</span>
                    <select on:change=change_charset>{charset_options}</select>
                </label>
                {custom}
                {select_field(
                    &ctx,
                    "Modo",
                    ConvertMode::ALL.iter().enumerate().map(|(i, m)| (m.label(), i as i32)).collect(),
                    ConvertMode::ALL.iter().position(|m| *m == ctx.read(|ed| ed.import.mode)).unwrap_or(0) as i32,
                    |ed, v| ed.import.mode = ConvertMode::ALL[v.clamp(0, 4) as usize],
                )}
                {select_field(
                    &ctx,
                    "Dithering",
                    Dither::ALL.iter().enumerate().map(|(i, d)| (d.label(), i as i32)).collect(),
                    Dither::ALL.iter().position(|d| *d == ctx.read(|ed| ed.import.dither)).unwrap_or(0) as i32,
                    |ed, v| ed.import.dither = Dither::ALL[v.clamp(0, 2) as usize],
                )}
                {select_field(
                    &ctx,
                    "Color",
                    ColorMode::ALL.iter().enumerate().map(|(i, c)| (c.label(), i as i32)).collect(),
                    ColorMode::ALL.iter().position(|c| *c == ctx.read(|ed| ed.import.color_mode)).unwrap_or(0) as i32,
                    |ed, v| ed.import.color_mode = ColorMode::ALL[v.clamp(0, 4) as usize],
                )}
                {select_field(
                    &ctx,
                    "Paleta",
                    PALETTES.iter().enumerate().map(|(i, p)| (p.name, i as i32)).collect(),
                    ctx.read(|ed| ed.import.palette as i32),
                    |ed, v| ed.import.palette = v.max(0) as usize,
                )}
                {slider(&ctx, "Columnas", ctx.read(|ed| ed.import.columns as i32), 40, 320, |ed, v| ed.import.columns = v as u32)}
                {slider(&ctx, "Brillo", ctx.read(|ed| ed.import.brightness), -100, 100, |ed, v| ed.import.brightness = v)}
                {slider(&ctx, "Contraste", ctx.read(|ed| ed.import.contrast), -100, 100, |ed, v| ed.import.contrast = v)}
                {slider(&ctx, "Saturación", ctx.read(|ed| ed.import.saturation), -100, 100, |ed, v| ed.import.saturation = v)}
                {slider(&ctx, "Gamma", ctx.read(|ed| ed.import.gamma), 20, 300, |ed, v| ed.import.gamma = v)}
                {check_box(&ctx, "Invertir tonos", ctx.read(|ed| ed.import.invert), |ed, v| ed.import.invert = v)}
                {check_box(&ctx, "Quitar fondo", ctx.read(|ed| ed.import.remove_bg), |ed, v| ed.import.remove_bg = v)}
                {slider(&ctx, "Tolerancia de fondo", ctx.read(|ed| ed.import.bg_tolerance as i32), 0, 100, |ed, v| ed.import.bg_tolerance = v as u32)}
            </div>

            <div class="panel-section">
                <div class="section-head"><span>"Documento"</span></div>
                <div class="section-note">{doc_info}</div>
                {text_field(&ctx, "Nombre", ctx.read(|ed| ed.doc.name.clone()), true, |ed, v| ed.doc.name = v)}
                {color_field(&ctx, "Fondo", ctx.read(|ed| ed.doc.bg), |ed, c| ed.doc.bg = c)}
                <label class="ctl ctl-slider">
                    <span class="ctl-label">Aspecto</span>
                    <input
                        type="range"
                        min="50"
                        max="100"
                        prop:value=format!("{:.0}", ctx.read(|ed| ed.doc.aspect) * 100.0)
                        on:input={
                            let ctx = ctx.clone();
                            move |ev| {
                                if let Ok(v) = event_target_value(&ev).parse::<f32>() {
                                    ctx.with(|ed| ed.doc.aspect = (v / 100.0).clamp(0.5, 1.0));
                                }
                            }
                        }
                    />
                    <span class="ctl-value">{format!("{:.0}%", ctx.read(|ed| ed.doc.aspect) * 100.0)}</span>
                </label>
                <button class="btn small full" on:click={
                    let ctx = ctx.clone();
                    move |_| actions::exec(&ctx, Command::ResizeCanvas)
                }>"Tamaño del lienzo…"</button>
            </div>
        </div>
    }
}

#[component]
fn HistoryPanel() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;
    let ctx_list = ctx.clone();
    let list = move || {
        let _ = ver.get();
        let (undo, redo) = ctx_list.read(|ed| (ed.history.undo_labels(), ed.history.redo_labels()));
        let ctx_u = ctx_list.clone();
        let ctx_r = ctx_list.clone();
        view! {
            <div class="panel-content">
                <div class="panel-section">
                    <div class="section-head"><span>"Deshacer"</span><span class="section-meta">{undo.len()}</span></div>
                    <div class="history-list">
                        {if undo.is_empty() {
                            view! { <div class="empty-note">"Aún no hay pasos."</div> }.into_view()
                        } else {
                            undo.into_iter().enumerate().map(|(i, label)| {
                                let ctx = ctx_u.clone();
                                view! {
                                    <button class="history-item" on:click=move |_| {
                                        ctx.with(|ed| {
                                            for _ in 0..=i {
                                                ed.undo();
                                            }
                                        });
                                    }>
                                        {icon("undo")}
                                        <span>{label}</span>
                                    </button>
                                }
                            }).collect_view().into_view()
                        }}
                    </div>
                </div>
                <div class="panel-section">
                    <div class="section-head"><span>"Rehacer"</span><span class="section-meta">{redo.len()}</span></div>
                    <div class="history-list">
                        {if redo.is_empty() {
                            view! { <div class="empty-note">"Nada que rehacer."</div> }.into_view()
                        } else {
                            redo.into_iter().enumerate().map(|(i, label)| {
                                let ctx = ctx_r.clone();
                                view! {
                                    <button class="history-item" on:click=move |_| {
                                        ctx.with(|ed| {
                                            for _ in 0..=i {
                                                ed.redo();
                                            }
                                        });
                                    }>
                                        {icon("redo")}
                                        <span>{label}</span>
                                    </button>
                                }
                            }).collect_view().into_view()
                        }}
                    </div>
                </div>
            </div>
        }
    };
    view! { {list} }
}

#[component]
fn ExportPanel() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;
    let ctx_scale = ctx.clone();
    let current_scale = ctx_scale.read(|ed| ed.export_scale);
    let ctx_info = ctx.clone();
    let info = move || {
        let _ = ver.get();
        ctx_info.read(|ed| {
            let w = ed.doc.width as u32 * crate::engine::GW as u32 * ed.export_scale;
            let h = ed.doc.height as u32 * crate::engine::GH as u32 * ed.export_scale;
            format!("{w} × {h} px · {:.1} MP", w as f32 * h as f32 / 1_000_000.0)
        })
    };

    view! {
        <div class="panel-content">
            <div class="panel-section">
                <div class="section-head"><span>"Imagen"</span></div>
                <label class="ctl ctl-select">
                    <span class="ctl-label">Escala</span>
                    <select on:change={
                        let ctx_scale = ctx_scale.clone();
                        move |ev| {
                            if let Ok(v) = event_target_value(&ev).parse::<u32>() {
                                ctx_scale.with(|ed| ed.export_scale = v.clamp(1, 6));
                            }
                        }
                    }>
                        {[1u32, 2, 3, 4, 6].into_iter().map(|s| {
                            let selected = current_scale == s;
                            view! { <option value=s.to_string() selected=selected>{format!("{s}x")}</option> }
                        }).collect_view()}
                    </select>
                </label>
                {check_box(&ctx, "Fondo transparente", ctx.read(|ed| ed.export_transparent), |ed, v| ed.export_transparent = v)}
                <div class="section-note">{info}</div>
                <button class="btn primary full" on:click={
                    let ctx = ctx.clone();
                    move |_| actions::exec(&ctx, Command::ExportPng)
                }>
                    {icon("download")}
                    <span>"Exportar PNG"</span>
                </button>
            </div>
            <div class="panel-section">
                <div class="section-head"><span>"Formatos"</span></div>
                <div class="export-grid">
                    <button class="btn small" on:click={
                        let ctx = ctx.clone();
                        move |_| actions::exec(&ctx, Command::ExportTxt)
                    }>"TXT"</button>
                    <button class="btn small" on:click={
                        let ctx = ctx.clone();
                        move |_| actions::exec(&ctx, Command::ExportHtml)
                    }>"HTML"</button>
                    <button class="btn small" on:click={
                        let ctx = ctx.clone();
                        move |_| actions::exec(&ctx, Command::ExportSvg)
                    }>"SVG"</button>
                    <button class="btn small" on:click={
                        let ctx = ctx.clone();
                        move |_| actions::exec(&ctx, Command::ExportAnsi)
                    }>"ANSI"</button>
                </div>
                <button class="btn small full" on:click={
                    let ctx = ctx.clone();
                    move |_| actions::exec(&ctx, Command::CopyAscii)
                }>"Copiar ASCII"</button>
                <button class="btn small full" on:click={
                    let ctx = ctx.clone();
                    move |_| actions::exec(&ctx, Command::SaveProject)
                }>"Guardar proyecto .ascs.json"</button>
            </div>
            <div class="panel-section">
                <div class="section-head"><span>"Consejos"</span></div>
                <div class="section-note">
                    "Para GitHub usa 80–120 columnas. Para terminal, desactiva el fondo y exporta ANSI. El PNG se genera a 8×12 px por celda."
                </div>
            </div>
        </div>
    }
}
