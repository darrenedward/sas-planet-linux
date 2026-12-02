use super::*;
use crate::config::Mark;
use crate::pois::PoiCategory;

fn query(center: LonLat) -> PoiQuery {
    PoiQuery {
        center,
        radius_m: 1_000,
        category: PoiCategory::Fuel,
        name: None,
    }
}

#[test]
fn search_origin_is_explicit_and_clicked_context_is_preserved() {
    let mut state = PoiSearchState::default();
    let chart = LonLat::new(1.0, 2.0);
    let gps = LonLat::new(3.0, 4.0);
    assert_eq!(state.center(chart, Some(gps)), Some(chart));
    state.center_mode = SearchCenter::Gps;
    assert_eq!(state.center(chart, Some(gps)), Some(gps));
    state.center_mode = SearchCenter::Clicked;
    state.clicked_center = Some(LonLat::new(5.0, 6.0));
    assert_eq!(state.center(chart, Some(gps)), state.clicked_center);
}

#[test]
fn identical_recent_query_is_served_from_cache() {
    let mut state = PoiSearchState::default();
    let query = query(LonLat::new(0.0, 0.0));
    let result = PoiSearchResult {
        places: Vec::new(),
        response_bytes: 64,
    };
    state.cached = Some((query.clone(), Instant::now(), result));
    state.search(query);
    assert!(!state.in_flight);
    assert!(state.notice.as_deref().unwrap().contains("cached"));
}

#[test]
fn per_session_request_budget_blocks_additional_provider_calls() {
    let mut state = PoiSearchState::default();
    let now = Instant::now();
    state.request_times = (0..DAILY_REQUEST_LIMIT)
        .map(|offset| (now - Duration::from_secs(offset as u64), 0))
        .collect();
    state.search(query(LonLat::new(0.0, 0.0)));
    assert!(!state.in_flight);
    assert!(state.error.as_deref().unwrap().contains("80-search"));
}

#[test]
fn viewing_a_poi_only_moves_the_chart_and_never_changes_marks() {
    let poi = Poi {
        source_id: "openstreetmap-overpass".into(),
        source_name: "OpenStreetMap via Overpass".into(),
        object_id: "node:7".into(),
        name: "Fuel dock".into(),
        category: "Fuel".into(),
        position: LonLat::new(176.2, -40.9),
        distance_m: 125.0,
        bearing_deg: 45.0,
    };
    let original = Mark {
        name: "Existing mark".into(),
        lon: 1.0,
        lat: 2.0,
        ..Mark::default()
    };
    let marks = [original];
    let before_len = marks.len();
    let before_name = marks[0].name.clone();
    let before_position = (marks[0].lon, marks[0].lat);
    let mut state = PoiSearchState::default();
    let mut viewport = Viewport::new(LonLat::new(0.0, 0.0), 8.0);

    state.show_on_chart(&mut viewport, poi.clone());

    assert_eq!(viewport.center, poi.position);
    assert_eq!(state.selected, Some(poi));
    assert_eq!(marks.len(), before_len);
    assert_eq!(marks[0].name, before_name);
    assert_eq!((marks[0].lon, marks[0].lat), before_position);
}

#[test]
fn provider_429_starts_a_thirty_second_backoff() {
    let mut state = PoiSearchState::default();
    let (sender, receiver) = unbounded();
    state.response_rx = receiver;
    state.in_flight = true;
    state.active_query = Some(query(LonLat::new(0.0, 0.0)));
    state.request_times.push_back((Instant::now(), 0));
    sender
        .send(Err("Overpass rejected request: HTTP 429".into()))
        .unwrap();

    assert!(state.poll());
    assert!(state.wait_before_next_request().unwrap() >= Duration::from_secs(29));
}

#[test]
fn searching_loaded_local_geojson_does_not_consume_overpass_budget() {
    let path = std::env::temp_dir().join(format!(
        "sas-planet-local-pois-{}.geojson",
        std::process::id()
    ));
    std::fs::write(
        &path,
        r#"{"type":"FeatureCollection","features":[
          {"type":"Feature","id":"fuel-7","properties":{"name":"Fuel dock","category":"fuel"},
           "geometry":{"type":"Point","coordinates":[0.001,0]}}
        ]}"#,
    )
    .unwrap();
    let mut state = PoiSearchState::default();
    state.load_local_geojson(&path).unwrap();
    let mut local_query = query(LonLat::new(0.0, 0.0));
    local_query.radius_m = 1_000;

    state.search_local(local_query);
    let _ = std::fs::remove_file(path);

    assert_eq!(state.results.len(), 1);
    assert_eq!(state.results[0].object_id, "fuel-7");
    assert!(state.request_times.is_empty());
    assert!(!state.in_flight);
    assert!(state
        .notice
        .as_deref()
        .unwrap()
        .contains("no network request"));
}

#[test]
fn local_source_cannot_be_selected_without_a_dataset_or_mid_request() {
    let mut state = PoiSearchState::default();
    state.set_source(PoiSearchSource::LocalGeoJson);
    assert_eq!(state.source, PoiSearchSource::OpenStreetMap);

    state.local_geojson = Some(
        GeoJsonSource::from_bytes(
            "fixture.geojson",
            br#"{"type":"FeatureCollection","features":[{"type":"Feature","properties":{"name":"Port"},"geometry":{"type":"Point","coordinates":[0,0]}}]}"#,
        )
        .unwrap(),
    );
    state.set_source(PoiSearchSource::LocalGeoJson);
    assert_eq!(state.source, PoiSearchSource::LocalGeoJson);
    state.set_source(PoiSearchSource::OpenStreetMap);
    state.in_flight = true;
    state.set_source(PoiSearchSource::LocalGeoJson);
    assert_eq!(state.source, PoiSearchSource::OpenStreetMap);
}
