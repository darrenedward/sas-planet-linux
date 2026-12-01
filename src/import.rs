use crate::geo::LonLat;
use anyhow::{bail, Context, Result};
use quick_xml::escape::{resolve_xml_entity, unescape};
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct ImportedPlacemark {
    pub name: String,
    pub position: LonLat,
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
}

pub fn from_file(path: &Path) -> Result<Document> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    match path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.to_ascii_lowercase())
        .as_deref()
    {
        Some("kml") => parse_kml(&text),
        Some("gpx") => parse_gpx(&text),
        Some(extension) => {
            bail!("unsupported import format .{extension}; choose a KML or GPX file")
        }
        None => bail!("the import file has no extension; choose a KML or GPX file"),
    }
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

pub fn parse_gpx(text: &str) -> Result<Document> {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(false);
    let mut document = Document::default();
    let mut waypoint: Option<(LonLat, String)> = None;
    let mut waypoint_name = false;
    let mut track_points = Vec::new();
    let mut route_points = Vec::new();

    loop {
        match reader.read_event().context("reading GPX")? {
            Event::Start(start) => match local_name(start.name().as_ref()) {
                b"wpt" => {
                    if let Some(point) = point_attributes(&start, reader.decoder())? {
                        waypoint = Some((point, String::new()));
                    }
                }
                b"trkpt" => {
                    if let Some(point) = point_attributes(&start, reader.decoder())? {
                        track_points.push(point);
                    }
                }
                b"rtept" => {
                    if let Some(point) = point_attributes(&start, reader.decoder())? {
                        route_points.push(point);
                    }
                }
                b"name" if waypoint.is_some() => waypoint_name = true,
                _ => {}
            },
            Event::Empty(start) => match local_name(start.name().as_ref()) {
                b"wpt" => {
                    if let Some(point) = point_attributes(&start, reader.decoder())? {
                        document.placemarks.push(ImportedPlacemark {
                            name: "Waypoint".into(),
                            position: point,
                        });
                    }
                }
                b"trkpt" => {
                    if let Some(point) = point_attributes(&start, reader.decoder())? {
                        track_points.push(point);
                    }
                }
                b"rtept" => {
                    if let Some(point) = point_attributes(&start, reader.decoder())? {
                        route_points.push(point);
                    }
                }
                _ => {}
            },
            Event::Text(text) if waypoint_name => {
                if let Some((_, name)) = &mut waypoint {
                    name.push_str(unescape(text.decode()?.as_ref())?.as_ref());
                }
            }
            Event::GeneralRef(reference) if waypoint_name => {
                if let Some((_, name)) = &mut waypoint {
                    let entity = reference.decode()?;
                    name.push_str(resolve_xml_entity(entity.as_ref()).unwrap_or(""));
                }
            }
            Event::End(end) => match local_name(end.name().as_ref()) {
                b"name" => waypoint_name = false,
                b"wpt" => {
                    if let Some((position, name)) = waypoint.take() {
                        document.placemarks.push(ImportedPlacemark {
                            name: non_empty_name(&name, "Waypoint"),
                            position,
                        });
                    }
                }
                b"trkseg" => push_path(&mut document, &mut track_points, "Track"),
                b"rte" => push_path(&mut document, &mut route_points, "Route"),
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }
    push_path(&mut document, &mut track_points, "Track");
    push_path(&mut document, &mut route_points, "Route");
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
                    .push(ImportedPlacemark { name, position });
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

fn point_attributes(
    start: &BytesStart<'_>,
    decoder: quick_xml::encoding::Decoder,
) -> Result<Option<LonLat>> {
    let mut lon = None;
    let mut lat = None;
    for attribute in start.attributes().with_checks(false) {
        let attribute = attribute?;
        match local_name(attribute.key.as_ref()) {
            b"lat" => {
                lat = Some(
                    attribute
                        .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, decoder)?
                        .parse::<f64>()
                        .context("invalid GPX latitude")?,
                )
            }
            b"lon" => {
                lon = Some(
                    attribute
                        .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, decoder)?
                        .parse::<f64>()
                        .context("invalid GPX longitude")?,
                )
            }
            _ => {}
        }
    }
    Ok(lon.zip(lat).map(|(lon, lat)| LonLat::new(lon, lat)))
}

fn push_path(document: &mut Document, points: &mut Vec<LonLat>, name: &str) {
    if points.len() >= 2 {
        document.paths.push(ImportedPath {
            name: name.into(),
            points: std::mem::take(points),
        });
    } else {
        points.clear();
    }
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
    }

    #[test]
    fn imports_gpx_waypoints_tracks_and_routes() {
        let document = parse_gpx(
            r#"<gpx>
                <wpt lat="-40.9" lon="176.2"><name>Harbour</name></wpt>
                <trk><trkseg><trkpt lat="-40.8" lon="176.1"/><trkpt lat="-40.7" lon="176.0"/></trkseg></trk>
                <rte><rtept lat="-40.6" lon="175.9"/><rtept lat="-40.5" lon="175.8"/></rte>
            </gpx>"#,
        )
        .unwrap();
        assert_eq!(document.placemarks[0].name, "Harbour");
        assert_eq!(document.paths.len(), 2);
        assert_eq!(document.paths[0].name, "Track");
        assert_eq!(document.paths[1].name, "Route");
    }
}
