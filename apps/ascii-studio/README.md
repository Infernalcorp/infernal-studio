# ASCII Studio 3.0

Editor profesional de imagen en arte ASCII, dentro de la suite **Infernal Studio**.
Está escrito en Rust: motor de conversión, celdas, capas, selecciones, historial y
exportadores; la interfaz es Leptos (CSR → WebAssembly) sobre Canvas2D, sin
dependencias de Python.

## Capturas

| Inicio | Importación | Editor |
| --- | --- | --- |
| ![Inicio](docs/welcome.png) | ![Importar](docs/import.png) | ![Editor](docs/editor.png) |

## Qué incluye esta versión

- **Shell de edición**: barra de menús, barra de opciones contextual, caja de
  herramientas, mesa de trabajo con zoom/pan, reglas, pestañas y paneles de
  capas, ajustes, historial y exportación.
- **Motor calibrado**: cada glifo se rasteriza con la fuente real, se mide su
  tinta y se ordena por cobertura. Modos *shape match* (correlación normalizada),
  tonos, bloques 2×2, braille 2×4 y bordes Sobel; dithering Floyd–Steinberg y
  Bayer; ajustes de brillo, contraste, saturación y gamma.
- **Color**: original, monocromo, paletas (Infernal, fósforo, ámbar, CGA, C64,
  hielo, papel), duotono y fósforo verde.
- **Selección inteligente**: rectangular, lazo, varita mágica por color con
  tolerancia, selección de objeto con parada en contornos, suavizado, modos
  reemplazar/añadir/restar/intersecar, quitar fondo y seleccionar fondo.
- **Capas**: orden, visibilidad, bloqueo, opacidad, siete modos de mezcla,
  duplicar, fusionar, aplanar y miniaturas SVG en vivo.
- **Herramientas**: mover, lápiz de caracteres, borrador, relleno, degradado,
  texto multilínea, formas, cuentagotas, mano y zoom; atajos tipo Photoshop.
- **Exportación**: PNG a 1×–6×, TXT, HTML coloreado, SVG, ANSI y proyecto
  `.ascs.json`; en escritorio el guardado usa el diálogo nativo de Windows.

## Cómo se usa

1. Abre un PNG/JPG/WebP con **Archivo → Abrir imagen** o arrástralo a la mesa.
2. Ajusta columnas, glifos, modo, dithering y color en la vista previa.
3. Pulsa **Nuevo documento** para reemplazar el lienzo o **Colocar como capa**.
4. Edita con las herramientas y exporta desde el panel **Exportar**.

### Atajos

`V` mover · `B` lápiz · `E` borrador · `G` relleno · `R` degradado · `T` texto ·
`U` formas · `M` selección · `L` lazo · `W` varita · `O` objeto · `I` cuentagotas ·
`H` mano · `Z` zoom · `Espacio`+arrastrar para mover la vista · rueda para zoom ·
`Ctrl+Z`/`Ctrl+Y` deshacer/rehacer · `Ctrl+A`/`Ctrl+D` seleccionar/deseleccionar ·
`Ctrl+Shift+N` nueva capa · `Ctrl+J` duplicar · `Ctrl+M` fusionar · `Supr` borrar.

## Desarrollo

```powershell
# Interfaz en el navegador
cd apps/ascii-studio/ui
trunk serve

# Aplicación de escritorio
cd apps/ascii-studio
npx --yes @tauri-apps/cli@2 dev

# Build de producción (UI + Tauri)
cd apps/ascii-studio/ui
trunk build --release
cd ../..
cargo build -p ascii-studio --features custom-protocol --release
```

El build de escritorio embebe `ui/dist`; no necesita servidor en producción.
El ejecutable queda en `target/release/ascii-studio.exe` (o en el directorio de
`CARGO_TARGET_DIR` si está definido).

## Arquitectura

```text
ui/src/model.rs      Celdas, capas, selección e historial
ui/src/engine.rs     Glifos calibrados, conversión, selección y ajustes
ui/src/editor.rs     Estado central, vista, importación y portapapeles
ui/src/tools.rs      Herramientas y eventos de puntero
ui/src/render.rs     Canvas: damero, capas, reglas, selección y export
ui/src/io.rs         Carga de imagen/proyecto y exportadores
ui/src/actions.rs    Comandos de menú y atajos
ui/src/components/   Shell, menús, paneles, modales y mesa de trabajo
src-tauri/src/main.rs  Shell Tauri y guardado nativo
```

## Alcance y siguiente fase

La 3.0 es la base de **imagen**. La 3.1 añade vídeo: decodificación con un
sidecar de ffmpeg, timeline de frames, claves de transformación, onion skin y
export MP4/GIF/WebM con audio. La 3.2 sumará editor de glifos y efectos no
destructivos. El proyecto anterior en Python queda como referencia histórica.
