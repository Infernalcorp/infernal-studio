//! Catálogo oficial de ArtCraft (solo lectura).
//!
//! ArtCraft publica `https://getartcraft.com/launcher-catalog.toml`, el mismo
//! catálogo firmado que usa su launcher. Lo usamos únicamente como fuente de
//! versiones: si una app añadida a mano coincide, mostramos su aviso de versión
//! nueva. No descargamos ni instalamos nada de ArtCraft.

#![cfg(target_os = "windows")]

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use serde::Deserialize;
use tauri::{AppHandle, Manager};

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
}

impl Catalog {
    pub fn app(&self, id: &str) -> Option<&CatalogApp> {
        self.apps.iter().find(|app| app.id == id)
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
}

fn parse(text: &str) -> Result<Catalog, String> {
    let file: CatalogFile = toml::from_str(text).map_err(|error| error.to_string())?;
    let mut apps = Vec::new();
    for app in file.apps {
        let Some(release) = app.releases.stable else {
            continue;
        };
        let binary = app.binary.unwrap_or_else(|| app.id.clone());
        apps.push(CatalogApp {
            id: app.id,
            name: app.name,
            binary,
            latest: release.version,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_catalog_versions() {
        let text = r#"
generated_at = "2026-12-04T00:00:00Z"

[[apps]]
id = "photocraft"
name = "PhotoCraft"
binary = "photocraft"

[apps.releases.stable]
version = "1.2.3"
"#;
        let catalog = parse(text).unwrap();
        let app = catalog.app("photocraft").unwrap();
        assert_eq!(app.latest, "1.2.3");
        assert_eq!(app.binary, "photocraft");
    }
}
