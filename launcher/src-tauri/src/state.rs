//! Estado en memoria y persistencia del launcher.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, RwLock};

use infernal_protocol::{Catalog, CATALOG_SCHEMA};
use tauri::{AppHandle, Emitter, Manager};

use crate::model::{
    CatalogCache, CustomAppInfo, CustomAppRecord, ExternalInstall, InstalledInfo, JobInfo,
    Notification, Settings, Snapshot, SourceCache, SourceError, SourceInfo,
};
use crate::paths::AppPaths;
use crate::util;

const EMBEDDED_CATALOG: &str = include_str!("../../../catalog/catalog.json");

pub struct Job {
    pub info: JobInfo,
    pub cancel: Arc<AtomicBool>,
}

pub struct CatalogState {
    pub catalog: Catalog,
    pub checked_at: Option<String>,
    pub last_check_ms: u64,
    pub offline: bool,
    pub errors: Vec<SourceError>,
    pub etags: HashMap<String, SourceCache>,
}

pub struct AppState {
    pub paths: AppPaths,
    pub settings: Mutex<Settings>,
    pub catalog: RwLock<CatalogState>,
    pub jobs: Mutex<HashMap<String, Job>>,
    pub running: Mutex<HashMap<String, u32>>,
    /// Pares `(app_id, versión)` que ya se intentaron actualizar automáticamente
    /// en esta sesión, para no reintentar en bucle en cada comprobación.
    pub auto_update_attempted: Mutex<HashSet<(String, String)>>,
    /// Copias de apps del catálogo detectadas fuera del launcher.
    pub external_apps: Mutex<Vec<ExternalInstall>>,
    pub notifications: Mutex<Vec<Notification>>,
    pub custom_apps: Mutex<Vec<CustomAppRecord>>,
    /// Catálogo oficial de ArtCraft (solo lectura, solo Windows).
    #[cfg(target_os = "windows")]
    pub artcraft_catalog: Mutex<Option<crate::artcraft_catalog::Catalog>>,
    /// Serializa las escrituras de instalación (una descarga/instalación a la vez).
    pub write_lock: Mutex<()>,
}

impl AppState {
    pub fn new(paths: AppPaths) -> Self {
        let settings = load_settings(&paths);
        let notifications = load_notifications(&paths);
        let (catalog, checked_at, etags) = load_catalog_cache(&paths);
        let mut custom_apps: Vec<CustomAppRecord> =
            read_json(&paths.custom_apps_file()).unwrap_or_default();
        #[cfg(target_os = "windows")]
        if crate::appicon::hydrate(&mut custom_apps) {
            let _ = save_custom_apps(&paths, &custom_apps);
        }
        #[cfg(target_os = "windows")]
        let artcraft_catalog = crate::artcraft_catalog::load(&paths);
        #[cfg(target_os = "windows")]
        let external_apps = crate::external::scan(&catalog, &paths.apps);
        #[cfg(not(target_os = "windows"))]
        let external_apps = Vec::new();
        Self {
            paths,
            settings: Mutex::new(settings),
            catalog: RwLock::new(CatalogState {
                catalog,
                checked_at,
                last_check_ms: 0,
                offline: false,
                errors: Vec::new(),
                etags,
            }),
            jobs: Mutex::new(HashMap::new()),
            running: Mutex::new(HashMap::new()),
            auto_update_attempted: Mutex::new(HashSet::new()),
            external_apps: Mutex::new(external_apps),
            notifications: Mutex::new(notifications),
            custom_apps: Mutex::new(custom_apps),
            #[cfg(target_os = "windows")]
            artcraft_catalog: Mutex::new(artcraft_catalog),
            write_lock: Mutex::new(()),
        }
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    pub fn save_settings(&self) -> Result<(), String> {
        let settings = self.settings.lock().unwrap().clone();
        save_settings(&self.paths, &settings)
    }

    pub fn add_notification(&self, notification: Notification) {
        if !self.settings().notifications {
            return;
        }
        let list = {
            let mut list = self.notifications.lock().unwrap();
            list.push(notification.clone());
            if list.len() > 100 {
                let drain = list.len() - 100;
                list.drain(0..drain);
            }
            list.clone()
        };
        let _ = save_notifications(&self.paths, &list);
    }
}

pub fn embedded_catalog() -> Catalog {
    Catalog::from_json(EMBEDDED_CATALOG).unwrap_or(Catalog {
        schema: CATALOG_SCHEMA,
        generated_at: String::new(),
        apps: Vec::new(),
    })
}

pub fn read_json<T: serde::de::DeserializeOwned>(path: &std::path::Path) -> Option<T> {
    let raw = std::fs::read(path).ok()?;
    // Algunos editores guardan con BOM; no debe impedir leer ajustes o caché.
    let raw = raw.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&raw);
    serde_json::from_slice(raw).ok()
}

pub fn write_json<T: serde::Serialize>(path: &std::path::Path, value: &T) -> Result<(), String> {
    let raw = serde_json::to_vec_pretty(value).map_err(|error| error.to_string())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, raw).map_err(|error| error.to_string())?;
    if path.exists() {
        std::fs::remove_file(path).map_err(|error| error.to_string())?;
    }
    std::fs::rename(&tmp, path).map_err(|error| error.to_string())
}

/// URL del catálogo público anterior. Las instalaciones que ya la tenían
/// guardada se migran al repositorio principal para no quedar apuntando a un
/// repositorio que dejó de existir.
const LEGACY_CATALOG_URL: &str =
    "https://raw.githubusercontent.com/Infernalcorp/infernal-catalog/main/catalog.json";

fn migrate_sources(settings: &mut Settings) -> bool {
    let mut changed = false;
    for source in &mut settings.sources {
        if source.url == LEGACY_CATALOG_URL {
            source.url = crate::model::DEFAULT_SOURCE_URL.to_string();
            changed = true;
        }
    }
    changed
}

/// Las instalaciones anteriores a la firma del catálogo no tenían
/// `signature_url`. Se completa el de la fuente oficial para que el launcher
/// verifique la firma Ed25519 en lugar de aceptar el JSON sin firmar.
fn migrate_source_signatures(settings: &mut Settings) -> bool {
    let mut changed = false;
    for source in &mut settings.sources {
        if source.id == crate::model::DEFAULT_SOURCE_ID
            && source.url == crate::model::DEFAULT_SOURCE_URL
            && source.signature_url.as_deref().is_none_or(str::is_empty)
        {
            source.signature_url = Some(crate::model::DEFAULT_SIGNATURE_URL.to_string());
            changed = true;
        }
    }
    changed
}

pub fn load_settings(paths: &AppPaths) -> Settings {
    let mut settings: Settings = read_json(&paths.settings_file()).unwrap_or_default();
    let migrated_url = migrate_sources(&mut settings);
    let migrated_signature = migrate_source_signatures(&mut settings);
    if migrated_url || migrated_signature {
        let _ = save_settings(paths, &settings);
    }
    settings
}

pub fn save_settings(paths: &AppPaths, settings: &Settings) -> Result<(), String> {
    write_json(&paths.settings_file(), settings)
}

pub fn save_custom_apps(paths: &AppPaths, apps: &[CustomAppRecord]) -> Result<(), String> {
    write_json(&paths.custom_apps_file(), &apps.to_vec())
}

pub fn load_notifications(paths: &AppPaths) -> Vec<Notification> {
    read_json(&paths.notifications_file()).unwrap_or_default()
}

pub fn save_notifications(paths: &AppPaths, notifications: &[Notification]) -> Result<(), String> {
    write_json(&paths.notifications_file(), &notifications)
}

pub fn load_catalog_cache(
    paths: &AppPaths,
) -> (Catalog, Option<String>, HashMap<String, SourceCache>) {
    if let Some(cache) = read_json::<CatalogCache>(&paths.catalog_cache_file()) {
        if cache.catalog.validate().is_ok() {
            return (cache.catalog, cache.checked_at, cache.etags);
        }
    }
    (embedded_catalog(), None, HashMap::new())
}

pub fn save_catalog_cache(
    paths: &AppPaths,
    catalog: &Catalog,
    checked_at: Option<&str>,
    etags: &HashMap<String, SourceCache>,
) -> Result<(), String> {
    let cache = CatalogCache {
        schema: 1,
        catalog: catalog.clone(),
        checked_at: checked_at.map(str::to_string),
        etags: etags.clone(),
    };
    write_json(&paths.catalog_cache_file(), &cache)
}

pub fn build_snapshot(app: &AppHandle) -> Result<Snapshot, String> {
    let state = app.state::<AppState>();
    let settings = state.settings();
    let (catalog, checked_at, offline, errors) = {
        let catalog = state.catalog.read().unwrap();
        (
            catalog.catalog.clone(),
            catalog.checked_at.clone(),
            catalog.offline,
            catalog.errors.clone(),
        )
    };

    let installed_raw = infernal_hub::scan_installed(&state.paths.apps).unwrap_or_default();

    let mut running: Vec<String> = {
        let mut running = state.running.lock().unwrap();
        running.retain(|_, pid| util::is_pid_running(*pid));
        running.keys().cloned().collect()
    };
    running.sort();

    #[cfg(target_os = "windows")]
    let artcraft_catalog = state.artcraft_catalog.lock().unwrap().clone();

    let custom_apps = state
        .custom_apps
        .lock()
        .unwrap()
        .iter()
        .map(|app| {
            let resolved = crate::updates::resolve(app, &catalog, artcraft_catalog.as_ref());
            CustomAppInfo {
                id: app.id.clone(),
                name: app.name.clone(),
                path: app.path.clone(),
                args: app.args.clone(),
                running: running.contains(&format!("custom:{}", app.id)),
                icon: app.icon.clone(),
                accent: app.accent.clone(),
                section: app.section.clone(),
                version: resolved.version,
                latest: resolved.latest,
                update_available: resolved.update_available,
                updatable: resolved.updatable,
            }
        })
        .collect::<Vec<_>>();

    let mut installed = Vec::new();
    for app in installed_raw {
        let versions = infernal_hub::installed_versions(&state.paths.apps, &app.id)
            .unwrap_or_default()
            .into_iter()
            .map(|version| version.to_string())
            .collect::<Vec<_>>();
        let active = infernal_hub::active_version(&state.paths.apps, &app.id)
            .ok()
            .flatten()
            .map(|version| version.to_string())
            .unwrap_or_else(|| app.version.to_string());
        let channel = app
            .manifest
            .as_ref()
            .map(|manifest| manifest.channel.as_str())
            .unwrap_or("stable");
        let catalog_entry = catalog
            .apps
            .iter()
            .find(|manifest| manifest.id == app.id && manifest.channel == channel)
            .or_else(|| catalog.apps.iter().find(|manifest| manifest.id == app.id));
        let manifest = app.manifest.clone().or_else(|| catalog_entry.cloned());
        let name = manifest
            .as_ref()
            .map(|manifest| manifest.name.clone())
            .unwrap_or_else(|| app.id.clone());
        let latest_version = catalog_entry.map(|manifest| manifest.version.clone());
        let current_version = app.version.to_string();
        let update_available = latest_version
            .as_ref()
            .map(|latest| infernal_hub::update_available(&current_version, latest).unwrap_or(false))
            .unwrap_or(false);
        // Mismo número de versión pero otro build publicado (SHA/tamaño distinto).
        let repair_available = latest_version
            .as_deref()
            .is_some_and(|latest| latest == current_version)
            && match (app.manifest.as_ref(), catalog_entry) {
                (Some(installed_manifest), Some(catalog_manifest)) => {
                    let platform = infernal_hub::current_platform();
                    match (
                        installed_manifest.platforms.get(platform),
                        catalog_manifest.platforms.get(platform),
                    ) {
                        (Some(installed_asset), Some(catalog_asset)) => {
                            installed_asset.sha256 != catalog_asset.sha256
                                || installed_asset.size != catalog_asset.size
                        }
                        _ => false,
                    }
                }
                _ => false,
            };
        let pinned = infernal_hub::is_pinned(&state.paths.apps, &app.id).unwrap_or(false);
        let folder = app
            .path
            .parent()
            .map(|path| path.to_string_lossy().to_string())
            .unwrap_or_default();
        let installed_at = app
            .path
            .parent()
            .and_then(|dir| infernal_hub::read_record(dir).ok().flatten())
            .and_then(|record| record.installed_at.parse::<i64>().ok())
            .map(util::iso_from_seconds);
        installed.push(InstalledInfo {
            id: app.id.clone(),
            name,
            version: app.version.to_string(),
            active_version: active,
            versions,
            path: app.path.to_string_lossy().to_string(),
            folder,
            installed_at,
            latest_version,
            update_available,
            repair_available,
            pinned,
            running: running.contains(&app.id),
            manifest,
        });
    }
    installed.sort_by_key(|a| a.name.to_lowercase());

    let sources = settings
        .sources
        .iter()
        .map(|source| SourceInfo {
            id: source.id.clone(),
            name: source.name.clone(),
            url: source.url.clone(),
            channel: source.channel.clone(),
            enabled: source.enabled,
            priority: source.priority,
            signed: source.signature_url.is_some(),
            error: errors
                .iter()
                .find(|error| error.source_id == source.id)
                .map(|error| error.message.clone()),
        })
        .collect::<Vec<_>>();

    let notifications = {
        let mut notifications = state.notifications.lock().unwrap().clone();
        notifications.sort_by_key(|a| std::cmp::Reverse(a.created_at));
        notifications
    };
    let unread = notifications.iter().filter(|item| !item.read).count();

    let jobs = {
        let mut jobs = state.jobs.lock().unwrap();
        let cutoff = util::now_ms().saturating_sub(10 * 60 * 1000);
        jobs.retain(|_, job| {
            !job.info.done
                || job
                    .info
                    .finished_at
                    .map(|finished| finished > cutoff)
                    .unwrap_or(true)
        });
        let mut jobs = jobs
            .values()
            .map(|job| job.info.clone())
            .collect::<Vec<_>>();
        jobs.sort_by_key(|a| std::cmp::Reverse(a.started_at));
        jobs
    };

    let external_apps = state.external_apps.lock().unwrap().clone();

    Ok(Snapshot {
        launcher_version: app.package_info().version.to_string(),
        platform: infernal_hub::current_platform().to_string(),
        catalog,
        installed,
        settings,
        sources,
        notifications,
        unread,
        checked_at,
        offline,
        source_errors: errors,
        jobs,
        running,
        custom_apps,
        external_apps,
        data_dir: state.paths.data.to_string_lossy().to_string(),
        logs_dir: state.paths.logs.to_string_lossy().to_string(),
    })
}

pub fn emit_snapshot(app: &AppHandle) {
    if let Ok(snapshot) = build_snapshot(app) {
        let _ = app.emit("snapshot://changed", snapshot);
    }
}

pub fn update_job(app: &AppHandle, job_id: &str, update: impl FnOnce(&mut JobInfo)) {
    let state = app.state::<AppState>();
    let info = {
        let mut jobs = state.jobs.lock().unwrap();
        let Some(job) = jobs.get_mut(job_id) else {
            return;
        };
        update(&mut job.info);
        job.info.clone()
    };
    let _ = app.emit("job://updated", info);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_legacy_catalog_url() {
        let mut settings = Settings::default();
        settings.sources[0].url = LEGACY_CATALOG_URL.to_string();
        assert!(migrate_sources(&mut settings));
        assert_eq!(settings.sources[0].url, crate::model::DEFAULT_SOURCE_URL);
    }

    #[test]
    fn migrates_missing_signature_url_for_default_source() {
        let mut settings = Settings::default();
        settings.sources[0].signature_url = None;
        assert!(migrate_source_signatures(&mut settings));
        assert_eq!(
            settings.sources[0].signature_url.as_deref(),
            Some(crate::model::DEFAULT_SIGNATURE_URL)
        );
        assert!(!migrate_source_signatures(&mut settings));
    }

    #[test]
    fn keeps_custom_sources_untouched() {
        let mut settings = Settings::default();
        settings.sources[0].url = "https://example.com/catalog.json".to_string();
        assert!(!migrate_sources(&mut settings));
        assert_eq!(settings.sources[0].url, "https://example.com/catalog.json");
    }
}
