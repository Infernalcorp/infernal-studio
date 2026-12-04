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
const job = await invoke('install_app', { id: 'ascii-video' });
await invoke('snapshot');                           // jobs[].phase/percent/done
await invoke('uninstall_app', { id: 'ascii-video', version: null });
```

## Comprobaciones

- El catálogo muestra `ascii-video:2.2.0` aunque no esté instalada.
- `install_app` descarga, verifica SHA-256 y publica la versión.
- Existen `Escritorio\ASCII Video Studio.lnk` y
  `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Infernal Studio\ASCII Video Studio.lnk`.
- El `.lnk` tiene `TargetPath = infernal-launcher.exe` y
  `Arguments = --launch ascii-video`.
- Abrir el `.lnk` lanza la app (el log muestra `lanzada ascii-video`).
- `uninstall_app` borra la versión instalada y ambos accesos.

## Comprobaciones de la iteración 0.7

- Solo hay dos pestañas: INFERNAL y MIS APPS; no existe la pestaña ARTCRAFT.
- `add_custom_app` devuelve `icon`, `accent`, `version` y `catalog_id` cuando el
  ejecutable coincide con una app del catálogo.
- Arrastrar una tarjeta a una sección actualiza `section`; soltarla en la zona
  de creación crea una sección nueva con la app dentro.
- `artcraft_candidates` lee el catálogo oficial, localiza las apps instaladas y
  devuelve `version`, `latest` y `update_available`.
- `import_artcraft_apps` crea la ficha con `artcraft_id` y `origin: artcraft`.
- `update_custom_app` encola una actualización: MSI para ArtCraft o el flujo del
  catálogo para apps vinculadas.
- Con `app_colors = false`, la tarjeta no lleva `tinted` ni `--accent`; el hover
  conserva la iluminación blanca y el icono sigue en escala de grises.

## Limpieza

Cierra el launcher, borra `%INFERNAL_DATA_ROOT%` y elimina los accesos de
prueba si apuntan a una ruta temporal.
