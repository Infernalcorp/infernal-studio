#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::Manager;

/// Lanza la versión instalada más reciente de una app del hub.
#[tauri::command]
fn launch_app(id: String, app: tauri::AppHandle) -> Result<(), String> {
    let root = app
        .path()
        .app_local_data_dir()
        .map_err(|error| error.to_string())?
        .join("apps");
    let installed = infernal_hub::scan_installed(&root)
        .map_err(|error| error.to_string())?
        .into_iter()
        .find(|app| app.id == id)
        .ok_or_else(|| format!("{id} no está instalada en {}", root.display()))?;
    infernal_hub::launch(&installed)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![launch_app])
        .run(tauri::generate_context!())
        .expect("error al iniciar Infernal Studio");
}
