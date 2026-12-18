//! Tipos compartidos entre los comandos y la interfaz.
//!
//! Todo lo que cruza el puente de Tauri se serializa con `serde`; la UI
//! mantiene espejos de estos tipos en `launcher/ui/src/models.rs`.

use std::collections::HashMap;

use infernal_protocol::{AppManifest, Catalog};
use serde::{Deserialize, Serialize};

use crate::util::now_ms;

pub const DEFAULT_SOURCE_ID: &str = "infernal-stable";
pub const DEFAULT_SOURCE_URL: &str =
    "https://raw.githubusercontent.com/Infernalcorp/infernal-studio/main/catalog/catalog.json";
pub const DEFAULT_SIGNATURE_URL: &str =
    "https://raw.githubusercontent.com/Infernalcorp/infernal-studio/main/catalog/catalog.json.sig";
/// Clave pública Ed25519 del catálogo de Infernal Studio (hex).
pub const CATALOG_PUBLIC_KEY: &str =
    "8a5d781a0903ba88c9eb674f649c1b7a5bb0cc9c44969dd75c7434f0554ea94e";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogSource {
    pub id: String,
    pub name: String,
    pub url: String,
    /// URL de la firma Ed25519 del catálogo. Si está vacío, la fuente se
    /// acepta sin firmar (solo recomendado para catálogos propios de prueba).
    #[serde(default)]
    pub signature_url: Option<String>,
    #[serde(default = "default_channel")]
    pub channel: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_priority")]
    pub priority: u32,
}

fn default_channel() -> String {
    "stable".to_string()
}

fn default_language() -> String {
    "es".to_string()
}

fn default_true() -> bool {
    true
}

fn default_priority() -> u32 {
    100
}

impl CatalogSource {
    pub fn default_source() -> Self {
        Self {
            id: DEFAULT_SOURCE_ID.to_string(),
            name: "INFERNAL / STABLE".to_string(),
            url: DEFAULT_SOURCE_URL.to_string(),
            signature_url: Some(DEFAULT_SIGNATURE_URL.to_string()),
            channel: "stable".to_string(),
            enabled: true,
            priority: 10,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSection {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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
    /// Canal de apps que muestra el catálogo: `stable` o `nightly`.
    #[serde(default = "default_channel")]
    pub channel: String,
    /// Idioma de la interfaz: `es` o `en`.
    #[serde(default = "default_language")]
    pub language: String,
    /// Instalar automáticamente las actualizaciones que aparezcan en el catálogo.
    pub auto_update: bool,
    /// Actualizar la app antes de abrirla desde un acceso directo si el catálogo
    /// ya conoce una versión nueva (sin esperar a la red).
    pub update_on_launch: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sources: vec![CatalogSource::default_source()],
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceInfo {
    pub id: String,
    pub name: String,
    pub url: String,
    pub channel: String,
    pub enabled: bool,
    pub priority: u32,
    /// La fuente declara firma Ed25519 para su catálogo.
    pub signed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceError {
    pub source_id: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceTest {
    pub source_id: String,
    pub ok: bool,
    pub apps: usize,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Notification {
    pub id: String,
    pub title: String,
    pub body: String,
    pub kind: String,
    pub created_at: u64,
    pub read: bool,
}

impl Notification {
    pub fn new(title: impl Into<String>, body: impl Into<String>, kind: impl Into<String>) -> Self {
        let title = title.into();
        let created_at = now_ms();
        Self {
            id: format!("ntf-{created_at}-{}", short_hash(&title)),
            title,
            body: body.into(),
            kind: kind.into(),
            created_at,
            read: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub started_at: u64,
    pub finished_at: Option<u64>,
}

impl JobInfo {
    pub fn new(id: String, app_id: String, app_name: String, kind: &str) -> Self {
        Self {
            id,
            app_id,
            app_name,
            kind: kind.to_string(),
            phase: "queued".to_string(),
            received: 0,
            total: 0,
            percent: 0.0,
            done: false,
            success: false,
            error: None,
            started_at: now_ms(),
            finished_at: None,
        }
    }

    pub fn set_progress(&mut self, received: u64, total: u64) {
        self.received = received;
        self.total = total;
        self.percent = if total == 0 {
            0.0
        } else {
            (received as f64 / total as f64 * 100.0).clamp(0.0, 100.0)
        };
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub active_version: String,
    pub versions: Vec<String>,
    pub path: String,
    pub folder: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub installed_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latest_version: Option<String>,
    pub update_available: bool,
    /// La versión activa se eligió manualmente (rollback): las actualizaciones
    /// automáticas la respetan hasta que el usuario actualice a mano.
    #[serde(default)]
    pub pinned: bool,
    /// El catálogo publica otro build con el mismo número de versión.
    #[serde(default)]
    pub repair_available: bool,
    pub running: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manifest: Option<AppManifest>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomAppRecord {
    pub id: String,
    pub name: String,
    pub path: String,
    #[serde(default)]
    pub args: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    /// Id de la app del catálogo con la que se emparejó (actualizaciones).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog_id: Option<String>,
    /// Id de la app en el catálogo oficial de ArtCraft.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artcraft_id: Option<String>,
    /// Versión instalada detectada (recursos del exe o MSI).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Origen de la app: `artcraft`, `catalog` o `local`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    /// Última versión para la que ya se mostró un aviso de actualización.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notified_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomAppInfo {
    pub id: String,
    pub name: String,
    pub path: String,
    pub args: String,
    pub running: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latest: Option<String>,
    pub update_available: bool,
    /// `true` si el launcher puede instalar la actualización; `false` si la app
    /// debe actualizarse al abrirse (solo se avisa).
    pub updatable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub launcher_version: String,
    pub platform: String,
    pub catalog: Catalog,
    pub installed: Vec<InstalledInfo>,
    pub settings: Settings,
    pub sources: Vec<SourceInfo>,
    pub notifications: Vec<Notification>,
    pub unread: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked_at: Option<String>,
    pub offline: bool,
    pub source_errors: Vec<SourceError>,
    pub jobs: Vec<JobInfo>,
    pub running: Vec<String>,
    pub custom_apps: Vec<CustomAppInfo>,
    /// Copias de apps del catálogo instaladas fuera del launcher (registro HKCU).
    #[serde(default)]
    pub external_apps: Vec<ExternalInstall>,
    pub data_dir: String,
    pub logs_dir: String,
}

/// Copia de una app del catálogo detectada en «Aplicaciones instaladas» de
/// Windows pero no gestionada por el launcher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalInstall {
    pub app_id: String,
    pub display_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uninstall_string: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogCache {
    pub schema: u32,
    pub catalog: Catalog,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked_at: Option<String>,
    #[serde(default)]
    pub etags: HashMap<String, SourceCache>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SourceCache {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub etag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_modified: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub apps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelfUpdateInfo {
    pub current: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latest: Option<String>,
    pub available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asset_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asset_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asset_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asset_size: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asset_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

pub fn short_hash(value: &str) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    format!("{:x}", hasher.finish() & 0xffff_ffff)
}
