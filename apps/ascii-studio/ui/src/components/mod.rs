//! Componentes de la interfaz.

pub mod menu;
pub mod modals;
pub mod options;
pub mod panels;
pub mod status;
pub mod toolbox;
pub mod workspace;

use leptos::*;

use crate::actions::{self, Command};
use crate::editor::{Ctx, Editor};
use crate::engine;
use crate::icons;
use crate::model::Rgb;

pub fn icon(name: &str) -> View {
    let markup = icons::svg(name);
    view! { <span class="ico" inner_html=markup></span> }.into_view()
}

pub fn sep() -> View {
    view! { <div class="menu-sep"></div> }.into_view()
}

pub fn slider(
    ctx: &Ctx,
    label: &'static str,
    value: i32,
    min: i32,
    max: i32,
    set: fn(&mut Editor, i32),
) -> View {
    let ctx2 = ctx.clone();
    view! {
        <label class="ctl ctl-slider" title=label>
            <span class="ctl-label">{label}</span>
            <input
                type="range"
                min=min
                max=max
                prop:value=value.to_string()
                on:input=move |ev| {
                    if let Ok(v) = event_target_value(&ev).parse::<i32>() {
                        ctx2.with(|ed| set(ed, v));
                    }
                }
            />
            <span class="ctl-value">{value}</span>
        </label>
    }
    .into_view()
}

pub fn check_box(
    ctx: &Ctx,
    label: &'static str,
    checked: bool,
    set: fn(&mut Editor, bool),
) -> View {
    let ctx2 = ctx.clone();
    view! {
        <label class="ctl ctl-check" title=label>
            <input
                type="checkbox"
                prop:checked=checked
                on:change=move |ev| {
                    let v = event_target_checked(&ev);
                    ctx2.with(|ed| set(ed, v));
                }
            />
            <span>{label}</span>
        </label>
    }
    .into_view()
}

pub fn color_field(ctx: &Ctx, label: &'static str, color: Rgb, set: fn(&mut Editor, Rgb)) -> View {
    let ctx2 = ctx.clone();
    let hex = engine::hex(color);
    view! {
        <label class="ctl ctl-color" title=label>
            <span class="ctl-label">{label}</span>
            <span class="color-chip" style=format!("background:{hex}")>
                <input
                    type="color"
                    prop:value=hex
                    on:input=move |ev| {
                        if let Some(c) = engine::parse_hex(&event_target_value(&ev)) {
                            ctx2.with(|ed| set(ed, c));
                        }
                    }
                />
            </span>
        </label>
    }
    .into_view()
}

pub fn select_field(
    ctx: &Ctx,
    label: &'static str,
    options: Vec<(&'static str, i32)>,
    current: i32,
    set: fn(&mut Editor, i32),
) -> View {
    let ctx2 = ctx.clone();
    view! {
        <label class="ctl ctl-select" title=label>
            <span class="ctl-label">{label}</span>
            <select on:change=move |ev| {
                if let Ok(v) = event_target_value(&ev).parse::<i32>() {
                    ctx2.with(|ed| set(ed, v));
                }
            }>
                {options.into_iter().map(|(name, value)| view! {
                    <option value=value.to_string() selected=value == current>{name}</option>
                }).collect_view()}
            </select>
        </label>
    }
    .into_view()
}

pub fn text_field(
    ctx: &Ctx,
    label: &'static str,
    value: String,
    wide: bool,
    set: fn(&mut Editor, String),
) -> View {
    let ctx2 = ctx.clone();
    view! {
        <label class="ctl ctl-text" class:wide=wide title=label>
            <span class="ctl-label">{label}</span>
            <input
                type="text"
                prop:value=value
                on:input=move |ev| {
                    let v = event_target_value(&ev);
                    ctx2.with(|ed| set(ed, v));
                }
            />
        </label>
    }
    .into_view()
}

pub fn char_field(ctx: &Ctx, value: char) -> View {
    let ctx2 = ctx.clone();
    view! {
        <label class="ctl ctl-char" title="Carácter a pintar">
            <span class="ctl-label">Carácter</span>
            <input
                class="char-input"
                type="text"
                maxlength="1"
                prop:value=value.to_string()
                on:input=move |ev| {
                    let text = event_target_value(&ev);
                    if let Some(c) = text.chars().next() {
                        ctx2.with(|ed| ed.opts.ch = c);
                    }
                }
            />
        </label>
    }
    .into_view()
}

pub fn icon_button(icon_name: &'static str, title: &'static str, cmd: Command, ctx: &Ctx) -> View {
    let ctx2 = ctx.clone();
    view! {
        <button class="mini-btn" title=title on:click=move |_| actions::exec(&ctx2, cmd)>
            {icon(icon_name)}
        </button>
    }
    .into_view()
}
