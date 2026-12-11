//! Punto de entrada de la interfaz de Infernal Studio.

mod api;
mod components;
mod ctx;
mod i18n;
mod icons;
mod models;

use leptos::*;
use wasm_bindgen::JsCast;

use components::*;
use ctx::Ctx;
use models::Snapshot;

fn main() {
    console_error_panic_hook::set_once();
    mount_to_body(App);
}

#[component]
fn App() -> impl IntoView {
    let (snapshot, set_snapshot) = create_signal(None::<Snapshot>);
    let (tab, set_tab) = create_signal("infernal".to_string());
    let (panel, set_panel) = create_signal(String::new());
    let (settings_section, set_settings_section) = create_signal("general".to_string());
    let (detail_id, set_detail_id) = create_signal(String::new());
    let (toast, set_toast) = create_signal(None::<ctx::Toast>);
    let (confirm, set_confirm) = create_signal(None::<ctx::Confirm>);
    let (refreshing, set_refreshing) = create_signal(false);
    let (self_update, set_self_update) = create_signal(None::<models::SelfUpdateInfo>);
    let (busy, set_busy) = create_signal(None::<ctx::Busy>);

    let (query, set_query) = create_signal(String::new());
    let (filter, set_filter) = create_signal("all".to_string());
    let (view, set_view) = create_signal("grid".to_string());
    let (sort, set_sort) = create_signal("name".to_string());

    let ctx = Ctx {
        snapshot,
        set_snapshot,
        tab,
        set_tab,
        panel,
        set_panel,
        settings_section,
        set_settings_section,
        detail_id,
        set_detail_id,
        toast,
        set_toast,
        confirm,
        set_confirm,
        refreshing,
        set_refreshing,
        self_update,
        set_self_update,
        busy,
        set_busy,
    };
    provide_context(ctx);

    let search_ref = create_node_ref::<leptos::html::Input>();

    // Estado inicial, ajustes persistidos y primera comprobación.
    spawn_local(async move {
        let mut auto_updates = true;
        match api::snapshot().await {
            Ok(snapshot) => {
                auto_updates = snapshot.settings.auto_check_updates;
                set_view.set(snapshot.settings.view_mode.clone());
                set_sort.set(snapshot.settings.sort.clone());
                set_snapshot.set(Some(snapshot));
            }
            Err(error) => ctx.error(error),
        }
        // La auto-comprobación puede terminar antes de que la interfaz
        // registre sus eventos. Recuperamos su resultado al montar sin
        // volver a golpear la red si ya se comprobó hace poco.
        if let Ok(snapshot) = api::refresh_catalog(false).await {
            set_snapshot.set(Some(snapshot));
        }
        if let Ok(snapshot) = api::check_custom_updates().await {
            set_snapshot.set(Some(snapshot));
        }
        if auto_updates {
            if let Ok(info) = api::check_self_update().await {
                set_self_update.set(Some(info));
            }
        }
    });

    // Eventos del backend.
    api::on_event("snapshot://changed", move |payload| {
        if let Ok(snapshot) = serde_wasm_bindgen::from_value::<Snapshot>(payload) {
            set_snapshot.set(Some(snapshot));
        }
    });

    api::on_event("job://updated", move |payload| {
        if let Ok(job) = serde_wasm_bindgen::from_value::<models::JobInfo>(payload) {
            if job.done {
                if job.success {
                    ctx.ok(format!("{} lista.", job.app_name));
                } else if let Some(error) = job.error.clone() {
                    ctx.error(error);
                } else {
                    ctx.info(format!("{} cancelada.", job.app_name));
                }
            }
            set_snapshot.update(|current| {
                if let Some(current) = current.as_mut() {
                    if let Some(existing) = current.jobs.iter_mut().find(|item| item.id == job.id) {
                        *existing = job.clone();
                    } else {
                        current.jobs.push(job.clone());
                    }
                }
            });
        }
    });

    // Comprobación periódica del launcher (cada 6 horas) sin bloquear la UI.
    let update_interval = gloo_timers::callback::Interval::new(6 * 60 * 60 * 1000, move || {
        let enabled = ctx
            .snapshot
            .get_untracked()
            .map(|snapshot| snapshot.settings.auto_check_updates)
            .unwrap_or(false);
        if enabled {
            ctx.check_self_update_silent();
        }
    });
    update_interval.forget();

    // Atajo de búsqueda: Ctrl/Cmd + K.
    let _ = window_event_listener(leptos::ev::keydown, move |event: web_sys::KeyboardEvent| {
        if (event.ctrl_key() || event.meta_key()) && event.key().eq_ignore_ascii_case("k") {
            event.prevent_default();
            if let Some(input) = search_ref.get() {
                let _ = input.focus();
            }
        }
    });

    // Escape cierra el diálogo o panel abierto; "/" enfoca la búsqueda cuando
    // el foco no está en un campo de texto.
    let _ = window_event_listener(leptos::ev::keydown, move |event: web_sys::KeyboardEvent| {
        let key = event.key();
        if key == "Escape" {
            if ctx.confirm.get_untracked().is_some() {
                ctx.set_confirm.set(None);
            } else if !ctx.panel.get_untracked().is_empty() {
                ctx.set_panel.set(String::new());
            } else if !ctx.detail_id.get_untracked().is_empty() {
                ctx.set_detail_id.set(String::new());
            }
            return;
        }
        let typing = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::HtmlElement>().ok())
            .map(|element| {
                let tag = element.tag_name().to_lowercase();
                tag == "input"
                    || tag == "textarea"
                    || tag == "select"
                    || element.is_content_editable()
            })
            .unwrap_or(false);
        if key == "/" && !typing {
            event.prevent_default();
            if let Some(input) = search_ref.get() {
                let _ = input.focus();
            }
        }
    });

    let loading = move || ctx.snapshot.get().is_none();
    let reduce_motion = move || {
        ctx.snapshot
            .get()
            .map(|snapshot| snapshot.settings.reduce_motion)
            .unwrap_or(false)
    };

    view! {
        <div class="app-shell" class:reduce-motion=reduce_motion>
            <Topbar/>
            <SuiteBar/>
            <Show
                when=move || ctx.tab.get() == "infernal"
                fallback=|| view! { <MyAppsPanel/> }
            >
                <FilterBar
                    query=query
                    set_query=set_query
                    filter=filter
                    set_filter=set_filter
                    view=view
                    set_view=set_view
                    sort=sort
                    set_sort=set_sort
                    search_ref=search_ref
                />
                <Show
                    when=loading
                    fallback=move || view! {
                        <CatalogView query=query filter=filter view=view sort=sort/>
                    }
                >
                    <Loading/>
                </Show>
            </Show>

            <Footer/>

            <Show when=move || ctx.panel.get() == "detail">
                <DetailPanel/>
            </Show>
            <Show when=move || ctx.panel.get() == "settings">
                <SettingsPanel/>
            </Show>
            <Show when=move || ctx.panel.get() == "notifications">
                <NotificationsPanel/>
            </Show>

            <ActivityDock/>
            <LoadingOverlay/>
            <SelfUpdateModal/>
            <Onboarding/>
            <ConfirmDialog/>
            <ToastView/>
        </div>
    }
}
