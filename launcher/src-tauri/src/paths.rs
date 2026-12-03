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
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.log_file())
        {
            let _ = file.write_all(line.as_bytes());
        }
    }
}
