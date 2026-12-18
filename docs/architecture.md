# Arquitectura

## Decisión vigente

Monorepo Rust con un launcher Tauri + Leptos y crates compartidos sin Tauri:

```text
launcher/
  src-tauri/          Shell Tauri: ventana, bandeja, estado, comandos
    src/model.rs      DTOs del puente (Settings, Snapshot, JobInfo…)
    src/paths.rs      Rutas bajo %LOCALAPPDATA%\InfernalStudio
    src/state.rs      Estado en memoria, persistencia y snapshots
    src/catalog.rs    Fusión de fuentes, ETag, fallback y auto-checker
    src/artcraft_catalog.rs  Fuente de versiones (solo lectura, sin instalar)
    src/fileinfo.rs   Versión de un ejecutable de Windows
    src/updates.rs    Emparejamiento y cálculo de actualizaciones
    src/commands.rs   Comandos `invoke` y trabajos de instalación
  ui/                 Interfaz Leptos CSR → WASM
    src/api.rs        Puente tipado con `window.__TAURI__`
    src/ctx.rs        Señales y acciones compartidas
    src/components.rs Componentes visuales
    src/icons.rs      Iconos Lucide embebidos (SVG monocromo)
shared/
  infernal-protocol   Contrato de catálogo y manifiestos
  infernal-hub        Red, checksum, ZIP, instalación y desinstalación
  infernal-cli        Herramienta `infernal`
catalog/              Catálogo publicado
assets/logos/         Logos ASCII (fuente)
```

## Límites

- `infernal-protocol` no depende de Tauri, red ni interfaz.
- `infernal-hub` es la única capa que descarga, verifica y escribe instalaciones.
- La interfaz no toca el sistema de archivos: solo invoca comandos tipados.
- El catálogo externo de ArtCraft se usa únicamente como fuente de versiones; el
  launcher no descarga ni instala sus paquetes.
- El launcher no conoce el interior de las apps: solo manifiestos y entrypoints.

## Flujo de datos

1. La interfaz pide `snapshot` al arrancar.
2. El backend combina catálogo remoto, catálogo embebido, caché local, apps
   instaladas, trabajos activos, notificaciones y versiones de apps locales.
3. Cada mutación emite `snapshot://changed`; el progreso de instalación emite
   `job://updated`.
4. La interfaz reemplaza el snapshot y vuelve a renderizar de forma reactiva.

## Catálogo

- Fuentes configurables con `id`, `url`, `channel`, `enabled` y `priority`.
- Las fuentes se consultan con ETag condicional y se guardan en caché.
- La fusión es por `id`; gana la fuente de mayor prioridad.
- Si todas las fuentes fallan, se usa la última caché válida y el snapshot se
  marca como `offline`.
- El catálogo embebido del repositorio es el respaldo offline.
- Cada manifiesto puede declarar `icon` (clave de icono integrado). La interfaz
  lo resuelve a un SVG local y cae al rombo genérico si la clave es desconocida.

## Instalación

Las apps viven en `%LOCALAPPDATA%\InfernalStudio\apps\<id>\<versión>\`:

1. El ZIP se descarga a `downloads/` con progreso y cancelación.
2. Se verifica el SHA-256 y los límites de tamaño.
3. Se extrae en `.staging-<versión>-<pid>` con `enclosed_name`.
4. Se valida el `entrypoint` y se publica con `rename` atómico.
5. Se escribe `install.json` y se actualiza la versión activa.
6. Se crean/refrescan los accesos directos de Escritorio y Menú Inicio.
7. Las versiones antiguas se podan según `keep_versions`, nunca la activa.

Un fallo no deja una versión a medias. Las instalaciones se serializan con un
lock de escritura.

## Actualizaciones y rollback

- `update_available` compara SemVer entre catálogo e instalación.
- La instalación o actualización elige el manifiesto del canal de la app
  instalada (o el canal de Ajustes en una instalación nueva).
- Una app en ejecución no se actualiza a escondidas: el backend devuelve un
  error claro y la interfaz ofrece «Cerrar y actualizar», que la cierra (PID
  conocido o `tasklist` si se abrió fuera del launcher), espera a que termine,
  instala y la reabre. Si la instalación falla, se abre la versión anterior.
- `auto_update` (Ajustes, apagado por defecto) instala las versiones nuevas al
  comprobar el catálogo. Cada `(app, versión)` se intenta una sola vez por
  sesión, nunca interrumpe una app abierta y respeta las versiones fijadas.
- `update_on_launch` (Ajustes, encendido por defecto) hace que el acceso directo
  actualice antes de abrir si el catálogo en caché ya conoce una versión nueva.
- «Actualizar todo» omite las apps abiertas y avisa mediante notificación.
- Un rollback guarda `rollback.json` con la versión elegida; mientras siga
  activa, la app queda «FIJADA» y las actualizaciones automáticas la respetan.
  Una actualización manual la desfija.
- Si el catálogo publica otro build con el mismo número de versión (SHA-256 o
  tamaño distintos), la tarjeta ofrece **REPARAR**: descarga y verifica el ZIP
  nuevo, lo extrae en staging y sustituye la carpeta de la versión conservando
  la anterior como respaldo hasta que la nueva queda escrita.
- Solo puede haber un trabajo de instalación/actualización por app a la vez.
- Desinstalar elimina una versión concreta o la app completa.

Ideas adaptadas de craft-launcher (MIT, https://github.com/storytold/craft-launcher):
comprobación de app en ejecución antes de actualizar, deduplicación de intentos
de auto-actualización por `(app, versión)` y fijación de la versión elegida por
el usuario. La implementación es código propio.

## Copias instaladas fuera del launcher

- Al arrancar (y tras cada comprobación del catálogo) el launcher lee las
  entradas de «Aplicaciones instaladas» del usuario actual
  (`HKCU\...\Uninstall`) y empareja por nombre con las apps del catálogo.
  El resultado se guarda en el snapshot como `external_apps`.
- Si aparece una copia externa, la vista de catálogo muestra un aviso con dos
  acciones: **ADOPTAR** (retira la copia externa con su desinstalador oficial en
  modo silencioso e instala/actualiza la app con el launcher) o **QUITAR COPIA
  EXTERNA** (solo desinstala la copia ajena; la del launcher no se toca).
- Las copias dentro de la carpeta gestionada por el launcher nunca se marcan
  como externas.

## Apps locales (MIS APPS)

- Se persisten en `custom-apps.json` bajo la carpeta de datos.
- El alta usa el diálogo nativo (`pick_executable`); se aceptan `.exe`, `.bat`
  y `.cmd`.
- El lanzamiento usa `CREATE_NO_WINDOW`, seguimiento de PID y cierre con
  `taskkill`. No se mezclan con el catálogo.
- Al añadir una app se lee su versión del `.exe` y se empareja por nombre o
  ejecutable con las fuentes conocidas.
- Actualizables: la tarjeta ofrece ACTUALIZAR y usa el flujo del catálogo.
- No actualizables desde el launcher: se muestra el aviso de versión nueva, se
  guarda una notificación por versión y la app se actualiza al abrirse.

## Accesos directos

- Al instalar/actualizar se crean `.lnk` en el Escritorio y el Menú Inicio si
  el ajuste `create_shortcuts` está activo.
- El `.lnk` apunta al launcher con `--launch <id>`: la instancia única reenvía
  el argumento y el launcher abre la app, actualizándola antes si el catálogo
  conocido tiene una versión nueva y la app no está fijada.
- Se eliminan al desinstalar; el icono se refresca al cambiar de versión.

## Apps con actualización

- El catálogo oficial de ArtCraft se lee en segundo plano (caché de 6 h) y se
  usa solo para conocer la última versión de cada app.
- No se descarga ni ejecuta ningún MSI de ArtCraft. Si hay versión nueva, se
  avisa una vez y la app se actualiza al abrirse.
- Las apps que coinciden con un catálogo de Infernal Studio o del usuario sí se
  actualizan desde el launcher con el flujo normal.

## Repositorios

- Este repositorio contiene el launcher, el catálogo central y los crates
  compartidos (`infernal-protocol`, `infernal-hub`, `infernal-cli`). Nunca
  compila ni publica apps.
- Cada app vive en su propio repositorio y se publica con tags `<id>-v*`.
  El workflow de la app crea la release y actualiza `catalog/catalog.json`
  (y `catalog.json.sig`) mediante los secrets `CATALOG_TOKEN` y
  `CATALOG_SIGNING_KEY`; sin ellos la release falla antes de publicar.
- El launcher sigue publicándose desde este repositorio con tags `launcher-v*`.
- Guía paso a paso y plantilla de workflow: [`nueva-app.md`](nueva-app.md) y
  [`templates/release-app.yml`](templates/release-app.yml).

## ASCII Studio

- Vive en su propio repositorio `Infernalcorp/Ascii-studio` (el código Tauri
  está en la raíz: `ui/` + `src-tauri/`). Se distribuye con releases
  `ascii-studio-v*` y actualiza el catálogo central automáticamente.
- La 3.5 añade el timeline de vídeo (clips, cortes, trims, snap) y la 3.6 los
  keyframes de transformación por clip (escala no uniforme, rotación, shear,
  alfa) aplicados al ASCII de forma no destructiva. La 3.7 suma máscaras
  (elipse/rectángulo) y fondo sólido por clip; la 3.8, efectos GrowIn, Pulse y
  Dissolve. La 3.9 compone hasta 8 pistas en el timeline y la 4.0 añade capas
  de texto y sólido con arrastre vertical entre pistas. La 4.1 pule la
  auditoría: GIF por lotes con progreso, cierre de animación y menús sin
  duplicados. La 4.1.1 añade fallback del diálogo nativo y sliders fluidos.
- La 3.4 cierra la accesibilidad de entrada: selector de color propio
  (overlay HS arrastrable, sin diálogo nativo), welcome con imagen/vídeo y
  rampas de caracteres con presets. La 4.0 «Video Lab» añadirá composición por
  capas y timeline multi-pista.
- La 3.3 («Forge») añade interfaz: caja de herramientas flotante/arrastrable y
  reordenable (posición en `localStorage`), timeline con keyframes arrastrables,
  onion skin y undo/redo propio de animación. La UI se auditó con la app servida
  en local; se corrigió el bug de los SVG sin `<path>` que ocultaba todos los
  iconos.
- La 3.2 es una sola app para imagen, vídeo y animación: el vídeo se decodifica
  con `<video>` + canvas (sin sidecar de ffmpeg) y la animación se compone a
  partir de objetos con keyframes. `ui/src/anim.rs` define objetos, keyframes y
  los modos de glifos animados (mezclar, girar, ola, lluvia, parpadeo); los
  assets viajan en `ui/assets/anim/*.json` y se incrustan con `include_str!`.
- El motor completo está en el frontend Rust: glifos medidos con la fuente real,
  conversión shape-match/tonos/bloques/braille/bordes, capas, selecciones e
  historial. La UI solo dibuja con Canvas2D y traduce gestos.
- El documento `.ascs.json` guarda celdas, capas, selección, ajustes y el
  proyecto de animación; los exportadores producen PNG, TXT, HTML, SVG, ANSI,
  GIF animado y WebM (grabado con `captureStream` + `MediaRecorder`, sin
  backend).
- El único comando Tauri es `save_export`: recibe el archivo en base64 y usa el
  diálogo nativo de Windows. En el navegador se descarga con un `blob:` URL.

## Seguridad

- Solo se aceptan URLs `https://` en fuentes, assets y enlaces externos.
- `entrypoint` debe ser relativo, sin `..`, y terminar en `.exe`.
- Los ZIP se limitan por tamaño y número de entradas.
- En producción la CSP solo permite recursos locales, WASM, IPC y los hashes de
  los scripts en línea embebidos; en desarrollo se añade `unsafe-inline` y el
  WebSocket de Trunk para el hot reload.
- Los comandos de ventana y carpeta se exponen explícitamente.

## Build en Windows

Esta máquina usa el toolchain GNU (`x86_64-pc-windows-gnu`) y MinGW
(`w64devkit`). Tauri requiere que `CARGO_TARGET_DIR` no contenga espacios para
que `windres` preprocese los recursos; usar por ejemplo
`%TEMP%\opencode\infernal-target`. En CI se usa MSVC.
