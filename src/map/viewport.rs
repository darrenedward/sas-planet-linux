use crate::geo::{mercator, LonLat, TileId, TILE_SIZE};
use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};

/// What the map shows: a centre, a fractional zoom and the pixel size of the
/// area it is painted into. Coordinates handed to it are relative to that
/// area's top-left corner.
#[derive(Debug, Clone)]
pub struct Viewport {
    pub center: LonLat,
    pub zoom: f32,
    pub screen: Vec2,
}

pub const MAX_ZOOM: f32 = 24.0;

impl Viewport {
    pub fn new(center: LonLat, zoom: f32) -> Self {
        Self { center, zoom: zoom.clamp(0.0, MAX_ZOOM), screen: vec2(800.0, 600.0) }
    }

    /// The integer zoom level whose tiles are drawn (scaled by `scale_at`).
    pub fn level(&self) -> u8 {
        self.zoom.floor().clamp(0.0, MAX_ZOOM) as u8
    }

    /// Screen pixels per pixel of a tile at zoom `z`.
    pub fn scale_at(&self, z: u8) -> f32 {
        2f32.powf(self.zoom - z as f32)
    }

    pub fn scale(&self) -> f32 {
        self.scale_at(self.level())
    }

    pub fn half(&self) -> Vec2 {
        self.screen / 2.0
    }

    pub fn centre_world(&self, z: u8) -> (f64, f64) {
        mercator::lonlat_to_world(self.center, z)
    }

    pub fn screen_to_lonlat(&self, pos: Pos2) -> LonLat {
        let z = self.level();
        let (cx, cy) = self.centre_world(z);
        let s = self.scale_at(z) as f64;
        let half = self.half();
        mercator::world_to_lonlat(
            cx + (pos.x as f64 - half.x as f64) / s,
            cy + (pos.y as f64 - half.y as f64) / s,
            z,
        )
    }

    pub fn lonlat_to_screen(&self, p: LonLat) -> Pos2 {
        let z = self.level();
        let (wx, wy) = mercator::lonlat_to_world(p, z);
        let (cx, cy) = self.centre_world(z);
        let s = self.scale_at(z) as f64;
        let half = self.half();
        pos2(
            (half.x as f64 + (wx - cx) * s) as f32,
            (half.y as f64 + (wy - cy) * s) as f32,
        )
    }

    /// Screen rectangle of `tile`, whatever zoom it belongs to.
    pub fn tile_rect(&self, tile: TileId) -> Rect {
        let (ox, oy) = mercator::tile_origin(tile);
        let (cx, cy) = self.centre_world(tile.z);
        let s = self.scale_at(tile.z) as f64;
        let half = self.half();
        let x0 = half.x as f64 + (ox - cx) * s;
        let y0 = half.y as f64 + (oy - cy) * s;
        Rect::from_min_size(pos2(x0 as f32, y0 as f32), vec2((TILE_SIZE * s) as f32, (TILE_SIZE * s) as f32))
    }

    /// Tiles covering the screen at `z`, capped at `limit` per axis.
    pub fn visible_tiles(&self, z: u8, limit: u32) -> Vec<TileId> {
        let max = TileId::max_index(z);
        let (cx, cy) = self.centre_world(z);
        let s = self.scale_at(z) as f64;
        let half = self.half();
        let x0 = ((cx - half.x as f64 / s) / TILE_SIZE).floor();
        let x1 = ((cx + half.x as f64 / s) / TILE_SIZE).floor();
        let y0 = ((cy - half.y as f64 / s) / TILE_SIZE).floor();
        let y1 = ((cy + half.y as f64 / s) / TILE_SIZE).floor();
        let tx0 = x0.clamp(0.0, max as f64) as u32;
        let tx1 = x1.clamp(0.0, max as f64) as u32;
        let ty0 = y0.clamp(0.0, max as f64) as u32;
        let ty1 = y1.clamp(0.0, max as f64) as u32;
        let mut tiles = Vec::new();
        for y in ty0..=ty1 {
            if tiles.len() as u32 >= limit * limit {
                break;
            }
            for x in tx0..=tx1.min(tx0.saturating_add(limit - 1)) {
                tiles.push(TileId::new(z, x, y));
            }
        }
        tiles
    }

    /// Move the map by `delta` screen pixels (drag delta: content follows the pointer).
    pub fn pan_by(&mut self, delta: Vec2) {
        let z = self.level();
        let (cx, cy) = self.centre_world(z);
        let s = self.scale_at(z) as f64;
        self.set_center(mercator::world_to_lonlat(
            cx - delta.x as f64 / s,
            cy - delta.y as f64 / s,
            z,
        ));
    }

    pub fn zoom_by(&mut self, factor: f32, anchor: Pos2) {
        self.zoom_to(self.zoom + factor.log2(), anchor);
    }

    /// Change zoom keeping the point under `anchor` fixed on screen.
    pub fn zoom_to(&mut self, zoom: f32, anchor: Pos2) {
        let anchor_ll = self.screen_to_lonlat(anchor);
        self.zoom = zoom.clamp(0.0, MAX_ZOOM);
        let z = self.level();
        let (ax, ay) = mercator::lonlat_to_world(anchor_ll, z);
        let s = self.scale_at(z) as f64;
        let half = self.half();
        self.set_center(mercator::world_to_lonlat(
            ax - (anchor.x as f64 - half.x as f64) / s,
            ay - (anchor.y as f64 - half.y as f64) / s,
            z,
        ));
    }

    pub fn set_center(&mut self, center: LonLat) {
        let mut lon = center.lon;
        if !(-180.0..=180.0).contains(&lon) {
            lon = ((lon + 180.0) % 360.0 + 360.0) % 360.0 - 180.0;
        }
        self.center = LonLat::new(lon, center.lat.clamp(-85.05112878, 85.05112878));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_keeps_anchor_fixed() {
        let mut vp = Viewport::new(LonLat::new(176.22, -40.91), 10.0);
        vp.screen = vec2(1000.0, 800.0);
        let anchor = pos2(300.0, 200.0);
        let before = vp.screen_to_lonlat(anchor);
        vp.zoom_to(13.4, anchor);
        let after = vp.screen_to_lonlat(anchor);
        assert!((before.lon - after.lon).abs() < 1e-7, "{} vs {}", before.lon, after.lon);
        assert!((before.lat - after.lat).abs() < 1e-7);
    }

    #[test]
    fn visible_tiles_cover_screen_and_stay_in_world() {
        let mut vp = Viewport::new(LonLat::new(0.0, 0.0), 2.0);
        vp.screen = vec2(1024.0, 1024.0);
        let tiles = vp.visible_tiles(2, 32);
        assert_eq!(tiles.len(), 16);
        assert!(tiles.iter().all(|t| t.x <= 3 && t.y <= 3));
    }
}
