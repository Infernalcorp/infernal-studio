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
- [x] Logs locales y diagnóstico.
- [x] Auto-update del launcher mediante GitHub Releases.

## Fase 5 — Distribución

- [x] `bundle.active` y destino NSIS configurados.
- [x] CI de formato, clippy, tests, contrato de catálogo, WASM y shell Tauri.
- [ ] Firma de código del instalador y del launcher.
- [ ] Publicación automática de releases con GitHub Actions.
- [ ] Actualización silenciosa firmada (Tauri updater).
- [ ] Instalador MSI además de NSIS.
- [ ] Primeras apps propias publicadas en el catálogo.
