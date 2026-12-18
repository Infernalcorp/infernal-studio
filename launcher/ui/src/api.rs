//! Puente tipado con los comandos de Tauri.
//!
//! No se usa `eval`: se invoca `window.__TAURI__.core.invoke` a través de
//! `wasm-bindgen`, con errores y deserialización controlados.

use serde::de::DeserializeOwned;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;

use crate::models::{JobInfo, SelfUpdateInfo, Settings, Snapshot, SourceTest};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = invoke, catch)]
    async fn tauri_invoke(command: &str, args: JsValue) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "event"], js_name = listen, catch)]
    async fn tauri_listen(event: &str, handler: &js_sys::Function) -> Result<JsValue, JsValue>;
}

fn js_error(value: JsValue) -> String {
    value
        .as_string()
        .or_else(|| {
            js_sys::JSON::stringify(&value)
                .ok()
                .and_then(|text| text.as_string())
        })
        .unwrap_or_else(|| "Error desconocido de Tauri".to_string())
}

fn object(pairs: Vec<(&str, JsValue)>) -> JsValue {
    let object = js_sys::Object::new();
    for (key, value) in pairs {
        let _ = js_sys::Reflect::set(&object, &JsValue::from_str(key), &value);
    }
    object.into()
}

fn optional(value: &Option<String>) -> JsValue {
    value
        .as_ref()
        .map(|text| JsValue::from_str(text))
        .unwrap_or(JsValue::NULL)
}

async fn call<T: DeserializeOwned>(command: &str, args: JsValue) -> Result<T, String> {
    match tauri_invoke(command, args).await {
        Ok(value) => serde_wasm_bindgen::from_value(value)
            .map_err(|error| format!("Respuesta inesperada: {error}")),
        Err(error) => Err(js_error(error)),
    }
}

pub async fn snapshot() -> Result<Snapshot, String> {
    call("snapshot", JsValue::UNDEFINED).await
}

pub async fn refresh_catalog(force: bool) -> Result<Snapshot, String> {
    call(
        "refresh_catalog",
        object(vec![("force", JsValue::from_bool(force))]),
    )
    .await
}

pub async fn save_settings(settings: Settings) -> Result<Snapshot, String> {
    let value = serde_wasm_bindgen::to_value(&settings).map_err(|error| error.to_string())?;
    call("save_settings", object(vec![("settings", value)])).await
}

pub async fn add_source(name: String, url: String) -> Result<Snapshot, String> {
    call(
        "add_source",
        object(vec![
            ("name", JsValue::from_str(&name)),
            ("url", JsValue::from_str(&url)),
            ("channel", JsValue::NULL),
        ]),
    )
    .await
}

pub async fn remove_source(id: String) -> Result<Snapshot, String> {
    call(
        "remove_source",
        object(vec![("id", JsValue::from_str(&id))]),
    )
    .await
}

pub async fn toggle_source(id: String, enabled: bool) -> Result<Snapshot, String> {
    call(
        "toggle_source",
        object(vec![
            ("id", JsValue::from_str(&id)),
            ("enabled", JsValue::from_bool(enabled)),
        ]),
    )
    .await
}

pub async fn test_source(id: String) -> Result<SourceTest, String> {
    call("test_source", object(vec![("id", JsValue::from_str(&id))])).await
}

pub async fn install_app(id: String) -> Result<JobInfo, String> {
    call("install_app", object(vec![("id", JsValue::from_str(&id))])).await
}

pub async fn repair_app(id: String) -> Result<JobInfo, String> {
    call("repair_app", object(vec![("id", JsValue::from_str(&id))])).await
}

pub async fn update_app(id: String, close_running: bool) -> Result<JobInfo, String> {
    call(
        "update_app",
        object(vec![
            ("id", JsValue::from_str(&id)),
            ("closeRunning", JsValue::from_bool(close_running)),
        ]),
    )
    .await
}

pub async fn update_all() -> Result<Vec<JobInfo>, String> {
    call("update_all", JsValue::UNDEFINED).await
}

pub async fn adopt_external_app(id: String) -> Result<(), String> {
    call(
        "adopt_external_app",
        object(vec![("id", JsValue::from_str(&id))]),
    )
    .await
}

pub async fn remove_external_app(id: String) -> Result<(), String> {
    call(
        "remove_external_app",
        object(vec![("id", JsValue::from_str(&id))]),
    )
    .await
}

pub async fn cancel_job(job_id: String) -> Result<(), String> {
    call(
        "cancel_job",
        object(vec![("jobId", JsValue::from_str(&job_id))]),
    )
    .await
}

pub async fn rollback_app(id: String, version: String) -> Result<Snapshot, String> {
    call(
        "rollback_app",
        object(vec![
            ("id", JsValue::from_str(&id)),
            ("version", JsValue::from_str(&version)),
            ("confirmed", JsValue::from_bool(true)),
        ]),
    )
    .await
}

pub async fn uninstall_app(id: String, version: Option<String>) -> Result<Snapshot, String> {
    call(
        "uninstall_app",
        object(vec![
            ("id", JsValue::from_str(&id)),
            ("version", optional(&version)),
        ]),
    )
    .await
}

pub async fn launch_app(id: String) -> Result<Snapshot, String> {
    call("launch_app", object(vec![("id", JsValue::from_str(&id))])).await
}

pub async fn close_app(id: String) -> Result<Snapshot, String> {
    call("close_app", object(vec![("id", JsValue::from_str(&id))])).await
}

pub async fn open_app_folder(id: String) -> Result<(), String> {
    call(
        "open_app_folder",
        object(vec![("id", JsValue::from_str(&id))]),
    )
    .await
}

pub async fn open_launcher_folder(kind: String) -> Result<(), String> {
    call(
        "open_launcher_folder",
        object(vec![("kind", JsValue::from_str(&kind))]),
    )
    .await
}

pub async fn open_url(url: String) -> Result<(), String> {
    call("open_url", object(vec![("url", JsValue::from_str(&url))])).await
}

pub async fn pick_executable() -> Result<Option<String>, String> {
    call("pick_executable", JsValue::UNDEFINED).await
}

pub async fn add_custom_app(
    name: String,
    path: String,
    args: String,
    section: Option<String>,
) -> Result<Snapshot, String> {
    call(
        "add_custom_app",
        object(vec![
            ("name", JsValue::from_str(&name)),
            ("path", JsValue::from_str(&path)),
            ("args", JsValue::from_str(&args)),
            ("section", optional(&section)),
        ]),
    )
    .await
}

pub async fn set_custom_app_section(
    id: String,
    section: Option<String>,
) -> Result<Snapshot, String> {
    call(
        "set_custom_app_section",
        object(vec![
            ("id", JsValue::from_str(&id)),
            ("section", optional(&section)),
        ]),
    )
    .await
}

pub async fn create_section(
    id: String,
    name: String,
    app_id: Option<String>,
) -> Result<Snapshot, String> {
    call(
        "create_section",
        object(vec![
            ("id", JsValue::from_str(&id)),
            ("name", JsValue::from_str(&name)),
            ("appId", optional(&app_id)),
        ]),
    )
    .await
}

pub async fn update_custom_app(id: String) -> Result<JobInfo, String> {
    call(
        "update_custom_app",
        object(vec![("id", JsValue::from_str(&id))]),
    )
    .await
}

pub async fn check_custom_updates() -> Result<Snapshot, String> {
    call("check_custom_updates", JsValue::UNDEFINED).await
}

pub async fn remove_custom_app(id: String) -> Result<Snapshot, String> {
    call(
        "remove_custom_app",
        object(vec![("id", JsValue::from_str(&id))]),
    )
    .await
}

pub async fn launch_custom_app(id: String) -> Result<Snapshot, String> {
    call(
        "launch_custom_app",
        object(vec![("id", JsValue::from_str(&id))]),
    )
    .await
}

pub async fn close_custom_app(id: String) -> Result<Snapshot, String> {
    call(
        "close_custom_app",
        object(vec![("id", JsValue::from_str(&id))]),
    )
    .await
}

pub async fn open_custom_app_folder(id: String) -> Result<(), String> {
    call(
        "open_custom_app_folder",
        object(vec![("id", JsValue::from_str(&id))]),
    )
    .await
}

pub async fn create_app_shortcut(id: String) -> Result<usize, String> {
    call(
        "create_app_shortcut",
        object(vec![("id", JsValue::from_str(&id))]),
    )
    .await
}

pub async fn mark_notifications_read(ids: Vec<String>) -> Result<Snapshot, String> {
    let value = serde_wasm_bindgen::to_value(&ids).map_err(|error| error.to_string())?;
    call("mark_notifications_read", object(vec![("ids", value)])).await
}

pub async fn mark_all_notifications_read() -> Result<Snapshot, String> {
    call("mark_all_notifications_read", JsValue::UNDEFINED).await
}

pub async fn clear_notifications() -> Result<Snapshot, String> {
    call("clear_notifications", JsValue::UNDEFINED).await
}

pub async fn check_self_update() -> Result<SelfUpdateInfo, String> {
    call("check_self_update", JsValue::UNDEFINED).await
}

pub async fn download_self_update() -> Result<SelfUpdateInfo, String> {
    call("download_self_update", JsValue::UNDEFINED).await
}

pub async fn install_self_update(path: String) -> Result<(), String> {
    call(
        "install_self_update",
        object(vec![("path", JsValue::from_str(&path))]),
    )
    .await
}

pub async fn export_diagnostics() -> Result<String, String> {
    call("export_diagnostics", JsValue::UNDEFINED).await
}

pub async fn window_minimize() -> Result<(), String> {
    call("window_minimize", JsValue::UNDEFINED).await
}

pub async fn window_toggle_maximize() -> Result<(), String> {
    call("window_toggle_maximize", JsValue::UNDEFINED).await
}

pub async fn window_close() -> Result<(), String> {
    call("window_close", JsValue::UNDEFINED).await
}

/// Escucha un evento de Tauri y entrega solo su `payload`.
pub fn on_event<F>(name: &'static str, mut handler: F)
where
    F: FnMut(JsValue) + 'static,
{
    spawn_local(async move {
        let closure = Closure::<dyn FnMut(JsValue)>::new(move |event: JsValue| {
            let payload = js_sys::Reflect::get(&event, &JsValue::from_str("payload"))
                .unwrap_or(JsValue::NULL);
            handler(payload);
        });
        let function: &js_sys::Function = closure.as_ref().unchecked_ref();
        let _ = tauri_listen(name, function).await;
        closure.forget();
    });
}
