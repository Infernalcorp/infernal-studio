//! Motor de conversión y operaciones de imagen/celdas.
//!
//! La pieza diferencial es la **rampa calibrada**: cada glifo se rasteriza con la
//! fuente real, se mide su tinta y se ordena por cobertura. El mapeo de tonos y el
//! *shape matching* usan esas máscaras de 8x12 en lugar de suposiciones.

use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, ImageData};

use crate::model::{Cell, Rgb, BLACK, WHITE};

pub const GW: usize = 8;
pub const GH: usize = 12;
const FONT: &str = "'JetBrains Mono', 'Cascadia Mono', Consolas, monospace";

pub struct Charset {
    pub id: &'static str,
    pub name: &'static str,
    pub glyphs: &'static str,
    pub note: &'static str,
}

pub const CHARSETS: &[Charset] = &[
    Charset {
        id: "tonos",
        name: "Tonos clásicos",
        glyphs: " .:-=+*#%@",
        note: "Rampa tradicional de 10 niveles",
    },
    Charset {
        id: "ascii",
        name: "ASCII extendido",
        glyphs: " .,:;i1tfLCG08@",
        note: "Más granularidad para fotografía",
    },
    Charset {
        id: "bloques",
        name: "Bloques",
        glyphs: " ░▒▓█",
        note: "Cinco densidades, look de terminal",
    },
    Charset {
        id: "finos",
        name: "Bloques finos",
        glyphs: " ▁▂▃▄▅▆▇█",
        note: "Barras verticales de 8 niveles",
    },
    Charset {
        id: "puntos",
        name: "Puntos",
        glyphs: " .·•●",
        note: "Minimalista y limpio",
    },
    Charset {
        id: "lineas",
        name: "Líneas",
        glyphs: " -_=≡",
        note: "Trazos horizontales",
    },
    Charset {
        id: "simbolos",
        name: "Símbolos",
        glyphs: " ·+×*#@",
        note: "Mezcla expresiva",
    },
    Charset {
        id: "retro",
        name: "Retro",
        glyphs: " .oO0@",
        note: "Sabor de terminal antigua",
    },
    Charset {
        id: "matrix",
        name: "Matrix",
        glyphs: " 01",
        note: "Dos estados, binario puro",
    },
    Charset {
        id: "braille",
        name: "Braille",
        glyphs: " ⠁⠉⠋⠛⠟⠿⣿",
        note: "Puntos en 2x4, máxima resolución",
    },
    Charset {
        id: "compacto",
        name: "Compacto",
        glyphs: " .*#",
        note: "Cuatro niveles, ideal para texto",
    },
];

impl Charset {
    pub fn chars(&self) -> Vec<char> {
        unique_chars(self.glyphs)
    }
}

fn unique_chars(text: &str) -> Vec<char> {
    let mut out = Vec::new();
    for c in text.chars() {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    if out.is_empty() {
        out.push(' ');
    }
    out
}

pub fn charset_chars(settings: &ImportSettings) -> Vec<char> {
    if settings.charset == usize::MAX {
        let mut chars = unique_chars(&settings.custom);
        if chars.is_empty() {
            chars.push(' ');
        }
        chars
    } else {
        CHARSETS
            .get(settings.charset)
            .map(|c| c.chars())
            .unwrap_or_else(|| CHARSETS[0].chars())
    }
}

#[derive(Clone)]
pub struct GlyphSet {
    pub chars: Vec<char>,
    /// Cobertura de tinta normalizada 0..1 por glifo.
    pub ink: Vec<f32>,
    /// Máscaras GW*GH con valores 0..1.
    pub masks: Vec<Vec<f32>>,
    /// Índices ordenados de menos a más tinta.
    pub ordered: Vec<usize>,
}

impl Default for GlyphSet {
    fn default() -> Self {
        let chars = unique_chars(" .:-=+*#%@");
        let n = chars.len();
        Self {
            chars,
            ink: vec![0.0; n],
            masks: vec![Vec::new(); n],
            ordered: (0..n).collect(),
        }
    }
}

impl GlyphSet {
    pub fn build(chars: &[char]) -> Self {
        let chars = if chars.is_empty() {
            vec![' ']
        } else {
            chars.to_vec()
        };
        let n = chars.len();
        let mut masks = vec![vec![0.0f32; GW * GH]; n];
        if let Some(ctx) = measure_context() {
            ctx.set_text_align("center");
            ctx.set_text_baseline("middle");
            ctx.set_font(&format!("13px {FONT}"));
            for (i, ch) in chars.iter().enumerate() {
                ctx.clear_rect(0.0, 0.0, GW as f64, GH as f64);
                let text = ch.to_string();
                let _ = ctx.fill_text(&text, GW as f64 / 2.0, GH as f64 / 2.0 + 0.5);
                if let Ok(data) = ctx.get_image_data(0.0, 0.0, GW as f64, GH as f64) {
                    let bytes = data.data();
                    let bytes: &[u8] = &bytes;
                    for p in 0..GW * GH {
                        masks[i][p] = bytes[p * 4 + 3] as f32 / 255.0;
                    }
                }
            }
        }
        let sums: Vec<f32> = masks.iter().map(|m| m.iter().sum()).collect();
        let max = sums.iter().cloned().fold(0.0f32, f32::max).max(1.0);
        let ink: Vec<f32> = sums
            .iter()
            .map(|s| (s / (GW * GH) as f32) / (max / (GW * GH) as f32))
            .collect();
        let mut ordered: Vec<usize> = (0..n).collect();
        ordered.sort_by(|a, b| {
            ink[*a]
                .partial_cmp(&ink[*b])
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Self {
            chars,
            ink,
            masks,
            ordered,
        }
    }

    pub fn ink_of(&self, index: usize) -> f32 {
        self.ink.get(index).copied().unwrap_or(0.0)
    }

    /// Elige el glifo cuya máscara se parece más a la celda (shape matching).
    /// Usa correlación normalizada para que el brillo no sesgue la elección:
    /// una zona oscura con textura puede usar un glifo denso y una zona clara
    /// y plana se resuelve por densidad.
    pub fn match_mask(&self, lum: &[f32]) -> usize {
        let n = lum.len();
        if n == 0 || self.masks.is_empty() {
            return 0;
        }
        let mean_l = lum.iter().sum::<f32>() / n as f32;
        let space = self.chars.iter().position(|c| *c == ' ').unwrap_or(0);
        if mean_l < 0.035 {
            return space;
        }
        let lc: Vec<f32> = lum.iter().map(|v| v - mean_l).collect();
        let lvar: f32 = lc.iter().map(|v| v * v).sum();
        if lvar / (n as f32) < 0.0012 {
            return self.ramp_index(mean_l, false);
        }
        let mut best = self.chars.iter().position(|c| *c != ' ').unwrap_or(0);
        let mut best_score = f32::NEG_INFINITY;
        for i in 0..self.chars.len() {
            if self.chars[i] == ' ' {
                continue;
            }
            let mask = &self.masks[i];
            if mask.len() != n {
                continue;
            }
            let mean_m = mask.iter().sum::<f32>() / n as f32;
            let mut dot = 0.0f32;
            let mut mvar = 0.0f32;
            for p in 0..n {
                let mc = mask[p] - mean_m;
                dot += lc[p] * mc;
                mvar += mc * mc;
            }
            if mvar < 1e-4 {
                continue;
            }
            let score = dot / (lvar * mvar).sqrt();
            if score > best_score {
                best_score = score;
                best = i;
            }
        }
        if best_score == f32::NEG_INFINITY {
            self.ramp_index(mean_l, false)
        } else {
            best
        }
    }

    /// Glifo de la rampa cuya tinta se acerca más al tono pedido (0..1).
    pub fn ramp_index(&self, tone: f32, invert: bool) -> usize {
        let tone = if invert { 1.0 - tone } else { tone };
        // El tono 0 (oscuro) debe usar el glifo con menos tinta y el 1 el más
        // denso: así la imagen se "escribe" con la densidad correcta.
        let target = tone.clamp(0.0, 1.0);
        let mut best = self.ordered[0];
        let mut best_d = f32::INFINITY;
        for &i in &self.ordered {
            let d = (self.ink[i] - target).abs();
            if d < best_d {
                best_d = d;
                best = i;
            }
        }
        best
    }
}

fn measure_context() -> Option<CanvasRenderingContext2d> {
    let window = web_sys::window()?;
    let document = window.document()?;
    let canvas = document
        .create_element("canvas")
        .ok()?
        .dyn_into::<HtmlCanvasElement>()
        .ok()?;
    canvas.set_width(GW as u32);
    canvas.set_height(GH as u32);
    canvas
        .get_context("2d")
        .ok()?
        .and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConvertMode {
    Tone,
    Shape,
    Blocks,
    Braille,
    Edges,
}

impl ConvertMode {
    pub const ALL: [ConvertMode; 5] = [
        ConvertMode::Shape,
        ConvertMode::Tone,
        ConvertMode::Blocks,
        ConvertMode::Braille,
        ConvertMode::Edges,
    ];
    pub fn label(self) -> &'static str {
        match self {
            ConvertMode::Tone => "Tonos (rampa)",
            ConvertMode::Shape => "Shape match (forma)",
            ConvertMode::Blocks => "Bloques 2x2",
            ConvertMode::Braille => "Braille 2x4",
            ConvertMode::Edges => "Bordes (Sobel)",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            ConvertMode::Tone => "Cada celda usa la densidad de tinta más cercana.",
            ConvertMode::Shape => "Compara la forma real de cada glifo con la imagen.",
            ConvertMode::Blocks => "Cuadrantes de bloque: el doble de detalle visual.",
            ConvertMode::Braille => "Puntos 2x4: la mayor resolución del catálogo.",
            ConvertMode::Edges => "Detecta contornos y los dibuja con trazos.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dither {
    None,
    Floyd,
    Bayer,
}

impl Dither {
    pub const ALL: [Dither; 3] = [Dither::None, Dither::Floyd, Dither::Bayer];
    pub fn label(self) -> &'static str {
        match self {
            Dither::None => "Sin dithering",
            Dither::Floyd => "Floyd–Steinberg",
            Dither::Bayer => "Bayer 4x4",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColorMode {
    Mono,
    Source,
    Palette,
    Duotone,
    Terminal,
}

impl ColorMode {
    pub const ALL: [ColorMode; 5] = [
        ColorMode::Source,
        ColorMode::Mono,
        ColorMode::Palette,
        ColorMode::Duotone,
        ColorMode::Terminal,
    ];
    pub fn label(self) -> &'static str {
        match self {
            ColorMode::Mono => "Monocromo",
            ColorMode::Source => "Color original",
            ColorMode::Palette => "Paleta",
            ColorMode::Duotone => "Duotono",
            ColorMode::Terminal => "Fósforo verde",
        }
    }
}

pub struct Palette {
    pub name: &'static str,
    pub colors: &'static [Rgb],
}

pub const PALETTES: &[Palette] = &[
    Palette {
        name: "Infernal",
        colors: &[
            [255, 255, 255],
            [255, 70, 70],
            [255, 160, 90],
            [150, 20, 30],
            [40, 40, 40],
        ],
    },
    Palette {
        name: "Fósforo",
        colors: &[
            [180, 255, 180],
            [80, 220, 110],
            [30, 140, 70],
            [10, 70, 40],
            [5, 25, 15],
        ],
    },
    Palette {
        name: "Ámbar",
        colors: &[
            [255, 230, 170],
            [255, 180, 60],
            [200, 110, 20],
            [100, 50, 10],
            [25, 15, 5],
        ],
    },
    Palette {
        name: "CGA",
        colors: &[
            [255, 255, 255],
            [85, 255, 255],
            [255, 85, 255],
            [255, 255, 85],
            [85, 85, 255],
            [255, 85, 85],
        ],
    },
    Palette {
        name: "C64",
        colors: &[
            [255, 255, 255],
            [160, 160, 255],
            [255, 160, 160],
            [160, 255, 160],
            [255, 255, 160],
        ],
    },
    Palette {
        name: "Hielo",
        colors: &[
            [245, 250, 255],
            [165, 210, 255],
            [90, 150, 220],
            [40, 80, 140],
            [15, 30, 60],
        ],
    },
    Palette {
        name: "Papel",
        colors: &[
            [30, 30, 30],
            [80, 70, 60],
            [140, 120, 100],
            [200, 190, 170],
            [245, 240, 230],
        ],
    },
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ImportSettings {
    pub columns: u32,
    pub charset: usize,
    pub custom: String,
    pub mode: ConvertMode,
    pub dither: Dither,
    pub color_mode: ColorMode,
    pub invert: bool,
    pub brightness: i32,
    pub contrast: i32,
    pub saturation: i32,
    pub gamma: i32,
    pub remove_bg: bool,
    pub bg_tolerance: u32,
    pub mono_fg: Rgb,
    pub bg: Rgb,
    pub palette: usize,
    pub duotone_shadow: Rgb,
    pub duotone_light: Rgb,
}

impl Default for ImportSettings {
    fn default() -> Self {
        Self {
            columns: 120,
            charset: 0,
            custom: String::new(),
            mode: ConvertMode::Shape,
            dither: Dither::None,
            color_mode: ColorMode::Source,
            invert: false,
            brightness: 0,
            contrast: 0,
            saturation: 0,
            gamma: 100,
            remove_bg: false,
            bg_tolerance: 18,
            mono_fg: WHITE,
            bg: BLACK,
            palette: 0,
            duotone_shadow: [20, 20, 20],
            duotone_light: [255, 70, 70],
        }
    }
}

pub struct Converted {
    pub cells: Vec<Cell>,
    pub cols: usize,
    pub rows: usize,
    pub removed: usize,
}

struct Dense {
    cols: usize,
    rows: usize,
    rgb: Vec<Rgb>,
    lum: Vec<f32>,
}

impl Dense {
    fn at(&self, x: usize, y: usize) -> (Rgb, f32) {
        let x = x.min(self.cols.saturating_sub(1));
        let y = y.min(self.rows.saturating_sub(1));
        let i = y * self.cols + x;
        (self.rgb[i], self.lum[i])
    }
}

/// Convierte una imagen RGBA en celdas ASCII.
pub fn convert_image(
    img: &ImageData,
    settings: &ImportSettings,
    glyphs: &GlyphSet,
    aspect: f32,
) -> Converted {
    let sw = img.width() as usize;
    let sh = img.height() as usize;
    if sw == 0 || sh == 0 {
        return Converted {
            cells: Vec::new(),
            cols: 0,
            rows: 0,
            removed: 0,
        };
    }
    let cols = settings.columns.clamp(8, 400) as usize;
    let rows = ((cols as f32) * (sh as f32 / sw as f32) * aspect.clamp(0.4, 1.0)).round() as usize;
    let rows = rows.clamp(4, 600);

    let bytes = img.data();
    let bytes: &[u8] = &bytes;
    let dense = build_dense(bytes, sw, sh, cols, rows, settings);

    let total = cols * rows;
    let mut cells = vec![Cell::default(); total];
    let mut tones = vec![0.0f32; total];
    for y in 0..rows {
        for x in 0..cols {
            let mut tone = cell_lum(&dense, x, y);
            if settings.invert {
                tone = 1.0 - tone;
            }
            tones[y * cols + x] = tone;
        }
    }

    if matches!(settings.mode, ConvertMode::Tone | ConvertMode::Shape)
        && settings.dither != Dither::None
    {
        dither_tones(&mut tones, cols, rows, settings.dither);
    }

    for y in 0..rows {
        for x in 0..cols {
            let idx = y * cols + x;
            let (rgb, lum) = cell_color(&dense, x, y);
            let tone = tones[idx].clamp(0.0, 1.0);
            let (ch, alpha) = match settings.mode {
                ConvertMode::Tone => {
                    let g = glyphs.ramp_index(tone, false);
                    (glyphs.chars[g], if tone < 0.02 { 0 } else { 255 })
                }
                ConvertMode::Shape => {
                    let mut mask = vec![0.0f32; GW * GH];
                    for my in 0..GH {
                        for mx in 0..GW {
                            let sx = x * GW + mx;
                            let sy = y * GH + my;
                            let l = dense.at(sx, sy).1;
                            mask[my * GW + mx] = if settings.invert { 1.0 - l } else { l };
                        }
                    }
                    let g = glyphs.match_mask(&mask);
                    (glyphs.chars[g], if tone < 0.02 { 0 } else { 255 })
                }
                ConvertMode::Blocks => {
                    let (ch, lum_avg) = block_char(&dense, x, y);
                    (ch, if lum_avg < 0.02 { 0 } else { 255 })
                }
                ConvertMode::Braille => {
                    let (ch, dots) = braille_char(&dense, x, y, settings.invert);
                    (ch, if dots == 0 { 0 } else { 255 })
                }
                ConvertMode::Edges => {
                    let (ch, mag) = edge_char(&dense, x, y, cols, rows);
                    (ch, if mag < 0.08 { 0 } else { 255 })
                }
            };
            let fg = pick_color(rgb, lum, settings);
            cells[idx] = Cell {
                ch,
                fg,
                bg: settings.bg,
                a: alpha,
                ba: 0,
            };
        }
    }

    let mut removed = 0;
    if settings.remove_bg {
        removed = remove_background(&mut cells, cols, rows, settings.bg_tolerance);
    }

    Converted {
        cells,
        cols,
        rows,
        removed,
    }
}

fn build_dense(
    bytes: &[u8],
    sw: usize,
    sh: usize,
    cols: usize,
    rows: usize,
    settings: &ImportSettings,
) -> Dense {
    let dw = cols * GW;
    let dh = rows * GH;
    let mut rgb = vec![BLACK; dw * dh];
    let mut lum = vec![0.0f32; dw * dh];
    let sx = sw as f32 / dw as f32;
    let sy = sh as f32 / dh as f32;
    let gamma = (settings.gamma.clamp(20, 300) as f32) / 100.0;
    let contrast = if settings.contrast == 0 {
        1.0
    } else {
        let c = (settings.contrast.clamp(-100, 100) as f32) * 2.55;
        (259.0 * (c + 255.0)) / (255.0 * (259.0 - c))
    };
    let bright = settings.brightness.clamp(-100, 100) as f32 * 1.2;

    for y in 0..dh {
        for x in 0..dw {
            let px = ((x as f32 + 0.5) * sx).floor() as usize;
            let py = ((y as f32 + 0.5) * sy).floor() as usize;
            let px = px.min(sw - 1);
            let py = py.min(sh - 1);
            let i = (py * sw + px) * 4;
            let r = bytes[i] as f32;
            let g = bytes[i + 1] as f32;
            let b = bytes[i + 2] as f32;
            let mut l = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0;
            l = (l + bright / 255.0).clamp(0.0, 1.0);
            if (contrast - 1.0).abs() > f32::EPSILON {
                l = ((l - 0.5) * contrast + 0.5).clamp(0.0, 1.0);
            }
            l = l.powf(1.0 / gamma).clamp(0.0, 1.0);
            let idx = y * dw + x;
            rgb[idx] = [r as u8, g as u8, b as u8];
            lum[idx] = l;
        }
    }
    Dense {
        cols: dw,
        rows: dh,
        rgb,
        lum,
    }
}

fn cell_lum(dense: &Dense, x: usize, y: usize) -> f32 {
    let mut sum = 0.0;
    for my in 0..GH {
        for mx in 0..GW {
            sum += dense.at(x * GW + mx, y * GH + my).1;
        }
    }
    sum / (GW * GH) as f32
}

fn cell_color(dense: &Dense, x: usize, y: usize) -> (Rgb, f32) {
    let (mut r, mut g, mut b) = (0u32, 0u32, 0u32);
    let mut n = 0u32;
    for my in 0..GH {
        for mx in 0..GW {
            let (c, _) = dense.at(x * GW + mx, y * GH + my);
            r += c[0] as u32;
            g += c[1] as u32;
            b += c[2] as u32;
            n += 1;
        }
    }
    let n = n.max(1);
    let rgb = [(r / n) as u8, (g / n) as u8, (b / n) as u8];
    let lum = (0.2126 * rgb[0] as f32 + 0.7152 * rgb[1] as f32 + 0.0722 * rgb[2] as f32) / 255.0;
    (rgb, lum)
}

fn block_char(dense: &Dense, x: usize, y: usize) -> (char, f32) {
    let mut q = [0.0f32; 4];
    for (qi, (qx, qy)) in [(0usize, 0usize), (1, 0), (0, 1), (1, 1)]
        .iter()
        .enumerate()
    {
        let mut sum = 0.0;
        for my in 0..GH / 2 {
            for mx in 0..GW / 2 {
                sum += dense
                    .at(x * GW + qx * (GW / 2) + mx, y * GH + qy * (GH / 2) + my)
                    .1;
            }
        }
        q[qi] = sum / ((GW / 2) * (GH / 2)) as f32;
    }
    let mut bits = 0u8;
    if q[0] > 0.5 {
        bits |= 1;
    }
    if q[1] > 0.5 {
        bits |= 2;
    }
    if q[2] > 0.5 {
        bits |= 4;
    }
    if q[3] > 0.5 {
        bits |= 8;
    }
    const BLOCKS: [char; 16] = [
        ' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▗', '▚', '▐', '▜', '▄', '▙', '▟', '█',
    ];
    let avg = (q[0] + q[1] + q[2] + q[3]) / 4.0;
    (BLOCKS[bits as usize], avg)
}

fn braille_char(dense: &Dense, x: usize, y: usize, invert: bool) -> (char, u32) {
    // Dots: 1..8 con posiciones (col, fila) en una rejilla 2x4.
    const DOTS: [(usize, usize); 8] = [
        (0, 0),
        (0, 1),
        (0, 2),
        (1, 0),
        (1, 1),
        (1, 2),
        (0, 3),
        (1, 3),
    ];
    let mut bits = 0u32;
    for (i, (dx, dy)) in DOTS.iter().enumerate() {
        let mut sum = 0.0;
        for my in 0..GH / 4 {
            for mx in 0..GW / 2 {
                sum += dense
                    .at(x * GW + dx * (GW / 2) + mx, y * GH + dy * (GH / 4) + my)
                    .1;
            }
        }
        let value = sum / ((GW / 2) * (GH / 4)) as f32;
        let on = if invert { value < 0.5 } else { value > 0.45 };
        if on {
            bits |= 1 << i;
        }
    }
    let ch = char::from_u32(0x2800 + bits).unwrap_or(' ');
    (ch, bits)
}

fn edge_char(dense: &Dense, x: usize, y: usize, cols: usize, rows: usize) -> (char, f32) {
    let l = |cx: isize, cy: isize| -> f32 {
        let cx = cx.clamp(0, cols as isize - 1) as usize;
        let cy = cy.clamp(0, rows as isize - 1) as usize;
        cell_lum(dense, cx, cy)
    };
    let x = x as isize;
    let y = y as isize;
    let gx = (l(x + 1, y - 1) + 2.0 * l(x + 1, y) + l(x + 1, y + 1))
        - (l(x - 1, y - 1) + 2.0 * l(x - 1, y) + l(x - 1, y + 1));
    let gy = (l(x - 1, y + 1) + 2.0 * l(x, y + 1) + l(x + 1, y + 1))
        - (l(x - 1, y - 1) + 2.0 * l(x, y - 1) + l(x + 1, y - 1));
    let mag = (gx * gx + gy * gy).sqrt() / 4.0;
    // La dirección del trazo es perpendicular al gradiente.
    let angle = gy.atan2(gx).to_degrees();
    let ch = if angle.abs() < 22.5 || angle.abs() > 157.5 {
        '|'
    } else if angle.abs() < 67.5 {
        '/'
    } else if angle.abs() < 112.5 {
        '-'
    } else {
        '\\'
    };
    (ch, mag)
}

fn pick_color(rgb: Rgb, lum: f32, s: &ImportSettings) -> Rgb {
    let sat = 1.0 + s.saturation.clamp(-100, 100) as f32 / 100.0;
    let adjusted = adjust_saturation(rgb, sat);
    match s.color_mode {
        ColorMode::Mono => s.mono_fg,
        ColorMode::Source => adjusted,
        ColorMode::Palette => {
            let palette = PALETTES.get(s.palette).unwrap_or(&PALETTES[0]);
            nearest_color(adjusted, palette.colors)
        }
        ColorMode::Duotone => lerp_color(s.duotone_shadow, s.duotone_light, lum),
        ColorMode::Terminal => {
            let v = (40.0 + lum * 215.0) as u8;
            [(v / 12).min(80), v, (v / 5).min(120)]
        }
    }
}

pub fn adjust_saturation(rgb: Rgb, factor: f32) -> Rgb {
    let l = 0.2126 * rgb[0] as f32 + 0.7152 * rgb[1] as f32 + 0.0722 * rgb[2] as f32;
    let map = |v: u8| (l + (v as f32 - l) * factor).clamp(0.0, 255.0) as u8;
    [map(rgb[0]), map(rgb[1]), map(rgb[2])]
}

pub fn lerp_color(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    [f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2])]
}

pub fn nearest_color(rgb: Rgb, colors: &[Rgb]) -> Rgb {
    let mut best = colors.first().copied().unwrap_or(WHITE);
    let mut best_d = u32::MAX;
    for c in colors {
        let d = color_distance(rgb, *c);
        if d < best_d {
            best_d = d;
            best = *c;
        }
    }
    best
}

pub fn color_distance(a: Rgb, b: Rgb) -> u32 {
    let dr = a[0].abs_diff(b[0]) as u32;
    let dg = a[1].abs_diff(b[1]) as u32;
    let db = a[2].abs_diff(b[2]) as u32;
    // Distancia ponderada perceptualmente (aprox. BT.601).
    (dr * dr * 2 + dg * dg * 4 + db * db * 3) / 9
}

fn dither_tones(tones: &mut [f32], cols: usize, rows: usize, kind: Dither) {
    const BAYER: [[f32; 4]; 4] = [
        [0.0, 8.0, 2.0, 10.0],
        [12.0, 4.0, 14.0, 6.0],
        [3.0, 11.0, 1.0, 9.0],
        [15.0, 7.0, 13.0, 5.0],
    ];
    match kind {
        Dither::None => {}
        Dither::Bayer => {
            for y in 0..rows {
                for x in 0..cols {
                    let t = tones[y * cols + x];
                    let q = ((t * 15.0 + BAYER[y % 4][x % 4] + 0.5) / 16.0).floor() / 15.0;
                    tones[y * cols + x] = q.clamp(0.0, 1.0);
                }
            }
        }
        Dither::Floyd => {
            let mut buf = tones.to_vec();
            for y in 0..rows {
                for x in 0..cols {
                    let old = buf[y * cols + x].clamp(0.0, 1.0);
                    let new = (old * 15.0).round() / 15.0;
                    let err = old - new;
                    buf[y * cols + x] = new;
                    let dir = if y % 2 == 0 { 1i32 } else { -1i32 };
                    let nx = x as i32 + dir;
                    if nx >= 0 && (nx as usize) < cols {
                        buf[y * cols + nx as usize] += err * 7.0 / 16.0;
                    }
                    if y + 1 < rows {
                        let nx = x as i32 - dir;
                        if nx >= 0 && (nx as usize) < cols {
                            buf[(y + 1) * cols + nx as usize] += err * 3.0 / 16.0;
                        }
                        buf[(y + 1) * cols + x] += err * 5.0 / 16.0;
                        let nx = x as i32 + dir;
                        if nx >= 0 && (nx as usize) < cols {
                            buf[(y + 1) * cols + nx as usize] += err * 1.0 / 16.0;
                        }
                    }
                }
            }
            tones.copy_from_slice(&buf);
        }
    }
}

/// Elimina el fondo conectado a los bordes de las celdas.
pub fn remove_background(cells: &mut [Cell], cols: usize, rows: usize, tolerance: u32) -> usize {
    if cells.is_empty() {
        return 0;
    }
    let tol = (tolerance.clamp(0, 100) as f32 / 100.0) * 255.0;
    let tol = (tol * tol) as u32;
    let mut border: Vec<Rgb> = Vec::new();
    for x in 0..cols {
        for y in [0, rows.saturating_sub(1)] {
            if let Some(c) = cells.get(y * cols + x) {
                if c.a > 0 {
                    border.push(c.fg);
                }
            }
        }
    }
    for y in 0..rows {
        for x in [0, cols.saturating_sub(1)] {
            if let Some(c) = cells.get(y * cols + x) {
                if c.a > 0 {
                    border.push(c.fg);
                }
            }
        }
    }
    if border.is_empty() {
        return 0;
    }
    // Color dominante del borde (mediana por canal).
    let mut rs: Vec<u8> = border.iter().map(|c| c[0]).collect();
    let mut gs: Vec<u8> = border.iter().map(|c| c[1]).collect();
    let mut bs: Vec<u8> = border.iter().map(|c| c[2]).collect();
    rs.sort_unstable();
    gs.sort_unstable();
    bs.sort_unstable();
    let mid = border.len() / 2;
    let key = [rs[mid], gs[mid], bs[mid]];

    let mut visited = vec![false; cols * rows];
    let mut queue: Vec<usize> = Vec::new();
    for x in 0..cols {
        for y in [0, rows.saturating_sub(1)] {
            queue.push(y * cols + x);
        }
    }
    for y in 0..rows {
        for x in [0, cols.saturating_sub(1)] {
            queue.push(y * cols + x);
        }
    }
    let mut removed = 0;
    while let Some(idx) = queue.pop() {
        if idx >= cells.len() || visited[idx] {
            continue;
        }
        visited[idx] = true;
        let c = cells[idx];
        if c.a == 0 || color_distance(c.fg, key) > tol {
            continue;
        }
        cells[idx].a = 0;
        cells[idx].ba = 0;
        removed += 1;
        let x = idx % cols;
        let y = idx / cols;
        if x > 0 {
            queue.push(idx - 1);
        }
        if x + 1 < cols {
            queue.push(idx + 1);
        }
        if y > 0 {
            queue.push(idx - cols);
        }
        if y + 1 < rows {
            queue.push(idx + cols);
        }
    }
    removed
}

/// Quitar fondo de una capa ya existente (flood desde los bordes).
pub fn clear_background_layer(
    layer: &mut crate::model::Layer,
    w: usize,
    h: usize,
    tolerance: u32,
) -> usize {
    let tol = (tolerance.clamp(0, 100) as f32 / 100.0) * 255.0;
    let tol = (tol * tol) as u32;
    let mut border: Vec<Rgb> = Vec::new();
    for x in 0..w {
        for y in [0, h.saturating_sub(1)] {
            let c = layer.at(x, y, w);
            if c.a > 0 {
                border.push(c.fg);
            }
        }
    }
    if border.is_empty() {
        return 0;
    }
    let mut rs: Vec<u8> = border.iter().map(|c| c[0]).collect();
    let mut gs: Vec<u8> = border.iter().map(|c| c[1]).collect();
    let mut bs: Vec<u8> = border.iter().map(|c| c[2]).collect();
    rs.sort_unstable();
    gs.sort_unstable();
    bs.sort_unstable();
    let mid = border.len() / 2;
    let key = [rs[mid], gs[mid], bs[mid]];
    let mut visited = vec![false; w * h];
    let mut queue: Vec<usize> = (0..w).flat_map(|x| [x, (h - 1) * w + x]).collect();
    let mut removed = 0;
    while let Some(idx) = queue.pop() {
        if idx >= layer.cells.len() || visited[idx] {
            continue;
        }
        visited[idx] = true;
        let c = layer.cells[idx];
        if c.a == 0 || color_distance(c.fg, key) > tol {
            continue;
        }
        layer.cells[idx].a = 0;
        layer.cells[idx].ba = 0;
        removed += 1;
        let x = idx % w;
        let y = idx / w;
        if x > 0 {
            queue.push(idx - 1);
        }
        if x + 1 < w {
            queue.push(idx + 1);
        }
        if y > 0 {
            queue.push(idx - w);
        }
        if y + 1 < h {
            queue.push(idx + w);
        }
    }
    removed
}

/// Varita mágica sobre el color compuesto del documento.
pub fn magic_wand(
    doc: &crate::model::Doc,
    x: usize,
    y: usize,
    tolerance: u32,
    contiguous: bool,
) -> Vec<u8> {
    let w = doc.width;
    let h = doc.height;
    if x >= w || y >= h {
        return vec![0; w * h];
    }
    let seed = doc.color_at(x, y);
    let tol = {
        let t = (tolerance.clamp(0, 100) as f32 / 100.0) * 255.0;
        (t * t) as u32
    };
    let mut mask = vec![0u8; w * h];
    if contiguous {
        let mut visited = vec![false; w * h];
        let mut stack = vec![(x, y)];
        while let Some((cx, cy)) = stack.pop() {
            let idx = cy * w + cx;
            if visited[idx] {
                continue;
            }
            visited[idx] = true;
            if color_distance(doc.color_at(cx, cy), seed) > tol {
                continue;
            }
            mask[idx] = 255;
            if cx > 0 {
                stack.push((cx - 1, cy));
            }
            if cx + 1 < w {
                stack.push((cx + 1, cy));
            }
            if cy > 0 {
                stack.push((cx, cy - 1));
            }
            if cy + 1 < h {
                stack.push((cx, cy + 1));
            }
        }
    } else {
        for cy in 0..h {
            for cx in 0..w {
                if color_distance(doc.color_at(cx, cy), seed) <= tol {
                    mask[cy * w + cx] = 255;
                }
            }
        }
    }
    mask
}

/// Selección de objeto: crece desde el clic pero se detiene en bordes fuertes.
pub fn object_select(doc: &crate::model::Doc, x: usize, y: usize, tolerance: u32) -> Vec<u8> {
    let w = doc.width;
    let h = doc.height;
    if x >= w || y >= h {
        return vec![0; w * h];
    }
    let seed = doc.color_at(x, y);
    let t = tolerance.clamp(3, 80) as f32 / 100.0;
    // Más estricto que la varita: el objeto debe compartir color con la semilla
    // y no atravesar contornos fuertes.
    let global_tol = (t * 255.0 * 0.55).powi(2) as u32;
    let edge_tol = (t * 55.0).powi(2) as u32;
    let mut mask = vec![0u8; w * h];
    let mut visited = vec![false; w * h];
    let mut stack = vec![(x, y)];
    while let Some((cx, cy)) = stack.pop() {
        let idx = cy * w + cx;
        if visited[idx] {
            continue;
        }
        visited[idx] = true;
        let color = doc.color_at(cx, cy);
        if color_distance(color, seed) > global_tol {
            continue;
        }
        mask[idx] = 255;
        for (nx, ny) in neighbors(cx, cy, w, h) {
            if visited[ny * w + nx] {
                continue;
            }
            let other = doc.color_at(nx, ny);
            if color_distance(color, other) <= edge_tol
                || color_distance(other, seed) <= global_tol / 3
            {
                stack.push((nx, ny));
            }
        }
    }
    mask
}

pub fn neighbors(x: usize, y: usize, w: usize, h: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::with_capacity(4);
    if x > 0 {
        out.push((x - 1, y));
    }
    if x + 1 < w {
        out.push((x + 1, y));
    }
    if y > 0 {
        out.push((x, y - 1));
    }
    if y + 1 < h {
        out.push((x, y + 1));
    }
    out
}

pub fn level_cells(cells: &mut [Cell]) {
    let mut min = 255u8;
    let mut max = 0u8;
    for c in cells.iter().filter(|c| c.a > 0) {
        let l = luminance(c.fg);
        min = min.min(l);
        max = max.max(l);
    }
    if max <= min {
        return;
    }
    for c in cells.iter_mut() {
        if c.a == 0 {
            continue;
        }
        let l = luminance(c.fg) as f32;
        let v = ((l - min as f32) / (max - min) as f32 * 255.0).clamp(0.0, 255.0) as u8;
        c.fg = [v, v, v];
    }
}

pub fn grayscale_cells(cells: &mut [Cell]) {
    for c in cells.iter_mut() {
        let v = luminance(c.fg);
        c.fg = [v, v, v];
    }
}

pub fn invert_cells(cells: &mut [Cell]) {
    for c in cells.iter_mut() {
        if c.a == 0 {
            continue;
        }
        c.fg = [255 - c.fg[0], 255 - c.fg[1], 255 - c.fg[2]];
    }
}

pub fn luminance(c: Rgb) -> u8 {
    (0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32).round() as u8
}

pub fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

pub fn parse_hex(text: &str) -> Option<Rgb> {
    let t = text.trim().trim_start_matches('#');
    if t.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&t[0..2], 16).ok()?;
    let g = u8::from_str_radix(&t[2..4], 16).ok()?;
    let b = u8::from_str_radix(&t[4..6], 16).ok()?;
    Some([r, g, b])
}
