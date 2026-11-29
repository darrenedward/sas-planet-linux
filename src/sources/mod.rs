pub mod downloader;
pub mod navionics;
pub mod url;
pub mod zmp;

use navionics::NavionicsOptions;

/// How a source turns a tile address into a request.
#[derive(Debug, Clone)]
pub enum SourceKind {
    /// URL with `{z}` `{x}` `{y}` (0-based, XYZ) and optional `{q}` quadkey.
    Template { url: String },
    Navionics { options: NavionicsOptions },
}

#[derive(Debug, Clone)]
pub struct SourceDef {
    pub id: String,
    pub name: String,
    pub kind: SourceKind,
    /// Overlays are painted on top of the base layer with alpha.
    pub overlay: bool,
    pub min_zoom: u8,
    pub max_zoom: u8,
    pub referer: Option<String>,
    pub origin: Option<String>,
    pub credit: String,
}

impl SourceDef {
    pub fn clamp_zoom(&self, z: u8) -> u8 {
        z.clamp(self.min_zoom, self.max_zoom)
    }
}

const UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36";

pub fn user_agent() -> &'static str {
    UA
}

fn navionic(id: &str, name: &str, options: NavionicsOptions, overlay: bool) -> SourceDef {
    SourceDef {
        id: id.into(),
        name: name.into(),
        kind: SourceKind::Navionics { options },
        overlay,
        min_zoom: 1,
        max_zoom: 22,
        referer: Some("http://webapp.navionics.com/".into()),
        origin: Some("https://webapp.navionics.com".into()),
        credit: "Navionics".into(),
    }
}

/// Sources enabled at start. Navionics options come from config so the
/// downloader and the UI agree on one definition set.
pub fn builtin_sources(nav: NavionicsOptions) -> Vec<SourceDef> {
    let sonar = NavionicsOptions { sonar: true, ..nav };
    let sonar_layer = NavionicsOptions { sonar: true, transparent: true, ..nav };
    vec![
        navionic("navionics", "Navionics Marine Charts", nav, false),
        navionic("navionics_sonar", "Navionics SonarChart", sonar, false),
        navionic("navionics_sonar_layer", "Navionics SonarChart (overlay)", sonar_layer, true),
        SourceDef {
            id: "esri_imagery".into(),
            name: "ESRI World Imagery (satellite)".into(),
            kind: SourceKind::Template {
                url: "https://server.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer/tile/{z}/{y}/{x}".into(),
            },
            overlay: false,
            min_zoom: 0,
            max_zoom: 19,
            referer: None,
            origin: None,
            credit: "Esri, Maxar, Earthstar Geographics".into(),
        },
        SourceDef {
            id: "openseamap".into(),
            name: "OpenSeaMap seamarks (overlay)".into(),
            kind: SourceKind::Template {
                url: "https://tiles.openseamap.org/seamark/{z}/{x}/{y}.png".into(),
            },
            overlay: true,
            min_zoom: 0,
            max_zoom: 18,
            referer: None,
            origin: None,
            credit: "OpenSeaMap contributors (CC-BY-SA)".into(),
        },
    ]
}
