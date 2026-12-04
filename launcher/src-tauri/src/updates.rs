//! Emparejamiento de apps personales con las fuentes conocidas.
//!
//! Una app añadida a mano puede coincidir con una entrada de cualquier catálogo
//! (Infernal, fuentes del usuario o el catálogo oficial de ArtCraft). Si la
//! entrada permite descarga directa, el launcher puede actualizarla; si no,
//! solo se avisa y la app se actualiza al abrirse.

use std::path::Path;

use infernal_protocol::{AppManifest, Catalog};

use crate::model::CustomAppRecord;

#[derive(Clone, Debug, Default)]
pub struct Resolved {
    pub version: Option<String>,
    pub latest: Option<String>,
    pub update_available: bool,
    pub updatable: bool,
    pub catalog_id: Option<String>,
    pub artcraft_id: Option<String>,
}

pub fn resolve(
    record: &CustomAppRecord,
    catalog: &Catalog,
    artcraft: Option<&crate::artcraft_catalog::Catalog>,
) -> Resolved {
    let version = record
        .version
        .clone()
        .or_else(|| crate::fileinfo::file_version(Path::new(&record.path)));

    let manifest = record
        .catalog_id
        .as_deref()
        .and_then(|id| catalog.apps.iter().find(|manifest| manifest.id == id))
        .or_else(|| match_manifest(record, catalog));

    if let Some(manifest) = manifest {
        let update_available = version
            .as_deref()
            .map(|current| {
                infernal_hub::update_available(current, &manifest.version).unwrap_or(false)
            })
            .unwrap_or(false);
        return Resolved {
            version,
            latest: Some(manifest.version.clone()),
            update_available,
            updatable: true,
            catalog_id: Some(manifest.id.clone()),
            artcraft_id: None,
        };
    }

    if let Some(artcraft) = artcraft {
        let app = record
            .artcraft_id
            .as_deref()
            .and_then(|id| artcraft.app(id))
            .or_else(|| match_artcraft(record, artcraft));
        if let Some(app) = app {
            let update_available = version
                .as_deref()
                .map(|current| {
                    infernal_hub::update_available(current, &app.latest).unwrap_or(false)
                })
                .unwrap_or(false);
            return Resolved {
                version,
                latest: Some(app.latest.clone()),
                update_available,
                updatable: false,
                catalog_id: None,
                artcraft_id: Some(app.id.clone()),
            };
        }
    }

    Resolved {
        version,
        ..Resolved::default()
    }
}

/// Coincidencia conservadora con un catálogo: mismo ejecutable o mismo nombre.
pub fn match_manifest<'a>(
    record: &CustomAppRecord,
    catalog: &'a Catalog,
) -> Option<&'a AppManifest> {
    let exe = Path::new(&record.path)
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase());
    let name = normalize(&record.name);
    catalog.apps.iter().find(|manifest| {
        let manifest_exe = Path::new(&manifest.entrypoint)
            .file_name()
            .map(|value| value.to_string_lossy().to_lowercase());
        manifest_exe.is_some() && manifest_exe == exe || normalize(&manifest.name) == name
    })
}

fn match_artcraft<'a>(
    record: &CustomAppRecord,
    catalog: &'a crate::artcraft_catalog::Catalog,
) -> Option<&'a crate::artcraft_catalog::CatalogApp> {
    let stem = Path::new(&record.path)
        .file_stem()
        .map(|name| name.to_string_lossy().to_lowercase());
    let name = normalize(&record.name);
    catalog.apps.iter().find(|app| {
        stem.as_deref()
            .map(|stem| stem == app.binary.to_lowercase())
            .unwrap_or(false)
            || normalize(&app.name) == name
    })
}

fn normalize(value: &str) -> String {
    value
        .chars()
        .filter(|character| character.is_alphanumeric())
        .flat_map(|character| character.to_lowercase())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn normalizes_names() {
        assert_eq!(normalize("ASCII Video Studio"), "asciivideostudio");
        assert_eq!(normalize("PhotoCraft"), "photocraft");
    }

    #[test]
    fn matches_catalog_by_entrypoint_or_name() {
        let manifest = AppManifest {
            schema: 1,
            id: "ascii-video".into(),
            name: "ASCII Video Studio".into(),
            version: "2.2.0".into(),
            channel: "stable".into(),
            min_launcher: "0.1.0".into(),
            description: String::new(),
            subtitle: String::new(),
            icon: String::new(),
            repo: String::new(),
            logo_ascii: String::new(),
            entrypoint: "bin/ASCIIVideoStudio.exe".into(),
            platforms: BTreeMap::new(),
            published_at: String::new(),
            changelog: String::new(),
        };
        let catalog = Catalog {
            schema: 1,
            generated_at: String::new(),
            apps: vec![manifest],
        };
        let record = CustomAppRecord {
            id: "local".into(),
            name: "Mi copia".into(),
            path: "C:\\Apps\\ASCIIVideoStudio.exe".into(),
            args: String::new(),
            icon: None,
            accent: None,
            section: None,
            catalog_id: None,
            artcraft_id: None,
            version: Some("2.2.0".into()),
            origin: None,
            notified_version: None,
        };
        let matched = match_manifest(&record, &catalog).unwrap();
        assert_eq!(matched.id, "ascii-video");
    }
}
