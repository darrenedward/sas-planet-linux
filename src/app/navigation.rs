use crate::geo::LonLat;
use crate::map::measurement::{bearing_deg, distance_m};

/// Runtime state for direct-to navigation and anchor watch.
#[derive(Debug, Default)]
pub struct State {
    pub destination: Option<LonLat>,
    pub anchor: Option<AnchorWatch>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnchorWatch {
    pub position: LonLat,
    pub radius_m: f64,
    pub alarmed: bool,
    silenced: bool,
}

impl AnchorWatch {
    pub fn new(position: LonLat, radius_m: f64) -> Self {
        Self {
            position,
            radius_m: valid_radius(radius_m),
            alarmed: false,
            silenced: false,
        }
    }

    /// Update the alarm from a fresh valid GPS position.
    ///
    /// Returning the distance only when the alarm first triggers keeps the UI
    /// from emitting a new notice on every frame.
    pub fn update(&mut self, current: LonLat) -> Option<f64> {
        let distance = distance_m(self.position, current);
        if distance <= self.radius_m {
            self.alarmed = false;
            self.silenced = false;
            return None;
        }
        if self.silenced || self.alarmed {
            return None;
        }
        self.alarmed = true;
        Some(distance)
    }

    pub fn silence(&mut self) {
        self.alarmed = false;
        self.silenced = true;
    }
}

impl State {
    pub fn set_destination(&mut self, position: LonLat) {
        self.destination = Some(position);
    }

    pub fn clear_destination(&mut self) {
        self.destination = None;
    }

    pub fn set_anchor(&mut self, position: LonLat, radius_m: f64) {
        self.anchor = Some(AnchorWatch::new(position, radius_m));
    }

    pub fn clear_anchor(&mut self) {
        self.anchor = None;
    }

    pub fn update_anchor(&mut self, current: LonLat) -> Option<f64> {
        self.anchor
            .as_mut()
            .and_then(|anchor| anchor.update(current))
    }

    pub fn silence_anchor(&mut self) {
        if let Some(anchor) = &mut self.anchor {
            anchor.silence();
        }
    }

    pub fn destination_metrics(&self, current: Option<LonLat>) -> Option<(f64, f64)> {
        self.destination.zip(current).map(|(destination, current)| {
            (
                distance_m(current, destination),
                bearing_deg(current, destination),
            )
        })
    }
}

fn valid_radius(radius_m: f64) -> f64 {
    if radius_m.is_finite() {
        radius_m.clamp(1.0, 100_000.0)
    } else {
        50.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_alarm_triggers_once_and_rearms_inside_radius() {
        let origin = LonLat::new(0.0, 0.0);
        let outside = LonLat::new(0.001, 0.0);
        let mut anchor = AnchorWatch::new(origin, 50.0);

        assert!(anchor.update(outside).is_some());
        assert!(anchor.alarmed);
        assert!(anchor.update(outside).is_none());

        anchor.silence();
        assert!(!anchor.alarmed);
        assert!(anchor.update(outside).is_none());

        assert!(anchor.update(origin).is_none());
        assert!(anchor.update(outside).is_some());
    }

    #[test]
    fn invalid_anchor_radius_uses_a_safe_default() {
        assert_eq!(
            AnchorWatch::new(LonLat::new(0.0, 0.0), f64::NAN).radius_m,
            50.0
        );
        assert_eq!(AnchorWatch::new(LonLat::new(0.0, 0.0), 0.0).radius_m, 1.0);
    }

    #[test]
    fn destination_metrics_report_distance_and_bearing() {
        let mut state = State::default();
        let start = LonLat::new(0.0, 0.0);
        state.set_destination(LonLat::new(1.0, 0.0));

        let (distance, bearing) = state.destination_metrics(Some(start)).unwrap();
        assert!((distance - 111_195.1).abs() < 1.0);
        assert!((bearing - 90.0).abs() < 1e-9);
    }
}
