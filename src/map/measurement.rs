use super::viewport::Viewport;
use crate::geo::LonLat;
use eframe::egui::{self, Color32, Pos2, Shape, Stroke};

const EARTH_RADIUS_M: f64 = 6_371_008.8;

/// The map measurement currently being created.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Distance,
    Circle,
}

/// A completed or previewed measurement between two geographic points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Result {
    pub start: LonLat,
    pub end: LonLat,
    pub distance_m: f64,
    pub bearing_deg: f64,
}

/// State shared by the map input handler and the measurement overlay.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    pub mode: Option<Mode>,
    pub anchor: Option<LonLat>,
    pub cursor: Option<LonLat>,
    pub result: Option<Result>,
}

impl State {
    pub fn activate(&mut self, mode: Mode) {
        self.mode = Some(mode);
        self.anchor = None;
        self.cursor = None;
        self.result = None;
    }

    pub fn deactivate(&mut self) {
        *self = Self::default();
    }

    pub fn record(&mut self, point: LonLat) {
        if self.mode.is_none() {
            return;
        }
        if let Some(start) = self.anchor.take() {
            self.result = Some(measure(start, point));
            self.cursor = None;
        } else {
            self.anchor = Some(point);
            self.cursor = Some(point);
            self.result = None;
        }
    }

    pub fn update_cursor(&mut self, point: Option<LonLat>) {
        if self.anchor.is_some() {
            self.cursor = point;
        }
    }

    pub fn preview(&self) -> Option<Result> {
        self.result.or_else(|| {
            self.anchor
                .zip(self.cursor)
                .map(|(start, end)| measure(start, end))
        })
    }
}

/// Great-circle distance in metres between two WGS84 coordinates.
pub fn distance_m(a: LonLat, b: LonLat) -> f64 {
    let lat1 = a.lat.to_radians();
    let lat2 = b.lat.to_radians();
    let dlat = (b.lat - a.lat).to_radians();
    let dlon = (b.lon - a.lon).to_radians();
    let h = (dlat / 2.0).sin().powi(2) + lat1.cos() * lat2.cos() * (dlon / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_M * h.sqrt().atan2((1.0 - h).max(0.0).sqrt())
}

/// Initial great-circle bearing from `a` to `b`, clockwise from true north.
pub fn bearing_deg(a: LonLat, b: LonLat) -> f64 {
    let lat1 = a.lat.to_radians();
    let lat2 = b.lat.to_radians();
    let dlon = (b.lon - a.lon).to_radians();
    let y = dlon.sin() * lat2.cos();
    let x = lat1.cos() * lat2.sin() - lat1.sin() * lat2.cos() * dlon.cos();
    (y.atan2(x).to_degrees() + 360.0) % 360.0
}

/// Destination point after travelling a great-circle distance on a bearing.
pub fn destination(start: LonLat, distance: f64, bearing: f64) -> LonLat {
    let angular = distance / EARTH_RADIUS_M;
    let lat1 = start.lat.to_radians();
    let lon1 = start.lon.to_radians();
    let bearing = bearing.to_radians();
    let lat = (lat1.sin() * angular.cos() + lat1.cos() * angular.sin() * bearing.cos()).asin();
    let lon = lon1
        + (bearing.sin() * angular.sin() * lat1.cos())
            .atan2(angular.cos() - lat1.sin() * lat.sin());
    let lon = (lon.to_degrees() + 540.0) % 360.0 - 180.0;
    LonLat::new(lon, lat.to_degrees())
}

/// Points around a circle, useful for painting a radius on a Web Mercator map.
pub fn circle_points(center: LonLat, radius_m: f64, segments: usize) -> Vec<LonLat> {
    let count = segments.max(8);
    (0..=count)
        .map(|i| destination(center, radius_m, i as f64 * 360.0 / count as f64))
        .collect()
}

/// Paint the active measurement above the map content.
pub fn paint(ui: &egui::Ui, vp: &Viewport, origin: Pos2, state: &State) {
    let Some(result) = state.preview() else {
        return;
    };
    let offset = origin.to_vec2();
    let start = vp.lonlat_to_screen(result.start) + offset;
    let end = vp.lonlat_to_screen(result.end) + offset;
    let stroke = Stroke::new(2.0, Color32::from_rgb(255, 160, 30));
    let painter = ui.painter();
    painter.line_segment([start, end], stroke);
    painter.circle_filled(start, 5.0, Color32::from_rgb(255, 210, 40));
    painter.circle_filled(end, 5.0, Color32::from_rgb(255, 210, 40));
    if state.mode == Some(Mode::Circle) {
        let points: Vec<Pos2> = circle_points(result.start, result.distance_m, 64)
            .into_iter()
            .map(|p| vp.lonlat_to_screen(p) + offset)
            .collect();
        painter.add(Shape::line(points, stroke));
    }
}

fn measure(start: LonLat, end: LonLat) -> Result {
    Result {
        start,
        end,
        distance_m: distance_m(start, end),
        bearing_deg: bearing_deg(start, end),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_degree_at_equator_is_about_one_hundred_eleven_kilometres() {
        let metres = distance_m(LonLat::new(0.0, 0.0), LonLat::new(1.0, 0.0));
        assert!((metres - 111_195.1).abs() < 1.0, "{metres}");
    }

    #[test]
    fn bearing_is_clockwise_from_north() {
        assert!((bearing_deg(LonLat::new(0.0, 0.0), LonLat::new(1.0, 0.0)) - 90.0).abs() < 1e-9);
        assert!((bearing_deg(LonLat::new(0.0, 0.0), LonLat::new(0.0, 1.0)) - 0.0).abs() < 1e-9);
    }

    #[test]
    fn destination_round_trips_a_radius() {
        let start = LonLat::new(176.22, -40.91);
        let end = destination(start, 10_000.0, 135.0);
        assert!((distance_m(start, end) - 10_000.0).abs() < 0.01);
    }

    #[test]
    fn state_requires_two_points_and_keeps_completed_result() {
        let mut state = State::default();
        let start = LonLat::new(176.0, -41.0);
        let end = LonLat::new(176.1, -41.0);
        state.activate(Mode::Distance);
        state.record(start);
        assert_eq!(state.preview().unwrap().start, start);
        state.record(end);
        assert!(state.anchor.is_none());
        assert_eq!(state.preview().unwrap().end, end);
    }

    #[test]
    fn circle_is_closed() {
        let points = circle_points(LonLat::new(0.0, 0.0), 1_000.0, 16);
        assert_eq!(points.first(), points.last());
        assert_eq!(points.len(), 17);
    }
}
