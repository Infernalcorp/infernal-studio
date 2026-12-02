# Catálogo y releases

## Contrato

`catalog/catalog.json` cumple `infernal-protocol`:

- `schema: 1`
- `apps[]`: manifiesto por app
- `logo_ascii`: obligatorio, máximo 8 KiB
- `entrypoint`: relativo, sin `..`, debe terminar en `.exe`
- `platforms["windows-x86_64"]`: URL HTTPS, `sha256` de 64 hex y tamaño > 0
- `version` y `min_launcher`: SemVer

Validación local:

```powershell
cargo run -p infernal-cli -- catalog check catalog/catalog.json
```

## Publicación de una app

1. Etiquetar `ascii-video-vX.Y.Z`.
2. CI compila el bundle y el ZIP portable.
3. Se publica el asset en GitHub Releases.
4. Se calcula el SHA-256 del ZIP.
5. Se actualiza `catalog/catalog.json` con versión, URL, hash y changelog.
6. El launcher descarga el catálogo y compara `remote > installed`.

## Instalación

`infernal-hub` descarga el asset, verifica SHA-256, extrae de forma segura
(`enclosed_name`, sin `..`), valida el entrypoint y publica la versión de forma
atómica.

## Rollback

Cada versión vive en su propia carpeta. Para volver a una versión anterior se
puede lanzar su entrypoint o eliminar la versión actual; el launcher elegirá la
siguiente versión instalada más alta.
