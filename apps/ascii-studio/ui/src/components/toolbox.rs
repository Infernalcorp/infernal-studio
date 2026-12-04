//! Caja de herramientas vertical con atajos y muestras de color.

use leptos::*;

use crate::components::icon;
use crate::editor::Ctx;
use crate::engine;
use crate::tools::Tool;

#[component]
pub fn Toolbox() -> impl IntoView {
    let ctx = use_context::<Ctx>().expect("ctx");
    let ver = ctx.ver;

    let groups: Vec<Vec<Tool>> = vec![
        vec![Tool::Move],
        vec![
            Tool::Pencil,
            Tool::Eraser,
            Tool::Fill,
            Tool::Gradient,
            Tool::Text,
            Tool::Shape,
        ],
        vec![Tool::RectSelect, Tool::Lasso, Tool::Wand, Tool::Object],
        vec![Tool::Eyedropper],
        vec![Tool::Hand, Tool::Zoom],
    ];

    let buttons = groups
        .into_iter()
        .enumerate()
        .map(|(gi, group)| {
            let ctx_click = ctx.clone();
            let ctx_state = ctx.clone();
            let tools = group
                .into_iter()
                .map(|tool| {
                    let ctx_click = ctx_click.clone();
                    let ctx_state = ctx_state.clone();
                    view! {
                        <button
                            class="tool-btn"
                            class:active=move || {
                                let _ = ver.get();
                                ctx_state.read(|ed| ed.tool == tool)
                            }
                            title=format!("{} ({})", tool.label(), tool.shortcut())
                            on:click=move |_| {
                                ctx_click.with(|ed| {
                                    ed.tool = tool;
                                    ed.status = format!("{} ({})", tool.label(), tool.shortcut());
                                });
                            }
                        >
                            {icon(tool.icon())}
                            <span class="tool-key">{tool.shortcut()}</span>
                        </button>
                    }
                })
                .collect_view();
            let sep = if gi > 0 {
                view! { <div class="tool-sep"></div> }.into_view()
            } else {
                ().into_view()
            };
            view! { <div class="tool-group">{sep}{tools}</div> }.into_view()
        })
        .collect_view();

    let ctx_colors = ctx.clone();
    let colors = move || {
        let _ = ver.get();
        let (fg, bg) = ctx_colors.read(|ed| (ed.opts.fg, ed.opts.bg));
        let fg_hex = engine::hex(fg);
        let bg_hex = engine::hex(bg);
        let ctx_fg = ctx_colors.clone();
        let ctx_bg = ctx_colors.clone();
        let ctx_swap = ctx_colors.clone();
        view! {
            <div class="swatches">
                <label class="swatch swatch-fg" style=format!("background:{fg_hex}") title="Color de tinta">
                    <input
                        type="color"
                        prop:value=fg_hex
                        on:input=move |ev| {
                            if let Some(c) = engine::parse_hex(&event_target_value(&ev)) {
                                ctx_fg.with(|ed| ed.opts.fg = c);
                            }
                        }
                    />
                </label>
                <label class="swatch swatch-bg" style=format!("background:{bg_hex}") title="Color secundario / fondo">
                    <input
                        type="color"
                        prop:value=bg_hex
                        on:input=move |ev| {
                            if let Some(c) = engine::parse_hex(&event_target_value(&ev)) {
                                ctx_bg.with(|ed| ed.opts.bg = c);
                            }
                        }
                    />
                </label>
                <button
                    class="swap-btn"
                    title="Intercambiar colores (X)"
                    on:click=move |_| {
                        ctx_swap.with(|ed| std::mem::swap(&mut ed.opts.fg, &mut ed.opts.bg));
                    }
                >
                    "⇄"
                </button>
            </div>
        }
        .into_view()
    };

    view! {
        <aside class="toolbox">
            {buttons}
            <div class="toolbox-fill"></div>
            {colors}
        </aside>
    }
}
