use crate::geo::LonLat;
use crate::map::viewport::Viewport;
use crate::navigation_objects::{Route, Waypoint};
use eframe::egui::Pos2;

const WAYPOINT_HIT_RADIUS_PX: f32 = 12.0;
const ROUTE_LEG_HIT_RADIUS_PX: f32 = 9.0;

#[derive(Debug, Clone)]
pub struct DraftRoute {
    pub route: Route,
    pub editing_index: Option<usize>,
    dragging_waypoint: Option<usize>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum DraftSaveOutcome {
    Created(String),
    Updated(String),
}

#[derive(Debug)]
pub enum DraftSaveError {
    Incomplete(DraftRoute),
    MissingRoute(DraftRoute),
}

impl DraftRoute {
    pub fn new_route(start_position: Option<LonLat>) -> Self {
        let mut draft = Self {
            route: Route::default(),
            editing_index: None,
            dragging_waypoint: None,
        };
        if let Some(position) = start_position {
            draft.route.waypoints.push(Waypoint {
                name: "Start (GPS)".into(),
                lon: position.lon,
                lat: position.lat,
                ..Waypoint::default()
            });
        }
        draft
    }

    pub fn editing(route: Route, editing_index: usize) -> Self {
        Self {
            route,
            editing_index: Some(editing_index),
            dragging_waypoint: None,
        }
    }

    pub fn add_waypoint(&mut self, position: LonLat) {
        let index = self.route.waypoints.len() + 1;
        self.route.waypoints.push(Waypoint {
            name: format!("Waypoint {index}"),
            lon: position.lon,
            lat: position.lat,
            ..Waypoint::default()
        });
    }

    pub fn insert_detour_after(&mut self, leg_index: usize, position: LonLat) -> bool {
        if leg_index + 1 >= self.route.waypoints.len() || !valid_position(position) {
            return false;
        }
        let insert_at = leg_index + 1;
        self.route.waypoints.insert(
            insert_at,
            Waypoint {
                name: "Detour Waypoint".into(),
                lon: position.lon,
                lat: position.lat,
                ..Waypoint::default()
            },
        );
        true
    }

    pub fn move_waypoint_to(&mut self, index: usize, position: LonLat) -> bool {
        if !valid_position(position) {
            return false;
        }
        let Some(waypoint) = self.route.waypoints.get_mut(index) else {
            return false;
        };
        waypoint.lon = position.lon;
        waypoint.lat = position.lat;
        true
    }

    pub fn begin_map_drag(&mut self, viewport: &Viewport, pointer: Pos2) -> bool {
        if self.dragging_waypoint.is_some() {
            return false;
        }

        let waypoint_hit = self
            .route
            .waypoints
            .iter()
            .enumerate()
            .map(|(index, waypoint)| {
                let screen = viewport.lonlat_to_screen(LonLat::new(waypoint.lon, waypoint.lat));
                (index, screen.distance(pointer))
            })
            .filter(|(_, distance)| *distance <= WAYPOINT_HIT_RADIUS_PX)
            .min_by(|left, right| left.1.total_cmp(&right.1))
            .map(|(index, _)| index);

        if let Some(index) = waypoint_hit {
            self.dragging_waypoint = Some(index);
            return true;
        }

        let leg_hit = self
            .route
            .waypoints
            .windows(2)
            .enumerate()
            .map(|(index, pair)| {
                let start = viewport.lonlat_to_screen(LonLat::new(pair[0].lon, pair[0].lat));
                let end = viewport.lonlat_to_screen(LonLat::new(pair[1].lon, pair[1].lat));
                (index, distance_to_segment(pointer, start, end))
            })
            .filter(|(_, distance)| *distance <= ROUTE_LEG_HIT_RADIUS_PX)
            .min_by(|left, right| left.1.total_cmp(&right.1))
            .map(|(index, _)| index);

        let Some(leg_index) = leg_hit else {
            return false;
        };
        let position = viewport.screen_to_lonlat(pointer);
        if !self.insert_detour_after(leg_index, position) {
            return false;
        }
        self.dragging_waypoint = Some(leg_index + 1);
        true
    }

    pub fn drag_to(&mut self, viewport: &Viewport, pointer: Pos2) {
        if let Some(index) = self.dragging_waypoint {
            self.move_waypoint_to(index, viewport.screen_to_lonlat(pointer));
        }
    }

    pub fn end_map_drag(&mut self) {
        self.dragging_waypoint = None;
    }

    pub fn finish(mut self, name: &str, description: &str) -> Result<Route, Self> {
        if self.route.waypoints.len() < 2 {
            return Err(self);
        }
        self.route.name = if name.trim().is_empty() {
            "Route".into()
        } else {
            name.trim().into()
        };
        self.route.description = description.trim().into();
        Ok(self.route)
    }

    pub fn save_into(
        self,
        routes: &mut Vec<Route>,
        name: &str,
        description: &str,
    ) -> Result<DraftSaveOutcome, DraftSaveError> {
        let editing_index = self.editing_index;
        if editing_index.is_some_and(|index| index >= routes.len()) {
            return Err(DraftSaveError::MissingRoute(self));
        }
        let route = self
            .finish(name, description)
            .map_err(DraftSaveError::Incomplete)?;
        let route_name = route.name.clone();
        if let Some(index) = editing_index {
            routes[index] = route;
            Ok(DraftSaveOutcome::Updated(route_name))
        } else {
            routes.push(route);
            Ok(DraftSaveOutcome::Created(route_name))
        }
    }
}

fn valid_position(position: LonLat) -> bool {
    position.lon.is_finite()
        && position.lat.is_finite()
        && (-180.0..=180.0).contains(&position.lon)
        && (-90.0..=90.0).contains(&position.lat)
}

fn distance_to_segment(point: Pos2, start: Pos2, end: Pos2) -> f32 {
    let segment = end - start;
    let length_squared = segment.length_sq();
    if length_squared == 0.0 {
        return point.distance(start);
    }
    let projection = ((point - start).dot(segment) / length_squared).clamp(0.0, 1.0);
    point.distance(start + segment * projection)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::LonLat;
    use eframe::egui::vec2;

    #[test]
    fn new_route_seeds_its_first_waypoint_from_the_current_gps_position() {
        let start = LonLat::new(176.2, -40.9);
        let draft = DraftRoute::new_route(Some(start));

        assert_eq!(draft.route.waypoints.len(), 1);
        let waypoint = &draft.route.waypoints[0];
        assert_eq!(waypoint.name, "Start (GPS)");
        assert_eq!((waypoint.lon, waypoint.lat), (start.lon, start.lat));
    }

    #[test]
    fn new_route_without_a_fresh_gps_position_starts_empty_for_manual_planning() {
        let draft = DraftRoute::new_route(None);

        assert!(draft.route.waypoints.is_empty());
    }

    #[test]
    fn new_route_from_mark_keeps_the_mark_and_copies_it_after_the_gps_start() {
        let start = LonLat::new(176.0, -40.0);
        let mark = crate::config::Mark {
            name: "Outer reef".into(),
            lon: 176.2,
            lat: -40.1,
            description: "Shallow at low tide".into(),
            category: "Hazard".into(),
            symbol: "reef".into(),
            time: Some("2026-12-02T10:00:00Z".into()),
        };
        let original = mark.clone();

        let draft = DraftRoute::new_route_with_mark(Some(start), &mark);

        assert_eq!(draft.route.waypoints.len(), 2);
        assert_eq!(
            (draft.route.waypoints[0].lon, draft.route.waypoints[0].lat),
            (start.lon, start.lat)
        );
        assert_eq!(draft.route.waypoints[1].name, "Outer reef");
        assert_eq!(draft.route.waypoints[1].description, "Shallow at low tide");
        assert_eq!(draft.route.waypoints[1].symbol, "reef");
        assert_eq!(draft.route.waypoints[1].category, "Hazard");
        assert_eq!(
            draft.route.waypoints[1].time.as_deref(),
            Some("2026-12-02T10:00:00Z")
        );
        assert_eq!(mark.name, original.name);
        assert_eq!((mark.lon, mark.lat), (original.lon, original.lat));
    }

    #[test]
    fn finishing_a_valid_draft_returns_a_named_route_without_changing_its_waypoints() {
        let mut draft = DraftRoute::new_route(Some(LonLat::new(176.2, -40.9)));
        let destination = LonLat::new(176.3, -40.8);
        draft.add_waypoint(destination);

        let route = draft
            .finish("  Harbor passage  ", "  Avoid the shoal  ")
            .unwrap();

        assert_eq!(route.name, "Harbor passage");
        assert_eq!(route.description, "Avoid the shoal");
        assert_eq!(route.waypoints.len(), 2);
        assert_eq!(
            (route.waypoints[1].lon, route.waypoints[1].lat),
            (destination.lon, destination.lat)
        );
    }

    #[test]
    fn finishing_an_incomplete_draft_returns_it_for_more_waypoints() {
        let draft = DraftRoute::new_route(Some(LonLat::new(176.2, -40.9)));

        let draft = draft.finish("Harbor passage", "").unwrap_err();

        assert_eq!(draft.route.waypoints.len(), 1);
        assert_eq!(draft.route.waypoints[0].name, "Start (GPS)");
    }

    #[test]
    fn saving_a_new_draft_appends_a_route_to_the_persisted_routes() {
        let mut routes = Vec::new();
        let mut draft = DraftRoute::new_route(Some(LonLat::new(176.2, -40.9)));
        draft.add_waypoint(LonLat::new(176.3, -40.8));

        let result = draft.save_into(&mut routes, "Harbor passage", "Shoal to port");

        assert!(matches!(
            result,
            Ok(DraftSaveOutcome::Created(name)) if name == "Harbor passage"
        ));
        assert_eq!(routes.len(), 1);
        assert_eq!(routes[0].name, "Harbor passage");
        assert_eq!(routes[0].description, "Shoal to port");
        assert_eq!(routes[0].waypoints.len(), 2);
    }

    #[test]
    fn saving_an_edited_draft_replaces_only_its_existing_route() {
        let original = Route {
            name: "Old route".into(),
            waypoints: vec![
                Waypoint {
                    lon: 1.0,
                    lat: 2.0,
                    ..Waypoint::default()
                },
                Waypoint {
                    lon: 3.0,
                    lat: 4.0,
                    ..Waypoint::default()
                },
            ],
            ..Route::default()
        };
        let other = Route {
            name: "Other route".into(),
            ..Route::default()
        };
        let mut routes = vec![original.clone(), other.clone()];
        let mut edited = original;
        edited.description = "Updated".into();
        let draft = DraftRoute::editing(edited, 0);

        let result = draft.save_into(&mut routes, "Renamed", "Updated description");

        assert!(matches!(
            result,
            Ok(DraftSaveOutcome::Updated(name)) if name == "Renamed"
        ));
        assert_eq!(routes.len(), 2);
        assert_eq!(routes[0].name, "Renamed");
        assert_eq!(routes[0].description, "Updated description");
        assert_eq!(routes[1], other);
    }

    #[test]
    fn saving_an_incomplete_draft_keeps_it_available_for_completion() {
        let mut routes = Vec::new();
        let draft = DraftRoute::new_route(Some(LonLat::new(176.2, -40.9)));

        let result = draft.save_into(&mut routes, "Harbor passage", "");

        let Err(DraftSaveError::Incomplete(draft)) = result else {
            panic!("an incomplete draft should not be saved");
        };
        assert!(routes.is_empty());
        assert_eq!(draft.route.waypoints.len(), 1);
    }

    #[test]
    fn dragging_a_leg_inserts_a_detour_waypoint_between_its_endpoints() {
        let mut viewport = Viewport::new(LonLat::new(0.0, 0.0), 8.0);
        viewport.screen = vec2(800.0, 600.0);
        let start = LonLat::new(-0.2, 0.0);
        let end = LonLat::new(0.2, 0.0);
        let mut draft = DraftRoute::new_route(None);
        draft.add_waypoint(start);
        draft.add_waypoint(end);

        let leg_midpoint = viewport.lonlat_to_screen(LonLat::new(0.0, 0.0));
        assert!(draft.begin_map_drag(&viewport, leg_midpoint));
        let detour_position = LonLat::new(0.0, 0.12);
        draft.drag_to(&viewport, viewport.lonlat_to_screen(detour_position));
        draft.end_map_drag();

        assert_eq!(draft.route.waypoints.len(), 3);
        assert_eq!(
            (draft.route.waypoints[0].lon, draft.route.waypoints[0].lat),
            (start.lon, start.lat)
        );
        assert_eq!(
            (draft.route.waypoints[2].lon, draft.route.waypoints[2].lat),
            (end.lon, end.lat)
        );
        let detour = &draft.route.waypoints[1];
        assert_eq!(detour.name, "Detour Waypoint");
        assert!((detour.lon - detour_position.lon).abs() < 0.001);
        assert!((detour.lat - detour_position.lat).abs() < 0.001);
    }

    #[test]
    fn dragging_a_waypoint_moves_it_without_changing_route_order() {
        let mut viewport = Viewport::new(LonLat::new(0.0, 0.0), 8.0);
        viewport.screen = vec2(800.0, 600.0);
        let mut draft = DraftRoute::new_route(None);
        draft.add_waypoint(LonLat::new(-0.2, 0.0));
        draft.add_waypoint(LonLat::new(0.0, 0.0));
        draft.add_waypoint(LonLat::new(0.2, 0.0));

        let middle = viewport.lonlat_to_screen(LonLat::new(0.0, 0.0));
        assert!(draft.begin_map_drag(&viewport, middle));
        let moved = LonLat::new(0.0, 0.1);
        draft.drag_to(&viewport, viewport.lonlat_to_screen(moved));
        draft.end_map_drag();

        assert_eq!(draft.route.waypoints.len(), 3);
        assert!((draft.route.waypoints[1].lat - moved.lat).abs() < 0.001);
        assert!((draft.route.waypoints[0].lon + 0.2).abs() < 0.001);
        assert!((draft.route.waypoints[2].lon - 0.2).abs() < 0.001);
    }
}
