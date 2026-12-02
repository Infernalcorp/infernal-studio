# Logos ASCII

Todos los logos del ecosistema Infernal Studio son arte ASCII monocromo.

## Reglas

- Fondo transparente (solo texto).
- Sin ANSI, sin emojis y sin caracteres de color.
- Máximo 8 KiB y 16 líneas.
- Fuente monoespaciada.
- El nombre del archivo coincide con el `id` de la app.
- El logo se embebe en `catalog/catalog.json` mediante `logo_ascii`.

## Archivos

| Archivo | Uso |
| --- | --- |
| `infernal.txt` | Sigilo de Infernal Studio |
| `ascii-video.txt` | ASCII Video Studio |
| `fox.txt` | PhotoCraft |
| `dragon.txt` | VectorCraft |
| `rabbit.txt` | AniCraft |
| `cad.txt` | CADCraft |
| `raven.txt` | Craft Anything |
| `deck.txt` | DeckCraft |

## Slot reservado

Cada app nueva debe incluir su archivo aquí antes de aparecer en el catálogo.
El launcher rechaza manifiestos sin `logo_ascii`.
