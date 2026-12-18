# Roadmap

## Fase 0 — Fundación

- [x] Monorepo Rust, toolchain y estructura.
- [x] Contrato de catálogo y validación.
- [x] Limpieza del repositorio: sin apps de ejemplo ni conversores internos.
- [x] Catálogo inicial vacío y guía de publicación.

## Fase 1 — Núcleo del launcher

- [x] Backend Tauri con estado, persistencia y snapshots reactivos.
- [x] Catálogo remoto con fuentes, prioridad, ETag y caché offline.
- [x] Instalación atómica, versionada y verificada con SHA-256.
- [x] Actualización individual, actualización total y cancelación.
- [x] Rollback y desinstalación por versión.
- [x] Lanzamiento, cierre y apertura de carpetas.
- [x] Ajustes persistidos, notificaciones y diagnóstico exportable.

## Fase 2 — Interfaz completa

- [x] Pestañas Infernal / ArtCraft.
- [x] Tarjetas con estados, animaciones hover y cambio de color.
- [x] Búsqueda, filtros, orden, vista de cuadrícula y lista.
- [x] Panel de detalle, changelog y versiones instaladas.
- [x] Panel de ajustes: general, fuentes, datos y versión.
- [x] Toasts, confirmaciones y estados vacíos.
- [x] Controles de ventana nativos y bandeja del sistema.

## Fase 3 — ArtCraft

- [x] Detección de solo lectura por ruta manual, registro y sistema de archivos.
- [x] Listado de apps detectadas.
- [x] Apertura externa del launcher y de sus apps.
- [x] Aislamiento total de su instalación, firmas y actualizador.

## Fase 4 — Robustez

- [x] Instancia única.
- [x] Auto-comprobación periódica del catálogo.
- [x] Recuperación ante fallos de red con caché.
- [x] Límites de descarga, ZIP y validación de entrypoints.
- [x] Pruebas de ZIP hostil: zip-slip, symlinks y entradas duplicadas.
- [x] Rotación de `launcher.log` con copias acotadas.
- [x] Punto de restauración al cambiar de versión y confirmación en rollback a prerelease o versión anterior.
- [x] Actualización con la app abierta: «Cerrar y actualizar» la cierra, instala y la reabre.
- [x] Detección de app en ejecución aunque se haya abierto fuera del launcher.
- [x] Auto-actualización y actualización al abrir desde accesos directos; respetan versiones fijadas con rollback y canales.
- [x] Candado contra instalaciones/actualizaciones duplicadas de la misma app.
- [x] Detección de copias instaladas fuera del launcher (registro HKCU) con opción de adoptarlas o quitar solo la copia externa.
- [x] Reparación cuando el catálogo republica otro build con el mismo número de versión (swap con respaldo).
- [x] Tarjetas del catálogo reactivas al snapshot (sin esperar a cambiar de pestaña).
- [x] Apps retiradas del catálogo ocultas de la lista y con aviso para desinstalarlas.
- [x] Logs locales y diagnóstico.
- [x] Auto-update del launcher mediante GitHub Releases.

## Fase 5 — Distribución

- [x] `bundle.active` y destino NSIS configurados.
- [x] CI de formato, clippy, tests, contrato de catálogo, WASM y shell Tauri.
- [ ] Firma de código del instalador y del launcher (Azure Trusted Signing / Certum).
- [x] Publicación automática de releases con GitHub Actions.
- [x] Actualización silenciosa con verificación SHA-256.
- [ ] Instalador MSI además de NSIS.
- [x] Primeras apps propias publicadas en el catálogo (ASCII Studio, repo propio).

## Fase 6 — Ecosistema de apps

- [x] Pestaña MIS APPS para ejecutables locales.
- [x] Accesos directos en Escritorio y Menú Inicio que abren vía launcher.
- [x] Catálogo público con la primera app.
- [x] Release automática de la app (`ascii-studio-vX.Y.Z`) desde su repositorio.
- [x] Plantilla de release y guía para apps nuevas (`docs/nueva-app.md`).

## Fase 7 — Madurez y calidad

- [x] Iconos vectoriales por app (`icon` en el manifiesto).
- [x] Fechas ISO-8601 en el catálogo.
- [x] CI con tests del launcher, clippy de UI y auditoría de dependencias bloqueante.
- [x] Catálogo firmado con Ed25519 y verificación en CI.
- [x] Release de ASCII Studio con secrets obligatorios (`CATALOG_TOKEN` y `CATALOG_SIGNING_KEY`) y re-firma del catálogo.
- [x] CONTRIBUTING, SECURITY, CHANGELOG y THIRD_PARTY.
- [x] Pantallas de carga minimalistas con efecto de decodificación.
- [x] MIS APPS con secciones, icono real y color predominante configurable.
- [x] Arrastrar tarjetas a secciones y crear sección al soltar.
- [x] Emparejar apps locales con fuentes conocidas para avisar de versiones nuevas.
- [x] Aviso único por versión para apps que se actualizan al abrirse.
- [x] Drag & drop con eventos de ratón y fantasma de arrastre.
- [ ] Notificaciones nativas de Windows.
- [x] Onboarding de primer arranque.
- [x] Teclado: Ctrl/Cmd+K y `/` enfocan la búsqueda; Escape cierra paneles y diálogos.
- [x] Foco visible en todos los controles y roles `dialog` en paneles modales.
- [x] Interfaz en español e inglés con selector en Ajustes.
- [ ] Auditoría de contraste con herramienta externa.
- [ ] Script E2E automatizado.
- [x] App Python antigua (ASCII Video Studio) retirada: sin código Python en el
  repositorio de ASCII Studio ni entrada en el catálogo.

## Fase 8 — ASCII Studio nativo (Rust)

- [x] Editor Tauri v2 + Leptos con shell profesional, capas, herramientas y paneles.
- [x] Motor calibrado: shape match, tonos, bloques, braille, bordes y dithering.
- [x] Selección rectangular, lazo, varita, objeto, feather y quitar fondo.
- [x] Exportación PNG/TXT/HTML/SVG/ANSI y proyecto `.ascs.json`.
- [x] Guardado nativo, icono propio y release 3.0.0 para el catálogo.
- [x] Vídeo MVP en ASCII Studio 3.1: importación local sin ffmpeg, reproducción,
  bucle/velocidad y export GIF + fotograma actual.
- [x] Animación en ASCII Studio 3.2: objetos con keyframes, glifos animados,
  assets integrados, selección/arrastre de objetos y export GIF + WebM.
- [x] Animación en ASCII Studio 3.3 «Forge»: caja de herramientas flotante y
  reordenable, timeline con keyframes arrastrables, onion skin, undo/redo de
  animación e iconos arreglados de raíz.
- [x] Accesibilidad en ASCII Studio 3.4: selector de color propio arrastrable,
  welcome con vídeo y rampas de caracteres configurables.
- [x] 3.4.1: bienvenida no bloqueante y ventana enfocada al abrir.
- [x] 3.4.2: import de vídeo sin duración, Esc jerárquico, undo real y modo reordenar.
- [x] 3.4.3: diálogo nativo de archivos, captura de vídeo en tiempo real y transporte CapCut.
- [x] 3.5.0 «Video Lab · timeline»: clips, playhead, cortes, trims, snap y zoom.
- [x] 3.6.0 «Video Lab · transformaciones»: keyframes de escala no uniforme, rotación, shear y alfa por clip.
- [x] 3.7.0 «Video Lab · máscaras y fondos»: máscara elipse/rectángulo por clip y fondo sólido.
- [x] 3.8.0 «Video Lab · efectos dinámicos»: GrowIn, Pulse y Dissolve por clip.
- [x] 3.9.0 «Video Lab · multi-pista»: composición de clips en hasta 8 pistas.
- [x] 4.0.0 «Video Lab · capas»: capas de texto y sólido, arrastre vertical entre pistas.
- [x] 4.1.0 «Auditoría y pulido»: GIF sin bloqueo, cierre de animación y menús sin duplicados.
- [x] 4.1.1 «Escritorio y fluidez»: fallback del diálogo nativo y sliders sin re-render.
- [ ] Export avanzado (WebM/MP4 con audio opcional y rango).
- [ ] Editor de glifos y efectos no destructivos.
- [x] Único motor nativo Rust: sin código Python en el repositorio.
