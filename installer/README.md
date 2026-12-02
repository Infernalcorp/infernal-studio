# Instalador y distribución

## Objetivo

Un instalador de Windows que coloque el launcher, registre la app en el menú
Inicio y permita desinstalar sin dejar datos de usuario.

## Artefactos

- `InfernalStudio-Setup-x.y.z.exe` — instalador (NSIS/MSI generado por Tauri).
- `InfernalStudio-x.y.z-portable.zip` — launcher portable.
- `ascii-video-x.y.z-windows-x64.zip` — app instalable desde el hub.

## Flujo

1. El usuario instala el launcher.
2. El launcher descarga `catalog/catalog.json`.
3. Al pulsar una app, descarga el ZIP de GitHub Releases, verifica SHA-256 y lo
   instala en `%LOCALAPPDATA%\InfernalStudio\apps\<id>\<version>\`.
4. Al desinstalar, se eliminan binarios y datos de la app; las preferencias del
   usuario se conservan salvo que marque “borrar datos”.

## Estado

La lógica de instalación/desinstalación ya vive en `shared/infernal-hub`. El
empaquetado NSIS/MSI se activa en la fase de release, cuando existan los
binarios firmados. `bundle.active` está desactivado en los `tauri.conf.json`
de desarrollo para no requerir iconos de bundle en cada `cargo check`.

## Requisitos de build

- Windows 10/11 x64.
- WebView2.
- Rust estable.
- Node.js solo para la CLI de Tauri.
- Trunk.
- MSVC Build Tools para releases (recomendado); GNU funciona con
  `CARGO_TARGET_DIR` sin espacios.
