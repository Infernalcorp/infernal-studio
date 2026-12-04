#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use base64::Engine;
use tauri::Manager;

/// Guarda un archivo exportado con el diálogo nativo de Windows.
/// `data` llega en base64 para no serializar arrays enormes por el IPC.
#[tauri::command]
fn save_export(name: String, data: String) -> Result<Option<String>, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.as_bytes())
        .map_err(|e| format!("Contenido inválido: {e}"))?;

    let path = rfd::FileDialog::new()
        .set_title("Guardar desde ASCII Studio")
        .set_file_name(&name)
        .save_file();

    let Some(path) = path else {
        return Ok(None);
    };
    std::fs::write(&path, bytes).map_err(|e| format!("No se pudo escribir el archivo: {e}"))?;
    Ok(Some(path.to_string_lossy().to_string()))
}

#[tauri::command]
fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![save_export, app_version])
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_focus();
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error al iniciar ASCII Studio");
}
