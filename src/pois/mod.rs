pub mod geojson;
pub mod overpass;

use crate::geo::LonLat;
use anyhow::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PoiCategory {
    #[default]
    Any,
    Fuel,
    Marina,
    Harbour,
    Food,
    Shop,
    Repair,
}

impl PoiCategory {
    pub const ALL: [Self; 7] = [
        Self::Any,
        Self::Fuel,
        Self::Marina,
        Self::Harbour,
        Self::Food,
        Self::Shop,
        Self::Repair,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Any => "Any named place",
            Self::Fuel => "Fuel",
            Self::Marina => "Marina",
            Self::Harbour => "Harbour",
            Self::Food => "Food & drink",
            Self::Shop => "Shop",
            Self::Repair => "Boat repair",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PoiQuery {
    pub center: LonLat,
    pub radius_m: u32,
    pub category: PoiCategory,
    pub name: Option<String>,
}

impl PoiQuery {
    pub fn validate(&self) -> Result<()> {
        anyhow::ensure!(
            self.center.lon.is_finite()
                && self.center.lat.is_finite()
                && (-180.0..=180.0).contains(&self.center.lon)
                && (-90.0..=90.0).contains(&self.center.lat),
            "Search center must be a valid longitude and latitude"
        );
        anyhow::ensure!(
            (100..=10_000).contains(&self.radius_m),
            "Search radius must be between 100 m and 10 km"
        );
        if let Some(name) = &self.name {
            anyhow::ensure!(
                name.chars().count() <= 80,
                "Name search must be 80 characters or fewer"
            );
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Poi {
    pub source_id: String,
    pub source_name: String,
    pub object_id: String,
    pub name: String,
    pub category: String,
    pub position: LonLat,
    pub distance_m: f64,
    pub bearing_deg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PoiSearchResult {
    pub places: Vec<Poi>,
    pub response_bytes: usize,
}

/// Source-owned boundary for searching provider data without persisting it.
pub trait PoiSource: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn endpoint(&self) -> &'static str;
    fn attribution(&self) -> &'static str;
    fn search(&self, query: &PoiQuery) -> Result<PoiSearchResult>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_rejects_invalid_coordinates_radius_and_oversized_name() {
        let mut query = PoiQuery {
            center: LonLat::new(181.0, 0.0),
            radius_m: 1_000,
            category: PoiCategory::Fuel,
            name: None,
        };
        assert!(query.validate().is_err());
        query.center = LonLat::new(0.0, 0.0);
        query.radius_m = 10_001;
        assert!(query.validate().is_err());
        query.radius_m = 1_000;
        query.name = Some("x".repeat(81));
        assert!(query.validate().is_err());
    }
}
