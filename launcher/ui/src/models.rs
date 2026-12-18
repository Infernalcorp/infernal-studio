//! Espejos de los tipos del backend y vistas derivadas para la interfaz.

use infernal_protocol::{AppManifest, Catalog};
use serde::{Deserialize, Serialize};

pub const GENERIC_LOGO: &str =
    "   .------.\n  /  .--.  \\\n |  /    \\  |\n |  \\    /  |\n  \\  '--'  /\n   '------'";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CatalogSource {
    pub id: String,
    pub name: String,
    pub url: String,
    pub channel: String,
    pub enabled: bool,
    pub priority: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppSection {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub sources: Vec<CatalogSource>,
    pub auto_check: bool,
    pub check_interval_minutes: u32,
    pub keep_versions: usize,
    pub reduce_motion: bool,
    pub view_mode: String,
    pub sort: String,
    pub close_to_tray: bool,
    pub notifications: bool,
    pub auto_check_updates: bool,
    pub update_remind_at: Option<u64>,
    pub update_remind_version: Option<String>,
    pub create_shortcuts: bool,
    pub onboarded: bool,
    pub app_colors: bool,
    pub app_sections: Vec<AppSection>,
    #[serde(default = "default_channel")]
    pub channel: String,
    #[serde(default = "default_language")]
    pub language: String,
    pub auto_update: bool,
    pub update_on_launch: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sources: Vec::new(),
            auto_check: true,
            check_interval_minutes: 60,
            keep_versions: 2,
            reduce_motion: false,
            view_mode: "grid".to_string(),
            sort: "name".to_string(),
            close_to_tray: true,
            notifications: true,
            auto_check_updates: true,
            update_remind_at: None,
            update_remind_version: None,
            create_shortcuts: true,
            onboarded: false,
            app_colors: true,
            app_sections: Vec::new(),
            channel: "stable".to_string(),
            language: "es".to_string(),
            auto_update: false,
            update_on_launch: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct SourceInfo {
    pub id: String,
    pub name: String,
    pub url: String,
    pub channel: String,
    pub enabled: bool,
    pub priority: u32,
    #[serde(default)]
    pub signed: bool,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct SourceError {
    pub source_id: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct SourceTest {
    pub source_id: String,
    pub ok: bool,
    pub apps: usize,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Notification {
    pub id: String,
    pub title: String,
    pub body: String,
    pub kind: String,
    pub created_at: u64,
    pub read: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct JobInfo {
    pub id: String,
    pub app_id: String,
    pub app_name: String,
    pub kind: String,
    pub phase: String,
    pub received: u64,
    pub total: u64,
    pub percent: f64,
    pub done: bool,
    pub success: bool,
    #[serde(default)]
    pub error: Option<String>,
    pub started_at: u64,
    #[serde(default)]
    pub finished_at: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct InstalledInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub active_version: String,
    pub versions: Vec<String>,
    pub path: String,
    pub folder: String,
    #[serde(default)]
    pub installed_at: Option<String>,
    #[serde(default)]
    pub latest_version: Option<String>,
    pub update_available: bool,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub repair_available: bool,
    pub running: bool,
    #[serde(default)]
    pub manifest: Option<AppManifest>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct CustomAppInfo {
    pub id: String,
    pub name: String,
    pub path: String,
    #[serde(default)]
    pub args: String,
    pub running: bool,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub accent: Option<String>,
    #[serde(default)]
    pub section: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub latest: Option<String>,
    #[serde(default)]
    pub update_available: bool,
    #[serde(default)]
    pub updatable: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Snapshot {
    pub launcher_version: String,
    pub platform: String,
    pub catalog: Catalog,
    pub installed: Vec<InstalledInfo>,
    pub settings: Settings,
    pub sources: Vec<SourceInfo>,
    pub notifications: Vec<Notification>,
    pub unread: usize,
    #[serde(default)]
    pub checked_at: Option<String>,
    pub offline: bool,
    pub source_errors: Vec<SourceError>,
    pub jobs: Vec<JobInfo>,
    pub running: Vec<String>,
    pub custom_apps: Vec<CustomAppInfo>,
    #[serde(default)]
    pub external_apps: Vec<ExternalInstall>,
    pub data_dir: String,
    pub logs_dir: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ExternalInstall {
    pub app_id: String,
    pub display_name: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub uninstall_string: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct SelfUpdateInfo {
    pub current: String,
    #[serde(default)]
    pub latest: Option<String>,
    pub available: bool,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub asset_url: Option<String>,
    #[serde(default)]
    pub asset_name: Option<String>,
    #[serde(default)]
    pub asset_sha256: Option<String>,
    #[serde(default)]
    pub asset_size: Option<u64>,
    #[serde(default)]
    pub asset_path: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AppView {
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub icon: String,
    pub description: String,
    pub logo: String,
    pub repo: String,
    pub entrypoint: String,
    pub channel: String,
    pub version: String,
    pub latest_version: Option<String>,
    pub installed_version: Option<String>,
    pub versions: Vec<String>,
    pub installed: bool,
    pub update_available: bool,
    pub repair_available: bool,
    pub pinned: bool,
    pub running: bool,
    pub installed_at: Option<String>,
    pub manifest: Option<AppManifest>,
    pub installed_info: Option<InstalledInfo>,
}

impl AppView {
    fn from_pair(manifest: Option<AppManifest>, installed: Option<InstalledInfo>) -> Self {
        let id = manifest
            .as_ref()
            .map(|manifest| manifest.id.clone())
            .or_else(|| installed.as_ref().map(|installed| installed.id.clone()))
            .unwrap_or_default();
        let name = manifest
            .as_ref()
            .map(|manifest| manifest.name.clone())
            .or_else(|| installed.as_ref().map(|installed| installed.name.clone()))
            .unwrap_or_else(|| "Aplicación".to_string());
        let installed_version = installed
            .as_ref()
            .map(|installed| installed.version.clone());
        let latest_version = manifest
            .as_ref()
            .map(|manifest| manifest.version.clone())
            .or_else(|| {
                installed
                    .as_ref()
                    .and_then(|installed| installed.latest_version.clone())
            });
        let update_available = installed
            .as_ref()
            .map(|installed| installed.update_available)
            .unwrap_or(false);
        Self {
            id,
            name,
            subtitle: manifest
                .as_ref()
                .map(|manifest| manifest.subtitle.clone())
                .unwrap_or_default(),
            icon: manifest
                .as_ref()
                .map(|manifest| manifest.icon.clone())
                .unwrap_or_default(),
            description: manifest
                .as_ref()
                .map(|manifest| manifest.description.clone())
                .or_else(|| {
                    installed.as_ref().map(|_| {
                        "Aplicación instalada que ya no aparece en el catálogo actual.".to_string()
                    })
                })
                .unwrap_or_default(),
            logo: manifest
                .as_ref()
                .map(|manifest| manifest.logo_ascii.clone())
                .filter(|logo| !logo.trim().is_empty())
                .unwrap_or_else(|| GENERIC_LOGO.to_string()),
            repo: manifest
                .as_ref()
                .map(|manifest| manifest.repo.clone())
                .unwrap_or_default(),
            entrypoint: manifest
                .as_ref()
                .map(|manifest| manifest.entrypoint.clone())
                .unwrap_or_default(),
            channel: manifest
                .as_ref()
                .map(|manifest| manifest.channel.clone())
                .or_else(|| {
                    installed
                        .as_ref()
                        .and_then(|installed| installed.manifest.as_ref())
                        .map(|manifest| manifest.channel.clone())
                })
                .unwrap_or_else(|| "stable".to_string()),
            version: latest_version
                .clone()
                .or_else(|| installed_version.clone())
                .unwrap_or_else(|| "—".to_string()),
            latest_version,
            installed_version,
            versions: installed
                .as_ref()
                .map(|installed| installed.versions.clone())
                .unwrap_or_default(),
            installed: installed.is_some(),
            update_available,
            repair_available: installed
                .as_ref()
                .map(|installed| installed.repair_available)
                .unwrap_or(false),
            pinned: installed
                .as_ref()
                .map(|installed| installed.pinned)
                .unwrap_or(false),
            running: installed
                .as_ref()
                .map(|installed| installed.running)
                .unwrap_or(false),
            installed_at: installed
                .as_ref()
                .and_then(|installed| installed.installed_at.clone()),
            manifest,
            installed_info: installed,
        }
    }
}

pub fn build_apps(snapshot: &Snapshot, channel: &str) -> Vec<AppView> {
    // El catálogo puede traer la misma app en stable y nightly: se muestra una
    // sola tarjeta, la del canal elegido (o la única que exista).
    let mut selected: Vec<&AppManifest> = Vec::new();
    for manifest in &snapshot.catalog.apps {
        match selected.iter().position(|chosen| chosen.id == manifest.id) {
            Some(index) => {
                if selected[index].channel != channel && manifest.channel == channel {
                    selected[index] = manifest;
                }
            }
            None => selected.push(manifest),
        }
    }
    let mut apps = Vec::new();
    for manifest in selected {
        let installed = snapshot
            .installed
            .iter()
            .find(|installed| installed.id == manifest.id)
            .cloned();
        apps.push(AppView::from_pair(Some(manifest.clone()), installed));
    }
    // Las apps instaladas que ya no están en el catálogo (retiradas) no se
    // mezclan con las tarjetas vigentes: la vista las muestra aparte para
    // desinstalarlas.
    apps
}

pub fn sort_apps(apps: &mut [AppView], sort: &str) {
    match sort {
        "version" => apps.sort_by(|a, b| {
            b.version
                .cmp(&a.version)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        }),
        "updated" => apps.sort_by(|a, b| {
            b.installed_at
                .cmp(&a.installed_at)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        }),
        _ => apps.sort_by_key(|a| a.name.to_lowercase()),
    }
}

pub fn format_timestamp(ms: u64) -> String {
    let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(ms as f64));
    let iso = String::from(date.to_iso_string());
    iso.replace('T', " ").chars().take(16).collect()
}

pub fn format_iso(iso: &str) -> String {
    iso.replace('T', " ").chars().take(16).collect()
}

fn default_channel() -> String {
    "stable".to_string()
}

fn default_language() -> String {
    "es".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use infernal_protocol::{AppManifest, Catalog, APP_SCHEMA, CATALOG_SCHEMA};
    use std::collections::BTreeMap;

    fn manifest(id: &str, channel: &str, version: &str) -> AppManifest {
        AppManifest {
            schema: APP_SCHEMA,
            id: id.to_string(),
            name: format!("App {id}"),
            version: version.to_string(),
            channel: channel.to_string(),
            min_launcher: "0.1.0".to_string(),
            description: String::new(),
            subtitle: String::new(),
            icon: String::new(),
            repo: String::new(),
            logo_ascii: " /\\\n/__\\".to_string(),
            entrypoint: "app.exe".to_string(),
            platforms: BTreeMap::new(),
            published_at: String::new(),
            changelog: String::new(),
        }
    }

    fn snapshot(apps: Vec<AppManifest>) -> Snapshot {
        Snapshot {
            launcher_version: "0.9.1".to_string(),
            platform: "windows-x86_64".to_string(),
            catalog: Catalog {
                schema: CATALOG_SCHEMA,
                generated_at: String::new(),
                apps,
            },
            installed: Vec::new(),
            settings: Settings::default(),
            sources: Vec::new(),
            notifications: Vec::new(),
            unread: 0,
            checked_at: None,
            offline: false,
            source_errors: Vec::new(),
            jobs: Vec::new(),
            running: Vec::new(),
            custom_apps: Vec::new(),
            external_apps: Vec::new(),
            data_dir: String::new(),
            logs_dir: String::new(),
        }
    }

    fn rows(apps: &[AppView]) -> Vec<String> {
        apps.iter()
            .map(|app| format!("{}|{}|{}|{}", app.id, app.name, app.version, app.channel))
            .collect()
    }

    #[test]
    fn build_apps_picks_the_selected_channel() {
        let snap = snapshot(vec![
            manifest("demo", "stable", "1.0.0"),
            manifest("demo", "nightly", "1.1.0-nightly.1"),
        ]);
        assert_eq!(
            rows(&build_apps(&snap, "stable")),
            vec!["demo|App demo|1.0.0|stable"]
        );
        assert_eq!(
            rows(&build_apps(&snap, "nightly")),
            vec!["demo|App demo|1.1.0-nightly.1|nightly"]
        );
    }

    #[test]
    fn build_apps_falls_back_when_the_channel_is_missing() {
        let snap = snapshot(vec![manifest("solo", "nightly", "2.0.0-rc.1")]);
        assert_eq!(
            rows(&build_apps(&snap, "stable")),
            vec!["solo|App solo|2.0.0-rc.1|nightly"]
        );
    }

    #[test]
    fn build_apps_hides_installed_apps_retired_from_the_catalog() {
        let mut snap = snapshot(vec![manifest("demo", "stable", "1.0.0")]);
        snap.installed.push(InstalledInfo {
            id: "ascii-video".to_string(),
            name: "ASCII Video Studio".to_string(),
            version: "2.2.0".to_string(),
            active_version: "2.2.0".to_string(),
            versions: vec!["2.2.0".to_string()],
            path: r"C:\Apps\ascii-video.exe".to_string(),
            folder: r"C:\Apps".to_string(),
            installed_at: None,
            latest_version: None,
            update_available: false,
            pinned: false,
            repair_available: false,
            running: false,
            manifest: None,
        });
        assert_eq!(
            rows(&build_apps(&snap, "stable")),
            vec!["demo|App demo|1.0.0|stable"]
        );
    }

    #[test]
    fn build_apps_golden_order_and_dedup() {
        let snap = snapshot(vec![
            manifest("zeta", "nightly", "3.0.0-nightly.2"),
            manifest("alfa", "stable", "1.2.3"),
            manifest("zeta", "stable", "2.9.0"),
        ]);
        // La primera aparición marca el orden; el canal elegido sustituye los datos.
        assert_eq!(
            rows(&build_apps(&snap, "stable")),
            vec!["zeta|App zeta|2.9.0|stable", "alfa|App alfa|1.2.3|stable"]
        );
    }
}
