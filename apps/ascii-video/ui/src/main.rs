use std::io::Cursor;

use infernal_convert::{AsciiFrame, AsciiOptions};
use leptos::*;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{FileReader, HtmlInputElement};

const SIGIL: &str = include_str!("../../../../assets/logos/infernal.txt");
const CLASSIC: &str = " .:-=+*#%@";
const BLOCKS: &str = " ░▒▓█";
const DETAIL: &str = " .'`^\",:;Il!i><~+_-?][}{1)(|\\/tfjrxnuvczXYUJCLQ0OZmwqpdbkhao*#MW&8%B@$";

fn main() {
    console_error_panic_hook::set_once();
    mount_to_body(App);
}

fn render_frame(
    bytes: &[u8],
    width: usize,
    chars: &str,
    invert: bool,
) -> Result<(AsciiFrame, AsciiOptions), String> {
    let image = image::load_from_memory(bytes).map_err(|e| format!("Imagen inválida: {e}"))?;
    let options = AsciiOptions {
        width,
        chars: chars.to_string(),
        invert,
        ..Default::default()
    };
    let frame = infernal_convert::convert_image(&image.to_rgba8(), &options);
    Ok((frame, options))
}

fn render_bytes(bytes: &[u8], width: usize, chars: &str, invert: bool) -> Result<String, String> {
    render_frame(bytes, width, chars, invert).map(|(frame, _)| frame.text())
}

fn download_bytes(name: &str, mime: &str, bytes: &[u8]) -> Result<(), String> {
    let array = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::new();
    parts.push(&array);
    let bag = web_sys::BlobPropertyBag::new();
    bag.set_type(mime);
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &bag)
        .map_err(|_| "No se pudo crear el archivo".to_string())?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)
        .map_err(|_| "No se pudo crear la descarga".to_string())?;
    let document = web_sys::window()
        .and_then(|window| window.document())
        .ok_or_else(|| "Sin documento".to_string())?;
    let anchor: web_sys::HtmlAnchorElement = document
        .create_element("a")
        .map_err(|_| "No se pudo crear el enlace".to_string())?
        .dyn_into()
        .map_err(|_| "Enlace inválido".to_string())?;
    anchor.set_href(&url);
    anchor.set_download(name);
    if let Some(body) = document.body() {
        let _ = body.append_child(&anchor);
    }
    anchor.click();
    if let Some(body) = document.body() {
        let _ = body.remove_child(&anchor);
    }
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}

fn encode_png(frame: &AsciiFrame, options: &AsciiOptions) -> Result<Vec<u8>, String> {
    let png = infernal_convert::render_png(frame, options).map_err(|e| e.to_string())?;
    let mut out = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(png)
        .write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

#[component]
fn App() -> impl IntoView {
    let (source, set_source) = create_signal::<Option<Vec<u8>>>(None);
    let (file_name, set_file_name) = create_signal(String::from("Sin archivo"));
    let (preview, set_preview) = create_signal(String::new());
    let (error, set_error) = create_signal(String::new());
    let (width, set_width) = create_signal(100usize);
    let (chars, set_chars) = create_signal(CLASSIC.to_string());
    let (invert, set_invert) = create_signal(false);
    let (status, set_status) = create_signal("Esperando una imagen".to_string());

    create_effect(move |_| {
        let Some(bytes) = source.get() else {
            return;
        };
        match render_bytes(&bytes, width.get(), &chars.get(), invert.get()) {
            Ok(text) => {
                let rows = text.lines().count();
                let cols = text.lines().next().map(|l| l.chars().count()).unwrap_or(0);
                set_preview.set(text);
                set_error.set(String::new());
                set_status.set(format!("{cols} × {rows} caracteres · motor Rust/WASM"));
            }
            Err(message) => {
                set_error.set(message);
                set_preview.set(String::new());
            }
        }
    });

    let export_txt = move |_| {
        let Some(bytes) = source.get() else {
            set_status.set("Carga una imagen antes de exportar".into());
            return;
        };
        match render_frame(&bytes, width.get(), &chars.get(), invert.get()) {
            Ok((frame, _)) => match download_bytes("ascii.txt", "text/plain", frame.text().as_bytes()) {
                Ok(()) => set_status.set("TXT exportado".into()),
                Err(message) => set_error.set(message),
            },
            Err(message) => set_error.set(message),
        }
    };

    let export_html = move |_| {
        let Some(bytes) = source.get() else {
            set_status.set("Carga una imagen antes de exportar".into());
            return;
        };
        match render_frame(&bytes, width.get(), &chars.get(), invert.get()) {
            Ok((frame, _)) => match download_bytes("ascii.html", "text/html", frame.html().as_bytes()) {
                Ok(()) => set_status.set("HTML exportado".into()),
                Err(message) => set_error.set(message),
            },
            Err(message) => set_error.set(message),
        }
    };

    let export_png = move |_| {
        let Some(bytes) = source.get() else {
            set_status.set("Carga una imagen antes de exportar".into());
            return;
        };
        match render_frame(&bytes, width.get(), &chars.get(), invert.get()) {
            Ok((frame, options)) => match encode_png(&frame, &options) {
                Ok(bytes) => match download_bytes("ascii.png", "image/png", &bytes) {
                    Ok(()) => set_status.set("PNG exportado".into()),
                    Err(message) => set_error.set(message),
                },
                Err(message) => set_error.set(message),
            },
            Err(message) => set_error.set(message),
        }
    };

    let on_file = move |ev: web_sys::Event| {
        let input: HtmlInputElement = event_target(&ev);
        let Some(files) = input.files() else {
            return;
        };
        let Some(file) = files.get(0) else {
            return;
        };
        let name = file.name();
        set_file_name.set(name.clone());
        set_status.set(format!("Leyendo {name}…"));
        let reader = FileReader::new().expect("FileReader");
        let reader_for_cb = reader.clone();
        let callback = Closure::once(move |_: web_sys::Event| {
            let Ok(result) = reader_for_cb.result() else {
                set_error.set("No se pudo leer el archivo".into());
                return;
            };
            let bytes = js_sys::Uint8Array::new(&result).to_vec();
            set_source.set(Some(bytes));
        });
        reader.set_onload(Some(callback.as_ref().unchecked_ref()));
        callback.forget();
        if reader.read_as_array_buffer(&file).is_err() {
            set_error.set("No se pudo leer el archivo".into());
        }
    };

    view! {
        <div class="studio-shell">
            <header class="studio-topbar" data-tauri-drag-region="true">
                <div class="studio-brand" data-tauri-drag-region="true">
                    <pre class="studio-sigil" aria-hidden="true">{SIGIL}</pre>
                    <div>
                        <div class="studio-wordmark">"ASCII VIDEO STUDIO"</div>
                        <div class="studio-suite">"INFERNAL / IMAGEN + VÍDEO"</div>
                    </div>
                </div>
                <div class="studio-actions">
                    <span class="studio-state">"MOTOR RUST"</span>
                    <span class="window-sep"></span>
                    <button
                        class="window-button"
                        title="Minimizar"
                        on:click=move |_| { let _ = js_sys::eval("window.infernalWindow && window.infernalWindow('minimize')"); }
                    >"−"</button>
                    <button
                        class="window-button"
                        title="Maximizar"
                        on:click=move |_| { let _ = js_sys::eval("window.infernalWindow && window.infernalWindow('maximize')"); }
                    >"□"</button>
                    <button
                        class="window-button close"
                        title="Cerrar"
                        on:click=move |_| { let _ = js_sys::eval("window.infernalWindow && window.infernalWindow('close')"); }
                    >"×"</button>
                </div>
            </header>

            <div class="studio-body">
                <aside class="studio-sidebar">
                    <div class="side-label">"ENTRADA"</div>
                    <label class="dropzone">
                        <input type="file" accept="image/*" on:change=on_file />
                        <span class="drop-icon">"[ + ]"</span>
                        <span class="drop-title">"CARGAR IMAGEN"</span>
                        <span class="drop-hint">"PNG · JPG · WEBP · GIF · BMP"</span>
                    </label>
                    <div class="file-name">{move || file_name.get()}</div>

                    <div class="side-label spaced">"PRESETS"</div>
                    <div class="preset-list">
                        <button class="preset" on:click=move |_| set_chars.set(CLASSIC.into())>"CLÁSICO"</button>
                        <button class="preset" on:click=move |_| set_chars.set(BLOCKS.into())>"BLOQUES"</button>
                        <button class="preset" on:click=move |_| set_chars.set(DETAIL.into())>"DETALLE"</button>
                    </div>

                    <div class="side-label spaced">"SALIDA"</div>
                    <label class="field">
                        <span>"ANCHO"</span>
                        <b>{move || width.get()}</b>
                    </label>
                    <input
                        class="range"
                        type="range"
                        min="40"
                        max="220"
                        step="1"
                        prop:value=move || width.get().to_string()
                        on:input=move |ev| {
                            if let Ok(value) = event_target_value(&ev).parse::<usize>() {
                                set_width.set(value.clamp(40, 220));
                            }
                        }
                    />
                    <label class="check">
                        <input
                            type="checkbox"
                            prop:checked=move || invert.get()
                            on:change=move |ev| set_invert.set(event_target_checked(&ev))
                        />
                        <span>"INVERTIR LUMINANCIA"</span>
                    </label>
                    <label class="chars">
                        <span>"CARACTERES"</span>
                        <input
                            type="text"
                            prop:value=move || chars.get()
                            on:input=move |ev| set_chars.set(event_target_value(&ev))
                        />
                    </label>
                    <p class="side-note">"El vídeo se integra en la fase de estudio. La imagen ya usa el motor nativo compartido."</p>
                </aside>

                <main class="studio-main">
                    <div class="preview-head">
                        <span>"PREVISUALIZACIÓN"</span>
                        <div class="preview-tools">
                            <span class="preview-meta">{move || status.get()}</span>
                            <button class="export" on:click=export_txt title="Descargar TXT">"TXT"</button>
                            <button class="export" on:click=export_html title="Descargar HTML">"HTML"</button>
                            <button class="export" on:click=export_png title="Descargar PNG">"PNG"</button>
                        </div>
                    </div>
                    <div class="preview-frame">
                        <Show when=move || !error.get().is_empty()>
                            <div class="preview-error">{move || error.get()}</div>
                        </Show>
                        <Show when=move || preview.get().is_empty() && error.get().is_empty()>
                            <div class="preview-empty">
                                <pre aria-hidden="true">{SIGIL}</pre>
                                <span>"Carga una imagen para verla en ASCII"</span>
                            </div>
                        </Show>
                        <pre class="ascii-preview">{move || preview.get()}</pre>
                    </div>
                </main>
            </div>

            <footer class="studio-footer">
                <span>"IMAGEN → ASCII · RUST / WASM"</span>
                <span>"VÍDEO: FASE 4 · FFMPEG SIDECAR"</span>
            </footer>
        </div>
    }
}
