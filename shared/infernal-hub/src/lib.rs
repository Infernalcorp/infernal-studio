//! Catálogo, descargas, instalación y desinstalación del hub.
//!
//! Las instalaciones son versionadas y transaccionales: se extrae en una
//! carpeta temporal, se valida el entrypoint y solo entonces se publica la
//! versión. Así una descarga corrupta nunca deja una app a medio instalar.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, Ordering};

use infernal_protocol::{AppManifest, Catalog, PlatformAsset, ProtocolError};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;
use zip::ZipArchive;

/// Límites defensivos para evitar ZIP bombs.
const MAX_ENTRIES: usize = 10_000;
const MAX_ENTRY_BYTES: u64 = 1024 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const MAX_CATALOG_BYTES: usize = 4 * 1024 * 1024;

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
    #[error("descarga cancelada")]
    Cancelled,
    #[error("el asset supera el tamaño declarado")]
    TooLarge,
    #[error("el ZIP supera los límites de seguridad")]
    UnsafeArchive,
    #[error("la versión {0} no está instalada")]
    NotInstalled(String),
    #[error("el servidor devolvió 304 sin una petición condicional")]
    NotModified,
}

#[derive(Debug, Clone)]
pub struct InstalledApp {
    pub id: String,
    pub version: Version,
    pub path: PathBuf,
    pub manifest: Option<AppManifest>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallRecord {
    pub schema: u32,
    pub manifest: AppManifest,
    pub platform: String,
    pub installed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveRecord {
    pub schema: u32,
    pub version: String,
}

/// Resultado de una comprobación condicional del catálogo.
#[derive(Debug, Clone)]
pub struct CatalogFetch {
    pub catalog: Catalog,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
}

pub fn load_catalog(path: impl AsRef<Path>) -> Result<Catalog, HubError> {
    let raw = fs::read_to_string(path)?;
    Ok(Catalog::from_json(&raw)?)
}

/// Descarga el catálogo remoto sin caché condicional.
pub fn fetch_catalog(url: &str) -> Result<Catalog, HubError> {
    match fetch_catalog_conditional(url, None, None)? {
        Some(fetch) => Ok(fetch.catalog),
        None => Err(HubError::NotModified),
    }
}

/// Descarga el catálogo remoto con `ETag`/`Last-Modified`.
///
/// Devuelve `Ok(None)` cuando el servidor responde `304 Not Modified`.
pub fn fetch_catalog_conditional(
    url: &str,
    etag: Option<&str>,
    last_modified: Option<&str>,
) -> Result<Option<CatalogFetch>, HubError> {
    let client = reqwest::blocking::Client::builder()
        .user_agent(format!(
            "InfernalStudio/{} (+https://infernal.studio)",
            env!("CARGO_PKG_VERSION")
        ))
        .timeout(std::time::Duration::from_secs(20))
        .build()?;

    let mut request = client.get(url);
    if let Some(etag) = etag {
        request = request.header(reqwest::header::IF_NONE_MATCH, etag);
    }
    if let Some(last_modified) = last_modified {
        request = request.header(reqwest::header::IF_MODIFIED_SINCE, last_modified);
    }

    let mut response = request.send()?;
    if response.status() == reqwest::StatusCode::NOT_MODIFIED {
        return Ok(None);
    }
    response = response.error_for_status()?;

    let etag = response
        .headers()
        .get(reqwest::header::ETAG)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);
    let last_modified = response
        .headers()
        .get(reqwest::header::LAST_MODIFIED)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);

    let mut body = Vec::new();
    response
        .take(MAX_CATALOG_BYTES as u64 + 1)
        .read_to_end(&mut body)?;
    if body.len() > MAX_CATALOG_BYTES {
        return Err(HubError::TooLarge);
    }
    let catalog: Catalog = serde_json::from_slice(&body)?;
    catalog.validate()?;
    Ok(Some(CatalogFetch {
        catalog,
        etag,
        last_modified,
    }))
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
    download_asset_with_progress(asset, dest, None, |_, _| {})
}

/// Descarga con progreso y cancelación cooperativa.
pub fn download_asset_with_progress<F>(
    asset: &PlatformAsset,
    dest: impl AsRef<Path>,
    cancel: Option<&AtomicBool>,
    mut on_progress: F,
) -> Result<(), HubError>
where
    F: FnMut(u64, u64),
{
    let dest = dest.as_ref();
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }

    let client = reqwest::blocking::Client::builder()
        .user_agent(format!(
            "InfernalStudio/{} (+https://infernal.studio)",
            env!("CARGO_PKG_VERSION")
        ))
        .timeout(std::time::Duration::from_secs(600))
        .build()?;
    let mut response = client.get(&asset.url).send()?.error_for_status()?;
    let total = response.content_length().unwrap_or(asset.size);
    let declared = asset.size;

    let mut file = File::create(dest)?;
    let mut downloaded: u64 = 0;
    let mut buffer = [0u8; 64 * 1024];
    let result = (|| -> Result<(), HubError> {
        loop {
            if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
                return Err(HubError::Cancelled);
            }
            let read = response.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            downloaded += read as u64;
            if declared > 0 && downloaded > declared {
                return Err(HubError::TooLarge);
            }
            file.write_all(&buffer[..read])?;
            on_progress(downloaded, total.max(downloaded));
        }
        file.flush()?;
        Ok(())
    })();

    if let Err(error) = result {
        drop(file);
        let _ = fs::remove_file(dest);
        return Err(error);
    }

    if declared > 0 && downloaded != declared {
        drop(file);
        let _ = fs::remove_file(dest);
        return Err(HubError::TooLarge);
    }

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
/// (`.../InfernalStudio/apps` en la distribución final).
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
        fs::write(
            final_dir.join("install.json"),
            serde_json::to_vec_pretty(&record)?,
        )?;
        write_active(&app_root, &version)?;
        Ok(InstalledApp {
            id: manifest.id.clone(),
            version,
            path: final_dir.join(relative),
            manifest: Some(manifest.clone()),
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
        None => app_root.clone(),
    };
    if !target.exists() {
        return Ok(false);
    }
    fs::remove_dir_all(&target)?;
    let active = active_version(root, id).ok().flatten();
    let removed_active = version.is_none()
        || active
            .as_ref()
            .is_some_and(|active| version.is_some_and(|removed| active.to_string() == removed));
    if removed_active {
        let _ = fs::remove_file(app_root.join("active.json"));
    }
    Ok(true)
}

/// Fija la versión activa para rollback o selección manual.
pub fn set_active_version(root: impl AsRef<Path>, id: &str, version: &str) -> Result<(), HubError> {
    validate_id(id)?;
    let parsed = parse_version(version)?;
    let app_root = root.as_ref().join(id);
    let dir = app_root.join(parsed.to_string());
    if !dir.is_dir() {
        return Err(HubError::NotInstalled(version.to_string()));
    }
    write_active(&app_root, &parsed)
}

pub fn active_version(root: impl AsRef<Path>, id: &str) -> Result<Option<Version>, HubError> {
    validate_id(id)?;
    let path = root.as_ref().join(id).join("active.json");
    if !path.is_file() {
        return Ok(None);
    }
    let raw = fs::read(path)?;
    let record: ActiveRecord = serde_json::from_slice(&raw)?;
    Ok(Version::parse(&record.version).ok())
}

/// Versiones instaladas de una app, de mayor a menor.
pub fn installed_versions(root: impl AsRef<Path>, id: &str) -> Result<Vec<Version>, HubError> {
    validate_id(id)?;
    let app_root = root.as_ref().join(id);
    let mut versions = Vec::new();
    if !app_root.is_dir() {
        return Ok(versions);
    }
    for entry in fs::read_dir(app_root)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if let Ok(version) = Version::parse(&name) {
            versions.push(version);
        }
    }
    versions.sort_by(|a, b| b.cmp(a));
    Ok(versions)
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
        let Ok(app_entry) = app_entry else {
            continue;
        };
        let Ok(file_type) = app_entry.file_type() else {
            continue;
        };
        if !file_type.is_dir() {
            continue;
        }
        let id = app_entry.file_name().to_string_lossy().to_string();
        let app_root = app_entry.path();
        let active = active_version(root, &id).ok().flatten();
        let Ok(version_entries) = fs::read_dir(&app_root) else {
            continue;
        };
        let mut versions: Vec<(Version, PathBuf)> = Vec::new();
        for version_entry in version_entries {
            let Ok(version_entry) = version_entry else {
                continue;
            };
            let Ok(file_type) = version_entry.file_type() else {
                continue;
            };
            if !file_type.is_dir() {
                continue;
            }
            let name = version_entry.file_name().to_string_lossy().to_string();
            if let Ok(version) = Version::parse(&name) {
                versions.push((version, version_entry.path()));
            }
        }
        let chosen = active
            .and_then(|active| {
                versions
                    .iter()
                    .find(|(version, _)| *version == active)
                    .cloned()
            })
            .or_else(|| versions.into_iter().max_by(|(a, _), (b, _)| a.cmp(b)));
        if let Some((version, path)) = chosen {
            // Un `install.json` corrupto no debe ocultar el resto de apps.
            let record = read_record(&path).ok().flatten();
            let manifest = record.as_ref().map(|record| record.manifest.clone());
            // El ZIP puede traer el ejecutable dentro de una subcarpeta;
            // resolvemos la ruta real en vez de asumir que está en la raíz.
            let entrypoint = manifest
                .as_ref()
                .and_then(|manifest| locate_entrypoint(&path, &manifest.entrypoint))
                .unwrap_or_else(|| path.join("app.exe"));
            found.push(InstalledApp {
                id,
                version,
                path: entrypoint,
                manifest,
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
    let raw = raw.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&raw);
    Ok(Some(serde_json::from_slice(raw)?))
}

fn write_active(app_root: &Path, version: &Version) -> Result<(), HubError> {
    let record = ActiveRecord {
        schema: 1,
        version: version.to_string(),
    };
    fs::write(
        app_root.join("active.json"),
        serde_json::to_vec_pretty(&record)?,
    )?;
    Ok(())
}

fn extract_zip(zip_path: &Path, dest: &Path) -> Result<(), HubError> {
    let file = File::open(zip_path)?;
    let mut archive = ZipArchive::new(file)?;
    if archive.len() > MAX_ENTRIES {
        return Err(HubError::UnsafeArchive);
    }
    let mut total: u64 = 0;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        if entry.size() > MAX_ENTRY_BYTES {
            return Err(HubError::UnsafeArchive);
        }
        if entry
            .unix_mode()
            .is_some_and(|mode| mode & 0o170000 == 0o120000)
        {
            return Err(HubError::UnsafeArchive);
        }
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
        total = total.saturating_add(entry.size());
        if total > MAX_TOTAL_BYTES {
            return Err(HubError::UnsafeArchive);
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
    fn walk(dir: &Path, wanted: &std::ffi::OsStr, depth: u8) -> Option<PathBuf> {
        if depth > 4 {
            return None;
        }
        for entry in fs::read_dir(dir).ok()? {
            let entry = entry.ok()?;
            let path = entry.path();
            if path.is_dir() {
                if let Some(found) = walk(&path, wanted, depth + 1) {
                    return Some(found);
                }
            } else if path.file_name() == Some(wanted) {
                return Some(path);
            }
        }
        None
    }
    walk(root, wanted, 0)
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

    fn manifest(version: &str) -> AppManifest {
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
            version: version.into(),
            channel: "stable".into(),
            min_launcher: "0.1.0".into(),
            description: "demo".into(),
            subtitle: "demo".into(),
            icon: String::new(),
            repo: "https://github.com/infernal-studio/demo-app".into(),
            logo_ascii: " /\\\n/__\\".into(),
            entrypoint: "demo.exe".into(),
            platforms,
            published_at: String::new(),
            changelog: String::new(),
        }
    }

    fn write_zip(path: &Path) {
        write_zip_with_entry(path, "demo.exe");
    }

    fn write_zip_with_entry(path: &Path, entry: &str) {
        let file = File::create(path).unwrap();
        let mut zip = ZipWriter::new(file);
        let options = SimpleFileOptions::default();
        zip.start_file(entry, options).unwrap();
        zip.write_all(b"fake exe").unwrap();
        zip.finish().unwrap();
    }

    #[test]
    fn compares_versions() {
        assert!(update_available("0.1.0", "0.2.0").unwrap());
        assert!(!update_available("0.2.0", "0.2.0").unwrap());
    }

    #[test]
    fn reads_record_with_bom() {
        let root = std::env::temp_dir().join(format!("infernal-hub-bom-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let record = InstallRecord {
            schema: 1,
            manifest: manifest("0.1.0"),
            platform: "windows-x86_64".to_string(),
            installed_at: "0".to_string(),
        };
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend(serde_json::to_vec(&record).unwrap());
        fs::write(root.join("install.json"), bytes).unwrap();
        let parsed = read_record(&root).unwrap().unwrap();
        assert_eq!(parsed.manifest.id, "demo-app");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn installs_and_uninstalls_zip() {
        let root = std::env::temp_dir().join(format!("infernal-hub-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let zip_path = root.join("demo.zip");
        write_zip(&zip_path);
        let manifest = manifest("0.1.0");
        let installed = install_from_zip(&zip_path, root.join("apps"), &manifest).unwrap();
        assert!(installed.path.is_file());
        assert!(installed.manifest.is_some());
        let scanned = scan_installed(root.join("apps")).unwrap();
        assert_eq!(scanned.len(), 1);
        assert_eq!(scanned[0].id, "demo-app");
        assert!(uninstall(root.join("apps"), "demo-app", None).unwrap());
        assert!(scan_installed(root.join("apps")).unwrap().is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn scan_resolves_nested_entrypoint() {
        let root = std::env::temp_dir().join(format!("infernal-hub-nested-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let zip_path = root.join("demo.zip");
        write_zip_with_entry(&zip_path, "bin/demo.exe");
        let apps = root.join("apps");
        install_from_zip(&zip_path, &apps, &manifest("0.1.0")).unwrap();
        let scanned = scan_installed(&apps).unwrap();
        assert_eq!(scanned.len(), 1);
        assert!(scanned[0].path.is_file());
        assert!(scanned[0]
            .path
            .to_string_lossy()
            .replace('\\', "/")
            .ends_with("bin/demo.exe"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn active_version_controls_scan() {
        let root = std::env::temp_dir().join(format!("infernal-hub-active-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let zip_path = root.join("demo.zip");
        write_zip(&zip_path);
        let apps = root.join("apps");
        install_from_zip(&zip_path, &apps, &manifest("0.1.0")).unwrap();
        install_from_zip(&zip_path, &apps, &manifest("0.2.0")).unwrap();
        assert_eq!(
            scan_installed(&apps).unwrap()[0].version,
            Version::parse("0.2.0").unwrap()
        );
        set_active_version(&apps, "demo-app", "0.1.0").unwrap();
        assert_eq!(
            scan_installed(&apps).unwrap()[0].version,
            Version::parse("0.1.0").unwrap()
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_bad_ids() {
        assert!(validate_id("../evil").is_err());
        assert!(validate_id("demo-app").is_ok());
    }
}
