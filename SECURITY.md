# Seguridad

## Versiones soportadas

Se corrige seguridad en la última release del launcher y en la última versión
publicada de cada app del catálogo.

## Reportar una vulnerabilidad

Usa **GitHub Security Advisories** del repositorio:
`Security → Report a vulnerability`. Es privado y llega directamente al
mantenedor.

Incluye:

- Versión afectada y sistema operativo.
- Pasos para reproducir.
- Impacto esperado (por ejemplo, ejecución de código, escape de rutas).
- Prueba de concepto si la tienes.

No abras issues públicos para vulnerabilidades sin corregir.

## Modelo de amenazas

- El catálogo y los assets son remotos: se exige `https://`, SHA-256 y tamaño.
- Los ZIP se extraen con `enclosed_name` (sin rutas absolutas ni `..`).
- La CSP de producción solo permite recursos locales, WASM e IPC.
- El launcher no ejecuta nada automáticamente salvo actualizaciones
  verificadas por SHA-256.
- ArtCraft es de solo lectura: no se modifican sus archivos ni su registro.

## Dependencias

La CI ejecuta `rustsec/audit-check` sobre `Cargo.lock`. Las dependencias de la
app Python se revisan con las advisories de PyPI antes de cada release.
