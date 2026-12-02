use super::{Poi, PoiCategory, PoiQuery, PoiSearchResult, PoiSource};
use crate::geo::LonLat;
use crate::map::measurement::{bearing_deg, distance_m};
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::path::Path;

pub const MAX_GEOJSON_BYTES: usize = 10 * 1024 * 1024;
pub const MAX_GEOJSON_FEATURES: usize = 50_000;
const GEOJSON_SOURCE_ID: &str = "local-geojson";

#[derive(Debug, Clone)]
pub struct GeoJsonSource {
    dataset_name: String,
    attribution: String,
    places: Vec<LocalPlace>,
}

#[derive(Debug, Clone)]
struct LocalPlace {
    object_id: String,
    name: String,
    category: String,
    position: LonLat,
}

#[derive(Debug, Deserialize)]
struct FeatureCollection {
    #[serde(rename = "type")]
    kind: String,
    name: Option<String>,
    attribution: Option<String>,
    features: Vec<Feature>,
}

#[derive(Debug, Deserialize)]
struct Feature {
    #[serde(rename = "type")]
    kind: String,
    id: Option<Value>,
    geometry: Option<Geometry>,
    properties: Option<Map<String, Value>>,
}

#[derive(Debug, Deserialize)]
struct Geometry {
    #[serde(rename = "type")]
    kind: String,
    coordinates: Vec<f64>,
}

impl GeoJsonSource {
    pub fn from_file(path: &Path) -> Result<Self> {
        let metadata = std::fs::metadata(path)
            .with_context(|| format!("reading metadata for {}", path.display()))?;
        ensure!(
            metadata.len() <= MAX_GEOJSON_BYTES as u64,
            "GeoJSON file exceeds the 10 MB limit"
        );
        let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        Self::from_bytes(&path.to_string_lossy(), &bytes)
    }

    pub fn from_bytes(source_path: &str, input: &[u8]) -> Result<Self> {
        ensure!(
            input.len() <= MAX_GEOJSON_BYTES,
            "GeoJSON file exceeds the 10 MB limit"
        );
        let text = std::str::from_utf8(input).context("GeoJSON must be UTF-8")?;
        let collection: FeatureCollection =
            serde_json::from_str(text).context("parsing GeoJSON FeatureCollection")?;
        ensure!(
            collection.kind == "FeatureCollection",
            "GeoJSON root must be a FeatureCollection"
        );
        ensure!(
            collection.features.len() <= MAX_GEOJSON_FEATURES,
            "GeoJSON exceeds the 50,000 feature limit"
        );

        let dataset_name = collection
            .name
            .filter(|name| !name.trim().is_empty())
            .or_else(|| {
                Path::new(source_path)
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| "Local places".into());
        let attribution = collection
            .attribution
            .filter(|attribution| !attribution.trim().is_empty())
            .unwrap_or_else(|| "User-provided local GeoJSON".into());
        let places: Vec<LocalPlace> = collection
            .features
            .into_iter()
            .enumerate()
            .filter_map(|(index, feature)| parse_feature(index, feature))
            .collect();
        ensure!(
            !places.is_empty(),
            "GeoJSON contains no valid named Point features"
        );

        Ok(Self {
            dataset_name,
            attribution,
            places,
        })
    }

    pub fn dataset_name(&self) -> &str {
        &self.dataset_name
    }

    pub fn attribution_text(&self) -> &str {
        &self.attribution
    }

    pub fn place_count(&self) -> usize {
        self.places.len()
    }
}

impl PoiSource for GeoJsonSource {
    fn id(&self) -> &'static str {
        GEOJSON_SOURCE_ID
    }

    fn name(&self) -> &'static str {
        "Local GeoJSON"
    }

    fn endpoint(&self) -> &'static str {
        "file://local-geojson"
    }

    fn attribution(&self) -> &'static str {
        "User-provided local GeoJSON"
    }

    fn search(&self, query: &PoiQuery) -> Result<PoiSearchResult> {
        query.validate()?;
        let name_filter = query.name.as_deref().map(str::to_lowercase);
        let mut places: Vec<Poi> = self
            .places
            .iter()
            .filter(|place| category_matches(query.category, &place.category))
            .filter(|place| {
                name_filter
                    .as_ref()
                    .is_none_or(|name| place.name.to_lowercase().contains(name))
            })
            .filter_map(|place| {
                let distance = distance_m(query.center, place.position);
                (distance <= query.radius_m as f64).then(|| Poi {
                    source_id: GEOJSON_SOURCE_ID.into(),
                    source_name: self.dataset_name.clone(),
                    object_id: place.object_id.clone(),
                    name: place.name.clone(),
                    category: place.category.clone(),
                    position: place.position,
                    distance_m: distance,
                    bearing_deg: bearing_deg(query.center, place.position),
                })
            })
            .collect();
        places.sort_by(|left, right| {
            left.distance_m
                .total_cmp(&right.distance_m)
                .then_with(|| left.name.cmp(&right.name))
        });
        Ok(PoiSearchResult {
            places,
            response_bytes: 0,
        })
    }
}

fn parse_feature(index: usize, feature: Feature) -> Option<LocalPlace> {
    if feature.kind != "Feature" {
        return None;
    }
    let geometry = feature.geometry?;
    if geometry.kind != "Point" || geometry.coordinates.len() < 2 {
        return None;
    }
    let position = LonLat::new(geometry.coordinates[0], geometry.coordinates[1]);
    if !valid_position(position) {
        return None;
    }
    let properties = feature.properties?;
    let name = property_text(&properties, &["name", "title"])?;
    let category = property_text(
        &properties,
        &["category", "type", "kind", "amenity", "leisure", "shop"],
    )
    .map(|category| normalize_category(&category))
    .unwrap_or_else(|| "Other".into());
    let object_id = feature
        .id
        .and_then(|id| match id {
            Value::String(id) => Some(id),
            Value::Number(id) => Some(id.to_string()),
            _ => None,
        })
        .unwrap_or_else(|| format!("feature-{}", index + 1));
    Some(LocalPlace {
        object_id,
        name,
        category,
        position,
    })
}

fn property_text(properties: &Map<String, Value>, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|key| properties.get(*key).and_then(Value::as_str))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn normalize_category(category: &str) -> String {
    let category = category
        .trim()
        .to_ascii_lowercase()
        .replace(['_', '-'], " ");
    match category.as_str() {
        "fuel" | "fuel dock" | "fuel station" => "Fuel".into(),
        "marina" | "yacht club" => "Marina".into(),
        "harbour" | "harbor" | "port" => "Harbour".into(),
        "food" | "cafe" | "restaurant" | "pub" | "bar" => "Food & drink".into(),
        "shop" | "store" | "convenience" => "Shop".into(),
        "repair" | "boat repair" | "boatyard" | "mechanic" => "Boat repair".into(),
        _ => category,
    }
}

fn category_matches(filter: PoiCategory, place_category: &str) -> bool {
    let category = place_category.to_ascii_lowercase();
    match filter {
        PoiCategory::Any => true,
        PoiCategory::Fuel => category.contains("fuel"),
        PoiCategory::Marina => category.contains("marina") || category.contains("yacht club"),
        PoiCategory::Harbour => {
            category.contains("harbour") || category.contains("harbor") || category == "port"
        }
        PoiCategory::Food => ["food", "cafe", "restaurant", "pub", "bar"]
            .iter()
            .any(|term| category.contains(term)),
        PoiCategory::Shop => ["shop", "store", "convenience"]
            .iter()
            .any(|term| category.contains(term)),
        PoiCategory::Repair => ["repair", "boatyard", "mechanic"]
            .iter()
            .any(|term| category.contains(term)),
    }
}

fn valid_position(position: LonLat) -> bool {
    position.lon.is_finite()
        && position.lat.is_finite()
        && (-180.0..=180.0).contains(&position.lon)
        && (-90.0..=90.0).contains(&position.lat)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::LonLat;
    use crate::pois::{PoiCategory, PoiQuery, PoiSource};

    #[test]
    fn local_geojson_search_filters_by_name_category_and_radius() {
        let source = GeoJsonSource::from_bytes(
            "harbour-places.geojson",
            br#"{
              "type": "FeatureCollection",
              "name": "Harbour places",
              "attribution": "Harbour Authority",
              "features": [
                {"type":"Feature","id":"fuel-1","properties":{"name":"Fuel Wharf","category":"fuel"},
                 "geometry":{"type":"Point","coordinates":[176.2005,-40.9]}},
                {"type":"Feature","id":"fuel-2","properties":{"name":"Outer Fuel","category":"fuel"},
                 "geometry":{"type":"Point","coordinates":[176.25,-40.9]}},
                {"type":"Feature","id":"marina-1","properties":{"name":"Harbour Marina","category":"marina"},
                 "geometry":{"type":"Point","coordinates":[176.2002,-40.9]}}
              ]
            }"#,
        )
        .unwrap();
        let query = PoiQuery {
            center: LonLat::new(176.2, -40.9),
            radius_m: 1_000,
            category: PoiCategory::Fuel,
            name: Some("wharf".into()),
        };

        let results = source.search(&query).unwrap();

        assert_eq!(source.name(), "Local GeoJSON");
        assert_eq!(source.dataset_name(), "Harbour places");
        assert_eq!(source.attribution_text(), "Harbour Authority");
        assert_eq!(results.places.len(), 1);
        assert_eq!(results.places[0].object_id, "fuel-1");
        assert_eq!(results.places[0].name, "Fuel Wharf");
        assert_eq!(results.places[0].source_id, "local-geojson");
        assert!(results.places[0].distance_m < 100.0);
        assert_eq!(results.response_bytes, 0);
    }

    #[test]
    fn local_geojson_rejects_invalid_collections_and_caps_file_size() {
        assert!(GeoJsonSource::from_bytes("bad.geojson", br#"{"type":"Feature"}"#).is_err());
        assert!(
            GeoJsonSource::from_bytes("large.geojson", &vec![b' '; 10 * 1024 * 1024 + 1]).is_err()
        );
    }
}
