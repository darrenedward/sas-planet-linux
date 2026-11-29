pub mod downloader;
pub mod google;
pub mod navionics;
pub mod url;
pub mod zmp;

use navionics::NavionicsOptions;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

/// How a source turns a tile address into a request.
#[derive(Debug, Clone)]
pub enum SourceKind {
    /// URL with `{z}` `{x}` `{y}` (0-based XYZ), `{q}` quadkey and `{s}`
    /// subdomain (0–3, derived from the tile).
    Template { url: String },
    Navionics { options: NavionicsOptions },
    /// Google satellite: a scraped `v=` version, with an `lyrs=s` fallback.
    Google { versioned_url: String, fallback_url: String },
}

#[derive(Debug, Clone)]
pub struct SourceDef {
    pub id: String,
    pub name: String,
    pub group: String,
    pub kind: SourceKind,
    /// Overlays are painted on top of the base layer with alpha.
    pub overlay: bool,
    pub max_zoom: u8,
    pub referer: Option<String>,
    pub origin: Option<String>,
    pub credit: String,
}

const UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36";

pub fn user_agent() -> &'static str {
    UA
}

/// SAS.Planet's Source menu: Cache / Internet / Internet && Cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DownloadMode {
    CacheOnly,
    InternetOnly,
    #[default]
    CacheAndInternet,
}

impl DownloadMode {
    pub fn from_id(id: &str) -> Self {
        match id {
            "cache" => DownloadMode::CacheOnly,
            "internet" => DownloadMode::InternetOnly,
            _ => DownloadMode::CacheAndInternet,
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            DownloadMode::CacheOnly => "cache",
            DownloadMode::InternetOnly => "internet",
            DownloadMode::CacheAndInternet => "cache_internet",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            DownloadMode::CacheOnly => "Cache",
            DownloadMode::InternetOnly => "Internet",
            DownloadMode::CacheAndInternet => "Internet && Cache",
        }
    }
}

/// Shared switch the download workers read for every tile.
#[derive(Debug, Clone, Default)]
pub struct ModeSwitch(Arc<AtomicU8>);

impl ModeSwitch {
    pub fn get(&self) -> DownloadMode {
        match self.0.load(Ordering::Relaxed) {
            1 => DownloadMode::CacheOnly,
            2 => DownloadMode::InternetOnly,
            _ => DownloadMode::CacheAndInternet,
        }
    }

    pub fn set(&self, mode: DownloadMode) {
        let v = match mode {
            DownloadMode::CacheOnly => 1,
            DownloadMode::InternetOnly => 2,
            DownloadMode::CacheAndInternet => 0,
        };
        self.0.store(v, Ordering::Relaxed);
    }
}

fn template(id: &str, name: &str, group: &str, url: &str, overlay: bool, max_zoom: u8, credit: &str) -> SourceDef {
    SourceDef {
        id: id.into(),
        name: name.into(),
        group: group.into(),
        kind: SourceKind::Template { url: url.into() },
        overlay,
        max_zoom,
        referer: None,
        origin: None,
        credit: credit.into(),
    }
}

fn navionic(id: &str, name: &str, options: NavionicsOptions, overlay: bool) -> SourceDef {
    SourceDef {
        id: id.into(),
        name: name.into(),
        group: "Marine maps".into(),
        kind: SourceKind::Navionics { options },
        overlay,
        max_zoom: 22,
        referer: Some(navionics::REFERER.into()),
        origin: Some(navionics::ORIGIN.into()),
        credit: "Navionics, a Garmin brand".into(),
    }
}

/// The built-in sources, in SAS.Planet's submenu order.
pub fn builtin_sources(nav: NavionicsOptions) -> Vec<SourceDef> {
    let sonar = NavionicsOptions { sonar: true, ..nav };
    let sonar_layer = NavionicsOptions { sonar: true, transparent: true, ..nav };
    let layer = NavionicsOptions { transparent: true, ..nav };
    let mut v = vec![
        navionic("navionics", "Navionics Marine Charts", nav, false),
        navionic("navionics_sonar", "Navionics SonarChart", sonar, false),
        navionic("navionics_layer", "Navionics Marine Charts (overlay)", layer, true),
        navionic("navionics_sonar_layer", "Navionics SonarChart (overlay)", sonar_layer, true),
        SourceDef {
            id: "google_sat".into(),
            name: "Satellite (Google maps)".into(),
            group: "Satellite".into(),
            kind: SourceKind::Google {
                versioned_url: "https://khms{s}.google.com/kh/v={v}&src=app&x={x}&y={y}&z={z}".into(),
                fallback_url: "https://mt{s}.google.com/vt/lyrs=s&hl=en&x={x}&y={y}&z={z}".into(),
            },
            overlay: false,
            max_zoom: 21,
            referer: None,
            origin: None,
            credit: "Google".into(),
        },
        SourceDef {
            id: "google_hybrid".into(),
            name: "Hybrid (Google maps)".into(),
            group: "Satellite".into(),
            kind: SourceKind::Template {
                url: "https://mt{s}.google.com/vt/lyrs=y&hl=en&x={x}&y={y}&z={z}".into(),
            },
            overlay: false,
            max_zoom: 21,
            referer: None,
            origin: None,
            credit: "Google".into(),
        },
        template(
            "bing_aerial",
            "Bing Maps - satellite",
            "Satellite",
            "https://ecn.t{s}.tiles.virtualearth.net/tiles/a{q}.jpeg?g=1",
            false,
            20,
            "Bing Maps",
        ),
        template(
            "bing_hybrid",
            "Bing Maps - hybrid",
            "Satellite",
            "https://ecn.t{s}.tiles.virtualearth.net/tiles/h{q}.jpeg?g=1",
            false,
            20,
            "Bing Maps",
        ),
        template(
            "esri_imagery",
            "ArcGIS.Imagery",
            "Satellite",
            "https://server.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer/tile/{z}/{y}/{x}",
            false,
            19,
            "Esri, Maxar, Earthstar Geographics",
        ),
        template(
            "yandex_sat",
            "Satellite (Yandex.Maps)",
            "Satellite",
            "https://core-sat.maps.yandex.net/tiles?l=sat&x={x}&y={y}&z={z}&scale=1&lang=en_RU",
            false,
            19,
            "Yandex",
        )
        .with_referer("https://yandex.ru/maps/"),
        template(
            "google_road",
            "Map (Google maps)",
            "Road maps",
            "https://mt{s}.google.com/vt/lyrs=m&hl=en&x={x}&y={y}&z={z}",
            false,
            21,
            "Google",
        ),
        template(
            "google_terrain",
            "Terrain (Google maps)",
            "Road maps",
            "https://mt{s}.google.com/vt/lyrs=p&hl=en&x={x}&y={y}&z={z}",
            false,
            16,
            "Google",
        ),
        template(
            "bing_road",
            "Bing Maps - road",
            "Road maps",
            "https://ecn.t{s}.tiles.virtualearth.net/tiles/r{q}.jpeg?g=1",
            false,
            20,
            "Bing Maps",
        ),
    ];
    v.extend(builtin_overlays());
    v
}

/// Transparent layers offered in the Layers menu.
pub fn builtin_overlays() -> Vec<SourceDef> {
    vec![
        template(
            "esri_labels",
            "ArcGIS Hybrid labels (overlay)",
            "Overlays",
            "https://server.arcgisonline.com/ArcGIS/rest/services/Reference/World_Boundaries_and_Places/MapServer/tile/{z}/{y}/{x}",
            true,
            19,
            "Esri",
        ),
        template(
            "bing_labels",
            "Bing labels (overlay)",
            "Overlays",
            "https://ak.dynamic.t{s}.tiles.virtualearth.net/comp/ch/{q}?mkt=en-US&it=Z,L",
            true,
            19,
            "Bing Maps",
        ),
        template(
            "openseamap",
            "OpenSeaMap seamarks (overlay)",
            "Overlays",
            "https://tiles.openseamap.org/seamark/{z}/{x}/{y}.png",
            true,
            18,
            "OpenSeaMap contributors (CC-BY-SA)",
        ),
    ]
}

impl SourceDef {
    fn with_referer(mut self, referer: &str) -> Self {
        self.referer = Some(referer.into());
        self
    }
}
