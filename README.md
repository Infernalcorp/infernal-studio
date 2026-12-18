# Infernal Studio

<p align="center">
  <img src="docs/assets/sigil.png" alt="Sigilo de Infernal Studio" width="140" />
</p>

<p align="center">
  <a href="https://github.com/Infernalcorp/infernal-studio/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/Infernalcorp/infernal-studio?label=release&color=black&labelColor=white"></a>
  <a href="https://github.com/Infernalcorp/infernal-studio/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/Infernalcorp/infernal-studio/ci.yml?label=CI&color=black&labelColor=white"></a>
  <img alt="Rust" src="https://img.shields.io/badge/rust-stable-black?labelColor=white">
  <img alt="License" src="https://img.shields.io/badge/license-MIT-black?labelColor=white">
</p>

<p align="center">
  <strong>Launcher monocromo para Windows que descubre, instala, actualiza y lanza tus aplicaciones.</strong><br>
  Backend Tauri + interfaz Leptos (WebAssembly). Todo el código es Rust.
</p>

![Infernal Studio](docs/assets/launcher-home.png)

## Qué es

Infernal Studio es el punto de entrada de la suite: un único launcher que lee
un catálogo remoto, instala cada app en su propia carpeta versionada y mantiene
todo actualizado. La identidad visual es deliberadamente monocroma, con arte
ASCII y una estética de terminal.

Incluye dos pestañas fijas: el catálogo **INFERNAL** y **MIS APPS**, el centro
donde viven tus ejecutables locales. Añadir una app es igual para todas: eliges
su `.exe` y aparece como una tarjeta más. Si su nombre o ejecutable coincide con
una fuente conocida, el launcher detecta la versión nueva; si puede descargarla,
la actualiza; si depende de la propia app, solo te avisa y se actualiza al
abrirla.

La pestaña **INFERNAL** muestra únicamente las apps publicadas por Infernal
Studio (como ASCII Studio 4.1.2); tus apps viven en MIS APPS, sin mezclarse.

La suite incluye **ASCII Studio 4.1.2**, un editor profesional de imagen, vídeo
y animación en arte ASCII con motor shape-match, capas, selecciones inteligentes
y exportación para terminal, web e impresión. Se instala y actualiza desde este
mismo launcher.

## Capturas

| Vista principal | MIS APPS | Aviso de versión |
| --- | --- | --- |
| ![Catálogo](docs/assets/launcher-home.png) | ![Mis Apps](docs/assets/launcher-apps.png) | ![Aviso de versión](docs/assets/launcher-app-update.png) |

| Actualización | Pantalla de carga | Ajustes |
| --- | --- | --- |
| ![Actualización](docs/assets/launcher-update.png) | ![Carga](docs/assets/launcher-loading.png) | ![Ajustes](docs/assets/launcher-settings.png) |

| Onboarding |
| --- |
| ![Onboarding](docs/assets/launcher-onboarding.png) |

## Características

- **Catálogo remoto** con múltiples fuentes, prioridad, ETag y caché offline.
- **Instalación atómica y versionada** en
  `%LOCALAPPDATA%\InfernalStudio\apps\<id>\<versión>\`.
- **Descarga verificada**: SHA-256 obligatorio, límite de tamaño y extracción
  ZIP segura (sin rutas absolutas ni `..`).
- **Actualizaciones**: comparación SemVer, actualización individual o de todo,
  progreso en vivo y cancelación.
- **Rollback** a cualquier versión instalada y **desinstalación** por versión.
- **Auto-update del launcher**: comprueba GitHub Releases, descarga el
  instalador oficial, verifica su SHA-256 y se actualiza en silencio.
- **Pantallas de carga minimalistas** con texto `CARGANDO` y efecto de
  decodificación; sin barras ni paneles.
- **Mis Apps**: añade cualquier `.exe`, `.bat` o `.cmd`, organízalo en secciones
  propias y arrastra las tarjetas entre ellas. El icono real del ejecutable tiñe
  la tarjeta con su color predominante.
- **Avisos de versión nueva**: si una app coincide con una fuente conocida, la
  tarjeta muestra la versión nueva. Las que el launcher puede descargar se
  actualizan con un botón; las que se actualizan al abrirse solo se avisan (una
  vez por versión) y se actualizan al lanzarlas.
- **Colores configurables**: activa o desactiva el tinte por app; desactivado,
  la iluminación del hover se mantiene en blanco y los iconos en monocromo.
- **Accesos directos**: al instalar se crean en el Escritorio y el Menú Inicio
  (aparecen en la búsqueda de Windows) y abren la app a través del launcher,
  con comprobación de actualizaciones.
- **Iconos Lucide** embebidos como SVG monocromo, sin dependencias de red.
- **Ajustes persistentes**: fuentes, intervalos, versiones conservadas,
  notificaciones, movimiento reducido y cierre a la bandeja.
- **Bandeja del sistema**, instancia única y comprobaciones periódicas.

## Instalación

1. Descarga el instalador desde
   [Releases](https://github.com/Infernalcorp/infernal-studio/releases/latest).
2. Ejecuta `Infernal.Studio_<versión>_x64-setup.exe`.
3. El instalador crea el acceso directo en el escritorio y en el menú de inicio
   (instalación por usuario, sin administrador).

La primera vez el catálogo está vacío: añade una fuente o publica tu primera
app con `infernal-cli catalog add`.

## Desarrollo

Requisitos: Windows 10/11 x64 con WebView2, Rust estable y
[Trunk](https://trunkrs.dev/) (`cargo install trunk --locked`). Node.js solo
para la CLI de Tauri.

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
cargo test -p infernal-launcher -p infernal-protocol -p infernal-hub
cargo run -p infernal-cli -- catalog check catalog/catalog.json
cargo check --manifest-path launcher/ui/Cargo.toml --target wasm32-unknown-unknown
cargo clippy --manifest-path launcher/ui/Cargo.toml --target wasm32-unknown-unknown -- -D warnings
```

## Publicar una app

Consulta [docs/catalog.md](docs/catalog.md) para el catálogo y
[docs/nueva-app.md](docs/nueva-app.md) para crear una app en su propio
repositorio con la [plantilla de release](docs/templates/release-app.yml). El
flujo resumido para añadir una entrada ya publicada:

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

## Empaquetado y release

```powershell
cd launcher
npx --yes @tauri-apps/cli@2 build
```

El workflow `.github/workflows/release-launcher.yml` se dispara al empujar una
etiqueta `launcher-vX.Y.Z`, compila el instalador NSIS, publica el
`SHA256SUMS.txt` y crea la release. El auto-update del launcher consume esos
mismos assets.

## Estructura

```text
launcher/
  src-tauri/           Backend Tauri: estado, catálogo, hub, comandos y versiones
  ui/                  Interfaz Leptos (CSR → WASM), iconos y sistema visual
apps/
  ascii-studio/        Editor de imagen ASCII (Tauri + Leptos + motor Rust)
    ui/                Interfaz y motor wasm
    src-tauri/         Shell de escritorio y guardado nativo
shared/
  infernal-protocol    Contrato del catálogo y manifiestos (sin Tauri)
  infernal-hub         Descarga, verificación, instalación y desinstalación
  infernal-cli         CLI `infernal` para catálogo y hub
catalog/catalog.json   Catálogo público e incrustado
assets/logos/          Logos ASCII de ejemplo y guía
docs/                  Arquitectura, catálogo, roadmap y capturas
installer/             Distribución y empaquetado
```

## Créditos

- Tipografías: Space Grotesk y JetBrains Mono (SIL Open Font License).
- Iconos: [Lucide](https://lucide.dev) (ISC), embebidos como SVG monocromo.

## Contribuir

Lee [CONTRIBUTING.md](CONTRIBUTING.md). Para vulnerabilidades usa
[SECURITY.md](SECURITY.md). El historial está en [CHANGELOG.md](CHANGELOG.md) y
las licencias de terceros en [THIRD_PARTY.md](THIRD_PARTY.md).

## Licencia

MIT para el código propio. Las tipografías e iconos conservan sus licencias.
