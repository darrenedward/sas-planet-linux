pub mod decode;
pub mod grid;
pub mod mark_symbols;
pub mod measurement;
pub mod overlay;
pub mod painter;
pub mod selection;
pub mod textures;
pub mod vector;
pub mod viewport;

/// Colour behind tiles that have not arrived yet.
pub const BACKGROUND: eframe::egui::Color32 = eframe::egui::Color32::from_rgb(34, 46, 58);
