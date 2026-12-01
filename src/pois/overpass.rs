use super::{Poi, PoiCategory, PoiQuery, PoiSearchResult, PoiSource};
use crate::geo::LonLat;
use crate::map::measurement::{bearing_deg, distance_m};
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::collections::{BTreeMap, HashSet};
use std::io::Read;
use std::time::Duration;

pub const ENDPOINT: &str = "https://overpass-api.de/api/interpreter";
const MAX_RESPONSE_BYTES: u64 = 112_000;
const MAX_RESULTS: usize = 100;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(25);

#[derive(Debug, Clone, Copy, Default)]
pub struct OverpassSource;

impl PoiSource for OverpassSource {
    fn id(&self) -> &'static str {
        "openstreetmap-overpass"
    }

    fn name(&self) -> &'static str {
        "OpenStreetMap via Overpass"
    }

    fn endpoint(&self) -> &'static str {
        ENDPOINT
    }

    fn attribution(&self) -> &'static str {
        "© OpenStreetMap contributors · ODbL"
    }

    fn search(&self, query: &PoiQuery) -> Result<PoiSearchResult> {
        query.validate()?;
        let mut default_headers = reqwest::header::HeaderMap::new();
        default_headers.insert(
            reqwest::header::REFERER,
            reqwest::header::HeaderValue::from_static(concat!(env!("CARGO_PKG_REPOSITORY"), "/")),
        );
        let client = reqwest::blocking::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .default_headers(default_headers)
            .user_agent(concat!(
                "SAS.Planet-RS/",
                env!("CARGO_PKG_VERSION"),
                " (",
                env!("CARGO_PKG_REPOSITORY"),
                ")"
            ))
            .build()
            .context("create Overpass client")?;
        let response = client
            .post(self.endpoint())
            .form(&[("data", build_query(query))])
            .send()
            .context("request nearby OpenStreetMap places from Overpass")?
            .error_for_status()
            .context("Overpass rejected the POI search")?;
        if response
            .content_length()
            .is_some_and(|length| length > MAX_RESPONSE_BYTES)
        {
            bail!("Overpass response exceeds the 112 kB client limit");
        }
        let mut body = Vec::new();
        response
            .take(MAX_RESPONSE_BYTES + 1)
            .read_to_end(&mut body)
            .context("read Overpass response")?;
        if body.len() as u64 > MAX_RESPONSE_BYTES {
            bail!("Overpass response exceeds the 112 kB client limit");
        }
        let parsed: OverpassResponse =
            serde_json::from_slice(&body).context("parse Overpass response")?;
        Ok(PoiSearchResult {
            places: parse_elements(parsed.elements, query),
            response_bytes: body.len(),
        })
    }
}

#[derive(Debug, Deserialize)]
struct OverpassResponse {
    #[serde(default)]
    elements: Vec<OverpassElement>,
}

#[derive(Debug, Deserialize)]
struct OverpassElement {
    #[serde(rename = "type")]
    element_type: String,
    id: u64,
    lat: Option<f64>,
    lon: Option<f64>,
    center: Option<Center>,
    #[serde(default)]
    tags: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
struct Center {
    lat: f64,
    lon: f64,
}

fn build_query(query: &PoiQuery) -> String {
    let lat = format!("{:.5}", query.center.lat);
    let lon = format!("{:.5}", query.center.lon);
    let radius = query.radius_m;
    let name_filter = query
        .name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(|name| format!("[\"name\"~\"{}\",i]", escape_overpass_regex(name)))
        .unwrap_or_default();
    let mut clauses = String::new();
    for tag_filter in category_filters(query.category) {
        clauses.push_str(&format!(
            "  nwr(around:{radius},{lat},{lon}){tag_filter}{name_filter};\n"
        ));
    }
    format!("[out:json][timeout:20];\n(\n{clauses});\nout center tags qt {MAX_RESULTS};")
}

fn category_filters(category: PoiCategory) -> &'static [&'static str] {
    match category {
        PoiCategory::Any => &["[\"name\"]"],
        PoiCategory::Fuel => &[
            "[\"amenity\"=\"fuel\"]",
            "[\"seamark:type\"=\"fuel_station\"]",
        ],
        PoiCategory::Marina => &["[\"leisure\"=\"marina\"]", "[\"seamark:type\"=\"marina\"]"],
        PoiCategory::Harbour => &[
            "[\"harbour\"=\"yes\"]",
            "[\"landuse\"=\"harbour\"]",
            "[\"seamark:type\"=\"harbour\"]",
        ],
        PoiCategory::Food => &["[\"amenity\"~\"^(restaurant|cafe|fast_food|bar)$\"]"],
        PoiCategory::Shop => &["[\"shop\"]"],
        PoiCategory::Repair => &[
            "[\"craft\"=\"boatbuilder\"]",
            "[\"shop\"=\"boat\"]",
            "[\"amenity\"=\"boat_repair\"]",
            "[\"seamark:type\"=\"boat_repair\"]",
        ],
    }
}

fn escape_overpass_regex(input: &str) -> String {
    let mut regex = String::with_capacity(input.len());
    for character in input.chars() {
        if ".+*?()[]{}|^$\\".contains(character) {
            regex.push('\\');
        }
        regex.push(character);
    }
    regex.replace('\\', "\\\\").replace('"', "\\\"")
}

fn parse_elements(elements: Vec<OverpassElement>, query: &PoiQuery) -> Vec<Poi> {
    let mut seen = HashSet::new();
    let mut results = Vec::new();
    for element in elements {
        if !seen.insert((element.element_type.clone(), element.id)) {
            continue;
        }
        let position = element
            .lat
            .zip(element.lon)
            .map(|(lat, lon)| LonLat::new(lon, lat))
            .or_else(|| {
                element
                    .center
                    .map(|center| LonLat::new(center.lon, center.lat))
            });
        let Some(position) = position.filter(|position| valid_position(*position)) else {
            continue;
        };
        let Some(name) = element
            .tags
            .get("name")
            .or_else(|| element.tags.get("brand"))
            .or_else(|| element.tags.get("operator"))
            .filter(|name| !name.trim().is_empty())
        else {
            continue;
        };
        let category = display_category(&element.tags, query.category);
        results.push(Poi {
            source_id: OverpassSource.id().to_owned(),
            source_name: OverpassSource.name().to_owned(),
            object_id: format!("{}:{}", element.element_type, element.id),
            name: name.clone(),
            category,
            distance_m: distance_m(query.center, position),
            bearing_deg: bearing_deg(query.center, position),
            position,
        });
    }
    results.sort_by(|left, right| left.distance_m.total_cmp(&right.distance_m));
    results.truncate(MAX_RESULTS);
    results
}

fn display_category(tags: &BTreeMap<String, String>, selected: PoiCategory) -> String {
    tags.get("amenity")
        .or_else(|| tags.get("leisure"))
        .or_else(|| tags.get("shop"))
        .or_else(|| tags.get("craft"))
        .or_else(|| tags.get("seamark:type"))
        .or_else(|| tags.get("harbour"))
        .map(|value| humanize(value))
        .unwrap_or_else(|| selected.label().to_owned())
}

fn humanize(value: &str) -> String {
    value
        .split('_')
        .map(|part| {
            let mut chars = part.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().chain(chars).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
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

    fn query(category: PoiCategory, name: Option<&str>) -> PoiQuery {
        PoiQuery {
            center: LonLat::new(176.123456, -40.654321),
            radius_m: 1_500,
            category,
            name: name.map(str::to_owned),
        }
    }

    #[test]
    fn builds_bounded_nearby_queries_with_category_and_escaped_name() {
        let query = build_query(&query(PoiCategory::Fuel, Some("Bob's (Fuel)")));
        assert!(query.contains("[timeout:20]"));
        assert!(query.contains("out center tags qt 100;"));
        assert!(query.contains("around:1500,-40.65432,176.12346"));
        assert!(query.contains("[\"amenity\"=\"fuel\"]"));
        assert!(query.contains("[\"name\"~\"Bob's \\\\(Fuel\\\\)\",i]"));
    }

    #[test]
    fn parses_nodes_and_way_centers_sorts_and_deduplicates() {
        let response: OverpassResponse = serde_json::from_str(
            r#"{
                "elements": [
                    {"type":"way","id":2,"center":{"lat":-40.65,"lon":176.12},
                     "tags":{"name":"Marina","leisure":"marina"}},
                    {"type":"node","id":1,"lat":-40.6543,"lon":176.1234,
                     "tags":{"name":"Fuel","amenity":"fuel"}},
                    {"type":"node","id":1,"lat":-40.6543,"lon":176.1234,
                     "tags":{"name":"Fuel","amenity":"fuel"}},
                    {"type":"way","id":3,"tags":{"name":"No center"}}
                ]
            }"#,
        )
        .unwrap();
        let results = parse_elements(response.elements, &query(PoiCategory::Any, None));
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].name, "Fuel");
        assert_eq!(results[1].name, "Marina");
        assert_eq!(results[1].category, "Marina");
    }

    #[test]
    fn category_queries_keep_specific_tag_filters() {
        assert_eq!(category_filters(PoiCategory::Repair).len(), 4);
        assert!(build_query(&query(PoiCategory::Any, None)).contains("[\"name\"]"));
        assert!(build_query(&query(PoiCategory::Shop, None)).contains("[\"shop\"]"));
    }
}
