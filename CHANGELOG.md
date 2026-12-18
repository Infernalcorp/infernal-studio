# Changelog

Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/);
el proyecto usa SemVer.

## [1.0.1] — 2026-12-18

### Corregido

- **Catálogo vacío tras actualizar** (respuesta 304 con caché de una versión
  anterior): si los ids cacheados no se pueden reutilizar, se repite la
  petición sin condiciones para reconstruir el catálogo. `copy_cached` acepta
  además los ids planos antiguos (`ascii-studio`) y los normaliza a
  `id@canal`.
- Las instalaciones existentes migran su fuente oficial para incluir
  `signature_url` y verificar la firma Ed25519 del catálogo.

## [1.0.0] — 2026-12-18

### Añadido

- **Catálogo firmado con Ed25519**: el launcher verifica la firma antes de
  parsear el JSON; la firma es estable entre LF y CRLF. Canal `nightly`
  convive con `stable` sin duplicar tarjetas.
- **Actualizaciones robustas**: auto-actualización opcional, «actualizar al
  abrir» desde accesos directos, «Cerrar y actualizar» con reapertura, candado
  de un trabajo por app y reintento único por `(app, versión)`.
- **Rollback seguro**: confirmación para prerelease o versiones anteriores,
  punto de restauración y versión «FIJADA» que las auto-actualizaciones
  respetan; una actualización manual la desfija.
- **Reparación** cuando el catálogo republica otro build con el mismo número.
- **Copias externas**: detecta apps instaladas fuera del launcher (registro
  HKCU) y permite adoptarlas o quitar solo la copia externa.
- **Apps retiradas**: las instaladas que ya no están en el catálogo dejan de
  aparecer como tarjetas duplicadas; un aviso permite desinstalarlas.
- Rotación de `launcher.log`, test de ZIP hostil (zip-slip, symlinks,
  duplicados), i18n español/inglés, accesibilidad de teclado y foco, auditoría
  de dependencias bloqueante y tests del modelo de vista de la UI.

### Corregido

- Las tarjetas del catálogo se actualizan solas al llegar un snapshot nuevo
  (antes quedaban congeladas hasta cambiar de pestaña o filtro).

## [0.9.1] — 2026-12-05

### Cambiado

- **Catálogo unificado**: desaparece la sección «Disponibles». Todas las apps
  viven en una sola lista con botón contextual en la tarjeta (`ABRIR`,
  `ACTUALIZAR` o `INSTALAR`).
- Los filtros pasan a **Todas · Instaladas · Actualizaciones** y el contador
  muestra `INST · UPD · APPS`.
- Las apps no instaladas muestran el estado «EN CATÁLOGO» en vez de
  «DISPONIBLE».

## [0.9.0] — 2026-12-05

### Cambiado

- El catálogo anuncia **una sola app: ASCII Studio**, que reúne imagen y vídeo
  en un mismo editor. Se elimina la entrada duplicada de ASCII Video Studio.
- El catálogo embebido que acompaña al instalador nace ya sin duplicidades para
  instalaciones nuevas y modo sin conexión.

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
