# Infernal Studio

Monorepo del ecosistema **Infernal Studio**. Todo el código de aplicación es
Rust: launcher Tauri + Leptos, app Tauri + Leptos y crates compartidos sin
Python.

![Launcher de Infernal Studio](docs/screenshots/launcher.png)

![ASCII Video Studio con una imagen convertida](docs/screenshots/ascii-video.png)

## Mapa

```text
launcher/              Infernal Studio (hub)
apps/ascii-video/      ASCII Video Studio
shared/
  infernal-protocol    Contrato del catálogo y manifiestos
  infernal-convert     Imagen/frame → ASCII → TXT/HTML/PNG
  infernal-media       Entrada de medios
  infernal-hub         Descarga, checksum, instalación y desinstalación
  infernal-cli         Conversión y administración headless
catalog/               Catálogo publicado
assets/logos/          Logos en arte ASCII
docs/                  Arquitectura, catálogo, roadmap
installer/             Distribución y empaquetado
```

## Estado actual

- Launcher monocromo con sigilo ASCII, catálogo embebido de 7 apps, búsqueda,
  vistas de cuadrícula/lista, paneles de notificaciones/ajustes/detalle y
  controles de ventana nativos.
- Conversor de imágenes a ASCII con presets, ancho, inversión, salida TXT,
  HTML y PNG rasterizado con JetBrains Mono.
- Hub funcional: descarga, verificación SHA-256, extracción ZIP segura,
  instalación versionada, listado, lanzamiento y desinstalación.
- Catálogo de demostración validado por `infernal-protocol`.
- CI y workflow de release preparados.

Vídeo, presets de reproducción en bucle y exportación de vídeo son la
siguiente fase (FFmpeg sidecar). La app ya comparte el motor de conversión que
usará para frames.

## Requisitos

- Rust estable (`rust-toolchain.toml` fija GNU en esta máquina).
- Node.js solo para la CLI de Tauri.
- Trunk: `cargo install trunk --locked`.
- WebView2 (Windows 11 lo incluye).
- MSVC Build Tools para releases; GNU/MinGW funciona con las notas de abajo.

## Comandos

```powershell
# Tests de los crates compartidos
cargo test -p infernal-protocol -p infernal-convert -p infernal-media -p infernal-hub

# Catálogo
cargo run -p infernal-cli -- catalog check catalog/catalog.json

# Imagen → ASCII
cargo run -p infernal-cli -- convert tests/golden/test-card.png --out out/test-card.png
cargo run -p infernal-cli -- convert tests/golden/test-card.png --out out/test-card.txt --format txt

# Hub
cargo run -p infernal-cli -- hub install --catalog catalog/catalog.json --id ascii-video --zip app.zip --root data/apps
cargo run -p infernal-cli -- hub list --root data/apps
cargo run -p infernal-cli -- hub launch --root data/apps ascii-video
cargo run -p infernal-cli -- hub uninstall --root data/apps ascii-video

# Launcher
cd launcher
npx --yes @tauri-apps/cli@2 dev

# ASCII Video Studio
cd apps/ascii-video
npx --yes @tauri-apps/cli@2 dev
```

## Build en Windows con GNU

`windres` falla si `CARGO_TARGET_DIR` contiene espacios (esta ruta de OneDrive
los tiene). Usa una carpeta temporal sin espacios:

```powershell
$env:PATH = "$env:USERPROFILE\w64devkit\bin;$env:USERPROFILE\.cargo\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "$env:TEMP\opencode\infernal-target"
```

En CI y para distribución se usa MSVC, que evita esa limitación.

## Licencia

MIT para el código propio. JetBrains Mono, Space Grotesk, iconos y FFmpeg
conservan sus licencias.
