//! Catálogo oficial de ArtCraft (solo lectura).
//!
//! ArtCraft publica `https://getartcraft.com/launcher-catalog.toml`, el mismo
//! catálogo firmado que usa su launcher. Lo usamos para saber qué apps existen,
//! cuál es su última versión y dónde está el MSI de Windows. No escribimos en
//! sus carpetas ni ejecutamos su actualizador: descargamos el MSI oficial,
//! verificamos su SHA-256 y lo instalamos en silencio.

#![cfg(target_os = "windows")]

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::fileinfo;
use crate::paths::AppPaths;
use crate::state::AppState;

pub const CATALOG_URL: &str = "https://getartcraft.com/launcher-catalog.toml";
const CACHE_FILE: &str = "artcraft-catalog.toml";
const CACHE_MAX_AGE: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Clone, Debug, Default)]
pub struct Catalog {
    pub apps: Vec<CatalogApp>,
}

#[derive(Clone, Debug)]
pub struct CatalogApp {
    pub id: String,
    pub name: String,
    pub binary: String,
    pub latest: String,
    pub msi_url: Option<String>,
    pub msi_sha256: Option<String>,
    pub website: Option<String>,
}

#[derive(Clone, Debug)]
pub struct InstalledApp {
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    pub path: Option<String>,
    pub latest: String,
    pub update_available: bool,
    pub website: Option<String>,
}

impl Catalog {
    pub fn app(&self, id: &str) -> Option<&CatalogApp> {
        self.apps.iter().find(|app| app.id == id)
    }

    pub fn installed(&self) -> Vec<InstalledApp> {
        let registry = registry_apps();
        let mut result = Vec::new();
        for app in &self.apps {
            let entry = registry.iter().find(|entry| {
                entry.display.eq_ignore_ascii_case(&app.name)
                    || entry
                        .display
                        .to_lowercase()
                        .contains(&app.name.to_lowercase())
            });
            let Some(entry) = entry else {
                continue;
            };
            let path = locate(app);
            let version = Some(entry.version.clone())
                .filter(|version| !version.is_empty())
                .or_else(|| {
                    path.as_deref()
                        .and_then(|path| fileinfo::file_version(Path::new(path)))
                });
            let update_available = version
                .as_deref()
                .map(|current| {
                    infernal_hub::update_available(current, &app.latest).unwrap_or(false)
                })
                .unwrap_or(false);
            result.push(InstalledApp {
                id: app.id.clone(),
                name: app.name.clone(),
                version,
                path,
                latest: app.latest.clone(),
                update_available,
                website: app.website.clone(),
            });
        }
        result
    }
}

#[derive(Deserialize)]
struct CatalogFile {
    #[serde(default)]
    apps: Vec<TomlApp>,
}

#[derive(Deserialize)]
struct TomlApp {
    id: String,
    name: String,
    #[serde(default)]
    binary: Option<String>,
    #[serde(default)]
    website: Option<String>,
    #[serde(default)]
    releases: TomlReleases,
}

#[derive(Deserialize, Default)]
struct TomlReleases {
    #[serde(default)]
    stable: Option<TomlRelease>,
}

#[derive(Deserialize)]
struct TomlRelease {
    version: String,
    #[serde(default)]
    assets: Vec<TomlAsset>,
}

#[derive(Deserialize)]
struct TomlAsset {
    name: String,
    download_url: String,
    #[serde(default)]
    sha256: Option<String>,
}

fn parse(text: &str) -> Result<Catalog, String> {
    let file: CatalogFile = toml::from_str(text).map_err(|error| error.to_string())?;
    let mut apps = Vec::new();
    for app in file.apps {
        let Some(release) = app.releases.stable else {
            continue;
        };
        let binary = app.binary.unwrap_or_else(|| app.id.clone());
        let msi = release
            .assets
            .iter()
            .find(|asset| asset.name.ends_with(".msi") && asset.name.contains("windows-x64"));
        apps.push(CatalogApp {
            id: app.id,
            name: app.name,
            binary,
            latest: release.version,
            msi_url: msi.map(|asset| asset.download_url.clone()),
            msi_sha256: msi.and_then(|asset| asset.sha256.clone()),
            website: app.website,
        });
    }
    Ok(Catalog { apps })
}

pub fn cache_path(paths: &AppPaths) -> PathBuf {
    paths.cache.join(CACHE_FILE)
}

fn read_cache(paths: &AppPaths) -> Option<(Catalog, SystemTime)> {
    let path = cache_path(paths);
    let metadata = std::fs::metadata(&path).ok()?;
    let modified = metadata.modified().ok()?;
    let text = std::fs::read_to_string(&path).ok()?;
    let catalog = parse(&text).ok()?;
    Some((catalog, modified))
}

/// Carga el catálogo en memoria (sin red) para pintar estados en el snapshot.
pub fn load(paths: &AppPaths) -> Option<Catalog> {
    read_cache(paths).map(|(catalog, _)| catalog)
}

/// Devuelve el catálogo: memoria, caché en disco o red (con reintento).
pub fn ensure(app: &AppHandle, force: bool) -> Option<Catalog> {
    {
        let state = app.state::<AppState>();
        let current = state.artcraft_catalog.lock().unwrap();
        if let Some(catalog) = current.as_ref() {
            if !force {
                return Some(catalog.clone());
            }
        }
    }
    if !force {
        if let Some((catalog, modified)) = read_cache(&app.state::<AppState>().paths) {
            let fresh = modified
                .elapsed()
                .map(|age| age < CACHE_MAX_AGE)
                .unwrap_or(false);
            *app.state::<AppState>().artcraft_catalog.lock().unwrap() = Some(catalog.clone());
            if fresh {
                return Some(catalog);
            }
        }
    }

    match fetch(app, force) {
        Ok(catalog) => Some(catalog),
        Err(error) => {
            app.state::<AppState>()
                .paths
                .log("WARN", &format!("catálogo de ArtCraft: {error}"));
            let stale = read_cache(&app.state::<AppState>().paths).map(|(catalog, _)| catalog);
            if stale.is_some() {
                *app.state::<AppState>().artcraft_catalog.lock().unwrap() = stale.clone();
            }
            stale
        }
    }
}

fn fetch(app: &AppHandle, force: bool) -> Result<Catalog, String> {
    let paths = &app.state::<AppState>().paths;
    let client = reqwest::blocking::Client::builder()
        .user_agent(format!(
            "InfernalStudio/{} (+https://infernal.studio)",
            app.package_info().version
        ))
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|error| error.to_string())?;
    let mut text = None;
    if let Ok(response) = client.get(CATALOG_URL).send() {
        if let Ok(response) = response.error_for_status() {
            if let Ok(body) = response.text() {
                if body.len() < 4 * 1024 * 1024 {
                    text = Some(body);
                }
            }
        }
    }
    if text.is_none() {
        text = local_catalog_text();
    }
    let text = text.ok_or_else(|| "no se pudo descargar el catálogo".to_string())?;
    let catalog = parse(&text)?;
    if force || cache_path(paths).exists() {
        let _ = std::fs::write(cache_path(paths), text.as_bytes());
    } else {
        let _ = std::fs::create_dir_all(&paths.cache);
        let _ = std::fs::write(cache_path(paths), text.as_bytes());
    }
    *app.state::<AppState>().artcraft_catalog.lock().unwrap() = Some(catalog.clone());
    Ok(catalog)
}

/// Respaldo: el launcher de ArtCraft guarda el TOML dentro de un JSON.
fn local_catalog_text() -> Option<String> {
    let path = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)?
        .join("ArtCraft Launcher")
        .join("launcher-catalog.json");
    let raw = std::fs::read_to_string(path).ok()?;
    #[derive(Deserialize)]
    struct Local {
        catalog: String,
    }
    let local: Local = serde_json::from_str(&raw).ok()?;
    Some(local.catalog)
}

#[derive(Clone)]
struct RegistryApp {
    display: String,
    version: String,
}

fn registry_apps() -> Vec<RegistryApp> {
    use winreg::enums::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
    };
    use winreg::RegKey;

    let roots = [
        (HKEY_CURRENT_USER, KEY_READ),
        (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_64KEY),
        (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_32KEY),
    ];
    let mut result = Vec::new();
    for (hive, flags) in roots {
        let root = RegKey::predef(hive);
        let Ok(uninstall) = root.open_subkey_with_flags(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
            flags,
        ) else {
            continue;
        };
        for name in uninstall.enum_keys().flatten() {
            let Ok(key) = uninstall.open_subkey_with_flags(&name, flags) else {
                continue;
            };
            let display: String = key.get_value("DisplayName").unwrap_or_default();
            let publisher: String = key.get_value("Publisher").unwrap_or_default();
            if !(publisher.contains("Learning Machines")
                || publisher.contains("ArtCraft")
                || display.to_lowercase().contains("craft"))
            {
                continue;
            }
            let version: String = key.get_value("DisplayVersion").unwrap_or_default();
            if !display.is_empty() {
                result.push(RegistryApp { display, version });
            }
        }
    }
    result
}

fn locate(app: &CatalogApp) -> Option<String> {
    let exe = format!("{}.exe", app.binary);
    if let Some(path) = app_path(&exe) {
        return Some(path.to_string_lossy().to_string());
    }
    if let Some(path) = log_path(&app.id, &app.binary) {
        return Some(path.to_string_lossy().to_string());
    }
    for (root, depth) in scan_roots() {
        if let Some(path) = find_file(&root, &exe, depth) {
            return Some(path.to_string_lossy().to_string());
        }
    }
    None
}

fn app_path(exe: &str) -> Option<PathBuf> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
    use winreg::RegKey;
    let key = format!("Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{exe}");
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let root = RegKey::predef(hive);
        if let Ok(key) = root.open_subkey_with_flags(&key, KEY_READ) {
            let value: String = key.get_value("").unwrap_or_default();
            let path = PathBuf::from(value.trim().trim_matches('"'));
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}

fn log_path(id: &str, binary: &str) -> Option<PathBuf> {
    let dir = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)?
        .join("ArtCraft Launcher")
        .join("downloads");
    let mut logs: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .map(|ext| ext.eq_ignore_ascii_case("log"))
                .unwrap_or(false)
                && path
                    .file_name()
                    .map(|name| name.to_string_lossy().starts_with(&format!("{id}-")))
                    .unwrap_or(false)
        })
        .collect();
    logs.sort_by_key(|path| {
        std::fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .ok()
    });
    let exe = format!("{binary}.exe").to_lowercase();
    for log in logs.iter().rev() {
        let Ok(text) = std::fs::read_to_string(log) else {
            continue;
        };
        for line in text.lines().rev() {
            let Some(index) = line.find("Its value is '") else {
                continue;
            };
            let rest = &line[index + "Its value is '".len()..];
            let Some(end) = rest.find('\'') else {
                continue;
            };
            let candidate = rest[..end].trim();
            if candidate.to_lowercase().ends_with(&exe) {
                let path = PathBuf::from(candidate);
                if path.is_file() {
                    return Some(path);
                }
            }
        }
    }
    None
}

fn scan_roots() -> Vec<(PathBuf, u8)> {
    let mut roots = Vec::new();
    let mut push = |path: PathBuf, depth: u8| {
        if path.is_dir() {
            roots.push((path, depth));
        }
    };
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        push(PathBuf::from(&local).join("Programs"), 3);
        push(PathBuf::from(&local), 2);
    }
    if let Some(program_files) = std::env::var_os("PROGRAMFILES") {
        push(PathBuf::from(program_files), 2);
    }
    if let Some(program_files) = std::env::var_os("PROGRAMFILES(X86)") {
        push(PathBuf::from(program_files), 2);
    }
    if let Some(home) = std::env::var_os("USERPROFILE") {
        let home = PathBuf::from(home);
        push(home.join("Desktop"), 4);
        push(home.join("Escritorio"), 4);
        if let Ok(entries) = std::fs::read_dir(&home) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with("OneDrive") {
                    let base = entry.path();
                    push(base.join("Desktop"), 4);
                    push(base.join("Escritorio").join("Desktop"), 4);
                }
            }
        }
    }
    roots
}

fn find_file(root: &Path, target: &str, depth: u8) -> Option<PathBuf> {
    if depth == 0 || !root.is_dir() {
        return None;
    }
    let entries = std::fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_file(&path, target, depth - 1) {
                return Some(found);
            }
        } else if path
            .file_name()
            .map(|name| name.to_string_lossy().eq_ignore_ascii_case(target))
            .unwrap_or(false)
        {
            return Some(path);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_catalog_and_picks_windows_msi() {
        let text = r#"
generated_at = "2026-12-04T00:00:00Z"

[[apps]]
id = "photocraft"
name = "PhotoCraft"
binary = "photocraft"
website = "https://example.test/photocraft"

[apps.releases.stable]
version = "1.2.3"

[[apps.releases.stable.assets]]
name = "photocraft-1.2.3-windows-arm64.msi"
download_url = "https://example.test/arm64.msi"
sha256 = "aaa"

[[apps.releases.stable.assets]]
name = "photocraft-1.2.3-windows-x64.msi"
download_url = "https://example.test/x64.msi"
sha256 = "bbb"
"#;
        let catalog = parse(text).unwrap();
        let app = catalog.app("photocraft").unwrap();
        assert_eq!(app.latest, "1.2.3");
        assert_eq!(app.msi_url.as_deref(), Some("https://example.test/x64.msi"));
        assert_eq!(app.msi_sha256.as_deref(), Some("bbb"));
    }
}
