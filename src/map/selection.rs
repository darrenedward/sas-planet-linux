use crate::geo::mercator;
use crate::geo::{LonLat, TileId, TILE_SIZE};
use eframe::egui::{self, Color32, Pos2, Stroke};
use std::f64::consts::PI;

/// A geographic rectangle: west, south, east, north in degrees (WGS 84).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Selection {
    pub west: f64,
    pub south: f64,
    pub east: f64,
    pub north: f64,
}

const MAX_LAT: f64 = 85.05112878;

impl Selection {
    pub fn new(west: f64, south: f64, east: f64, north: f64) -> Self {
        let (west, east) = (west.min(east), west.max(east));
        let (south, north) = (south.min(north), south.max(north));
        Self {
            west: west.clamp(-180.0, 180.0),
            east: east.clamp(-180.0, 180.0),
            south: south.clamp(-MAX_LAT, MAX_LAT),
            north: north.clamp(-MAX_LAT, MAX_LAT),
        }
    }

    /// The rectangle between two corner points, in any order.
    pub fn between(a: LonLat, b: LonLat) -> Self {
        Self::new(a.lon.min(b.lon), a.lat.min(b.lat), a.lon.max(b.lon), a.lat.max(b.lat))
    }

    pub fn from_visible(vp: &super::viewport::Viewport) -> Self {
        let size = vp.screen;
        let a = vp.screen_to_lonlat(egui::pos2(0.0, 0.0));
        let b = vp.screen_to_lonlat(egui::pos2(size.x, size.y));
        Self::between(a, b)
    }

    pub fn is_empty(&self) -> bool {
        self.west == self.east || self.south == self.north
    }

    /// Tile range covering the selection at zoom `z`: x0, y0, x1, y1 inclusive.
    pub fn tile_range(&self, z: u8) -> (u32, u32, u32, u32) {
        let max = TileId::max_index(z) as f64;
        let n = mercator::world_size(z);
        let x0 = (((self.west + 180.0) / 360.0) * n / TILE_SIZE).floor().clamp(0.0, max);
        let x1 = (((self.east + 180.0) / 360.0) * n / TILE_SIZE).floor().clamp(0.0, max);
        let lat_n = self.north.clamp(-MAX_LAT, MAX_LAT).to_radians();
        let lat_s = self.south.clamp(-MAX_LAT, MAX_LAT).to_radians();
        let y_of = |lat: f64| ((1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / PI) / 2.0 * n / TILE_SIZE).floor().clamp(0.0, max);
        (x0 as u32, y_of(lat_n) as u32, x1 as u32, y_of(lat_s) as u32)
    }

    /// Number of tiles the selection spans between `z_min` and `z_max`.
    pub fn tile_count(&self, z_min: u8, z_max: u8) -> u64 {
        (z_min..=z_max)
            .map(|z| {
                let (x0, y0, x1, y1) = self.tile_range(z);
                (u64::from(x1 - x0) + 1) * (u64::from(y1 - y0) + 1)
            })
            .sum()
    }

    /// Screen rectangle of the selection for the current view.
    pub fn screen_rect(&self, vp: &super::viewport::Viewport, origin: Pos2) -> egui::Rect {
        let nw = vp.lonlat_to_screen(LonLat::new(self.west, self.north)) + origin.to_vec2();
        let se = vp.lonlat_to_screen(LonLat::new(self.east, self.south)) + origin.to_vec2();
        egui::Rect::from_two_pos(nw, se)
    }

    /// SAS.Planet's selection: translucent fill with a contrasting border.
    pub fn paint(&self, ui: &egui::Ui, vp: &super::viewport::Viewport, origin: Pos2) {
        let rect = self.screen_rect(vp, origin);
        let fill = Color32::from_rgba_premultiplied(51, 153, 255, 60);
        let stroke = Stroke::new(2.0, Color32::from_rgb(255, 200, 0));
        ui.painter().rect_filled(rect, 0.0, fill);
        ui.painter().rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Middle);
        for corner in [rect.min, rect.max, egui::pos2(rect.min.x, rect.max.y), egui::pos2(rect.max.x, rect.min.y)] {
            ui.painter().circle_filled(corner, 4.0, Color32::from_rgb(255, 200, 0));
        }
    }

    pub fn describe(&self) -> String {
        format!("W {:.5}  S {:.5}  E {:.5}  N {:.5}", self.west, self.south, self.east, self.north)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn castle_point_range_at_z14() {
        let s = Selection::new(176.13, -40.98, 176.31, -40.85);
        let (x0, y0, x1, y1) = s.tile_range(14);
        // 0.18° × 0.13° is about 8 × 6 tiles wide, so it crosses 10 × 9 of them
        assert_eq!((x1 - x0, y1 - y0), (9, 8), "{x0} {y0} {x1} {y1}");
        assert_eq!(s.tile_count(14, 14), 90);
        assert_eq!(s.tile_count(13, 14), 30 + 90);
        let (x0, _, x1, _) = s.tile_range(0);
        assert_eq!((x0, x1), (0, 0));
    }

    #[test]
    fn normalises_corners_and_clamps() {
        let s = Selection::new(176.3, -40.1, 176.1, -40.9);
        assert_eq!((s.west, s.east), (176.1, 176.3));
        assert_eq!((s.south, s.north), (-40.9, -40.1));
        assert_eq!(Selection::new(-200.0, -95.0, 200.0, 95.0).north, MAX_LAT);
        assert!(Selection::between(LonLat::new(1.0, 2.0), LonLat::new(1.0, 2.0)).is_empty());
    }
}
