# Prueba E2E del launcher

Objetivo: validar el ciclo completo **descubrir → instalar → accesos → abrir →
desinstalar** sin tocar la instalación real del usuario.

## Preparación

1. Compila el launcher en modo release con el frontend embebido:

   ```powershell
   cargo build --release -p infernal-launcher --features custom-protocol
   ```

2. Usa una raíz de datos temporal y habilita el puerto de depuración de WebView2:

   ```powershell
   $env:INFERNAL_DATA_ROOT = "$env:TEMP\opencode\e2e"
   $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=9333"
   & "$env:TEMP\opencode\infernal-target\release\infernal-launcher.exe"
   ```

3. Conecta por CDP a `http://127.0.0.1:9333/json` y usa `Runtime.evaluate`
   con `window.__TAURI__.core.invoke(...)`.

## Comandos clave

```js
await invoke('refresh_catalog', { force: true });   // debe listar las apps
const job = await invoke('install_app', { id: 'ascii-studio' });
await invoke('snapshot');                           // jobs[].phase/percent/done
await invoke('uninstall_app', { id: 'ascii-studio', version: null });
```

## Comprobaciones

- El catálogo muestra `ascii-studio` (4.1.2 o la última publicada) aunque no esté instalada.
- `install_app` descarga, verifica SHA-256 y publica la versión.
- Existen `Escritorio\ASCII Studio.lnk` y
  `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Infernal Studio\ASCII Studio.lnk`.
- El `.lnk` tiene `TargetPath = infernal-launcher.exe` y
  `Arguments = --launch ascii-studio`.
- Abrir el `.lnk` lanza la app (el log muestra `lanzada ascii-studio`).
- `uninstall_app` borra la versión instalada y ambos accesos.

## Comprobaciones de la iteración 0.8

- Solo hay dos pestañas: INFERNAL y MIS APPS; no existe ninguna UI de ArtCraft.
- `add_custom_app` acepta cualquier `.exe` y devuelve `version`, `latest`,
  `update_available` y `updatable` si coincide con una fuente conocida.
- `notify_custom_updates` crea **una** notificación por app y versión; repetir la
  comprobación no duplica el aviso.
- Para una app actualizable, `updatable` es `true` y aparece ACTUALIZAR; para una
  que se actualiza al abrirse, `updatable` es `false`, solo hay aviso y ABRIR.
- Arrastrar con el ratón mueve la tarjeta a la sección resaltada; soltarla en la
  zona de creación crea una sección con la app dentro.
- Con `app_colors = false`, la tarjeta no lleva `tinted` ni `--accent`; el hover
  conserva la iluminación blanca y el icono sigue en escala de grises.

## Comprobaciones de ASCII Studio 3.0

La app vive en su propio repositorio `Infernalcorp/Ascii-studio` (raíz del repo:
`ui/` + `src-tauri/`). El motor está en el frontend wasm; el único comando
nativo es `save_export`.

- `trunk build --release` en `ui` y
  `cargo build -p ascii-studio --features custom-protocol --release` generan
  `ascii-studio.exe`.
- Con `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9335` se
  puede inspeccionar la app Tauri por CDP.
- Importar `test-scene.png` abre el modal, la vista previa pinta el documento y
  **Nuevo documento** deja `120×58` celdas y una capa `Imagen`.
- La varita sobre el sol devuelve ~190 celdas; la selección de objeto responde y
  el menú **Selección → Quitar fondo de la capa** deja solo el contenido.
- `Ctrl+Z` deshace el trazo; `Ctrl+Shift+N`, `Ctrl+J` y `Ctrl+M` crean,
  duplican y fusionan capas.
- Exportar PNG produce un archivo con firma `\x89PNG`, TXT tiene
  `ancho×alto` caracteres, y el proyecto `.ascs.json` se reabre con el mismo
  tamaño y capas.
- En escritorio, exportar abre el diálogo nativo **Guardar desde ASCII Studio**;
  el comando devuelve la ruta y escribe los bytes.
- El catálogo del launcher muestra `ascii-studio:3.0.0` y el ZIP portable
  contiene `ascii-studio.exe`.

## Limpieza

Cierra el launcher, borra `%INFERNAL_DATA_ROOT%` y elimina los accesos de
prueba si apuntan a una ruta temporal.
