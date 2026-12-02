use crate::config::Mark;
use crate::navigation_objects::{Route, Track, TrackPoint, Waypoint};
use anyhow::{bail, Result};
use std::fmt::Write as _;

const GPX_HEADER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<gpx version="1.1" creator="sas-planet-rs" xmlns="http://www.topografix.com/GPX/1/1" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:nav="https://github.com/sasgis/sas.planet.src/xmlns/gpx/1" xsi:schemaLocation="http://www.topografix.com/GPX/1/1 http://www.topografix.com/GPX/1/1/gpx.xsd">
"#;
const NAVOBJ_HEADER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<gpx version="1.1" creator="SAS.Planet RS" xmlns="http://www.topografix.com/GPX/1/1" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:gpxx="http://www.garmin.com/xmlschemas/GpxExtensions/v3" xmlns:opencpn="http://www.opencpn.org" xmlns:nav="https://github.com/sasgis/sas.planet.src/xmlns/gpx/1" xsi:schemaLocation="http://www.topografix.com/GPX/1/1 http://www.topografix.com/GPX/1/1/gpx.xsd">
"#;

pub fn export_gpx(marks: &[Mark], routes: &[Route], tracks: &[Track]) -> Result<String> {
    export_with_header(marks, routes, tracks, GPX_HEADER)
}

/// Export the supported navigation objects in the GPX XML structure OpenCPN
/// uses for `navobj.xml` backups.
pub fn export_navobj_xml(marks: &[Mark], routes: &[Route], tracks: &[Track]) -> Result<String> {
    export_with_header(marks, routes, tracks, NAVOBJ_HEADER)
}

fn export_with_header(
    marks: &[Mark],
    routes: &[Route],
    tracks: &[Track],
    header: &str,
) -> Result<String> {
    let mut output = String::with_capacity(4096);
    output.push_str(header);

    for mark in marks {
        validate_position(mark.lon, mark.lat)?;
        write_point_start(&mut output, "wpt", mark.lon, mark.lat);
        write_text_element(&mut output, "name", &mark.name);
        write_text_element(&mut output, "desc", &mark.description);
        write_optional_text_element(&mut output, "sym", Some(&mark.symbol));
        write_optional_text_element(&mut output, "type", Some(&mark.category));
        write_optional_text_element(&mut output, "time", mark.time.as_deref());
        output.push_str("</wpt>\n");
    }

    for route in routes {
        output.push_str("<rte>\n");
        write_text_element(&mut output, "name", &route.name);
        write_text_element(&mut output, "desc", &route.description);
        for waypoint in &route.waypoints {
            write_waypoint(&mut output, "rtept", waypoint)?;
        }
        output.push_str("</rte>\n");
    }

    for track in tracks {
        output.push_str("<trk>\n");
        write_text_element(&mut output, "name", &track.name);
        write_text_element(&mut output, "desc", &track.description);
        for segment in &track.segments {
            output.push_str("<trkseg>\n");
            for point in segment {
                write_track_point(&mut output, point)?;
            }
            output.push_str("</trkseg>\n");
        }
        output.push_str("</trk>\n");
    }

    output.push_str("</gpx>\n");
    Ok(output)
}

pub fn export_route_gpx(route: &Route) -> Result<String> {
    export_gpx(&[], std::slice::from_ref(route), &[])
}

fn write_waypoint(output: &mut String, element: &str, waypoint: &Waypoint) -> Result<()> {
    validate_position(waypoint.lon, waypoint.lat)?;
    write_point_start(output, element, waypoint.lon, waypoint.lat);
    write_text_element(output, "name", &waypoint.name);
    write_text_element(output, "desc", &waypoint.description);
    write_optional_text_element(output, "sym", Some(&waypoint.symbol));
    write_optional_text_element(output, "type", Some(&waypoint.category));
    write_optional_text_element(output, "time", waypoint.time.as_deref());
    let _ = writeln!(output, "</{element}>");
    Ok(())
}

fn write_track_point(output: &mut String, point: &TrackPoint) -> Result<()> {
    validate_position(point.lon, point.lat)?;
    write_point_start(output, "trkpt", point.lon, point.lat);
    write_text_element(output, "name", &point.name);
    write_text_element(output, "desc", &point.description);
    write_optional_number_element(output, "ele", point.elevation_m);
    write_optional_text_element(output, "time", point.time.as_deref());

    if point.speed_kn.is_some() || point.course_deg.is_some() {
        output.push_str("<extensions>\n");
        write_optional_number_element(output, "nav:speed", point.speed_kn);
        write_optional_number_element(output, "nav:course", point.course_deg);
        output.push_str("</extensions>\n");
    }
    output.push_str("</trkpt>\n");
    Ok(())
}

fn write_point_start(output: &mut String, element: &str, lon: f64, lat: f64) {
    let _ = writeln!(output, "<{element} lat=\"{}\" lon=\"{}\">", lat, lon);
}

fn write_text_element(output: &mut String, element: &str, value: &str) {
    if !value.is_empty() {
        let _ = writeln!(output, "<{element}>{}</{element}>", escape_xml(value));
    }
}

fn write_optional_text_element(output: &mut String, element: &str, value: Option<&str>) {
    if let Some(value) = value.filter(|value| !value.is_empty()) {
        write_text_element(output, element, value);
    }
}

fn write_optional_number_element(output: &mut String, element: &str, value: Option<f64>) {
    if let Some(value) = value.filter(|value| value.is_finite()) {
        let _ = writeln!(output, "<{element}>{value}</{element}>");
    }
}

fn validate_position(lon: f64, lat: f64) -> Result<()> {
    if !lon.is_finite()
        || !lat.is_finite()
        || !(-180.0..=180.0).contains(&lon)
        || !(-90.0..=90.0).contains(&lat)
    {
        bail!("cannot export GPX: coordinates are outside WGS84 longitude/latitude bounds");
    }
    Ok(())
}

fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::parse_gpx;

    #[test]
    fn export_import_round_trip_preserves_object_types_order_and_metadata() {
        let marks = vec![Mark {
            name: "Harbour & Cove".into(),
            lon: 176.2,
            lat: -40.9,
            description: "Sheltered <anchorage>".into(),
            category: "Anchorage".into(),
            symbol: "star".into(),
            time: Some("2026-12-02T10:30:00Z".into()),
        }];
        let routes = vec![Route {
            name: "Morning run".into(),
            description: "Planned route".into(),
            waypoints: vec![
                Waypoint {
                    name: "Start".into(),
                    lon: 176.1,
                    lat: -40.8,
                    time: Some("2026-12-02T10:00:00Z".into()),
                    ..Waypoint::default()
                },
                Waypoint {
                    name: "Finish".into(),
                    lon: 176.3,
                    lat: -40.7,
                    ..Waypoint::default()
                },
            ],
        }];
        let tracks = vec![Track {
            name: "Recorded passage".into(),
            description: "GPS history".into(),
            segments: vec![
                vec![TrackPoint {
                    name: "First fix".into(),
                    lon: 176.0,
                    lat: -40.6,
                    elevation_m: Some(3.5),
                    time: Some("2026-12-02T09:00:00Z".into()),
                    speed_kn: Some(4.2),
                    course_deg: Some(87.0),
                    ..TrackPoint::default()
                }],
                vec![TrackPoint {
                    lon: 176.4,
                    lat: -40.5,
                    ..TrackPoint::default()
                }],
            ],
            visible: true,
        }];

        let serialized = export_gpx(&marks, &routes, &tracks).unwrap();
        let imported = parse_gpx(&serialized).unwrap();

        assert_eq!(imported.placemarks.len(), 1);
        assert_eq!(imported.placemarks[0].name, marks[0].name);
        assert_eq!(imported.placemarks[0].description, marks[0].description);
        assert_eq!(imported.placemarks[0].category, marks[0].category);
        assert_eq!(imported.placemarks[0].symbol, marks[0].symbol);
        assert_eq!(imported.placemarks[0].time, marks[0].time);
        assert_eq!(imported.routes, routes);
        assert_eq!(imported.tracks, tracks);
        assert!(imported.paths.is_empty());
    }

    #[test]
    fn navobj_xml_export_uses_opencpn_gpx_namespaces_and_round_trips_objects() {
        let marks = vec![Mark {
            name: "Harbour".into(),
            lon: 176.2,
            lat: -40.9,
            ..Mark::default()
        }];
        let route = Route {
            name: "Passage".into(),
            waypoints: vec![Waypoint {
                name: "Start".into(),
                lon: 176.1,
                lat: -40.8,
                ..Waypoint::default()
            }],
            ..Route::default()
        };
        let serialized = export_navobj_xml(&marks, std::slice::from_ref(&route), &[]).unwrap();

        assert!(serialized.contains("xmlns:opencpn=\"http://www.opencpn.org\""));
        assert!(
            serialized.contains("xmlns:gpxx=\"http://www.garmin.com/xmlschemas/GpxExtensions/v3\"")
        );
        let imported = parse_gpx(&serialized).unwrap();
        assert_eq!(imported.placemarks.len(), 1);
        assert_eq!(imported.routes, vec![route]);
        assert!(imported.tracks.is_empty());
    }

    #[test]
    fn exporting_one_route_does_not_include_marks_or_tracks() {
        let route = Route {
            name: "Short passage".into(),
            waypoints: vec![
                Waypoint {
                    name: "Start".into(),
                    lon: 1.0,
                    lat: 2.0,
                    ..Waypoint::default()
                },
                Waypoint {
                    name: "End".into(),
                    lon: 3.0,
                    lat: 4.0,
                    ..Waypoint::default()
                },
            ],
            ..Route::default()
        };

        let serialized = export_route_gpx(&route).unwrap();
        let imported = parse_gpx(&serialized).unwrap();

        assert_eq!(imported.routes, vec![route]);
        assert!(imported.placemarks.is_empty());
        assert!(imported.tracks.is_empty());
    }

    #[test]
    fn export_rejects_invalid_coordinates() {
        let invalid = Mark {
            lon: f64::NAN,
            ..Mark::default()
        };
        assert!(export_gpx(&[invalid], &[], &[]).is_err());
    }
}
