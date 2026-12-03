//! Comandos expuestos a la interfaz.
//!
//! Las operaciones lentas (red, disco, registro) se ejecutan en
//! `spawn_blocking` para no bloquear el hilo de la ventana.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use infernal_protocol::AppManifest;
use serde_json::json;
use tauri::{AppHandle, Manager, WebviewWindow};

use crate::model::{
    ArtCraftSnapshot, CatalogSource, JobInfo, Notification, SelfUpdateInfo, Settings, Snapshot,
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
    {
        let state = app.state::<AppState>();
        *state.settings.lock().unwrap() = settings;
        state.save_settings()?;
    }
    state::emit_snapshot(&app);
    state::build_snapshot(&app)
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
pub fn update_app(app: AppHandle, id: String) -> Result<JobInfo, String> {
    begin_install(&app, &id, "update")
}

#[tauri::command]
pub fn update_all(app: AppHandle) -> Result<Vec<JobInfo>, String> {
    let (catalog, installed) = {
        let state = app.state::<AppState>();
        let catalog = state.catalog.read().unwrap().catalog.clone();
        let installed =
            infernal_hub::scan_installed(&state.paths.apps).map_err(|error| error.to_string())?;
        (catalog, installed)
    };
    let mut jobs = Vec::new();
    for app_installed in installed {
        let Some(manifest) = catalog
            .apps
            .iter()
            .find(|manifest| manifest.id == app_installed.id)
        else {
            continue;
        };
        if infernal_hub::update_available(&app_installed.version.to_string(), &manifest.version)
            .unwrap_or(false)
        {
            if let Ok(job) = begin_install(&app, &app_installed.id, "update") {
                jobs.push(job);
            }
        }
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
pub fn rollback_app(app: AppHandle, id: String, version: String) -> Result<Snapshot, String> {
    let state = app.state::<AppState>();
    if state.running.lock().unwrap().contains_key(&id) {
        return Err("Cierra la app antes de cambiar de versión.".to_string());
    }
    infernal_hub::set_active_version(&state.paths.apps, &id, &version)
        .map_err(|error| error.to_string())?;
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
    if state.running.lock().unwrap().contains_key(&id) {
        return Err("Cierra la app antes de desinstalarla.".to_string());
    }
    let removed = infernal_hub::uninstall(&state.paths.apps, &id, version.as_deref())
        .map_err(|error| error.to_string())?;
    if !removed {
        return Err(format!("{id} no estaba instalada."));
    }
    state.paths.log("INFO", &format!("desinstalada {id}"));
    state.add_notification(Notification::new(
        format!("{id} desinstalada"),
        "La aplicación se eliminó del launcher.",
        "uninstall",
    ));
    state::emit_snapshot(&app);
    state::build_snapshot(&app)
}

#[tauri::command]
pub fn launch_app(app: AppHandle, id: String) -> Result<Snapshot, String> {
    let state = app.state::<AppState>();
    if state.running.lock().unwrap().contains_key(&id) {
        return Err("La aplicación ya está en ejecución.".to_string());
    }
    let installed = infernal_hub::scan_installed(&state.paths.apps)
        .map_err(|error| error.to_string())?
        .into_iter()
        .find(|app| app.id == id)
        .ok_or_else(|| format!("{id} no está instalada."))?;
    let mut child = infernal_hub::launch(&installed).map_err(|error| error.to_string())?;
    let pid = child.id();
    state.running.lock().unwrap().insert(id.clone(), pid);
    state
        .paths
        .log("INFO", &format!("lanzada {id} (pid {pid})"));

    let task_app = app.clone();
    let task_id = id.clone();
    std::thread::spawn(move || {
        let _ = child.wait();
        let state = task_app.state::<AppState>();
        state.running.lock().unwrap().remove(&task_id);
        state.paths.log("INFO", &format!("cerrada {task_id}"));
        state::emit_snapshot(&task_app);
    });

    state::emit_snapshot(&app);
    state::build_snapshot(&app)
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

#[tauri::command]
pub async fn artcraft_detect(
    app: AppHandle,
    force: Option<bool>,
) -> Result<ArtCraftSnapshot, String> {
    let force = force.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || crate::artcraft::ensure(&app, force))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn artcraft_launch(app: AppHandle) -> Result<(), String> {
    crate::artcraft::launch(&app)
}

#[tauri::command]
pub fn artcraft_open_app(app: AppHandle, app_id: String) -> Result<(), String> {
    crate::artcraft::open_app(&app, &app_id)
}

#[tauri::command]
pub fn artcraft_open_folder(app: AppHandle) -> Result<(), String> {
    crate::artcraft::open_folder(&app)
}

#[tauri::command]
pub fn artcraft_set_launcher_path(
    app: AppHandle,
    path: Option<String>,
) -> Result<ArtCraftSnapshot, String> {
    crate::artcraft::set_launcher_path(&app, path)
}

#[tauri::command]
pub async fn check_self_update(app: AppHandle) -> Result<SelfUpdateInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let current = app.package_info().version.to_string();
        let client = match reqwest::blocking::Client::builder()
            .user_agent(format!(
                "InfernalStudio/{} (+https://infernal.studio)",
                current
            ))
            .timeout(Duration::from_secs(20))
            .build()
        {
            Ok(client) => client,
            Err(error) => {
                return SelfUpdateInfo {
                    current,
                    latest: None,
                    available: false,
                    url: None,
                    notes: None,
                    error: Some(error.to_string()),
                }
            }
        };
        let response = client
            .get("https://api.github.com/repos/Infernalcorp/infernal-studio/releases/latest")
            .send();
        let response = match response {
            Ok(response) => response,
            Err(error) => {
                return SelfUpdateInfo {
                    current,
                    latest: None,
                    available: false,
                    url: None,
                    notes: None,
                    error: Some(error.to_string()),
                }
            }
        };
        if !response.status().is_success() {
            return SelfUpdateInfo {
                current,
                latest: None,
                available: false,
                url: None,
                notes: None,
                error: Some(format!("GitHub respondió {}", response.status())),
            };
        }
        let value: serde_json::Value = match response.json() {
            Ok(value) => value,
            Err(error) => {
                return SelfUpdateInfo {
                    current,
                    latest: None,
                    available: false,
                    url: None,
                    notes: None,
                    error: Some(error.to_string()),
                }
            }
        };
        let tag = value
            .get("tag_name")
            .and_then(|tag| tag.as_str())
            .unwrap_or_default()
            .trim_start_matches('v')
            .to_string();
        let available = semver::Version::parse(&current)
            .ok()
            .zip(semver::Version::parse(&tag).ok())
            .map(|(current, latest)| latest > current)
            .unwrap_or(false);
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
            error: None,
        }
    })
    .await
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn install_self_update(app: AppHandle) -> Result<(), String> {
    let _ = app;
    crate::commands::open_url(
        "https://github.com/Infernalcorp/infernal-studio/releases/latest".to_string(),
    )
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
        "artcraft": snapshot.artcraft,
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

fn begin_install(app: &AppHandle, id: &str, kind: &str) -> Result<JobInfo, String> {
    let state = app.state::<AppState>();
    let catalog = state.catalog.read().unwrap().catalog.clone();
    let manifest = catalog
        .apps
        .iter()
        .find(|manifest| manifest.id == id)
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

    let installed = infernal_hub::scan_installed(&state.paths.apps)
        .map_err(|error| error.to_string())?
        .into_iter()
        .find(|app| app.id == id);

    match kind {
        "install" => {
            if let Some(installed) = &installed {
                return Err(format!(
                    "{} ya está instalada (v{}). Usa Actualizar.",
                    manifest.name, installed.version
                ));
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

    let keep_versions = state.settings().keep_versions;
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
    tauri::async_runtime::spawn_blocking(move || {
        run_install(task_app, job_id, manifest, cancel, keep_versions)
    });
    Ok(info)
}

fn run_install(
    app: AppHandle,
    job_id: String,
    manifest: AppManifest,
    cancel: Arc<AtomicBool>,
    keep_versions: usize,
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
        state::emit_snapshot(&app);
        return;
    }

    if cancel.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(&tmp);
        finish_job(&app, &job_id, false, "cancelled", None);
        state::emit_snapshot(&app);
        return;
    }

    state::update_job(&app, &job_id, |info| {
        info.phase = "publish".to_string();
        info.set_progress(asset.size, asset.size);
    });

    let installed = infernal_hub::install_from_zip(&tmp, &state.paths.apps, &manifest);
    let _ = std::fs::remove_file(&tmp);

    match installed {
        Ok(installed) => {
            prune_versions(&state.paths, &manifest.id, keep_versions);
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
    state::emit_snapshot(&app);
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
