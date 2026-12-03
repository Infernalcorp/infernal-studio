# Instalador y distribución

## Objetivo

Un instalador de Windows que coloque el launcher, lo registre en el menú Inicio
y permita desinstalarlo sin tocar las apps instaladas por el hub.

## Artefactos

- `Infernal Studio_0.5.0_x64-setup.exe` — instalador NSIS generado por Tauri.
- `infernal-launcher.exe` — binario del launcher.
- `mi-app-x.y.z-windows-x64.zip` — ZIP portable de cada app, publicado en su
  propio repositorio y referenciado por el catálogo.

## Generar el instalador

```powershell
$env:PATH = "$env:USERPROFILE\w64devkit\bin;$env:USERPROFILE\.cargo\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "$env:TEMP\opencode\infernal-target"
cd launcher
npx --yes @tauri-apps/cli@2 build
```

Salida:

```text
launcher/src-tauri/target/release/bundle/nsis/Infernal Studio_0.5.0_x64-setup.exe
```

Configuración relevante en `launcher/src-tauri/tauri.conf.json`:

- `bundle.active: true`
- `bundle.targets: ["nsis"]`
- `bundle.icon: ["icons/icon.ico"]`
- CSP restrictiva con soporte WASM e IPC.

## Flujo del usuario

1. Instala el launcher.
2. El launcher consulta el catálogo remoto y muestra las apps disponibles.
3. Al instalar, descarga el ZIP desde GitHub Releases, verifica SHA-256 y lo
   extrae en `%LOCALAPPDATA%\InfernalStudio\apps\<id>\<versión>\`.
4. Puede actualizar, cambiar de versión o desinstalar desde la interfaz.
5. Desinstalar el launcher **no borra** las apps instaladas; el usuario puede
   eliminarlas desde la propia app o borrando `%LOCALAPPDATA%\InfernalStudio`.

## Release del launcher

El workflow `.github/workflows/release-launcher.yml` se dispara al empujar una
etiqueta `launcher-vX.Y.Z`:

1. Compila y ejecuta los tests del contrato y del hub.
2. Genera el instalador NSIS con la CLI de Tauri.
3. Recoge los artefactos de `bundle/`.
4. Publica una release de GitHub con notas generadas.

El auto-checker del launcher detecta el `tag_name` y abre la release.

El launcher consulta `releases/latest`, descarga el `setup.exe`, verifica su
SHA-256 contra `SHA256SUMS.txt` y lo ejecuta con `/S /UPDATE /R` para
actualizarse en silencio y reabrirse. Si la descarga falla, ofrece abrir la
página de la release como respaldo.

La firma de código (Azure Trusted Signing) queda preparada como siguiente paso
para eliminar los avisos de SmartScreen y los falsos positivos de antivirus.

Variables opcionales del workflow:

- `TAURI_SIGNING_PRIVATE_KEY`
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`

Sin esas variables el instalador se publica sin firma.

## Requisitos de build

- Windows 10/11 x64.
- WebView2.
- Rust estable con el target `wasm32-unknown-unknown`.
- Trunk (`cargo install trunk --locked`).
- Node.js solo para la CLI de Tauri.
- MSVC Build Tools para releases (recomendado). GNU funciona con
  `CARGO_TARGET_DIR` sin espacios.

## Limpieza

- El launcher no escribe en el registro más allá de lo que hace el instalador
  NSIS.
- La integración con ArtCraft es de solo lectura y nunca modifica su registro.
- Los logs y diagnósticos viven en `%LOCALAPPDATA%\InfernalStudio\logs`.
