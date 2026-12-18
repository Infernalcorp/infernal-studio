//! Comprobación del catálogo remoto con caché condicional y fusión por fuente.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;

use infernal_protocol::{AppManifest, Catalog, CATALOG_SCHEMA};
use tauri::{AppHandle, Manager};

use crate::model::{CatalogSource, Notification, SourceCache, SourceError};
use crate::state::{self, AppState};
use crate::util;

/// Evita golpear la red si ya se comprobó hace menos de dos minutos
/// (salvo que la comprobación sea forzada).
const MIN_INTERVAL_MS: u64 = 2 * 60 * 1000;

pub fn refresh(app: &AppHandle, force: bool) -> Result<crate::model::Snapshot, String> {
    refresh_with(app, force, true)
}

/// `allow_auto_update`: al terminar con éxito, lanza las actualizaciones
/// automáticas configuradas. Los accesos directos pasan `false` porque ellos
/// mismos deciden si actualizan y reabren la app.
pub fn refresh_with(
    app: &AppHandle,
    force: bool,
    allow_auto_update: bool,
) -> Result<crate::model::Snapshot, String> {
    let state = app.state::<AppState>();
    let settings = state.settings();

    if !force {
        let last = state.catalog.read().unwrap().last_check_ms;
        if last != 0 && util::now_ms().saturating_sub(last) < MIN_INTERVAL_MS {
            return state::build_snapshot(app);
        }
    }

    let previous = state.catalog.read().unwrap().catalog.clone();
    let cached_etags = state.catalog.read().unwrap().etags.clone();

    let mut sources = settings
        .sources
        .iter()
        .filter(|source| source.enabled)
        .cloned()
        .collect::<Vec<_>>();
    sources.sort_by_key(|source| std::cmp::Reverse(source.priority));

    let mut merged: Vec<AppManifest> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut new_etags = cached_etags.clone();
    let mut errors: Vec<SourceError> = Vec::new();
    let mut any_ok = false;

    for source in &sources {
        let cached = cached_etags.get(&source.id).cloned().unwrap_or_default();
        match fetch_source(
            source,
            cached.etag.as_deref(),
            cached.last_modified.as_deref(),
        ) {
            Ok(Some(fetch)) => {
                any_ok = true;
                absorb_fetch(source, fetch, &mut seen, &mut merged, &mut new_etags);
                app.state::<AppState>()
                    .paths
                    .log("INFO", &format!("catálogo: {} sincronizada", source.name));
            }
            Ok(None) => {
                // 304: la fuente no cambió, reutilizamos sus apps del catálogo anterior.
                let used = copy_cached(&previous, &cached.apps, &mut seen, &mut merged);
                if !used.is_empty() {
                    any_ok = true;
                    new_etags.insert(
                        source.id.clone(),
                        SourceCache {
                            etag: cached.etag.clone(),
                            last_modified: cached.last_modified.clone(),
                            apps: used,
                        },
                    );
                    app.state::<AppState>()
                        .paths
                        .log("INFO", &format!("catálogo: {} sin cambios", source.name));
                } else {
                    // Caché antigua o inconsistente (p. ej. sin apps o con ids que
                    // ya no casan): se pide de nuevo sin condiciones. Si no, un 304
                    // dejaría el catálogo vacío para siempre.
                    match fetch_source(source, None, None) {
                        Ok(Some(fetch)) => {
                            any_ok = true;
                            absorb_fetch(source, fetch, &mut seen, &mut merged, &mut new_etags);
                            app.state::<AppState>().paths.log(
                                "INFO",
                                &format!("catálogo: {} sincronizada (caché renovada)", source.name),
                            );
                        }
                        Ok(None) => {
                            any_ok = true;
                            app.state::<AppState>()
                                .paths
                                .log("INFO", &format!("catálogo: {} sin cambios", source.name));
                        }
                        Err(error) => {
                            errors.push(SourceError {
                                source_id: source.id.clone(),
                                message: error.to_string(),
                            });
                            app.state::<AppState>()
                                .paths
                                .log("WARN", &format!("catálogo: {} falló: {error}", source.name));
                        }
                    }
                }
            }
            Err(error) => {
                let used = copy_cached(&previous, &cached.apps, &mut seen, &mut merged);
                if !used.is_empty() {
                    new_etags.insert(
                        source.id.clone(),
                        SourceCache {
                            etag: cached.etag.clone(),
                            last_modified: cached.last_modified.clone(),
                            apps: used,
                        },
                    );
                }
                errors.push(SourceError {
                    source_id: source.id.clone(),
                    message: error.to_string(),
                });
                app.state::<AppState>()
                    .paths
                    .log("WARN", &format!("catálogo: {} falló: {error}", source.name));
            }
        }
    }

    if !any_ok && merged.is_empty() {
        merged = previous.apps.clone();
    }

    let mut catalog = Catalog {
        schema: CATALOG_SCHEMA,
        generated_at: util::now_iso(),
        apps: merged,
    };
    catalog.apps.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });

    if let Err(error) = catalog.validate() {
        let state = app.state::<AppState>();
        let mut current = state.catalog.write().unwrap();
        current.errors = vec![SourceError {
            source_id: "catalog".to_string(),
            message: format!("catálogo inválido: {error}"),
        }];
        drop(current);
        state::emit_snapshot(app);
        return Err(format!("el catálogo remoto no es válido: {error}"));
    }

    let checked_at = util::now_iso();
    let offline = !any_ok && !sources.is_empty();

    {
        let state = app.state::<AppState>();
        let mut current = state.catalog.write().unwrap();
        current.catalog = catalog.clone();
        current.checked_at = Some(checked_at.clone());
        current.last_check_ms = util::now_ms();
        current.offline = offline;
        current.errors = errors.clone();
        current.etags = new_etags.clone();
        if let Err(error) =
            state::save_catalog_cache(&state.paths, &catalog, Some(&checked_at), &new_etags)
        {
            state
                .paths
                .log("ERROR", &format!("no se pudo guardar la caché: {error}"));
        }
    }

    if any_ok {
        notify_updates(app, &previous, &catalog);
        #[cfg(target_os = "windows")]
        crate::external::refresh(app);
        if allow_auto_update {
            crate::commands::trigger_auto_updates(app);
        }
    }

    state::emit_snapshot(app);
    state::build_snapshot(app)
}

fn catalog_key(id: &str, channel: &str) -> String {
    format!("{id}@{channel}")
}

fn fetch_source(
    source: &CatalogSource,
    etag: Option<&str>,
    last_modified: Option<&str>,
) -> Result<Option<infernal_hub::CatalogFetch>, infernal_hub::HubError> {
    match source.signature_url.as_deref() {
        Some(signature_url) => infernal_hub::fetch_catalog_signed(
            &source.url,
            signature_url,
            crate::model::CATALOG_PUBLIC_KEY,
            etag,
            last_modified,
        ),
        None => infernal_hub::fetch_catalog_conditional(&source.url, etag, last_modified),
    }
}

fn absorb_fetch(
    source: &CatalogSource,
    fetch: infernal_hub::CatalogFetch,
    seen: &mut HashSet<String>,
    merged: &mut Vec<AppManifest>,
    new_etags: &mut HashMap<String, SourceCache>,
) {
    let ids = fetch
        .catalog
        .apps
        .iter()
        .map(|app| catalog_key(&app.id, &app.channel))
        .collect();
    for manifest in fetch.catalog.apps {
        if seen.insert(catalog_key(&manifest.id, &manifest.channel)) {
            merged.push(manifest);
        }
    }
    new_etags.insert(
        source.id.clone(),
        SourceCache {
            etag: fetch.etag,
            last_modified: fetch.last_modified,
            apps: ids,
        },
    );
}

/// Copia del catálogo anterior las apps que la fuente tenía cacheadas y
/// devuelve sus claves normalizadas (`id@canal`) para actualizar el ETag.
/// Acepta también ids planos de cachés antiguas (`ascii-studio`), que se
/// resuelven contra la primera coincidencia por id.
fn copy_cached(
    previous: &Catalog,
    ids: &[String],
    seen: &mut HashSet<String>,
    merged: &mut Vec<AppManifest>,
) -> Vec<String> {
    let mut used = Vec::new();
    for id in ids {
        let manifest = previous
            .apps
            .iter()
            .find(|app| catalog_key(&app.id, &app.channel) == *id)
            .or_else(|| {
                if id.contains('@') {
                    None
                } else {
                    previous.apps.iter().find(|app| &app.id == id)
                }
            });
        let Some(manifest) = manifest else {
            continue;
        };
        let key = catalog_key(&manifest.id, &manifest.channel);
        used.push(key.clone());
        if seen.insert(key) {
            merged.push(manifest.clone());
        }
    }
    used
}

fn notify_updates(app: &AppHandle, previous: &Catalog, current: &Catalog) {
    if previous.apps.is_empty() {
        return;
    }
    let previous_versions = previous
        .apps
        .iter()
        .map(|app| (app.id.clone(), app.version.clone()))
        .collect::<BTreeMap<_, _>>();
    let state = app.state::<AppState>();
    for app in &current.apps {
        let Some(installed) = previous_versions.get(&app.id) else {
            continue;
        };
        if infernal_hub::update_available(installed, &app.version).unwrap_or(false) {
            state.add_notification(Notification::new(
                format!("{} {}", app.name, app.version),
                "Nueva versión disponible en el catálogo.",
                "catalog",
            ));
        }
    }
}

/// Comprobador periódico en segundo plano. Respeta `auto_check` y el intervalo
/// configurado; no bloquea la interfaz.
pub fn spawn_auto_checker(app: AppHandle) {
    std::thread::spawn(move || {
        // Deja que la interfaz monte y pida su primera comprobación; así se
        // evita duplicar la descarga y perder el evento de actualización.
        std::thread::sleep(Duration::from_secs(5));
        loop {
            let (auto, interval, last) = {
                let state = app.state::<AppState>();
                let settings = state.settings();
                let last = state.catalog.read().unwrap().last_check_ms;
                (
                    settings.auto_check,
                    settings.check_interval_minutes.max(5) as u64,
                    last,
                )
            };
            if auto && util::now_ms().saturating_sub(last) >= interval * 60_000 {
                let _ = refresh(&app, false);
            }
            std::thread::sleep(Duration::from_secs(60));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use infernal_protocol::{AppManifest, CATALOG_SCHEMA};
    use std::collections::BTreeMap;

    fn manifest(id: &str, channel: &str) -> AppManifest {
        AppManifest {
            schema: 1,
            id: id.to_string(),
            name: id.to_string(),
            version: "1.0.0".to_string(),
            channel: channel.to_string(),
            min_launcher: "0.1.0".to_string(),
            description: String::new(),
            subtitle: String::new(),
            icon: String::new(),
            repo: String::new(),
            logo_ascii: String::new(),
            entrypoint: "app.exe".to_string(),
            platforms: BTreeMap::new(),
            published_at: String::new(),
            changelog: String::new(),
        }
    }

    #[test]
    fn copy_cached_accepts_legacy_plain_ids_and_normalizes_them() {
        let previous = Catalog {
            schema: CATALOG_SCHEMA,
            generated_at: String::new(),
            apps: vec![
                manifest("ascii-studio", "stable"),
                manifest("otra", "stable"),
            ],
        };
        let mut seen = HashSet::new();
        let mut merged = Vec::new();
        let used = copy_cached(
            &previous,
            &[
                "ascii-studio".to_string(),
                "otra@stable".to_string(),
                "no-existe".to_string(),
            ],
            &mut seen,
            &mut merged,
        );
        assert_eq!(
            used,
            vec!["ascii-studio@stable".to_string(), "otra@stable".to_string()]
        );
        assert_eq!(merged.len(), 2);

        // Una app ya aportada por otra fuente no se duplica, pero la fuente
        // conserva su propia lista de ids cacheados.
        let mut seen = HashSet::new();
        let mut merged = Vec::new();
        seen.insert("ascii-studio@stable".to_string());
        let used = copy_cached(
            &previous,
            &["ascii-studio@stable".to_string()],
            &mut seen,
            &mut merged,
        );
        assert_eq!(used, vec!["ascii-studio@stable".to_string()]);
        assert!(merged.is_empty());
    }
}
