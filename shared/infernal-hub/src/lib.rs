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

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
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
/// Una firma Ed25519 en hexadecimal ocupa 128 caracteres; el límite deja aire
/// para un archivo con salto de línea o metadatos.
const MAX_SIGNATURE_BYTES: usize = 1024;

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
    #[error("clave pública inválida: {0}")]
    InvalidPublicKey(String),
    #[error("clave privada inválida: {0}")]
    InvalidSecretKey(String),
    #[error("la firma del catálogo no es válida")]
    InvalidSignature,
    #[error("el catálogo no tiene firma")]
    MissingSignature,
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

/// Punto de restauración guardado al cambiar de versión activa.
///
/// Permite deshacer un rollback aunque el launcher se cierre: `from` es la
/// versión que estaba activa y `to` la que se activó.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestorePoint {
    pub schema: u32,
    pub from: String,
    pub to: String,
    pub at: String,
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
    let Some(fetch) = fetch_catalog_bytes(url, etag, last_modified)? else {
        return Ok(None);
    };
    let catalog: Catalog = serde_json::from_slice(&fetch.body)?;
    catalog.validate()?;
    Ok(Some(CatalogFetch {
        catalog,
        etag: fetch.etag,
        last_modified: fetch.last_modified,
    }))
}

/// Descarga el catálogo y verifica su firma Ed25519 **antes** de parsearlo.
///
/// La firma se lee de `signature_url` (hexadecimal) y debe corresponder a
/// `public_key_hex`. Un catálogo sin firma o con firma inválida nunca se usa.
pub fn fetch_catalog_signed(
    url: &str,
    signature_url: &str,
    public_key_hex: &str,
    etag: Option<&str>,
    last_modified: Option<&str>,
) -> Result<Option<CatalogFetch>, HubError> {
    let Some(fetch) = fetch_catalog_bytes(url, etag, last_modified)? else {
        return Ok(None);
    };
    let signature = fetch_text(signature_url, MAX_SIGNATURE_BYTES)?;
    verify_catalog_signature(&fetch.body, &signature, public_key_hex)?;
    let catalog: Catalog = serde_json::from_slice(&fetch.body)?;
    catalog.validate()?;
    Ok(Some(CatalogFetch {
        catalog,
        etag: fetch.etag,
        last_modified: fetch.last_modified,
    }))
}

struct CatalogBytes {
    body: Vec<u8>,
    etag: Option<String>,
    last_modified: Option<String>,
}

fn fetch_catalog_bytes(
    url: &str,
    etag: Option<&str>,
    last_modified: Option<&str>,
) -> Result<Option<CatalogBytes>, HubError> {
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
    Ok(Some(CatalogBytes {
        body,
        etag,
        last_modified,
    }))
}

/// Lee un recurso de texto pequeño (la firma), con límite de tamaño.
fn fetch_text(url: &str, max_bytes: usize) -> Result<String, HubError> {
    let client = reqwest::blocking::Client::builder()
        .user_agent(format!(
            "InfernalStudio/{} (+https://infernal.studio)",
            env!("CARGO_PKG_VERSION")
        ))
        .timeout(std::time::Duration::from_secs(20))
        .build()?;
    let response = client.get(url).send()?.error_for_status()?;
    let mut body = Vec::new();
    response.take(max_bytes as u64 + 1).read_to_end(&mut body)?;
    if body.len() > max_bytes {
        return Err(HubError::TooLarge);
    }
    String::from_utf8(body).map_err(|_| HubError::InvalidSignature)
}

fn decode_hex_32(value: &str) -> Option<[u8; 32]> {
    let value = value.trim();
    if value.len() != 64 {
        return None;
    }
    let bytes = hex::decode(value).ok()?;
    bytes.try_into().ok()
}

/// Bytes canónicos del catálogo para firmar y verificar: sin BOM y con saltos
/// de línea LF. La misma firma vale en un checkout Windows (CRLF) y en Linux,
/// y Ed25519 es determinista, así que las firmas ya publicadas siguen siendo
/// válidas.
fn canonical_catalog_bytes(raw: &[u8]) -> Vec<u8> {
    let raw = raw.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(raw);
    let mut out = Vec::with_capacity(raw.len());
    let mut index = 0;
    while index < raw.len() {
        if raw[index] == b'\r' && raw.get(index + 1) == Some(&b'\n') {
            index += 1;
            continue;
        }
        out.push(raw[index]);
        index += 1;
    }
    out
}

/// Firma `catalog` con la clave privada Ed25519 en hexadecimal y devuelve la
/// firma también en hexadecimal.
pub fn sign_catalog(catalog: &[u8], secret_key_hex: &str) -> Result<String, HubError> {
    let bytes = decode_hex_32(secret_key_hex)
        .ok_or_else(|| HubError::InvalidSecretKey("se esperaban 32 bytes en hex".into()))?;
    let signing = SigningKey::from_bytes(&bytes);
    let signature = signing.sign(&canonical_catalog_bytes(catalog));
    Ok(hex::encode(signature.to_bytes()))
}

/// Verifica la firma Ed25519 del catálogo antes de usarlo.
pub fn verify_catalog_signature(
    catalog: &[u8],
    signature_hex: &str,
    public_key_hex: &str,
) -> Result<(), HubError> {
    if signature_hex.trim().is_empty() {
        return Err(HubError::MissingSignature);
    }
    let key = decode_hex_32(public_key_hex)
        .ok_or_else(|| HubError::InvalidPublicKey("se esperaban 32 bytes en hex".into()))?;
    let verifying = VerifyingKey::from_bytes(&key)
        .map_err(|error| HubError::InvalidPublicKey(error.to_string()))?;
    let signature_bytes =
        hex::decode(signature_hex.trim()).map_err(|_| HubError::InvalidSignature)?;
    let signature =
        Signature::from_slice(&signature_bytes).map_err(|_| HubError::InvalidSignature)?;
    verifying
        .verify(&canonical_catalog_bytes(catalog), &signature)
        .map_err(|_| HubError::InvalidSignature)
}

/// Clave pública Ed25519 del catálogo en hexadecimal, a partir de una clave
/// privada. Útil para publicar la clave cuando se genera un par nuevo.
pub fn public_key_from_secret(secret_key_hex: &str) -> Result<String, HubError> {
    let bytes = decode_hex_32(secret_key_hex)
        .ok_or_else(|| HubError::InvalidSecretKey("se esperaban 32 bytes en hex".into()))?;
    let signing = SigningKey::from_bytes(&bytes);
    Ok(hex::encode(signing.verifying_key().to_bytes()))
}

/// Lee una versión de un tag, de un ejecutable o de un instalador.
///
/// Acepta `v1.2.3`, `1.2.3-rc.1`, `1.2.3~rc.1-1` (Debian), `1.2`, la versión de
/// archivo de Windows `1.2.3.4` (el cuarto número pasa a metadatos) y texto que
/// contenga una versión (`App 1.2.3 (x64)`).
pub fn parse_version(raw: &str) -> Result<Version, HubError> {
    let text = raw.trim();
    let text = text
        .strip_prefix("infernal-v")
        .or_else(|| text.strip_prefix("launcher-v"))
        .unwrap_or(text);
    let text = text.strip_prefix(['v', 'V']).unwrap_or(text);
    if text.is_empty() || text.len() > 64 {
        return Err(HubError::Version(raw.to_string()));
    }

    // Debian/RPM: `1.2.3~rc.1-1` → pre-release `rc.1`, sin la revisión `-1`.
    let debian = text.contains('~');
    let text = if debian {
        let without_revision = match text.rsplit_once('-') {
            Some((left, right)) if right.starts_with(|c: char| c.is_ascii_digit()) => left,
            _ => text,
        };
        without_revision.replace('~', "-")
    } else {
        // Una revisión numérica (`2.2.0-1`) no es un pre-release.
        match text.rsplit_once('-') {
            Some((left, right))
                if !left.contains('-')
                    && !right.is_empty()
                    && right.chars().all(|c| c.is_ascii_digit()) =>
            {
                left.to_string()
            }
            _ => text.to_string(),
        }
    };

    if let Ok(version) = Version::parse(&text) {
        return Ok(version);
    }

    // `1.2` → `1.2.0` y `1.2.3.4` → `1.2.3+4`.
    let (core, rest) = match text.find(['-', '+']) {
        Some(index) => text.split_at(index),
        None => (text.as_str(), ""),
    };
    let parts = core.split('.').collect::<Vec<_>>();
    if (parts.len() == 2 || parts.len() == 4)
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
    {
        let base = if parts.len() == 2 {
            format!("{}.{}.0", parts[0], parts[1])
        } else {
            format!("{}.{}.{}+{}", parts[0], parts[1], parts[2], parts[3])
        };
        if let Ok(version) = Version::parse(&format!("{base}{rest}")) {
            return Ok(version);
        }
    }

    // Texto alrededor de la versión: el primer `X.Y.Z`.
    first_xyz(&text).ok_or_else(|| HubError::Version(raw.to_string()))
}

/// El primer `mayor.menor.parche` dentro de un texto.
fn first_xyz(text: &str) -> Option<Version> {
    let bytes = text.as_bytes();
    for start in 0..bytes.len() {
        if !bytes[start].is_ascii_digit() || (start > 0 && bytes[start - 1].is_ascii_digit()) {
            continue;
        }
        let Some((major, i)) = digits(text, start) else {
            continue;
        };
        if bytes.get(i) != Some(&b'.') {
            continue;
        }
        let Some((minor, j)) = digits(text, i + 1) else {
            continue;
        };
        if bytes.get(j) != Some(&b'.') {
            continue;
        }
        let Some((patch, _)) = digits(text, j + 1) else {
            continue;
        };
        return Some(Version::new(major, minor, patch));
    }
    None
}

fn digits(text: &str, from: usize) -> Option<(u64, usize)> {
    let bytes = text.as_bytes();
    let mut end = from;
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
    }
    if end == from {
        return None;
    }
    text.get(from..end)?.parse().ok().map(|value| (value, end))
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
    install_zip(zip_path.as_ref(), root.as_ref(), manifest, false)
}

/// Repara/reinstala una versión ya instalada (por ejemplo si se republicó el
/// mismo número de versión con otro build). La copia anterior se conserva
/// hasta que la nueva queda escrita; si algo falla, se restaura.
pub fn repair_from_zip(
    zip_path: impl AsRef<Path>,
    root: impl AsRef<Path>,
    manifest: &AppManifest,
) -> Result<InstalledApp, HubError> {
    install_zip(zip_path.as_ref(), root.as_ref(), manifest, true)
}

fn install_zip(
    zip_path: &Path,
    root: &Path,
    manifest: &AppManifest,
    replace: bool,
) -> Result<InstalledApp, HubError> {
    manifest.validate()?;
    validate_id(&manifest.id)?;
    let version = manifest.version()?;
    let platform = current_platform();
    if !manifest.platforms.contains_key(platform) {
        return Err(HubError::Platform(platform.to_string()));
    }

    let app_root = root.join(&manifest.id);
    let staging = app_root.join(format!(".staging-{}-{}", version, std::process::id()));
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging)?;

    let result = extract_zip(zip_path, &staging).and_then(|_| {
        let entry = locate_entrypoint(&staging, &manifest.entrypoint)
            .ok_or_else(|| HubError::MissingEntrypoint(manifest.entrypoint.clone()))?;
        let relative = entry
            .strip_prefix(&staging)
            .map_err(|_| HubError::MissingEntrypoint(manifest.entrypoint.clone()))?
            .to_path_buf();
        let final_dir = app_root.join(version.to_string());
        if final_dir.exists() && !replace {
            return Err(HubError::AlreadyInstalled(version.to_string()));
        }
        fs::create_dir_all(&app_root)?;
        let backup = if final_dir.exists() {
            let backup = app_root.join(format!(".backup-{}-{}", version, std::process::id()));
            let _ = fs::remove_dir_all(&backup);
            fs::rename(&final_dir, &backup)?;
            Some(backup)
        } else {
            None
        };
        if let Err(error) = fs::rename(&staging, &final_dir) {
            if let Some(backup) = &backup {
                let _ = fs::rename(backup, &final_dir);
            }
            return Err(error.into());
        }
        let written = (|| -> Result<(), HubError> {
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
            Ok(())
        })();
        if let Err(error) = written {
            let _ = fs::remove_dir_all(&final_dir);
            if let Some(backup) = &backup {
                let _ = fs::rename(backup, &final_dir);
            }
            return Err(error);
        }
        if let Some(backup) = backup {
            let _ = fs::remove_dir_all(backup);
        }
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
    let previous = active_version(root.as_ref(), id).ok().flatten();
    if let Some(previous) = &previous {
        if previous != &parsed {
            // Se guarda antes de activar: si el proceso muere entre medias, el
            // punto de restauración sigue apuntando a la versión anterior.
            let point = RestorePoint {
                schema: 1,
                from: previous.to_string(),
                to: parsed.to_string(),
                at: unix_timestamp(),
            };
            fs::write(
                app_root.join("rollback.json"),
                serde_json::to_vec_pretty(&point)?,
            )?;
        }
    }
    write_active(&app_root, &parsed)
}

/// Último punto de restauración, si la versión de origen sigue instalada.
pub fn restore_point(root: impl AsRef<Path>, id: &str) -> Result<Option<RestorePoint>, HubError> {
    let app_root = root.as_ref().join(id);
    Ok(restore_point_record(root, id)?.filter(|point| app_root.join(&point.from).is_dir()))
}

/// Registro de rollback tal cual, aunque la versión de origen ya se haya limpiado.
pub fn restore_point_record(
    root: impl AsRef<Path>,
    id: &str,
) -> Result<Option<RestorePoint>, HubError> {
    validate_id(id)?;
    let path = root.as_ref().join(id).join("rollback.json");
    if !path.is_file() {
        return Ok(None);
    }
    let raw = fs::read(path)?;
    Ok(Some(serde_json::from_slice(&raw)?))
}

/// La versión activa se eligió a mano con un rollback: las actualizaciones
/// automáticas deben respetarla hasta que el usuario decida actualizar.
pub fn is_pinned(root: impl AsRef<Path>, id: &str) -> Result<bool, HubError> {
    let Some(point) = restore_point_record(root.as_ref(), id)? else {
        return Ok(false);
    };
    let active = active_version(root.as_ref(), id)?;
    Ok(active.map(|version| version.to_string()) == Some(point.to))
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
    fn repairs_same_version_with_a_new_build() {
        let root = std::env::temp_dir().join(format!("infernal-hub-repair-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let zip_path = root.join("demo.zip");
        write_zip(&zip_path);
        let apps = root.join("apps");
        let manifest = manifest("0.1.0");
        install_from_zip(&zip_path, &apps, &manifest).unwrap();
        assert!(matches!(
            install_from_zip(&zip_path, &apps, &manifest),
            Err(HubError::AlreadyInstalled(_))
        ));

        let rebuilt = root.join("rebuilt.zip");
        let file = File::create(&rebuilt).unwrap();
        let mut zip = ZipWriter::new(file);
        zip.start_file("demo.exe", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"build nuevo").unwrap();
        zip.finish().unwrap();
        let repaired = repair_from_zip(&rebuilt, &apps, &manifest).unwrap();
        assert_eq!(fs::read(&repaired.path).unwrap(), b"build nuevo");
        assert_eq!(scan_installed(&apps).unwrap().len(), 1);
        let leftovers = fs::read_dir(apps.join("demo-app"))
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_name().to_string_lossy().starts_with('.'))
            .count();
        assert_eq!(leftovers, 0);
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
    fn switching_versions_writes_restore_point() {
        let root =
            std::env::temp_dir().join(format!("infernal-hub-restore-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let zip_path = root.join("demo.zip");
        write_zip(&zip_path);
        let apps = root.join("apps");
        install_from_zip(&zip_path, &apps, &manifest("0.1.0")).unwrap();
        install_from_zip(&zip_path, &apps, &manifest("0.2.0")).unwrap();
        assert!(restore_point(&apps, "demo-app").unwrap().is_none());

        set_active_version(&apps, "demo-app", "0.1.0").unwrap();
        let point = restore_point(&apps, "demo-app").unwrap().unwrap();
        assert_eq!(point.from, "0.2.0");
        assert_eq!(point.to, "0.1.0");
        // La versión elegida a mano queda fijada frente a auto-actualizaciones.
        assert!(is_pinned(&apps, "demo-app").unwrap());

        // Una instalación posterior (actualización manual) quita la fijación.
        install_from_zip(&zip_path, &apps, &manifest("0.3.0")).unwrap();
        assert!(!is_pinned(&apps, "demo-app").unwrap());

        // Sin la versión de origen el punto deja de ser útil.
        uninstall(&apps, "demo-app", Some("0.2.0")).unwrap();
        assert!(restore_point(&apps, "demo-app").unwrap().is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_bad_ids() {
        assert!(validate_id("../evil").is_err());
        assert!(validate_id("demo-app").is_ok());
    }

    #[test]
    fn reads_versions_from_tags_executables_and_installers() {
        let v = |raw: &str| {
            parse_version(raw)
                .map(|version| version.to_string())
                .unwrap_or_default()
        };
        assert_eq!(v("v1.2.3"), "1.2.3");
        assert_eq!(v("launcher-v0.9.1"), "0.9.1");
        assert_eq!(v("1.2.3-rc.1"), "1.2.3-rc.1");
        assert_eq!(v("1.2.3~rc.1-1"), "1.2.3-rc.1");
        assert_eq!(v("2.2.0-1"), "2.2.0");
        assert_eq!(v("1.2"), "1.2.0");
        assert_eq!(v("1.2.3.4"), "1.2.3+4");
        assert_eq!(v("ASCII Studio 4.1.1 (x64)"), "4.1.1");
        assert!(parse_version("sin-version").is_err());
        assert!(parse_version("").is_err());
    }

    #[test]
    fn rejects_zip_slip_symlinks_and_duplicates() {
        let root =
            std::env::temp_dir().join(format!("infernal-hub-hostile-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();

        // Zip-slip: la entrada intenta escribir fuera del destino.
        let slip = root.join("slip.zip");
        let file = File::create(&slip).unwrap();
        let mut zip = ZipWriter::new(file);
        let options = SimpleFileOptions::default();
        zip.start_file("../evil.exe", options).unwrap();
        zip.write_all(b"malware").unwrap();
        zip.finish().unwrap();
        let dest = root.join("out-slip");
        fs::create_dir_all(&dest).unwrap();
        extract_zip(&slip, &dest).unwrap();
        assert!(!root.join("evil.exe").exists());
        assert!(!dest.join("evil.exe").exists());

        // Symlink: aunque apunte dentro, se rechaza el archivo completo.
        let link_zip = root.join("link.zip");
        let file = File::create(&link_zip).unwrap();
        let mut zip = ZipWriter::new(file);
        zip.add_symlink("demo.exe", "target", SimpleFileOptions::default())
            .unwrap();
        zip.finish().unwrap();
        let dest = root.join("out-link");
        fs::create_dir_all(&dest).unwrap();
        assert!(matches!(
            extract_zip(&link_zip, &dest),
            Err(HubError::UnsafeArchive)
        ));

        // Entradas duplicadas: el propio escritor de ZIP las rechaza, así que
        // un archivo con dos entradas iguales no se puede generar por esta vía.
        let dup = root.join("dup.zip");
        let file = File::create(&dup).unwrap();
        let mut zip = ZipWriter::new(file);
        zip.start_file("demo.exe", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"primero").unwrap();
        assert!(zip
            .start_file("demo.exe", SimpleFileOptions::default())
            .is_err());
        zip.finish().unwrap();

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn catalog_signature_roundtrip() {
        let secret = "11".repeat(32);
        let public = public_key_from_secret(&secret).unwrap();
        let body = br#"{"schema":1,"generated_at":"","apps":[]}"#;
        let signature = sign_catalog(body, &secret).unwrap();
        verify_catalog_signature(body, &signature, &public).unwrap();

        // La firma es estable entre LF y CRLF (checkout Windows vs Linux).
        let lf = b"line one\nline two\n";
        let crlf = b"line one\r\nline two\r\n";
        let lf_signature = sign_catalog(lf, &secret).unwrap();
        verify_catalog_signature(crlf, &lf_signature, &public).unwrap();
        assert_eq!(sign_catalog(crlf, &secret).unwrap(), lf_signature);
        verify_catalog_signature(b"line one\r\nline two changed\r\n", &lf_signature, &public)
            .unwrap_err();
    }

    #[test]
    fn catalog_signature_rejects_tampering_and_wrong_keys() {
        let secret = "11".repeat(32);
        let public = public_key_from_secret(&secret).unwrap();
        let body = b"catalog original";
        let signature = sign_catalog(body, &secret).unwrap();

        assert!(matches!(
            verify_catalog_signature(b"catalog alterado", &signature, &public),
            Err(HubError::InvalidSignature)
        ));
        let other = public_key_from_secret(&"22".repeat(32)).unwrap();
        assert!(matches!(
            verify_catalog_signature(body, &signature, &other),
            Err(HubError::InvalidSignature)
        ));
        assert!(matches!(
            verify_catalog_signature(body, "", &public),
            Err(HubError::MissingSignature)
        ));
        assert!(matches!(
            verify_catalog_signature(body, &signature, "no-es-hex"),
            Err(HubError::InvalidPublicKey(_))
        ));
    }
}
