//! Entrada de medios. En esta fase se implementan imágenes; el vídeo se
//! integra con FFmpeg en la fase de estudio.

use std::path::{Path, PathBuf};

use image::RgbaImage;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaKind {
    Image,
    Video,
}

#[derive(Debug, Clone)]
pub enum MediaSource {
    Image(PathBuf),
    Video(PathBuf),
}

impl MediaSource {
    pub fn from_path(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        if is_image(&path) {
            Self::Image(path)
        } else {
            Self::Video(path)
        }
    }

    pub fn path(&self) -> &Path {
        match self {
            Self::Image(path) | Self::Video(path) => path,
        }
    }

    pub fn kind(&self) -> MediaKind {
        match self {
            Self::Image(_) => MediaKind::Image,
            Self::Video(_) => MediaKind::Video,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaInfo {
    pub kind: MediaKind,
    pub width: u32,
    pub height: u32,
    pub frames: Option<u64>,
    pub duration: Option<f64>,
    pub fps: Option<f64>,
}

#[derive(Debug, Error)]
pub enum MediaError {
    #[error("archivo no encontrado: {0}")]
    NotFound(String),
    #[error("formato no soportado todavía: {0}")]
    Unsupported(String),
    #[error("no se pudo leer la imagen: {0}")]
    Image(#[from] image::ImageError),
}

pub fn is_image(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref(),
        Some("png" | "jpg" | "jpeg" | "webp" | "bmp" | "tif" | "tiff" | "gif")
    )
}

pub fn open_image(path: impl AsRef<Path>) -> Result<RgbaImage, MediaError> {
    let path = path.as_ref();
    if !path.exists() {
        return Err(MediaError::NotFound(path.display().to_string()));
    }
    Ok(image::open(path)?.to_rgba8())
}

pub fn probe_image(path: impl AsRef<Path>) -> Result<MediaInfo, MediaError> {
    let path = path.as_ref();
    if !path.exists() {
        return Err(MediaError::NotFound(path.display().to_string()));
    }
    let image = image::open(path)?;
    Ok(MediaInfo {
        kind: MediaKind::Image,
        width: image.width(),
        height: image.height(),
        frames: Some(1),
        duration: None,
        fps: None,
    })
}

pub fn probe(path: impl AsRef<Path>) -> Result<MediaInfo, MediaError> {
    let path = path.as_ref();
    if is_image(path) {
        probe_image(path)
    } else {
        Err(MediaError::Unsupported(
            "el vídeo se integra en la fase de estudio".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_image_extensions() {
        assert!(is_image(Path::new("a.PNG")));
        assert!(is_image(Path::new("a.jpeg")));
        assert!(!is_image(Path::new("a.mp4")));
    }
}
