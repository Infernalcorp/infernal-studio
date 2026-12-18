//! Detección de copias instaladas fuera del launcher (instalador NSIS de
//! Tauri u otro instalador registrado en Windows).
//!
//! Lee las entradas de «Aplicaciones instaladas» del usuario actual (HKCU) y
//! las empareja por nombre con las apps del catálogo. Solo lee el registro y,
//! cuando el usuario lo pide, ejecuta el desinstalador oficial en modo
//! silencioso (`/S`) y espera a que desaparezca la copia externa.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use infernal_protocol::Catalog;
use tauri::{AppHandle, Manager};

use crate::model::ExternalInstall;
use crate::state::AppState;

const UNINSTALL_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall";

#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Entry {
    display_name: Option<String>,
    display_version: Option<String>,
    install_location: Option<String>,
    uninstall_string: Option<String>,
    display_icon: Option<String>,
    system_component: Option<String>,
}

fn reg_query_output() -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let output = Command::new("reg")
        .args(["query", UNINSTALL_KEY, "/s"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&output.stdout).to_string())
}

/// Interpreta la salida de `reg query ... /s`. Cada bloque empieza por una
/// línea `HKEY_...` y sus valores van indentados con cuatro espacios:
/// `Nombre    REG_TIPO    Dato`.
fn parse_entries(text: &str) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut current = Entry::default();
    let mut started = false;
    for line in text.lines() {
        if line.starts_with("HKEY_") {
            if started {
                entries.push(std::mem::take(&mut current));
            }
            started = true;
            continue;
        }
        if !started {
            continue;
        }
        let trimmed = line.trim_start();
        let mut parts = trimmed.splitn(3, "    ");
        let (Some(name), Some(kind)) = (parts.next(), parts.next()) else {
            continue;
        };
        if !kind.starts_with("REG_") {
            continue;
        }
        let data = parts.next().unwrap_or("").trim().to_string();
        match name {
            "DisplayName" => current.display_name = Some(data),
            "DisplayVersion" => current.display_version = Some(data),
            "InstallLocation" => current.install_location = Some(data),
            "UninstallString" => current.uninstall_string = Some(data),
            "DisplayIcon" => current.display_icon = Some(data),
            "SystemComponent" => current.system_component = Some(data),
            _ => {}
        }
    }
    if started {
        entries.push(current);
    }
    entries
}

/// Ruta del ejecutable dentro de un valor tipo `"C:\App\app.exe",0` o
/// `C:\Program Files\App\uninstall.exe /S`.
fn executable_from_value(value: &str) -> PathBuf {
    let value = value.trim();
    if let Some(rest) = value.strip_prefix('"') {
        let path = rest.split('"').next().unwrap_or("");
        return PathBuf::from(path);
    }
    let lower = value.to_ascii_lowercase();
    if let Some(position) = lower.find(".exe") {
        return PathBuf::from(&value[..position + 4]);
    }
    PathBuf::from(value.split_whitespace().next().unwrap_or(""))
}

fn entry_location(entry: &Entry) -> Option<PathBuf> {
    if let Some(location) = entry
        .install_location
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        return Some(PathBuf::from(location));
    }
    if let Some(icon) = entry.display_icon.as_deref() {
        let path = executable_from_value(icon);
        if let Some(parent) = path.parent() {
            return Some(parent.to_path_buf());
        }
    }
    if let Some(uninstall) = entry.uninstall_string.as_deref() {
        let path = executable_from_value(uninstall);
        if let Some(parent) = path.parent() {
            return Some(parent.to_path_buf());
        }
    }
    None
}

fn normalize(value: &str) -> String {
    value.trim().to_lowercase()
}

fn scan_text(text: &str, catalog: &Catalog, managed_root: &Path) -> Vec<ExternalInstall> {
    let entries = parse_entries(text);
    let mut result: Vec<ExternalInstall> = Vec::new();
    for manifest in &catalog.apps {
        if result.iter().any(|item| item.app_id == manifest.id) {
            continue;
        }
        let wanted = normalize(&manifest.name);
        let Some(entry) = entries.iter().find(|entry| {
            entry.system_component.as_deref() != Some("1")
                && entry
                    .display_name
                    .as_deref()
                    .is_some_and(|name| normalize(name) == wanted)
        }) else {
            continue;
        };
        let location = entry_location(entry);
        if location
            .as_ref()
            .is_some_and(|location| location.starts_with(managed_root))
        {
            continue;
        }
        result.push(ExternalInstall {
            app_id: manifest.id.clone(),
            display_name: entry
                .display_name
                .clone()
                .unwrap_or_else(|| manifest.name.clone()),
            version: entry
                .display_version
                .clone()
                .filter(|version| !version.trim().is_empty()),
            location: location.map(|path| path.to_string_lossy().to_string()),
            uninstall_string: entry
                .uninstall_string
                .clone()
                .filter(|value| !value.trim().is_empty()),
        });
    }
    result
}

/// Busca copias instaladas fuera del launcher que correspondan a apps del
/// catálogo. Solo lectura.
pub fn scan(catalog: &Catalog, managed_root: &Path) -> Vec<ExternalInstall> {
    let Some(text) = reg_query_output() else {
        return Vec::new();
    };
    scan_text(&text, catalog, managed_root)
}

/// Recalcula la lista de copias externas en el estado del launcher.
pub fn refresh(app: &AppHandle) {
    let state = app.state::<AppState>();
    let catalog = state.catalog.read().unwrap().catalog.clone();
    let apps = scan(&catalog, &state.paths.apps);
    *state.external_apps.lock().unwrap() = apps;
}

/// Ejecuta el desinstalador oficial de la copia externa de `app_id` en modo
/// silencioso y espera (como máximo 25 s) a que desaparezca su carpeta.
/// Devuelve la entrada que se desinstaló.
pub fn uninstall_now(app: &AppHandle, app_id: &str) -> Result<ExternalInstall, String> {
    let state = app.state::<AppState>();
    let install = state
        .external_apps
        .lock()
        .unwrap()
        .iter()
        .find(|item| item.app_id == app_id)
        .cloned()
        .ok_or_else(|| "No hay una instalación externa de esa aplicación.".to_string())?;
    let raw = install
        .uninstall_string
        .clone()
        .ok_or_else(|| "La entrada de Windows no tiene desinstalador.".to_string())?;
    let exe = executable_from_value(&raw);
    let is_exe = exe
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"));
    if !is_exe || !exe.is_file() {
        return Err(format!(
            "No se encontró el desinstalador de {}.",
            install.display_name
        ));
    }

    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    Command::new(&exe)
        .arg("/S")
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("No se pudo ejecutar el desinstalador: {error}"))?;
    state.paths.log(
        "INFO",
        &format!(
            "desinstalando copia externa de {app_id} ({})",
            exe.display()
        ),
    );

    let target = install
        .location
        .as_deref()
        .map(str::trim)
        .filter(|location| !location.is_empty())
        .map(PathBuf::from)
        .or_else(|| exe.parent().map(Path::to_path_buf));
    match target {
        Some(target) if target.exists() => {
            for _ in 0..125 {
                if !target.exists() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
        _ => std::thread::sleep(Duration::from_secs(2)),
    }
    Ok(install)
}

#[cfg(test)]
mod tests {
    use super::*;
    use infernal_protocol::{AppManifest, CATALOG_SCHEMA};
    use std::collections::BTreeMap;

    const SAMPLE: &str = r#"
HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Uninstall\ASCII Studio
    DisplayName    REG_SZ    ASCII Studio
    DisplayVersion    REG_SZ    4.1.1
    InstallLocation    REG_SZ    C:\Users\me\AppData\Local\Programs\ASCII Studio
    UninstallString    REG_SZ    "C:\Users\me\AppData\Local\Programs\ASCII Studio\uninstall.exe"
    DisplayIcon    REG_SZ    C:\Users\me\AppData\Local\Programs\ASCII Studio\ascii-studio.exe,0

HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Uninstall\Otra
    DisplayName    REG_SZ    Otra App
    UninstallString    REG_SZ    C:\Program Files\Otra\uninstall.exe /S
"#;

    fn catalog() -> Catalog {
        Catalog {
            schema: CATALOG_SCHEMA,
            generated_at: String::new(),
            apps: vec![AppManifest {
                schema: 1,
                id: "ascii-studio".to_string(),
                name: "ASCII Studio".to_string(),
                version: "4.1.1".to_string(),
                channel: "stable".to_string(),
                min_launcher: "0.1.0".to_string(),
                description: String::new(),
                subtitle: String::new(),
                icon: String::new(),
                repo: String::new(),
                logo_ascii: String::new(),
                entrypoint: "ascii-studio.exe".to_string(),
                platforms: BTreeMap::new(),
                published_at: String::new(),
                changelog: String::new(),
            }],
        }
    }

    #[test]
    fn parses_registry_blocks() {
        let entries = parse_entries(SAMPLE);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].display_name.as_deref(), Some("ASCII Studio"));
        assert_eq!(entries[0].display_version.as_deref(), Some("4.1.1"));
        assert_eq!(entries[1].display_name.as_deref(), Some("Otra App"));
    }

    #[test]
    fn matches_catalog_apps_and_builds_location() {
        let found = scan_text(SAMPLE, &catalog(), Path::new(r"C:\launcher\apps"));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].app_id, "ascii-studio");
        assert_eq!(found[0].version.as_deref(), Some("4.1.1"));
        assert_eq!(
            found[0].location.as_deref(),
            Some(r"C:\Users\me\AppData\Local\Programs\ASCII Studio")
        );
        assert!(found[0]
            .uninstall_string
            .as_deref()
            .unwrap()
            .ends_with("uninstall.exe\""));
    }

    #[test]
    fn ignores_entries_inside_the_managed_folder() {
        let found = scan_text(
            SAMPLE,
            &catalog(),
            Path::new(r"C:\Users\me\AppData\Local\Programs"),
        );
        assert!(found.is_empty());
    }

    #[test]
    fn extracts_executables_from_quoted_and_unquoted_values() {
        assert_eq!(
            executable_from_value(r#""C:\App\uninstall.exe" /S"#),
            PathBuf::from(r"C:\App\uninstall.exe")
        );
        assert_eq!(
            executable_from_value(r"C:\Program Files\App\app.exe,0"),
            PathBuf::from(r"C:\Program Files\App\app.exe")
        );
        assert_eq!(
            executable_from_value(r"C:\Program Files\App\uninstall.exe /S"),
            PathBuf::from(r"C:\Program Files\App\uninstall.exe")
        );
    }
}
