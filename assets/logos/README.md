# Logos ASCII

Los logos se guardan como texto plano para que el catálogo pueda incrustarlos
sin depender de imágenes ni binarios.

| Archivo | Uso |
| --- | --- |
| `infernal.txt` | Sigilo del launcher |

Cada app nueva puede traer su propio logo en `assets/logos/<id>.txt` y
referenciarlo desde el catálogo con `infernal-cli catalog add --logo-file`.
Máximo 8 KiB por logo.
