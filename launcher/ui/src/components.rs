//! Componentes visuales del launcher.

use leptos::html;
use leptos::*;
use wasm_bindgen::JsCast;

use crate::api;
use crate::ctx::{app_ctx, Confirm, ToastKind};
use crate::i18n::t;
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
    let lang = move || ctx.lang();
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
                    <div class="suite">{move || t(&lang(), "topbar.subtitle")}</div>
                </div>
            </div>
            <div class="topbar-rule"></div>
            <div class="topbar-actions">
                <button
                    class="icon-button bell"
                    title=move || t(&lang(), "topbar.notifications")
                    aria-label=move || t(&lang(), "topbar.notifications")
                    on:click=move |_| ctx.set_panel.set("notifications".to_string())
                >
                    <Icon name="bell"/>
                    <Show when=move || { unread() > 0 }>
                        <span class="badge">{move || unread().to_string()}</span>
                    </Show>
                </button>
                <button
                    class="icon-button"
                    title=move || t(&lang(), "topbar.settings")
                    aria-label=move || t(&lang(), "topbar.settings")
                    on:click=move |_| {
                        ctx.set_settings_section.set("general".to_string());
                        ctx.set_panel.set("settings".to_string());
                    }
                ><Icon name="settings"/></button>
                <span class="window-sep"></span>
                <button class="window-button" title=move || t(&lang(), "topbar.minimize") aria-label=move || t(&lang(), "topbar.minimize") on:click=move |_| ctx.minimize()><Icon name="minimize"/></button>
                <button class="window-button" title=move || t(&lang(), "topbar.maximize") aria-label=move || t(&lang(), "topbar.maximize") on:click=move |_| ctx.toggle_maximize()><Icon name="maximize"/></button>
                <button class="window-button close" title=move || t(&lang(), "topbar.close") aria-label=move || t(&lang(), "topbar.close") on:click=move |_| ctx.close_window()><Icon name="close"/></button>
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
    view! {
        <section class="suitebar">
            <div class="suite-tabs" role="tablist" aria-label="Suite">
                <button
                    class=move || if ctx.tab.get() == "infernal" { "suite-tab active" } else { "suite-tab" }
                    role="tab"
                    aria-selected=move || (ctx.tab.get() == "infernal").to_string()
                    on:click=move |_| ctx.set_tab.set("infernal".to_string())
                >
                    <span class="suite-glyph"><Icon name="diamond"/></span>
                    "INFERNAL"
                    <span class="suite-count">{move || format!("{:02}", installed_count())}</span>
                </button>
                <button
                    class=move || if ctx.tab.get() == "apps" { "suite-tab active" } else { "suite-tab" }
                    role="tab"
                    aria-selected=move || (ctx.tab.get() == "apps").to_string()
                    on:click=move |_| ctx.set_tab.set("apps".to_string())
                >
                    <span class="suite-glyph"><Icon name="package"/></span>
                    {move || t(&ctx.lang(), "suite.my_apps")}
                    <span class="suite-count">{move || format!("{:02}", custom_count())}</span>
                </button>
            </div>
            <div class="suite-actions">
                <button
                    class="button ghost"
                    title=move || t(&ctx.lang(), "suite.update_all_hint")
                    disabled=move || updates() == 0
                    on:click=move |_| ctx.update_all()
                >
                    {move || if updates() > 0 {
                        format!("{} · {}", t(&ctx.lang(), "suite.update_all"), updates())
                    } else {
                        t(&ctx.lang(), "suite.up_to_date").to_string()
                    }}
                </button>
                <button
                    class="button ghost"
                    on:click=move |_| {
                        ctx.set_settings_section.set("sources".to_string());
                        ctx.set_panel.set("settings".to_string());
                    }
                >{move || t(&ctx.lang(), "suite.sources")}</button>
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
            .map(|snapshot| build_apps(snapshot, &snapshot.settings.channel).len())
            .unwrap_or(0);
        (installed, updates, total)
    };

    let pill = move |key: &'static str| {
        let label = match key {
            "installed" => t(&ctx.lang(), "filter.installed"),
            "updates" => t(&ctx.lang(), "filter.updates"),
            _ => t(&ctx.lang(), "filter.all"),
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
                    <div class="filter-pills" role="tablist" aria-label=move || t(&ctx.lang(), "filter.label")>
                        {pill("all")}
                        {pill("installed")}
                        {pill("updates")}
                    </div>
                    <button
                        class=move || if ctx.refreshing.get() { "icon-button refresh spinning" } else { "icon-button refresh" }
                        title=move || t(&ctx.lang(), "filter.refresh")
                        aria-label=move || t(&ctx.lang(), "filter.refresh")
                        on:click=move |_| ctx.refresh_catalog(true)
                    ><Icon name="refresh"/></button>
                    <span class="filter-count">{move || {
                        let (installed, updates, total) = counts();
                        format!("{installed:02} INST · {updates:02} UPD · {total:02} APPS")
                    }}</span>
                </div>
                <div class="filter-right">
                    <span class="control-label">{move || t(&ctx.lang(), "filter.sort")}</span>
                    <select
                        class="select"
                        aria-label=move || t(&ctx.lang(), "filter.sort_apps")
                        prop:value=move || sort.get()
                        on:change=move |event| {
                            let value = event_target_value(&event);
                            set_sort.set(value.clone());
                            update_setting(ctx, |settings| settings.sort = value);
                        }
                    >
                        <option value="name">{move || t(&ctx.lang(), "filter.sort_name")}</option>
                        <option value="version">{move || t(&ctx.lang(), "filter.sort_version")}</option>
                        <option value="updated">{move || t(&ctx.lang(), "filter.sort_installed")}</option>
                    </select>
                    <input
                        node_ref=search_ref
                        class="search"
                        type="search"
                        placeholder=move || t(&ctx.lang(), "filter.search")
                        aria-label=move || t(&ctx.lang(), "filter.search")
                        prop:value=move || query.get()
                        on:input=move |event| set_query.set(event_target_value(&event))
                    />
                    <div class="view-toggle" role="group" aria-label=move || t(&ctx.lang(), "filter.view")>
                        <button
                            class=move || if view.get() == "grid" { "view-button active" } else { "view-button" }
                            title=move || t(&ctx.lang(), "filter.grid")
                            aria-label=move || t(&ctx.lang(), "filter.grid_view")
                            on:click=move |_| {
                                set_view.set("grid".to_string());
                                update_setting(ctx, |settings| settings.view_mode = "grid".to_string());
                            }
                        ><Icon name="grid"/></button>
                        <button
                            class=move || if view.get() == "list" { "view-button active" } else { "view-button" }
                            title=move || t(&ctx.lang(), "filter.list")
                            aria-label=move || t(&ctx.lang(), "filter.list_view")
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

/// Tarjeta reactiva del catálogo: se suscribe al snapshot y solo vuelve a
/// montar su contenido cuando los datos de esa app cambian de verdad. El
/// `For` de la sección usa el id como clave, así que no basta con recibir un
/// `AppView` por props: quedaría congelado hasta cambiar de pestaña.
#[component]
pub fn AppCard(id: String) -> impl IntoView {
    let ctx = app_ctx();
    let app = create_memo(move |_| {
        ctx.snapshot.get().as_ref().and_then(|snapshot| {
            build_apps(snapshot, &snapshot.settings.channel)
                .into_iter()
                .find(|app| app.id == id)
        })
    });
    move || match app.get() {
        Some(app) => view! { <AppCardBody app=app/> }.into_view(),
        None => ().into_view(),
    }
}

#[component]
fn AppCardBody(app: AppView) -> impl IntoView {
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

    let mut version_label = if app.update_available && app.installed_version.is_some() {
        format!(
            "v{} → v{}",
            app.installed_version.clone().unwrap_or_default(),
            app.latest_version.clone().unwrap_or_default()
        )
    } else {
        format!("v{}", app.version)
    };
    if app.channel == "nightly" {
        version_label = format!("NIGHTLY · {version_label}");
    }
    if app.pinned {
        version_label = format!("{version_label} · {}", t(&ctx.lang(), "card.pinned"));
    }
    let version_label = version_label;
    let status_label = if app.running {
        "EN EJECUCIÓN"
    } else if app.update_available {
        "ACTUALIZABLE"
    } else if app.installed {
        "INSTALADA"
    } else {
        "EN CATÁLOGO"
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
    let repair = app.repair_available;
    let running = app.running;
    let id = app.id.clone();
    let name = app.name.clone();
    let repo = app.repo.clone();
    let has_repo = !repo.is_empty();

    let primary = if running && installed && update {
        let update_id = id.clone();
        view! {
            <button class="primary" on:click=move |_| ctx.close_and_update(update_id.clone())>
                {move || t(&ctx.lang(), "actions.close_and_update")}
            </button>
        }
        .into_view()
    } else if running {
        let action_id = id.clone();
        let action_name = name.clone();
        view! {
            <button class="primary danger" on:click=move |_| ctx.close(action_id.clone(), action_name.clone())>
                {move || t(&ctx.lang(), "actions.close")}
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
    } else if installed && repair {
        let repair_id = id.clone();
        let open_id = id.clone();
        let open_name = name.clone();
        view! {
            <button class="primary" on:click=move |_| ctx.repair(repair_id.clone())>
                {move || t(&ctx.lang(), "actions.repair")}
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
                        children=move |app| view! { <AppCard id=app.id/> }
                    />
                </div>
            </Show>
        </section>
    }
}

/// App que sigue instalada por el launcher pero ya no se publica en el
/// catálogo (por ejemplo la antigua app Python). No se muestra como tarjeta:
/// solo un aviso con la opción de desinstalarla.
#[component]
fn RetiredAppsBanner() -> impl IntoView {
    let ctx = app_ctx();
    let retired = move || {
        ctx.snapshot
            .get()
            .map(|snapshot| {
                snapshot
                    .installed
                    .into_iter()
                    .filter(|installed| {
                        !snapshot
                            .catalog
                            .apps
                            .iter()
                            .any(|manifest| manifest.id == installed.id)
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };
    view! {
        <For
            each=retired
            key=|item| item.id.clone()
            children=move |item| {
                let name = item.name.clone();
                let uninstall_id = item.id.clone();
                let uninstall_name = item.name.clone();
                let version = format!(" v{}", item.version);
                view! {
                    <div class="external-banner retired-banner" role="status">
                        <div class="external-copy">
                            <b>{move || t(&ctx.lang(), "retired.title")}</b>
                            <p>
                                {format!(
                                    "{}{} — {}",
                                    name,
                                    version,
                                    t(&ctx.lang(), "retired.desc")
                                )}
                            </p>
                        </div>
                        <div class="row-actions">
                            <button
                                class="button tiny danger"
                                on:click=move |_| ctx.uninstall(
                                    uninstall_id.clone(),
                                    uninstall_name.clone(),
                                    None,
                                )
                            >{move || t(&ctx.lang(), "retired.remove")}</button>
                        </div>
                    </div>
                }
            }
        />
    }
}

/// Aviso cuando existe una copia de una app del catálogo instalada fuera del
/// launcher (por ejemplo con el instalador NSIS). Permite migrarla o quitar
/// solo la copia externa.
#[component]
fn ExternalAppsBanner() -> impl IntoView {
    let ctx = app_ctx();
    let external = move || {
        ctx.snapshot
            .get()
            .map(|snapshot| snapshot.external_apps)
            .unwrap_or_default()
    };
    view! {
        <For
            each=external
            key=|item| item.app_id.clone()
            children=move |item| {
                let name = item.display_name.clone();
                let adopt_id = item.app_id.clone();
                let adopt_name = name.clone();
                let remove_id = item.app_id.clone();
                let remove_name = name.clone();
                let version = item
                    .version
                    .clone()
                    .filter(|version| !version.trim().is_empty())
                    .map(|version| format!(" v{version}"))
                    .unwrap_or_default();
                view! {
                    <div class="external-banner" role="status">
                        <div class="external-copy">
                            <b>{move || t(&ctx.lang(), "external.title")}</b>
                            <p>
                                {format!(
                                    "{}{} — {}",
                                    name,
                                    version,
                                    t(&ctx.lang(), "external.desc")
                                )}
                            </p>
                        </div>
                        <div class="row-actions">
                            <button
                                class="button tiny"
                                on:click=move |_| ctx.adopt_external(adopt_id.clone(), adopt_name.clone())
                            >{move || t(&ctx.lang(), "external.adopt")}</button>
                            <button
                                class="button tiny danger"
                                on:click=move |_| ctx.remove_external(remove_id.clone(), remove_name.clone())
                            >{move || t(&ctx.lang(), "external.remove")}</button>
                        </div>
                    </div>
                }
            }
        />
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
            .map(|snapshot| build_apps(snapshot, &snapshot.settings.channel))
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
            _ => {}
        }
        sort_apps(&mut apps, &sort.get());
        apps
    });

    let single_title = create_memo(move |_| match filter.get().as_str() {
        "installed" => "INSTALADAS",
        "updates" => "ACTUALIZACIONES",
        _ => "APLICACIONES",
    });
    let single_hint = create_memo(move |_| match filter.get().as_str() {
        "installed" => "EN ESTE EQUIPO",
        "updates" => "CON VERSIÓN NUEVA",
        _ => "CATÁLOGO COMPLETO",
    });

    let empty_catalog = move || {
        ctx.snapshot
            .get()
            .map(|snapshot| snapshot.catalog.apps.is_empty() && snapshot.installed.is_empty())
            .unwrap_or(false)
    };

    view! {
        <main class="content">
            <RetiredAppsBanner/>
            <ExternalAppsBanner/>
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
                {move || {
                    let title = single_title.get();
                    let hint = single_hint.get();
                    app_section(title, hint, filtered, view).into_view()
                }}
            </Show>
        </main>
    }
}

#[derive(Clone, Debug, PartialEq)]
struct DragState {
    id: String,
    name: String,
    icon: Option<String>,
    start_x: f64,
    start_y: f64,
    x: f64,
    y: f64,
    active: bool,
}

fn section_at(x: f64, y: f64) -> Option<String> {
    let document = window().document()?;
    let element = document.element_from_point(x as f32, y as f32)?;
    let target = element
        .closest(".app-section, .section-create-drop")
        .ok()??;
    target.get_attribute("data-section")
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
    let (editing, set_editing) = create_signal(None::<String>);
    let (edit_name, set_edit_name) = create_signal(String::new());
    let (drag, set_drag) = create_signal(None::<DragState>);
    let (drag_over, set_drag_over) = create_signal(None::<String>);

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
            "Extrayendo el icono y leyendo su versión…",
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

    let open_new_section = move || {
        let id = format!("sec-{:x}", js_sys::Date::now() as u64);
        let edit_id = id.clone();
        let ctx = app_ctx();
        ctx.run(
            None,
            api::create_section(id, "NUEVA SECCIÓN".to_string(), None),
            move |snapshot| {
                ctx.set_snapshot.set(Some(snapshot));
                set_edit_name.set("NUEVA SECCIÓN".to_string());
                set_editing.set(Some(edit_id));
            },
        );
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

    let move_app = move |app_id: String, section: Option<String>| {
        let ctx = app_ctx();
        ctx.run(
            None,
            api::set_custom_app_section(app_id, section),
            move |snapshot| ctx.set_snapshot.set(Some(snapshot)),
        );
    };

    let move_listener = window_event_listener(
        leptos::ev::pointermove,
        move |event: web_sys::PointerEvent| {
            let Some(mut state) = drag.get_untracked() else {
                return;
            };
            if !state.active {
                let dx = event.client_x() as f64 - state.start_x;
                let dy = event.client_y() as f64 - state.start_y;
                if dx * dx + dy * dy < 36.0 {
                    return;
                }
                state.active = true;
            }
            state.x = event.client_x() as f64;
            state.y = event.client_y() as f64;
            set_drag_over.set(section_at(state.x, state.y));
            set_drag.set(Some(state));
            event.prevent_default();
        },
    );

    let up_listener = window_event_listener(leptos::ev::mouseup, move |_event| {
        let Some(state) = drag.get_untracked() else {
            return;
        };
        let over = drag_over.get_untracked();
        let active = state.active;
        set_drag.set(None);
        set_drag_over.set(None);
        if !active {
            return;
        }
        let Some(over) = over else {
            return;
        };
        if over == "__new__" {
            let ctx = app_ctx();
            let id = format!("sec-{:x}", js_sys::Date::now() as u64);
            let edit_id = id.clone();
            ctx.run(
                None,
                api::create_section(id, "NUEVA SECCIÓN".to_string(), Some(state.id)),
                move |snapshot| {
                    ctx.set_snapshot.set(Some(snapshot));
                    set_edit_name.set("NUEVA SECCIÓN".to_string());
                    set_editing.set(Some(edit_id));
                },
            );
        } else {
            let section = if over == "__general__" {
                None
            } else {
                Some(over)
            };
            move_app(state.id, section);
        }
    });

    let cancel_listener = window_event_listener(leptos::ev::blur, move |_event| {
        set_drag.set(None);
        set_drag_over.set(None);
    });

    on_cleanup(move || {
        move_listener.remove();
        up_listener.remove();
        cancel_listener.remove();
    });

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
        <main
            class="content"
            class:dragging=move || drag.get().map(|state| state.active).unwrap_or(false)
        >
            <section class="artcraft-hero apps-hero">
                <div class="artcraft-status">
                    <span class="status-dot online"></span>
                    <div>
                        <div class="artcraft-kicker">"ACCESOS LOCALES"</div>
                        <h2>"MIS APLICACIONES"</h2>
                        <p>"Añade ejecutables, organízalos en secciones y actualízalos desde aquí."</p>
                    </div>
                </div>
                <div class="artcraft-actions">
                    <button class="button ghost" on:click=move |_| open_new_section()>
                        <Icon name="plus"/>" NUEVA SECCIÓN"
                    </button>
                    <button class="primary" on:click=pick>
                        <Icon name="plus"/>" AÑADIR APP"
                    </button>
                </div>
            </section>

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
                let drop_key = section_id.clone().unwrap_or_else(|| "__general__".to_string());
                let class_key = drop_key.clone();
                let check_key = drop_key.clone();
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
                            {items.into_iter().map(|app| view! {
                                <CustomAppCard app=app drag=drag set_drag=set_drag/>
                            }).collect_view()}
                        </div>
                    }
                    .into_view()
                } else {
                    view! {
                        <div class="empty-inline">
                            <span>"SECCIÓN VACÍA · ARRASTRA UNA TARJETA AQUÍ."</span>
                        </div>
                    }
                    .into_view()
                };
                view! {
                    <section
                        class="section app-section"
                        data-section=drop_key.clone()
                        class:drop-target=move || drag_over.get().as_deref() == Some(class_key.as_str())
                    >
                        <div class="section-head">
                            <span class="section-title">{title.clone()}</span>
                            <span class="section-count">{format!("{count:02}")}</span>
                            {tools}
                            <Show when=move || drag_over.get().as_deref() == Some(check_key.as_str())>
                                <span class="drop-hint">"SUELTA AQUÍ"</span>
                            </Show>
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

            <div
                class="section-create-drop"
                data-section="__new__"
                class:drop-target=move || drag_over.get().as_deref() == Some("__new__")
            >
                <Icon name="plus"/>
                <span>"SUELTA UNA TARJETA AQUÍ PARA CREAR UNA SECCIÓN"</span>
            </div>

            {move || drag.get().filter(|state| state.active).map(|state| {
                let icon = state.icon.clone();
                view! {
                    <div class="drag-ghost" style=format!("left:{}px; top:{}px", state.x + 14.0, state.y + 14.0)>
                        {match icon {
                            Some(source) => view! { <img src=source alt=""/> }.into_view(),
                            None => view! { <Icon name="solid-app"/> }.into_view(),
                        }}
                        <span>{state.name}</span>
                    </div>
                }
            })}
        </main>
    }
}

#[component]
fn CustomAppCard(
    app: CustomAppInfo,
    drag: ReadSignal<Option<DragState>>,
    set_drag: WriteSignal<Option<DragState>>,
) -> impl IntoView {
    let ctx = app_ctx();
    let id = app.id.clone();
    let name = app.name.clone();
    let path = app.path.clone();
    let running = app.running;
    let update = app.update_available;
    let updatable = app.updatable;
    let accent = app.accent.clone().unwrap_or_default();
    let has_tint = app.accent.is_some();
    let icon = app.icon.clone();
    let section_current = store_value(app.section.clone().unwrap_or_default());
    let colors = move || {
        ctx.snapshot
            .get()
            .map(|snapshot| snapshot.settings.app_colors)
            .unwrap_or(true)
    };
    let sections = move || {
        ctx.snapshot
            .get()
            .map(|snapshot| snapshot.settings.app_sections)
            .unwrap_or_default()
    };
    let card_class = if running {
        "app-card custom running"
    } else {
        "app-card custom installed"
    };
    let version_text = match (&app.version, &app.latest) {
        (Some(current), Some(latest)) if update => format!("v{current} → v{latest}"),
        (Some(current), _) => format!("v{current}"),
        (None, Some(latest)) if update => format!("→ v{latest}"),
        _ => "EXTERNA".to_string(),
    };

    let launch_id = id.clone();
    let close_id = id.clone();
    let folder_id = id.clone();
    let remove_id = id.clone();
    let remove_name = name.clone();
    let update_id = id.clone();
    let down_id = id.clone();
    let down_name = name.clone();
    let down_icon = icon.clone();
    let move_id = store_value(id.clone());

    view! {
        <article
            class=card_class
            class:dragging=move || drag.get().map(|state| state.active && state.id == id).unwrap_or(false)
            class:tinted=move || has_tint && colors()
            style=move || {
                if has_tint && colors() {
                    format!("--accent: {accent};")
                } else {
                    String::new()
                }
            }
            on:mousedown=move |event: web_sys::MouseEvent| {
                if let Some(target) = event
                    .target()
                    .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                {
                    if target
                        .closest("button, select, input, textarea, a")
                        .ok()
                        .flatten()
                        .is_some()
                    {
                        return;
                    }
                }
                let x = event.client_x() as f64;
                let y = event.client_y() as f64;
                set_drag.set(Some(DragState {
                    id: down_id.clone(),
                    name: down_name.clone(),
                    icon: down_icon.clone(),
                    start_x: x,
                    start_y: y,
                    x,
                    y,
                    active: false,
                }));
            }
        >
            <div class="card-head">
                <span class=if update { "badge badge-update" } else { "badge badge-local" }>
                    {if update { "NUEVA VERSIÓN" } else { "LOCAL" }}
                </span>
                <span class="version">{version_text.clone()}</span>
            </div>
            <div class="card-main">
                <div class="logo-tile custom-tile">
                    {match icon {
                        Some(source) => view! {
                            <img class="app-icon-img" src=source alt="" draggable="false"/>
                        }.into_view(),
                        None => view! {
                            <span class="tile-icon"><Icon name="solid-app"/></span>
                        }.into_view(),
                    }}
                </div>
                <div class="card-copy">
                    <div class="app-title"><span>{name.clone()}</span></div>
                    <p class="description mono-dim path-line">{path.clone()}</p>
                    {if update && !updatable {
                        view! { <p class="card-update-hint">"ABRE LA APP PARA ACTUALIZAR"</p> }.into_view()
                    } else {
                        ().into_view()
                    }}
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
                {if update && updatable {
                    view! {
                        <button
                            class="primary update"
                            on:click=move |_| {
                                let ctx = app_ctx();
                                ctx.run(
                                    Some("Preparando actualización…".to_string()),
                                    api::update_custom_app(update_id.clone()),
                                    move |job| ctx.info(format!("Actualizando {}…", job.app_name)),
                                );
                            }
                        >"ACTUALIZAR"</button>
                    }
                    .into_view()
                } else {
                    ().into_view()
                }}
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
        ctx.snapshot.get().as_ref().and_then(|snapshot| {
            build_apps(snapshot, &snapshot.settings.channel)
                .into_iter()
                .find(|app| app.id == id)
        })
    });

    view! {
            <div class="overlay" on:click=move |_| ctx.set_panel.set(String::new())>
                <div class="panel detail" role="dialog" aria-modal="true" aria-label=move || t(&ctx.lang(), "detail.title") on:click=|event| event.stop_propagation()>
    {move || match app.get() {
                        Some(app) => view! { <DetailContent app=app/> }.into_view(),
                        None => view! {
                            <div class="empty-inline"><span>{move || t(&ctx.lang(), "detail.unavailable")}</span></div>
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
    let repair = app.repair_available;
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

    let primary_action = if running && installed && update {
        let update_id = id.clone();
        view! {
            <button
                class="primary"
                on:click=move |_| ctx.close_and_update(update_id.clone())
            >{move || t(&ctx.lang(), "actions.close_and_update")}</button>
        }
        .into_view()
    } else if running {
        let action_id = id.clone();
        let action_name = name.clone();
        view! {
            <button
                class="primary danger"
                on:click=move |_| ctx.close(action_id.clone(), action_name.clone())
            >{move || t(&ctx.lang(), "actions.close")}</button>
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
    } else if installed && repair {
        let repair_id = id.clone();
        let open_id = id.clone();
        let open_name = name.clone();
        view! {
            <button class="primary" on:click=move |_| ctx.repair(repair_id.clone())>
                {move || t(&ctx.lang(), "actions.repair")}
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
            <div class="panel settings" role="dialog" aria-modal="true" aria-label=move || t(&ctx.lang(), "settings.title") on:click=|event| event.stop_propagation()>
                <div class="panel-head">
                    <span>{move || t(&ctx.lang(), "settings.title")}</span>
                    <button class="icon-button" aria-label=move || t(&ctx.lang(), "settings.close") on:click=move |_| ctx.set_panel.set(String::new())><Icon name="close"/></button>
                </div>
                <div class="settings-tabs">
                    <button class=move || if section.get() == "general" { "settings-tab active" } else { "settings-tab" } on:click=move |_| ctx.set_settings_section.set("general".to_string())>{move || t(&ctx.lang(), "settings.general")}</button>
                    <button class=move || if section.get() == "sources" { "settings-tab active" } else { "settings-tab" } on:click=move |_| ctx.set_settings_section.set("sources".to_string())>{move || t(&ctx.lang(), "settings.sources")}</button>
                    <button class=move || if section.get() == "storage" { "settings-tab active" } else { "settings-tab" } on:click=move |_| ctx.set_settings_section.set("storage".to_string())>{move || t(&ctx.lang(), "settings.data")}</button>
                    <button class=move || if section.get() == "update" { "settings-tab active" } else { "settings-tab" } on:click=move |_| ctx.set_settings_section.set("update".to_string())>{move || t(&ctx.lang(), "settings.version")}</button>
                </div>

                <Show when=move || section.get() == "general">
                    <div class="settings-body">
                        <div class="setting-row">
                            <div><b>{move || t(&ctx.lang(), "settings.auto_check")}</b><p>{move || t(&ctx.lang(), "settings.auto_check_desc")}</p></div>
                            <button class=move || if settings().auto_check { "toggle on" } else { "toggle" } on:click=move |_| update_setting(ctx, |settings| settings.auto_check = !settings.auto_check)>
                                {move || if settings().auto_check { "ON" } else { "OFF" }}
                            </button>
                        </div>
                        <div class="setting-row">
                            <div><b>{move || t(&ctx.lang(), "settings.auto_update")}</b><p>{move || t(&ctx.lang(), "settings.auto_update_desc")}</p></div>
                            <button class=move || if settings().auto_update { "toggle on" } else { "toggle" } on:click=move |_| update_setting(ctx, |settings| settings.auto_update = !settings.auto_update)>
                                {move || if settings().auto_update { "ON" } else { "OFF" }}
                            </button>
                        </div>
                        <div class="setting-row">
                            <div><b>{move || t(&ctx.lang(), "settings.update_on_launch")}</b><p>{move || t(&ctx.lang(), "settings.update_on_launch_desc")}</p></div>
                            <button class=move || if settings().update_on_launch { "toggle on" } else { "toggle" } on:click=move |_| update_setting(ctx, |settings| settings.update_on_launch = !settings.update_on_launch)>
                                {move || if settings().update_on_launch { "ON" } else { "OFF" }}
                            </button>
                        </div>
                        <div class="setting-row">
                            <div><b>{move || t(&ctx.lang(), "settings.interval")}</b><p>{move || t(&ctx.lang(), "settings.interval_desc")}</p></div>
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
                            <div><b>{move || t(&ctx.lang(), "settings.channel")}</b><p>{move || t(&ctx.lang(), "settings.channel_desc")}</p></div>
                            <select class="select" prop:value=move || settings().channel on:change=move |event| {
                                let value = event_target_value(&event);
                                update_setting(ctx, |settings| settings.channel = value);
                            }>
                                <option value="stable">"STABLE"</option>
                                <option value="nightly">"NIGHTLY"</option>
                            </select>
                        </div>
                        <div class="setting-row">
                            <div><b>{move || t(&ctx.lang(), "settings.language")}</b><p>{move || t(&ctx.lang(), "settings.language_desc")}</p></div>
                            <select class="select" prop:value=move || settings().language on:change=move |event| {
                                let value = event_target_value(&event);
                                update_setting(ctx, |settings| settings.language = value);
                            }>
                                <option value="es">"ESPAÑOL"</option>
                                <option value="en">"ENGLISH"</option>
                            </select>
                        </div>
                        <div class="setting-row">
                            <div><b>{move || t(&ctx.lang(), "settings.self_update")}</b><p>{move || t(&ctx.lang(), "settings.self_update_desc")}</p></div>
                            <button class=move || if settings().auto_check_updates { "toggle on" } else { "toggle" } on:click=move |_| update_setting(ctx, |settings| settings.auto_check_updates = !settings.auto_check_updates)>
                                {move || if settings().auto_check_updates { "ON" } else { "OFF" }}
                            </button>
                        </div>
                        <div class="setting-row">
                            <div><b>{move || t(&ctx.lang(), "settings.shortcuts")}</b><p>{move || t(&ctx.lang(), "settings.shortcuts_desc")}</p></div>
                            <button class=move || if settings().create_shortcuts { "toggle on" } else { "toggle" } on:click=move |_| update_setting(ctx, |settings| settings.create_shortcuts = !settings.create_shortcuts)>
                                {move || if settings().create_shortcuts { "ON" } else { "OFF" }}
                            </button>
                        </div>
                        <div class="setting-row">
                            <div><b>{move || t(&ctx.lang(), "settings.notifications")}</b><p>{move || t(&ctx.lang(), "settings.notifications_desc")}</p></div>
                            <button class=move || if settings().notifications { "toggle on" } else { "toggle" } on:click=move |_| update_setting(ctx, |settings| settings.notifications = !settings.notifications)>
                                {move || if settings().notifications { "ON" } else { "OFF" }}
                            </button>
                        </div>
                        <div class="setting-row">
                            <div><b>{move || t(&ctx.lang(), "settings.app_colors")}</b><p>{move || t(&ctx.lang(), "settings.app_colors_desc")}</p></div>
                            <button class=move || if settings().app_colors { "toggle on" } else { "toggle" } on:click=move |_| update_setting(ctx, |settings| settings.app_colors = !settings.app_colors)>
                                {move || if settings().app_colors { "ON" } else { "OFF" }}
                            </button>
                        </div>
                        <div class="setting-row">
                            <div><b>{move || t(&ctx.lang(), "settings.reduce_motion")}</b><p>{move || t(&ctx.lang(), "settings.reduce_motion_desc")}</p></div>
                            <button class=move || if settings().reduce_motion { "toggle on" } else { "toggle" } on:click=move |_| update_setting(ctx, |settings| settings.reduce_motion = !settings.reduce_motion)>
                                {move || if settings().reduce_motion { "ON" } else { "OFF" }}
                            </button>
                        </div>
                        <div class="setting-row">
                            <div><b>{move || t(&ctx.lang(), "settings.close_to_tray")}</b><p>{move || t(&ctx.lang(), "settings.close_to_tray_desc")}</p></div>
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
                            <div><b>{move || t(&ctx.lang(), "settings.keep_versions")}</b><p>{move || t(&ctx.lang(), "settings.keep_versions_desc")}</p></div>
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
                            <div><b>{move || t(&ctx.lang(), "settings.data_dir")}</b><p class="mono-dim path-line">{move || ctx.snapshot.get().map(|snapshot| snapshot.data_dir).unwrap_or_default()}</p></div>
                            <button class="button tiny" on:click=move |_| ctx.open_launcher_folder("data")>{move || t(&ctx.lang(), "settings.open")}</button>
                        </div>
                        <div class="setting-row">
                            <div><b>{move || t(&ctx.lang(), "settings.logs")}</b><p class="mono-dim path-line">{move || ctx.snapshot.get().map(|snapshot| snapshot.logs_dir).unwrap_or_default()}</p></div>
                            <div class="row-actions">
                                <button class="button tiny" on:click=move |_| ctx.open_launcher_folder("logs")>{move || t(&ctx.lang(), "settings.open")}</button>
                                <button class="button tiny" on:click=move |_| ctx.export_diagnostics()>{move || t(&ctx.lang(), "settings.diagnostics")}</button>
                            </div>
                        </div>
                        <div class="setting-row">
                            <div><b>{move || t(&ctx.lang(), "settings.installed_apps")}</b><p>{move || t(&ctx.lang(), "settings.installed_apps_desc")}</p></div>
                            <button class="button tiny" on:click=move |_| ctx.open_launcher_folder("apps")>{move || t(&ctx.lang(), "settings.open")}</button>
                        </div>
                    </div>
                </Show>

                <Show when=move || section.get() == "update">
                    <div class="settings-body">
                        <div class="setting-row">
                            <div><b>{move || t(&ctx.lang(), "settings.launcher")}</b><p class="mono-dim">{move || ctx.snapshot.get().map(|snapshot| format!("v{} · {}", snapshot.launcher_version, snapshot.platform)).unwrap_or_default()}</p></div>
                            <button class="button tiny" on:click=move |_| ctx.check_self_update()>{move || t(&ctx.lang(), "settings.check_update")}</button>
                        </div>
                        {move || ctx.self_update.get().map(|info| {
                            let error_view = info
                                .error
                                .clone()
                                .map(|message| view! { <p class="error-text">{message}</p> });
                            let can_install = info.available;
                            let title = if info.available {
                                t(&ctx.lang(), "settings.new_version")
                            } else {
                                t(&ctx.lang(), "settings.no_news")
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
                                                <button class="primary" on:click=move |_| ctx.download_and_install_update()>{move || t(&ctx.lang(), "settings.update_now")}</button>
                                                {url.map(|url| view! {
                                                    <button class="button ghost" on:click=move |_| ctx.open_url(url.clone())>{move || t(&ctx.lang(), "settings.view_release")}</button>
                                                })}
                                            </div>
                                        }
                                    })}
                                </div>
                            }
                        })}
                        <p class="hint">{move || t(&ctx.lang(), "settings.update_hint")}</p>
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
                                        {if enabled { t(&ctx.lang(), "sources.active") } else { t(&ctx.lang(), "sources.paused") }}
                                    </span>
                                    <button class="button tiny" on:click=move |_| ctx.test_source(id_test.clone())>{t(&ctx.lang(), "sources.test")}</button>
                                    <button class="button tiny" on:click=move |_| ctx.toggle_source(id_toggle.clone(), !enabled)>
                                        {if enabled { t(&ctx.lang(), "sources.pause") } else { t(&ctx.lang(), "sources.activate") }}
                                    </button>
                                    <button class="button tiny danger" on:click=move |_| ctx.remove_source(id_remove.clone())>{t(&ctx.lang(), "sources.remove")}</button>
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
                    placeholder=move || t(&ctx.lang(), "sources.name_ph")
                    aria-label=move || t(&ctx.lang(), "sources.name_ph")
                    prop:value=move || name.0.get()
                    on:input=move |event| set_name.set(event_target_value(&event))
                />
                <input
                    class="input"
                    type="url"
                    placeholder="https://…/catalog.json"
                    aria-label=move || t(&ctx.lang(), "sources.url_aria")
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
                >{move || t(&ctx.lang(), "sources.add")}</button>
            </div>
            <p class="hint">
                {move || t(&ctx.lang(), "sources.hint")}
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
            <div class="panel notifications" role="dialog" aria-modal="true" aria-label=move || t(&ctx.lang(), "notifications.title") on:click=|event| event.stop_propagation()>
                <div class="panel-head">
                    <span>{move || t(&ctx.lang(), "notifications.title")}</span>
                    <button class="icon-button" aria-label=move || t(&ctx.lang(), "settings.close") on:click=move |_| ctx.set_panel.set(String::new())><Icon name="close"/></button>
                </div>
                <div class="panel-tools">
                    <button class="button tiny" on:click=move |_| ctx.mark_all_read()>{move || t(&ctx.lang(), "notifications.mark_all")}</button>
                    <button class="button tiny danger" on:click=move |_| ctx.clear_notifications()>{move || t(&ctx.lang(), "notifications.clear")}</button>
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
                let lang = ctx.lang();
                let (kicker, title, body, next) = match current {
                    0 => (
                        "onboarding.kicker1",
                        "onboarding.title1",
                        "onboarding.body1",
                        "onboarding.next",
                    ),
                    1 => (
                        "onboarding.kicker2",
                        "onboarding.title2",
                        "onboarding.body2",
                        "onboarding.next",
                    ),
                    _ => (
                        "onboarding.kicker3",
                        "onboarding.title3",
                        "onboarding.body3",
                        "onboarding.start",
                    ),
                };
                view! {
                    <div class="overlay onboarding-overlay">
                        <div class="onboarding" role="dialog" aria-modal="true" aria-label=t(&lang, title)>
                            <div class="onboarding-kicker">{t(&lang, kicker)}</div>
                            <div class="onboarding-mark"><BrandMark size=64/></div>
                            <h2>{t(&lang, title)}</h2>
                            <p>{t(&lang, body)}</p>
                            <div class="onboarding-steps" aria-hidden="true">
                                <span class=if current == 0 { "onboarding-dot active" } else { "onboarding-dot" }></span>
                                <span class=if current == 1 { "onboarding-dot active" } else { "onboarding-dot" }></span>
                                <span class=if current == 2 { "onboarding-dot active" } else { "onboarding-dot" }></span>
                            </div>
                            <div class="onboarding-actions">
                                <button class="button ghost" on:click=finish>{t(&lang, "onboarding.skip")}</button>
                                <button
                                    class="primary"
                                    on:click=move |_| {
                                        if last {
                                            update_setting(ctx, |settings| settings.onboarded = true);
                                        } else {
                                            set_step.update(|value| *value += 1);
                                        }
                                    }
                                >{t(&lang, next)}</button>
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
                let lang = ctx.lang();
                let (title, body, action) = match confirm.clone() {
                    Confirm::Uninstall { id, name, version } => {
                        (
                            t(&lang, "confirm.uninstall_title").to_string(),
                            t(&lang, "confirm.uninstall_body").replace("{name}", &name),
                            Box::new(move || ctx.uninstall(id.clone(), name.clone(), version.clone())) as Box<dyn Fn()>,
                        )
                    }
                    Confirm::Rollback { id, name, version } => {
                        (
                            t(&lang, "confirm.rollback_title").to_string(),
                            t(&lang, "confirm.rollback_body")
                                .replace("{name}", &name)
                                .replace("{version}", &version),
                            Box::new(move || ctx.rollback(id.clone(), name.clone(), version.clone())) as Box<dyn Fn()>,
                        )
                    }
                };
                view! {
                    <div class="overlay confirm-overlay" on:click=move |_| ctx.set_confirm.set(None)>
                        <div class="confirm" role="dialog" aria-modal="true" aria-label=title.clone() on:click=|event| event.stop_propagation()>
                            <div class="confirm-head">{title}</div>
                            <p>{body}</p>
                            <div class="confirm-actions">
                                <button class="button ghost" on:click=move |_| ctx.set_confirm.set(None)>{t(&lang, "confirm.cancel")}</button>
                                <button class="primary danger" on:click=move |_| action()>{t(&lang, "confirm.ok")}</button>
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
        let lang = ctx.lang();
        ctx.snapshot
            .get()
            .map(|snapshot| {
                if snapshot.offline {
                    t(&lang, "footer.offline").to_string()
                } else {
                    let checked = snapshot
                        .checked_at
                        .as_deref()
                        .map(format_iso)
                        .unwrap_or_else(|| t(&lang, "footer.never").to_string());
                    format!("{} · {checked}", t(&lang, "footer.checked"))
                }
            })
            .unwrap_or_else(|| t(&lang, "footer.connecting").to_string())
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
                }>{move || t(&ctx.lang(), "settings.data")}</button>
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
                        <div class="update-modal" role="dialog" aria-modal="true" aria-label=move || t(&ctx.lang(), "update.launcher") on:click=|event| event.stop_propagation()>
                            <div class="update-kicker">{move || t(&ctx.lang(), "update.launcher")}</div>
                            <h2>{move || t(&ctx.lang(), "settings.new_version")}</h2>
                            <div class="update-versions">
                                <span class="mono-dim">{format!("v{}", info.current)}</span>
                                <span class="update-arrow">"→"</span>
                                <span class="mono-strong">{format!("v{latest}")}</span>
                            </div>
                            {notes_view}
                            <div class="update-actions">
                                <button class="primary" on:click=move |_| ctx.download_and_install_update()>
                                    <Icon name="download"/>{move || format!(" {}", t(&ctx.lang(), "settings.update_now"))}
                                </button>
                                <button class="button ghost" on:click=move |_| ctx.remind_update_later(later_version.clone())>
                                    <Icon name="clock"/>{move || format!(" {}", t(&ctx.lang(), "update.later"))}
                                </button>
                                {release_url.map(|url| view! {
                                    <button class="button ghost" on:click=move |_| ctx.open_url(url.clone())>
                                        <Icon name="external"/>{move || format!(" {}", t(&ctx.lang(), "settings.view_release"))}
                                    </button>
                                })}
                            </div>
                            <p class="update-hint">
                                {move || t(&ctx.lang(), "settings.update_hint")}
                            </p>
                        </div>
                    </div>
                }
            })}
        </Show>
    }
}
