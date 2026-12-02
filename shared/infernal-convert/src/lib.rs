//! Conversión de imágenes y frames a ASCII.
//!
//! El mismo núcleo se usará para vídeo, imágenes y generación de logos.

use std::path::Path;

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use image::{imageops::FilterType, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const DEFAULT_CHARS: &str = " .:-=+*#%@";
pub const DEFAULT_FONT: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AsciiOptions {
    pub width: usize,
    pub chars: String,
    /// `false`: zonas oscuras usan caracteres densos (silueta).
    /// `true`: luminancia normal (zonas claras densas).
    pub invert: bool,
    pub cell_w: u32,
    pub cell_h: u32,
    pub foreground: [u8; 3],
    pub background: [u8; 3],
    pub monochrome: bool,
}

impl Default for AsciiOptions {
    fn default() -> Self {
        Self {
            width: 100,
            chars: DEFAULT_CHARS.to_string(),
            invert: false,
            cell_w: 8,
            cell_h: 14,
            foreground: [245, 245, 245],
            background: [11, 11, 12],
            monochrome: true,
        }
    }
}

impl AsciiOptions {
    pub fn normalized_chars(&self) -> String {
        let mut chars = if self.chars.is_empty() {
            DEFAULT_CHARS.to_string()
        } else {
            self.chars.clone()
        };
        if chars.chars().count() == 1 {
            chars.push(' ');
        }
        chars
    }
}

#[derive(Debug, Clone)]
pub struct AsciiFrame {
    pub rows: Vec<String>,
    pub colors: Vec<[u8; 3]>,
    pub width: usize,
    pub height: usize,
}

impl AsciiFrame {
    pub fn text(&self) -> String {
        self.rows.join("\n")
    }

    pub fn html(&self) -> String {
        let escaped = self
            .text()
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        format!(
            "<!doctype html><meta charset=\"utf-8\"><title>ASCII</title>\
             <style>body{{margin:0;background:#0b0b0c;color:#f5f5f5;}}\
             pre{{font:14px/1.0 'JetBrains Mono',monospace;padding:24px;}}</style>\
             <pre>{escaped}</pre>"
        )
    }
}

#[derive(Debug, Error)]
pub enum ConvertError {
    #[error("no se pudo abrir la imagen: {0}")]
    Image(#[from] image::ImageError),
    #[error("no se pudo leer el archivo: {0}")]
    Io(#[from] std::io::Error),
    #[error("fuente inválida")]
    Font,
    #[error("ancho inválido")]
    InvalidWidth,
}

/// Carga una imagen y la convierte a ASCII.
pub fn convert_image_path(
    path: impl AsRef<Path>,
    options: &AsciiOptions,
) -> Result<AsciiFrame, ConvertError> {
    let image = image::open(path)?;
    Ok(convert_image(&image.to_rgba8(), options))
}

/// Convierte un buffer RGBA a ASCII.
pub fn convert_image(image: &RgbaImage, options: &AsciiOptions) -> AsciiFrame {
    let width = options.width.max(1);
    let (source_w, source_h) = image.dimensions();
    if source_w == 0 || source_h == 0 {
        return AsciiFrame {
            rows: Vec::new(),
            colors: Vec::new(),
            width: 0,
            height: 0,
        };
    }

    // Relación de aspecto de celda: un carácter es aproximadamente el doble
    // de alto que de ancho.
    let height = ((source_h as f32 / source_w as f32) * width as f32 * 0.5)
        .round()
        .max(1.0) as u32;

    let resized = image::imageops::resize(image, width as u32, height, FilterType::Lanczos3);
    let chars: Vec<char> = options.normalized_chars().chars().collect();
    let n = chars.len();
    let mut rows = Vec::with_capacity(height as usize);
    let mut colors = Vec::with_capacity(width * height as usize);

    for y in 0..height {
        let mut row = String::with_capacity(width);
        for x in 0..width as u32 {
            let pixel = resized.get_pixel(x, y).0;
            let [r, g, b, a] = pixel;
            let alpha = a as f32 / 255.0;
            let bg = options.background;
            let blended = [
                (r as f32 * alpha + bg[0] as f32 * (1.0 - alpha)) as u8,
                (g as f32 * alpha + bg[1] as f32 * (1.0 - alpha)) as u8,
                (b as f32 * alpha + bg[2] as f32 * (1.0 - alpha)) as u8,
            ];
            let luma = 0.2126 * blended[0] as f32
                + 0.7152 * blended[1] as f32
                + 0.0722 * blended[2] as f32;
            let mut tone = luma / 255.0;
            if !options.invert {
                tone = 1.0 - tone;
            }
            let index = ((tone * (n - 1) as f32).round() as usize).min(n - 1);
            row.push(chars[index]);
            colors.push(blended);
        }
        rows.push(row);
    }

    AsciiFrame {
        rows,
        colors,
        width,
        height: height as usize,
    }
}

/// Rasteriza el frame con la fuente monoespaciada incluida.
pub fn render_png(frame: &AsciiFrame, options: &AsciiOptions) -> Result<RgbaImage, ConvertError> {
    let font = FontRef::try_from_slice(DEFAULT_FONT).map_err(|_| ConvertError::Font)?;
    let cell_w = options.cell_w.max(2);
    let cell_h = options.cell_h.max(4);
    let out_w = frame.width as u32 * cell_w;
    let out_h = frame.height as u32 * cell_h;
    let mut out = RgbaImage::from_pixel(
        out_w.max(1),
        out_h.max(1),
        Rgba([
            options.background[0],
            options.background[1],
            options.background[2],
            255,
        ]),
    );

    let scale = PxScale::from(cell_h as f32 * 0.86);
    let scaled = font.as_scaled(scale);
    let ascent = scaled.ascent();

    for (row_idx, row) in frame.rows.iter().enumerate() {
        for (col_idx, ch) in row.chars().enumerate() {
            if ch == ' ' {
                continue;
            }
            let glyph_id = font.glyph_id(ch);
            let glyph = glyph_id.with_scale_and_position(
                scale,
                ab_glyph::point(
                    (col_idx as f32 * cell_w as f32) + 1.0,
                    (row_idx as f32 * cell_h as f32) + ascent,
                ),
            );
            let Some(outlined) = font.outline_glyph(glyph) else {
                continue;
            };
            let bounds = outlined.px_bounds();
            let color = if options.monochrome {
                options.foreground
            } else {
                frame
                    .colors
                    .get(row_idx * frame.width + col_idx)
                    .copied()
                    .unwrap_or(options.foreground)
            };
            outlined.draw(|gx, gy, coverage| {
                let px = bounds.min.x as i32 + gx as i32;
                let py = bounds.min.y as i32 + gy as i32;
                if px < 0 || py < 0 || px >= out_w as i32 || py >= out_h as i32 {
                    return;
                }
                let dst = out.get_pixel_mut(px as u32, py as u32);
                let alpha = coverage.clamp(0.0, 1.0);
                for channel in 0..3 {
                    let src = color[channel] as f32;
                    let base = dst.0[channel] as f32;
                    dst.0[channel] = (base * (1.0 - alpha) + src * alpha) as u8;
                }
            });
        }
    }

    Ok(out)
}

pub fn save_png(
    frame: &AsciiFrame,
    options: &AsciiOptions,
    path: impl AsRef<Path>,
) -> Result<(), ConvertError> {
    render_png(frame, options)?.save(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn image_2x2() -> RgbaImage {
        let mut image = RgbaImage::new(2, 2);
        image.put_pixel(0, 0, Rgba([0, 0, 0, 255]));
        image.put_pixel(1, 0, Rgba([255, 255, 255, 255]));
        image.put_pixel(0, 1, Rgba([0, 0, 0, 255]));
        image.put_pixel(1, 1, Rgba([255, 255, 255, 255]));
        image
    }

    #[test]
    fn dark_pixels_use_dense_chars_by_default() {
        let options = AsciiOptions {
            width: 2,
            chars: " .#".into(),
            ..Default::default()
        };
        let frame = convert_image(&image_2x2(), &options);
        assert_eq!(frame.rows[0].chars().next(), Some('#'));
        assert_eq!(frame.rows[0].chars().nth(1), Some(' '));
    }

    #[test]
    fn invert_flips_mapping() {
        let options = AsciiOptions {
            width: 2,
            chars: " .#".into(),
            invert: true,
            ..Default::default()
        };
        let frame = convert_image(&image_2x2(), &options);
        assert_eq!(frame.rows[0].chars().next(), Some(' '));
        assert_eq!(frame.rows[0].chars().nth(1), Some('#'));
    }

    #[test]
    fn png_has_expected_dimensions() {
        let options = AsciiOptions {
            width: 2,
            chars: " .#".into(),
            cell_w: 8,
            cell_h: 14,
            ..Default::default()
        };
        let frame = convert_image(&image_2x2(), &options);
        let png = render_png(&frame, &options).unwrap();
        assert_eq!(png.dimensions(), (16, 14));
    }

    #[test]
    fn html_is_escaped() {
        let frame = AsciiFrame {
            rows: vec!["<&>".into()],
            colors: vec![[255, 255, 255]],
            width: 3,
            height: 1,
        };
        let html = frame.html();
        assert!(html.contains("&lt;&amp;&gt;"));
    }
}
