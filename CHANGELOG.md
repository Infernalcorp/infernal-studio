# Changelog

Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/);
el proyecto usa SemVer.

## [3.0.0] — 2026-12-04

### Añadido

- **ASCII Studio 3.0**, editor profesional de imagen en arte ASCII en Rust +
  Leptos sobre Canvas2D, empaquetado con Tauri para Windows.
- Shell de edición con menús, barra de opciones contextual, caja de herramientas,
  reglas, zoom/pan, pestañas y paneles de capas, ajustes, historial y export.
- Motor calibrado: máscaras de glifos medidas sobre la fuente, shape match por
  correlación, tonos, bloques 2×2, braille 2×4, bordes Sobel y dithering.
- Selección rectangular, lazo, varita mágica, selección de objeto, feather,
  quitar fondo y seleccionar fondo.
- Capas con visibilidad, bloqueo, opacidad, siete mezclas, duplicar, fusionar y
  aplanar.
- Herramientas de lápiz, borrador, relleno, degradado, texto, formas, cuentagotas,
  mano y zoom, con atajos.
- Exportación PNG (1×–6×), TXT, HTML, SVG, ANSI y proyecto `.ascs.json`, con
  guardado nativo en Windows.
- Workflow `release-ascii-studio.yml` y entrada en el catálogo del launcher.

## [0.8.0] — 2026-12-04

### Cambiado

- Sin tratos especiales para ArtCraft en la interfaz: sus apps se añaden como
  cualquier otro `.exe` y se ven igual que el resto.
- Las actualizaciones que requieren abrir la app solo se **avisan** (una vez por
  versión) y se hacen al abrirla; el launcher ya no descarga ni instala MSI.
- El aviso de versión nueva es genérico: funciona para cualquier app emparejada
  con una fuente conocida, sin nombrar a ArtCraft.
- Drag & drop de tarjetas reescrito con eventos de ratón: fantasma que sigue al
  cursor, resaltado de la sección y zona de creación; se desactiva sobre
  botones, selectores y campos.

## [0.7.0] — 2026-12-04

### Añadido

- MIS APPS importa las apps instaladas de ArtCraft desde su catálogo oficial,
  con su icono y su versión.
- Actualizaciones desde MIS APPS: las apps de ArtCraft se actualizan con el MSI
  oficial (SHA-256 verificado) y las apps vinculadas a cualquier catálogo usan
  el flujo normal de instalación/actualización.
- Arrastrar tarjetas entre secciones, con resaltado de la sección destino.
- Zona “suelta aquí para crear una sección” que crea y asigna en un paso.
- Ajuste **Colores por app** para activar o desactivar el tinte; desactivado
  mantiene la iluminación en blanco y los iconos monocromos.

### Cambiado

- Fuera la pestaña ARTCRAFT y su modo embebido: ArtCraft vive en MIS APPS.
- Fuera el arrastre de pestañas; INFERNAL y MIS APPS son fijas.
- Pulido de centrado de botones con icono y de las tarjetas de MIS APPS.

## [0.6.0] — 2026-12-04

### Añadido

- Pantallas de carga minimalistas: overlay opaco y texto `CARGANDO` con efecto
  de decodificación de símbolos.
- Pestañas desplazables y reordenables por arrastre; el orden se conserva.
- MIS APPS: secciones propias (crear, renombrar y eliminar), icono real extraído
  del ejecutable y color predominante que tiñe la tarjeta al pasar el cursor.
- ArtCraft: modo embebido reversible (su ventana vive dentro del launcher) y
  enlace a su sitio oficial.

### Cambiado

- Panel de ArtCraft simplificado: estado, ruta del ejecutable, abrir, abrir
  embebido, carpeta y sitio oficial. Fuera la lista de apps internas y
  `Craft AI MCP`.
- Al eliminar una sección de MIS APPS, sus aplicaciones vuelven a GENERAL.

## [0.5.0] — 2026-12-03

### Añadido

- Iconos vectoriales por app: campo `icon` en el manifiesto y `--icon` en la CLI.
- Onboarding de primer arranque en 3 pasos (catálogo, MIS APPS y ArtCraft).
- CI: tests del launcher, clippy de la UI y auditoría de dependencias.
- `CONTRIBUTING.md`, `SECURITY.md`, `CHANGELOG.md`, `THIRD_PARTY.md`,
  plantillas de issues/PR y guía `docs/dev-e2e.md`.

### Cambiado

- El CLI escribe fechas ISO-8601 en el catálogo.
- ASCII Video Studio muestra un icono de vídeo en el catálogo.

## [0.4.0] — 2026-12-03

### Añadido

- Accesos directos en Escritorio y Menú Inicio al instalar una app; abren la
  app a través del launcher (`--launch <id>`) y se eliminan al desinstalar.
- Ajuste para activar/desactivar los accesos y botón `ACCESO DIRECTO`.
- Arranque `--launch` con instancia única.
- Campo opcional `icon` en el manifiesto; iconos vectoriales por app.
- Primera app del catálogo: ASCII Video Studio 2.2.0.

### Cambiado

- CI: tests del launcher, clippy de la UI y auditoría de dependencias.
- El CLI escribe fechas ISO-8601 en el catálogo.

## [0.3.0] — 2026-12-03

### Añadido

- Pestaña **MIS APPS**: alta de `.exe`, `.bat` o `.cmd`, lanzamiento/cierre por
  PID, carpeta y eliminación.
- Logo e iconos vectoriales sólidos (rombo), sin arte ASCII en la interfaz.
- Separación estricta: INFERNAL (apps propias), ARTCRAFT, MIS APPS.

## [0.2.0] — 2026-12-03

### Añadido

- Pantallas de carga ASCII con fases y progreso.
- Auto-actualización del launcher: descarga, verifica SHA-256 e instala en
  silencio con `/S /UPDATE /R`.
- Modal *Actualizar ahora / Recordar más tarde* y comprobación periódica.
- Iconos Lucide embebidos y correcciones de solapamientos.

### Corregido

- Pantalla negra por `connect-src` sin `'self'`.
- Detección de versiones `launcher-vX.Y.Z` y checksum por `digest` de GitHub.

## [0.1.1] — 2026-12-03

### Corregido

- CSP de producción bloqueaba el WASM.
- Fuente de catálogo por defecto tras desaparecer `infernal-catalog`.

## [0.1.0] — 2026-12-03

- Primera release del launcher: catálogo, instalación atómica, actualización,
  rollback, desinstalación, ArtCraft de solo lectura.
