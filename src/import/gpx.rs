use super::{Document, ImportedPlacemark};
use crate::geo::LonLat;
use crate::navigation_objects::{Route, Track, TrackPoint, Waypoint};
use anyhow::{bail, Context, Result};
use quick_xml::escape::{resolve_xml_entity, unescape};
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

#[derive(Debug, Clone, Copy)]
enum TextTarget {
    Name,
    Description,
    Time,
    Elevation,
    Speed,
    Course,
    Symbol,
    Category,
}

struct GpxState {
    mark: Option<ImportedPlacemark>,
    route: Option<Route>,
    route_point: Option<Waypoint>,
    track: Option<Track>,
    track_point: Option<TrackPoint>,
    text_target: Option<TextTarget>,
    text: String,
}

impl GpxState {
    fn new() -> Self {
        Self {
            mark: None,
            route: None,
            route_point: None,
            track: None,
            track_point: None,
            text_target: None,
            text: String::new(),
        }
    }

    fn begin_text(&mut self, target: TextTarget) {
        self.text_target = Some(target);
        self.text.clear();
    }

    fn append_text(&mut self, value: &str) {
        if self.text_target.is_some() {
            self.text.push_str(value);
        }
    }

    fn finish_text(&mut self) -> Result<()> {
        let Some(target) = self.text_target.take() else {
            return Ok(());
        };
        let value = self.text.trim().to_owned();

        match target {
            TextTarget::Name => {
                if let Some(mark) = &mut self.mark {
                    mark.name = value;
                } else if let Some(point) = &mut self.route_point {
                    point.name = value;
                } else if let Some(point) = &mut self.track_point {
                    point.name = value;
                } else if let Some(route) = &mut self.route {
                    route.name = value;
                } else if let Some(track) = &mut self.track {
                    track.name = value;
                }
            }
            TextTarget::Description => {
                if let Some(mark) = &mut self.mark {
                    mark.description = value;
                } else if let Some(point) = &mut self.route_point {
                    point.description = value;
                } else if let Some(point) = &mut self.track_point {
                    point.description = value;
                } else if let Some(route) = &mut self.route {
                    route.description = value;
                } else if let Some(track) = &mut self.track {
                    track.description = value;
                }
            }
            TextTarget::Time => {
                let value = non_empty(value);
                if let Some(mark) = &mut self.mark {
                    mark.time = value;
                } else if let Some(point) = &mut self.route_point {
                    point.time = value;
                } else if let Some(point) = &mut self.track_point {
                    point.time = value;
                }
            }
            TextTarget::Elevation => {
                if let Some(point) = &mut self.track_point {
                    point.elevation_m = parse_optional_number(&value, "GPX elevation")?;
                }
            }
            TextTarget::Speed => {
                if let Some(point) = &mut self.track_point {
                    point.speed_kn = parse_optional_number(&value, "GPX speed")?;
                }
            }
            TextTarget::Course => {
                if let Some(point) = &mut self.track_point {
                    point.course_deg = parse_optional_number(&value, "GPX course")?;
                }
            }
            TextTarget::Symbol => {
                if let Some(mark) = &mut self.mark {
                    mark.symbol = value;
                } else if let Some(point) = &mut self.route_point {
                    point.symbol = value;
                }
            }
            TextTarget::Category => {
                if let Some(mark) = &mut self.mark {
                    mark.category = value;
                } else if let Some(point) = &mut self.route_point {
                    point.category = value;
                }
            }
        }
        Ok(())
    }
}

pub fn parse_gpx(text: &str) -> Result<Document> {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(false);
    let mut document = Document::default();
    let mut state = GpxState::new();

    loop {
        match reader.read_event().context("reading GPX")? {
            Event::Start(start) => match local_name(start.name().as_ref()) {
                b"wpt" => {
                    if let Some(position) = point_attributes(&start, reader.decoder())? {
                        state.mark = Some(ImportedPlacemark {
                            name: String::new(),
                            position,
                            description: String::new(),
                            category: "Other".into(),
                            symbol: "pin".into(),
                            time: None,
                        });
                    }
                }
                b"rte" => state.route = Some(Route::default()),
                b"rtept" => {
                    if let Some(position) = point_attributes(&start, reader.decoder())? {
                        state.route_point = Some(Waypoint {
                            lon: position.lon,
                            lat: position.lat,
                            ..Waypoint::default()
                        });
                    }
                }
                b"trk" => state.track = Some(Track::default()),
                b"trkseg" => {
                    if let Some(track) = &mut state.track {
                        track.segments.push(Vec::new());
                    }
                }
                b"trkpt" => {
                    if let Some(position) = point_attributes(&start, reader.decoder())? {
                        state.track_point = Some(TrackPoint {
                            lon: position.lon,
                            lat: position.lat,
                            ..TrackPoint::default()
                        });
                        ensure_track_segment(&mut state.track);
                    }
                }
                tag => {
                    if let Some(target) = text_target(tag, &state) {
                        state.begin_text(target);
                    }
                }
            },
            Event::Empty(start) => match local_name(start.name().as_ref()) {
                b"wpt" => {
                    if let Some(position) = point_attributes(&start, reader.decoder())? {
                        document.placemarks.push(unnamed_mark(position));
                    }
                }
                b"rte" => document.routes.push(Route::default()),
                b"rtept" => {
                    if let (Some(route), Some(position)) = (
                        state.route.as_mut(),
                        point_attributes(&start, reader.decoder())?,
                    ) {
                        route.waypoints.push(Waypoint {
                            lon: position.lon,
                            lat: position.lat,
                            ..Waypoint::default()
                        });
                    }
                }
                b"trk" => document.tracks.push(Track::default()),
                b"trkseg" => {
                    if let Some(track) = &mut state.track {
                        track.segments.push(Vec::new());
                    }
                }
                b"trkpt" => {
                    if let (Some(track), Some(position)) = (
                        state.track.as_mut(),
                        point_attributes(&start, reader.decoder())?,
                    ) {
                        ensure_segment(track);
                        track.segments.last_mut().unwrap().push(TrackPoint {
                            lon: position.lon,
                            lat: position.lat,
                            ..TrackPoint::default()
                        });
                    }
                }
                _ => {}
            },
            Event::Text(text) => {
                state.append_text(unescape(text.decode()?.as_ref())?.as_ref());
            }
            Event::CData(data) => {
                state.append_text(&String::from_utf8_lossy(data.as_ref()));
            }
            Event::GeneralRef(reference) => {
                let name = reference.decode()?;
                state.append_text(resolve_xml_entity(name.as_ref()).unwrap_or(""));
            }
            Event::End(end) => match local_name(end.name().as_ref()) {
                b"name" | b"desc" | b"time" | b"ele" | b"speed" | b"course" | b"sym" | b"type" => {
                    state.finish_text()?;
                }
                b"wpt" => {
                    if let Some(mark) = state.mark.take() {
                        document.placemarks.push(mark);
                    }
                }
                b"rtept" => {
                    if let (Some(route), Some(point)) =
                        (state.route.as_mut(), state.route_point.take())
                    {
                        route.waypoints.push(point);
                    }
                }
                b"rte" => {
                    if let Some(route) = state.route.take() {
                        document.routes.push(route);
                    }
                }
                b"trkpt" => {
                    if let (Some(track), Some(point)) =
                        (state.track.as_mut(), state.track_point.take())
                    {
                        ensure_segment(track);
                        track.segments.last_mut().unwrap().push(point);
                    }
                }
                b"trk" => {
                    if let Some(track) = state.track.take() {
                        document.tracks.push(track);
                    }
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(document)
}

fn text_target(tag: &[u8], state: &GpxState) -> Option<TextTarget> {
    match tag {
        b"name" => Some(TextTarget::Name),
        b"desc" => Some(TextTarget::Description),
        b"time"
            if state.mark.is_some()
                || state.route_point.is_some()
                || state.track_point.is_some() =>
        {
            Some(TextTarget::Time)
        }
        b"ele" if state.track_point.is_some() => Some(TextTarget::Elevation),
        b"speed" if state.track_point.is_some() => Some(TextTarget::Speed),
        b"course" if state.track_point.is_some() => Some(TextTarget::Course),
        b"sym" if state.mark.is_some() || state.route_point.is_some() => Some(TextTarget::Symbol),
        b"type" if state.mark.is_some() || state.route_point.is_some() => {
            Some(TextTarget::Category)
        }
        _ => None,
    }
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
    let Some((lon, lat)) = lon.zip(lat) else {
        return Ok(None);
    };
    if !lon.is_finite()
        || !lat.is_finite()
        || !(-180.0..=180.0).contains(&lon)
        || !(-90.0..=90.0).contains(&lat)
    {
        bail!("GPX coordinates are outside WGS84 longitude/latitude bounds");
    }
    Ok(Some(LonLat::new(lon, lat)))
}

fn ensure_track_segment(track: &mut Option<Track>) {
    if let Some(track) = track {
        ensure_segment(track);
    }
}

fn ensure_segment(track: &mut Track) {
    if track.segments.is_empty() {
        track.segments.push(Vec::new());
    }
}

fn parse_optional_number(value: &str, label: &str) -> Result<Option<f64>> {
    if value.is_empty() {
        Ok(None)
    } else {
        value
            .parse::<f64>()
            .with_context(|| format!("invalid {label}"))
            .map(Some)
    }
}

fn non_empty(value: String) -> Option<String> {
    (!value.is_empty()).then_some(value)
}

fn unnamed_mark(position: LonLat) -> ImportedPlacemark {
    ImportedPlacemark {
        name: "Waypoint".into(),
        position,
        description: String::new(),
        category: "Other".into(),
        symbol: "pin".into(),
        time: None,
    }
}

fn local_name(name: &[u8]) -> &[u8] {
    name.rsplit(|byte| *byte == b':').next().unwrap_or(name)
}
