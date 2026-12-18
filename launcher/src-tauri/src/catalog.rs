//! Comprobación del catálogo remoto con caché condicional y fusión por fuente.

use std::collections::{BTreeMap, HashSet};
use std::time::Duration;

use infernal_protocol::{AppManifest, Catalog, CATALOG_SCHEMA};
use tauri::{AppHandle, Manager};

use crate::model::{Notification, SourceCache, SourceError};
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
        let fetch = match source.signature_url.as_deref() {
            Some(signature_url) => infernal_hub::fetch_catalog_signed(
                &source.url,
                signature_url,
                crate::model::CATALOG_PUBLIC_KEY,
                cached.etag.as_deref(),
                cached.last_modified.as_deref(),
            ),
            None => infernal_hub::fetch_catalog_conditional(
                &source.url,
                cached.etag.as_deref(),
                cached.last_modified.as_deref(),
            ),
        };
        match fetch {
            Ok(Some(fetch)) => {
                any_ok = true;
                let ids = fetch
                    .catalog
                    .apps
                    .iter()
                    .map(|a| catalog_key(&a.id, &a.channel))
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
                app.state::<AppState>()
                    .paths
                    .log("INFO", &format!("catálogo: {} sincronizada", source.name));
            }
            Ok(None) => {
                // 304: la fuente no cambió, reutilizamos sus apps del catálogo anterior.
                any_ok = true;
                copy_cached(&previous, &cached.apps, &mut seen, &mut merged);
                app.state::<AppState>()
                    .paths
                    .log("INFO", &format!("catálogo: {} sin cambios", source.name));
            }
            Err(error) => {
                copy_cached(&previous, &cached.apps, &mut seen, &mut merged);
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

fn copy_cached(
    previous: &Catalog,
    ids: &[String],
    seen: &mut HashSet<String>,
    merged: &mut Vec<AppManifest>,
) {
    for id in ids {
        if seen.contains(id) {
            continue;
        }
        if let Some(manifest) = previous
            .apps
            .iter()
            .find(|app| &catalog_key(&app.id, &app.channel) == id)
        {
            seen.insert(id.clone());
            merged.push(manifest.clone());
        }
    }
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
