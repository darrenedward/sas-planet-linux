//! Geographic coverage for regional base-map sources.
//!
//! A regional source only has chart tiles inside its home area and
//! returns blank tiles everywhere else. Knowing the bounds lets the
//! painter skip pointless tile requests outside the area (instead of
//! painting blank charts) and lets the live audit probe inside the
//! area, where the source is expected to work. Sources not listed
//! here are treated as global.

use crate::map::selection::Bounds;

/// Coverage bounds (west, south, east, north) for known regional sources.
pub fn coverage_for(source_id: &str) -> Option<Bounds> {
    match source_id {
        // GoMap.az island/coastal Azerbaijan coverage (whole country
        // plus Caspian margin), padded slightly beyond land borders.
        "GoMap_map" => Some(Bounds::new(44.5, 38.4, 50.6, 41.9)),
        _ => None,
    }
}

/// True when the tile (at its own zoom) intersects the coverage bounds.
pub fn tile_intersects(coverage: &Bounds, tile: crate::geo::TileId) -> bool {
    let (min, max) = crate::geo::mercator::tile_bounds(tile);
    max.lon >= coverage.west && min.lon <= coverage.east && max.lat >= coverage.south && min.lat <= coverage.north
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::mercator::lonlat_to_world;
    use crate::geo::LonLat;

    fn tile_at(lon: f64, lat: f64, z: u8) -> crate::geo::TileId {
        let w = lonlat_to_world(LonLat::new(lon, lat), z);
        crate::geo::TileId::new(z, (w.0 / 256.0) as u32, (w.1 / 256.0) as u32)
    }

    #[test]
    fn gomap_coverage_includes_baku_excludes_napier() {
        let cov = coverage_for("GoMap_map").unwrap();
        assert!(tile_intersects(&cov, tile_at(49.87, 40.41, 10))); // Baku
        assert!(!tile_intersects(&cov, tile_at(176.9, -39.5, 10))); // Napier
        assert!(coverage_for("navionics").is_none());
    }
}
