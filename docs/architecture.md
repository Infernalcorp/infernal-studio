# Arquitectura

## Decisión vigente

Monorepo Rust con un launcher Tauri + Leptos y crates compartidos sin Tauri:

```text
launcher/
  src-tauri/          Shell Tauri: ventana, bandeja, estado, comandos
    src/model.rs      DTOs del puente (Settings, Snapshot, JobInfo, ArtCraft…)
    src/paths.rs      Rutas bajo %LOCALAPPDATA%\InfernalStudio
    src/state.rs      Estado en memoria, persistencia y snapshots
    src/catalog.rs    Fusión de fuentes, ETag, fallback y auto-checker
    src/artcraft.rs   Detección read-only y apertura externa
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
- ArtCraft es un dominio aislado y de solo lectura.
- El launcher no conoce el interior de las apps: solo manifiestos y entrypoints.

## Flujo de datos

1. La interfaz pide `snapshot` al arrancar.
2. El backend combina catálogo remoto, catálogo embebido, caché local, apps
   instaladas, trabajos activos, notificaciones y detección de ArtCraft.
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
- Rollback cambia la versión activa sin borrar archivos.
- Desinstalar elimina una versión concreta o la app completa.

## Apps locales (MIS APPS)

- Se persisten en `custom-apps.json` bajo la carpeta de datos.
- El alta usa el diálogo nativo (`pick_executable`); se aceptan `.exe`, `.bat`
  y `.cmd`.
- El lanzamiento usa `CREATE_NO_WINDOW`, seguimiento de PID y cierre con
  `taskkill`. No se mezclan con el catálogo ni con ArtCraft.

## Accesos directos

- Al instalar/actualizar se crean `.lnk` en el Escritorio y el Menú Inicio si
  el ajuste `create_shortcuts` está activo.
- El `.lnk` apunta al launcher con `--launch <id>`: la instancia única reenvía
  el argumento y el launcher abre la app, ofreciendo actualizaciones.
- Se eliminan al desinstalar; el icono se refresca al cambiar de versión.

## ArtCraft

La pestaña de ArtCraft es **informativa**:

- Detecta su launcher por una ruta manual, registro de Windows y rutas conocidas.
- Enumera apps detectadas en su carpeta de instalación.
- Abre el launcher o una app con el shell del sistema.
- No escribe en su registro, no modifica archivos, no intercepta su
  actualizador y no altera firmas.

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
