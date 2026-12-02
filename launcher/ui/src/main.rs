use infernal_protocol::{AppManifest, Catalog};
use leptos::*;

const CATALOG_JSON: &str = include_str!("../../../catalog/catalog.json");
const SIGIL: &str = include_str!("../../../assets/logos/infernal.txt");
const INSTALLED: &[&str] = &["ascii-video", "photo-craft", "vector-craft"];

fn main() {
    console_error_panic_hook::set_once();
    mount_to_body(App);
}

fn load_catalog() -> Catalog {
    Catalog::from_json(CATALOG_JSON).unwrap_or_else(|_| Catalog {
        schema: 1,
        generated_at: String::new(),
        apps: Vec::new(),
    })
}

fn is_installed(id: &str) -> bool {
    INSTALLED.contains(&id)
}

fn split_brand(name: &str) -> (String, String) {
    if let Some(pos) = name.find("Craft") {
        if pos > 0 {
            return (name[..pos].to_string(), name[pos..].to_string());
        }
    }
    (name.to_string(), String::new())
}

#[component]
fn App() -> impl IntoView {
    let catalog = load_catalog();
    let all_apps = catalog.apps.clone();
    let installed_apps: Vec<AppManifest> = all_apps
        .iter()
        .filter(|app| is_installed(&app.id))
        .cloned()
        .collect();
    let available_apps: Vec<AppManifest> = all_apps
        .iter()
        .filter(|app| !is_installed(&app.id))
        .cloned()
        .collect();

    let (query, set_query) = create_signal(String::new());
    let (view_mode, set_view_mode) = create_signal("grid".to_string());
    let (panel, set_panel) = create_signal(String::new());
    let (detail_id, set_detail_id) = create_signal(String::new());
    let (status, set_status) = create_signal(String::new());
    let (tab, set_tab) = create_signal("apps".to_string());

    let installed_for = installed_apps.clone();
    let available_for = available_apps.clone();
    let all_for_detail = all_apps.clone();

    let detail_app = create_memo(move |_| {
        let id = detail_id.get();
        all_for_detail.iter().find(|app| app.id == id).cloned()
    });

    view! {
        <div class="app-shell">
            <header class="topbar" data-tauri-drag-region="true">
                <div class="brand" data-tauri-drag-region="true">
                    <pre class="sigil" aria-hidden="true">{SIGIL}</pre>
                    <div class="brand-copy" data-tauri-drag-region="true">
                        <div class="wordmark">"INFERNAL STUDIO"</div>
                        <div class="suite">"CRAFT APP SUITE"</div>
                    </div>
                </div>
                <div class="topbar-rule"></div>
                <div class="topbar-actions">
                    <button
                        class="icon-button bell"
                        title="Notificaciones"
                        aria-label="Notificaciones"
                        on:click=move |_| set_panel.set("notifications".into())
                    >
                        <span class="icon">"◔"</span>
                        <span class="badge">"3"</span>
                    </button>
                    <button
                        class="icon-button"
                        title="Ajustes"
                        aria-label="Ajustes"
                        on:click=move |_| set_panel.set("settings".into())
                    >"⚙"</button>
                    <span class="window-sep"></span>
                    <button
                        class="window-button"
                        title="Minimizar"
                        aria-label="Minimizar"
                        on:click=move |_| { let _ = js_sys::eval("window.infernalWindow && window.infernalWindow('minimize')"); }
                    >"−"</button>
                    <button
                        class="window-button"
                        title="Maximizar"
                        aria-label="Maximizar"
                        on:click=move |_| { let _ = js_sys::eval("window.infernalWindow && window.infernalWindow('maximize')"); }
                    >"□"</button>
                    <button
                        class="window-button close"
                        title="Cerrar"
                        aria-label="Cerrar"
                        on:click=move |_| { let _ = js_sys::eval("window.infernalWindow && window.infernalWindow('close')"); }
                    >"×"</button>
                </div>
            </header>

            <section class="filterbar">
                <div class="filter-left">
                    <div class="tabs" role="tablist" aria-label="Vistas">
                        <button
                            class=move || if tab.get() == "apps" { "tab active" } else { "tab" }
                            role="tab"
                            aria-selected=move || (tab.get() == "apps").to_string()
                            on:click=move |_| set_tab.set("apps".into())
                        >"APLICACIONES"</button>
                        <button
                            class=move || if tab.get() == "sources" { "tab active" } else { "tab" }
                            role="tab"
                            aria-selected=move || (tab.get() == "sources").to_string()
                            on:click=move |_| set_tab.set("sources".into())
                        >"FUENTES"</button>
                    </div>
                    <button
                        class="icon-button refresh"
                        title="Actualizar catálogo"
                        aria-label="Actualizar catálogo"
                        on:click=move |_| set_status.set("Catálogo comprobado · hace unos segundos".into())
                    >"↻"</button>
                </div>
                <div class="filter-right">
                    <span class="control-label">"ORDENAR"</span>
                    <select class="select" aria-label="Ordenar aplicaciones">
                        <option>"Nombre (A-Z)"</option>
                        <option>"Versión"</option>
                        <option>"Última actualización"</option>
                    </select>
                    <input
                        class="search"
                        type="search"
                        placeholder="Buscar aplicaciones"
                        aria-label="Buscar aplicaciones"
                        prop:value=move || query.get()
                        on:input=move |ev| set_query.set(event_target_value(&ev))
                    />
                    <div class="view-toggle" role="group" aria-label="Vista">
                        <button
                            class=move || if view_mode.get() == "grid" { "view-button active" } else { "view-button" }
                            title="Cuadrícula"
                            aria-label="Vista de cuadrícula"
                            on:click=move |_| set_view_mode.set("grid".into())
                        >"▦"</button>
                        <button
                            class=move || if view_mode.get() == "list" { "view-button active" } else { "view-button" }
                            title="Lista"
                            aria-label="Vista de lista"
                            on:click=move |_| set_view_mode.set("list".into())
                        >"☰"</button>
                    </div>
                </div>
            </section>

            <main class="content">
                <Show when=move || tab.get() == "apps" fallback=move || view! { <SourcesPanel/> }>
                    <section class="section">
                        <div class="section-head">
                            <span class="section-title">"APLICACIONES INSTALADAS"</span>
                            <span class="section-count">{format!("{:02}", installed_apps.len())}</span>
                        </div>
                        <div class=move || format!("apps-grid installed {}", view_mode.get())>
                            <For
                                each={
                                    let apps = installed_for.clone();
                                    move || {
                                        let q = query.get().to_lowercase();
                                        apps.iter()
                                            .filter(|app| q.is_empty() || app.name.to_lowercase().contains(&q))
                                            .cloned()
                                            .collect::<Vec<_>>()
                                    }
                                }
                                key=|app| app.id.clone()
                                children=move |app| {
                                    card(app, true, set_status, set_detail_id, set_panel)
                                }
                            />
                        </div>
                    </section>

                    <section class="section available-section">
                        <div class="section-head">
                            <span class="section-title">"NO INSTALADAS"</span>
                            <span class="section-count">{format!("{:02}", available_apps.len())}</span>
                        </div>
                        <div class=move || format!("apps-grid available {}", view_mode.get())>
                            <For
                                each={
                                    let apps = available_for.clone();
                                    move || {
                                        let q = query.get().to_lowercase();
                                        apps.iter()
                                            .filter(|app| q.is_empty() || app.name.to_lowercase().contains(&q))
                                            .cloned()
                                            .collect::<Vec<_>>()
                                    }
                                }
                                key=|app| app.id.clone()
                                children=move |app| {
                                    card(app, false, set_status, set_detail_id, set_panel)
                                }
                            />
                        </div>
                    </section>
                </Show>
            </main>

            <footer class="footer">
                <span class="footer-status">"COMPROBADO HACE 5 MIN · CON INFERNAL API"</span>
                <div class="socials" aria-label="Enlaces sociales">
                    <a href="#" title="Web">"WEB"</a>
                    <a href="#" title="GitHub">"GH"</a>
                    <a href="#" title="Discord">"DC"</a>
                    <a href="#" title="X">"X"</a>
                    <a href="#" title="Instagram">"IG"</a>
                    <a href="#" title="LinkedIn">"IN"</a>
                    <a href="#" title="YouTube">"YT"</a>
                    <a href="#" title="TikTok">"TT"</a>
                </div>
            </footer>

            <Show when=move || !status.get().is_empty()>
                <div class="toast" role="status">{move || status.get()}</div>
            </Show>

            <Show when=move || panel.get() == "notifications">
                <div class="overlay" on:click=move |_| set_panel.set(String::new())>
                    <div class="panel notifications" on:click=|ev| ev.stop_propagation()>
                        <div class="panel-head">
                            <span>"NOTIFICACIONES"</span>
                            <button class="icon-button" on:click=move |_| set_panel.set(String::new())>"×"</button>
                        </div>
                        <div class="notification"><span class="dot"></span><div><b>"Catálogo actualizado"</b><p>"3 aplicaciones tienen novedades."</p></div></div>
                        <div class="notification"><span class="dot"></span><div><b>"ASCII Video Studio"</b><p>"Nueva versión 0.1.0 disponible."</p></div></div>
                        <div class="notification"><span class="dot"></span><div><b>"Infernal API"</b><p>"Conexión establecida hace 5 minutos."</p></div></div>
                    </div>
                </div>
            </Show>

            <Show when=move || panel.get() == "settings">
                <div class="overlay" on:click=move |_| set_panel.set(String::new())>
                    <div class="panel settings" on:click=|ev| ev.stop_propagation()>
                        <div class="panel-head">
                            <span>"AJUSTES"</span>
                            <button class="icon-button" on:click=move |_| set_panel.set(String::new())>"×"</button>
                        </div>
                        <div class="setting-row"><span>"Tema"</span><span class="muted">"MONO / ALTO CONTRASTE"</span></div>
                        <div class="setting-row"><span>"Fuente de catálogo"</span><span class="muted">"GITHUB PAGES"</span></div>
                        <div class="setting-row"><span>"Canal"</span><span class="muted">"STABLE"</span></div>
                        <div class="setting-row"><span>"Reducir movimiento"</span><span class="toggle">"OFF"</span></div>
                        <div class="setting-row"><span>"Versión"</span><span class="muted">"0.1.0"</span></div>
                    </div>
                </div>
            </Show>

            <Show when=move || panel.get() == "detail">
                <div class="overlay" on:click=move |_| set_panel.set(String::new())>
                    <div class="panel detail" on:click=|ev| ev.stop_propagation()>
                        {move || detail_app.get().map(|app| view! {
                            <div class="panel-head">
                                <span>{app.name.clone()}</span>
                                <button class="icon-button" on:click=move |_| set_panel.set(String::new())>"×"</button>
                            </div>
                            <div class="detail-body">
                                <pre class="detail-logo" aria-hidden="true">{app.logo_ascii.clone()}</pre>
                                <div>
                                    <div class="detail-version">{format!("V{}", app.version)}</div>
                                    <p>{app.description.clone()}</p>
                                    <a class="github" href=app.repo.clone() target="_blank" rel="noreferrer">"GITHUB ↗"</a>
                                </div>
                            </div>
                        })}
                    </div>
                </div>
            </Show>
        </div>
    }
}

fn card(
    app: AppManifest,
    installed: bool,
    set_status: WriteSignal<String>,
    set_detail: WriteSignal<String>,
    set_panel: WriteSignal<String>,
) -> impl IntoView {
    let (head, tail) = split_brand(&app.name);
    let id = app.id.clone();
    let logo = app.logo_ascii.clone();
    let version = app.version.clone();
    let repo = app.repo.clone();
    let subtitle = app.subtitle.clone();
    let description = app.description.clone();
    let entry = app.entrypoint.clone();
    let open_status = if installed {
        format!("Abriendo {}…", app.name)
    } else {
        format!("{} estará disponible próximamente.", app.name)
    };
    let detail_id = id.clone();
    let open_id = id.clone();

    view! {
        <article class=if installed { "app-card" } else { "app-card compact" }>
            <div class="card-head">
                <span class="version">{format!("V{}", version)}</span>
                <a class="github" href=repo target="_blank" rel="noreferrer">"GITHUB ↗"</a>
            </div>
            <div class="card-main">
                <div class="logo-tile">
                    <pre aria-hidden="true">{logo}</pre>
                </div>
                <div class="card-copy">
                    <div class="app-title">
                        <span>{head}</span>
                        <span class="brand-tail">{tail}</span>
                        <span class="byline">"POR INFERNAL"</span>
                    </div>
                    <div class="subtitle">{subtitle}</div>
                    <p class="description">{description}</p>
                    <div class="updated">"Última actualización: 12 nov. 2026"</div>
                </div>
            </div>
            <div class="card-actions">
                <button
                    class="primary"
                    title=entry
                    on:click={
                        let msg = open_status.clone();
                        let id = open_id.clone();
                        move |_| {
                            set_status.set(msg.clone());
                            if installed {
                                let script = format!(
                                    "window.infernalLaunch && window.infernalLaunch('{}')",
                                    id
                                );
                                let _ = js_sys::eval(&script);
                            } else {
                                set_panel.set("detail".into());
                                set_detail.set(id.clone());
                            }
                        }
                    }
                >{if installed { "ABRIR" } else { "DISPONIBLE PARA INSTALAR" }}</button>
                <button class="square" title="Guardar" aria-label="Guardar">"⌑"</button>
                <button
                    class="square"
                    title="Más opciones"
                    aria-label="Más opciones"
                    on:click=move |_| {
                        set_detail.set(detail_id.clone());
                        set_panel.set("detail".into());
                    }
                >"…"</button>
            </div>
        </article>
    }
}

#[component]
fn SourcesPanel() -> impl IntoView {
    view! {
        <section class="section sources">
            <div class="section-head">
                <span class="section-title">"FUENTES DEL CATÁLOGO"</span>
                <span class="section-count">"01"</span>
            </div>
            <div class="source-card">
                <div>
                    <div class="source-name">"INFERNAL / STABLE"</div>
                    <div class="source-url">"https://raw.githubusercontent.com/Infernalcorp/infernal-catalog/main/catalog.json"</div>
                </div>
                <span class="source-state">"ACTIVA"</span>
            </div>
            <div class="source-card">
                <div>
                    <div class="source-name">"GITHUB RELEASES"</div>
                    <div class="source-url">"https://github.com/infernal-studio"</div>
                </div>
                <span class="source-state">"PÚBLICA"</span>
            </div>
            <p class="hint">"Las fuentes adicionales se configuran en la fase de hub."</p>
        </section>
    }
}
