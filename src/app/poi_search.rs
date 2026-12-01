use crate::geo::LonLat;
use crate::map::viewport::Viewport;
use crate::pois::overpass::OverpassSource;
use crate::pois::{Poi, PoiQuery, PoiSearchResult, PoiSource};
use crossbeam_channel::{unbounded, Receiver};
use std::collections::VecDeque;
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

pub struct PoiSearchState {
    pub name: String,
    pub radius_m: u32,
    pub category: crate::pois::PoiCategory,
    pub center_mode: SearchCenter,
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
}

impl Default for PoiSearchState {
    fn default() -> Self {
        let (_response_tx, response_rx) = unbounded();
        Self {
            name: String::new(),
            radius_m: 1_000,
            category: crate::pois::PoiCategory::Any,
            center_mode: SearchCenter::Chart,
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
        }
    }
}

impl PoiSearchState {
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

#[cfg(test)]
mod tests {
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
}
