//! Catálogo, descargas, instalación y desinstalación del hub.
//!
//! Las instalaciones son versionadas y transaccionales: se extrae en una
//! carpeta temporal, se valida el entrypoint y solo entonces se publica la
//! versión. Así una descarga corrupta nunca deja una app a medio instalar.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command};

use infernal_protocol::{AppManifest, Catalog, PlatformAsset, ProtocolError};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;
use zip::ZipArchive;

#[derive(Debug, Error)]
pub enum HubError {
    #[error("no se pudo leer/escribir: {0}")]
    Io(#[from] std::io::Error),
    #[error("catálogo inválido: {0}")]
    Protocol(#[from] ProtocolError),
    #[error("versión inválida: {0}")]
    Version(String),
    #[error("error de red: {0}")]
    Network(#[from] reqwest::Error),
    #[error("zip inválido: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("json inválido: {0}")]
    Json(#[from] serde_json::Error),
    #[error("sha256 no coincide para {0}")]
    ShaMismatch(String),
    #[error("la plataforma {0} no está publicada")]
    Platform(String),
    #[error("falta el entrypoint {0}")]
    MissingEntrypoint(String),
    #[error("la versión {0} ya está instalada")]
    AlreadyInstalled(String),
    #[error("id inválido: {0}")]
    InvalidId(String),
}

#[derive(Debug, Clone)]
pub struct InstalledApp {
    pub id: String,
    pub version: Version,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallRecord {
    pub schema: u32,
    pub manifest: AppManifest,
    pub platform: String,
    pub installed_at: String,
}

pub fn load_catalog(path: impl AsRef<Path>) -> Result<Catalog, HubError> {
    let raw = fs::read_to_string(path)?;
    Ok(Catalog::from_json(&raw)?)
}

/// Descarga el catálogo remoto. El launcher usa esta función al arrancar y
/// cuando el usuario pulsa actualizar.
pub fn fetch_catalog(url: &str) -> Result<Catalog, HubError> {
    let client = reqwest::blocking::Client::builder()
        .user_agent("InfernalStudio/0.1 (+https://infernal.studio)")
        .timeout(std::time::Duration::from_secs(20))
        .build()?;
    let body = client.get(url).send()?.error_for_status()?.text()?;
    Ok(Catalog::from_json(&body)?)
}

pub fn parse_version(raw: &str) -> Result<Version, HubError> {
    Version::parse(raw).map_err(|_| HubError::Version(raw.to_string()))
}

pub fn update_available(installed: &str, remote: &str) -> Result<bool, HubError> {
    Ok(parse_version(remote)? > parse_version(installed)?)
}

pub fn current_platform() -> &'static str {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        "windows-x86_64"
    }
    #[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
    {
        "unsupported"
    }
}

/// Descarga un asset y verifica su checksum antes de devolverlo.
pub fn download_asset(asset: &PlatformAsset, dest: impl AsRef<Path>) -> Result<(), HubError> {
    let dest = dest.as_ref();
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut response = reqwest::blocking::get(&asset.url)?.error_for_status()?;
    let mut file = File::create(dest)?;
    std::io::copy(&mut response, &mut file)?;
    file.flush()?;
    let actual = sha256_file(dest)?;
    if !actual.eq_ignore_ascii_case(&asset.sha256) {
        let _ = fs::remove_file(dest);
        return Err(HubError::ShaMismatch(asset.url.clone()));
    }
    Ok(())
}

pub fn sha256_file(path: impl AsRef<Path>) -> Result<String, HubError> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Instala un ZIP ya descargado. `root` es el directorio de apps instaladas
/// (`.../InfernalStudio/data/apps` en la distribución final).
pub fn install_from_zip(
    zip_path: impl AsRef<Path>,
    root: impl AsRef<Path>,
    manifest: &AppManifest,
) -> Result<InstalledApp, HubError> {
    manifest.validate()?;
    validate_id(&manifest.id)?;
    let root = root.as_ref();
    let version = manifest.version()?;
    let platform = current_platform();
    if !manifest.platforms.contains_key(platform) {
        return Err(HubError::Platform(platform.to_string()));
    }

    let app_root = root.join(&manifest.id);
    let staging = app_root.join(format!(".staging-{}-{}", version, std::process::id()));
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging)?;

    let result = extract_zip(zip_path.as_ref(), &staging).and_then(|_| {
        let entry = locate_entrypoint(&staging, &manifest.entrypoint)
            .ok_or_else(|| HubError::MissingEntrypoint(manifest.entrypoint.clone()))?;
        // Normaliza el entrypoint al layout esperado si vino dentro de una
        // carpeta raíz en el ZIP.
        let relative = entry
            .strip_prefix(&staging)
            .map_err(|_| HubError::MissingEntrypoint(manifest.entrypoint.clone()))?
            .to_path_buf();
        let final_dir = app_root.join(version.to_string());
        if final_dir.exists() {
            return Err(HubError::AlreadyInstalled(version.to_string()));
        }
        fs::create_dir_all(&app_root)?;
        fs::rename(&staging, &final_dir)?;
        let record = InstallRecord {
            schema: 1,
            manifest: manifest.clone(),
            platform: platform.to_string(),
            installed_at: unix_timestamp(),
        };
        let record_path = final_dir.join("install.json");
        fs::write(record_path, serde_json::to_vec_pretty(&record)?)?;
        Ok(InstalledApp {
            id: manifest.id.clone(),
            version,
            path: final_dir.join(relative),
        })
    });

    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}

/// Descarga e instala en un solo paso.
pub fn install_remote(
    root: impl AsRef<Path>,
    manifest: &AppManifest,
    temp_zip: impl AsRef<Path>,
) -> Result<InstalledApp, HubError> {
    manifest.validate()?;
    let platform = current_platform();
    let asset = manifest
        .platforms
        .get(platform)
        .ok_or_else(|| HubError::Platform(platform.to_string()))?;
    download_asset(asset, temp_zip.as_ref())?;
    install_from_zip(temp_zip.as_ref(), root, manifest)
}

pub fn uninstall(
    root: impl AsRef<Path>,
    id: &str,
    version: Option<&str>,
) -> Result<bool, HubError> {
    validate_id(id)?;
    let app_root = root.as_ref().join(id);
    let target = match version {
        Some(version) => app_root.join(version),
        None => app_root,
    };
    if !target.exists() {
        return Ok(false);
    }
    fs::remove_dir_all(target)?;
    Ok(true)
}

pub fn launch(app: &InstalledApp) -> Result<Child, HubError> {
    let working_dir = app.path.parent().unwrap_or(Path::new("."));
    Ok(Command::new(&app.path).current_dir(working_dir).spawn()?)
}

pub fn scan_installed(root: impl AsRef<Path>) -> Result<Vec<InstalledApp>, HubError> {
    let root = root.as_ref();
    if !root.is_dir() {
        return Ok(Vec::new());
    }
    let mut found = Vec::new();
    for app_entry in fs::read_dir(root)? {
        let app_entry = app_entry?;
        if !app_entry.file_type()?.is_dir() {
            continue;
        }
        let id = app_entry.file_name().to_string_lossy().to_string();
        let mut best: Option<(Version, PathBuf)> = None;
        for version_entry in fs::read_dir(app_entry.path())? {
            let version_entry = version_entry?;
            if !version_entry.file_type()?.is_dir() {
                continue;
            }
            let name = version_entry.file_name().to_string_lossy().to_string();
            let Ok(version) = Version::parse(&name) else {
                continue;
            };
            if best.as_ref().map(|(v, _)| version > *v).unwrap_or(true) {
                best = Some((version, version_entry.path()));
            }
        }
        if let Some((version, path)) = best {
            let record = read_record(&path)?;
            let entrypoint = record
                .map(|r| path.join(r.manifest.entrypoint))
                .unwrap_or_else(|| path.join("app.exe"));
            found.push(InstalledApp {
                id,
                version,
                path: entrypoint,
            });
        }
    }
    found.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(found)
}

pub fn read_record(dir: impl AsRef<Path>) -> Result<Option<InstallRecord>, HubError> {
    let path = dir.as_ref().join("install.json");
    if !path.is_file() {
        return Ok(None);
    }
    let raw = fs::read(path)?;
    Ok(Some(serde_json::from_slice(&raw)?))
}

fn extract_zip(zip_path: &Path, dest: &Path) -> Result<(), HubError> {
    let file = File::open(zip_path)?;
    let mut archive = ZipArchive::new(file)?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let Some(relative) = entry.enclosed_name() else {
            continue;
        };
        if relative.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        }) {
            continue;
        }
        let out_path = dest.join(&relative);
        if entry.is_dir() {
            fs::create_dir_all(&out_path)?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = File::create(&out_path)?;
        std::io::copy(&mut entry, &mut out)?;
    }
    Ok(())
}

fn locate_entrypoint(root: &Path, entrypoint: &str) -> Option<PathBuf> {
    let direct = root.join(entrypoint);
    if direct.is_file() {
        return Some(direct);
    }
    let wanted = Path::new(entrypoint).file_name()?;
    let mut stack = vec![root.to_path_buf()];
    let mut depth = 0;
    while let Some(dir) = stack.pop() {
        if depth > 4 {
            break;
        }
        for entry in fs::read_dir(dir).ok()? {
            let entry = entry.ok()?;
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.file_name() == Some(wanted) {
                return Some(path);
            }
        }
        depth += 1;
    }
    None
}

fn validate_id(id: &str) -> Result<(), HubError> {
    if id.is_empty()
        || id.len() > 64
        || !id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(HubError::InvalidId(id.to_string()));
    }
    Ok(())
}

fn unix_timestamp() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{seconds}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use infernal_protocol::{PlatformAsset, APP_SCHEMA};
    use std::collections::BTreeMap;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    fn manifest() -> AppManifest {
        let mut platforms = BTreeMap::new();
        platforms.insert(
            "windows-x86_64".to_string(),
            PlatformAsset {
                url: "https://example.com/app.zip".into(),
                sha256: "a".repeat(64),
                size: 1,
            },
        );
        AppManifest {
            schema: APP_SCHEMA,
            id: "demo-app".into(),
            name: "Demo App".into(),
            version: "0.1.0".into(),
            channel: "stable".into(),
            min_launcher: "0.1.0".into(),
            description: "demo".into(),
            subtitle: "demo".into(),
            repo: "https://github.com/infernal-studio/demo-app".into(),
            logo_ascii: " /\\\n/__\\".into(),
            entrypoint: "demo.exe".into(),
            platforms,
            published_at: String::new(),
            changelog: String::new(),
        }
    }

    #[test]
    fn compares_versions() {
        assert!(update_available("0.1.0", "0.2.0").unwrap());
        assert!(!update_available("0.2.0", "0.2.0").unwrap());
    }

    #[test]
    fn installs_and_uninstalls_zip() {
        let root = std::env::temp_dir().join(format!("infernal-hub-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let zip_path = root.join("demo.zip");
        {
            let file = File::create(&zip_path).unwrap();
            let mut zip = ZipWriter::new(file);
            let options = SimpleFileOptions::default();
            zip.start_file("demo.exe", options).unwrap();
            zip.write_all(b"fake exe").unwrap();
            zip.finish().unwrap();
        }
        let manifest = manifest();
        let installed = install_from_zip(&zip_path, root.join("apps"), &manifest).unwrap();
        assert!(installed.path.is_file());
        let scanned = scan_installed(root.join("apps")).unwrap();
        assert_eq!(scanned.len(), 1);
        assert_eq!(scanned[0].id, "demo-app");
        assert!(uninstall(root.join("apps"), "demo-app", None).unwrap());
        assert!(scan_installed(root.join("apps")).unwrap().is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_bad_ids() {
        assert!(validate_id("../evil").is_err());
        assert!(validate_id("ascii-video").is_ok());
    }
}
