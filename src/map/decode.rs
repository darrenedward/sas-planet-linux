use anyhow::{Context, Result};
use eframe::egui::ColorImage;

/// Decodes PNG/JPEG tile bytes into an egui image, preserving alpha.
pub fn decode_tile(bytes: &[u8]) -> Result<ColorImage> {
    let image = image::load_from_memory(bytes).context("decoding tile image")?;
    let rgba = image.to_rgba8();
    let (w, h) = rgba.dimensions();
    Ok(ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw()))
}

/// Extract one quadrant (col/row ∈ {0,1}) of an image into a new image.
/// Used for sources whose tile image covers the parent tile (2×2 children):
/// each child tile must show only its own quadrant, not the whole parent.
pub fn crop_quadrant(image: ColorImage, col: usize, row: usize) -> ColorImage {
    let [w, h] = image.size;
    if col >= 2 || row >= 2 || w < 2 || h < 2 {
        return image;
    }
    let (qw, qh) = ((w / 2).max(1), (h / 2).max(1));
    let (x0, y0) = (col * qw, row * qh);
    let mut pixels = Vec::with_capacity(qw * qh);
    for y in y0..(y0 + qh).min(h) {
        for x in x0..(x0 + qw).min(w) {
            pixels.push(image[(x, y)]);
        }
    }
    ColorImage {
        size: [qw, qh],
        pixels,
        ..ColorImage::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Color32;

    #[test]
    fn crop_quadrant_extracts_the_requested_quadrant() {
        // 4×4 image, pixel colour encodes (x, y) as (x*40, y*40).
        let mut pixels = Vec::new();
        for y in 0..4u8 {
            for x in 0..4u8 {
                pixels.push(Color32::from_rgb(x * 40, y * 40, 0));
            }
        }
        let image = ColorImage { size: [4, 4], pixels, ..ColorImage::default() };
        let quad = crop_quadrant(image, 1, 0);
        assert_eq!(quad.size, [2, 2]);
        assert_eq!(quad[(0, 0)], Color32::from_rgb(80, 0, 0));
        assert_eq!(quad[(1, 1)], Color32::from_rgb(120, 40, 0));
        // Out-of-range quadrant leaves the image untouched.
        let image = ColorImage { size: [2, 2], pixels: vec![Color32::RED; 4], ..ColorImage::default() };
        assert_eq!(crop_quadrant(image, 5, 0).size, [2, 2]);
    }
}
