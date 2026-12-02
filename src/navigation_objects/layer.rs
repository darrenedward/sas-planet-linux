use super::{Route, Track};
use crate::config::Mark;
use serde::{Deserialize, Serialize};

/// A GPX file imported as one immutable, visibility-toggleable group.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GpxLayer {
    pub name: String,
    pub marks: Vec<Mark>,
    pub routes: Vec<Route>,
    pub tracks: Vec<Track>,
    pub visible: bool,
}

impl Default for GpxLayer {
    fn default() -> Self {
        Self {
            name: String::new(),
            marks: Vec::new(),
            routes: Vec::new(),
            tracks: Vec::new(),
            visible: true,
        }
    }
}

impl GpxLayer {
    pub fn from_document(name: String, document: crate::import::Document) -> Self {
        Self {
            name,
            marks: document
                .placemarks
                .into_iter()
                .map(|mark| Mark {
                    name: mark.name,
                    lon: mark.position.lon,
                    lat: mark.position.lat,
                    description: mark.description,
                    category: mark.category,
                    symbol: mark.symbol,
                    time: mark.time,
                })
                .collect(),
            routes: document.routes,
            tracks: document.tracks,
            visible: true,
        }
    }

    pub fn object_count(&self) -> usize {
        self.marks.len() + self.routes.len() + self.tracks.len()
    }

    pub fn export_gpx(&self) -> anyhow::Result<String> {
        super::gpx::export_gpx(&self.marks, &self.routes, &self.tracks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_conversion_and_export_keep_navigation_objects_grouped() {
        let document = crate::import::parse_gpx(
            r#"<gpx>
                <wpt lat="-40.9" lon="176.2"><name>Harbour</name><sym>Anchor</sym></wpt>
                <rte><name>Approach</name><rtept lat="-40.8" lon="176.1"/></rte>
                <trk><name>Sounding</name><trkseg><trkpt lat="-40.7" lon="176.0"/></trkseg></trk>
            </gpx>"#,
        )
        .unwrap();
        let layer = GpxLayer::from_document("Local pilotage".into(), document);
        let exported = crate::import::parse_gpx(&layer.export_gpx().unwrap()).unwrap();

        assert_eq!(layer.name, "Local pilotage");
        assert_eq!(layer.object_count(), 3);
        assert!(layer.visible);
        assert_eq!(exported.placemarks.len(), 1);
        assert_eq!(exported.placemarks[0].name, "Harbour");
        assert_eq!(exported.routes.len(), 1);
        assert_eq!(exported.routes[0].name, "Approach");
        assert_eq!(exported.tracks.len(), 1);
        assert_eq!(exported.tracks[0].name, "Sounding");
    }
}
