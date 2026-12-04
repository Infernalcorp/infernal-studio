//! Componentes visuales del launcher.

use leptos::html;
use leptos::*;

use crate::api;
use crate::ctx::{app_ctx, Confirm, Ctx, ToastKind};
use crate::icons::{BrandMark, Icon};
use crate::models::*;

/// Traduce la clave de icono del manifiesto a un icono vectorial integrado.
fn app_icon(key: &str) -> &'static str {
    match key {
        "video" => "video",
        "camera" => "camera",
        "image" => "image",
        "audio" | "music" => "music",
        "vector" => "pen-tool",
        "cad" => "ruler",
        "code" => "code",
        "terminal" => "terminal",
        "sparkles" => "sparkles",
        _ => "solid-diamond",
    }
}

fn phase_label(phase: &str) -> &'static str {
    match phase {
        "queued" => "EN COLA",
        "download" => "DESCARGANDO",
        "publish" => "INSTALANDO",
        "done" => "COMPLETADO",
        "error" => "ERROR",
        "cancelled" => "CANCELADO",
        _ => "PROCESANDO",
    }
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

fn update_setting(ctx: crate::ctx::Ctx, update: impl FnOnce(&mut Settings)) {
    if let Some(snapshot) = ctx.snapshot.get_untracked() {
        let mut settings = snapshot.settings;
        update(&mut settings);
        ctx.save_settings(settings);
    }
}

#[component]
pub fn Topbar() -> impl IntoView {
    let ctx = app_ctx();
    let unread = move || {
        ctx.snapshot
            .get()
            .map(|snapshot| snapshot.unread)
            .unwrap_or(0)
    };

    view! {
        <header class="topbar" data-tauri-drag-region="true">
            <div class="brand" data-tauri-drag-region="true">
                <BrandMark size=42/>
                <div class="brand-copy" data-tauri-drag-region="true">
                    <div class="wordmark">"INFERNAL STUDIO"</div>
                    <div class="suite">"APP HUB · MONOCROMO"</div>
                </div>
            </div>
            <div class="topbar-rule"></div>
            <div class="topbar-actions">
                <button
                    class="icon-button bell"
                    title="Notificaciones"
                    aria-label="Notificaciones"
                    on:click=move |_| ctx.set_panel.set("notifications".to_string())
                >
                    <Icon name="bell"/>
                    <Show when=move || { unread() > 0 }>
                        <span class="badge">{move || unread().to_string()}</span>
                    </Show>
                </button>
                <button
                    class="icon-button"
                    title="Ajustes"
                    aria-label="Ajustes"
                    on:click=move |_| {
                        ctx.set_settings_section.set("general".to_string());
                        ctx.set_panel.set("settings".to_string());
                    }
                ><Icon name="settings"/></button>
                <span class="window-sep"></span>
                <button class="window-button" title="Minimizar" aria-label="Minimizar" on:click=move |_| ctx.minimize()><Icon name="minimize"/></button>
                <button class="window-button" title="Maximizar" aria-label="Maximizar" on:click=move |_| ctx.toggle_maximize()><Icon name="maximize"/></button>
                <button class="window-button close" title="Cerrar" aria-label="Cerrar" on:click=move |_| ctx.close_window()><Icon name="close"/></button>
            </div>
        </header>
    }
}

#[component]
pub fn SuiteBar() -> impl IntoView {
    let ctx = app_ctx();
    let updates = move || {
        ctx.snapshot
            .get()
            .map(|snapshot| {
                snapshot
                    .installed
                    .iter()
                    .filter(|app| app.update_available)
                    .count()
            })
            .unwrap_or(0)
    };
    let installed_count = move || {
        ctx.snapshot
            .get()
            .map(|snapshot| snapshot.installed.len())
            .unwrap_or(0)
    };
    let custom_count = move || {
        ctx.snapshot
            .get()
            .map(|snapshot| snapshot.custom_apps.len())
            .unwrap_or(0)
    };
    let order = create_memo(move |_| {
        let mut order = ctx
            .snapshot
            .get()
            .map(|snapshot| snapshot.settings.tab_order)
            .unwrap_or_default();
        order.retain(|tab| matches!(tab.as_str(), "infernal" | "artcraft" | "apps"));
        for tab in ["infernal", "artcraft", "apps"] {
            if !order.iter().any(|current| current == tab) {
                order.push(tab.to_string());
            }
        }
        order
    });
    let (drag_from, set_drag_from) = create_signal(None::<usize>);
    let (drag_over, set_drag_over) = create_signal(None::<usize>);
    let reset_drag = move || {
        set_drag_from.set(None);
        set_drag_over.set(None);
    };
    let commit = move |to: usize| {
        let Some(from) = drag_from.get_untracked() else {
            return;
        };
        let current = order.get_untracked();
        reset_drag();
        if from == to || from >= current.len() || to >= current.len() {
            return;
        }
        let mut next = current;
        let moved = next.remove(from);
        next.insert(to, moved);
        ctx.update_settings(|settings| settings.tab_order = next);
    };

    view! {
        <section class="suitebar">
            <div class="suite-tabs" role="tablist" aria-label="Suite">
                {move || {
                    order
                        .get()
                        .into_iter()
                        .enumerate()
                        .map(|(index, tab)| {
                            let (glyph, label) = match tab.as_str() {
                                "artcraft" => ("sparkles", "ARTCRAFT"),
                                "apps" => ("package", "MIS APPS"),
                                _ => ("diamond", "INFERNAL"),
                            };
                            let key = tab.clone();
                            let select = key.clone();
                            let aria_key = key.clone();
                            let dragging = move || drag_from.get() == Some(index);
                            let over = move || drag_over.get() == Some(index) && drag_from.get() != Some(index);
                            view! {
                                <button
                                    class=move || {
                                        let mut class = String::from("suite-tab");
                                        if ctx.tab.get() == key {
                                            class.push_str(" active");
                                        }
                                        if dragging() {
                                            class.push_str(" dragging");
                                        }
                                        if over() {
                                            class.push_str(" drop-target");
                                        }
                                        class
                                    }
                                    role="tab"
                                    draggable="true"
                                    title="Arrastra para reordenar"
                                    aria-selected=move || (ctx.tab.get() == aria_key).to_string()
                                    on:click=move |_| ctx.set_tab.set(select.clone())
                                    on:dragstart=move |_| set_drag_from.set(Some(index))
                                    on:dragover=move |event| {
                                        event.prevent_default();
                                        set_drag_over.set(Some(index));
                                    }
                                    on:dragleave=move |_| {
                                        if drag_over.get_untracked() == Some(index) {
                                            set_drag_over.set(None);
                                        }
                                    }
                                    on:drop=move |event| {
                                        event.prevent_default();
                                        commit(index);
                                    }
                                    on:dragend=move |_| reset_drag()
                                >
                                    <span class="suite-glyph"><Icon name=glyph/></span>
                                    {label}
                                    {match tab.as_str() {
                                        "artcraft" => view! {
                                            <span class="suite-count"><Icon name="external"/></span>
                                        }.into_view(),
                                        "apps" => view! {
                                            <span class="suite-count">{move || format!("{:02}", custom_count())}</span>
                                        }.into_view(),
                                        _ => view! {
                                            <span class="suite-count">{move || format!("{:02}", installed_count())}</span>
                                        }.into_view(),
                                    }}
                                </button>
                            }
                        })
                        .collect_view()
                }}
            </div>
            <div class="suite-actions">
                <button
                    class="button ghost"
                    title="Actualizar todas las apps con novedades"
                    disabled=move || updates() == 0
                    on:click=move |_| ctx.update_all()
                >
                    {move || if updates() > 0 { format!("ACTUALIZAR TODO · {}", updates()) } else { "TODO AL DÍA".to_string() }}
                </button>
                <button
                    class="button ghost"
                    on:click=move |_| {
                        ctx.set_settings_section.set("sources".to_string());
                        ctx.set_panel.set("settings".to_string());
                    }
                >"FUENTES"</button>
            </div>
        </section>
    }
}

#[component]
pub fn FilterBar(
    query: ReadSignal<String>,
    set_query: WriteSignal<String>,
    filter: ReadSignal<String>,
    set_filter: WriteSignal<String>,
    view: ReadSignal<String>,
    set_view: WriteSignal<String>,
    sort: ReadSignal<String>,
    set_sort: WriteSignal<String>,
    search_ref: NodeRef<html::Input>,
) -> impl IntoView {
    let ctx = app_ctx();

    let counts = move || {
        let snapshot = ctx.snapshot.get();
        let installed = snapshot
            .as_ref()
            .map(|snapshot| snapshot.installed.len())
            .unwrap_or(0);
        let updates = snapshot
            .as_ref()
            .map(|snapshot| {
                snapshot
                    .installed
                    .iter()
                    .filter(|app| app.update_available)
                    .count()
            })
            .unwrap_or(0);
        let total = snapshot
            .as_ref()
            .map(|snapshot| build_apps(snapshot).len())
            .unwrap_or(0);
        let available = total.saturating_sub(installed);
        (installed, updates, available)
    };

    let pill = move |key: &'static str| {
        let label = match key {
            "installed" => "INSTALADAS",
            "updates" => "ACTUALIZABLES",
            "available" => "DISPONIBLES",
            _ => "TODAS",
        };
        let class = move || {
            if filter.get() == key {
                "pill-button active"
            } else {
                "pill-button"
            }
        };
        view! {
            <button class=class role="tab" on:click=move |_| set_filter.set(key.to_string())>
                {label}
            </button>
        }
    };

    view! {
        <section class="filterbar">
            <Show when=move || ctx.tab.get() == "infernal" fallback=move || view! {
                <div class="filter-left">
                    <span class="status-dot"></span>
                    <span class="filter-status">"ARTCRAFT · DETECCIÓN LOCAL DE SOLO LECTURA"</span>
                </div>
                <div class="filter-right">
                    <span class="control-label">"NO SE MODIFICA SU INSTALACIÓN"</span>
                </div>
            }>
                <div class="filter-left">
                    <div class="filter-pills" role="tablist" aria-label="Filtros">
                        {pill("all")}
                        {pill("installed")}
                        {pill("updates")}
                        {pill("available")}
                    </div>
                    <button
                        class=move || if ctx.refreshing.get() { "icon-button refresh spinning" } else { "icon-button refresh" }
                        title="Comprobar catálogo"
                        aria-label="Comprobar catálogo"
                        on:click=move |_| ctx.refresh_catalog(true)
                    ><Icon name="refresh"/></button>
                    <span class="filter-count">{move || {
                        let (installed, updates, available) = counts();
                        format!("{installed:02} INST · {updates:02} UPD · {available:02} DISP")
                    }}</span>
                </div>
                <div class="filter-right">
                    <span class="control-label">"ORDENAR"</span>
                    <select
                        class="select"
                        aria-label="Ordenar aplicaciones"
                        prop:value=move || sort.get()
                        on:change=move |event| {
                            let value = event_target_value(&event);
                            set_sort.set(value.clone());
                            update_setting(ctx, |settings| settings.sort = value);
                        }
                    >
                        <option value="name">"NOMBRE (A-Z)"</option>
                        <option value="version">"VERSIÓN"</option>
                        <option value="updated">"INSTALACIÓN"</option>
                    </select>
                    <input
                        node_ref=search_ref
                        class="search"
                        type="search"
                        placeholder="Buscar aplicaciones"
                        aria-label="Buscar aplicaciones"
                        prop:value=move || query.get()
                        on:input=move |event| set_query.set(event_target_value(&event))
                    />
                    <div class="view-toggle" role="group" aria-label="Vista">
                        <button
                            class=move || if view.get() == "grid" { "view-button active" } else { "view-button" }
                            title="Cuadrícula"
                            aria-label="Vista de cuadrícula"
                            on:click=move |_| {
                                set_view.set("grid".to_string());
                                update_setting(ctx, |settings| settings.view_mode = "grid".to_string());
                            }
                        ><Icon name="grid"/></button>
                        <button
                            class=move || if view.get() == "list" { "view-button active" } else { "view-button" }
                            title="Lista"
                            aria-label="Vista de lista"
                            on:click=move |_| {
                                set_view.set("list".to_string());
                                update_setting(ctx, |settings| settings.view_mode = "list".to_string());
                            }
                        ><Icon name="list"/></button>
                    </div>
                </div>
            </Show>
        </section>
    }
}

#[component]
pub fn AppCard(app: AppView) -> impl IntoView {
    let ctx = app_ctx();
    let app_for_job = app.clone();
    let job = create_memo(move |_| {
        let id = app_for_job.id.clone();
        ctx.snapshot.get().as_ref().and_then(|snapshot| {
            snapshot
                .jobs
                .iter()
                .find(|job| job.app_id == id && !job.done)
                .cloned()
        })
    });

    let version_label = if app.update_available && app.installed_version.is_some() {
        format!(
            "v{} → v{}",
            app.installed_version.clone().unwrap_or_default(),
            app.latest_version.clone().unwrap_or_default()
        )
    } else {
        format!("v{}", app.version)
    };
    let status_label = if app.running {
        "EN EJECUCIÓN"
    } else if app.update_available {
        "ACTUALIZABLE"
    } else if app.installed {
        "INSTALADA"
    } else {
        "DISPONIBLE"
    };
    let card_class = if app.running {
        "app-card running"
    } else if app.update_available {
        "app-card updatable"
    } else if app.installed {
        "app-card installed"
    } else {
        "app-card available-card"
    };
    let status_class = if app.running {
        "badge badge-run"
    } else if app.update_available {
        "badge badge-update"
    } else if app.installed {
        "badge badge-installed"
    } else {
        "badge badge-available"
    };

    let name = app.name.clone();
    let subtitle = app.subtitle.clone();
    let icon = app_icon(&app.icon);
    let description = app.description.clone();
    let entrypoint = app.entrypoint.clone();
    let version = app.version.clone();
    let installed_version = app.installed_version.clone().unwrap_or_default();
    let installed = app.installed;

    view! {
        <article class=card_class>
            <div class="card-head">
                <span class=status_class>{status_label}</span>
                <span class="version">{version_label}</span>
            </div>
            <div class="card-main">
                <div class="logo-tile">
                    <span class="tile-icon"><Icon name=icon/></span>
                </div>
                <div class="card-copy">
                    <div class="app-title">
                        <span>{name}</span>
                    </div>
                    {(!subtitle.is_empty()).then(|| view! { <div class="subtitle">{subtitle}</div> })}
                    <p class="description">{description}</p>
                    <div class="card-meta">
                        <span>{format!("v{version}")}</span>
                        {installed.then(|| {
                            view! {
                                <span class="meta-sep">"·"</span>
                                <span>{format!("INSTALADA v{installed_version}")}</span>
                            }
                        })}
                        {(!entrypoint.is_empty()).then(|| {
                            view! {
                                <span class="meta-sep">"·"</span>
                                <span class="mono-dim">{entrypoint}</span>
                            }
                        })}
                    </div>
                </div>
            </div>
            {move || match job.get() {
                Some(job) => view! { <JobInline job=job/> }.into_view(),
                None => view! { <CardActions app=app.clone()/> }.into_view(),
            }}
        </article>
    }
}

#[component]
fn JobInline(job: JobInfo) -> impl IntoView {
    let ctx = app_ctx();
    let percent = job.percent;
    let phase = phase_label(&job.phase);
    let detail = if job.total > 0 {
        format!(
            "{} / {}",
            format_bytes(job.received),
            format_bytes(job.total)
        )
    } else {
        "Preparando…".to_string()
    };
    let job_id = job.id.clone();

    view! {
        <div class="job-inline">
            <div class="job-head">
                <span>{phase}</span>
                <span>{format!("{percent:.0}%")}</span>
            </div>
            <div class="progress"><span style=format!("width:{percent:.1}%")></span></div>
            <div class="job-foot">
                <span class="mono-dim">{detail}</span>
                <button
                    class="square small"
                    title="Cancelar"
                    aria-label="Cancelar"
                    on:click=move |_| ctx.cancel_job(job_id.clone())
                ><Icon name="close"/></button>
            </div>
        </div>
    }
}

#[component]
fn CardActions(app: AppView) -> impl IntoView {
    let ctx = app_ctx();
    let installed = app.installed;
    let update = app.update_available;
    let running = app.running;
    let id = app.id.clone();
    let name = app.name.clone();
    let repo = app.repo.clone();
    let has_repo = !repo.is_empty();

    let primary = if running {
        let action_id = id.clone();
        let action_name = name.clone();
        view! {
            <button class="primary danger" on:click=move |_| ctx.close(action_id.clone(), action_name.clone())>
                "CERRAR"
            </button>
        }
        .into_view()
    } else if installed && update {
        let update_id = id.clone();
        let open_id = id.clone();
        let open_name = name.clone();
        view! {
            <button class="primary" on:click=move |_| ctx.update(update_id.clone())>
                "ACTUALIZAR"
            </button>
            <button
                class="square"
                title="Abrir"
                aria-label="Abrir"
                on:click=move |_| ctx.launch(open_id.clone(), open_name.clone())
            ><Icon name="play"/></button>
        }
        .into_view()
    } else if installed {
        let open_id = id.clone();
        let open_name = name.clone();
        view! {
            <button class="primary" on:click=move |_| ctx.launch(open_id.clone(), open_name.clone())>
                "ABRIR"
            </button>
        }
        .into_view()
    } else {
        let install_id = id.clone();
        view! {
            <button class="primary" on:click=move |_| ctx.install(install_id.clone())>
                "INSTALAR"
            </button>
        }
        .into_view()
    };

    let folder = if installed {
        let folder_id = id.clone();
        view! {
            <button
                class="square"
                title="Abrir carpeta"
                aria-label="Abrir carpeta"
                on:click=move |_| ctx.open_folder(folder_id.clone())
            ><Icon name="folder"/></button>
        }
        .into_view()
    } else {
        ().into_view()
    };

    let detail = {
        let detail_id = id.clone();
        view! {
            <button
                class="square"
                title="Detalles"
                aria-label="Detalles"
                on:click=move |_| {
                    ctx.set_detail_id.set(detail_id.clone());
                    ctx.set_panel.set("detail".to_string());
                }
            ><Icon name="more"/></button>
        }
        .into_view()
    };

    let repository = if has_repo {
        let url = repo.clone();
        view! {
            <button
                class="square"
                title="Repositorio"
                aria-label="Repositorio"
                on:click=move |_| ctx.open_url(url.clone())
            ><Icon name="external"/></button>
        }
        .into_view()
    } else {
        ().into_view()
    };

    view! {
        <div class="card-actions">
            {primary}
            {folder}
            {detail}
            {repository}
        </div>
    }
}

fn app_section(
    title: &'static str,
    hint: &'static str,
    apps: Memo<Vec<AppView>>,
    view: ReadSignal<String>,
) -> impl IntoView {
    view! {
        <section class="section">
            <div class="section-head">
                <span class="section-title">{title}</span>
                <span class="section-count">{move || format!("{:02}", apps.get().len())}</span>
                <span class="section-hint">{hint}</span>
            </div>
            <Show
                when=move || !apps.get().is_empty()
                fallback=move || view! {
                    <div class="empty-inline">
                        <span>"SIN RESULTADOS EN ESTA SECCIÓN."</span>
                    </div>
                }
            >
                <div class=move || format!("apps-grid cards {}", view.get())>
                    <For
                        each=move || apps.get()
                        key=|app| app.id.clone()
                        children=move |app| view! { <AppCard app=app/> }
                    />
                </div>
            </Show>
        </section>
    }
}

#[component]
pub fn CatalogView(
    query: ReadSignal<String>,
    filter: ReadSignal<String>,
    view: ReadSignal<String>,
    sort: ReadSignal<String>,
) -> impl IntoView {
    let ctx = app_ctx();
    let all = create_memo(move |_| {
        ctx.snapshot
            .get()
            .as_ref()
            .map(build_apps)
            .unwrap_or_default()
    });

    let filtered = create_memo(move |_| {
        let mut apps = all.get();
        let needle = query.get().to_lowercase();
        if !needle.is_empty() {
            apps.retain(|app| {
                app.name.to_lowercase().contains(&needle)
                    || app.description.to_lowercase().contains(&needle)
                    || app.id.contains(&needle)
                    || app.subtitle.to_lowercase().contains(&needle)
            });
        }
        match filter.get().as_str() {
            "installed" => apps.retain(|app| app.installed),
            "updates" => apps.retain(|app| app.update_available),
            "available" => apps.retain(|app| !app.installed),
            _ => {}
        }
        sort_apps(&mut apps, &sort.get());
        apps
    });

    let installed_apps = create_memo(move |_| {
        filtered
            .get()
            .into_iter()
            .filter(|app| app.installed)
            .collect::<Vec<_>>()
    });
    let available_apps = create_memo(move |_| {
        filtered
            .get()
            .into_iter()
            .filter(|app| !app.installed)
            .collect::<Vec<_>>()
    });
    let single = create_memo(move |_| filtered.get());
    let single_title = create_memo(move |_| match filter.get().as_str() {
        "installed" => "INSTALADAS",
        "updates" => "ACTUALIZABLES",
        "available" => "DISPONIBLES",
        _ => "APLICACIONES",
    });

    let empty_catalog = move || {
        ctx.snapshot
            .get()
            .map(|snapshot| snapshot.catalog.apps.is_empty() && snapshot.installed.is_empty())
            .unwrap_or(false)
    };

    view! {
        <main class="content">
            <Show when=move || !empty_catalog() fallback=move || view! {
                <section class="empty-state">
                    <div class="empty-sigil" aria-hidden="true"><Icon name="sparkles"/></div>
                    <h2>"NO HAY APLICACIONES TODAVÍA"</h2>
                    <p>
                        "El catálogo está vacío. Añade una fuente, o publica tu primera app desde su repositorio con "
                        <span class="mono-strong">"infernal-cli catalog add"</span>
                        "."
                    </p>
                    <div class="empty-actions">
                        <button
                            class="primary"
                            on:click=move |_| {
                                ctx.set_settings_section.set("sources".to_string());
                                ctx.set_panel.set("settings".to_string());
                            }
                        >"AÑADIR UNA FUENTE"</button>
                        <button
                            class="button ghost"
                            on:click=move |_| ctx.open_url("https://github.com/Infernalcorp/infernal-studio/blob/main/docs/catalog.md".to_string())
                        >"CÓMO PUBLICAR MI APP"</button>
                    </div>
                    <div class="empty-steps">
                        <span>"01 · PUBLICAS EL ZIP Y SU SHA-256 EN GITHUB RELEASES"</span>
                        <span>"02 · AÑADES LA ENTRADA AL CATÁLOGO"</span>
                        <span>"03 · EL LAUNCHER LA DESCUBRE, INSTALA Y ACTUALIZA"</span>
                    </div>
                </section>
            }>
                <Show when=move || filter.get() == "all">
                    {app_section("INSTALADAS", "EN ESTE EQUIPO", installed_apps, view)}
                    {app_section("DISPONIBLES", "EN EL CATÁLOGO", available_apps, view)}
                </Show>
                <Show when=move || filter.get() != "all">
                    {app_section(single_title.get(), "FILTRO ACTIVO", single, view)}
                </Show>
            </Show>
        </main>
    }
}

fn schedule_embed(
    ctx: Ctx,
    host: NodeRef<html::Div>,
    active: ReadSignal<bool>,
    set_active: WriteSignal<bool>,
    attempt: u32,
) {
    if !active.get_untracked() {
        return;
    }
    if let Some(element) = host.get_untracked() {
        let rect = element.get_bounding_client_rect();
        if rect.width() > 40.0 && rect.height() > 40.0 {
            let ratio = window().device_pixel_ratio();
            let bounds = [
                rect.left() * ratio,
                rect.top() * ratio,
                rect.width() * ratio,
                rect.height() * ratio,
            ];
            spawn_local(async move {
                match api::artcraft_embed(bounds).await {
                    Ok(_) => {
                        if !active.get_untracked() {
                            let _ = api::artcraft_embed_exit().await;
                        }
                        ctx.end_busy();
                    }
                    Err(error) => {
                        if active.get_untracked() {
                            ctx.end_busy();
                            ctx.error(error);
                            set_active.set(false);
                        }
                    }
                }
            });
            return;
        }
    }
    if attempt >= 50 {
        ctx.end_busy();
        ctx.error("No se pudo preparar el área embebida.");
        set_active.set(false);
        return;
    }
    let timer = gloo_timers::callback::Timeout::new(40, move || {
        schedule_embed(ctx, host, active, set_active, attempt + 1);
    });
    timer.forget();
}

#[component]
pub fn ArtCraftPanel() -> impl IntoView {
    let ctx = app_ctx();
    let artcraft = create_memo(move |_| {
        ctx.snapshot
            .get()
            .map(|snapshot| snapshot.artcraft)
            .unwrap_or(ArtCraftSnapshot {
                installed: false,
                launcher: None,
                apps: Vec::new(),
                checked_at: 0,
                source: "none".to_string(),
                note: "Detectando ArtCraft…".to_string(),
            })
    });
    let manual_path = create_signal(String::new());
    let set_manual_path = manual_path.1;
    let (show_manual, set_show_manual) = create_signal(false);
    let (embed_active, set_embed_active) = create_signal(false);
    let embed_host = create_node_ref::<html::Div>();

    let host_bounds = move || {
        embed_host.get().map(|host| {
            let rect = host.get_bounding_client_rect();
            let ratio = window().device_pixel_ratio();
            [
                rect.left() * ratio,
                rect.top() * ratio,
                rect.width() * ratio,
                rect.height() * ratio,
            ]
        })
    };

    let start_embed = move |_| {
        let ctx = app_ctx();
        set_embed_active.set(true);
        ctx.begin_busy("ABRIENDO ARTCRAFT", "Preparando el modo embebido…");
        schedule_embed(ctx, embed_host, embed_active, set_embed_active, 0);
    };

    let stop_embed = move |_| {
        let ctx = app_ctx();
        set_embed_active.set(false);
        spawn_local(async move {
            if let Err(error) = api::artcraft_embed_exit().await {
                ctx.error(error);
            }
        });
    };

    let resize = window_event_listener(leptos::ev::resize, move |_| {
        if !embed_active.get_untracked() {
            return;
        }
        let Some(bounds) = host_bounds() else {
            return;
        };
        spawn_local(async move {
            let _ = api::artcraft_embed_resize(bounds).await;
        });
    });
    on_cleanup(move || {
        set_embed_active.set(false);
        resize.remove();
        spawn_local(async move {
            let _ = api::artcraft_embed_exit().await;
        });
    });

    view! {
        <main class=move || {
            if embed_active.get() {
                "content artcraft-content embed-active"
            } else {
                "content"
            }
        }>
            <Show
                when=move || embed_active.get()
                fallback=move || view! {
                    <section class="artcraft-hero">
                        <div class="artcraft-status">
                            <span class=move || {
                                if artcraft.get().installed { "status-dot online" } else { "status-dot" }
                            }></span>
                            <div>
                                <div class="artcraft-kicker">"INTEGRACIÓN DE SOLO LECTURA"</div>
                                <h2>{move || if artcraft.get().installed { "ARTCRAFT DETECTADO" } else { "ARTCRAFT NO DETECTADO" }}</h2>
                                <p>{move || artcraft.get().note}</p>
                            </div>
                        </div>
                        <div class="artcraft-actions">
                            <button
                                class="primary"
                                disabled=move || !artcraft.get().installed
                                on:click=move |_| ctx.artcraft_launch()
                            >"ABRIR ARTCRAFT"</button>
                            <button
                                class="button"
                                disabled=move || !artcraft.get().installed
                                title="Incrustar la ventana de ArtCraft en este launcher"
                                on:click=start_embed
                            >"ABRIR EMBEBIDO"</button>
                            <button class="button ghost" on:click=move |_| ctx.artcraft_open_folder()>"ABRIR CARPETA"</button>
                            <button
                                class="button ghost"
                                on:click=move |_| ctx.open_url("https://getartcraft.com/".to_string())
                            >"SITIO OFICIAL ↗"</button>
                        </div>
                    </section>

                    <section class="artcraft-note">
                        <span class="note-mark">"!"</span>
                        <p>
                            "ArtCraft conserva su propio catálogo firmado, sus releases y su actualizador. "
                            "Este launcher no escribe en sus carpetas ni en su registro: solo detecta y abre lo que ya está instalado."
                        </p>
                    </section>

                    <section class="section">
                        <div class="section-head">
                            <span class="section-title">"RUTA DEL EJECUTABLE"</span>
                            <span class="section-count">{move || artcraft.get().source.to_uppercase()}</span>
                        </div>
                        <div class="source-row">
                            <div class="source-copy">
                                <div class="source-name">"ARTCRAFT LAUNCHER"</div>
                                <div class="source-url">{move || artcraft.get().launcher.unwrap_or_else(|| "No localizado".to_string())}</div>
                            </div>
                            <span class="source-state">{move || if artcraft.get().installed { "DISPONIBLE" } else { "AUSENTE" }}</span>
                        </div>
                        <Show when=move || !artcraft.get().installed>
                            <Show
                                when=move || show_manual.get()
                                fallback=move || view! {
                                    <button
                                        class="button ghost"
                                        on:click=move |_| set_show_manual.set(true)
                                    >"INDICAR RUTA MANUALMENTE"</button>
                                }
                            >
                                <div class="form-row">
                                    <input
                                        class="input"
                                        type="text"
                                        placeholder="C:\\Ruta\\ArtCraft Launcher.exe"
                                        aria-label="Ruta manual de ArtCraft"
                                        prop:value=move || manual_path.0.get()
                                        on:input=move |event| set_manual_path.set(event_target_value(&event))
                                    />
                                    <button
                                        class="button"
                                        disabled=move || manual_path.0.get().trim().is_empty()
                                        on:click=move |_| {
                                            let value = manual_path.0.get();
                                            ctx.artcraft_set_path(Some(value));
                                            set_manual_path.set(String::new());
                                        }
                                    >"GUARDAR RUTA"</button>
                                    <button class="button ghost" on:click=move |_| set_show_manual.set(false)>"CANCELAR"</button>
                                </div>
                            </Show>
                        </Show>
                    </section>
                }
            >
                <section class="embed-shell">
                    <div class="embed-bar">
                        <span class="status-dot online"></span>
                        <span class="embed-label">"ARTCRAFT · MODO EMBEBIDO"</span>
                        <span class="embed-hint">"La ventana de ArtCraft vive dentro del launcher. Nada se modifica en su instalación."</span>
                        <button class="button ghost" on:click=stop_embed>"SALIR DEL MODO EMBEBIDO"</button>
                    </div>
                    <div class="embed-host" node_ref=embed_host></div>
                </section>
            </Show>
        </main>
    }
}

#[component]
pub fn MyAppsPanel() -> impl IntoView {
    let ctx = app_ctx();
    let apps = move || {
        ctx.snapshot
            .get()
            .map(|snapshot| snapshot.custom_apps)
            .unwrap_or_default()
    };
    let sections = move || {
        ctx.snapshot
            .get()
            .map(|snapshot| snapshot.settings.app_sections)
            .unwrap_or_default()
    };
    let (pending, set_pending) = create_signal(None::<String>);
    let (name, set_name) = create_signal(String::new());
    let (args, set_args) = create_signal(String::new());
    let (form_section, set_form_section) = create_signal(String::new());
    let (creating, set_creating) = create_signal(false);
    let (new_section, set_new_section) = create_signal(String::new());
    let (editing, set_editing) = create_signal(None::<String>);
    let (edit_name, set_edit_name) = create_signal(String::new());

    let pick = move |_| {
        let ctx = app_ctx();
        ctx.begin_busy(
            "SELECCIONANDO APLICACIÓN",
            "Abriendo el explorador de archivos…",
        );
        spawn_local(async move {
            match api::pick_executable().await {
                Ok(Some(path)) => {
                    let file_name = path.rsplit(['\\', '/']).next().unwrap_or(path.as_str());
                    let stem = file_name
                        .rsplit_once('.')
                        .map(|(stem, _)| stem)
                        .unwrap_or(file_name);
                    set_name.set(stem.to_string());
                    set_pending.set(Some(path));
                }
                Ok(None) => {}
                Err(error) => ctx.error(error),
            }
            ctx.end_busy();
        });
    };

    let confirm = move |_| {
        let ctx = app_ctx();
        let Some(path) = pending.get_untracked() else {
            return;
        };
        let name = name.get_untracked();
        let args = args.get_untracked();
        let section = form_section.get_untracked();
        let section = if section.is_empty() {
            None
        } else {
            Some(section)
        };
        ctx.begin_busy(
            "AÑADIENDO APLICACIÓN",
            "Extrayendo el icono y guardando el acceso…",
        );
        spawn_local(async move {
            match api::add_custom_app(name, path, args, section).await {
                Ok(snapshot) => {
                    ctx.set_snapshot.set(Some(snapshot));
                    ctx.ok("Aplicación añadida.");
                    set_pending.set(None);
                    set_args.set(String::new());
                    set_form_section.set(String::new());
                }
                Err(error) => ctx.error(error),
            }
            ctx.end_busy();
        });
    };

    let cancel = move |_| {
        set_pending.set(None);
        set_name.set(String::new());
        set_args.set(String::new());
        set_form_section.set(String::new());
    };

    let do_create_section = move || {
        let ctx = app_ctx();
        let value = new_section.get_untracked().trim().to_string();
        if value.is_empty() {
            return;
        }
        let id = format!("sec-{:x}", js_sys::Date::now() as u64);
        ctx.update_settings(move |settings| {
            settings.app_sections.push(AppSection { id, name: value });
        });
        set_new_section.set(String::new());
        set_creating.set(false);
    };

    let save_rename = move |id: String| {
        let ctx = app_ctx();
        let value = edit_name.get_untracked().trim().to_string();
        if value.is_empty() {
            return;
        }
        ctx.update_settings(move |settings| {
            if let Some(section) = settings
                .app_sections
                .iter_mut()
                .find(|section| section.id == id)
            {
                section.name = value;
            }
        });
        set_editing.set(None);
    };

    let delete_section = move |id: String| {
        let ctx = app_ctx();
        ctx.update_settings(move |settings| {
            settings.app_sections.retain(|section| section.id != id);
        });
        set_editing.set(None);
        ctx.info("Sección eliminada; sus apps vuelven a GENERAL.");
    };

    let groups = move || {
        let all = apps();
        let sections = sections();
        let mut groups: Vec<(Option<String>, String, Vec<CustomAppInfo>)> = sections
            .iter()
            .map(|section| {
                let items = all
                    .iter()
                    .filter(|app| app.section.as_deref() == Some(section.id.as_str()))
                    .cloned()
                    .collect::<Vec<_>>();
                (Some(section.id.clone()), section.name.clone(), items)
            })
            .collect();
        let general = all
            .iter()
            .filter(|app| {
                app.section
                    .as_deref()
                    .map(|id| !sections.iter().any(|section| section.id == id))
                    .unwrap_or(true)
            })
            .cloned()
            .collect::<Vec<_>>();
        if !general.is_empty() || sections.is_empty() {
            groups.push((None, "GENERAL".to_string(), general));
        }
        groups
    };

    view! {
        <main class="content">
            <section class="artcraft-hero apps-hero">
                <div class="artcraft-status">
                    <span class="status-dot online"></span>
                    <div>
                        <div class="artcraft-kicker">"ACCESOS LOCALES"</div>
                        <h2>"MIS APLICACIONES"</h2>
                        <p>"Añade cualquier ejecutable de Windows, organízalo en secciones y lánzalo desde aquí."</p>
                    </div>
                </div>
                <div class="artcraft-actions">
                    <button class="button ghost" on:click=move |_| set_creating.set(true)>
                        <Icon name="plus"/>" NUEVA SECCIÓN"
                    </button>
                    <button class="primary" on:click=pick>
                        <Icon name="plus"/>" AÑADIR APP"
                    </button>
                </div>
            </section>

            <Show when=move || creating.get()>
                <section class="section compact-section">
                    <div class="form-row">
                        <input
                            class="input"
                            type="text"
                            placeholder="Nombre de la sección (p. ej. Coding, Juegos)"
                            aria-label="Nombre de la nueva sección"
                            prop:value=move || new_section.get()
                            on:input=move |event| set_new_section.set(event_target_value(&event))
                            on:keydown=move |event| {
                                if event.key() == "Enter" {
                                    do_create_section();
                                }
                            }
                        />
                        <button class="button" on:click=move |_| do_create_section()>"CREAR"</button>
                        <button class="button ghost" on:click=move |_| {
                            set_creating.set(false);
                            set_new_section.set(String::new());
                        }>"CANCELAR"</button>
                    </div>
                </section>
            </Show>

            <Show when=move || pending.get().is_some()>
                <section class="section">
                    <div class="section-head">
                        <span class="section-title">"NUEVA APLICACIÓN"</span>
                        <span class="section-count">"LOCAL"</span>
                    </div>
                    <div class="form-row">
                        <input
                            class="input"
                            type="text"
                            placeholder="Nombre"
                            aria-label="Nombre de la aplicación"
                            prop:value=move || name.get()
                            on:input=move |event| set_name.set(event_target_value(&event))
                        />
                        <input
                            class="input"
                            type="text"
                            placeholder="Argumentos (opcional)"
                            aria-label="Argumentos"
                            prop:value=move || args.get()
                            on:input=move |event| set_args.set(event_target_value(&event))
                        />
                        <select
                            class="input select"
                            aria-label="Sección de la aplicación"
                            prop:value=move || form_section.get()
                            on:change=move |event| set_form_section.set(event_target_value(&event))
                        >
                            <option value="">"SIN SECCIÓN"</option>
                            {move || sections().into_iter().map(|section| view! {
                                <option value=section.id.clone()>{section.name}</option>
                            }).collect_view()}
                        </select>
                        <button class="button" on:click=confirm>"GUARDAR"</button>
                        <button class="button ghost" on:click=cancel>"CANCELAR"</button>
                    </div>
                    <p class="hint mono-dim path-line">{move || pending.get().unwrap_or_default()}</p>
                </section>
            </Show>

            {move || groups().into_iter().map(|(section_id, title, items)| {
                let count = items.len();
                let is_general = section_id.is_none();
                let has_items = !items.is_empty();
                let rename_id = section_id.clone();
                let remove_id = section_id.clone();
                let check_id = section_id.clone();
                let save_id = store_value(section_id.clone());
                let edit_title = store_value(title.clone());
                let tools = if is_general {
                    ().into_view()
                } else {
                    view! {
                        <div class="section-tools">
                            <button
                                class="square mini"
                                title="Renombrar sección"
                                aria-label="Renombrar sección"
                                on:click=move |_| {
                                    if let Some(id) = rename_id.clone() {
                                        set_edit_name.set(edit_title.get_value());
                                        set_editing.set(Some(id));
                                    }
                                }
                            ><Icon name="edit"/></button>
                            <button
                                class="square mini remove"
                                title="Eliminar sección"
                                aria-label="Eliminar sección"
                                on:click=move |_| {
                                    if let Some(id) = remove_id.clone() {
                                        delete_section(id);
                                    }
                                }
                            ><Icon name="trash"/></button>
                        </div>
                    }
                    .into_view()
                };
                let body = if has_items {
                    view! {
                        <div class="apps-grid cards ac-grid">
                            {items.into_iter().map(|app| view! { <CustomAppCard app=app/> }).collect_view()}
                        </div>
                    }
                    .into_view()
                } else {
                    view! {
                        <div class="empty-inline">
                            <span>"SECCIÓN VACÍA · MUEVE UNA APP AQUÍ DESDE SU TARJETA."</span>
                        </div>
                    }
                    .into_view()
                };
                view! {
                    <section class="section app-section">
                        <div class="section-head">
                            <span class="section-title">{title.clone()}</span>
                            <span class="section-count">{format!("{count:02}")}</span>
                            {tools}
                        </div>
                        <Show when=move || {
                            match (editing.get(), check_id.clone()) {
                                (Some(current), Some(id)) => current == id,
                                _ => false,
                            }
                        }>
                            <div class="form-row">
                                <input
                                    class="input"
                                    type="text"
                                    aria-label="Nuevo nombre de la sección"
                                    prop:value=move || edit_name.get()
                                    on:input=move |event| set_edit_name.set(event_target_value(&event))
                                />
                                <button
                                    class="button"
                                    on:click=move |_| {
                                        if let Some(id) = save_id.get_value() {
                                            save_rename(id);
                                        }
                                    }
                                >"GUARDAR"</button>
                                <button class="button ghost" on:click=move |_| set_editing.set(None)>"CANCELAR"</button>
                            </div>
                        </Show>
                        {body}
                    </section>
                }
            }).collect_view()}
        </main>
    }
}

#[component]
fn CustomAppCard(app: CustomAppInfo) -> impl IntoView {
    let ctx = app_ctx();
    let id = app.id.clone();
    let name = app.name.clone();
    let path = app.path.clone();
    let running = app.running;
    let card_class = if running {
        "app-card custom running"
    } else {
        "app-card custom installed"
    };
    let has_tint = app.accent.is_some();
    let style = app
        .accent
        .as_ref()
        .map(|accent| format!("--accent: {accent};"))
        .unwrap_or_default();
    let icon = app.icon.clone();
    let section_current = store_value(app.section.clone().unwrap_or_default());
    let sections = move || {
        ctx.snapshot
            .get()
            .map(|snapshot| snapshot.settings.app_sections)
            .unwrap_or_default()
    };

    let launch_id = id.clone();
    let close_id = id.clone();
    let folder_id = id.clone();
    let remove_id = id.clone();
    let remove_name = name.clone();
    let move_id = store_value(id.clone());

    view! {
        <article class=card_class class:tinted=has_tint style=style>
            <div class="card-head">
                <span class=if running { "badge badge-run" } else { "badge badge-local" }>
                    {if running { "EN EJECUCIÓN" } else { "LOCAL" }}
                </span>
                <span class="version">"EXTERNA"</span>
            </div>
            <div class="card-main">
                <div class="logo-tile custom-tile">
                    {match icon {
                        Some(source) => view! {
                            <img class="app-icon-img" src=source alt=""/>
                        }.into_view(),
                        None => view! {
                            <span class="tile-icon"><Icon name="solid-app"/></span>
                        }.into_view(),
                    }}
                </div>
                <div class="card-copy">
                    <div class="app-title"><span>{name.clone()}</span></div>
                    <p class="description mono-dim path-line">{path.clone()}</p>
                </div>
            </div>
            <Show when=move || !sections().is_empty()>
                <div class="card-section">
                    <span class="card-section-label">"SECCIÓN"</span>
                    <select
                        class="input select compact"
                        aria-label="Mover a otra sección"
                        prop:value=section_current.get_value()
                        on:change=move |event| {
                            let value = event_target_value(&event);
                            let target = if value.is_empty() { None } else { Some(value) };
                            let ctx = app_ctx();
                            ctx.run(
                                None,
                                api::set_custom_app_section(move_id.get_value(), target),
                                move |snapshot| ctx.set_snapshot.set(Some(snapshot)),
                            );
                        }
                    >
                        <option value="">"SIN SECCIÓN"</option>
                        {move || {
                            let current = section_current.get_value();
                            sections().into_iter().map(move |item| {
                                let selected = item.id == current;
                                view! {
                                    <option value=item.id.clone() selected=selected>{item.name}</option>
                                }
                            }).collect_view()
                        }}
                    </select>
                </div>
            </Show>
            <div class="card-actions">
                {if running {
                    view! {
                        <button
                            class="primary danger"
                            on:click=move |_| {
                                let ctx = app_ctx();
                                ctx.run(
                                    Some("Cerrando aplicación…".to_string()),
                                    api::close_custom_app(close_id.clone()),
                                    move |snapshot| ctx.set_snapshot.set(Some(snapshot)),
                                );
                            }
                        >"CERRAR"</button>
                    }
                    .into_view()
                } else {
                    view! {
                        <button
                            class="primary"
                            on:click=move |_| {
                                let ctx = app_ctx();
                                ctx.run(
                                    Some("Abriendo aplicación…".to_string()),
                                    api::launch_custom_app(launch_id.clone()),
                                    move |snapshot| ctx.set_snapshot.set(Some(snapshot)),
                                );
                            }
                        >"ABRIR"</button>
                    }
                    .into_view()
                }}
                <button
                    class="square"
                    title="Abrir carpeta"
                    aria-label="Abrir carpeta"
                    on:click=move |_| {
                        let ctx = app_ctx();
                        ctx.run(
                            None,
                            api::open_custom_app_folder(folder_id.clone()),
                            move |_| ctx.info("Carpeta abierta."),
                        );
                    }
                ><Icon name="folder"/></button>
                <button
                    class="square remove"
                    title="Quitar del launcher"
                    aria-label="Quitar del launcher"
                    on:click=move |_| {
                        let ctx = app_ctx();
                        let removed_name = remove_name.clone();
                        ctx.run(
                            None,
                            api::remove_custom_app(remove_id.clone()),
                            move |snapshot| {
                                ctx.set_snapshot.set(Some(snapshot));
                                ctx.info(format!("{removed_name} quitada."));
                            },
                        );
                    }
                ><Icon name="trash"/></button>
            </div>
        </article>
    }
}

#[component]
pub fn DetailPanel() -> impl IntoView {
    let ctx = app_ctx();
    let app = create_memo(move |_| {
        let id = ctx.detail_id.get();
        ctx.snapshot
            .get()
            .as_ref()
            .and_then(|snapshot| build_apps(snapshot).into_iter().find(|app| app.id == id))
    });

    view! {
            <div class="overlay" on:click=move |_| ctx.set_panel.set(String::new())>
                <div class="panel detail" on:click=|event| event.stop_propagation()>
    {move || match app.get() {
                        Some(app) => view! { <DetailContent app=app/> }.into_view(),
                        None => view! {
                            <div class="empty-inline"><span>"APLICACIÓN NO DISPONIBLE."</span></div>
                        }.into_view(),
                    }}
                </div>
            </div>
        }
}

#[component]
fn DetailContent(app: AppView) -> impl IntoView {
    let ctx = app_ctx();
    let id = app.id.clone();
    let name = app.name.clone();
    let icon = app_icon(&app.icon);
    let repo = app.repo.clone();
    let installed = app.installed;
    let update = app.update_available;
    let running = app.running;
    let versions = app.versions.clone();
    let active = app
        .installed_info
        .as_ref()
        .map(|info| info.active_version.clone())
        .unwrap_or_default();
    let latest_version = app.latest_version.clone().unwrap_or_default();
    let path = app
        .installed_info
        .as_ref()
        .map(|info| info.path.clone())
        .unwrap_or_default();
    let installed_at = app.installed_at.clone();
    let changelog = app
        .manifest
        .as_ref()
        .map(|manifest| manifest.changelog.clone())
        .unwrap_or_default();
    let description = app.description.clone();
    let entrypoint = app.entrypoint.clone();
    let subtitle = app.subtitle.clone();

    let subtitle_view =
        (!subtitle.is_empty()).then(|| view! { <div class="subtitle">{subtitle}</div> });

    let installed_rows = installed.then(|| {
        let path = path.clone();
        let active = active.clone();
        view! {
            <div class="detail-row">
                <span>"VERSIÓN ACTIVA"</span>
                <span class="mono-strong">{format!("v{active}")}</span>
            </div>
            <div class="detail-row">
                <span>"RUTA"</span>
                <span class="mono-dim path-line">{path}</span>
            </div>
        }
    });

    let installed_at_view = installed_at.map(|value| {
        view! {
            <div class="detail-row">
                <span>"INSTALADA"</span>
                <span class="mono-dim">{format_iso(&value)}</span>
            </div>
        }
    });

    let changelog_view = (!changelog.is_empty()).then(|| {
        view! {
            <div class="detail-section">
                <div class="section-title">"CHANGELOG"</div>
                <pre class="changelog">{changelog}</pre>
            </div>
        }
    });

    let versions_view = (versions.len() > 1).then(|| {
        let id = id.clone();
        let name = name.clone();
        let active = active.clone();
        view! {
            <div class="detail-section">
                <div class="section-title">"VERSIONES INSTALADAS"</div>
                <div class="version-list">
                    <For
                        each=move || versions.clone()
                        key=|version| version.clone()
                        children=move |version| {
                            let id = id.clone();
                            let name = name.clone();
                            let is_active = version == active;
                            let activate = (!is_active).then(|| {
                                let confirm = Confirm::Rollback {
                                    id,
                                    name,
                                    version: version.clone(),
                                };
                                view! {
                                    <button
                                        class="button tiny"
                                        on:click=move |_| ctx.set_confirm.set(Some(confirm.clone()))
                                    >"ACTIVAR"</button>
                                }
                            });
                            view! {
                                <div class="version-row">
                                    <span class=if is_active { "mono-strong" } else { "mono-dim" }>
                                        {format!("v{version}")}
                                    </span>
                                    {is_active.then(|| view! {
                                        <span class="badge badge-installed">"ACTIVA"</span>
                                    })}
                                    {activate}
                                </div>
                            }
                        }
                    />
                </div>
            </div>
        }
    });

    let primary_action = if running {
        let action_id = id.clone();
        let action_name = name.clone();
        view! {
            <button
                class="primary danger"
                on:click=move |_| ctx.close(action_id.clone(), action_name.clone())
            >"CERRAR"</button>
        }
        .into_view()
    } else if installed && update {
        let update_id = id.clone();
        let open_id = id.clone();
        let open_name = name.clone();
        view! {
            <button class="primary" on:click=move |_| ctx.update(update_id.clone())>
                "ACTUALIZAR"
            </button>
            <button
                class="button"
                on:click=move |_| ctx.launch(open_id.clone(), open_name.clone())
            >"ABRIR"</button>
        }
        .into_view()
    } else if installed {
        let open_id = id.clone();
        let open_name = name.clone();
        view! {
            <button
                class="primary"
                on:click=move |_| ctx.launch(open_id.clone(), open_name.clone())
            >"ABRIR"</button>
        }
        .into_view()
    } else {
        let install_id = id.clone();
        view! {
            <button class="primary" on:click=move |_| ctx.install(install_id.clone())>
                "INSTALAR"
            </button>
        }
        .into_view()
    };

    let repo_button = (!repo.is_empty()).then(|| {
        let url = repo.clone();
        view! {
            <button class="button ghost" on:click=move |_| ctx.open_url(url.clone())>
                "REPOSITORIO"
            </button>
        }
    });

    let folder_button = installed.then(|| {
        let folder_id = id.clone();
        view! {
            <button class="button ghost" on:click=move |_| ctx.open_folder(folder_id.clone())>
                "CARPETA"
            </button>
        }
    });

    let shortcut_button = installed.then(|| {
        let shortcut_id = id.clone();
        view! {
            <button class="button ghost" on:click=move |_| ctx.create_shortcut(shortcut_id.clone())>
                "ACCESO DIRECTO"
            </button>
        }
    });

    let uninstall_button = installed.then(|| {
        let confirm = Confirm::Uninstall {
            id: id.clone(),
            name: name.clone(),
            version: None,
        };
        view! {
            <button
                class="button danger"
                on:click=move |_| ctx.set_confirm.set(Some(confirm.clone()))
            >"DESINSTALAR"</button>
        }
    });

    view! {
        <div class="panel-head">
            <span>{name}</span>
            <button
                class="icon-button"
                aria-label="Cerrar"
                on:click=move |_| ctx.set_panel.set(String::new())
            ><Icon name="close"/></button>
        </div>
        <div class="detail-body">
            <div class="detail-mark" aria-hidden="true"><Icon name=icon/></div>
            <div class="detail-copy">
                <div class="detail-version">{format!("CATÁLOGO v{latest_version}")}</div>
                {subtitle_view}
                <p>{description}</p>
                <div class="detail-tags">
                    {installed.then(|| view! { <span class="badge badge-installed">"INSTALADA"</span> })}
                    {update.then(|| view! { <span class="badge badge-update">"ACTUALIZABLE"</span> })}
                    {running.then(|| view! { <span class="badge badge-run">"EN EJECUCIÓN"</span> })}
                </div>
            </div>
        </div>

        <div class="detail-grid">
            <div class="detail-row"><span>"ID"</span><span class="mono-strong">{id}</span></div>
            <div class="detail-row">
                <span>"ENTRYPOINT"</span>
                <span class="mono-strong">{entrypoint}</span>
            </div>
            {installed_rows}
            {installed_at_view}
        </div>

        {changelog_view}
        {versions_view}

        <div class="detail-actions">
            {primary_action}
            {repo_button}
            {folder_button}
            {shortcut_button}
            {uninstall_button}
        </div>
    }
}

#[component]
pub fn SettingsPanel() -> impl IntoView {
    let ctx = app_ctx();
    let section = ctx.settings_section;
    let settings = move || {
        ctx.snapshot
            .get()
            .map(|snapshot| snapshot.settings)
            .unwrap_or_default()
    };

    view! {
        <div class="overlay" on:click=move |_| ctx.set_panel.set(String::new())>
            <div class="panel settings" on:click=|event| event.stop_propagation()>
                <div class="panel-head">
                    <span>"AJUSTES"</span>
                    <button class="icon-button" aria-label="Cerrar" on:click=move |_| ctx.set_panel.set(String::new())><Icon name="close"/></button>
                </div>
                <div class="settings-tabs">
                    <button class=move || if section.get() == "general" { "settings-tab active" } else { "settings-tab" } on:click=move |_| ctx.set_settings_section.set("general".to_string())>"GENERAL"</button>
                    <button class=move || if section.get() == "sources" { "settings-tab active" } else { "settings-tab" } on:click=move |_| ctx.set_settings_section.set("sources".to_string())>"FUENTES"</button>
                    <button class=move || if section.get() == "storage" { "settings-tab active" } else { "settings-tab" } on:click=move |_| ctx.set_settings_section.set("storage".to_string())>"DATOS"</button>
                    <button class=move || if section.get() == "update" { "settings-tab active" } else { "settings-tab" } on:click=move |_| ctx.set_settings_section.set("update".to_string())>"VERSIÓN"</button>
                </div>

                <Show when=move || section.get() == "general">
                    <div class="settings-body">
                        <div class="setting-row">
                            <div><b>"Comprobar el catálogo automáticamente"</b><p>"Al arrancar y cada cierto tiempo."</p></div>
                            <button class=move || if settings().auto_check { "toggle on" } else { "toggle" } on:click=move |_| update_setting(ctx, |settings| settings.auto_check = !settings.auto_check)>
                                {move || if settings().auto_check { "ON" } else { "OFF" }}
                            </button>
                        </div>
                        <div class="setting-row">
                            <div><b>"Intervalo de comprobación"</b><p>"Mínimo cinco minutos."</p></div>
                            <select class="select" prop:value=move || settings().check_interval_minutes.to_string() on:change=move |event| {
                                let value = event_target_value(&event).parse::<u32>().unwrap_or(60);
                                update_setting(ctx, |settings| settings.check_interval_minutes = value);
                            }>
                                <option value="15">"15 MIN"</option>
                                <option value="30">"30 MIN"</option>
                                <option value="60">"1 HORA"</option>
                                <option value="180">"3 HORAS"</option>
                                <option value="360">"6 HORAS"</option>
                            </select>
                        </div>
                        <div class="setting-row">
                            <div><b>"Buscar actualizaciones del launcher"</b><p>"Al arrancar y cada seis horas."</p></div>
                            <button class=move || if settings().auto_check_updates { "toggle on" } else { "toggle" } on:click=move |_| update_setting(ctx, |settings| settings.auto_check_updates = !settings.auto_check_updates)>
                                {move || if settings().auto_check_updates { "ON" } else { "OFF" }}
                            </button>
                        </div>
                        <div class="setting-row">
                            <div><b>"Crear accesos directos"</b><p>"Escritorio y menú Inicio al instalar; abren la app a través del launcher."</p></div>
                            <button class=move || if settings().create_shortcuts { "toggle on" } else { "toggle" } on:click=move |_| update_setting(ctx, |settings| settings.create_shortcuts = !settings.create_shortcuts)>
                                {move || if settings().create_shortcuts { "ON" } else { "OFF" }}
                            </button>
                        </div>
                        <div class="setting-row">
                            <div><b>"Notificaciones internas"</b><p>"Avisos de instalación y actualizaciones."</p></div>
                            <button class=move || if settings().notifications { "toggle on" } else { "toggle" } on:click=move |_| update_setting(ctx, |settings| settings.notifications = !settings.notifications)>
                                {move || if settings().notifications { "ON" } else { "OFF" }}
                            </button>
                        </div>
                        <div class="setting-row">
                            <div><b>"Reducir movimiento"</b><p>"Desactiva animaciones de entrada y hover."</p></div>
                            <button class=move || if settings().reduce_motion { "toggle on" } else { "toggle" } on:click=move |_| update_setting(ctx, |settings| settings.reduce_motion = !settings.reduce_motion)>
                                {move || if settings().reduce_motion { "ON" } else { "OFF" }}
                            </button>
                        </div>
                        <div class="setting-row">
                            <div><b>"Cerrar a la bandeja"</b><p>"El botón de cerrar oculta la ventana en lugar de salir."</p></div>
                            <button class=move || if settings().close_to_tray { "toggle on" } else { "toggle" } on:click=move |_| update_setting(ctx, |settings| settings.close_to_tray = !settings.close_to_tray)>
                                {move || if settings().close_to_tray { "ON" } else { "OFF" }}
                            </button>
                        </div>
                    </div>
                </Show>

                <Show when=move || section.get() == "sources">
                    <SourcesSection/>
                </Show>

                <Show when=move || section.get() == "storage">
                    <div class="settings-body">
                        <div class="setting-row">
                            <div><b>"Versiones conservadas"</b><p>"Permite volver atrás sin ocupar espacio indefinido."</p></div>
                            <select class="select" prop:value=move || settings().keep_versions.to_string() on:change=move |event| {
                                let value = event_target_value(&event).parse::<usize>().unwrap_or(2);
                                update_setting(ctx, |settings| settings.keep_versions = value);
                            }>
                                <option value="1">"1"</option>
                                <option value="2">"2"</option>
                                <option value="3">"3"</option>
                                <option value="5">"5"</option>
                            </select>
                        </div>
                        <div class="setting-row">
                            <div><b>"Carpeta de datos"</b><p class="mono-dim path-line">{move || ctx.snapshot.get().map(|snapshot| snapshot.data_dir).unwrap_or_default()}</p></div>
                            <button class="button tiny" on:click=move |_| ctx.open_launcher_folder("data")>"ABRIR"</button>
                        </div>
                        <div class="setting-row">
                            <div><b>"Registro"</b><p class="mono-dim path-line">{move || ctx.snapshot.get().map(|snapshot| snapshot.logs_dir).unwrap_or_default()}</p></div>
                            <div class="row-actions">
                                <button class="button tiny" on:click=move |_| ctx.open_launcher_folder("logs")>"ABRIR"</button>
                                <button class="button tiny" on:click=move |_| ctx.export_diagnostics()>"DIAGNÓSTICO"</button>
                            </div>
                        </div>
                        <div class="setting-row">
                            <div><b>"Aplicaciones instaladas"</b><p>"Cada versión vive en su propia carpeta."</p></div>
                            <button class="button tiny" on:click=move |_| ctx.open_launcher_folder("apps")>"ABRIR"</button>
                        </div>
                    </div>
                </Show>

                <Show when=move || section.get() == "update">
                    <div class="settings-body">
                        <div class="setting-row">
                            <div><b>"Launcher"</b><p class="mono-dim">{move || ctx.snapshot.get().map(|snapshot| format!("v{} · {}", snapshot.launcher_version, snapshot.platform)).unwrap_or_default()}</p></div>
                            <button class="button tiny" on:click=move |_| ctx.check_self_update()>"BUSCAR ACTUALIZACIÓN"</button>
                        </div>
                        {move || ctx.self_update.get().map(|info| {
                            let error_view = info
                                .error
                                .clone()
                                .map(|message| view! { <p class="error-text">{message}</p> });
                            let can_install = info.available;
                            let title = if info.available {
                                "NUEVA VERSIÓN DISPONIBLE"
                            } else {
                                "SIN NOVEDADES"
                            };
                            let versions = format!(
                                "v{} → v{}",
                                info.current,
                                info.latest.clone().unwrap_or_default()
                            );
                            view! {
                                <div class="update-card">
                                    <div class="update-head">
                                        <span>{title}</span>
                                        <span class="mono-strong">{versions}</span>
                                    </div>
                                    {error_view}
                                    {can_install.then(|| {
                                        let url = info.url.clone();
                                        view! {
                                            <div class="update-actions">
                                                <button class="primary" on:click=move |_| ctx.download_and_install_update()>"ACTUALIZAR AHORA"</button>
                                                {url.map(|url| view! {
                                                    <button class="button ghost" on:click=move |_| ctx.open_url(url.clone())>"VER RELEASE"</button>
                                                })}
                                            </div>
                                        }
                                    })}
                                </div>
                            }
                        })}
                        <p class="hint">"La actualización descarga el instalador oficial, verifica su SHA-256 y se instala en silencio. El launcher se reabre al terminar."</p>
                    </div>
                </Show>
            </div>
        </div>
    }
}

#[component]
fn SourcesSection() -> impl IntoView {
    let ctx = app_ctx();
    let name = create_signal(String::new());
    let set_name = name.1;
    let url = create_signal(String::new());
    let set_url = url.1;

    view! {
        <div class="settings-body">
            <div class="source-list">
                <For
                    each=move || ctx.snapshot.get().map(|snapshot| snapshot.sources).unwrap_or_default()
                    key=|source| source.id.clone()
                    children=move |source| {
                        let id_test = source.id.clone();
                        let id_toggle = source.id.clone();
                        let id_remove = source.id.clone();
                        let enabled = source.enabled;
                        let error_view = source
                            .error
                            .clone()
                            .map(|message| view! { <div class="error-text">{message}</div> });
                        view! {
                            <div class="source-row">
                                <div class="source-copy">
                                    <div class="source-name">{source.name.clone()}</div>
                                    <div class="source-url">{source.url.clone()}</div>
                                    {error_view}
                                </div>
                                <div class="source-actions">
                                    <span class=if enabled { "source-state on" } else { "source-state" }>
                                        {if enabled { "ACTIVA" } else { "PAUSADA" }}
                                    </span>
                                    <button class="button tiny" on:click=move |_| ctx.test_source(id_test.clone())>"PROBAR"</button>
                                    <button class="button tiny" on:click=move |_| ctx.toggle_source(id_toggle.clone(), !enabled)>
                                        {if enabled { "PAUSAR" } else { "ACTIVAR" }}
                                    </button>
                                    <button class="button tiny danger" on:click=move |_| ctx.remove_source(id_remove.clone())>"QUITAR"</button>
                                </div>
                            </div>
                        }
                    }
                />
            </div>
            <div class="form-grid">
                <input
                    class="input"
                    type="text"
                    placeholder="Nombre de la fuente"
                    aria-label="Nombre de la fuente"
                    prop:value=move || name.0.get()
                    on:input=move |event| set_name.set(event_target_value(&event))
                />
                <input
                    class="input"
                    type="url"
                    placeholder="https://…/catalog.json"
                    aria-label="URL de la fuente"
                    prop:value=move || url.0.get()
                    on:input=move |event| set_url.set(event_target_value(&event))
                />
                <button
                    class="button"
                    disabled=move || name.0.get().trim().is_empty() || url.0.get().trim().is_empty()
                    on:click=move |_| {
                        let source_name = name.0.get();
                        let source_url = url.0.get();
                        ctx.add_source(source_name, source_url);
                        set_name.set(String::new());
                        set_url.set(String::new());
                    }
                >"AÑADIR FUENTE"</button>
            </div>
            <p class="hint">
                "La fuente por defecto apunta al catálogo del repositorio. Puedes añadir espejos o canales propios; "
                "se fusionan por prioridad y se guardan en caché para funcionar sin conexión."
            </p>
        </div>
    }
}

#[component]
pub fn NotificationsPanel() -> impl IntoView {
    let ctx = app_ctx();
    let notifications = move || {
        ctx.snapshot
            .get()
            .map(|snapshot| snapshot.notifications)
            .unwrap_or_default()
    };

    view! {
        <div class="overlay" on:click=move |_| ctx.set_panel.set(String::new())>
            <div class="panel notifications" on:click=|event| event.stop_propagation()>
                <div class="panel-head">
                    <span>"NOTIFICACIONES"</span>
                    <button class="icon-button" aria-label="Cerrar" on:click=move |_| ctx.set_panel.set(String::new())><Icon name="close"/></button>
                </div>
                <div class="panel-tools">
                    <button class="button tiny" on:click=move |_| ctx.mark_all_read()>"MARCAR TODO"</button>
                    <button class="button tiny danger" on:click=move |_| ctx.clear_notifications()>"LIMPIAR"</button>
                </div>
                <Show
                    when=move || !notifications().is_empty()
                    fallback=move || view! {
                        <div class="empty-inline"><span>"NO HAY NOTIFICACIONES."</span></div>
                    }
                >
                    <For
                        each=notifications
                        key=|notification| notification.id.clone()
                        children=move |notification| {
                            let id = notification.id.clone();
                            let class = if notification.read { "notification read" } else { "notification" };
                            view! {
                                <div
                                    class=class
                                    on:click=move |_| ctx.mark_read(vec![id.clone()])
                                >
                                    <span class="dot"></span>
                                    <div>
                                        <b>{notification.title.clone()}</b>
                                        <p>{notification.body.clone()}</p>
                                        <span class="mono-dim">{format_timestamp(notification.created_at)}</span>
                                    </div>
                                </div>
                            }
                        }
                    />
                </Show>
            </div>
        </div>
    }
}

#[component]
pub fn Onboarding() -> impl IntoView {
    let ctx = app_ctx();
    let (step, set_step) = create_signal(0u8);
    let show = move || {
        ctx.snapshot
            .get()
            .map(|snapshot| !snapshot.settings.onboarded)
            .unwrap_or(false)
    };
    let finish = move |_| {
        update_setting(ctx, |settings| settings.onboarded = true);
    };

    view! {
        <Show when=show>
            {move || {
                let current = step.get();
                let last = current >= 2;
                let (kicker, title, body, next) = match current {
                    0 => (
                        "01 · BIENVENIDO",
                        "INFERNAL STUDIO",
                        "Un solo lugar para tus apps: el catálogo de Infernal Studio, ArtCraft y tus ejecutables locales.",
                        "SIGUIENTE",
                    ),
                    1 => (
                        "02 · CATÁLOGO",
                        "INSTALA Y ACTUALIZA",
                        "Las apps de Infernal Studio aparecen aunque no estén instaladas. Se descargan verificadas con SHA-256 y se actualizan solas.",
                        "SIGUIENTE",
                    ),
                    _ => (
                        "03 · TU ECOSISTEMA",
                        "MIS APPS Y ARTCRAFT",
                        "Añade cualquier .exe en MIS APPS; ArtCraft se detecta sin modificarlo. Los accesos directos abren todo a través del launcher.",
                        "EMPEZAR",
                    ),
                };
                view! {
                    <div class="overlay onboarding-overlay">
                        <div class="onboarding">
                            <div class="onboarding-kicker">{kicker}</div>
                            <div class="onboarding-mark"><BrandMark size=64/></div>
                            <h2>{title}</h2>
                            <p>{body}</p>
                            <div class="onboarding-steps" aria-hidden="true">
                                <span class=if current == 0 { "onboarding-dot active" } else { "onboarding-dot" }></span>
                                <span class=if current == 1 { "onboarding-dot active" } else { "onboarding-dot" }></span>
                                <span class=if current == 2 { "onboarding-dot active" } else { "onboarding-dot" }></span>
                            </div>
                            <div class="onboarding-actions">
                                <button class="button ghost" on:click=finish>"SALTAR"</button>
                                <button
                                    class="primary"
                                    on:click=move |_| {
                                        if last {
                                            update_setting(ctx, |settings| settings.onboarded = true);
                                        } else {
                                            set_step.update(|value| *value += 1);
                                        }
                                    }
                                >{next}</button>
                            </div>
                        </div>
                    </div>
                }
            }}
        </Show>
    }
}

#[component]
pub fn ConfirmDialog() -> impl IntoView {
    let ctx = app_ctx();
    view! {
        <Show when=move || ctx.confirm.get().is_some()>
            {move || ctx.confirm.get().map(|confirm| {
                let (title, body, action) = match confirm.clone() {
                    Confirm::Uninstall { id, name, version } => {
                        (
                            "DESINSTALAR".to_string(),
                            format!("Se eliminará {name} y sus archivos instalados. Esta acción no se puede deshacer."),
                            Box::new(move || ctx.uninstall(id.clone(), name.clone(), version.clone())) as Box<dyn Fn()>,
                        )
                    }
                    Confirm::Rollback { id, name, version } => {
                        (
                            "CAMBIAR VERSIÓN".to_string(),
                            format!("{name} pasará a usar la versión v{version}. La versión actual seguirá instalada."),
                            Box::new(move || ctx.rollback(id.clone(), name.clone(), version.clone())) as Box<dyn Fn()>,
                        )
                    }
                };
                view! {
                    <div class="overlay confirm-overlay" on:click=move |_| ctx.set_confirm.set(None)>
                        <div class="confirm" on:click=|event| event.stop_propagation()>
                            <div class="confirm-head">{title}</div>
                            <p>{body}</p>
                            <div class="confirm-actions">
                                <button class="button ghost" on:click=move |_| ctx.set_confirm.set(None)>"CANCELAR"</button>
                                <button class="primary danger" on:click=move |_| action()>"CONFIRMAR"</button>
                            </div>
                        </div>
                    </div>
                }
            })}
        </Show>
    }
}

#[component]
pub fn ToastView() -> impl IntoView {
    let ctx = app_ctx();
    view! {
        <Show when=move || ctx.toast.get().is_some()>
            {move || ctx.toast.get().map(|toast| {
                let (class, mark) = match toast.kind {
                    ToastKind::Ok => ("toast ok", "check"),
                    ToastKind::Error => ("toast error", "alert"),
                    ToastKind::Info => ("toast info", "info"),
                };
                view! {
                    <div class=class role="status">
                        <span class="toast-mark"><Icon name=mark/></span>
                        <span class="toast-message">{toast.message}</span>
                        <button class="toast-close" aria-label="Cerrar aviso" on:click=move |_| ctx.set_toast.set(None)><Icon name="close"/></button>
                    </div>
                }
            })}
        </Show>
    }
}

#[component]
pub fn Footer() -> impl IntoView {
    let ctx = app_ctx();
    let status = move || {
        ctx.snapshot
            .get()
            .map(|snapshot| {
                if snapshot.offline {
                    "SIN CONEXIÓN · USANDO CACHÉ LOCAL".to_string()
                } else {
                    let checked = snapshot
                        .checked_at
                        .as_deref()
                        .map(format_iso)
                        .unwrap_or_else(|| "NUNCA".to_string());
                    format!("CATÁLOGO COMPROBADO · {checked}")
                }
            })
            .unwrap_or_else(|| "CONECTANDO…".to_string())
    };
    let version = move || {
        ctx.snapshot
            .get()
            .map(|snapshot| format!("v{}", snapshot.launcher_version))
            .unwrap_or_else(|| "v—".to_string())
    };

    view! {
        <footer class="footer">
            <span class="footer-status">{status}</span>
            <div class="footer-actions">
                <button class="footer-link" on:click=move |_| {
                    ctx.set_settings_section.set("sources".to_string());
                    ctx.set_panel.set("settings".to_string());
                }>"FUENTES"</button>
                <button class="footer-link" on:click=move |_| {
                    ctx.set_settings_section.set("storage".to_string());
                    ctx.set_panel.set("settings".to_string());
                }>"DATOS"</button>
                <button class="footer-link" on:click=move |_| {
                    ctx.set_settings_section.set("update".to_string());
                    ctx.set_panel.set("settings".to_string());
                }>{version}</button>
            </div>
        </footer>
    }
}

const DECODE_SYMBOLS: &[char] = &['-', '=', '\\', '/', '<', '>', '_', ':', '|'];
const DECODE_WORD: &str = "CARGANDO";

fn ascii_bar(percent: f64, width: usize) -> String {
    let filled = ((percent.clamp(0.0, 100.0) / 100.0) * width as f64).round() as usize;
    let filled = filled.min(width);
    format!("[{}{}]", "█".repeat(filled), "░".repeat(width - filled))
}

/// Efecto de "decodificación": los caracteres sin resolver ciclan entre
/// símbolos y se fijan de izquierda a derecha, en bucle.
fn decode_text(tick: usize) -> String {
    let target: Vec<char> = DECODE_WORD.chars().collect();
    let lock = tick % (target.len() + 6);
    target
        .iter()
        .enumerate()
        .map(|(index, character)| {
            if *character == ' ' {
                ' '
            } else if index < lock {
                *character
            } else {
                DECODE_SYMBOLS[(tick * 3 + index * 5) % DECODE_SYMBOLS.len()]
            }
        })
        .collect()
}

fn decode_signal() -> ReadSignal<usize> {
    let (tick, set_tick) = create_signal(0usize);
    let timer = gloo_timers::callback::Interval::new(75, move || {
        set_tick.update(|value| *value = value.wrapping_add(1));
    });
    on_cleanup(move || drop(timer));
    tick
}

#[component]
pub fn Loading() -> impl IntoView {
    let tick = decode_signal();
    view! {
        <main class="content">
            <div class="loading-min loading-inline">
                <span class="loading-kicker">"INFERNAL STUDIO"</span>
                <div class="loading-decode">{move || decode_text(tick.get())}</div>
                <span class="loading-detail">"Preparando el launcher…"</span>
            </div>
        </main>
    }
}

#[component]
pub fn LoadingOverlay() -> impl IntoView {
    let ctx = app_ctx();
    let tick = decode_signal();
    view! {
        <Show when=move || ctx.busy.get().is_some()>
            {move || ctx.busy.get().map(|busy| {
                view! {
                    <div class="boot-overlay" role="status" aria-live="polite">
                        <div class="loading-min">
                            <span class="loading-kicker">{busy.title}</span>
                            <div class="loading-decode">{decode_text(tick.get())}</div>
                            <span class="loading-detail">{busy.detail}</span>
                        </div>
                    </div>
                }
            })}
        </Show>
    }
}

#[component]
pub fn ActivityDock() -> impl IntoView {
    let ctx = app_ctx();
    let active = create_memo(move |_| {
        ctx.snapshot
            .get()
            .as_ref()
            .map(|snapshot| {
                snapshot
                    .jobs
                    .iter()
                    .filter(|job| !job.done)
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    });

    view! {
        <Show when=move || !active.get().is_empty()>
            <div class="activity-dock">
                <div class="activity-head">
                    <span class="activity-title"><Icon name="activity"/>" ACTIVIDAD"</span>
                    <span class="activity-count">{move || format!("{:02}", active.get().len())}</span>
                </div>
                <For
                    each=move || active.get()
                    key=|job| job.id.clone()
                    children=move |job| {
                        let job_id = job.id.clone();
                        let percent = job.percent;
                        let phase = phase_label(&job.phase);
                        let app_name = job.app_name.clone();
                        view! {
                            <div class="activity-row">
                                <div class="activity-copy">
                                    <span>{app_name}</span>
                                    <span class="mono-dim">{format!("{phase} · {percent:.0}%")}</span>
                                </div>
                                <pre class="activity-bar">{ascii_bar(percent, 16)}</pre>
                                <button
                                    class="square small"
                                    title="Cancelar"
                                    aria-label="Cancelar"
                                    on:click=move |_| ctx.cancel_job(job_id.clone())
                                ><Icon name="close"/></button>
                            </div>
                        }
                    }
                />
            </div>
        </Show>
    }
}

#[component]
pub fn SelfUpdateModal() -> impl IntoView {
    let ctx = app_ctx();
    let info = create_memo(move |_| ctx.self_update.get());

    let should_show = move || {
        let Some(info) = info.get() else {
            return false;
        };
        if !info.available {
            return false;
        }
        let latest = info.latest.clone().unwrap_or_default();
        let settings = ctx
            .snapshot
            .get()
            .map(|snapshot| snapshot.settings)
            .unwrap_or_default();
        if settings.update_remind_version.as_deref() == Some(latest.as_str()) {
            let now = js_sys::Date::now() as u64;
            if let Some(at) = settings.update_remind_at {
                if at > now {
                    return false;
                }
            }
        }
        true
    };

    view! {
        <Show when=should_show>
            {move || info.get().map(|info| {
                let latest = info.latest.clone().unwrap_or_default();
                let later_version = latest.clone();
                let notes = info.notes.clone().unwrap_or_default();
                let notes_view = (!notes.is_empty()).then(|| view! {
                    <pre class="update-notes">{notes}</pre>
                });
                let release_url = info.url.clone();
                view! {
                    <div class="overlay update-overlay" on:click=move |_| ctx.dismiss_update()>
                        <div class="update-modal" on:click=|event| event.stop_propagation()>
                            <div class="update-kicker">"ACTUALIZACIÓN DEL LAUNCHER"</div>
                            <h2>"NUEVA VERSIÓN DISPONIBLE"</h2>
                            <div class="update-versions">
                                <span class="mono-dim">{format!("v{}", info.current)}</span>
                                <span class="update-arrow">"→"</span>
                                <span class="mono-strong">{format!("v{latest}")}</span>
                            </div>
                            {notes_view}
                            <div class="update-actions">
                                <button class="primary" on:click=move |_| ctx.download_and_install_update()>
                                    <Icon name="download"/>" ACTUALIZAR AHORA"
                                </button>
                                <button class="button ghost" on:click=move |_| ctx.remind_update_later(later_version.clone())>
                                    <Icon name="clock"/>" RECORDAR MÁS TARDE"
                                </button>
                                {release_url.map(|url| view! {
                                    <button class="button ghost" on:click=move |_| ctx.open_url(url.clone())>
                                        <Icon name="external"/>" VER RELEASE"
                                    </button>
                                })}
                            </div>
                            <p class="update-hint">
                                "La actualización descarga el instalador oficial, verifica su SHA-256 y se instala en silencio. El launcher se reabre al terminar."
                            </p>
                        </div>
                    </div>
                }
            })}
        </Show>
    }
}
