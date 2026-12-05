# Crear una app nueva

Guía para publicar una app de Infernal Studio en su **propio repositorio** y
hacer que el launcher la descubra, instale y actualice desde el catálogo
central.

## Modelo de repositorios

| Repositorio | Contenido | Tags de release |
| --- | --- | --- |
| `Infernalcorp/infernal-studio` | Launcher, catálogo central y crates compartidos (`shared/`, `infernal-cli`) | `launcher-v*` |
| `Infernalcorp/<App>` | Código de una sola app (Tauri en la raíz: `ui/` + `src-tauri/`) | `<id>-v*` |

Reglas:

- El monorepo del launcher **nunca** compila ni publica apps.
- Cada app vive en su repositorio y publica su propia release.
- El catálogo central es la única fuente de verdad y sigue viviendo en
  `infernal-studio/catalog/catalog.json`.
- El workflow de la app actualiza ese catálogo automáticamente tras publicar.
- El launcher embebe `catalog/catalog.json` en tiempo de compilación
  (`include_str!`) como respaldo offline y descarga la copia remota al arrancar.
  Para que una app nueva aparezca en una instalación existente **no hace falta**
  publicar un launcher nuevo: basta con que el catálogo remoto se actualice.

## Checklist rápido

1. Crear el repositorio público de la app.
2. Copiar la estructura Tauri de referencia (ver más abajo).
3. Copiar `docs/templates/release-app.yml` a `.github/workflows/release.yml`.
4. Sustituir los marcadores `__...__`.
5. Crear el logo ASCII en `infernal-studio/assets/logos/` (repo del launcher).
6. Añadir el secret `CATALOG_TOKEN`.
7. Subir el código y empujar el tag `<id>-v<versión>`.
8. Verificar la release y el commit del catálogo.
9. Comprobar la app desde el launcher.

## Estructura del repositorio de la app

```text
<App>/
  Cargo.toml            Workspace: members = ["src-tauri"], exclude = ["ui"]
  ui/                   Frontend Leptos (Trunk). Workspace propio.
    Cargo.toml
    index.html
  src-tauri/            Shell Tauri 2
    Cargo.toml
    tauri.conf.json
  apps/                 (opcional) código legacy que no se publica
  README.md
  LICENSE
  .github/workflows/release.yml
```

Requisitos:

- El ZIP portable debe contener el `.exe` **en la raíz**.
- El `entrypoint` del catálogo debe coincidir exactamente con ese `.exe`.
- El repositorio debe ser público: el launcher descarga el ZIP por HTTPS.

## Copiar la plantilla

```powershell
Copy-Item docs/templates/release-app.yml <App>/.github/workflows/release.yml
```

Sustituye estos marcadores:

| Marcador | Significado | Ejemplo (ASCII Studio) |
| --- | --- | --- |
| `__APP_NAME__` | Nombre visible | `ASCII Studio` |
| `__APP_ID__` | `id` del catálogo: minúsculas, números y guiones | `ascii-studio` |
| `__OWNER__` | Propietario de GitHub | `Infernalcorp` |
| `__REPO__` | Nombre del repositorio | `Ascii-studio` |
| `__TAG_PREFIX__` | Prefijo del tag, **terminado en `v`** | `ascii-studio-v` |
| `__ZIP_PREFIX__` | Prefijo del ZIP, sin versión | `ASCIIStudio` |
| `__ENTRYPOINT__` | Nombre del `.exe` | `ascii-studio.exe` |
| `__ICON__` | Icono integrado | `image` |
| `__SUBTITLE__` | Lema corto en mayúsculas | `IMAGEN + VÍDEO A ASCII` |
| `__DESCRIPTION__` | Descripción de una línea | `Editor profesional de arte ASCII…` |
| `__APP_VERSION__` | Versión por defecto del disparo manual | `3.1.0` |
| `__RELEASE_BODY__` | Párrafo del cuerpo de la release | `Editor profesional…` |
| `__LOGO_FILE__` | Archivo dentro de `assets/logos/` | `ascii-studio.txt` |

El prefijo `__TAG_PREFIX__` se usa para calcular la versión desde el tag:
`ascii-studio-v3.1.0` → `3.1.0`.

La nota que aparece en el catálogo (`changelog`) es el **asunto del commit
etiquetado**. Al crear el tag, escribe un mensaje de commit claro y en una línea.

Si falta el secret `CATALOG_TOKEN`, el flujo termina con un aviso visible en
Actions y el catálogo queda desactualizado: actualízalo a mano (ver
[`catalog.md`](catalog.md)).

## Versión y tag

Antes de publicar, sube la versión en los tres sitios:

- `ui/Cargo.toml` (`[package] version`)
- `src-tauri/Cargo.toml` (`[package] version`)
- `src-tauri/tauri.conf.json` (`version` y, si aplica, el título de la ventana)

`ui/Cargo.lock` se actualiza al compilar. Después:

```powershell
git add -A
git commit -m "Mi App 1.0.0: primera versión"
git push origin main

git tag -a mi-app-v1.0.0 -m "Mi App 1.0.0"
git push origin mi-app-v1.0.0
```

El tag dispara el workflow. No publiques la release a mano: la crea el workflow
con el ZIP, el instalador y `SHA256SUMS.txt`.

## Logo ASCII

- Obligatorio en el catálogo.
- Vive en el repositorio del launcher, **no** en el de la app:
  `infernal-studio/assets/logos/<logo>.txt`.
- Máximo 8 KiB y líneas de hasta 96 columnas.
- Usa `assets/logos/infernal.txt` como referencia de tamaño y estilo.

Si el logo aún no existe, añádelo al monorepo del launcher antes de la primera
publicación; el paso de catálogo fallará si no lo encuentra.

## Secret `CATALOG_TOKEN`

En **Settings → Secrets and variables → Actions** del repositorio de la app:

1. Crea un PAT *fine-grained* con acceso al repositorio
   `Infernalcorp/infernal-studio` y permiso **Contents: Read and write**.
2. Guárdalo como secret `CATALOG_TOKEN`.

Sin el secret el workflow termina correctamente pero **omite** la actualización
del catálogo; en ese caso hazla a mano (ver más abajo).

## Verificar la publicación

1. **Actions** del repositorio de la app: el run debe terminar en verde.
2. **Releases**: debe existir `<id>-v<versión>` con el ZIP portable, el
   instalador y `SHA256SUMS.txt`.
3. **Catálogo**: debe aparecer un commit `catalog: <App> <versión>` en
   `Infernalcorp/infernal-studio` con la nueva `version`, `url`, `sha256` y
   `size`.
4. Valida el catálogo:

   ```powershell
   cargo run -p infernal-cli -- catalog check catalog/catalog.json
   ```

5. Abre el launcher y usa **Buscar actualizaciones**. La app debe aparecer con
   la versión nueva.

## Actualización manual del catálogo

Si el workflow no pudo actualizar el catálogo (sin `CATALOG_TOKEN`, token
caducado o permisos insuficientes), hazlo desde el monorepo del launcher:

```powershell
# Descarga el ZIP de la release publicada y calcula hash y tamaño
cargo run -p infernal-cli -- catalog add `
  --catalog catalog/catalog.json `
  --id mi-app `
  --name "Mi App" `
  --version 1.0.0 `
  --description "Qué hace mi app." `
  --subtitle "LEMA CORTO" `
  --icon "code" `
  --repo "https://github.com/Infernalcorp/Mi-App" `
  --entrypoint "mi-app.exe" `
  --zip "dist/MiApp-1.0.0-windows-x64.zip" `
  --url "https://github.com/Infernalcorp/Mi-App/releases/download/mi-app-v1.0.0/MiApp-1.0.0-windows-x64.zip" `
  --logo-file "assets/logos/mi-app.txt" `
  --changelog "Primera versión pública."

cargo run -p infernal-cli -- catalog check catalog/catalog.json
git add catalog/catalog.json
git commit -m "catalog: Mi App 1.0.0"
git push
```

No vuelvas a ejecutar todo el workflow solo por el catálogo: la release ya está
publicada y los assets no cambian.

## Problemas frecuentes

| Síntoma | Causa probable |
| --- | --- |
| Falla `cargo clippy … -D warnings` | Warnings nuevos en `ui/`. Corrígelos; el CI no acepta warnings. |
| `No se encontró <exe>` | `__ENTRYPOINT__` no coincide con el binario real (`src-tauri/Cargo.toml` / `tauri.conf.json`). |
| El catálogo no cambia y el run es verde | Falta `CATALOG_TOKEN`; actualiza a mano. |
| `catalog add` rechaza el logo | No existe en `assets/logos/`, supera 8 KiB o tiene líneas de más de 96 columnas. |
| La app no ve la versión nueva | El catálogo remoto aún no se ha actualizado, o el launcher está en caché/offline. Reintenta **Buscar actualizaciones**. |
| Tag en el commit equivocado | Borra el tag remoto, deja la release como borrador/elimínala, reetiqueta el commit correcto y vuelve a empujar. |

## Referencia real: ASCII Studio 3.4.2

- Repositorio: `https://github.com/Infernalcorp/Ascii-studio`
- Tag: `ascii-studio-v3.4.2`
- ZIP: `ASCIIStudio-3.4.2-windows-x64.zip`
- Entrypoint: `ascii-studio.exe`
- Workflow: `.github/workflows/release.yml`
- Catálogo: entrada `ascii-studio` en `catalog/catalog.json`
