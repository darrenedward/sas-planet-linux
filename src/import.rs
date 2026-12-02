use crate::geo::LonLat;
use crate::navigation_objects::{Route, Track};
use anyhow::{bail, Context, Result};
use quick_xml::escape::{resolve_xml_entity, unescape};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::path::Path;

pub mod gpx;
pub use gpx::parse_gpx;

#[derive(Debug, Clone, PartialEq)]
pub struct ImportedPlacemark {
    pub name: String,
    pub position: LonLat,
    pub description: String,
    pub category: String,
    pub symbol: String,
    pub time: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportedPath {
    pub name: String,
    pub points: Vec<LonLat>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportedArea {
    pub name: String,
    pub points: Vec<LonLat>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Document {
    pub placemarks: Vec<ImportedPlacemark>,
    pub paths: Vec<ImportedPath>,
    pub areas: Vec<ImportedArea>,
    pub routes: Vec<Route>,
    pub tracks: Vec<Track>,
}

/// OpenCPN names its GPX navigation backups `navobj.xml` and rotates numbered
/// copies such as `navobj.xml.1`.
pub fn is_opencpn_navobj_path(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    let name = name.to_ascii_lowercase();
    name == "navobj.xml"
        || name
            .strip_prefix("navobj.xml.")
            .is_some_and(|suffix| !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()))
}

pub fn from_file(path: &Path) -> Result<Document> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    if is_opencpn_navobj_path(path) {
        return parse_gpx(&text).context("parsing OpenCPN navigation backup");
    }
    match path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.to_ascii_lowercase())
        .as_deref()
    {
        Some("kml") => parse_kml(&text),
        Some("gpx") => parse_gpx(&text),
        Some(extension) => {
            bail!(
                "unsupported import format .{extension}; choose KML, GPX, or an OpenCPN navobj.xml backup"
            )
        }
        None => bail!(
            "the import file has no extension; choose KML, GPX, or an OpenCPN navobj.xml backup"
        ),
    }
}

pub fn routes_from_file(path: &Path) -> Result<Vec<Route>> {
    if !is_opencpn_navobj_path(path)
        && path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_none_or(|extension| !extension.eq_ignore_ascii_case("gpx"))
    {
        bail!("Route import requires a GPX or OpenCPN navobj.xml file");
    }
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    routes_from_gpx(&text)
}

pub fn routes_from_gpx(text: &str) -> Result<Vec<Route>> {
    Ok(parse_gpx(text)?.routes)
}

pub fn parse_kml(text: &str) -> Result<Document> {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(false);
    let mut document = Document::default();
    let mut placemark: Option<KmlPlacemark> = None;
    let mut text_target = None;
    let mut coordinate_text = None;

    loop {
        match reader.read_event().context("reading KML")? {
            Event::Start(start) => match local_name(start.name().as_ref()) {
                b"Placemark" => placemark = Some(KmlPlacemark::default()),
                b"name" if placemark.is_some() => text_target = Some(TextTarget::Name),
                b"Point" if placemark.is_some() => set_geometry(&mut placemark, Geometry::Point),
                b"LineString" if placemark.is_some() => {
                    set_geometry(&mut placemark, Geometry::Path)
                }
                b"Polygon" if placemark.is_some() => set_geometry(&mut placemark, Geometry::Area),
                b"coordinates" if placemark.is_some() => coordinate_text = Some(String::new()),
                _ => {}
            },
            Event::Empty(start) if local_name(start.name().as_ref()) == b"Placemark" => {}
            Event::Empty(_) => {}
            Event::Text(text) => {
                let value = unescape(text.decode()?.as_ref())?.into_owned();
                if let Some(target) = text_target {
                    if let Some(current) = &mut placemark {
                        if target == TextTarget::Name {
                            current.name.push_str(&value);
                        }
                    }
                }
                if let Some(coordinates) = &mut coordinate_text {
                    coordinates.push_str(&value);
                }
            }
            Event::CData(data) => {
                if let Some(coordinates) = &mut coordinate_text {
                    coordinates.push_str(&String::from_utf8_lossy(data.as_ref()));
                }
            }
            Event::GeneralRef(reference) => {
                let name = reference.decode()?;
                let value = resolve_xml_entity(name.as_ref()).unwrap_or("");
                if let Some(target) = text_target {
                    if let Some(current) = &mut placemark {
                        if target == TextTarget::Name {
                            current.name.push_str(value);
                        }
                    }
                }
                if let Some(coordinates) = &mut coordinate_text {
                    coordinates.push_str(value);
                }
            }
            Event::End(end) => match local_name(end.name().as_ref()) {
                b"name" => text_target = None,
                b"coordinates" => {
                    if let Some(text) = coordinate_text.take() {
                        if let Some(current) = &mut placemark {
                            current.points.extend(parse_coordinates(&text)?);
                        }
                    }
                }
                b"Placemark" => finish_placemark(&mut document, placemark.take()),
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(document)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TextTarget {
    Name,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Geometry {
    Point,
    Path,
    Area,
}

#[derive(Debug, Default)]
struct KmlPlacemark {
    name: String,
    geometry: Option<Geometry>,
    points: Vec<LonLat>,
}

fn set_geometry(placemark: &mut Option<KmlPlacemark>, geometry: Geometry) {
    if let Some(current) = placemark {
        current.geometry = Some(geometry);
    }
}

fn finish_placemark(document: &mut Document, placemark: Option<KmlPlacemark>) {
    let Some(mut placemark) = placemark else {
        return;
    };
    let name = non_empty_name(&placemark.name, "Placemark");
    match placemark.geometry {
        Some(Geometry::Point) => {
            if let Some(position) = placemark.points.first().copied() {
                document
                    .placemarks
                    .push(ImportedPlacemark {
                        name,
                        position,
                        description: String::new(),
                        category: "Other".into(),
                        symbol: "pin".into(),
                        time: None,
                    });
            }
        }
        Some(Geometry::Path) if placemark.points.len() >= 2 => {
            document.paths.push(ImportedPath {
                name,
                points: placemark.points,
            });
        }
        Some(Geometry::Path) => {}
        Some(Geometry::Area) => {
            close_ring(&mut placemark.points);
            if placemark.points.len() >= 3 {
                document.areas.push(ImportedArea {
                    name,
                    points: placemark.points,
                });
            }
        }
        None => {}
    }
}

fn parse_coordinates(text: &str) -> Result<Vec<LonLat>> {
    text.split_whitespace()
        .map(|coordinate| {
            let mut parts = coordinate.split(',');
            let lon = parts
                .next()
                .context("KML coordinate is missing longitude")?
                .parse::<f64>()
                .context("invalid KML longitude")?;
            let lat = parts
                .next()
                .context("KML coordinate is missing latitude")?
                .parse::<f64>()
                .context("invalid KML latitude")?;
            Ok(LonLat::new(lon, lat))
        })
        .collect()
}

fn close_ring(points: &mut Vec<LonLat>) {
    if points.first() == points.last() {
        points.pop();
    }
}

fn non_empty_name(name: &str, fallback: &str) -> String {
    if name.trim().is_empty() {
        fallback.into()
    } else {
        name.trim().into()
    }
}

fn local_name(name: &[u8]) -> &[u8] {
    name.rsplit(|byte| *byte == b':').next().unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_kml_polygons_and_namespaced_points() {
        let document = parse_kml(
            r#"<kml:Document xmlns:kml="http://www.opengis.net/kml/2.2">
                <kml:Placemark><kml:name>Area &amp; Point</kml:name>
                  <kml:Polygon><kml:outerBoundaryIs><kml:LinearRing>
                    <kml:coordinates>1,2,0 3,2,0 3,4,0 1,2,0</kml:coordinates>
                  </kml:LinearRing></kml:outerBoundaryIs></kml:Polygon>
                </kml:Placemark>
                <kml:Placemark><kml:name>Marker</kml:name>
                  <kml:Point><kml:coordinates>5,6,0</kml:coordinates></kml:Point>
                </kml:Placemark>
            </kml:Document>"#,
        )
        .unwrap();
        assert_eq!(document.areas[0].name, "Area & Point");
        assert_eq!(document.areas[0].points.len(), 3);
        assert_eq!(document.placemarks[0].position, LonLat::new(5.0, 6.0));
        assert_eq!(document.placemarks[0].category, "Other");
    }

    #[test]
    fn imports_gpx_waypoints_tracks_and_routes_as_distinct_objects() {
        let document = parse_gpx(
            r#"<gpx>
                <wpt lat="-40.9" lon="176.2"><name>Harbour</name></wpt>
                <trk><trkseg><trkpt lat="-40.8" lon="176.1"/><trkpt lat="-40.7" lon="176.0"/></trkseg></trk>
                <rte><rtept lat="-40.6" lon="175.9"/><rtept lat="-40.5" lon="175.8"/></rte>
            </gpx>"#,
        )
        .unwrap();
        assert_eq!(document.placemarks[0].name, "Harbour");
        assert_eq!(document.routes.len(), 1);
        assert_eq!(document.routes[0].waypoints.len(), 2);
        assert_eq!(document.tracks.len(), 1);
        assert_eq!(document.tracks[0].segments[0].len(), 2);
        assert!(document.paths.is_empty());
    }

    #[test]
    fn route_import_extracts_routes_without_importing_other_gpx_objects() {
        let routes = routes_from_gpx(
            r#"<gpx>
                <wpt lat="1" lon="2"><name>Keep out of Route import</name></wpt>
                <rte><name>Imported passage</name>
                    <rtept lat="3" lon="4"><name>Start</name></rtept>
                    <rtept lat="5" lon="6"><name>Finish</name></rtept>
                </rte>
                <trk><name>Keep out too</name>
                    <trkseg><trkpt lat="7" lon="8"/></trkseg>
                </trk>
            </gpx>"#,
        )
        .unwrap();

        assert_eq!(routes.len(), 1);
        assert_eq!(routes[0].name, "Imported passage");
        assert_eq!(
            routes[0]
                .waypoints
                .iter()
                .map(|waypoint| waypoint.name.as_str())
                .collect::<Vec<_>>(),
            vec!["Start", "Finish"]
        );
    }

    #[test]
    fn recognizes_opencpn_navobj_and_rotated_backup_names() {
        assert!(is_opencpn_navobj_path(Path::new("navobj.xml")));
        assert!(is_opencpn_navobj_path(Path::new("NAVOBJ.XML.1")));
        assert!(!is_opencpn_navobj_path(Path::new("navobj.xml.backup")));
        assert!(!is_opencpn_navobj_path(Path::new("other.xml")));
    }

    #[test]
    fn imports_opencpn_navobj_xml_as_navigation_objects() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory =
            std::env::temp_dir().join(format!("sas-planet-navobj-{}-{unique}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("navobj.xml");
        let xml = r#"
            <gpx version="1.1" creator="OpenCPN"
                 xmlns="http://www.topografix.com/GPX/1/1"
                 xmlns:opencpn="http://www.opencpn.org">
              <wpt lat="-40.9" lon="176.2"><name>Harbour</name><sym>Anchor</sym></wpt>
              <rte><name>Passage</name><rtept lat="-40.8" lon="176.1"><name>Start</name></rtept></rte>
              <trk><name>Log</name><trkseg><trkpt lat="-40.7" lon="176.0"/></trkseg></trk>
            </gpx>
        "#;
        std::fs::write(&path, xml).unwrap();

        let imported = from_file(&path).unwrap();

        assert_eq!(imported.placemarks.len(), 1);
        assert_eq!(imported.placemarks[0].name, "Harbour");
        assert_eq!(imported.routes.len(), 1);
        assert_eq!(imported.routes[0].name, "Passage");
        assert_eq!(imported.tracks.len(), 1);
        assert_eq!(imported.tracks[0].name, "Log");

        let rotated_backup = directory.join("navobj.xml.1");
        std::fs::copy(&path, &rotated_backup).unwrap();
        let routes = routes_from_file(&rotated_backup).unwrap();
        assert_eq!(routes.len(), 1);
        assert_eq!(routes[0].name, "Passage");

        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(rotated_backup);
        let _ = std::fs::remove_dir(directory);
    }

    #[test]
    fn gpx_import_preserves_names_point_order_segments_and_timestamps() {
        let document = parse_gpx(
            r#"<gpx>
                <wpt lat="-40.9" lon="176.2"><name>Beacon</name><desc>South entrance</desc><time>2026-12-02T10:00:00Z</time><sym>star</sym><type>Hazard</type></wpt>
                <rte><name>Outbound &amp; return</name><desc>Planned</desc>
                  <rtept lat="-40.8" lon="176.1"><name>One</name><time>2026-12-02T10:05:00Z</time></rtept>
                  <rtept lat="-40.7" lon="176.0"><name>Two</name></rtept>
                </rte>
                <trk><name>GPS passage</name><trkseg>
                  <trkpt lat="-40.6" lon="175.9"><ele>2.5</ele><time>2026-12-02T10:10:00Z</time><extensions><nav:speed>4.5</nav:speed><nav:course>92</nav:course></extensions></trkpt>
                </trkseg><trkseg><trkpt lat="-40.5" lon="175.8"/></trkseg></trk>
            </gpx>"#,
        )
        .unwrap();

        assert_eq!(document.placemarks[0].description, "South entrance");
        assert_eq!(document.placemarks[0].time.as_deref(), Some("2026-12-02T10:00:00Z"));
        assert_eq!(document.placemarks[0].symbol, "star");
        assert_eq!(document.placemarks[0].category, "Hazard");
        assert_eq!(document.routes[0].name, "Outbound & return");
        assert_eq!(document.routes[0].description, "Planned");
        assert_eq!(document.routes[0].waypoints[0].name, "One");
        assert_eq!(document.routes[0].waypoints[0].lon, 176.1);
        assert_eq!(
            document.routes[0].waypoints[0].time.as_deref(),
            Some("2026-12-02T10:05:00Z")
        );
        assert_eq!(document.tracks[0].name, "GPS passage");
        assert_eq!(document.tracks[0].segments.len(), 2);
        assert_eq!(document.tracks[0].segments[0][0].elevation_m, Some(2.5));
        assert_eq!(document.tracks[0].segments[0][0].speed_kn, Some(4.5));
        assert_eq!(document.tracks[0].segments[0][0].course_deg, Some(92.0));
        assert_eq!(
            document.tracks[0].segments[0][0].time.as_deref(),
            Some("2026-12-02T10:10:00Z")
        );
    }
}
