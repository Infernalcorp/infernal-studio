//! Extracción del icono de un ejecutable de Windows.
//!
//! El icono se lee del propio `.exe` (nunca se modifica el archivo), se
//! convierte a PNG y se guarda como data URL en la ficha de la app personal.
//! También se calcula un color predominante para teñir la tarjeta al pasar el
//! cursor. Todo el proceso es local y de solo lectura.

#![cfg(target_os = "windows")]

use std::path::Path;

use base64::Engine;
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    DIB_RGB_COLORS, HGDIOBJ,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, GetIconInfo, PrivateExtractIconsW, HICON, ICONINFO,
};

use crate::model::CustomAppRecord;

pub struct ExtractedIcon {
    pub data_url: String,
    pub accent: String,
}

/// Extrae el icono más grande disponible del ejecutable.
pub fn extract(path: &Path) -> Option<ExtractedIcon> {
    let path_text = path.to_string_lossy();
    if path_text.len() >= 260 {
        return None;
    }
    let mut wide = [0u16; 260];
    for (index, unit) in path_text.encode_utf16().enumerate() {
        wide[index] = unit;
    }

    let mut icon = HICON(std::ptr::null_mut());
    let count = unsafe {
        PrivateExtractIconsW(
            &wide,
            0,
            64,
            64,
            Some(std::slice::from_mut(&mut icon)),
            None,
            0,
        )
    };
    if count == 0 || icon.is_invalid() {
        return None;
    }

    let result = read_icon(icon);
    unsafe {
        let _ = DestroyIcon(icon);
    }
    result
}

fn read_icon(icon: HICON) -> Option<ExtractedIcon> {
    let mut info = ICONINFO::default();
    unsafe { GetIconInfo(icon, &mut info) }.ok()?;

    let result = read_bitmap(info.hbmColor, info.hbmMask);

    unsafe {
        if !info.hbmColor.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(info.hbmColor.0));
        }
        if !info.hbmMask.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(info.hbmMask.0));
        }
    }
    result
}

fn read_bitmap(
    color: windows::Win32::Graphics::Gdi::HBITMAP,
    mask: windows::Win32::Graphics::Gdi::HBITMAP,
) -> Option<ExtractedIcon> {
    if color.is_invalid() {
        return None;
    }

    let mut bitmap = BITMAP::default();
    let read = unsafe {
        GetObjectW(
            HGDIOBJ(color.0),
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bitmap as *mut _ as *mut core::ffi::c_void),
        )
    };
    if read == 0 {
        return None;
    }
    let width = bitmap.bmWidth;
    let height = bitmap.bmHeight;
    if width <= 0 || height <= 0 || width > 512 || height > 512 {
        return None;
    }

    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = width;
    info.bmiHeader.biHeight = -height;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = 0;

    let mut pixels = vec![0u8; width as usize * height as usize * 4];
    let hdc = unsafe { GetDC(None) };
    if hdc.is_invalid() {
        return None;
    }
    let lines = unsafe {
        GetDIBits(
            hdc,
            color,
            0,
            height as u32,
            Some(pixels.as_mut_ptr() as *mut core::ffi::c_void),
            &mut info,
            DIB_RGB_COLORS,
        )
    };
    unsafe {
        ReleaseDC(None, hdc);
    }
    if lines == 0 {
        return None;
    }

    // Algunos iconos antiguos no traen canal alfa: se deduce de la máscara.
    let has_alpha = pixels.as_chunks::<4>().0.iter().any(|pixel| pixel[3] != 0);
    if !has_alpha && !mask.is_invalid() {
        apply_mask(mask, width, height, &mut pixels);
    }

    // BGRA -> RGBA y recorte de márgenes transparentes.
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let (rgba, width, height) = crop(&pixels, width as u32, height as u32);

    let accent = predominant_color(&rgba);
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&rgba).ok()?;
    }
    let encoded = base64::engine::general_purpose::STANDARD.encode(png);
    Some(ExtractedIcon {
        data_url: format!("data:image/png;base64,{encoded}"),
        accent,
    })
}

fn apply_mask(
    mask: windows::Win32::Graphics::Gdi::HBITMAP,
    width: i32,
    height: i32,
    pixels: &mut [u8],
) {
    let stride = (width as usize).div_ceil(32) * 4;
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = width;
    info.bmiHeader.biHeight = -height;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 1;
    info.bmiHeader.biCompression = 0;

    let mut bits = vec![0u8; stride * height as usize];
    let hdc = unsafe { GetDC(None) };
    if hdc.is_invalid() {
        return;
    }
    let lines = unsafe {
        GetDIBits(
            hdc,
            mask,
            0,
            height as u32,
            Some(bits.as_mut_ptr() as *mut core::ffi::c_void),
            &mut info,
            DIB_RGB_COLORS,
        )
    };
    unsafe {
        ReleaseDC(None, hdc);
    }
    if lines == 0 {
        return;
    }

    for y in 0..height as usize {
        for x in 0..width as usize {
            let byte = bits[y * stride + x / 8];
            let set = (byte >> (7 - (x % 8))) & 1 == 1;
            let index = (y * width as usize + x) * 4;
            pixels[index + 3] = if set { 0 } else { 255 };
        }
    }
}

fn crop(pixels: &[u8], width: u32, height: u32) -> (Vec<u8>, u32, u32) {
    let (mut left, mut top, mut right, mut bottom) = (width, height, 0u32, 0u32);
    for y in 0..height {
        for x in 0..width {
            if pixels[((y * width + x) * 4 + 3) as usize] > 8 {
                left = left.min(x);
                top = top.min(y);
                right = right.max(x);
                bottom = bottom.max(y);
            }
        }
    }
    if right < left || bottom < top {
        return (pixels.to_vec(), width, height);
    }
    left = left.saturating_sub(1);
    top = top.saturating_sub(1);
    right = (right + 1).min(width - 1);
    bottom = (bottom + 1).min(height - 1);
    let new_width = right - left + 1;
    let new_height = bottom - top + 1;
    let mut out = Vec::with_capacity((new_width * new_height * 4) as usize);
    for y in top..=bottom {
        let start = ((y * width + left) * 4) as usize;
        let end = start + (new_width * 4) as usize;
        out.extend_from_slice(&pixels[start..end]);
    }
    (out, new_width, new_height)
}

/// Color dominante entre los píxeles con color y opacidad suficientes.
fn predominant_color(rgba: &[u8]) -> String {
    let mut buckets: std::collections::HashMap<u16, (u64, u64, u64, u64)> =
        std::collections::HashMap::new();
    for pixel in rgba.as_chunks::<4>().0 {
        let (r, g, b, a) = (pixel[0], pixel[1], pixel[2], pixel[3]);
        if a < 180 {
            continue;
        }
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let saturation = max - min;
        if max < 32 || min > 235 || saturation < 24 {
            continue;
        }
        let key = (((r as u16) >> 4) << 8) | (((g as u16) >> 4) << 4) | ((b as u16) >> 4);
        let weight = (saturation as u64) + 16;
        let entry = buckets.entry(key).or_insert((0, 0, 0, 0));
        entry.0 += r as u64 * weight;
        entry.1 += g as u64 * weight;
        entry.2 += b as u64 * weight;
        entry.3 += weight;
    }
    buckets
        .into_iter()
        .max_by_key(|(_, (_, _, _, weight))| *weight)
        .map(|(_, (r, g, b, weight))| {
            let weight = weight.max(1);
            format!(
                "#{:02x}{:02x}{:02x}",
                (r / weight).min(255) as u8,
                (g / weight).min(255) as u8,
                (b / weight).min(255) as u8
            )
        })
        .unwrap_or_else(|| "#9a9a9a".to_string())
}

/// Completa iconos y colores de fichas antiguas (anteriores a esta versión).
pub fn hydrate(apps: &mut [CustomAppRecord]) -> bool {
    let mut changed = false;
    for app in apps.iter_mut() {
        if app.icon.is_some() {
            continue;
        }
        let path = Path::new(&app.path);
        if !path.is_file() {
            continue;
        }
        if let Some(icon) = extract(path) {
            app.icon = Some(icon.data_url);
            app.accent = Some(icon.accent);
            changed = true;
        }
    }
    changed
}
