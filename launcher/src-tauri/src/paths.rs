//! Rutas de datos del launcher.
//!
//! Todo vive bajo `%LOCALAPPDATA%\InfernalStudio` para que sea fácil de
//! inspeccionar, respaldar y borrar sin tocar el resto del sistema.

use std::path::PathBuf;

use tauri::{AppHandle, Manager};

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub data: PathBuf,
    pub apps: PathBuf,
    pub cache: PathBuf,
    pub downloads: PathBuf,
    pub logs: PathBuf,
}

impl AppPaths {
    pub fn resolve(app: &AppHandle) -> Self {
        let data = std::env::var_os("INFERNAL_DATA_ROOT")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("LOCALAPPDATA")
                    .map(PathBuf::from)
                    .map(|base| base.join("InfernalStudio"))
            })
            .or_else(|| app.path().app_local_data_dir().ok())
            .unwrap_or_else(|| std::env::temp_dir().join("InfernalStudio"));
        // Permite apuntar las apps a otra unidad o a una carpeta de pruebas
        // sin mover ajustes, caché ni registros.
        let apps = std::env::var_os("INFERNAL_APPS_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| data.join("apps"));
        Self {
            apps,
            cache: data.join("cache"),
            downloads: data.join("downloads"),
            logs: data.join("logs"),
            data,
        }
    }

    pub fn ensure(&self) -> std::io::Result<()> {
        for path in [
            &self.data,
            &self.apps,
            &self.cache,
            &self.downloads,
            &self.logs,
        ] {
            std::fs::create_dir_all(path)?;
        }
        Ok(())
    }

    pub fn settings_file(&self) -> PathBuf {
        self.data.join("settings.json")
    }

    pub fn notifications_file(&self) -> PathBuf {
        self.data.join("notifications.json")
    }

    pub fn custom_apps_file(&self) -> PathBuf {
        self.data.join("custom-apps.json")
    }

    pub fn catalog_cache_file(&self) -> PathBuf {
        self.cache.join("catalog-cache.json")
    }

    pub fn log_file(&self) -> PathBuf {
        self.logs.join("launcher.log")
    }

    pub fn log(&self, level: &str, message: &str) {
        use std::io::Write;
        let line = format!(
            "[{}] {:>5} {}\n",
            crate::util::now_iso(),
            level,
            message.replace('\n', " ")
        );
        let _ = std::fs::create_dir_all(&self.logs);
        let path = self.log_file();
        rotate_log(&path);
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            let _ = file.write_all(line.as_bytes());
        }
    }
}

/// Tamaño máximo de `launcher.log` antes de rotar. El launcher puede estar
/// abierto durante días; sin este tope el archivo crecería sin límite.
const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;
/// Copias históricas que se conservan (`launcher.log.1`, `launcher.log.2`).
const LOG_BACKUPS: u32 = 2;

/// Rota el log si supera `MAX_LOG_BYTES`, desplazando las copias anteriores.
fn rotate_log(path: &std::path::Path) {
    let too_big = std::fs::metadata(path)
        .map(|meta| meta.len() >= MAX_LOG_BYTES)
        .unwrap_or(false);
    if !too_big {
        return;
    }
    for index in (1..LOG_BACKUPS).rev() {
        let from = path.with_extension(format!("log.{index}"));
        let to = path.with_extension(format!("log.{}", index + 1));
        if from.exists() {
            let _ = std::fs::rename(&from, &to);
        }
    }
    let _ = std::fs::rename(path, path.with_extension("log.1"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotates_log_when_it_exceeds_the_limit() {
        let root = std::env::temp_dir().join(format!("infernal-paths-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let log = root.join("launcher.log");

        std::fs::write(&log, b"viejo").unwrap();
        rotate_log(&log);
        assert!(log.exists(), "un log pequeño no debe rotarse");

        std::fs::write(&log, vec![b'x'; MAX_LOG_BYTES as usize]).unwrap();
        std::fs::write(log.with_extension("log.1"), b"anterior").unwrap();
        rotate_log(&log);
        assert!(!log.exists());
        assert_eq!(
            std::fs::read(log.with_extension("log.1")).unwrap().len(),
            MAX_LOG_BYTES as usize
        );
        assert_eq!(
            std::fs::read(log.with_extension("log.2")).unwrap(),
            b"anterior"
        );

        let _ = std::fs::remove_dir_all(&root);
    }
}
