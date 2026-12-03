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
        self.run(
            Some("Detectando ArtCraft…".to_string()),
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
        self.run(
            None,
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
        self.run(None, api::artcraft_launch(), move |_| {
            ctx.ok("Abriendo ArtCraft…");
        });
    }

    pub fn artcraft_open_app(&self, id: String, name: String) {
        let ctx = *self;
        self.run(None, api::artcraft_open_app(id), move |_| {
            ctx.ok(format!("Abriendo {name}…"));
        });
    }

    pub fn artcraft_open_folder(&self) {
        let ctx = *self;
        self.run(None, api::artcraft_open_folder(), move |_| {
            ctx.info("Carpeta de ArtCraft abierta.");
        });
    }

    pub fn check_self_update(&self) {
        let ctx = *self;
        self.run(None, api::check_self_update(), move |info| {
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
        });
    }

    pub fn install_self_update(&self) {
        let ctx = *self;
        self.run(None, api::install_self_update(), move |_| {
            ctx.info("Abriendo la página de la release…");
        });
    }

    pub fn export_diagnostics(&self) {
        let ctx = *self;
        self.run(None, api::export_diagnostics(), move |path| {
            ctx.ok(format!("Diagnóstico guardado en {path}"));
        });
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
