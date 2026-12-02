//! Shim local para compilar recursos de Tauri con GNU windres.
//!
//! `embed-resource` 3.0.12 pasa `-C` a windres; la versión GNU de w64devkit
//! espera `-c` (minúscula). Este shim mantiene el build reproducible en
//! Windows sin Visual Studio, hasta que el ecosistema Tauri use MSVC.
//!
//! Uso: compilar con rustc y poner el ejecutable delante de windres en PATH.

use std::process::Command;

fn main() {
    let real = std::env::var("REAL_WINDRES").unwrap_or_else(|_| {
        let home = std::env::var("USERPROFILE").unwrap_or_default();
        format!(r"{home}\w64devkit\bin\windres.exe")
    });
    let args: Vec<String> = std::env::args()
        .skip(1)
        .map(|arg| if arg == "-C" { "-c".to_string() } else { arg })
        .collect();
    let status = Command::new(real)
        .args(args)
        .status()
        .expect("no se pudo ejecutar windres real");
    std::process::exit(status.code().unwrap_or(1));
}
