# Catálogo y publicación de apps

El catálogo es la única fuente de verdad para descubrir versiones, descargas y
metadatos. El launcher no contiene ninguna app de ejemplo: `catalog.json` nace
vacío y cada proyecto publica su propia entrada.

El catálogo público vive en el repositorio
[`Infernalcorp/infernal-studio`](https://github.com/Infernalcorp/infernal-studio),
en `catalog/catalog.json`, y el launcher lo consulta por defecto en:

```text
https://raw.githubusercontent.com/Infernalcorp/infernal-studio/main/catalog/catalog.json
```

Ese mismo archivo es el respaldo incrustado que se usa cuando no hay red en el
primer arranque. Para publicar apps, edita `catalog/catalog.json`, valídalo con
la CLI y súbelo a `main`. También puedes añadir fuentes externas desde
**Ajustes → Fuentes**.

## Contrato

`catalog.json` cumple `infernal-protocol`:

```json
{
  "schema": 1,
  "generated_at": "2026-01-01T00:00:00Z",
  "apps": []
}
```

Cada app dentro de `apps[]` es un `AppManifest`:

| Campo | Regla |
| --- | --- |
| `schema` | `1` |
| `id` | minúsculas, números y guiones; único |
| `name` | nombre visible |
| `version` | SemVer |
| `channel` | `stable` por defecto |
| `min_launcher` | SemVer mínimo del launcher |
| `description` | texto breve |
| `subtitle` | opcional |
| `icon` | opcional; clave de icono integrado (`video`, `camera`, `image`, `audio`, `vector`, `cad`, `code`, `terminal`) |
| `repo` | URL HTTPS del repositorio |
| `logo_ascii` | arte ASCII obligatorio, máximo 8 KiB |
| `entrypoint` | relativo, sin `..`, termina en `.exe` |
| `platforms` | mapa por plataforma |
| `published_at` | ISO-8601 |
| `changelog` | opcional, texto plano |

Cada plataforma contiene:

```json
"windows-x86_64": {
  "url": "https://github.com/usuario/app/releases/download/v1.0.0/app-1.0.0-windows-x64.zip",
  "sha256": "<64 caracteres hexadecimales>",
  "size": 12345678
}
```

Validación local:

```powershell
cargo run -p infernal-cli -- catalog check catalog/catalog.json
```

## Publicar una app

Si la app vive en su propio repositorio (modelo recomendado), sigue
[`nueva-app.md`](nueva-app.md): el workflow de la app publica la release y añade
la entrada al catálogo con `CATALOG_TOKEN`. Si solo quieres añadir una entrada
ya publicada, el flujo manual es:

1. Compila tu app y crea un ZIP portable cuyo `entrypoint` esté en la raíz.
2. Publica el ZIP como asset de una release de GitHub.
3. Añade la entrada al catálogo. La CLI calcula SHA-256 y tamaño del ZIP local:

```powershell
cargo run -p infernal-cli -- catalog add `
  --catalog catalog/catalog.json `
  --id mi-app `
  --name "Mi App" `
  --version 1.0.0 `
  --description "Descripción breve de la app." `
  --subtitle "Herramienta de ejemplo" `
  --icon "code" `
  --repo "https://github.com/usuario/mi-app" `
  --entrypoint "MiApp.exe" `
  --zip "dist/mi-app-1.0.0-windows-x64.zip" `
  --url "https://github.com/usuario/mi-app/releases/download/v1.0.0/mi-app-1.0.0-windows-x64.zip" `
  --logo-file "assets/logos/mi-app.txt" `
  --changelog "Primera versión pública."
```

`catalog add` crea el catálogo si no existe, reemplaza la entrada si el `id` ya
está presente y valida el manifiesto antes de escribir.

### Logo ASCII

- Es obligatorio y forma parte de la identidad visual.
- Usa `assets/logos/infernal.txt` como referencia de tamaño y estilo.
- Evita caracteres de control y líneas de más de 96 columnas.
- `assets/logos/README.md` describe el formato y las restricciones.

## Fuentes

El launcher acepta varias fuentes en **Ajustes → Fuentes**:

- `url` debe ser `https://`.
- `priority` decide qué manifiesto gana cuando dos fuentes publican el mismo
  `id` (gana la prioridad más alta).
- `enabled` permite pausar una fuente sin borrarla.
- La comprobación usa `ETag`/`If-None-Match`; si no hay cambios se reutiliza la
  caché.
- Si todas las fuentes fallan, se sirve la última caché válida y la interfaz
  indica `SIN CONEXIÓN · USANDO CACHÉ LOCAL`.

La fuente por defecto se puede editar o eliminar; el catálogo embebido está
vacío para no imponer apps de terceros.

## Instalación, actualización y rollback

- El ZIP se descarga a `downloads/` con progreso y cancelación.
- Se verifica `sha256` y `size` antes de extraer.
- La extracción es segura (`enclosed_name`, sin `..` ni rutas absolutas).
- Cada versión se publica de forma atómica en `apps/<id>/<versión>/`.
- `update_available` compara SemVer entre catálogo e instalación.
- Se conservan las últimas `keep_versions` versiones; la activa nunca se borra.
- El rollback cambia la versión activa sin descargar nada.

## Auto-update del launcher

El launcher consulta
`https://api.github.com/repos/Infernalcorp/infernal-studio/releases/latest` y
compara el `tag_name` con su versión. Si hay una release más nueva, abre la
página de descarga. La firma y actualización silenciosa quedan para la fase de
distribución.
## Firma del catálogo

El catálogo de la fuente oficial se publica firmado con **Ed25519**. El launcher
incrusta la clave pública, descarga `catalog.json.sig` junto al catálogo y
verifica la firma **antes de parsear** el JSON.

- Clave pública: `catalog/catalog-public-key.hex` (también embebida en
  `launcher/src-tauri/src/model.rs`).
- Firma: `catalog/catalog.json.sig`.
- Clave privada: **nunca** se sube al repositorio. Vive fuera del repo (por
  ejemplo `%USERPROFILE%\.infernal\catalog-signing.key`) y se respalda aparte.

```powershell
# Firmar después de cambiar el catálogo
cargo run -p infernal-cli -- catalog sign --catalog catalog/catalog.json --key $env:USERPROFILE\.infernal\catalog-signing.key

# Verificar (lo que hace CI)
$key = (Get-Content catalog/catalog-public-key.hex -Raw).Trim()
cargo run -p infernal-cli -- catalog verify --catalog catalog/catalog.json --signature catalog/catalog.json.sig --public-key $key
```

`catalog add` acepta `--sign-key` para volver a firmar tras añadir una app. Si
el catálogo ya está firmado y no se pasa la clave, avisa de que la firma quedó
obsoleta. Una fuente puede declarar `signature_url`; si lo hace y la firma no es
válida, el launcher la rechaza y usa la caché anterior.