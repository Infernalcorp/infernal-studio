## Qué cambia

## Por qué

## Cómo se probó

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test -p infernal-launcher -p infernal-protocol -p infernal-hub`
- [ ] `cargo check --manifest-path launcher/ui/Cargo.toml --target wasm32-unknown-unknown`
- [ ] Prueba manual del flujo afectado

## Notas para revisión

Capturas o GIF si hay cambios visuales.
