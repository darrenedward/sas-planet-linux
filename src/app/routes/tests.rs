use super::*;

fn route(points: &[(f64, f64)]) -> Route {
    Route {
        name: "Test".into(),
        waypoints: points
            .iter()
            .map(|(lon, lat)| Waypoint {
                lon: *lon,
                lat: *lat,
                ..Waypoint::default()
            })
            .collect(),
        ..Route::default()
    }
}

#[test]
fn route_length_sums_ordered_legs() {
    let route = route(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)]);
    let one_leg = distance_m(LonLat::new(0.0, 0.0), LonLat::new(1.0, 0.0));
    assert!((route_length_m(&route) - 2.0 * one_leg).abs() < 1.0);
}

#[test]
fn route_progress_advances_once_per_reached_waypoint_and_completes() {
    let route = route(&[(0.0, 0.0), (1.0, 0.0)]);
    let mut progress = ActiveRoute {
        route_index: 0,
        waypoint_index: 0,
        complete: false,
    };
    assert_eq!(
        advance_progress(&mut progress, &route, LonLat::new(0.001, 0.0)),
        ProgressEvent::Waiting
    );
    assert_eq!(
        advance_progress(&mut progress, &route, LonLat::new(0.0, 0.0)),
        ProgressEvent::Advanced(1)
    );
    assert_eq!(
        advance_progress(&mut progress, &route, LonLat::new(1.0, 0.0)),
        ProgressEvent::Completed
    );
    assert!(progress.complete);
}

#[test]
fn eta_is_unavailable_without_meaningful_speed() {
    assert_eq!(format_eta(1000.0, None), None);
    assert_eq!(format_eta(1000.0, Some(0.0)), None);
    assert!(format_eta(1000.0, Some(5.0)).is_some());
}

#[test]
fn copying_mark_to_waypoint_preserves_but_does_not_consume_mark_data() {
    let mark = Mark {
        name: "Reef".into(),
        lon: 176.0,
        lat: -40.0,
        description: "Shallow".into(),
        category: "Hazard".into(),
        symbol: "cross".into(),
        time: Some("2026-12-02T10:00:00Z".into()),
    };
    let mut route = Route::default();
    append_mark_as_waypoint(&mut route, &mark);

    assert_eq!(route.waypoints.len(), 1);
    assert_eq!(route.waypoints[0].name, mark.name);
    assert_eq!(route.waypoints[0].description, mark.description);
    assert_eq!(
        (route.waypoints[0].lon, route.waypoints[0].lat),
        (mark.lon, mark.lat)
    );
    assert_eq!(route.waypoints[0].category, mark.category);
    assert_eq!(route.waypoints[0].symbol, mark.symbol);
    assert_eq!(route.waypoints[0].time, mark.time);
    assert_eq!(mark.name, "Reef");
}
