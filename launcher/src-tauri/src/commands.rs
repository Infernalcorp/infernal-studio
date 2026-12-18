//! Comandos expuestos a la interfaz.
//!
//! Las operaciones lentas (red, disco, registro) se ejecutan en
//! `spawn_blocking` para no bloquear el hilo de la ventana.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use infernal_protocol::{AppManifest, PlatformAsset};
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use crate::model::{
    CatalogSource, CustomAppRecord, JobInfo, Notification, SelfUpdateInfo, Settings, Snapshot,
    SourceTest,
};
use crate::state::{self, AppState, Job};
use crate::util;

#[tauri::command]
pub fn snapshot(app: AppHandle) -> Result<Snapshot, String> {
    state::build_snapshot(&app)
}

#[tauri::command]
pub async fn refresh_catalog(app: AppHandle, force: Option<bool>) -> Result<Snapshot, String> {
    let force = force.unwrap_or(true);
    tauri::async_runtime::spawn_blocking(move || crate::catalog::refresh(&app, force))
        .await
        .map_err(|error| format!("la comprobación del catálogo se interrumpió: {error}"))?
}

#[tauri::command]
pub fn get_settings(app: AppHandle) -> Settings {
    app.state::<AppState>().settings()
}

#[tauri::command]
pub fn save_settings(app: AppHandle, mut settings: Settings) -> Result<Snapshot, String> {
    settings.check_interval_minutes = settings.check_interval_minutes.max(5);
    settings.keep_versions = settings.keep_versions.clamp(1, 10);
    if !matches!(settings.view_mode.as_str(), "grid" | "list") {
        settings.view_mode = "grid".to_string();
    }
    sanitize_settings(&mut settings);
    let valid_sections: Vec<String> = settings
        .app_sections
        .iter()
        .map(|section| section.id.clone())
        .collect();
    {
        let state = app.state::<AppState>();
        *state.settings.lock().unwrap() = settings;
        state.save_settings()?;
    }
    {
        // Una sección eliminada devuelve sus apps a la lista general.
        let state = app.state::<AppState>();
        let mut apps = state.custom_apps.lock().unwrap();
        let mut changed = false;
        for app in apps.iter_mut() {
            if let Some(section) = app.section.as_deref() {
                if !valid_sections.iter().any(|id| id == section) {
                    app.section = None;
                    changed = true;
                }
            }
        }
        if changed {
            state::save_custom_apps(&state.paths, &apps)?;
        }
    }
    state::emit_snapshot(&app);
    state::build_snapshot(&app)
}

fn sanitize_settings(settings: &mut Settings) {
    settings
        .app_sections
        .retain(|section| !section.id.trim().is_empty() && !section.name.trim().is_empty());
    for section in &mut settings.app_sections {
        section.id = section.id.trim().to_string();
        section.name = section.name.trim().chars().take(40).collect();
    }
    let mut ids = std::collections::HashSet::new();
    let mut names = std::collections::HashSet::new();
    settings.app_sections.retain(|section| {
        ids.insert(section.id.clone()) && names.insert(section.name.to_lowercase())
    });
}

#[tauri::command]
pub async fn add_source(
    app: AppHandle,
    name: String,
    url: String,
    channel: Option<String>,
) -> Result<Snapshot, String> {
    let name = name.trim().to_string();
    let url = url.trim().to_string();
    if name.is_empty() {
        return Err("La fuente necesita un nombre.".to_string());
    }
    if !util::valid_http_url(&url) {
        return Err("La URL debe empezar por https:// y no contener espacios.".to_string());
    }
    let id = slug(&name);
    {
        let state = app.state::<AppState>();
        let mut settings = state.settings.lock().unwrap();
        if settings
            .sources
            .iter()
            .any(|source| source.id == id || source.url == url)
        {
            return Err("Esa fuente ya existe.".to_string());
        }
        let priority = settings
            .sources
            .iter()
            .map(|source| source.priority)
            .max()
            .unwrap_or(0)
            + 10;
        settings.sources.push(CatalogSource {
            id,
            name,
            url,
            signature_url: None,
            channel: channel.unwrap_or_else(|| "stable".to_string()),
            enabled: true,
            priority,
        });
        state.save_settings()?;
    }
    let refresh_app = app.clone();
    let _ =
        tauri::async_runtime::spawn_blocking(move || crate::catalog::refresh(&refresh_app, true))
            .await;
    state::emit_snapshot(&app);
    state::build_snapshot(&app)
}

#[tauri::command]
pub fn remove_source(app: AppHandle, id: String) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        let mut settings = state.settings.lock().unwrap();
        let before = settings.sources.len();
        settings.sources.retain(|source| source.id != id);
        if settings.sources.len() == before {
            return Err("No existe esa fuente.".to_string());
        }
        state.save_settings()?;
    }
    state::emit_snapshot(&app);
    state::build_snapshot(&app)
}

#[tauri::command]
pub fn toggle_source(app: AppHandle, id: String, enabled: bool) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        let mut settings = state.settings.lock().unwrap();
        let source = settings
            .sources
            .iter_mut()
            .find(|source| source.id == id)
            .ok_or_else(|| "No existe esa fuente.".to_string())?;
        source.enabled = enabled;
        state.save_settings()?;
    }
    state::emit_snapshot(&app);
    state::build_snapshot(&app)
}

#[tauri::command]
pub async fn test_source(app: AppHandle, id: String) -> Result<SourceTest, String> {
    let url = {
        let state = app.state::<AppState>();
        let settings = state.settings();
        settings
            .sources
            .iter()
            .find(|source| source.id == id)
            .map(|source| source.url.clone())
            .ok_or_else(|| "No existe esa fuente.".to_string())?
    };
    tauri::async_runtime::spawn_blocking(move || match infernal_hub::fetch_catalog(&url) {
        Ok(catalog) => SourceTest {
            source_id: String::new(),
            ok: true,
            apps: catalog.apps.len(),
            message: format!("Catálogo válido con {} apps.", catalog.apps.len()),
        },
        Err(error) => SourceTest {
            source_id: String::new(),
            ok: false,
            apps: 0,
            message: error.to_string(),
        },
    })
    .await
    .map_err(|error| error.to_string())
    .map(|mut test| {
        test.source_id = id;
        test
    })
}

#[tauri::command]
pub fn install_app(app: AppHandle, id: String) -> Result<JobInfo, String> {
    begin_install(&app, &id, "install")
}

#[tauri::command]
pub fn update_app(
    app: AppHandle,
    id: String,
    close_running: Option<bool>,
) -> Result<JobInfo, String> {
    begin_install_with(&app, &id, "update", close_running.unwrap_or(false), false)
}

#[tauri::command]
pub fn repair_app(app: AppHandle, id: String) -> Result<JobInfo, String> {
    begin_install_with(&app, &id, "repair", false, false)
}

#[tauri::command]
pub fn update_all(app: AppHandle) -> Result<Vec<JobInfo>, String> {
    let (catalog, installed, preferred_channel) = {
        let state = app.state::<AppState>();
        let catalog = state.catalog.read().unwrap().catalog.clone();
        let installed =
            infernal_hub::scan_installed(&state.paths.apps).map_err(|error| error.to_string())?;
        (catalog, installed, state.settings().channel)
    };
    let mut jobs = Vec::new();
    let mut busy = Vec::new();
    for app_installed in installed {
        let channel = installed_channel(&app_installed);
        let Some(manifest) = select_manifest(
            &catalog,
            &app_installed.id,
            Some(&channel),
            &preferred_channel,
        ) else {
            continue;
        };
        if !infernal_hub::update_available(&app_installed.version.to_string(), &manifest.version)
            .unwrap_or(false)
        {
            continue;
        }
        match begin_install(&app, &app_installed.id, "update") {
            Ok(job) => jobs.push(job),
            Err(error) => {
                let state = app.state::<AppState>();
                state.paths.log(
                    "WARN",
                    &format!("actualización omitida {}: {error}", app_installed.id),
                );
                if error.contains("en ejecución") || error.contains("abierta fuera") {
                    busy.push(manifest.name.clone());
                }
            }
        }
    }
    if !busy.is_empty() {
        let state = app.state::<AppState>();
        state.add_notification(Notification::new(
            "Actualización pendiente",
            format!("Cierra {} para actualizarla.", busy.join(", ")),
            "catalog",
        ));
    }
    Ok(jobs)
}

#[tauri::command]
pub fn cancel_job(app: AppHandle, job_id: String) -> Result<(), String> {
    let state = app.state::<AppState>();
    let jobs = state.jobs.lock().unwrap();
    let job = jobs
        .get(&job_id)
        .ok_or_else(|| "Ese trabajo ya no existe.".to_string())?;
    job.cancel.store(true, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
pub fn rollback_app(
    app: AppHandle,
    id: String,
    version: String,
    confirmed: Option<bool>,
) -> Result<Snapshot, String> {
    let state = app.state::<AppState>();
    let installed = infernal_hub::scan_installed(&state.paths.apps)
        .ok()
        .and_then(|apps| apps.into_iter().find(|app| app.id == id));
    if app_in_use(&state, &id, installed.as_ref()) {
        return Err("Cierra la app antes de cambiar de versión.".to_string());
    }
    let target = infernal_hub::parse_version(&version).map_err(|error| error.to_string())?;
    let current =
        infernal_hub::active_version(&state.paths.apps, &id).map_err(|error| error.to_string())?;
    let mut warnings = Vec::new();
    if !target.pre.is_empty() {
        warnings.push("es una versión preliminar (prerelease)");
    }
    if current.as_ref().is_some_and(|current| &target < current) {
        warnings.push("es anterior a la versión activa");
    }
    if !warnings.is_empty() && confirmed != Some(true) {
        return Err(format!(
            "v{version} {}; confirma el cambio para continuar.",
            warnings.join(" y ")
        ));
    }
    infernal_hub::set_active_version(&state.paths.apps, &id, &version)
        .map_err(|error| error.to_string())?;
    let _ = write_app_shortcuts(&app, &id, false);
    state
        .paths
        .log("INFO", &format!("{id} vuelve a la versión {version}"));
    state::emit_snapshot(&app);
    state::build_snapshot(&app)
}

#[tauri::command]
pub fn uninstall_app(
    app: AppHandle,
    id: String,
    version: Option<String>,
) -> Result<Snapshot, String> {
    let state = app.state::<AppState>();
    let installed = infernal_hub::scan_installed(&state.paths.apps)
        .ok()
        .and_then(|apps| apps.into_iter().find(|app| app.id == id));
    if app_in_use(&state, &id, installed.as_ref()) {
        return Err("Cierra la app antes de desinstalarla.".to_string());
    }
    let app_name = infernal_hub::scan_installed(&state.paths.apps)
        .ok()
        .and_then(|apps| apps.into_iter().find(|app| app.id == id))
        .and_then(|app| app.manifest)
        .map(|manifest| manifest.name)
        .unwrap_or_else(|| id.clone());
    let removed = infernal_hub::uninstall(&state.paths.apps, &id, version.as_deref())
        .map_err(|error| error.to_string())?;
    if !removed {
        return Err(format!("{id} no estaba instalada."));
    }
    remove_app_shortcuts(&app, &app_name);
    state.paths.log("INFO", &format!("desinstalada {id}"));
    state.add_notification(Notification::new(
        format!("{id} desinstalada"),
        "La aplicación se eliminó del launcher.",
        "uninstall",
    ));
    state::emit_snapshot(&app);
    state::build_snapshot(&app)
}

fn launch_installed(app: &AppHandle, id: &str) -> Result<(), String> {
    let state = app.state::<AppState>();
    if state.running.lock().unwrap().contains_key(id) {
        return Ok(());
    }
    let installed = infernal_hub::scan_installed(&state.paths.apps)
        .map_err(|error| error.to_string())?
        .into_iter()
        .find(|app| app.id == id)
        .ok_or_else(|| format!("{id} no está instalada."))?;
    let mut child = infernal_hub::launch(&installed).map_err(|error| error.to_string())?;
    let pid = child.id();
    state.running.lock().unwrap().insert(id.to_string(), pid);
    state
        .paths
        .log("INFO", &format!("lanzada {id} (pid {pid})"));

    let task_app = app.clone();
    let task_id = id.to_string();
    std::thread::spawn(move || {
        let _ = child.wait();
        let state = task_app.state::<AppState>();
        state.running.lock().unwrap().remove(&task_id);
        state.paths.log("INFO", &format!("cerrada {task_id}"));
        state::emit_snapshot(&task_app);
    });
    Ok(())
}

#[tauri::command]
pub fn launch_app(app: AppHandle, id: String) -> Result<Snapshot, String> {
    launch_installed(&app, &id)?;
    state::emit_snapshot(&app);
    state::build_snapshot(&app)
}

/// Punto de entrada para abrir una app desde un acceso directo.
///
/// Si el catálogo ya conocido (caché) tiene una versión más nueva, se instala
/// primero y la app se abre al terminar. Las versiones fijadas a mano con un
/// rollback se respetan. Si la actualización falla, se abre la versión actual.
pub fn launch_by_id(app: &AppHandle, id: &str) -> Result<(), String> {
    let state = app.state::<AppState>();
    let installed = infernal_hub::scan_installed(&state.paths.apps)
        .map_err(|error| error.to_string())?
        .into_iter()
        .find(|app| app.id == id)
        .ok_or_else(|| format!("{id} no está instalada."))?;
    let settings = state.settings();
    if settings.update_on_launch
        && !installed_is_pinned(&state.paths, id)
        && !app_in_use(&state, id, Some(&installed))
    {
        let catalog = state.catalog.read().unwrap().catalog.clone();
        let channel = installed_channel(&installed);
        if let Some(manifest) = select_manifest(&catalog, id, Some(&channel), &settings.channel) {
            if infernal_hub::update_available(&installed.version.to_string(), &manifest.version)
                .unwrap_or(false)
            {
                match begin_install_with(app, id, "update", false, true) {
                    Ok(_) => {
                        state.paths.log(
                            "INFO",
                            &format!("acceso directo: actualizando {id} antes de abrir"),
                        );
                        return Ok(());
                    }
                    Err(error) => state.paths.log(
                        "WARN",
                        &format!("acceso directo: no se pudo actualizar {id}: {error}"),
                    ),
                }
            }
        }
    }
    launch_installed(app, id)?;
    state::emit_snapshot(app);
    Ok(())
}

#[tauri::command]
pub fn close_app(app: AppHandle, id: String) -> Result<Snapshot, String> {
    let pid = {
        let state = app.state::<AppState>();
        let pid = state.running.lock().unwrap().get(&id).copied();
        pid
    };
    let pid = pid.ok_or_else(|| "La aplicación no está en ejecución.".to_string())?;
    util::kill_pid(pid).map_err(|error| format!("No se pudo cerrar: {error}"))?;
    let state = app.state::<AppState>();
    state.running.lock().unwrap().remove(&id);
    state
        .paths
        .log("INFO", &format!("cerrada {id} a petición del usuario"));
    state::emit_snapshot(&app);
    state::build_snapshot(&app)
}

#[tauri::command]
pub fn open_app_folder(app: AppHandle, id: String) -> Result<(), String> {
    let state = app.state::<AppState>();
    let installed = infernal_hub::scan_installed(&state.paths.apps)
        .map_err(|error| error.to_string())?
        .into_iter()
        .find(|app| app.id == id)
        .ok_or_else(|| format!("{id} no está instalada."))?;
    let folder = installed
        .path
        .parent()
        .ok_or_else(|| "No se pudo resolver la carpeta.".to_string())?;
    util::open_folder(folder).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn open_launcher_folder(app: AppHandle, kind: String) -> Result<(), String> {
    let state = app.state::<AppState>();
    let path = match kind.as_str() {
        "apps" => state.paths.apps.clone(),
        "logs" => state.paths.logs.clone(),
        "downloads" => state.paths.downloads.clone(),
        _ => state.paths.data.clone(),
    };
    util::open_folder(&path).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn open_url(url: String) -> Result<(), String> {
    if !util::valid_http_url(&url) {
        return Err("Solo se pueden abrir enlaces http o https.".to_string());
    }
    util::open_external(&url).map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn pick_executable() -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("Selecciona una aplicación")
            .add_filter("Aplicaciones", &["exe", "bat", "cmd"])
            .pick_file()
            .map(|path| path.to_string_lossy().to_string())
    })
    .await
    .map_err(|error| error.to_string())
}

fn unique_custom_id(existing: &[CustomAppRecord], base: &str) -> String {
    let base = if base.is_empty() { "app" } else { base };
    if !existing.iter().any(|app| app.id == base) {
        return base.to_string();
    }
    let mut index = 2;
    loop {
        let candidate = format!("{base}-{index}");
        if !existing.iter().any(|app| app.id == candidate) {
            return candidate;
        }
        index += 1;
    }
}

fn extract_icon(path: &std::path::Path) -> (Option<String>, Option<String>) {
    #[cfg(target_os = "windows")]
    {
        if let Some(icon) = crate::appicon::extract(path) {
            return (Some(icon.data_url), Some(icon.accent));
        }
    }
    let _ = path;
    (None, None)
}

#[tauri::command]
pub fn add_custom_app(
    app: AppHandle,
    name: String,
    path: String,
    args: Option<String>,
    section: Option<String>,
) -> Result<Snapshot, String> {
    let path_buf = std::path::PathBuf::from(path.trim());
    if !path_buf.is_file() {
        return Err("El archivo seleccionado no existe.".to_string());
    }
    let extension = path_buf
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !matches!(extension.as_str(), "exe" | "bat" | "cmd") {
        return Err("Selecciona un archivo .exe, .bat o .cmd.".to_string());
    }
    let fallback_name = path_buf
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .unwrap_or_else(|| "Aplicación".to_string());
    let name = {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            fallback_name
        } else {
            trimmed.to_string()
        }
    };
    let path_text = path_buf.to_string_lossy().to_string();
    let section = section.filter(|id| {
        app.state::<AppState>()
            .settings()
            .app_sections
            .iter()
            .any(|section| &section.id == id)
    });
    let (icon, accent) = extract_icon(&path_buf);
    let version = file_version(&path_buf);
    let (catalog_id, artcraft_id, version, notified_version) = {
        let state = app.state::<AppState>();
        let catalog = state.catalog.read().unwrap().catalog.clone();
        let artcraft = state.artcraft_catalog.lock().unwrap().clone();
        let probe = CustomAppRecord {
            id: String::new(),
            name: name.clone(),
            path: path_text.clone(),
            args: String::new(),
            icon: None,
            accent: None,
            section: None,
            catalog_id: None,
            artcraft_id: None,
            version: version.clone(),
            origin: None,
            notified_version: None,
        };
        let resolved = crate::updates::resolve(&probe, &catalog, artcraft.as_ref());
        (
            resolved.catalog_id,
            resolved.artcraft_id,
            resolved.version.or(version),
            resolved.latest,
        )
    };
    {
        let state = app.state::<AppState>();
        let mut apps = state.custom_apps.lock().unwrap();
        if apps
            .iter()
            .any(|existing| existing.path.eq_ignore_ascii_case(&path_text))
        {
            return Err("Esa aplicación ya está añadida.".to_string());
        }
        let id = unique_custom_id(&apps, &slug(&name));
        apps.push(CustomAppRecord {
            id,
            name: name.clone(),
            path: path_text,
            args: args.unwrap_or_default(),
            icon,
            accent,
            section,
            catalog_id,
            artcraft_id,
            version,
            origin: Some("local".to_string()),
            notified_version,
        });
        state::save_custom_apps(&state.paths, &apps)?;
        state
            .paths
            .log("INFO", &format!("app personal añadida: {name}"));
    }
    state::emit_snapshot(&app);
    state::build_snapshot(&app)
}

#[tauri::command]
pub fn set_custom_app_section(
    app: AppHandle,
    id: String,
    section: Option<String>,
) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        let section = section.filter(|sid| {
            state
                .settings()
                .app_sections
                .iter()
                .any(|candidate| &candidate.id == sid)
        });
        let mut apps = state.custom_apps.lock().unwrap();
        let record = apps
            .iter_mut()
            .find(|candidate| candidate.id == id)
            .ok_or_else(|| format!("{id} no está añadida."))?;
        record.section = section;
        state::save_custom_apps(&state.paths, &apps)?;
    }
    state::emit_snapshot(&app);
    state::build_snapshot(&app)
}

fn file_version(path: &std::path::Path) -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        crate::fileinfo::file_version(path)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
        None
    }
}

#[tauri::command]
pub fn create_section(
    app: AppHandle,
    id: String,
    name: String,
    app_id: Option<String>,
) -> Result<Snapshot, String> {
    let id = id.trim().to_string();
    let name: String = name.trim().chars().take(40).collect();
    if id.is_empty() || name.is_empty() {
        return Err("La sección necesita un nombre.".to_string());
    }
    let section = {
        let state = app.state::<AppState>();
        let settings_snapshot = {
            let mut settings = state.settings.lock().unwrap();
            if !settings.app_sections.iter().any(|section| section.id == id) {
                settings.app_sections.push(crate::model::AppSection {
                    id: id.clone(),
                    name,
                });
            }
            settings.clone()
        };
        state::save_settings(&state.paths, &settings_snapshot)?;
        id
    };
    if let Some(app_id) = app_id {
        let state = app.state::<AppState>();
        let mut apps = state.custom_apps.lock().unwrap();
        if let Some(record) = apps.iter_mut().find(|record| record.id == app_id) {
            record.section = Some(section);
        }
        state::save_custom_apps(&state.paths, &apps)?;
    }
    state::emit_snapshot(&app);
    state::build_snapshot(&app)
}

pub fn notify_custom_updates(app: &AppHandle) {
    let state = app.state::<AppState>();
    let catalog = state.catalog.read().unwrap().catalog.clone();
    let artcraft = state.artcraft_catalog.lock().unwrap().clone();
    let mut pending: Vec<(String, String, bool)> = Vec::new();
    {
        let mut apps = state.custom_apps.lock().unwrap();
        let mut changed = false;
        for record in apps.iter_mut() {
            let resolved = crate::updates::resolve(record, &catalog, artcraft.as_ref());
            if !resolved.update_available {
                continue;
            }
            let Some(latest) = resolved.latest.clone() else {
                continue;
            };
            if record.notified_version.as_deref() == Some(latest.as_str()) {
                continue;
            }
            record.notified_version = Some(latest.clone());
            pending.push((record.name.clone(), latest, resolved.updatable));
            changed = true;
        }
        if changed {
            let _ = state::save_custom_apps(&state.paths, &apps);
        }
    }
    for (name, latest, updatable) in pending {
        let body = if updatable {
            "Nueva versión disponible. Puedes actualizarla desde MIS APPS."
        } else {
            "Nueva versión disponible. Se actualizará al abrir la aplicación."
        };
        state.add_notification(Notification::new(
            format!("{name} v{latest}"),
            body,
            "update",
        ));
    }
}

#[tauri::command]
pub fn check_custom_updates(app: AppHandle) -> Result<Snapshot, String> {
    notify_custom_updates(&app);
    state::emit_snapshot(&app);
    state::build_snapshot(&app)
}

#[tauri::command]
pub fn update_custom_app(app: AppHandle, id: String) -> Result<JobInfo, String> {
    let (record, catalog, artcraft_catalog) = {
        let state = app.state::<AppState>();
        let record = state
            .custom_apps
            .lock()
            .unwrap()
            .iter()
            .find(|record| record.id == id)
            .cloned()
            .ok_or_else(|| format!("{id} no está añadida."))?;
        let catalog = state.catalog.read().unwrap().catalog.clone();
        let artcraft_catalog = state.artcraft_catalog.lock().unwrap().clone();
        (record, catalog, artcraft_catalog)
    };
    let resolved = crate::updates::resolve(&record, &catalog, artcraft_catalog.as_ref());

    if !resolved.updatable {
        return Err(format!(
            "{} se actualiza al abrir la aplicación. Este launcher solo avisa.",
            record.name
        ));
    }
    let catalog_id = resolved
        .catalog_id
        .clone()
        .ok_or_else(|| "No hay una fuente de actualización para esta app.".to_string())?;
    {
        let state = app.state::<AppState>();
        let mut apps = state.custom_apps.lock().unwrap();
        if let Some(record) = apps.iter_mut().find(|record| record.id == id) {
            record.catalog_id = Some(catalog_id.clone());
        }
        state::save_custom_apps(&state.paths, &apps)?;
    }
    let installed = infernal_hub::scan_installed(&app.state::<AppState>().paths.apps)
        .unwrap_or_default()
        .into_iter()
        .find(|installed| installed.id == catalog_id);
    let kind = if installed.is_some() {
        "update"
    } else {
        "install"
    };
    begin_install(&app, &catalog_id, kind)
}

#[tauri::command]
pub fn remove_custom_app(app: AppHandle, id: String) -> Result<Snapshot, String> {
    let key = format!("custom:{id}");
    let pid = { app.state::<AppState>().running.lock().unwrap().remove(&key) };
    if let Some(pid) = pid {
        let _ = util::kill_pid(pid);
    }
    {
        let state = app.state::<AppState>();
        let mut apps = state.custom_apps.lock().unwrap();
        apps.retain(|app| app.id != id);
        state::save_custom_apps(&state.paths, &apps)?;
    }
    state::emit_snapshot(&app);
    state::build_snapshot(&app)
}

fn spawn_custom_app(record: &CustomAppRecord) -> std::io::Result<std::process::Child> {
    let path = std::path::Path::new(&record.path);
    let working_dir = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let mut command = if matches!(extension.as_str(), "bat" | "cmd") {
        let mut command = std::process::Command::new("cmd");
        command.args(["/C", &record.path]);
        command
    } else {
        std::process::Command::new(path)
    };
    if !record.args.trim().is_empty() {
        command.args(record.args.split_whitespace());
    }
    command
        .current_dir(working_dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command.spawn()
}

#[tauri::command]
pub fn launch_custom_app(app: AppHandle, id: String) -> Result<Snapshot, String> {
    let key = format!("custom:{id}");
    let record = {
        let state = app.state::<AppState>();
        if state.running.lock().unwrap().contains_key(&key) {
            return Err("La aplicación ya está en ejecución.".to_string());
        }
        let found = state
            .custom_apps
            .lock()
            .unwrap()
            .iter()
            .find(|app| app.id == id)
            .cloned()
            .ok_or_else(|| format!("{id} no está añadida."))?;
        found
    };
    let mut child = spawn_custom_app(&record).map_err(|error| error.to_string())?;
    let pid = child.id();
    {
        let state = app.state::<AppState>();
        state.running.lock().unwrap().insert(key.clone(), pid);
        state
            .paths
            .log("INFO", &format!("lanzada app personal {id} (pid {pid})"));
    }

    let task_app = app.clone();
    let task_key = key;
    let task_id = id;
    std::thread::spawn(move || {
        let _ = child.wait();
        let state = task_app.state::<AppState>();
        state.running.lock().unwrap().remove(&task_key);
        state
            .paths
            .log("INFO", &format!("cerrada app personal {task_id}"));
        state::emit_snapshot(&task_app);
    });
    state::emit_snapshot(&app);
    state::build_snapshot(&app)
}

#[tauri::command]
pub fn close_custom_app(app: AppHandle, id: String) -> Result<Snapshot, String> {
    let key = format!("custom:{id}");
    let pid = { app.state::<AppState>().running.lock().unwrap().remove(&key) };
    if let Some(pid) = pid {
        util::kill_pid(pid).map_err(|error| error.to_string())?;
        app.state::<AppState>()
            .paths
            .log("INFO", &format!("cerrada app personal {id}"));
    }
    state::emit_snapshot(&app);
    state::build_snapshot(&app)
}

#[tauri::command]
pub fn open_custom_app_folder(app: AppHandle, id: String) -> Result<(), String> {
    let path = app
        .state::<AppState>()
        .custom_apps
        .lock()
        .unwrap()
        .iter()
        .find(|app| app.id == id)
        .map(|app| std::path::PathBuf::from(&app.path))
        .ok_or_else(|| format!("{id} no está añadida."))?;
    let folder = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    util::open_folder(folder).map_err(|error| error.to_string())
}

fn shortcut_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric()
                || matches!(character, ' ' | '-' | '_' | '.' | '(' | ')')
            {
                character
            } else {
                '-'
            }
        })
        .collect();
    let cleaned = cleaned.trim().trim_matches('.').to_string();
    if cleaned.is_empty() {
        "Infernal Studio".to_string()
    } else {
        cleaned
    }
}

fn start_menu_programs() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|base| {
        std::path::PathBuf::from(base)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
    })
}

fn write_shortcut(
    launcher: &std::path::Path,
    app_id: &str,
    icon: Option<&std::path::Path>,
    lnk: &std::path::Path,
) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let mut link = mslnk::ShellLink::new(launcher).map_err(|error| error.to_string())?;
        link.set_arguments(Some(format!("--launch {app_id}")));
        link.set_working_dir(Some(
            launcher
                .parent()
                .unwrap_or_else(|| std::path::Path::new("."))
                .to_string_lossy()
                .to_string(),
        ));
        if let Some(icon) = icon {
            link.set_icon_location(Some(icon.to_string_lossy().to_string()));
        }
        if let Some(parent) = lnk.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        link.create_lnk(lnk).map_err(|error| error.to_string())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (launcher, app_id, icon, lnk);
        Err("Los accesos directos solo están disponibles en Windows.".to_string())
    }
}

/// Crea (o refresca) los accesos directos de Escritorio y Menú Inicio.
/// El `.lnk` abre la app a través del launcher (`--launch <id>`) para que
/// también compruebe actualizaciones.
fn write_app_shortcuts(app: &AppHandle, id: &str, force: bool) -> Result<usize, String> {
    let state = app.state::<AppState>();
    if !force && !state.settings().create_shortcuts {
        return Ok(0);
    }
    let installed = infernal_hub::scan_installed(&state.paths.apps)
        .map_err(|error| error.to_string())?
        .into_iter()
        .find(|app| app.id == id)
        .ok_or_else(|| format!("{id} no está instalada."))?;
    let name = installed
        .manifest
        .as_ref()
        .map(|manifest| manifest.name.clone())
        .unwrap_or_else(|| id.to_string());
    let launcher = std::env::current_exe().map_err(|error| error.to_string())?;
    let icon = Some(installed.path.as_path());
    let file_name = format!("{}.lnk", shortcut_name(&name));
    let mut created = 0;
    if let Ok(desktop) = app.path().desktop_dir() {
        if write_shortcut(&launcher, id, icon, &desktop.join(&file_name)).is_ok() {
            created += 1;
        }
    }
    if let Some(programs) = start_menu_programs() {
        let folder = programs.join("Infernal Studio");
        if write_shortcut(&launcher, id, icon, &folder.join(&file_name)).is_ok() {
            created += 1;
        }
    }
    Ok(created)
}

fn remove_app_shortcuts(app: &AppHandle, name: &str) {
    let file_name = format!("{}.lnk", shortcut_name(name));
    if let Ok(desktop) = app.path().desktop_dir() {
        let _ = std::fs::remove_file(desktop.join(&file_name));
    }
    if let Some(programs) = start_menu_programs() {
        let folder = programs.join("Infernal Studio");
        let _ = std::fs::remove_file(folder.join(&file_name));
        let _ = std::fs::remove_dir(&folder);
    }
}

#[tauri::command]
pub fn create_app_shortcut(app: AppHandle, id: String) -> Result<usize, String> {
    write_app_shortcuts(&app, &id, true)
}

/// Quita la copia de una app instalada fuera del launcher ejecutando su
/// desinstalador oficial en modo silencioso. La copia gestionada por el
/// launcher, si existe, no se toca.
#[tauri::command]
pub fn remove_external_app(app: AppHandle, id: String) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let task_app = app.clone();
        std::thread::spawn(move || {
            let result = crate::external::uninstall_now(&task_app, &id);
            {
                let state = task_app.state::<AppState>();
                match result {
                    Ok(install) => state.paths.log(
                        "INFO",
                        &format!(
                            "copia externa de {id} desinstalada ({})",
                            install.display_name
                        ),
                    ),
                    Err(error) => {
                        state.paths.log(
                            "ERROR",
                            &format!("no se pudo quitar la copia externa de {id}: {error}"),
                        );
                        state.add_notification(Notification::new(
                            format!("No se pudo quitar {id}"),
                            error,
                            "uninstall",
                        ));
                    }
                }
            }
            crate::external::refresh(&task_app);
            state::emit_snapshot(&task_app);
        });
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (app, id);
        Err("Solo disponible en Windows.".to_string())
    }
}

/// Adopta una copia externa: retira la copia ajena al launcher y deja la app
/// instalada y gestionada por el launcher (última versión del catálogo).
#[tauri::command]
pub fn adopt_external_app(app: AppHandle, id: String) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let state = app.state::<AppState>();
        let catalog = state.catalog.read().unwrap().catalog.clone();
        if !catalog.apps.iter().any(|manifest| manifest.id == id) {
            return Err(format!("{id} no está en el catálogo."));
        }
        let task_app = app.clone();
        let task_id = id.clone();
        std::thread::spawn(move || {
            {
                let state = task_app.state::<AppState>();
                match crate::external::uninstall_now(&task_app, &task_id) {
                    Ok(_) => state.paths.log(
                        "INFO",
                        &format!("copia externa de {task_id} retirada; instalando con el launcher"),
                    ),
                    Err(error) => {
                        state.paths.log(
                            "WARN",
                            &format!("no se pudo quitar la copia externa de {task_id}: {error}"),
                        );
                        state.add_notification(Notification::new(
                            format!("No se pudo quitar la copia externa de {task_id}"),
                            format!("{error} Se instalará la versión del launcher igualmente."),
                            "uninstall",
                        ));
                    }
                }
            }
            crate::external::refresh(&task_app);
            let managed = {
                let state = task_app.state::<AppState>();
                infernal_hub::scan_installed(&state.paths.apps)
                    .map(|apps| apps.into_iter().any(|app| app.id == task_id))
                    .unwrap_or(false)
            };
            let kind = if managed { "update" } else { "install" };
            if let Err(error) = begin_install(&task_app, &task_id, kind) {
                let state = task_app.state::<AppState>();
                state
                    .paths
                    .log("ERROR", &format!("no se pudo adoptar {task_id}: {error}"));
                if managed {
                    // Ya estaba gestionada y solo faltaba refrescar accesos directos.
                    let _ = write_app_shortcuts(&task_app, &task_id, true);
                } else {
                    state.add_notification(Notification::new(
                        format!("No se pudo adoptar {task_id}"),
                        error,
                        "install",
                    ));
                }
                state::emit_snapshot(&task_app);
            }
        });
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (app, id);
        Err("Solo disponible en Windows.".to_string())
    }
}

pub fn launch_arg_from(args: &[String]) -> Option<String> {
    args.iter()
        .position(|arg| arg == "--launch")
        .and_then(|index| args.get(index + 1).cloned())
        .or_else(|| {
            args.iter()
                .find_map(|arg| arg.strip_prefix("--launch=").map(str::to_string))
        })
}

#[tauri::command]
pub fn mark_notifications_read(app: AppHandle, ids: Vec<String>) -> Result<Snapshot, String> {
    update_notifications(&app, |list| {
        for notification in list.iter_mut() {
            if ids.contains(&notification.id) {
                notification.read = true;
            }
        }
    })
}

#[tauri::command]
pub fn mark_all_notifications_read(app: AppHandle) -> Result<Snapshot, String> {
    update_notifications(&app, |list| {
        for notification in list.iter_mut() {
            notification.read = true;
        }
    })
}

#[tauri::command]
pub fn clear_notifications(app: AppHandle) -> Result<Snapshot, String> {
    update_notifications(&app, |list| list.clear())
}

fn update_notifications(
    app: &AppHandle,
    update: impl FnOnce(&mut Vec<Notification>),
) -> Result<Snapshot, String> {
    let state = app.state::<AppState>();
    let list = {
        let mut list = state.notifications.lock().unwrap();
        update(&mut list);
        list.clone()
    };
    state::save_notifications(&state.paths, &list)?;
    state::emit_snapshot(app);
    state::build_snapshot(app)
}

const SELF_UPDATE_REPO: &str = "Infernalcorp/infernal-studio";

fn self_update_failure(current: String, error: String) -> SelfUpdateInfo {
    SelfUpdateInfo {
        current,
        latest: None,
        available: false,
        url: None,
        notes: None,
        asset_url: None,
        asset_name: None,
        asset_sha256: None,
        asset_size: None,
        asset_path: None,
        error: Some(error),
    }
}

/// Consulta la última release del launcher y localiza el instalador y su
/// checksum (el `digest` de GitHub, con `SHA256SUMS.txt` como respaldo).
fn fetch_self_update(current: String) -> SelfUpdateInfo {
    let client = match reqwest::blocking::Client::builder()
        .user_agent(format!(
            "InfernalStudio/{} (+https://infernal.studio)",
            current
        ))
        .timeout(Duration::from_secs(20))
        .build()
    {
        Ok(client) => client,
        Err(error) => return self_update_failure(current, error.to_string()),
    };
    let response = client
        .get(format!(
            "https://api.github.com/repos/{SELF_UPDATE_REPO}/releases/latest"
        ))
        .send();
    let response = match response {
        Ok(response) => response,
        Err(error) => return self_update_failure(current, error.to_string()),
    };
    if !response.status().is_success() {
        return self_update_failure(current, format!("GitHub respondió {}", response.status()));
    }
    let value: serde_json::Value = match response.json() {
        Ok(value) => value,
        Err(error) => return self_update_failure(current, error.to_string()),
    };
    let raw_tag = value
        .get("tag_name")
        .and_then(|tag| tag.as_str())
        .unwrap_or_default();
    // Las releases usan `launcher-vX.Y.Z`; aceptamos también `vX.Y.Z`.
    let tag = raw_tag
        .trim_start_matches("launcher-v")
        .trim_start_matches('v')
        .to_string();
    let available = semver::Version::parse(&current)
        .ok()
        .zip(semver::Version::parse(&tag).ok())
        .map(|(current, latest)| latest > current)
        .unwrap_or(false);

    let assets = value.get("assets").and_then(|assets| assets.as_array());
    let setup = assets.and_then(|assets| {
        assets.iter().find_map(|asset| {
            let name = asset
                .get("name")
                .and_then(|name| name.as_str())
                .unwrap_or_default();
            let url = asset
                .get("browser_download_url")
                .and_then(|url| url.as_str())?;
            if name.ends_with("-setup.exe") {
                Some((
                    name.to_string(),
                    url.to_string(),
                    asset.get("size").and_then(|size| size.as_u64()),
                    asset
                        .get("digest")
                        .and_then(|digest| digest.as_str())
                        .map(str::to_string),
                ))
            } else {
                None
            }
        })
    });
    let checksums_url = assets.and_then(|assets| {
        assets.iter().find_map(|asset| {
            let name = asset.get("name").and_then(|name| name.as_str())?;
            if name.eq_ignore_ascii_case("SHA256SUMS.txt") {
                asset
                    .get("browser_download_url")
                    .and_then(|url| url.as_str())
                    .map(str::to_string)
            } else {
                None
            }
        })
    });

    // GitHub publica el SHA-256 del asset directamente en `digest`. Es más
    // fiable que `SHA256SUMS.txt`, porque GitHub sustituye los espacios del
    // nombre original (`Infernal Studio_…`) por puntos (`Infernal.Studio_…`).
    let mut asset_sha256 = setup
        .as_ref()
        .and_then(|(_, _, _, digest)| digest.clone())
        .map(|digest| digest.trim_start_matches("sha256:").to_string());

    if asset_sha256.is_none() {
        if let (Some((name, _, _, _)), Some(checksums_url)) = (setup.as_ref(), checksums_url) {
            let text = client
                .get(&checksums_url)
                .send()
                .and_then(|response| response.error_for_status())
                .and_then(|response| response.text());
            if let Ok(text) = text {
                let normalize = |value: &str| {
                    value
                        .chars()
                        .filter(|ch| ch.is_ascii_alphanumeric())
                        .collect::<String>()
                        .to_ascii_lowercase()
                };
                let wanted = normalize(name);
                asset_sha256 = text.lines().find_map(|line| {
                    let mut parts = line.split_whitespace();
                    let hash = parts.next()?;
                    let file = parts.next()?.trim_start_matches('*');
                    (normalize(file) == wanted).then(|| hash.to_string())
                });
            }
        }
    }

    let (asset_name, asset_url, asset_size) = match setup {
        Some((name, url, size, _)) => (Some(name), Some(url), size),
        None => (None, None, None),
    };

    SelfUpdateInfo {
        current,
        latest: Some(tag),
        available,
        url: value
            .get("html_url")
            .and_then(|url| url.as_str())
            .map(str::to_string),
        notes: value
            .get("body")
            .and_then(|body| body.as_str())
            .map(str::to_string),
        asset_url,
        asset_name,
        asset_sha256,
        asset_size,
        asset_path: None,
        error: None,
    }
}

fn safe_file_name(name: &str) -> String {
    name.chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_') {
                ch
            } else {
                '_'
            }
        })
        .collect()
}

#[tauri::command]
pub async fn check_self_update(app: AppHandle) -> Result<SelfUpdateInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let current = app.package_info().version.to_string();
        fetch_self_update(current)
    })
    .await
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn download_self_update(app: AppHandle) -> Result<SelfUpdateInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let current = app.package_info().version.to_string();
        let mut info = fetch_self_update(current);
        if !info.available {
            return info;
        }
        let (Some(url), Some(name), Some(sha), Some(size)) = (
            info.asset_url.clone(),
            info.asset_name.clone(),
            info.asset_sha256.clone(),
            info.asset_size,
        ) else {
            info.error = Some(
                "La release no incluye un instalador verificable (setup.exe + SHA256SUMS.txt)."
                    .to_string(),
            );
            return info;
        };
        let asset = PlatformAsset {
            url,
            sha256: sha,
            size,
        };
        let dest = app
            .state::<AppState>()
            .paths
            .downloads
            .join(safe_file_name(&name));
        let progress_app = app.clone();
        let result = infernal_hub::download_asset_with_progress(
            &asset,
            &dest,
            None,
            move |received, total| {
                let percent = if total == 0 {
                    0.0
                } else {
                    received as f64 / total as f64 * 100.0
                };
                let _ = progress_app.emit(
                    "selfupdate://progress",
                    json!({
                        "phase": "download",
                        "received": received,
                        "total": total,
                        "percent": percent,
                    }),
                );
            },
        );
        match result {
            Ok(()) => {
                let _ = app.emit(
                    "selfupdate://progress",
                    json!({ "phase": "done", "percent": 100.0 }),
                );
                info.asset_path = Some(dest.to_string_lossy().to_string());
                info
            }
            Err(error) => {
                info.error = Some(format!("No se pudo descargar la actualización: {error}"));
                info
            }
        }
    })
    .await
    .map_err(|error| error.to_string())
}

/// Ejecuta el instalador ya descargado en modo silencioso, actualiza y
/// reabre el launcher. El instalador de Tauri soporta `/S /UPDATE /R`.
#[tauri::command]
pub fn install_self_update(app: AppHandle, path: String) -> Result<(), String> {
    let downloads = app.state::<AppState>().paths.downloads.clone();
    let canonical = std::path::PathBuf::from(&path)
        .canonicalize()
        .map_err(|error| format!("Instalador no encontrado: {error}"))?;
    let root = downloads
        .canonicalize()
        .map_err(|error| format!("Carpeta de descargas no disponible: {error}"))?;
    if !canonical.starts_with(&root) {
        return Err("El instalador no está en la carpeta de descargas.".to_string());
    }
    let is_exe = canonical
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.eq_ignore_ascii_case("exe"))
        .unwrap_or(false);
    if !is_exe {
        return Err("El archivo descargado no es un instalador válido.".to_string());
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new(&canonical)
            .args(["/S", "/UPDATE", "/R"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|error| format!("No se pudo ejecutar el instalador: {error}"))?;
    }
    #[cfg(not(target_os = "windows"))]
    {
        return Err("La actualización automática solo está disponible en Windows.".to_string());
    }

    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        std::thread::sleep(Duration::from_millis(900));
        handle.exit(0);
    });
    Ok(())
}

#[tauri::command]
pub fn export_diagnostics(app: AppHandle) -> Result<String, String> {
    let snapshot = state::build_snapshot(&app)?;
    let state = app.state::<AppState>();
    let logs = std::fs::read_to_string(state.paths.log_file()).unwrap_or_default();
    let tail = logs
        .lines()
        .rev()
        .take(200)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join("\n");
    let payload = json!({
        "generated_at": util::now_iso(),
        "launcher": snapshot.launcher_version,
        "platform": snapshot.platform,
        "data_dir": snapshot.data_dir,
        "settings": snapshot.settings,
        "installed": snapshot.installed,
        "sources": snapshot.sources,
        "source_errors": snapshot.source_errors,
        "catalog_checked_at": snapshot.checked_at,
        "log_tail": tail,
    });
    let path = state
        .paths
        .logs
        .join(format!("diagnostics-{}.json", util::now_ms()));
    let raw = serde_json::to_vec_pretty(&payload).map_err(|error| error.to_string())?;
    std::fs::write(&path, raw).map_err(|error| error.to_string())?;
    state.paths.log("INFO", "diagnóstico exportado");
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn window_minimize(window: WebviewWindow) -> Result<(), String> {
    window.minimize().map_err(|error| error.to_string())
}

#[tauri::command]
pub fn window_toggle_maximize(window: WebviewWindow) -> Result<(), String> {
    let maximized = window.is_maximized().map_err(|error| error.to_string())?;
    if maximized {
        window.unmaximize().map_err(|error| error.to_string())
    } else {
        window.maximize().map_err(|error| error.to_string())
    }
}

#[tauri::command]
pub fn window_close(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    let close_to_tray = app.state::<AppState>().settings().close_to_tray;
    if close_to_tray {
        window.hide().map_err(|error| error.to_string())
    } else {
        app.exit(0);
        Ok(())
    }
}

fn slug(name: &str) -> String {
    let base = name
        .to_lowercase()
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character
            } else {
                '-'
            }
        })
        .collect::<String>();
    let trimmed = base.trim_matches('-');
    let base = if trimmed.is_empty() {
        "source"
    } else {
        trimmed
    };
    format!("{base}-{}", &crate::model::short_hash(name)[..6])
}

fn installed_channel(installed: &infernal_hub::InstalledApp) -> String {
    installed
        .manifest
        .as_ref()
        .map(|manifest| manifest.channel.clone())
        .unwrap_or_else(|| "stable".to_string())
}

/// Elige el manifiesto de la app: primero el del canal ya instalado (o el
/// preferido si no se indica), después el canal de Ajustes y por último el
/// primero disponible. La misma app puede coexistir en stable y nightly.
fn select_manifest<'a>(
    catalog: &'a infernal_protocol::Catalog,
    id: &str,
    installed_channel: Option<&str>,
    preferred_channel: &str,
) -> Option<&'a AppManifest> {
    let candidates: Vec<&AppManifest> = catalog
        .apps
        .iter()
        .filter(|manifest| manifest.id == id)
        .collect();
    candidates
        .iter()
        .copied()
        .find(|manifest| Some(manifest.channel.as_str()) == installed_channel)
        .or_else(|| {
            candidates
                .iter()
                .copied()
                .find(|manifest| manifest.channel == preferred_channel)
        })
        .or_else(|| candidates.first().copied())
}

fn installed_is_pinned(paths: &crate::paths::AppPaths, id: &str) -> bool {
    infernal_hub::is_pinned(&paths.apps, id).unwrap_or(false)
}

/// La app está en ejecución según el launcher o según Windows (por si se abrió
/// directamente su ejecutable).
fn app_in_use(state: &AppState, id: &str, installed: Option<&infernal_hub::InstalledApp>) -> bool {
    if state.running.lock().unwrap().contains_key(id) {
        return true;
    }
    installed.is_some_and(|installed| crate::util::process_image_running(&installed.path))
}

/// Actualiza automáticamente las apps instaladas con versión nueva en el
/// catálogo. Respeta el canal, las versiones fijadas con rollback y no
/// interrumpe apps abiertas. Cada `(app, versión)` se intenta una vez por
/// sesión. La misma idea que `auto_update_attempted` de craft-launcher.
pub(crate) fn trigger_auto_updates(app: &AppHandle) {
    let state = app.state::<AppState>();
    let settings = state.settings();
    if !settings.auto_update {
        return;
    }
    let catalog = state.catalog.read().unwrap().catalog.clone();
    let installed = infernal_hub::scan_installed(&state.paths.apps).unwrap_or_default();
    for current in installed {
        if installed_is_pinned(&state.paths, &current.id)
            || app_in_use(&state, &current.id, Some(&current))
        {
            continue;
        }
        let channel = installed_channel(&current);
        let Some(manifest) =
            select_manifest(&catalog, &current.id, Some(&channel), &settings.channel)
        else {
            continue;
        };
        if !infernal_hub::update_available(&current.version.to_string(), &manifest.version)
            .unwrap_or(false)
        {
            continue;
        }
        if state
            .jobs
            .lock()
            .unwrap()
            .values()
            .any(|job| job.info.app_id == current.id && !job.info.done)
        {
            continue;
        }
        if !state
            .auto_update_attempted
            .lock()
            .unwrap()
            .insert((current.id.clone(), manifest.version.clone()))
        {
            continue;
        }
        match begin_install_with(app, &current.id, "update", false, false) {
            Ok(_) => state.paths.log(
                "INFO",
                &format!(
                    "actualización automática: {} → v{}",
                    current.id, manifest.version
                ),
            ),
            Err(error) => state.paths.log(
                "ERROR",
                &format!("actualización automática falló {}: {error}", current.id),
            ),
        }
    }
}

fn begin_install(app: &AppHandle, id: &str, kind: &str) -> Result<JobInfo, String> {
    begin_install_with(app, id, kind, false, false)
}

fn begin_install_with(
    app: &AppHandle,
    id: &str,
    kind: &str,
    close_running: bool,
    relaunch: bool,
) -> Result<JobInfo, String> {
    let state = app.state::<AppState>();
    let catalog = state.catalog.read().unwrap().catalog.clone();
    let settings = state.settings();

    {
        let jobs = state.jobs.lock().unwrap();
        if jobs
            .values()
            .any(|job| job.info.app_id == id && !job.info.done)
        {
            return Err(format!(
                "{id} ya tiene una instalación o actualización en curso."
            ));
        }
    }

    let installed = infernal_hub::scan_installed(&state.paths.apps)
        .map_err(|error| error.to_string())?
        .into_iter()
        .find(|app| app.id == id);

    let installed_channel = installed.as_ref().and_then(|installed| {
        installed
            .manifest
            .as_ref()
            .map(|manifest| manifest.channel.clone())
    });
    let manifest = select_manifest(
        &catalog,
        id,
        if kind == "install" {
            None
        } else {
            installed_channel.as_deref()
        },
        &settings.channel,
    )
    .cloned()
    .ok_or_else(|| format!("{id} no está en el catálogo."))?;
    manifest.validate().map_err(|error| error.to_string())?;

    let launcher_version = app.package_info().version.clone();
    let minimum = manifest.min_launcher().map_err(|error| error.to_string())?;
    if launcher_version < minimum {
        return Err(format!(
            "{} requiere el launcher {minimum} o superior.",
            manifest.name
        ));
    }

    let platform = infernal_hub::current_platform().to_string();
    if !manifest.platforms.contains_key(&platform) {
        return Err(format!(
            "No hay build de {} para {platform}.",
            manifest.name
        ));
    }

    match kind {
        "install" => {
            if let Some(installed) = &installed {
                return Err(format!(
                    "{} ya está instalada (v{}). Usa Actualizar.",
                    manifest.name, installed.version
                ));
            }
        }
        "repair" => {
            if installed.is_none() {
                return Err(format!("{} no está instalada.", manifest.name));
            }
        }
        _ => {
            let Some(installed) = &installed else {
                return Err(format!("{} no está instalada.", manifest.name));
            };
            if !infernal_hub::update_available(&installed.version.to_string(), &manifest.version)
                .map_err(|error| error.to_string())?
            {
                return Err(format!("{} ya está en la última versión.", manifest.name));
            }
        }
    }

    // Una app abierta no se actualiza a escondidas: o se pide cerrarla
    // (`close_running`) o se devuelve un error claro para que la UI lo ofrezca.
    let mut relaunch = relaunch;
    if let Some(current) = &installed {
        if kind != "install" {
            let tracked_pid = state.running.lock().unwrap().get(id).copied();
            let running =
                tracked_pid.is_some() || crate::util::process_image_running(&current.path);
            if running {
                if !close_running {
                    let action = if kind == "repair" {
                        "repararla"
                    } else {
                        "actualizarla"
                    };
                    return Err(format!(
                        "{} está en ejecución. Ciérrala antes de {action}.",
                        manifest.name
                    ));
                }
                let Some(pid) = tracked_pid else {
                    return Err(format!(
                        "{} está abierta fuera del launcher. Ciérrala y vuelve a intentarlo.",
                        manifest.name
                    ));
                };
                crate::util::kill_pid(pid)
                    .map_err(|error| format!("No se pudo cerrar {}: {error}", manifest.name))?;
                if !crate::util::wait_for_exit(pid, Duration::from_secs(8)) {
                    return Err(format!(
                        "{} no respondió al cierre. Ciérrala manualmente.",
                        manifest.name
                    ));
                }
                state.running.lock().unwrap().remove(id);
                state
                    .paths
                    .log("INFO", &format!("{id} cerrada para actualizar"));
                relaunch = true;
            }
        }
    }

    let keep_versions = settings.keep_versions;
    let job_id = format!("{kind}-{id}-{}", util::now_ms());
    let info = JobInfo::new(job_id.clone(), id.to_string(), manifest.name.clone(), kind);
    let cancel = Arc::new(AtomicBool::new(false));
    state.jobs.lock().unwrap().insert(
        job_id.clone(),
        Job {
            info: info.clone(),
            cancel: cancel.clone(),
        },
    );

    let task_app = app.clone();
    let replace = kind == "repair";
    tauri::async_runtime::spawn_blocking(move || {
        run_install(
            task_app,
            job_id,
            manifest,
            cancel,
            keep_versions,
            relaunch,
            replace,
        )
    });
    Ok(info)
}

fn run_install(
    app: AppHandle,
    job_id: String,
    manifest: AppManifest,
    cancel: Arc<AtomicBool>,
    keep_versions: usize,
    relaunch: bool,
    replace: bool,
) {
    let state = app.state::<AppState>();
    let _guard = state.write_lock.lock().unwrap();

    if cancel.load(Ordering::Relaxed) {
        finish_job(&app, &job_id, false, "cancelled", None);
        return;
    }

    let Some(asset) = manifest
        .platforms
        .get(infernal_hub::current_platform())
        .cloned()
    else {
        finish_job(
            &app,
            &job_id,
            false,
            "error",
            Some("Esta plataforma no está publicada.".to_string()),
        );
        relaunch_after_install(&app, &manifest.id, relaunch);
        return;
    };

    let tmp = state
        .paths
        .downloads
        .join(format!("{}-{}.zip", manifest.id, manifest.version));
    let _ = std::fs::remove_file(&tmp);
    state.paths.log(
        "INFO",
        &format!("instalando {} v{}", manifest.id, manifest.version),
    );
    state::update_job(&app, &job_id, |info| {
        info.phase = "download".to_string();
    });

    let mut last_emit = Instant::now() - Duration::from_secs(5);
    let download = infernal_hub::download_asset_with_progress(
        &asset,
        &tmp,
        Some(&cancel),
        |received, total| {
            if last_emit.elapsed() >= Duration::from_millis(180) || (total > 0 && received >= total)
            {
                last_emit = Instant::now();
                state::update_job(&app, &job_id, |info| {
                    info.phase = "download".to_string();
                    info.set_progress(received, total);
                });
            }
        },
    );

    if let Err(error) = download {
        let _ = std::fs::remove_file(&tmp);
        if cancel.load(Ordering::Relaxed) || matches!(error, infernal_hub::HubError::Cancelled) {
            state
                .paths
                .log("INFO", &format!("instalación cancelada: {}", manifest.id));
            finish_job(&app, &job_id, false, "cancelled", None);
        } else {
            state.paths.log(
                "ERROR",
                &format!("descarga fallida {}: {error}", manifest.id),
            );
            finish_job(
                &app,
                &job_id,
                false,
                "error",
                Some(format!("La descarga falló: {error}")),
            );
        }
        relaunch_after_install(&app, &manifest.id, relaunch);
        state::emit_snapshot(&app);
        return;
    }

    if cancel.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(&tmp);
        finish_job(&app, &job_id, false, "cancelled", None);
        relaunch_after_install(&app, &manifest.id, relaunch);
        state::emit_snapshot(&app);
        return;
    }

    state::update_job(&app, &job_id, |info| {
        info.phase = "publish".to_string();
        info.set_progress(asset.size, asset.size);
    });

    let installed = if replace {
        infernal_hub::repair_from_zip(&tmp, &state.paths.apps, &manifest)
    } else {
        infernal_hub::install_from_zip(&tmp, &state.paths.apps, &manifest)
    };
    let _ = std::fs::remove_file(&tmp);

    match installed {
        Ok(installed) => {
            prune_versions(&state.paths, &manifest.id, keep_versions);
            let _ = write_app_shortcuts(&app, &manifest.id, false);
            relink_custom_app(
                &app,
                &manifest.id,
                &installed.path.to_string_lossy(),
                &manifest.version,
            );
            state.paths.log(
                "INFO",
                &format!(
                    "instalada {} v{} en {}",
                    manifest.id,
                    manifest.version,
                    installed.path.display()
                ),
            );
            finish_job(&app, &job_id, true, "done", None);
            state.add_notification(Notification::new(
                format!("{} {}", manifest.name, manifest.version),
                "Instalada correctamente.",
                "install",
            ));
        }
        Err(error) => {
            state.paths.log(
                "ERROR",
                &format!("instalación fallida {}: {error}", manifest.id),
            );
            finish_job(
                &app,
                &job_id,
                false,
                "error",
                Some(format!("La instalación falló: {error}")),
            );
        }
    }
    relaunch_after_install(&app, &manifest.id, relaunch);
    state::emit_snapshot(&app);
}

/// Vuelve a abrir la app tras una actualización (o al abrir desde un acceso
/// directo). Si la instalación falló, abre la versión que ya estaba instalada.
fn relaunch_after_install(app: &AppHandle, id: &str, relaunch: bool) {
    if !relaunch {
        return;
    }
    if let Err(error) = launch_installed(app, id) {
        app.state::<AppState>().paths.log(
            "ERROR",
            &format!("no se pudo reabrir {id} tras la actualización: {error}"),
        );
    }
}

fn finish_job(app: &AppHandle, job_id: &str, success: bool, phase: &str, error: Option<String>) {
    state::update_job(app, job_id, |info| {
        info.done = true;
        info.success = success;
        info.phase = phase.to_string();
        info.error = error;
        info.finished_at = Some(util::now_ms());
        if success {
            info.percent = 100.0;
        }
    });
}

fn relink_custom_app(app: &AppHandle, catalog_id: &str, path: &str, version: &str) {
    let state = app.state::<AppState>();
    let mut apps = state.custom_apps.lock().unwrap();
    let mut changed = false;
    for record in apps.iter_mut() {
        if record.catalog_id.as_deref() == Some(catalog_id) {
            record.path = path.to_string();
            record.version = Some(version.to_string());
            record.origin = Some("catalog".to_string());
            record.notified_version = Some(version.to_string());
            changed = true;
        }
    }
    if changed {
        let _ = state::save_custom_apps(&state.paths, &apps);
    }
}

fn prune_versions(paths: &crate::paths::AppPaths, id: &str, keep: usize) {
    let versions = infernal_hub::installed_versions(&paths.apps, id).unwrap_or_default();
    let active = infernal_hub::active_version(&paths.apps, id).ok().flatten();
    let keep = keep.max(1);
    for (index, version) in versions.iter().enumerate() {
        if index < keep {
            continue;
        }
        if active.as_ref() == Some(version) {
            continue;
        }
        if infernal_hub::uninstall(&paths.apps, id, Some(&version.to_string())).unwrap_or(false) {
            paths.log("INFO", &format!("limpiada versión antigua {id} {version}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_launch_argument() {
        let args = vec![
            "infernal-launcher.exe".to_string(),
            "--launch".to_string(),
            "ascii-video".to_string(),
        ];
        assert_eq!(launch_arg_from(&args), Some("ascii-video".to_string()));

        let args = vec![
            "infernal-launcher.exe".to_string(),
            "--launch=ascii-video".to_string(),
        ];
        assert_eq!(launch_arg_from(&args), Some("ascii-video".to_string()));

        let args = vec!["infernal-launcher.exe".to_string()];
        assert_eq!(launch_arg_from(&args), None);
    }

    #[test]
    fn sanitizes_shortcut_names() {
        assert_eq!(shortcut_name("ASCII Video Studio"), "ASCII Video Studio");
        assert_eq!(shortcut_name("A/B:C*D?E"), "A-B-C-D-E");
        assert_eq!(shortcut_name("   "), "Infernal Studio");
    }

    #[test]
    fn sanitizes_sections() {
        let mut settings = Settings {
            app_sections: vec![
                crate::model::AppSection {
                    id: "a".into(),
                    name: "Coding".into(),
                },
                crate::model::AppSection {
                    id: "a".into(),
                    name: "Duplicada".into(),
                },
                crate::model::AppSection {
                    id: " b ".into(),
                    name: "  Juegos  ".into(),
                },
                crate::model::AppSection {
                    id: "".into(),
                    name: "Vacía".into(),
                },
            ],
            ..Settings::default()
        };
        sanitize_settings(&mut settings);
        assert_eq!(settings.app_sections.len(), 2);
        assert_eq!(settings.app_sections[0].id, "a");
        assert_eq!(settings.app_sections[1].id, "b");
        assert_eq!(settings.app_sections[1].name, "Juegos");
    }

    #[test]
    fn old_settings_gain_new_fields() {
        let settings: Settings = serde_json::from_str(r#"{"auto_check": true}"#).unwrap();
        assert!(settings.app_colors);
        assert!(settings.app_sections.is_empty());
        assert_eq!(settings.language, "es");
        assert!(settings.update_on_launch);
        assert!(!settings.auto_update);
    }

    #[test]
    fn select_manifest_prefers_the_installed_channel() {
        use std::collections::BTreeMap;
        let manifest = |id: &str, channel: &str, version: &str| AppManifest {
            schema: 1,
            id: id.to_string(),
            name: "Demo".to_string(),
            version: version.to_string(),
            channel: channel.to_string(),
            min_launcher: "0.1.0".to_string(),
            description: String::new(),
            subtitle: String::new(),
            icon: String::new(),
            repo: String::new(),
            logo_ascii: String::new(),
            entrypoint: "demo.exe".to_string(),
            platforms: BTreeMap::new(),
            published_at: String::new(),
            changelog: String::new(),
        };
        let catalog = infernal_protocol::Catalog {
            schema: 1,
            generated_at: String::new(),
            apps: vec![
                manifest("demo", "stable", "1.0.0"),
                manifest("demo", "nightly", "1.1.0-nightly.1"),
            ],
        };
        // Una app instalada en nightly sigue en nightly aunque Ajustes muestre stable.
        let selected = select_manifest(&catalog, "demo", Some("nightly"), "stable").unwrap();
        assert_eq!(selected.version, "1.1.0-nightly.1");
        // Una instalación nueva usa el canal preferido de Ajustes.
        let selected = select_manifest(&catalog, "demo", None, "nightly").unwrap();
        assert_eq!(selected.channel, "nightly");
        // Si el canal pedido no existe, se usa el primero disponible.
        let only_stable = infernal_protocol::Catalog {
            schema: 1,
            generated_at: String::new(),
            apps: vec![manifest("demo", "stable", "1.0.0")],
        };
        assert_eq!(
            select_manifest(&only_stable, "demo", Some("nightly"), "nightly")
                .unwrap()
                .channel,
            "stable"
        );
    }
}
