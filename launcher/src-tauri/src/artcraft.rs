//! Integración de solo lectura con ArtCraft.
//!
//! Detecta su instalación y sus apps, y las abre con su propio ejecutable.
//! Nunca escribe en las carpetas de ArtCraft, su registro, sus firmas ni su
//! actualizador: ArtCraft sigue gestionándose por completo a sí mismo.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

use crate::model::{short_hash, ArtCraftApp, ArtCraftSnapshot};
use crate::state::AppState;
use crate::util;

const CACHE_MS: u64 = 30_000;

struct Candidate {
    display: String,
    version: String,
    location: String,
    icon: String,
}

pub fn ensure(app: &AppHandle, force: bool) -> ArtCraftSnapshot {
    let settings = app.state::<AppState>().settings();
    let state = app.state::<AppState>();
    let mut cache = state.artcraft.lock().unwrap();
    if !force {
        if let Some(snapshot) = cache.as_ref() {
            if util::now_ms().saturating_sub(snapshot.checked_at) < CACHE_MS {
                return snapshot.clone();
            }
        }
    }
    // Retardo opcional para capturar la pantalla de carga en builds de demo.
    #[cfg(debug_assertions)]
    if let Ok(value) = std::env::var("INFERNAL_DEMO_DELAY_MS") {
        if let Ok(ms) = value.parse::<u64>() {
            std::thread::sleep(std::time::Duration::from_millis(ms));
        }
    }
    let snapshot = detect(settings.artcraft_launcher.as_deref());
    *cache = Some(snapshot.clone());
    snapshot
}

pub fn invalidate(app: &AppHandle) {
    let state = app.state::<AppState>();
    *state.artcraft.lock().unwrap() = None;
}

pub fn launch(app: &AppHandle) -> Result<(), String> {
    let snapshot = ensure(app, true);
    let launcher = snapshot
        .launcher
        .ok_or_else(|| "No se ha detectado el ejecutable de ArtCraft.".to_string())?;
    util::spawn_executable(Path::new(&launcher))
        .map(|_| ())
        .map_err(|error| format!("No se pudo abrir ArtCraft: {error}"))
}

pub fn open_app(app: &AppHandle, app_id: &str) -> Result<(), String> {
    let snapshot = ensure(app, false);
    let target = snapshot
        .apps
        .iter()
        .find(|candidate| candidate.id == app_id)
        .ok_or_else(|| "La app de ArtCraft ya no está disponible.".to_string())?;
    util::spawn_executable(Path::new(&target.path))
        .map(|_| ())
        .map_err(|error| format!("No se pudo abrir {}: {error}", target.name))
}

pub fn open_folder(app: &AppHandle) -> Result<(), String> {
    let snapshot = ensure(app, false);
    let folder = snapshot
        .launcher
        .as_deref()
        .and_then(|launcher| Path::new(launcher).parent())
        .map(Path::to_path_buf)
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .map(|base| base.join("Programs"))
        })
        .ok_or_else(|| "No hay una carpeta de ArtCraft para abrir.".to_string())?;
    util::open_folder(&folder).map_err(|error| error.to_string())
}

pub fn set_launcher_path(
    app: &AppHandle,
    path: Option<String>,
) -> Result<ArtCraftSnapshot, String> {
    if let Some(path) = path.as_deref() {
        let path = Path::new(path);
        if !path.is_file() {
            return Err(format!("No existe el ejecutable: {}", path.display()));
        }
        if !path
            .extension()
            .map(|extension| extension.eq_ignore_ascii_case("exe"))
            .unwrap_or(false)
        {
            return Err("La ruta debe apuntar a un .exe".to_string());
        }
    }
    {
        let state = app.state::<AppState>();
        let mut settings = state.settings.lock().unwrap();
        settings.artcraft_launcher = path.map(|value| value.trim().trim_matches('"').to_string());
        state.save_settings()?;
    }
    invalidate(app);
    Ok(ensure(app, true))
}

fn detect(manual_launcher: Option<&str>) -> ArtCraftSnapshot {
    let mut exes: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut versions: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut used_registry = false;

    #[cfg(target_os = "windows")]
    {
        for candidate in registry_candidates() {
            used_registry = true;
            let location = clean_path(&candidate.location);
            if !location.is_empty() {
                let dir = PathBuf::from(&location);
                collect_exes(&dir, 3, &mut exes);
            }
            let icon = clean_path(&candidate.icon);
            if icon.to_ascii_lowercase().ends_with(".exe") {
                versions.insert(
                    icon.to_ascii_lowercase(),
                    (candidate.display.clone(), candidate.version.clone()),
                );
            }
        }
    }

    for dir in artcraft_dirs() {
        collect_exes(&dir, 4, &mut exes);
    }

    let manual = manual_launcher
        .map(clean_path)
        .filter(|path| Path::new(path).is_file());

    let mut apps: Vec<ArtCraftApp> = Vec::new();
    let mut launcher: Option<String> = manual.clone();

    for (key, path) in &exes {
        let file_name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        if is_installer(&file_name) {
            continue;
        }
        if file_name.to_ascii_lowercase().contains("craft-ai-mcp") {
            continue;
        }
        let lower = key.as_str();
        let (display, version) = versions
            .get(lower)
            .cloned()
            .unwrap_or_else(|| (prettify(&file_name), String::new()));
        if launcher.is_none() && file_name.to_ascii_lowercase().contains("launcher") {
            launcher = Some(path.to_string_lossy().to_string());
            continue;
        }
        apps.push(ArtCraftApp {
            id: format!("ac-{}", short_hash(lower)),
            name: display,
            version,
            path: path.to_string_lossy().to_string(),
            running: false,
        });
    }

    if launcher.is_none() {
        if let Some((_, path)) = exes.iter().find(|(_, path)| {
            !is_installer(
                &path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_default(),
            )
        }) {
            launcher = Some(path.to_string_lossy().to_string());
            let key = path.to_string_lossy().to_ascii_lowercase();
            apps.retain(|app| app.path.to_ascii_lowercase() != key);
        }
    }

    let running = util::running_images();
    for app in &mut apps {
        let image = util::file_name_of(&app.path);
        app.running = running.contains(&image);
    }

    apps.sort_by_key(|a| a.name.to_lowercase());
    apps.dedup_by(|a, b| a.path.eq_ignore_ascii_case(&b.path));

    let installed = launcher.is_some() || !apps.is_empty();
    let source = if manual.is_some() {
        "manual"
    } else if used_registry {
        "registry+filesystem"
    } else if installed {
        "filesystem"
    } else {
        "none"
    };

    let note = if installed {
        "ArtCraft gestiona sus propias actualizaciones. Este launcher solo lo detecta y lo abre."
            .to_string()
    } else {
        "No se ha encontrado ArtCraft. Puedes indicar la ruta de su ejecutable manualmente."
            .to_string()
    };

    ArtCraftSnapshot {
        installed,
        launcher,
        apps,
        checked_at: util::now_ms(),
        source: source.to_string(),
        note,
    }
}

fn clean_path(value: &str) -> String {
    let mut value = value.trim().trim_matches('"').to_string();
    if let Some(index) = value.rfind(',') {
        if value[index + 1..]
            .trim()
            .chars()
            .all(|c| c.is_ascii_digit())
        {
            value.truncate(index);
        }
    }
    value.trim().trim_matches('"').to_string()
}

fn is_installer(file_name: &str) -> bool {
    let lower = file_name.to_ascii_lowercase();
    ["unins", "setup", "install", "update", "crashpad", "elevate"]
        .iter()
        .any(|needle| lower.starts_with(needle))
}

fn prettify(file_name: &str) -> String {
    let stem = Path::new(file_name)
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .unwrap_or_else(|| file_name.to_string());
    let mut pretty = String::new();
    for (index, part) in stem.split(['-', '_']).enumerate() {
        if index > 0 {
            pretty.push(' ');
        }
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            pretty.extend(first.to_uppercase());
            pretty.push_str(chars.as_str());
        }
    }
    pretty
}

fn collect_exes(dir: &Path, depth: u8, out: &mut BTreeMap<String, PathBuf>) {
    if depth == 0 || !dir.is_dir() {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_exes(&path, depth - 1, out);
        } else if path
            .extension()
            .map(|extension| extension.eq_ignore_ascii_case("exe"))
            .unwrap_or(false)
        {
            out.entry(path.to_string_lossy().to_ascii_lowercase())
                .or_insert(path);
        }
    }
}

fn artcraft_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut push_children = |base: PathBuf| {
        let Ok(entries) = std::fs::read_dir(&base) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if name.contains("artcraft") || name.contains("art craft") {
                dirs.push(path);
            }
        }
    };
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        push_children(PathBuf::from(local).join("Programs"));
    }
    if let Some(program_files) = std::env::var_os("PROGRAMFILES") {
        push_children(PathBuf::from(program_files));
    }
    if let Some(program_files) = std::env::var_os("PROGRAMFILES(X86)") {
        push_children(PathBuf::from(program_files));
    }
    drop(push_children);
    dirs.sort();
    dirs.dedup();
    dirs
}

#[cfg(target_os = "windows")]
fn registry_candidates() -> Vec<Candidate> {
    use winreg::enums::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
    };
    use winreg::RegKey;

    let roots = [
        (HKEY_CURRENT_USER, KEY_READ),
        (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_64KEY),
        (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_32KEY),
    ];
    let mut results = Vec::new();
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
            let haystack = format!("{display} {publisher}").to_ascii_lowercase();
            if !haystack.contains("artcraft") && !haystack.contains("art craft") {
                continue;
            }
            let version: String = key.get_value("DisplayVersion").unwrap_or_default();
            let location: String = key.get_value("InstallLocation").unwrap_or_default();
            let icon: String = key.get_value("DisplayIcon").unwrap_or_default();
            results.push(Candidate {
                display,
                version,
                location,
                icon,
            });
        }
    }
    results
}
