# Contribuir a Infernal Studio

Gracias por querer mejorar el proyecto. Este documento resume el flujo de
trabajo y las comprobaciones obligatorias.

## Requisitos

- Windows 10/11 x64 con WebView2.
- Rust estable (`rust-toolchain.toml` fija `stable`).
- [Trunk](https://trunkrs.dev/) para la interfaz (`cargo install trunk --locked`).
- Node.js solo para la CLI de Tauri (`npx @tauri-apps/cli@2`).

En esta máquina MSVC no tiene `link.exe`; se usa GNU con override local y un
`CARGO_TARGET_DIR` sin espacios. En CI se compila con MSVC.

## Flujo

1. Crea una rama desde `main`: `feat/...`, `fix/...`, `docs/...`.
2. Haz cambios pequeños y enfocados.
3. Ejecuta la verificación completa.
4. Abre un Pull Request con la plantilla y describe el qué y el porqué.

## Verificación obligatoria

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p infernal-launcher -p infernal-protocol -p infernal-hub
cargo run -p infernal-cli -- catalog check catalog/catalog.json
cargo check --manifest-path launcher/ui/Cargo.toml --target wasm32-unknown-unknown
cargo clippy --manifest-path launcher/ui/Cargo.toml --target wasm32-unknown-unknown -- -D warnings
```

La CI (`.github/workflows/ci.yml`) repite estas comprobaciones.

## Estilo

- Rust: `rustfmt` y `clippy -D warnings`; sin `unwrap()` en rutas de usuario.
- UI: Leptos CSR, monocromo, iconos Lucide embebidos; sin dependencias de red.
- Textos de interfaz en español, tono directo y sin jerga innecesaria.
- Commits convencionales: `feat:`, `fix:`, `docs:`, `chore:`, `ci:`.

## Catálogo y apps

- El contrato vive en `shared/infernal-protocol`.
- Publica con `infernal-cli catalog add`; no edites el JSON a mano.
- Cada app necesita `logo_ascii` y, opcionalmente, `icon` (clave integrada).

## Seguridad

No publiques secretos ni rutas personales. Para vulnerabilidades, sigue
[SECURITY.md](SECURITY.md).
