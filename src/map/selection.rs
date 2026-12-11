use crate::geo::mercator;
use crate::geo::{LonLat, TileId, TILE_SIZE};
use eframe::egui::{self, Color32, Pos2, Stroke};
use std::f64::consts::PI;

/// A geographic rectangle: west, south, east, north in degrees (WGS 84).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Bounds {
    pub west: f64,
    pub south: f64,
    pub east: f64,
    pub north: f64,
}

const MAX_LAT: f64 = 85.05112878;

impl Bounds {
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

    pub fn around(points: &[LonLat]) -> Option<Self> {
        let first = *points.first()?;
        let mut b = Self::new(first.lon, first.lat, first.lon, first.lat);
        for p in &points[1..] {
            b = Self::new(b.west.min(p.lon), b.south.min(p.lat), b.east.max(p.lon), b.north.max(p.lat));
        }
        Some(b)
    }

    pub fn center(&self) -> LonLat {
        LonLat::new((self.west + self.east) / 2.0, (self.south + self.north) / 2.0)
    }

    pub fn is_empty(&self) -> bool {
        self.west == self.east || self.south == self.north
    }

    /// Tile range covering the bounds at zoom `z`: x0, y0, x1, y1 inclusive.
    pub fn tile_range(&self, z: u8) -> (u32, u32, u32, u32) {
        let max = TileId::max_index(z) as f64;
        let n = mercator::world_size(z);
        let x0 = (((self.west + 180.0) / 360.0) * n / TILE_SIZE).floor().clamp(0.0, max);
        let x1 = (((self.east + 180.0) / 360.0) * n / TILE_SIZE).floor().clamp(0.0, max);
        let lat = |v: f64| v.clamp(-MAX_LAT, MAX_LAT).to_radians();
        let y_of = |l: f64| ((1.0 - (l.tan() + 1.0 / l.cos()).ln() / PI) / 2.0 * n / TILE_SIZE).floor().clamp(0.0, max);
        (x0 as u32, y_of(lat(self.north)) as u32, x1 as u32, y_of(lat(self.south)) as u32)
    }

    /// Every tile of the bounds at zoom `z`, row by row.
    pub fn tiles(&self, z: u8) -> Vec<TileId> {
        let (x0, y0, x1, y1) = self.tile_range(z);
        let mut out = Vec::with_capacity(((x1 - x0 + 1) as usize) * ((y1 - y0 + 1) as usize));
        for y in y0..=y1 {
            for x in x0..=x1 {
                out.push(TileId::new(z, x, y));
            }
        }
        out
    }

    pub fn describe(&self) -> String {
        format!("W {:.5}  S {:.5}  E {:.5}  N {:.5}", self.west, self.south, self.east, self.north)
    }
}

/// What the user selected, as SAS.Planet's Selection Manager models it.
#[derive(Debug, Clone, PartialEq)]
pub enum Selection {
    Rect(Bounds),
    Polygon(Vec<LonLat>),
}

impl Default for Selection {
    fn default() -> Self {
        Selection::Rect(Bounds::default())
    }
}

impl Selection {
    /// A rectangular selection from west/south/east/north degrees.
    pub fn new(west: f64, south: f64, east: f64, north: f64) -> Self {
        Selection::Rect(Bounds::new(west, south, east, north))
    }

    pub fn rect(a: LonLat, b: LonLat) -> Self {
        Selection::Rect(Bounds::new(a.lon.min(b.lon), a.lat.min(b.lat), a.lon.max(b.lon), a.lat.max(b.lat)))
    }

    /// The rectangle between two corner points, in any order.
    pub fn between(a: LonLat, b: LonLat) -> Self {
        Self::rect(a, b)
    }

    pub fn from_visible(vp: &super::viewport::Viewport) -> Self {
        let size = vp.screen;
        Selection::rect(vp.screen_to_lonlat(egui::pos2(0.0, 0.0)), vp.screen_to_lonlat(egui::pos2(size.x, size.y)))
    }

    pub fn label(&self) -> &'static str {
        match self {
            Selection::Rect(_) => "Rectangular",
            Selection::Polygon(_) => "Polygonal",
        }
    }

    pub fn bounds(&self) -> Bounds {
        match self {
            Selection::Rect(b) => *b,
            Selection::Polygon(points) => Bounds::around(points).unwrap_or_default(),
        }
    }

    pub fn is_empty(&self) -> bool {
        match self {
            Selection::Rect(b) => b.is_empty(),
            Selection::Polygon(p) => p.len() < 3,
        }
    }

    pub fn vertex_count(&self) -> usize {
        match self {
            Selection::Rect(_) => 4,
            Selection::Polygon(p) => p.len(),
        }
    }

    /// Whether a tile contributes to this selection: inside the rectangle, or
    /// touching the polygon.
    pub fn contains_tile(&self, tile: TileId) -> bool {
        match self {
            Selection::Rect(b) => {
                let (x0, y0, x1, y1) = b.tile_range(tile.z);
                tile.x >= x0 && tile.x <= x1 && tile.y >= y0 && tile.y <= y1
            }
            Selection::Polygon(points) => polygon_touches_tile(points, tile),
        }
    }

    /// Tile range covering the selection at zoom `z`: x0, y0, x1, y1 inclusive.
    pub fn tile_range(&self, z: u8) -> (u32, u32, u32, u32) {
        self.bounds().tile_range(z)
    }

    /// Tiles of the selection at zoom `z` (a polygon's bounding box, filtered).
    pub fn tiles(&self, z: u8) -> Vec<TileId> {
        let all = self.bounds().tiles(z);
        match self {
            Selection::Rect(_) => all,
            Selection::Polygon(_) => all.into_iter().filter(|t| self.contains_tile(*t)).collect(),
        }
    }

    /// Number of tiles the selection spans at the given zoom levels.
    pub fn tile_count(&self, zooms: &[u8]) -> u64 {
        zooms.iter().map(|z| self.tile_count_at(*z)).sum()
    }

    pub fn tile_count_at(&self, z: u8) -> u64 {
        match self {
            Selection::Rect(b) => {
                let (x0, y0, x1, y1) = b.tile_range(z);
                (u64::from(x1 - x0) + 1) * (u64::from(y1 - y0) + 1)
            }
            Selection::Polygon(_) => self.tiles(z).len() as u64,
        }
    }

    /// Screen points of the shape for the current view.
    fn screen_points(&self, vp: &super::viewport::Viewport, origin: Pos2) -> Vec<Pos2> {
        let to_screen = |p: LonLat| vp.lonlat_to_screen(p) + origin.to_vec2();
        match self {
            Selection::Rect(b) => vec![
                to_screen(LonLat::new(b.west, b.north)),
                to_screen(LonLat::new(b.east, b.north)),
                to_screen(LonLat::new(b.east, b.south)),
                to_screen(LonLat::new(b.west, b.south)),
            ],
            Selection::Polygon(points) => points.iter().map(|p| to_screen(*p)).collect(),
        }
    }

    /// SAS.Planet's selection look: translucent fill, contrasting border, handles.
    pub fn paint(&self, ui: &egui::Ui, vp: &super::viewport::Viewport, origin: Pos2) {
        paint_shape(ui, &self.screen_points(vp, origin), true);
    }

    pub fn describe(&self) -> String {
        match self {
            Selection::Rect(b) => b.describe(),
            Selection::Polygon(p) => format!("Polygon, {} points, {}", p.len(), Bounds::around(p).unwrap_or_default().describe()),
        }
    }
}

/// Screen distance within which clicking the first vertex closes the
/// in-progress polygon instead of adding another vertex.
pub const POLYGON_CLOSE_HIT_PX: f32 = 10.0;

pub fn click_closes_polygon(first: Pos2, click: Pos2, point_count: usize) -> bool {
    point_count >= 3 && first.distance(click) <= POLYGON_CLOSE_HIT_PX
}

/// Draws a (possibly still open) selection outline with handles.
pub fn paint_shape(ui: &egui::Ui, points: &[Pos2], closed: bool) {
    if points.is_empty() {
        return;
    }
    let painter = ui.painter();
    let fill = Color32::from_rgba_premultiplied(51, 153, 255, 60);
    let stroke = Stroke::new(2.0, Color32::from_rgb(255, 200, 0));
    if closed && points.len() >= 3 {
        for i in 1..points.len() - 1 {
            painter.add(egui::Shape::convex_polygon(vec![points[0], points[i], points[i + 1]], fill, Stroke::NONE));
        }
    }
    painter.add(egui::Shape::line(points.to_vec(), stroke));
    if closed {
        painter.line_segment([points[points.len() - 1], points[0]], stroke);
    }
    for p in points {
        painter.circle_filled(*p, 4.0, Color32::from_rgb(255, 200, 0));
    }
}

fn tile_rect(tile: TileId) -> (f64, f64, f64, f64) {
    let (x, y) = mercator::tile_origin(tile);
    (x, y, x + TILE_SIZE, y + TILE_SIZE)
}

fn point_in_polygon(points: &[LonLat], p: LonLat) -> bool {
    let mut inside = false;
    let n = points.len();
    for i in 0..n {
        let a = points[i];
        let b = points[(i + 1) % n];
        if ((a.lat > p.lat) != (b.lat > p.lat)) && (p.lon < (b.lon - a.lon) * (p.lat - a.lat) / (b.lat - a.lat) + a.lon) {
            inside = !inside;
        }
    }
    inside
}

fn segments_cross(a: LonLat, b: LonLat, c: LonLat, d: LonLat) -> bool {
    let orient = |p: LonLat, q: LonLat, r: LonLat| (q.lon - p.lon) * (r.lat - p.lat) - (q.lat - p.lat) * (r.lon - p.lon);
    (orient(a, b, c) * orient(a, b, d) < 0.0) && (orient(c, d, a) * orient(c, d, b) < 0.0)
}

/// A tile counts when a corner is inside the polygon, a polygon vertex is
/// inside the tile, or a polygon edge crosses a tile edge.
fn polygon_touches_tile(points: &[LonLat], tile: TileId) -> bool {
    let (x0, y0, x1, y1) = tile_rect(tile);
    let corners = [
        mercator::world_to_lonlat(x0, y0, tile.z),
        mercator::world_to_lonlat(x1, y0, tile.z),
        mercator::world_to_lonlat(x1, y1, tile.z),
        mercator::world_to_lonlat(x0, y1, tile.z),
    ];
    if corners.iter().any(|c| point_in_polygon(points, *c)) {
        return true;
    }
    let inside_tile = |p: LonLat| {
        let (px, py) = mercator::lonlat_to_world(p, tile.z);
        px >= x0 && px <= x1 && py >= y0 && py <= y1
    };
    if points.iter().any(|p| inside_tile(*p)) {
        return true;
    }
    let n = points.len();
    (0..n).any(|i| {
        let a = points[i];
        let b = points[(i + 1) % n];
        (0..4).any(|k| segments_cross(a, b, corners[k], corners[(k + 1) % 4]))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn castle_point_range_at_z14() {
        let b = Bounds::new(176.13, -40.98, 176.31, -40.85);
        let (x0, y0, x1, y1) = b.tile_range(14);
        assert_eq!((x1 - x0, y1 - y0), (9, 8), "{x0} {y0} {x1} {y1}");
        let sel = Selection::Rect(b);
        assert_eq!(sel.tile_count(&[14]), 90);
        assert_eq!(sel.tile_count(&[13, 14]), 30 + 90);
        assert_eq!(b.tile_range(0).0, 0);
        assert!(!sel.is_empty());
    }

    #[test]
    fn polygon_tiles_are_those_it_touches() {
        let poly = Selection::Polygon(vec![
            LonLat::new(176.20, -40.93),
            LonLat::new(176.24, -40.93),
            LonLat::new(176.24, -40.90),
            LonLat::new(176.20, -40.90),
        ]);
        let z = 14;
        let bbox = poly.bounds().tiles(z).len();
        let inside = poly.tiles(z).len();
        assert!(inside > 0 && inside <= bbox, "{inside} of {bbox}");
        assert!(poly.contains_tile(poly.tiles(z)[0]));
        assert!(!poly.contains_tile(TileId::new(z, 0, 0)));
        assert_eq!(poly.tile_count(&[z]) as usize, inside);
        assert_eq!(poly.label(), "Polygonal");
        assert_eq!(poly.vertex_count(), 4);
    }

    #[test]
    fn thin_diagonal_polygon_crossing_a_tile_counts() {
        let (x0, y0, _, _) = tile_rect(TileId::new(14, 16210, 10234));
        let (cx, cy) = (x0 + TILE_SIZE / 2.0, y0 + TILE_SIZE / 2.0);
        let p = |dx: f64, dy: f64| mercator::world_to_lonlat(cx + dx, cy + dy, 14);
        let strip = Selection::Polygon(vec![p(-3.0, -3.0), p(-2.5, -2.5), p(3.0, 3.0), p(2.5, 3.5)]);
        assert!(strip.contains_tile(TileId::new(14, 16210, 10234)));
    }

    #[test]
    fn bounds_normalise_and_clamp() {
        let b = Bounds::new(176.3, -40.1, 176.1, -40.9);
        assert_eq!((b.west, b.east), (176.1, 176.3));
        assert_eq!((b.south, b.north), (-40.9, -40.1));
        assert_eq!(Bounds::new(-200.0, -95.0, 200.0, 95.0).north, MAX_LAT);
        assert!(Selection::rect(LonLat::new(1.0, 2.0), LonLat::new(1.0, 2.0)).is_empty());
        assert_eq!(Bounds::around(&[LonLat::new(1.0, 2.0), LonLat::new(-1.0, 4.0)]), Some(Bounds::new(-1.0, 2.0, 1.0, 4.0)));
        assert!(Selection::Polygon(vec![LonLat::new(1.0, 2.0), LonLat::new(2.0, 3.0)]).is_empty());
    }

    #[test]
    fn click_near_first_vertex_closes_polygon() {
        let first = Pos2::new(100.0, 100.0);
        // Within hit radius and enough vertices: closes.
        assert!(click_closes_polygon(first, Pos2::new(105.0, 103.0), 3));
        assert!(click_closes_polygon(first, first, 5));
        // Too far away: just another vertex.
        assert!(!click_closes_polygon(first, Pos2::new(130.0, 100.0), 4));
        // Fewer than 3 vertices can never close into a polygon.
        assert!(!click_closes_polygon(first, first, 2));
    }
}
