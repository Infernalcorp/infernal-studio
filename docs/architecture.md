# Arquitectura

## Decisión vigente

Monorepo Rust con dos binarios Tauri independientes y crates compartidos:

```
InfernalStudio/
  launcher/            Infernal Studio (hub)
  apps/ascii-video/    ASCII Video Studio
  shared/
    infernal-protocol  Contrato de catálogo y manifiestos
    infernal-convert   Conversión imagen/frame → ASCII + PNG
    infernal-media     Entrada de medios (imagen ahora, vídeo con FFmpeg)
    infernal-hub       Descarga, instalación versionada y desinstalación
    infernal-cli       Herramientas headless
  catalog/             Catálogo publicado
  assets/logos/        Logos ASCII (fuente)
```

## Límites

- `launcher` no contiene lógica de conversión.
- `ascii-video` no conoce el catálogo ni el estado de instalación.
- `infernal-protocol` no depende de Tauri, red ni UI.
- `infernal-convert` es determinista y testeable sin ventana.
- `infernal-hub` es la única capa que descarga y escribe instalaciones.

## Instalación

Las apps se instalan en `data/apps/<id>/<version>/`. El ZIP se extrae en
`.staging-<version>-<pid>`; se valida el entrypoint; se publica con `rename`
atómico; y se escribe `install.json`. Un fallo no deja una versión a medias.

## Vídeo

FFmpeg se distribuye como sidecar y se invoca desde `infernal-media` en la fase
de estudio. El motor ASCII actual ya acepta imágenes y frames RGBA.

## Build en Windows

La máquina actual usa el toolchain GNU (`x86_64-pc-windows-gnu`) y MinGW
(`w64devkit`). Tauri requiere que `CARGO_TARGET_DIR` no contenga espacios para
que `windres` preprocese los recursos; usar por ejemplo
`%TEMP%\opencode\infernal-target`.

En CI se usa MSVC, que es la ruta recomendada para distribución.
