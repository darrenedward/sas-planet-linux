use super::*;

#[test]
fn recording_track_is_protected_but_other_tracks_remain_editable() {
    assert!(!track_geometry_edit_allowed(2, Some(2)));
    assert!(track_geometry_edit_allowed(1, Some(2)));
    assert!(track_geometry_edit_allowed(2, None));
}

#[test]
fn nmea_date_and_time_become_iso8601_utc() {
    assert_eq!(
        gpx_timestamp(Some("021226"), Some("10:30:05")),
        Some("2026-12-02T10:30:05Z".into())
    );
    assert_eq!(gpx_timestamp(Some("310299"), Some("10:30:05")), None);
    assert_eq!(gpx_timestamp(Some("020126"), None), None);
}

#[test]
fn stats_sum_segments_without_bridging_gaps() {
    let track = Track {
        segments: vec![
            vec![
                TrackPoint {
                    lon: 0.0,
                    lat: 0.0,
                    time: Some("2026-12-02T10:00:00Z".into()),
                    ..TrackPoint::default()
                },
                TrackPoint {
                    lon: 1.0,
                    lat: 0.0,
                    time: Some("2026-12-02T10:30:00Z".into()),
                    ..TrackPoint::default()
                },
            ],
            vec![TrackPoint {
                lon: 20.0,
                lat: 0.0,
                time: Some("2026-12-02T11:00:00Z".into()),
                ..TrackPoint::default()
            }],
        ],
        ..Track::default()
    };
    let stats = track_stats(&track);
    assert_eq!(stats.point_count, 3);
    assert!(
        (stats.distance_m - distance_m(LonLat::new(0.0, 0.0), LonLat::new(1.0, 0.0))).abs() < 1.0
    );
    assert_eq!(stats.duration_s, Some(3600));
    assert!(stats.average_speed_kn.is_some());
}

#[test]
fn timestamp_duration_accounts_for_timezone_offsets() {
    let utc = parse_iso8601_seconds("2026-12-02T10:00:00Z").unwrap();
    let offset = parse_iso8601_seconds("2026-12-02T12:00:00+02:00").unwrap();
    assert_eq!(utc, offset);
    assert_eq!(parse_iso8601_seconds("2026-12-02T12:00:00-éabc"), None);
}

#[test]
fn recording_gap_starts_a_new_segment_without_connecting_points() {
    let mut track = Track::default();
    append_track_point(
        &mut track,
        TrackPoint {
            lon: 1.0,
            ..TrackPoint::default()
        },
        false,
    );
    append_track_point(
        &mut track,
        TrackPoint {
            lon: 2.0,
            ..TrackPoint::default()
        },
        true,
    );
    assert_eq!(track.segments.len(), 2);
    assert_eq!(track.segments[0].len(), 1);
    assert_eq!(track.segments[1].len(), 1);
}

#[test]
fn track_to_route_is_explicit_and_preserves_point_order_and_source() {
    let track = Track {
        name: "Passage".into(),
        segments: vec![
            vec![TrackPoint {
                name: "First".into(),
                lon: 1.0,
                lat: 2.0,
                ..TrackPoint::default()
            }],
            vec![TrackPoint {
                name: "Second".into(),
                lon: 3.0,
                lat: 4.0,
                ..TrackPoint::default()
            }],
        ],
        ..Track::default()
    };
    let route = route_from_track(&track).unwrap();
    assert_eq!(route.name, "Passage (Route)");
    assert_eq!(route.waypoints[0].name, "First");
    assert_eq!(route.waypoints[1].name, "Second");
    assert_eq!((route.waypoints[1].lon, route.waypoints[1].lat), (3.0, 4.0));
    assert_eq!(track.segments.len(), 2);
}

#[test]
fn splitting_track_after_a_point_preserves_metadata_and_segment_gaps() {
    let track = Track {
        name: "Passage".into(),
        description: "Recorded route".into(),
        visible: false,
        segments: vec![
            vec![
                TrackPoint {
                    name: "A".into(),
                    lon: 1.0,
                    ..TrackPoint::default()
                },
                TrackPoint {
                    name: "B".into(),
                    lon: 2.0,
                    ..TrackPoint::default()
                },
            ],
            vec![
                TrackPoint {
                    name: "C".into(),
                    lon: 10.0,
                    ..TrackPoint::default()
                },
                TrackPoint {
                    name: "D".into(),
                    lon: 11.0,
                    ..TrackPoint::default()
                },
            ],
        ],
    };

    let (first, second) = split_track_at_point(&track, 1).unwrap();

    assert_eq!(first.name, "Passage");
    assert_eq!(second.name, "Passage (part 2)");
    assert_eq!(first.description, "Recorded route");
    assert!(!first.visible);
    assert_eq!(first.segments[0][0].name, "A");
    assert_eq!(first.segments.len(), 1);
    assert_eq!(second.segments.len(), 2);
    assert_eq!(second.segments[0][0].name, "B");
    assert_eq!(second.segments[1][0].name, "C");
    assert_eq!(second.segments[1][1].name, "D");
    assert_eq!(second.description, "Recorded route");
    assert!(!second.visible);

    let (before_gap, after_gap) = split_track_at_point(&track, 2).unwrap();
    assert_eq!(before_gap.segments, vec![track.segments[0].clone()]);
    assert_eq!(after_gap.segments, vec![track.segments[1].clone()]);
}

#[test]
fn splitting_track_rejects_boundaries_that_would_create_an_empty_track() {
    let track = Track {
        segments: vec![vec![TrackPoint::default(), TrackPoint::default()]],
        ..Track::default()
    };

    assert!(split_track_at_point(&track, 0).is_none());
    assert!(split_track_at_point(&track, 2).is_none());
}

#[test]
fn simplifying_track_preserves_segment_endpoints_and_point_metadata() {
    let original = Track {
        name: "Coastal survey".into(),
        segments: vec![
            vec![
                TrackPoint {
                    name: "Start".into(),
                    lon: 0.0,
                    lat: 0.0,
                    ..TrackPoint::default()
                },
                TrackPoint {
                    name: "Noisy fix".into(),
                    lon: 0.001,
                    lat: 0.000335,
                    elevation_m: Some(8.0),
                    time: Some("2026-12-02T10:01:00Z".into()),
                    speed_kn: Some(4.5),
                    course_deg: Some(90.0),
                    ..TrackPoint::default()
                },
                TrackPoint {
                    name: "Retained fix".into(),
                    lon: 0.0015,
                    lat: 0.0005,
                    elevation_m: Some(12.0),
                    time: Some("2026-12-02T10:02:00Z".into()),
                    ..TrackPoint::default()
                },
                TrackPoint {
                    name: "Finish".into(),
                    lon: 0.002,
                    lat: 0.0,
                    ..TrackPoint::default()
                },
            ],
            vec![
                TrackPoint {
                    name: "After gap".into(),
                    lon: 10.0,
                    ..TrackPoint::default()
                },
                TrackPoint {
                    name: "End".into(),
                    lon: 10.001,
                    ..TrackPoint::default()
                },
            ],
        ],
        ..Track::default()
    };
    let mut simplified = original.clone();

    let removed = simplify_track(&mut simplified, 2.0).unwrap();

    assert_eq!(removed, 1);
    assert_eq!(simplified.name, original.name);
    assert_eq!(simplified.segments.len(), 2);
    assert_eq!(simplified.segments[0].len(), 3);
    assert_eq!(simplified.segments[0][0].name, "Start");
    assert_eq!(simplified.segments[0][1].name, "Retained fix");
    assert_eq!(simplified.segments[0][1].elevation_m, Some(12.0));
    assert_eq!(
        simplified.segments[0][1].time.as_deref(),
        Some("2026-12-02T10:02:00Z")
    );
    assert_eq!(simplified.segments[0][2].name, "Finish");
    assert_eq!(simplified.segments[1], original.segments[1]);
    assert_eq!(original.segments[0].len(), 4);
}

#[test]
fn simplifying_track_rejects_nonpositive_or_nonfinite_tolerance_without_mutation() {
    let mut track = Track {
        segments: vec![vec![
            TrackPoint::default(),
            TrackPoint {
                lon: 0.001,
                ..TrackPoint::default()
            },
            TrackPoint {
                lon: 0.002,
                ..TrackPoint::default()
            },
        ]],
        ..Track::default()
    };
    let original = track.clone();

    assert!(simplify_track(&mut track, 0.0).is_none());
    assert!(simplify_track(&mut track, f64::NAN).is_none());
    assert_eq!(track, original);
}

#[test]
fn live_recording_keeps_only_the_latest_ten_thousand_points() {
    let mut track = Track::default();
    let mut trimmed = false;
    for index in 0..=MAX_RECORDED_TRACK_POINTS {
        trimmed |= append_track_point(
            &mut track,
            TrackPoint {
                lon: index as f64 / 100.0,
                ..TrackPoint::default()
            },
            false,
        );
    }
    let points: Vec<_> = track.segments.iter().flatten().collect();
    assert!(trimmed);
    assert_eq!(points.len(), MAX_RECORDED_TRACK_POINTS);
    assert_eq!(points.first().unwrap().lon, 0.01);
    assert_eq!(points.last().unwrap().lon, 100.0);
}
