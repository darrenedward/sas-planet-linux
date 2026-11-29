use super::{LonLat, TileId, TILE_SIZE};

/// Total pixel width/height of the world at zoom `z`.
pub fn world_size(z: u8) -> f64 {
    TILE_SIZE * (1u64 << z) as f64
}

/// Longitude/latitude to pixel coordinates (origin top-left) at zoom `z`.
pub fn lonlat_to_world(p: LonLat, z: u8) -> (f64, f64) {
    let n = world_size(z);
    let lat = p.lat.clamp(-85.05112878, 85.05112878).to_radians();
    let x = (p.lon + 180.0) / 360.0 * n;
    let y = (1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / std::f64::consts::PI) / 2.0 * n;
    (x, y)
}

/// Pixel coordinates at zoom `z` to longitude/latitude.
pub fn world_to_lonlat(x: f64, y: f64, z: u8) -> LonLat {
    let n = world_size(z);
    let lon = x / n * 360.0 - 180.0;
    let lat = (std::f64::consts::PI * (1.0 - 2.0 * y / n)).sinh().atan().to_degrees();
    LonLat::new(lon, lat)
}

/// The tile containing `p` at zoom `z`.
pub fn lonlat_to_tile(p: LonLat, z: u8) -> TileId {
    let (x, y) = lonlat_to_world(p, z);
    let max = TileId::max_index(z) as f64;
    TileId::new(
        z,
        (x / TILE_SIZE).floor().clamp(0.0, max) as u32,
        (y / TILE_SIZE).floor().clamp(0.0, max) as u32,
    )
}

/// Top-left pixel of `tile` at its own zoom.
pub fn tile_origin(tile: TileId) -> (f64, f64) {
    (tile.x as f64 * TILE_SIZE, tile.y as f64 * TILE_SIZE)
}

/// North-west and south-east corners of `tile`.
pub fn tile_bounds(tile: TileId) -> (LonLat, LonLat) {
    let (x, y) = tile_origin(tile);
    (
        world_to_lonlat(x, y, tile.z),
        world_to_lonlat(x + TILE_SIZE, y + TILE_SIZE, tile.z),
    )
}

/// Ground resolution in metres per pixel at `lat` and zoom `z` (WGS84 equatorial radius).
pub fn metres_per_pixel(lat: f64, z: u8) -> f64 {
    let cos = lat.to_radians().cos();
    156_543.033_92 * cos / (1u64 << z) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, eps: f64) -> bool {
        (a - b).abs() < eps
    }

    #[test]
    fn round_trips() {
        for p in [
            LonLat::new(0.0, 0.0),
            LonLat::new(176.22, -40.91),
            LonLat::new(-179.5, 70.0),
        ] {
            for z in [0u8, 5, 12, 18] {
                let (x, y) = lonlat_to_world(p, z);
                let back = world_to_lonlat(x, y, z);
                assert!(close(back.lon, p.lon, 1e-9), "{p:?} z{z} lon {}", back.lon);
                assert!(close(back.lat, p.lat, 1e-9), "{p:?} z{z} lat {}", back.lat);
            }
        }
    }

    #[test]
    fn tile_addressing() {
        let t = lonlat_to_tile(LonLat::new(176.22, -40.91), 12);
        assert_eq!(t.z, 12);
        assert_eq!(t.tms_row(), TileId::max_index(12) - t.y);
        let parent = t.parent().unwrap();
        assert_eq!(parent.x, t.x / 2);
        assert_eq!(parent.y, t.y / 2);
        assert_eq!(t.ancestor(2), parent.parent());
    }

    #[test]
    fn quadkey_matches_bing_examples() {
        assert_eq!(TileId::new(1, 0, 0).quadkey(), "0");
        assert_eq!(TileId::new(2, 3, 1).quadkey(), "13");
        assert_eq!(TileId::new(3, 5, 2).quadkey(), "120");
    }
}
