use anyhow::{Context, Result};
use eframe::egui::ColorImage;

/// Decodes PNG/JPEG tile bytes into an egui image, preserving alpha.
pub fn decode_tile(bytes: &[u8]) -> Result<ColorImage> {
    let image = image::load_from_memory(bytes).context("decoding tile image")?;
    let rgba = image.to_rgba8();
    let (w, h) = rgba.dimensions();
    Ok(ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw()))
}
