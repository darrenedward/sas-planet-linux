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
        let ll = mercator::world_to_lonlat(
            cx + (pos.x as f64 - half.x as f64) / s,
            cy + (pos.y as f64 - half.y as f64) / s,
            z,
        );
        // Normalise across the antimeridian so stored points stay in range.
        LonLat::new((ll.lon + 180.0).rem_euclid(360.0) - 180.0, ll.lat)
    }

    pub fn lonlat_to_screen(&self, p: LonLat) -> Pos2 {
        let z = self.level();
        let (wx, wy) = mercator::lonlat_to_world(p, z);
        let (cx, cy) = self.centre_world(z);
        let s = self.scale_at(z) as f64;
        let half = self.half();
        // Shortest wrapped offset: a point just across the antimeridian
        // from the centre appears just beside it, not a world away.
        let n = mercator::world_size(z);
        let dx = (wx - cx) - n * ((wx - cx) / n).round();
        pos2(
            (half.x as f64 + dx * s) as f32,
            (half.y as f64 + (wy - cy) * s) as f32,
        )
    }

    /// Screen rectangle of `tile`, whatever zoom it belongs to. The world
    /// repeats horizontally: the copy nearest the screen centre is used.
    pub fn tile_rect(&self, tile: TileId) -> Rect {
        let (ox, oy) = mercator::tile_origin(tile);
        let (cx, cy) = self.centre_world(tile.z);
        let s = self.scale_at(tile.z) as f64;
        let half = self.half();
        let world_px = mercator::world_size(tile.z) * s;
        let mut x0 = half.x as f64 + (ox - cx) * s;
        // Shift by whole worlds so the tile copy sits nearest the centre.
        let shift = ((half.x as f64 - (x0 + TILE_SIZE as f64 * s / 2.0)) / world_px).round();
        x0 += shift * world_px;
        let y0 = half.y as f64 + (oy - cy) * s;
        Rect::from_min_size(pos2(x0 as f32, y0 as f32), vec2((TILE_SIZE * s) as f32, (TILE_SIZE * s) as f32))
    }

    /// Screen rectangle of `tile` in world copy `wrap_k` (0 = the stored
    /// world, ±1 = one world width east/west). Used for wrapped painting.
    pub fn tile_rect_wrapped(&self, tile: TileId, wrap_k: i32) -> Rect {
        let (ox, oy) = mercator::tile_origin(tile);
        let (cx, cy) = self.centre_world(tile.z);
        let s = self.scale_at(tile.z) as f64;
        let half = self.half();
        let world_px = mercator::world_size(tile.z) * s;
        let x0 = half.x as f64 + (ox - cx) * s + wrap_k as f64 * world_px;
        let y0 = half.y as f64 + (oy - cy) * s;
        Rect::from_min_size(pos2(x0 as f32, y0 as f32), vec2((TILE_SIZE * s) as f32, (TILE_SIZE * s) as f32))
    }

    /// Unwrapped tile column range covering the screen at `z`: columns may
    /// be < 0 or >= 2^z across the antimeridian. Rows clamp to the world
    /// (no vertical wrap). A row wider than the world is capped to one
    /// full world of columns.
    fn visible_range(&self, z: u8, limit: u32) -> (i64, i64, u32, u32) {
        let max = TileId::max_index(z) as i64;
        let n = (max + 1).max(1);
        let (cx, cy) = self.centre_world(z);
        let s = self.scale_at(z) as f64;
        let half = self.half();
        let tx0 = ((cx - half.x as f64 / s) / TILE_SIZE).floor() as i64;
        let mut tx1 = ((cx + half.x as f64 / s) / TILE_SIZE).floor() as i64;
        if tx1 - tx0 + 1 > n {
            tx1 = tx0 + n - 1;
        }
        let max_x = tx0.saturating_add(i64::from(limit.saturating_sub(1)));
        if tx1 > max_x {
            tx1 = max_x;
        }
        let ty0 = (((cy - half.y as f64 / s) / TILE_SIZE).floor() as i64).clamp(0, max) as u32;
        let ty1 = (((cy + half.y as f64 / s) / TILE_SIZE).floor() as i64).clamp(0, max) as u32;
        (tx0, tx1, ty0, ty1)
    }

    /// Tiles covering the screen at `z`, capped at `limit` per axis.
    /// Columns wrap around the antimeridian (normalised to 0..=2^z-1).
    pub fn visible_tiles(&self, z: u8, limit: u32) -> Vec<TileId> {
        self.visible_tile_cells(z, limit)
            .into_iter()
            .map(|(tile, _)| tile)
            .collect()
    }

    /// Like `visible_tiles`, but each tile carries its world-copy index
    /// `k` so it can be painted at `tile_rect_wrapped(tile, k)` — east of
    /// the seam a normalized column 0 tile has k = 1, and so on.
    pub fn visible_tile_cells(&self, z: u8, limit: u32) -> Vec<(TileId, i32)> {
        let n = (TileId::max_index(z) as i64 + 1).max(1);
        let (tx0, tx1, ty0, ty1) = self.visible_range(z, limit);
        let mut cells = Vec::new();
        for y in ty0..=ty1 {
            if cells.len() as u32 >= limit * limit {
                break;
            }
            for x in tx0..=tx1 {
                let tile = TileId::new(z, x.rem_euclid(n) as u32, y);
                cells.push((tile, x.div_euclid(n) as i32));
            }
        }
        cells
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

    #[test]
    fn antimeridian_wraps_tiles_and_points() {
        // Centred just west of the seam (Napier-like): the world must
        // continue east into column 0 of the next world copy, so the
        // Chatham Islands (-176°) are a short pan east, not a jump.
        let mut vp = Viewport::new(LonLat::new(179.9, -40.0), 10.0);
        vp.screen = vec2(800.0, 600.0);
        let cells = vp.visible_tile_cells(10, 64);
        assert!(
            cells.iter().any(|(t, k)| t.x == 0 && *k == 1),
            "expected wrapped column 0 in the east copy"
        );
        assert!(cells.iter().all(|(t, _)| t.x < 1024));
        // A point across the seam projects just east of centre.
        let p = vp.lonlat_to_screen(LonLat::new(-179.9, -40.0));
        assert!(p.x > vp.half().x && p.x < vp.half().x + 200.0, "seam point at {p:?}");
        // Screen east edge normalises to negative longitude.
        let ll = vp.screen_to_lonlat(pos2(799.0, 300.0));
        assert!(ll.lon < 0.0, "east edge lon {}", ll.lon);
        // Wrapped rect for column 0 sits east of centre.
        let y = cells.iter().find(|(t, k)| t.x == 0 && *k == 1).unwrap().0.y;
        let rect = vp.tile_rect_wrapped(TileId::new(10, 0, y), 1);
        assert!(rect.center().x > vp.half().x, "wrapped rect centre {:?}", rect.center());
    }
}
