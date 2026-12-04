//! Integración de ventana de ArtCraft dentro del launcher.
//!
//! Es opcional y reversible: se toma la ventana de ArtCraft, se reparenta como
//! hija del área de contenido y, al salir, se devuelve a su estado normal.
//! Nunca se escribe en sus archivos ni en su registro.

#![cfg(target_os = "windows")]

use std::path::Path;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};
use windows::core::BOOL;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetParent, GetWindow, GetWindowLongPtrW, GetWindowRect,
    GetWindowTextLengthW, GetWindowThreadProcessId, IsWindow, IsWindowVisible, MoveWindow,
    SetParent, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWL_STYLE, GW_OWNER, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_RESTORE, SW_SHOW,
    WS_CHILD, WS_VISIBLE,
};

use crate::state::AppState;
use crate::util;

#[derive(Clone, Copy)]
pub struct Embedded {
    hwnd: isize,
    style: isize,
    rect: [i32; 4],
}

impl Embedded {
    fn handle(self) -> HWND {
        HWND(self.hwnd as *mut core::ffi::c_void)
    }
}

/// Reparenta (o recoloca) la ventana de ArtCraft en las coordenadas indicadas,
/// en píxeles físicos relativos al área de cliente del launcher.
pub fn attach(app: &AppHandle, bounds: (i32, i32, i32, i32)) -> Result<(), String> {
    if let Some(current) = *app.state::<AppState>().embedded.lock().unwrap() {
        place(current.handle(), bounds);
        return Ok(());
    }

    let snapshot = crate::artcraft::ensure(app, true);
    let launcher = snapshot
        .launcher
        .ok_or_else(|| "No se ha detectado el ejecutable de ArtCraft.".to_string())?;

    let mut hwnd = find_window(Path::new(&launcher));
    if hwnd.is_none() {
        util::spawn_executable(Path::new(&launcher))
            .map_err(|error| format!("No se pudo abrir ArtCraft: {error}"))?;
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline {
            hwnd = find_window(Path::new(&launcher));
            if hwnd.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    let hwnd = hwnd.ok_or_else(|| {
        "ArtCraft no ha abierto una ventana a tiempo. Prueba a abrirlo normalmente.".to_string()
    })?;

    let main = app
        .get_webview_window("main")
        .and_then(|window| window.hwnd().ok())
        .ok_or_else(|| "No se pudo obtener la ventana del launcher.".to_string())?;

    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let mut original = RECT::default();
        let _ = GetWindowRect(hwnd, &mut original);
        let rect = [
            original.left,
            original.top,
            (original.right - original.left).max(0),
            (original.bottom - original.top).max(0),
        ];
        let child_style = WS_CHILD.0 as isize
            | WS_VISIBLE.0 as isize
            | 0x0200_0000 // WS_CLIPCHILDREN
            | 0x0400_0000; // WS_CLIPSIBLINGS
        let _ = SetWindowLongPtrW(hwnd, GWL_STYLE, child_style);
        // Se ignora el resultado: SetParent devuelve NULL (y error) cuando la
        // ventana todavía no tenía padre, aunque el cambio sí se aplica.
        let _ = SetParent(hwnd, Some(main));
        let parented = matches!(GetParent(hwnd), Ok(parent) if parent == main);
        if !parented {
            let _ = SetParent(hwnd, None);
            let _ = SetWindowLongPtrW(hwnd, GWL_STYLE, style);
            return Err(
                "Windows no permitió incrustar la ventana de ArtCraft. Prueba a abrirlo normalmente."
                    .to_string(),
            );
        }
        place(hwnd, bounds);
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED
                | SWP_NOACTIVATE
                | SWP_NOMOVE
                | SWP_NOSIZE
                | SWP_NOZORDER
                | SWP_SHOWWINDOW,
        );
        let _ = ShowWindow(hwnd, SW_SHOW);
        *app.state::<AppState>().embedded.lock().unwrap() = Some(Embedded {
            hwnd: hwnd.0 as isize,
            style,
            rect,
        });
    }
    Ok(())
}

pub fn resize(app: &AppHandle, bounds: (i32, i32, i32, i32)) -> Result<(), String> {
    if let Some(current) = *app.state::<AppState>().embedded.lock().unwrap() {
        place(current.handle(), bounds);
    }
    Ok(())
}

/// Devuelve ArtCraft a una ventana normal, fuera del launcher.
pub fn detach(app: &AppHandle) {
    let current = app.state::<AppState>().embedded.lock().unwrap().take();
    let Some(current) = current else {
        return;
    };
    let hwnd = current.handle();
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() {
            return;
        }
        let _ = SetParent(hwnd, None);
        let _ = SetWindowLongPtrW(hwnd, GWL_STYLE, current.style);
        let [mut x, mut y, mut width, mut height] = current.rect;
        if width < 200 || height < 120 {
            x = 120;
            y = 90;
            width = 1280;
            height = 860;
        }
        if x <= -30_000 || y <= -30_000 {
            x = 120;
            y = 90;
        }
        let _ = SetWindowPos(
            hwnd,
            None,
            x,
            y,
            width,
            height,
            SWP_FRAMECHANGED | SWP_NOZORDER | SWP_SHOWWINDOW,
        );
        let _ = ShowWindow(hwnd, SW_RESTORE);
    }
}

fn place(hwnd: HWND, bounds: (i32, i32, i32, i32)) {
    let (x, y, width, height) = bounds;
    if width < 40 || height < 40 {
        return;
    }
    unsafe {
        let _ = MoveWindow(hwnd, x, y, width, height, true);
    }
}

#[derive(Clone, Copy)]
struct Sighting {
    hwnd: HWND,
    visible: bool,
    area: i64,
    titled: bool,
}

fn find_window(launcher: &Path) -> Option<HWND> {
    let mut sightings: Vec<Sighting> = Vec::new();
    let pointer = &mut sightings as *mut Vec<Sighting> as isize;
    unsafe {
        let _ = EnumWindows(Some(collect_window), LPARAM(pointer));
    }

    let matches: Vec<Sighting> = sightings
        .into_iter()
        .filter(|sighting| window_matches_process(sighting.hwnd, launcher))
        .collect();
    matches
        .iter()
        .find(|sighting| sighting.visible && sighting.titled && sighting.area > 40_000)
        .or_else(|| {
            matches
                .iter()
                .find(|sighting| sighting.visible && sighting.area > 10_000)
        })
        .or_else(|| matches.iter().find(|sighting| sighting.visible))
        .or_else(|| {
            matches
                .iter()
                .find(|sighting| sighting.titled && sighting.area > 40_000)
        })
        .or_else(|| matches.iter().find(|sighting| sighting.titled))
        .or_else(|| matches.first())
        .map(|sighting| sighting.hwnd)
}

unsafe extern "system" fn collect_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let sightings = &mut *(lparam.0 as *mut Vec<Sighting>);
    if GetWindow(hwnd, GW_OWNER).is_ok() {
        return true.into();
    }
    // La ventana de la bandeja (tray_icon_app) no es la interfaz de la app.
    if window_class(hwnd).eq_ignore_ascii_case("tray_icon_app") {
        return true.into();
    }
    let mut rect = RECT::default();
    if GetWindowRect(hwnd, &mut rect).is_err() {
        return true.into();
    }
    let width = (rect.right - rect.left).max(0) as i64;
    let height = (rect.bottom - rect.top).max(0) as i64;
    if width < 200 || height < 120 {
        return true.into();
    }
    sightings.push(Sighting {
        hwnd,
        visible: IsWindowVisible(hwnd).as_bool(),
        area: width * height,
        titled: GetWindowTextLengthW(hwnd) > 0,
    });
    true.into()
}

fn window_class(hwnd: HWND) -> String {
    let mut buffer = [0u16; 256];
    let length = unsafe { GetClassNameW(hwnd, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..length.min(buffer.len())])
}

fn window_matches_process(hwnd: HWND, launcher: &Path) -> bool {
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == 0 {
        return false;
    }
    process_image(pid)
        .map(|image| image.eq_ignore_ascii_case(&launcher.to_string_lossy()))
        .unwrap_or(false)
}

fn process_image(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 1024];
        let mut size = buffer.len() as u32;
        let result = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buffer.as_mut_ptr()),
            &mut size,
        );
        let _ = CloseHandle(handle);
        result.ok()?;
        Some(String::from_utf16_lossy(&buffer[..size as usize]))
    }
}
