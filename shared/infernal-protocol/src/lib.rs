//! Contratos compartidos entre el launcher y las apps.
//!
//! El catálogo es el único punto de verdad para descubrir versiones,
//! descargas y metadatos. Las apps no conocen el estado del launcher.

use std::collections::BTreeMap;

use semver::Version;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const APP_SCHEMA: u32 = 1;
pub const CATALOG_SCHEMA: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlatformAsset {
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppManifest {
    pub schema: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default = "default_channel")]
    pub channel: String,
    pub min_launcher: String,
    pub description: String,
    #[serde(default)]
    pub subtitle: String,
    /// Clave de icono integrado (`video`, `camera`, `image`, `audio`, ...).
    /// Vacío usa el icono genérico del launcher.
    #[serde(default)]
    pub icon: String,
    pub repo: String,
    /// Logo en arte ASCII. Es obligatorio para mantener la identidad visual.
    pub logo_ascii: String,
    pub entrypoint: String,
    pub platforms: BTreeMap<String, PlatformAsset>,
    #[serde(default)]
    pub published_at: String,
    #[serde(default)]
    pub changelog: String,
}

fn default_channel() -> String {
    "stable".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Catalog {
    pub schema: u32,
    pub generated_at: String,
    pub apps: Vec<AppManifest>,
}

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("schema no soportado: {0}")]
    UnsupportedSchema(u32),
    #[error("id inválido: {0}")]
    InvalidId(String),
    #[error("versión inválida: {0}")]
    InvalidVersion(String),
    #[error("campo vacío: {0}")]
    EmptyField(&'static str),
    #[error("logo ASCII inválido para {0}")]
    InvalidLogo(String),
    #[error("icono inválido: {0}")]
    InvalidIcon(String),
    #[error("entrypoint inválido: {0}")]
    InvalidEntrypoint(String),
    #[error("URL inválida: {0}")]
    InvalidUrl(String),
    #[error("sha256 inválido para {0}")]
    InvalidSha256(String),
    #[error("sin plataformas para {0}")]
    NoPlatforms(String),
    #[error("app duplicada: {0}")]
    DuplicateApp(String),
    #[error("canal inválido: {0}")]
    InvalidChannel(String),
    #[error("JSON inválido: {0}")]
    Json(#[from] serde_json::Error),
}

impl AppManifest {
    pub fn version(&self) -> Result<Version, ProtocolError> {
        Version::parse(&self.version)
            .map_err(|_| ProtocolError::InvalidVersion(self.version.clone()))
    }

    pub fn min_launcher(&self) -> Result<Version, ProtocolError> {
        Version::parse(&self.min_launcher)
            .map_err(|_| ProtocolError::InvalidVersion(self.min_launcher.clone()))
    }

    pub fn validate(&self) -> Result<(), ProtocolError> {
        if self.schema != APP_SCHEMA {
            return Err(ProtocolError::UnsupportedSchema(self.schema));
        }
        if !valid_id(&self.id) {
            return Err(ProtocolError::InvalidId(self.id.clone()));
        }
        for (field, value) in [
            ("name", self.name.as_str()),
            ("description", self.description.as_str()),
            ("repo", self.repo.as_str()),
        ] {
            if value.trim().is_empty() {
                return Err(ProtocolError::EmptyField(field));
            }
        }
        self.version()?;
        self.min_launcher()?;
        if !matches!(self.channel.as_str(), "stable" | "nightly") {
            return Err(ProtocolError::InvalidChannel(self.channel.clone()));
        }
        if !self.icon.is_empty()
            && (self.icon.len() > 32
                || !self.icon.chars().all(|character| {
                    character.is_ascii_alphanumeric() || matches!(character, '-' | '_')
                }))
        {
            return Err(ProtocolError::InvalidIcon(self.icon.clone()));
        }
        if self.logo_ascii.trim().is_empty() || self.logo_ascii.len() > 8192 {
            return Err(ProtocolError::InvalidLogo(self.id.clone()));
        }
        let entry = self.entrypoint.replace('\\', "/");
        if entry.starts_with('/')
            || entry.split('/').any(|part| part == "..")
            || !entry.to_ascii_lowercase().ends_with(".exe")
        {
            return Err(ProtocolError::InvalidEntrypoint(self.entrypoint.clone()));
        }
        if !self.repo.starts_with("https://") {
            return Err(ProtocolError::InvalidUrl(self.repo.clone()));
        }
        if self.platforms.is_empty() {
            return Err(ProtocolError::NoPlatforms(self.id.clone()));
        }
        for asset in self.platforms.values() {
            if !asset.url.starts_with("https://") {
                return Err(ProtocolError::InvalidUrl(asset.url.clone()));
            }
            if asset.sha256.len() != 64 || !asset.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(ProtocolError::InvalidSha256(self.id.clone()));
            }
            if asset.size == 0 {
                return Err(ProtocolError::EmptyField("size"));
            }
        }
        Ok(())
    }
}

impl Catalog {
    pub fn from_json(raw: &str) -> Result<Self, ProtocolError> {
        let catalog: Self = serde_json::from_str(raw)?;
        catalog.validate()?;
        Ok(catalog)
    }

    pub fn validate(&self) -> Result<(), ProtocolError> {
        if self.schema != CATALOG_SCHEMA {
            return Err(ProtocolError::UnsupportedSchema(self.schema));
        }
        let mut seen = std::collections::BTreeSet::new();
        for app in &self.apps {
            app.validate()?;
            // La misma app puede publicarse en stable y nightly a la vez.
            if !seen.insert((app.id.as_str(), app.channel.as_str())) {
                return Err(ProtocolError::DuplicateApp(format!(
                    "{} ({})",
                    app.id, app.channel
                )));
            }
        }
        Ok(())
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> AppManifest {
        AppManifest {
            schema: APP_SCHEMA,
            id: "demo-app".into(),
            name: "Demo App".into(),
            version: "0.1.0".into(),
            channel: "stable".into(),
            min_launcher: "0.1.0".into(),
            description: "Aplicación de ejemplo".into(),
            subtitle: "Demo".into(),
            icon: "video".into(),
            repo: "https://github.com/infernal/demo-app".into(),
            logo_ascii: "  /\\\n /  \\\n/____\\".into(),
            entrypoint: "demo-app.exe".into(),
            platforms: [(
                "windows-x86_64".to_string(),
                PlatformAsset {
                    url: "https://github.com/infernal/demo-app/releases/a.zip".into(),
                    sha256: "a".repeat(64),
                    size: 42,
                },
            )]
            .into(),
            published_at: String::new(),
            changelog: String::new(),
        }
    }

    #[test]
    fn accepts_valid_manifest() {
        manifest().validate().unwrap();
    }

    #[test]
    fn rejects_path_traversal() {
        let mut m = manifest();
        m.entrypoint = "../evil.exe".into();
        assert!(matches!(
            m.validate(),
            Err(ProtocolError::InvalidEntrypoint(_))
        ));
    }

    #[test]
    fn rejects_non_ascii_logo() {
        let mut m = manifest();
        m.logo_ascii = String::new();
        assert!(matches!(m.validate(), Err(ProtocolError::InvalidLogo(_))));
    }
}
