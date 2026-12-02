use super::App;
use crate::geo::LonLat;
use crate::map::viewport::Viewport;
use crate::pois::geojson::GeoJsonSource;
use crate::pois::overpass::OverpassSource;
use crate::pois::{Poi, PoiQuery, PoiSearchResult, PoiSource};
use crossbeam_channel::{unbounded, Receiver};
use std::collections::VecDeque;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

pub const MIN_REQUEST_INTERVAL: Duration = Duration::from_secs(15);
pub const CACHE_TTL: Duration = Duration::from_secs(15 * 60);
pub const DAILY_REQUEST_LIMIT: usize = 80;
pub const DAILY_RESPONSE_LIMIT_BYTES: usize = 8_960_000;
const USAGE_WINDOW: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SearchCenter {
    #[default]
    Chart,
    Gps,
    Clicked,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PoiSearchSource {
    #[default]
    OpenStreetMap,
    LocalGeoJson,
}

pub struct PoiSearchState {
    pub name: String,
    pub radius_m: u32,
    pub category: crate::pois::PoiCategory,
    pub center_mode: SearchCenter,
    pub source: PoiSearchSource,
    pub local_geojson_path: Option<String>,
    pub clicked_center: Option<LonLat>,
    pub results: Vec<Poi>,
    pub result_center: Option<LonLat>,
    pub selected: Option<Poi>,
    pub in_flight: bool,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub result_timestamp: Option<Instant>,
    response_rx: Receiver<std::result::Result<PoiSearchResult, String>>,
    active_query: Option<PoiQuery>,
    cached: Option<(PoiQuery, Instant, PoiSearchResult)>,
    request_times: VecDeque<(Instant, usize)>,
    response_bytes: usize,
    last_started: Option<Instant>,
    retry_after: Option<Instant>,
    local_geojson: Option<GeoJsonSource>,
}

impl Default for PoiSearchState {
    fn default() -> Self {
        let (_response_tx, response_rx) = unbounded();
        Self {
            name: String::new(),
            radius_m: 1_000,
            category: crate::pois::PoiCategory::Any,
            center_mode: SearchCenter::Chart,
            source: PoiSearchSource::OpenStreetMap,
            local_geojson_path: None,
            clicked_center: None,
            results: Vec::new(),
            result_center: None,
            selected: None,
            in_flight: false,
            error: None,
            notice: None,
            result_timestamp: None,
            response_rx,
            active_query: None,
            cached: None,
            request_times: VecDeque::new(),
            response_bytes: 0,
            last_started: None,
            retry_after: None,
            local_geojson: None,
        }
    }
}

impl PoiSearchState {
    pub fn load_local_geojson(&mut self, path: &Path) -> anyhow::Result<usize> {
        anyhow::ensure!(!self.in_flight, "wait for the current POI search to finish");
        let source = GeoJsonSource::from_file(path)?;
        let count = source.place_count();
        self.local_geojson_path = Some(path.to_string_lossy().into_owned());
        self.local_geojson = Some(source);
        self.source = PoiSearchSource::LocalGeoJson;
        self.results.clear();
        self.selected = None;
        self.result_timestamp = None;
        self.error = None;
        self.notice = Some(format!("Loaded {count} places from local GeoJSON"));
        Ok(count)
    }

    pub fn clear_local_geojson(&mut self) {
        self.local_geojson = None;
        self.local_geojson_path = None;
        if self.source == PoiSearchSource::LocalGeoJson {
            self.source = PoiSearchSource::OpenStreetMap;
        }
        self.results.clear();
        self.result_center = None;
        self.selected = None;
        self.result_timestamp = None;
        self.error = None;
        self.notice = None;
    }

    pub fn has_local_geojson(&self) -> bool {
        self.local_geojson.is_some()
    }

    pub fn set_source(&mut self, source: PoiSearchSource) {
        if !self.in_flight
            && source != self.source
            && (source != PoiSearchSource::LocalGeoJson || self.has_local_geojson())
        {
            self.source = source;
            self.results.clear();
            self.result_center = None;
            self.selected = None;
            self.result_timestamp = None;
            self.error = None;
            self.notice = None;
        }
    }

    pub fn local_dataset_name(&self) -> Option<&str> {
        self.local_geojson.as_ref().map(GeoJsonSource::dataset_name)
    }

    pub fn local_attribution(&self) -> Option<&str> {
        self.local_geojson
            .as_ref()
            .map(GeoJsonSource::attribution_text)
    }

    pub fn local_place_count(&self) -> usize {
        self.local_geojson
            .as_ref()
            .map_or(0, GeoJsonSource::place_count)
    }

    pub fn center(&self, chart_center: LonLat, gps: Option<LonLat>) -> Option<LonLat> {
        match self.center_mode {
            SearchCenter::Chart => Some(chart_center),
            SearchCenter::Gps => gps,
            SearchCenter::Clicked => self.clicked_center,
        }
    }

    pub fn show_on_chart(&mut self, viewport: &mut Viewport, poi: Poi) {
        viewport.set_center(poi.position);
        self.selected = Some(poi);
    }

    pub fn search(&mut self, query: PoiQuery) {
        self.error = None;
        self.notice = None;
        if let Err(error) = query.validate() {
            self.error = Some(error.to_string());
            return;
        }
        if self.in_flight {
            self.notice = Some("A POI search is already running".into());
            return;
        }
        let now = Instant::now();
        self.prune_usage(now);
        if let Some((cached_query, saved_at, result)) = &self.cached {
            if *cached_query == query && saved_at.elapsed() < CACHE_TTL {
                self.results = result.places.clone();
                self.result_center = Some(query.center);
                self.selected = None;
                self.result_timestamp = Some(*saved_at);
                self.notice = Some("Showing a recent cached result; no request was sent".into());
                return;
            }
        }
        if self.request_times.len() >= DAILY_REQUEST_LIMIT {
            self.error =
                Some("This session has reached its 80-search/24-hour Overpass allowance".into());
            return;
        }
        if self.response_bytes >= DAILY_RESPONSE_LIMIT_BYTES {
            self.error = Some(
                "This session has reached its 8.96 MB/24-hour Overpass response allowance".into(),
            );
            return;
        }
        if let Some(remaining) = self.wait_before_next_request() {
            self.error = Some(format!(
                "Please wait {} seconds before another Overpass request",
                remaining.as_secs().max(1)
            ));
            return;
        }

        let (sender, receiver) = unbounded();
        self.response_rx = receiver;
        self.active_query = Some(query.clone());
        self.in_flight = true;
        self.results.clear();
        self.selected = None;
        self.result_center = Some(query.center);
        self.result_timestamp = None;
        self.last_started = Some(now);
        self.request_times.push_back((now, 0));
        let spawn_result = thread::Builder::new()
            .name("poi-overpass-search".into())
            .spawn(move || {
                let result = OverpassSource
                    .search(&query)
                    .map_err(|error| format!("{error:#}"));
                let _ = sender.send(result);
            });
        if let Err(error) = spawn_result {
            self.in_flight = false;
            self.active_query = None;
            self.request_times.pop_back();
            self.last_started = self.request_times.back().map(|(started, _)| *started);
            self.error = Some(format!("Could not start POI search: {error}"));
        }
    }

    pub fn search_local(&mut self, query: PoiQuery) {
        self.error = None;
        self.notice = None;
        if let Err(error) = query.validate() {
            self.error = Some(error.to_string());
            return;
        }
        if self.in_flight {
            self.notice = Some("Wait for the current network search to finish".into());
            return;
        }
        let Some(source) = self.local_geojson.as_ref() else {
            self.error = Some("Load a local GeoJSON places file first".into());
            return;
        };
        match source.search(&query) {
            Ok(result) => {
                self.results = result.places;
                self.result_center = Some(query.center);
                self.selected = None;
                self.result_timestamp = Some(Instant::now());
                self.notice = Some(format!(
                    "Searched local GeoJSON; no network request sent · {} places in dataset",
                    source.place_count()
                ));
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    pub fn poll(&mut self) -> bool {
        if !self.in_flight {
            return false;
        }
        match self.response_rx.try_recv() {
            Ok(Ok(result)) => {
                let query = self.active_query.take();
                self.response_bytes = self.response_bytes.saturating_add(result.response_bytes);
                if let Some((_, bytes)) = self.request_times.back_mut() {
                    *bytes = result.response_bytes;
                }
                self.results = result.places.clone();
                self.cached = query.map(|query| (query, Instant::now(), result));
                self.result_timestamp = Some(Instant::now());
                self.in_flight = false;
                self.error = None;
                true
            }
            Ok(Err(error)) => {
                self.in_flight = false;
                self.active_query = None;
                if error.contains("429") || error.contains("406") {
                    self.retry_after = Some(Instant::now() + Duration::from_secs(30));
                }
                self.error = Some(error);
                true
            }
            Err(crossbeam_channel::TryRecvError::Empty) => false,
            Err(crossbeam_channel::TryRecvError::Disconnected) => {
                self.in_flight = false;
                self.active_query = None;
                self.error = Some("POI search stopped before returning results".into());
                true
            }
        }
    }

    pub fn wait_before_next_request(&self) -> Option<Duration> {
        let interval_deadline = self
            .last_started
            .map(|started| started + MIN_REQUEST_INTERVAL);
        let deadline = match (interval_deadline, self.retry_after) {
            (Some(interval), Some(retry)) => Some(interval.max(retry)),
            (Some(interval), None) => Some(interval),
            (None, retry) => retry,
        }?;
        deadline.checked_duration_since(Instant::now())
    }

    fn prune_usage(&mut self, now: Instant) {
        while self
            .request_times
            .front()
            .is_some_and(|(started, _)| now.duration_since(*started) >= USAGE_WINDOW)
        {
            if let Some((_, bytes)) = self.request_times.pop_front() {
                self.response_bytes = self.response_bytes.saturating_sub(bytes);
            }
        }
        if self.retry_after.is_some_and(|deadline| deadline <= now) {
            self.retry_after = None;
        }
    }
}

impl App {
    pub fn load_local_poi_geojson(&mut self, path: &str) -> bool {
        let path = crate::config::expand_tilde(path);
        match self.poi_search.load_local_geojson(&path) {
            Ok(count) => {
                let saved_path = path.to_string_lossy().into_owned();
                self.cfg.general.poi_geojson_path = Some(saved_path.clone());
                self.forms.poi_geojson_path = saved_path;
                self.notice(format!("Loaded {count} local chart places"));
                self.persist();
                true
            }
            Err(error) => {
                self.notice(format!("Could not load local POI GeoJSON: {error:#}"));
                false
            }
        }
    }

    pub fn clear_local_poi_geojson(&mut self) {
        self.poi_search.clear_local_geojson();
        self.cfg.general.poi_geojson_path = None;
        self.forms.poi_geojson_path.clear();
        self.persist();
        self.notice("Cleared the local POI dataset");
    }
}

#[cfg(test)]
mod tests;
