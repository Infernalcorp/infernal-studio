//! Contexto compartido de la interfaz: señales y acciones con manejo de
//! errores y avisos uniforme.

use std::future::Future;

use gloo_timers::callback::Timeout;
use leptos::*;

use crate::api;
use crate::models::*;

pub fn app_ctx() -> Ctx {
    use_context::<Ctx>().expect("el contexto de Infernal Studio no está disponible")
}

#[derive(Clone, Debug, PartialEq)]
pub enum ToastKind {
    Ok,
    Error,
    Info,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub kind: ToastKind,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Confirm {
    Uninstall {
        id: String,
        name: String,
        version: Option<String>,
    },
    Rollback {
        id: String,
        name: String,
        version: String,
    },
}

/// Operación larga que bloquea la interfaz con una pantalla de carga.
#[derive(Clone, Debug, PartialEq)]
pub struct Busy {
    pub title: String,
    pub detail: String,
    pub percent: Option<f64>,
}

#[derive(Clone, Copy)]
pub struct Ctx {
    pub snapshot: ReadSignal<Option<Snapshot>>,
    pub set_snapshot: WriteSignal<Option<Snapshot>>,
    pub tab: ReadSignal<String>,
    pub set_tab: WriteSignal<String>,
    pub panel: ReadSignal<String>,
    pub set_panel: WriteSignal<String>,
    pub settings_section: ReadSignal<String>,
    pub set_settings_section: WriteSignal<String>,
    pub detail_id: ReadSignal<String>,
    pub set_detail_id: WriteSignal<String>,
    pub toast: ReadSignal<Option<Toast>>,
    pub set_toast: WriteSignal<Option<Toast>>,
    pub confirm: ReadSignal<Option<Confirm>>,
    pub set_confirm: WriteSignal<Option<Confirm>>,
    pub refreshing: ReadSignal<bool>,
    pub set_refreshing: WriteSignal<bool>,
    pub self_update: ReadSignal<Option<SelfUpdateInfo>>,
    pub set_self_update: WriteSignal<Option<SelfUpdateInfo>>,
    pub update_progress: ReadSignal<Option<SelfUpdateProgress>>,
    pub set_update_progress: WriteSignal<Option<SelfUpdateProgress>>,
    pub busy: ReadSignal<Option<Busy>>,
    pub set_busy: WriteSignal<Option<Busy>>,
}

impl Ctx {
    pub fn toast(&self, kind: ToastKind, message: impl Into<String>) {
        self.set_toast.set(Some(Toast {
            kind,
            message: message.into(),
        }));
        let set_toast = self.set_toast;
        let timeout = Timeout::new(5200, move || set_toast.set(None));
        std::mem::forget(timeout);
    }

    pub fn ok(&self, message: impl Into<String>) {
        self.toast(ToastKind::Ok, message);
    }

    pub fn error(&self, message: impl Into<String>) {
        self.toast(ToastKind::Error, message);
    }

    pub fn info(&self, message: impl Into<String>) {
        self.toast(ToastKind::Info, message);
    }

    pub fn refresh_catalog(&self, force: bool) {
        let ctx = *self;
        self.set_refreshing.set(true);
        spawn_local(async move {
            match api::refresh_catalog(force).await {
                Ok(snapshot) => {
                    ctx.set_snapshot.set(Some(snapshot));
                    ctx.ok("Catálogo comprobado.");
                }
                Err(error) => ctx.error(error),
            }
            ctx.set_refreshing.set(false);
        });
    }

    pub fn run<T, F, G>(&self, pending: Option<String>, future: F, on_ok: G)
    where
        T: 'static,
        F: Future<Output = Result<T, String>> + 'static,
        G: FnOnce(T) + 'static,
    {
        let ctx = *self;
        if let Some(pending) = pending {
            ctx.info(pending);
        }
        spawn_local(async move {
            match future.await {
                Ok(value) => on_ok(value),
                Err(error) => ctx.error(error),
            }
        });
    }

    pub fn begin_busy(&self, title: impl Into<String>, detail: impl Into<String>) {
        self.set_update_progress.set(None);
        self.set_busy.set(Some(Busy {
            title: title.into(),
            detail: detail.into(),
            percent: None,
        }));
    }

    pub fn end_busy(&self) {
        self.set_busy.set(None);
        self.set_update_progress.set(None);
    }

    /// Ejecuta una operación mostrando la pantalla de carga ASCII y la cierra
    /// tanto si termina bien como si falla.
    fn run_busy<T, F, G>(&self, title: &'static str, detail: &'static str, future: F, on_ok: G)
    where
        T: 'static,
        F: Future<Output = Result<T, String>> + 'static,
        G: FnOnce(T) + 'static,
    {
        let ctx = *self;
        ctx.begin_busy(title, detail);
        spawn_local(async move {
            let result = future.await;
            ctx.end_busy();
            match result {
                Ok(value) => on_ok(value),
                Err(error) => ctx.error(error),
            }
        });
    }

    pub fn save_settings(&self, settings: Settings) {
        let ctx = *self;
        spawn_local(async move {
            match api::save_settings(settings).await {
                Ok(snapshot) => ctx.set_snapshot.set(Some(snapshot)),
                Err(error) => ctx.error(error),
            }
        });
    }

    pub fn install(&self, id: String) {
        let ctx = *self;
        self.run(
            Some("Preparando instalación…".to_string()),
            api::install_app(id),
            move |job| {
                ctx.info(format!("Instalando {}…", job.app_name));
            },
        );
    }

    pub fn update(&self, id: String) {
        let ctx = *self;
        self.run(
            Some("Preparando actualización…".to_string()),
            api::update_app(id),
            move |job| {
                ctx.info(format!("Actualizando {}…", job.app_name));
            },
        );
    }

    pub fn update_all(&self) {
        let ctx = *self;
        self.run(
            Some("Comprobando actualizaciones…".to_string()),
            api::update_all(),
            move |jobs| {
                if jobs.is_empty() {
                    ctx.ok("Todo está al día.");
                } else {
                    ctx.info(format!("{} actualizaciones en cola.", jobs.len()));
                }
            },
        );
    }

    pub fn cancel_job(&self, job_id: String) {
        let ctx = *self;
        spawn_local(async move {
            match api::cancel_job(job_id).await {
                Ok(()) => ctx.info("Cancelando…"),
                Err(error) => ctx.error(error),
            }
        });
    }

    pub fn launch(&self, id: String, name: String) {
        let ctx = *self;
        self.run(None, api::launch_app(id), move |snapshot| {
            ctx.set_snapshot.set(Some(snapshot));
            ctx.ok(format!("Abriendo {name}…"));
        });
    }

    pub fn close(&self, id: String, name: String) {
        let ctx = *self;
        self.run(None, api::close_app(id), move |snapshot| {
            ctx.set_snapshot.set(Some(snapshot));
            ctx.ok(format!("{name} cerrada."));
        });
    }

    pub fn uninstall(&self, id: String, name: String, version: Option<String>) {
        let ctx = *self;
        self.set_confirm.set(None);
        self.run(None, api::uninstall_app(id, version), move |snapshot| {
            ctx.set_snapshot.set(Some(snapshot));
            ctx.ok(format!("{name} desinstalada."));
        });
    }

    pub fn rollback(&self, id: String, name: String, version: String) {
        let ctx = *self;
        self.set_confirm.set(None);
        self.run(
            None,
            api::rollback_app(id, version.clone()),
            move |snapshot| {
                ctx.set_snapshot.set(Some(snapshot));
                ctx.ok(format!("{name} vuelve a v{version}."));
            },
        );
    }

    pub fn open_folder(&self, id: String) {
        let ctx = *self;
        self.run(None, api::open_app_folder(id), move |_| {
            ctx.info("Carpeta abierta.");
        });
    }

    pub fn open_launcher_folder(&self, kind: &'static str) {
        let ctx = *self;
        self.run(
            None,
            api::open_launcher_folder(kind.to_string()),
            move |_| {
                ctx.info("Carpeta abierta.");
            },
        );
    }

    pub fn open_url(&self, url: String) {
        let ctx = *self;
        self.run(None, api::open_url(url), move |_| {
            ctx.info("Enlace abierto en el navegador.");
        });
    }

    pub fn mark_read(&self, ids: Vec<String>) {
        let ctx = *self;
        self.run(None, api::mark_notifications_read(ids), move |snapshot| {
            ctx.set_snapshot.set(Some(snapshot))
        });
    }

    pub fn mark_all_read(&self) {
        let ctx = *self;
        self.run(None, api::mark_all_notifications_read(), move |snapshot| {
            ctx.set_snapshot.set(Some(snapshot))
        });
    }

    pub fn clear_notifications(&self) {
        let ctx = *self;
        self.run(None, api::clear_notifications(), move |snapshot| {
            ctx.set_snapshot.set(Some(snapshot))
        });
    }

    pub fn add_source(&self, name: String, url: String) {
        let ctx = *self;
        self.run(
            Some("Añadiendo fuente…".to_string()),
            api::add_source(name, url),
            move |snapshot| {
                ctx.set_snapshot.set(Some(snapshot));
                ctx.ok("Fuente añadida.");
            },
        );
    }

    pub fn remove_source(&self, id: String) {
        let ctx = *self;
        self.run(None, api::remove_source(id), move |snapshot| {
            ctx.set_snapshot.set(Some(snapshot));
            ctx.ok("Fuente eliminada.");
        });
    }

    pub fn toggle_source(&self, id: String, enabled: bool) {
        let ctx = *self;
        self.run(None, api::toggle_source(id, enabled), move |snapshot| {
            ctx.set_snapshot.set(Some(snapshot));
        });
    }

    pub fn test_source(&self, id: String) {
        let ctx = *self;
        self.run(None, api::test_source(id), move |test| {
            if test.ok {
                ctx.ok(test.message);
            } else {
                ctx.error(test.message);
            }
        });
    }

    pub fn artcraft_refresh(&self) {
        let ctx = *self;
        self.run_busy(
            "DETECTANDO ARTCRAFT",
            "Leyendo el registro y las carpetas de instalación. Solo lectura.",
            api::artcraft_detect(true),
            move |snapshot| {
                let mut current = ctx.snapshot.get();
                if let Some(current) = current.as_mut() {
                    current.artcraft = snapshot;
                }
                ctx.set_snapshot.set(current);
                ctx.ok("Detección de ArtCraft actualizada.");
            },
        );
    }

    pub fn artcraft_set_path(&self, path: Option<String>) {
        let ctx = *self;
        self.run_busy(
            "GUARDANDO RUTA DE ARTCRAFT",
            "Validando el ejecutable indicado…",
            api::artcraft_set_launcher_path(path),
            move |snapshot| {
                let mut current = ctx.snapshot.get();
                if let Some(current) = current.as_mut() {
                    current.artcraft = snapshot;
                }
                ctx.set_snapshot.set(current);
                ctx.ok("Ruta de ArtCraft actualizada.");
            },
        );
    }

    pub fn artcraft_launch(&self) {
        let ctx = *self;
        self.run_busy(
            "INICIANDO ARTCRAFT",
            "Localizando el launcher y abriendo el proceso…",
            api::artcraft_launch(),
            move |_| {
                ctx.ok("ArtCraft abierto.");
                spawn_local(async move {
                    if let Ok(snapshot) = api::snapshot().await {
                        ctx.set_snapshot.set(Some(snapshot));
                    }
                });
            },
        );
    }

    pub fn artcraft_open_app(&self, id: String, name: String) {
        let ctx = *self;
        self.run_busy(
            "ABRIENDO APP DE ARTCRAFT",
            "Iniciando el ejecutable de la aplicación…",
            api::artcraft_open_app(id),
            move |_| {
                ctx.ok(format!("{name} abierta."));
            },
        );
    }

    pub fn artcraft_open_folder(&self) {
        let ctx = *self;
        self.run(None, api::artcraft_open_folder(), move |_| {
            ctx.info("Carpeta de ArtCraft abierta.");
        });
    }

    fn update_settings(&self, update: impl FnOnce(&mut Settings)) {
        if let Some(snapshot) = self.snapshot.get_untracked() {
            let mut settings = snapshot.settings;
            update(&mut settings);
            self.save_settings(settings);
        }
    }

    /// Comprobación automática: no bloquea la interfaz; el modal decide si
    /// mostrarse según "recordar más tarde".
    pub fn check_self_update_silent(&self) {
        let ctx = *self;
        spawn_local(async move {
            if let Ok(info) = api::check_self_update().await {
                ctx.set_self_update.set(Some(info));
            }
        });
    }

    pub fn check_self_update(&self) {
        let ctx = *self;
        self.run_busy(
            "BUSCANDO ACTUALIZACIONES",
            "Consultando la última release del launcher en GitHub…",
            api::check_self_update(),
            move |info| {
                if let Some(error) = info.error.clone() {
                    ctx.error(error);
                } else if info.available {
                    ctx.ok(format!(
                        "Nueva versión {} disponible.",
                        info.latest.clone().unwrap_or_default()
                    ));
                } else {
                    ctx.ok("Ya tienes la última versión.");
                }
                ctx.set_self_update.set(Some(info));
            },
        );
    }

    pub fn remind_update_later(&self, version: String) {
        let now = js_sys::Date::now() as u64;
        self.update_settings(move |settings| {
            settings.update_remind_version = Some(version);
            // 24 horas.
            settings.update_remind_at = Some(now + 24 * 60 * 60 * 1000);
        });
        self.set_self_update.set(None);
        self.info("Te recordaremos más tarde.");
    }

    pub fn dismiss_update(&self) {
        self.set_self_update.set(None);
    }

    /// Descarga el instalador, verifica SHA-256 y lo ejecuta en silencio.
    pub fn download_and_install_update(&self) {
        let ctx = *self;
        let Some(info) = ctx.self_update.get_untracked() else {
            return;
        };
        if info.asset_url.is_none() {
            if let Some(url) = info.url.clone() {
                ctx.open_url(url);
            } else {
                ctx.error("La release no tiene un instalador disponible.");
            }
            return;
        }
        ctx.begin_busy(
            "PREPARANDO ACTUALIZACIÓN",
            "Descargando el instalador y verificando SHA-256…",
        );
        spawn_local(async move {
            match api::download_self_update().await {
                Ok(info) => {
                    if let Some(error) = info.error.clone() {
                        ctx.end_busy();
                        ctx.error(error);
                        if let Some(url) = info.url.clone() {
                            ctx.open_url(url);
                        }
                        return;
                    }
                    let Some(path) = info.asset_path.clone() else {
                        ctx.end_busy();
                        ctx.error("La descarga no produjo un instalador.");
                        return;
                    };
                    ctx.set_busy.set(Some(Busy {
                        title: "INSTALANDO ACTUALIZACIÓN".to_string(),
                        detail: "El launcher se cerrará y volverá a abrir al terminar.".to_string(),
                        percent: Some(100.0),
                    }));
                    if let Err(error) = api::install_self_update(path).await {
                        ctx.end_busy();
                        ctx.error(error);
                    }
                }
                Err(error) => {
                    ctx.end_busy();
                    ctx.error(error);
                }
            }
        });
    }

    pub fn create_shortcut(&self, id: String) {
        let ctx = *self;
        self.run(
            Some("Creando acceso directo…".to_string()),
            api::create_app_shortcut(id),
            move |created| {
                if created > 0 {
                    ctx.ok("Acceso directo creado en el Escritorio y el menú Inicio.");
                } else {
                    ctx.error("No se pudo crear el acceso directo.");
                }
            },
        );
    }

    pub fn export_diagnostics(&self) {
        let ctx = *self;
        self.run_busy(
            "EXPORTANDO DIAGNÓSTICO",
            "Reuniendo ajustes, apps instaladas y las últimas líneas del registro…",
            api::export_diagnostics(),
            move |path| {
                ctx.ok(format!("Diagnóstico guardado en {path}"));
            },
        );
    }

    pub fn minimize(&self) {
        spawn_local(async {
            let _ = api::window_minimize().await;
        });
    }

    pub fn toggle_maximize(&self) {
        spawn_local(async {
            let _ = api::window_toggle_maximize().await;
        });
    }

    pub fn close_window(&self) {
        spawn_local(async {
            let _ = api::window_close().await;
        });
    }
}
