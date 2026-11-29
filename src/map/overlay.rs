use super::viewport::Viewport;
use crate::config::{Favorite, Placemark};
use crate::geo::LonLat;
use crate::gps::Fix;
use eframe::egui::{self, Color32, Pos2, Shape, Stroke};

const TRAIL: Color32 = Color32::from_rgb(0, 170, 255);
const BOAT: Color32 = Color32::from_rgb(255, 60, 60);
const MARK: Color32 = Color32::from_rgb(255, 200, 0);

/// Everything drawn above the tile layers.
pub struct Overlays<'a> {
    pub origin: Pos2,
    pub trail: &'a [LonLat],
    pub fix: Option<Fix>,
    pub marks: &'a [Placemark],
    pub favorites: &'a [Favorite],
    pub labels: bool,
}

/// GPS trail, vessel marker and (optionally) placemarks and favorites.
pub fn paint_overlays(ui: &egui::Ui, vp: &Viewport, o: &Overlays<'_>) {
    let painter = ui.painter();
    let off = o.origin.to_vec2();
    let trail = o.trail;
    if trail.len() > 1 {
        let points: Vec<Pos2> = trail.iter().map(|p| vp.lonlat_to_screen(*p) + off).collect();
        painter.add(Shape::line(points, Stroke::new(2.0, TRAIL)));
    }
    if let Some(fix) = &o.fix {
        let pos = vp.lonlat_to_screen(fix.position()) + off;
        paint_vessel(painter, pos, fix.cog_deg.unwrap_or(0.0));
    }
    if o.labels {
        for m in o.marks {
            let pos = vp.lonlat_to_screen(LonLat::new(m.lon, m.lat)) + off;
            paint_pin(painter, pos, MARK, Some(&m.name));
        }
        for f in o.favorites {
            let pos = vp.lonlat_to_screen(LonLat::new(f.center.0, f.center.1)) + off;
            paint_pin(painter, pos, Color32::from_rgb(80, 200, 120), Some(&f.name));
        }
    }
}

fn paint_vessel(painter: &egui::Painter, pos: Pos2, cog_deg: f32) {
    painter.circle_stroke(pos, 14.0, Stroke::new(1.5, BOAT));
    let (sin, cos) = cog_deg.to_radians().sin_cos();
    let nose = pos + egui::vec2(12.0 * sin, -12.0 * cos);
    let left = pos + egui::vec2(-7.0 * cos - 5.0 * sin, -7.0 * sin + 5.0 * cos);
    let right = pos + egui::vec2(7.0 * cos - 5.0 * sin, 7.0 * sin + 5.0 * cos);
    painter.add(Shape::convex_polygon(vec![nose, left, right], BOAT, Stroke::new(1.0, Color32::BLACK)));
}

fn paint_pin(painter: &egui::Painter, pos: Pos2, color: Color32, label: Option<&str>) {
    painter.circle_filled(pos, 6.0, color);
    painter.circle_stroke(pos, 6.0, Stroke::new(1.0, Color32::BLACK));
    if let Some(text) = label {
        painter.text(pos + egui::vec2(9.0, 0.0), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(13.0), Color32::WHITE);
    }
}
