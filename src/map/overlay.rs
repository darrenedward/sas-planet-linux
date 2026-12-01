use super::viewport::Viewport;
use crate::config::{Favorite, Placemark};
use crate::geo::LonLat;
use crate::gps::Fix;
use crate::import::{ImportedArea, ImportedPath};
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
    pub paths: &'a [ImportedPath],
    pub areas: &'a [ImportedArea],
    pub destination: Option<LonLat>,
    pub anchor: Option<AnchorOverlay>,
    pub labels: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnchorOverlay {
    pub position: LonLat,
    pub radius_m: f64,
    pub alarmed: bool,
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
    if let Some(destination) = o.destination {
        let pos = vp.lonlat_to_screen(destination) + off;
        if let Some(fix) = &o.fix {
            let current = vp.lonlat_to_screen(fix.position()) + off;
            painter.line_segment([current, pos], Stroke::new(2.0, Color32::from_rgb(255, 80, 210)));
        }
        painter.circle_filled(pos, 8.0, Color32::from_rgb(255, 80, 210));
        painter.circle_stroke(pos, 11.0, Stroke::new(2.0, Color32::WHITE));
        painter.text(pos + egui::vec2(13.0, 0.0), egui::Align2::LEFT_CENTER, "DESTINATION", egui::FontId::proportional(13.0), Color32::WHITE);
    }
    if let Some(anchor) = o.anchor {
        let color = if anchor.alarmed { Color32::from_rgb(255, 45, 45) } else { Color32::from_rgb(70, 210, 120) };
        let points: Vec<Pos2> = super::measurement::circle_points(anchor.position, anchor.radius_m, 64)
            .into_iter()
            .map(|p| vp.lonlat_to_screen(p) + off)
            .collect();
        painter.add(Shape::line(points, Stroke::new(2.0, color)));
        let pos = vp.lonlat_to_screen(anchor.position) + off;
        painter.circle_filled(pos, 7.0, color);
        painter.circle_stroke(pos, 10.0, Stroke::new(1.5, Color32::WHITE));
        painter.text(
            pos + egui::vec2(13.0, 16.0),
            egui::Align2::LEFT_TOP,
            if anchor.alarmed { "ANCHOR ALARM" } else { "ANCHOR" },
            egui::FontId::proportional(13.0),
            color,
        );
    }
    for path in o.paths {
        if path.points.len() > 1 {
            let points = path.points.iter().map(|p| vp.lonlat_to_screen(*p) + off).collect();
            painter.add(Shape::line(points, Stroke::new(2.0, Color32::from_rgb(220, 80, 220))));
        }
    }
    for area in o.areas {
        if area.points.len() >= 3 {
            let points: Vec<Pos2> = area.points.iter().map(|p| vp.lonlat_to_screen(*p) + off).collect();
            let fill = Color32::from_rgba_premultiplied(255, 145, 40, 35);
            for index in 1..points.len() - 1 {
                painter.add(Shape::convex_polygon(vec![points[0], points[index], points[index + 1]], fill, Stroke::NONE));
            }
            let mut closed = points.clone();
            closed.push(points[0]);
            painter.add(Shape::line(closed, Stroke::new(2.0, Color32::from_rgb(255, 145, 40))));
        }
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
