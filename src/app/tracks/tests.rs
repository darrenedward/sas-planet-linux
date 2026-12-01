use super::*;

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
