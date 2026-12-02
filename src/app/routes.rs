use super::{App, Tool};
use crate::config::Mark;
use crate::geo::LonLat;
use crate::map::measurement::{bearing_deg, distance_m};
use crate::navigation_objects::{Route, Waypoint};

pub use super::route_draft::DraftRoute;

const ARRIVAL_RADIUS_M: f64 = 50.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveRoute {
    pub route_index: usize,
    pub waypoint_index: usize,
    pub complete: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProgressEvent {
    Waiting,
    Advanced(usize),
    Completed,
}

impl App {
    pub fn start_route(&mut self) {
        if self.route_draft.is_some() {
            self.notice("Finish or cancel the current Route first");
            return;
        }
        let start_position = self.fresh_gps_position();
        self.forms.route_name.clear();
        self.forms.route_description.clear();
        self.route_draft = Some(DraftRoute::new_route(start_position));
        self.set_tool(Tool::RouteBuild);
        self.notice(if start_position.is_some() {
            "Route creation started at the fresh GPS position; click the chart to add Waypoints"
        } else {
            "Route creation started: click the chart to add Waypoints"
        });
    }

    pub fn start_route_from_mark(&mut self, mark_index: usize) -> bool {
        if self.route_draft.is_some() {
            self.notice("Finish or cancel the current Route first");
            return false;
        }
        let Some(mark) = self.cfg.marks.get(mark_index).cloned() else {
            self.notice("That Mark no longer exists");
            return false;
        };
        let start_position = self.fresh_gps_position();
        self.forms.route_name.clear();
        self.forms.route_description.clear();
        self.route_draft = Some(DraftRoute::new_route_with_mark(start_position, &mark));
        self.set_tool(Tool::RouteBuild);
        self.notice(if start_position.is_some() {
            "Route creation started at the fresh GPS position with the selected Mark; add Waypoints"
        } else {
            "Route creation started with the selected Mark; add Waypoints"
        });
        true
    }

    pub fn edit_route(&mut self, index: usize) -> bool {
        let Some(route) = self.cfg.routes.get(index).cloned() else {
            self.notice("That Route no longer exists");
            return false;
        };
        if self.route_draft.is_some() {
            self.notice("Finish or cancel the current Route first");
            return false;
        }
        if self
            .active_route
            .is_some_and(|active| active.route_index == index)
        {
            self.cancel_active_route();
        }
        self.forms.route_name = route.name.clone();
        self.forms.route_description = route.description.clone();
        self.route_draft = Some(DraftRoute::editing(route, index));
        self.set_tool(Tool::RouteBuild);
        true
    }

    pub fn add_route_waypoint(&mut self, position: LonLat) {
        if let Some(draft) = &mut self.route_draft {
            draft.add_waypoint(position);
        }
    }

    pub fn undo_route_waypoint(&mut self) -> bool {
        self.route_draft
            .as_mut()
            .and_then(|draft| draft.route.waypoints.pop())
            .is_some()
    }

    pub fn remove_draft_waypoint(&mut self, index: usize) -> bool {
        let Some(draft) = &mut self.route_draft else {
            return false;
        };
        if index >= draft.route.waypoints.len() {
            return false;
        }
        draft.route.waypoints.remove(index);
        true
    }

    pub fn move_draft_waypoint(&mut self, index: usize, delta: isize) {
        let Some(draft) = &mut self.route_draft else {
            return;
        };
        let target = index as isize + delta;
        if index < draft.route.waypoints.len()
            && (0..draft.route.waypoints.len() as isize).contains(&target)
        {
            draft.route.waypoints.swap(index, target as usize);
        }
    }

    pub fn update_draft_waypoint(&mut self, index: usize, name: String, lon: f64, lat: f64) {
        if !lon.is_finite()
            || !lat.is_finite()
            || !(-180.0..=180.0).contains(&lon)
            || !(-90.0..=90.0).contains(&lat)
        {
            return;
        }
        let Some(waypoint) = self
            .route_draft
            .as_mut()
            .and_then(|draft| draft.route.waypoints.get_mut(index))
        else {
            return;
        };
        waypoint.name = name;
        waypoint.lon = lon;
        waypoint.lat = lat;
    }

    pub fn begin_draft_route_drag(&mut self, pointer: eframe::egui::Pos2) -> bool {
        let Some(draft) = &mut self.route_draft else {
            return false;
        };
        draft.begin_map_drag(&self.viewport, pointer)
    }

    pub fn drag_draft_route_to(&mut self, pointer: eframe::egui::Pos2) {
        if let Some(draft) = &mut self.route_draft {
            draft.drag_to(&self.viewport, pointer);
        }
    }

    pub fn end_draft_route_drag(&mut self) {
        if let Some(draft) = &mut self.route_draft {
            draft.end_map_drag();
        }
    }

    pub fn add_mark_to_draft(&mut self, mark_index: usize) -> bool {
        let Some(mark) = self.cfg.marks.get(mark_index) else {
            return false;
        };
        let Some(draft) = &mut self.route_draft else {
            return false;
        };
        append_mark_as_waypoint(&mut draft.route, mark);
        true
    }

    pub fn finish_route_draft(&mut self) -> bool {
        let Some(draft) = self.route_draft.take() else {
            return false;
        };
        let outcome = match draft.save_into(
            &mut self.cfg.routes,
            &self.forms.route_name,
            &self.forms.route_description,
        ) {
            Ok(outcome) => outcome,
            Err(super::route_draft::DraftSaveError::Incomplete(draft)) => {
                self.route_draft = Some(draft);
                self.notice("A Route needs at least two Waypoints");
                return false;
            }
            Err(super::route_draft::DraftSaveError::MissingRoute(draft)) => {
                self.route_draft = Some(draft);
                self.notice("That Route no longer exists");
                return false;
            }
        };
        match outcome {
            super::route_draft::DraftSaveOutcome::Created(name) => {
                self.notice(format!("Route \"{name}\" saved"));
            }
            super::route_draft::DraftSaveOutcome::Updated(name) => {
                self.notice(format!("Route \"{name}\" updated"));
            }
        }
        self.forms.route_name.clear();
        self.forms.route_description.clear();
        self.set_tool(Tool::Move);
        true
    }

    pub fn cancel_route_draft(&mut self) {
        self.route_draft = None;
        self.forms.route_name.clear();
        self.forms.route_description.clear();
        if self.tool == Tool::RouteBuild {
            self.set_tool(Tool::Move);
        }
    }

    pub fn copy_mark_to_route(&mut self, mark_index: usize, route_index: usize) -> bool {
        let Some(mark) = self.cfg.marks.get(mark_index).cloned() else {
            return false;
        };
        self.cancel_if_route_active(route_index);
        let Some(route) = self.cfg.routes.get_mut(route_index) else {
            return false;
        };
        append_mark_as_waypoint(route, &mark);
        let route_name = route.name.clone();
        self.notice(format!("Copied Mark to Route \"{route_name}\""));
        self.persist();
        true
    }

    pub fn remove_route_waypoint(&mut self, route_index: usize, waypoint_index: usize) -> bool {
        self.cancel_if_route_active(route_index);
        let Some(route) = self.cfg.routes.get_mut(route_index) else {
            return false;
        };
        if waypoint_index >= route.waypoints.len() {
            return false;
        }
        route.waypoints.remove(waypoint_index);
        true
    }

    pub fn move_route_waypoint(&mut self, route_index: usize, waypoint_index: usize, delta: isize) {
        self.cancel_if_route_active(route_index);
        let Some(route) = self.cfg.routes.get_mut(route_index) else {
            return;
        };
        let target = waypoint_index as isize + delta;
        if waypoint_index >= route.waypoints.len()
            || !(0..route.waypoints.len() as isize).contains(&target)
        {
            return;
        }
        route.waypoints.swap(waypoint_index, target as usize);
    }

    pub fn reverse_route(&mut self, route_index: usize) {
        self.cancel_if_route_active(route_index);
        if let Some(route) = self.cfg.routes.get_mut(route_index) {
            route.waypoints.reverse();
            let name = route.name.clone();
            self.notice(format!("Route \"{name}\" reversed"));
        }
    }

    pub fn delete_route(&mut self, route_index: usize) {
        if route_index >= self.cfg.routes.len() {
            return;
        }
        let route = self.cfg.routes.remove(route_index);
        if let Some(active) = &mut self.active_route {
            if active.route_index == route_index {
                self.active_route = None;
                self.navigation.clear_destination();
            } else if active.route_index > route_index {
                active.route_index -= 1;
            }
        }
        self.notice(format!("Route \"{}\" deleted", route.name));
    }

    pub fn activate_route(&mut self, route_index: usize) -> bool {
        let Some(route) = self.cfg.routes.get(route_index) else {
            self.notice("That Route no longer exists");
            return false;
        };
        if route.waypoints.len() < 2 {
            self.notice("A Route needs at least two Waypoints before navigation");
            return false;
        }
        self.active_route = Some(ActiveRoute {
            route_index,
            waypoint_index: 0,
            complete: false,
        });
        let first = &route.waypoints[0];
        self.navigation
            .set_destination(LonLat::new(first.lon, first.lat));
        self.notice(format!("Navigating Route \"{}\"", route.name));
        true
    }

    pub fn cancel_active_route(&mut self) {
        self.active_route = None;
        self.navigation.clear_destination();
        self.notice("Route navigation cancelled");
    }

    fn cancel_if_route_active(&mut self, route_index: usize) {
        if self
            .active_route
            .is_some_and(|active| active.route_index == route_index)
        {
            self.cancel_active_route();
        }
    }

    pub fn update_route_progress(&mut self) {
        let Some(current) = self.fresh_gps_position() else {
            return;
        };
        let Some(mut progress) = self.active_route else {
            return;
        };
        if progress.complete {
            return;
        }
        let Some(route) = self.cfg.routes.get(progress.route_index) else {
            self.cancel_active_route();
            return;
        };
        if route.waypoints.get(progress.waypoint_index).is_none() {
            self.cancel_active_route();
            return;
        }
        match advance_progress(&mut progress, route, current) {
            ProgressEvent::Waiting => {}
            ProgressEvent::Advanced(index) => {
                self.active_route = Some(progress);
                if let Some(next) = route.waypoints.get(index) {
                    self.navigation
                        .set_destination(LonLat::new(next.lon, next.lat));
                    self.notice(format!("Route waypoint {} reached", index));
                }
            }
            ProgressEvent::Completed => {
                self.active_route = Some(progress);
                self.navigation.clear_destination();
                self.notice(format!("Route \"{}\" complete", route.name));
            }
        }
    }

    pub fn active_route_metrics(&self) -> Option<(String, usize, usize, f64, f64)> {
        let progress = self.active_route?;
        let route = self.cfg.routes.get(progress.route_index)?;
        let waypoint = route.waypoints.get(progress.waypoint_index)?;
        let position = self.fresh_gps_position()?;
        let destination = LonLat::new(waypoint.lon, waypoint.lat);
        Some((
            route.name.clone(),
            progress.waypoint_index,
            route.waypoints.len(),
            distance_m(position, destination),
            bearing_deg(position, destination),
        ))
    }
}

fn advance_progress(progress: &mut ActiveRoute, route: &Route, position: LonLat) -> ProgressEvent {
    let Some(waypoint) = route.waypoints.get(progress.waypoint_index) else {
        return ProgressEvent::Waiting;
    };
    if distance_m(position, LonLat::new(waypoint.lon, waypoint.lat)) > ARRIVAL_RADIUS_M {
        return ProgressEvent::Waiting;
    }
    if progress.waypoint_index + 1 < route.waypoints.len() {
        progress.waypoint_index += 1;
        ProgressEvent::Advanced(progress.waypoint_index)
    } else {
        progress.complete = true;
        ProgressEvent::Completed
    }
}

impl DraftRoute {
    pub fn new_route_with_mark(start_position: Option<LonLat>, mark: &Mark) -> Self {
        let mut draft = Self::new_route(start_position);
        draft.route.waypoints.push(mark_to_waypoint(mark));
        draft
    }
}

fn mark_to_waypoint(mark: &Mark) -> Waypoint {
    Waypoint {
        name: mark.name.clone(),
        description: mark.description.clone(),
        lon: mark.lon,
        lat: mark.lat,
        time: mark.time.clone(),
        symbol: mark.symbol.clone(),
        category: mark.category.clone(),
    }
}

fn append_mark_as_waypoint(route: &mut Route, mark: &Mark) {
    route.waypoints.push(mark_to_waypoint(mark));
}

pub fn route_length_m(route: &Route) -> f64 {
    route
        .waypoints
        .windows(2)
        .map(|pair| {
            distance_m(
                LonLat::new(pair[0].lon, pair[0].lat),
                LonLat::new(pair[1].lon, pair[1].lat),
            )
        })
        .sum()
}

pub fn format_eta(distance_m: f64, speed_kn: Option<f32>) -> Option<String> {
    let speed_mps = speed_kn.filter(|speed| speed.is_finite() && *speed > 0.2)? as f64 * 0.514_444;
    let seconds = (distance_m / speed_mps).round() as u64;
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    Some(if hours > 0 {
        format!("{hours} h {minutes} min")
    } else {
        format!("{minutes} min")
    })
}

#[cfg(test)]
mod tests;
