use anyhow::{Context, Result};
use eframe::egui::{Color32, ColorImage};

/// Decodes PNG/JPEG tile bytes into an egui image, preserving alpha.
pub fn decode_tile(bytes: &[u8]) -> Result<ColorImage> {
    let image = image::load_from_memory(bytes).context("decoding tile image")?;
    let rgba = image.to_rgba8();
    let (w, h) = rgba.dimensions();
    let pixels: Vec<Color32> = rgba
        .pixels()
        .map(|p| Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3]))
        .collect();
    Ok(ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &pixels))
}
