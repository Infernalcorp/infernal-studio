# Infernal Studio

Launcher monocromo para Windows que **descubre, instala, actualiza, desinstala
y lanza** tus propias aplicaciones desde un catálogo remoto. Incluye una
pestaña de integración de **solo lectura** con ArtCraft.

Todo el código es Rust: backend Tauri + interfaz Leptos compilada a WebAssembly,
con crates compartidos para el contrato del catálogo y el motor de instalación.

```text
┌──────────────────────────────────────────────┐
│ INFERNAL STUDIO · APP HUB                    │
│ ◆ INFERNAL 04   ◇ ARTCRAFT                   │
├──────────────────────────────────────────────┤
│ [ TODAS ][ INSTALADAS ][ ACTUALIZABLES ]     │
│  ┌──────────┐  ┌──────────┐  ┌──────────┐    │
│  │  ◇ APP   │  │  ◇ APP   │  │  ◇ APP   │    │
│  │ INSTALAR │  │ ACTUALIZAR│ │  ABRIR   │    │
│  └──────────┘  └──────────┘  └──────────┘    │
└──────────────────────────────────────────────┘
```

## Qué hace

- **Catálogo remoto** con múltiples fuentes, prioridad, ETag y caché offline.
- **Instalación atómica y versionada** en
  `%LOCALAPPDATA%\InfernalStudio\apps\<id>\<versión>\`.
- **Descarga verificada**: SHA-256 obligatorio, límites de tamaño y extracción
  ZIP segura (sin rutas absolutas ni `..`).
- **Actualizaciones**: comparación SemVer, actualización individual o de todo,
  progreso en vivo y cancelación.
- **Rollback** a cualquier versión instalada y **desinstalación** por versión.
- **Lanzamiento** de la versión activa, cierre controlado y apertura de carpetas.
- **Ajustes persistentes**: fuentes, intervalo de comprobación, versiones
  conservadas, notificaciones, movimiento reducido y cierre a la bandeja.
- **ArtCraft**: detección local por registro y sistema de archivos, apertura
  externa de su launcher y de sus apps. Nunca modifica su instalación,
  registro, firmas ni actualizador.
- **Bandeja del sistema**, instancia única y auto-comprobación periódica.
- **Auto-update del launcher** por GitHub Releases: comprueba la última release
  y abre la página de descarga.

## Mapa del repositorio

```text
launcher/
  src-tauri/           Backend Tauri: estado, catálogo, hub, comandos, ArtCraft
  ui/                  Interfaz Leptos (CSR → WASM) y sistema visual monocromo
shared/
  infernal-protocol    Contrato del catálogo y manifiestos (sin Tauri)
  infernal-hub         Descarga, verificación, instalación y desinstalación
  infernal-cli         CLI `infernal` para catálogo y hub
catalog/catalog.json   Catálogo incrustado de respaldo (vacío)
assets/logos/          Logos ASCII de ejemplo y guía
docs/                  Arquitectura, catálogo, roadmap
installer/             Distribución y empaquetado
```

## Requisitos

- Windows 10/11 x64 con WebView2.
- Rust estable (`rust-toolchain.toml` fija `stable`; cada equipo elige MSVC o GNU).
- [Trunk](https://trunkrs.dev/): `cargo install trunk --locked`.
- Node.js solo si usas la CLI de Tauri (`npx @tauri-apps/cli@2`).
- Para releases, MSVC Build Tools (recomendado). GNU/MinGW funciona con las
  notas de abajo.

## Desarrollo

```powershell
# Backend + interfaz en caliente
cd launcher
npx --yes @tauri-apps/cli@2 dev

# Interfaz sola
cd launcher/ui
trunk serve
```

### Build en Windows con GNU

En esta máquina MSVC no tiene `link.exe`, así que se usa el toolchain GNU con
un override local (no se fija en el repositorio; CI usa MSVC):

```powershell
rustup override set stable-x86_64-pc-windows-gnu
```

`windres` falla si `CARGO_TARGET_DIR` contiene espacios (esta ruta de OneDrive
los tiene). Usa una carpeta temporal sin espacios:

```powershell
$env:PATH = "$env:USERPROFILE\w64devkit\bin;$env:USERPROFILE\.cargo\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "$env:TEMP\opencode\infernal-target"
```

## Verificación

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p infernal-protocol -p infernal-hub
cargo run -p infernal-cli -- catalog check catalog/catalog.json
cargo check --manifest-path launcher/ui/Cargo.toml --target wasm32-unknown-unknown
```

## Publicar una app

Consulta [docs/catalog.md](docs/catalog.md). El flujo resumido:

```powershell
# 1. Genera el ZIP de tu app y súbelo a GitHub Releases.
# 2. Añádelo al catálogo (calcula SHA-256 y tamaño automáticamente):
cargo run -p infernal-cli -- catalog add `
  --catalog catalog/catalog.json `
  --id mi-app `
  --name "Mi App" `
  --version 1.0.0 `
  --description "Qué hace mi app." `
  --repo "https://github.com/usuario/mi-app" `
  --entrypoint "MiApp.exe" `
  --zip "dist/mi-app-1.0.0-windows-x64.zip" `
  --url "https://github.com/usuario/mi-app/releases/download/v1.0.0/mi-app-1.0.0-windows-x64.zip" `
  --logo-file assets/logos/mi-app.txt
```

El launcher descubre la nueva entrada en la siguiente comprobación.

## Empaquetado

```powershell
cd launcher
npx --yes @tauri-apps/cli@2 build
```

Genera el instalador NSIS en
`launcher/src-tauri/target/release/bundle/nsis/`. Los artefactos firmados y la
publicación automática se documentan en [installer/README.md](installer/README.md).

## Licencia

MIT para el código propio. JetBrains Mono, Space Grotesk e iconos conservan sus
licencias.
