# Terceros y licencias

## Launcher

| Componente | Licencia |
| --- | --- |
| Tauri 2 | MIT / Apache-2.0 |
| Leptos 0.6 | MIT |
| Lucide (iconos SVG) | ISC |
| Space Grotesk | SIL Open Font License 1.1 |
| JetBrains Mono | SIL Open Font License 1.1 |
| Crates de Rust | MIT / Apache-2.0 (ver `Cargo.lock`) |

## ASCII Studio 3.0

| Componente | Licencia |
| --- | --- |
| Tauri 2 | MIT / Apache-2.0 |
| Leptos 0.6 | MIT |
| Lucide (iconos SVG) | ISC |
| JetBrains Mono | SIL Open Font License 1.1 |
| `base64`, `rfd`, `serde` | MIT / Apache-2.0 |
| Crates de Rust | MIT / Apache-2.0 (ver `Cargo.lock`) |

El motor de conversión, el modelo de celdas/capas y los exportadores son código
propio (MIT). No se distribuye ningún binario de Python en esta app.

## ASCII Video Studio (paquete 2.2.0)

| Componente | Licencia | Nota |
| --- | --- | --- |
| PyQt6 / Qt 6 | GPLv3 o comercial | **Obligación GPL**: el binario se distribuye junto al código fuente público del mismo tag. Migración a PySide6 (LGPL) o al port Rust recomendada. |
| OpenCV (opencv-python) | Apache-2.0 | |
| NumPy | BSD-3-Clause | |
| Pillow | HPND | |
| tqdm | MPL-2.0 / MIT | |
| Motor `ascii_engine` | MIT | Código propio (Rust) |

La app Python es una medida temporal; el objetivo es el port nativo en Rust
(ver `docs/roadmap.md`), que elimina la dependencia de Qt/PyQt y reduce el
tamaño de ~104 MB a unos pocos MB.
