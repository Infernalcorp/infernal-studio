#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod catalog;
mod commands;
mod model;
mod paths;
mod state;
mod updates;
mod util;

#[cfg(target_os = "windows")]
mod appicon;
#[cfg(target_os = "windows")]
mod artcraft_catalog;
#[cfg(target_os = "windows")]
mod external;
#[cfg(target_os = "windows")]
mod fileinfo;

use tauri::menu::MenuBuilder;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use model::Settings;
use paths::AppPaths;
use state::AppState;

fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn build_tray(app: &mut tauri::App) -> tauri::Result<()> {
    let menu = MenuBuilder::new(app)
        .text("show", "Abrir Infernal Studio")
        .separator()
        .text("refresh", "Comprobar catálogo")
        .text("folder", "Abrir carpeta de apps")
        .separator()
        .text("quit", "Salir")
        .build()?;

    let mut builder = TrayIconBuilder::with_id("infernal-tray")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("Infernal Studio")
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show_window(app),
            "refresh" => {
                let app = app.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    let _ = catalog::refresh(&app, true);
                });
            }
            "folder" => {
                let _ = commands::open_launcher_folder(app.clone(), "apps".to_string());
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            show_window(app);
            if let Some(id) = commands::launch_arg_from(&args) {
                let handle = app.clone();
                std::thread::spawn(move || {
                    if let Err(error) = commands::launch_by_id(&handle, &id) {
                        handle
                            .state::<AppState>()
                            .paths
                            .log("ERROR", &format!("segunda instancia: {error}"));
                    }
                });
            }
        }))
        .setup(|app| {
            let paths = AppPaths::resolve(app.handle());
            paths.ensure()?;
            if !paths.settings_file().exists() {
                let _ = state::save_settings(&paths, &Settings::default());
            }
            let state = AppState::new(paths);
            state.paths.log("INFO", "launcher iniciado");
            app.manage(state);
            build_tray(app)?;
            catalog::spawn_auto_checker(app.handle().clone());

            // Catálogo de ArtCraft en segundo plano + avisos de versión nueva.
            #[cfg(target_os = "windows")]
            {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(3));
                    loop {
                        if crate::artcraft_catalog::ensure(&handle, true).is_some() {
                            commands::notify_custom_updates(&handle);
                            state::emit_snapshot(&handle);
                        }
                        std::thread::sleep(std::time::Duration::from_secs(6 * 60 * 60));
                    }
                });
            }

            // Abrir una app directamente desde un acceso directo.
            let args: Vec<String> = std::env::args().collect();
            if let Some(id) = commands::launch_arg_from(&args) {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(1200));
                    handle
                        .state::<AppState>()
                        .paths
                        .log("INFO", &format!("acceso directo: abriendo {id}"));
                    if let Err(error) = commands::launch_by_id(&handle, &id) {
                        handle
                            .state::<AppState>()
                            .paths
                            .log("ERROR", &format!("acceso directo: {error}"));
                    }
                });
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                let close_to_tray = app.state::<AppState>().settings().close_to_tray;
                if close_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::snapshot,
            commands::refresh_catalog,
            commands::get_settings,
            commands::save_settings,
            commands::add_source,
            commands::remove_source,
            commands::toggle_source,
            commands::test_source,
            commands::install_app,
            commands::update_app,
            commands::repair_app,
            commands::update_all,
            commands::cancel_job,
            commands::rollback_app,
            commands::uninstall_app,
            commands::launch_app,
            commands::close_app,
            commands::open_app_folder,
            commands::open_launcher_folder,
            commands::open_url,
            commands::pick_executable,
            commands::add_custom_app,
            commands::set_custom_app_section,
            commands::create_section,
            commands::update_custom_app,
            commands::check_custom_updates,
            commands::remove_custom_app,
            commands::launch_custom_app,
            commands::close_custom_app,
            commands::open_custom_app_folder,
            commands::create_app_shortcut,
            commands::adopt_external_app,
            commands::remove_external_app,
            commands::mark_notifications_read,
            commands::mark_all_notifications_read,
            commands::clear_notifications,
            commands::check_self_update,
            commands::download_self_update,
            commands::install_self_update,
            commands::export_diagnostics,
            commands::window_minimize,
            commands::window_toggle_maximize,
            commands::window_close,
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar Infernal Studio");
}
