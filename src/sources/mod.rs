pub mod coverage;
pub mod disabled;
pub mod downloader;
pub mod google;
#[cfg(test)]
mod live_check;
pub mod marine;
pub mod navionics;
pub mod navionics_mcv;
pub mod url;
pub mod zmp;
pub mod zmp_url;

use navionics::NavionicsOptions;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

/// How a source turns a tile address into a request.
#[derive(Debug, Clone)]
pub enum SourceKind {
    /// URL with `{z}` `{x}` `{y}` (0-based XYZ), `{q}` quadkey and `{s}`
    /// subdomain (0–3, derived from the tile).
    Template {
        url: String,
    },
    Navionics {
        options: NavionicsOptions,
    },
    NavionicsMcv,
    /// Google satellite: a scraped `v=` version, with an `lyrs=s` fallback.
    Google {
        versioned_url: String,
        fallback_url: String,
    },
    /// Aqua Maps' two URL branches from its SAS.Planet definition:
    /// C-Map below zoom 9 and Global Terra Maps above it.
    AquaMaps {
        low_zoom_url: String,
        high_zoom_url: String,
    },
    /// Experimental C-MAP high-zoom branch using a parent XYZ tile.
    CMapHighZoom {
        url: String,
    },
    /// Local-only source (e.g. converted KAP hydrographic charts):
    /// tiles come only from registered offline packs, never online.
    LocalOnly,
    /// Local KAP (BSB) raster chart set on disk: charts are decoded and
    /// warped onto the map directly (see `kap_import::paint_kap_layer`).
    LocalKap {
        root: std::path::PathBuf,
        prefix: String,
    },
    /// Mapbox Vector Tile source with a global XYZ branch and a high-zoom TMS
    /// branch, as used by the current Aqua/Terra viewers.
    VectorMap {
        low_zoom_url: String,
        high_zoom_url: String,
    },
}

#[derive(Debug, Clone)]
pub struct SourceDef {
    pub id: String,
    pub name: String,
    pub group: String,
    /// Optional SAS.Planet `TShortCut` value from the `.zmp` definition.
    pub hotkey: Option<u16>,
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

/// Builder-maintained group overrides for the Maps list: these sources
/// get their own top-level directory instead of the generic group their
/// `.zmp` definition declares (Local maps / Other maps).
pub const GROUP_OVERRIDES: &[(&str, &str)] = &[
    ("waze", "Waze Maps"),
    ("GoMap_map", "GoMaps"),
];

pub fn group_override(id: &str) -> Option<&'static str> {
    GROUP_OVERRIDES
        .iter()
        .find(|(source_id, _)| *source_id == id)
        .map(|(_, group)| *group)
}

pub use disabled::is_disabled_source;

/// Source menu: Local (imported packs only) | Cache (packs + download
/// cache) | Internet (live only) | Internet & Cache (packs → cache →
/// internet, filling gaps online). SAS.Planet's original three modes,
/// with Local split out so imported packs are distinguishable from the
/// app's own download cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DownloadMode {
    LocalOnly,
    CacheOnly,
    InternetOnly,
    #[default]
    CacheAndInternet,
}

impl DownloadMode {
    pub fn from_id(id: &str) -> Self {
        match id {
            "local" => DownloadMode::LocalOnly,
            "cache" => DownloadMode::CacheOnly,
            "internet" => DownloadMode::InternetOnly,
            _ => DownloadMode::CacheAndInternet,
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            DownloadMode::LocalOnly => "local",
            DownloadMode::CacheOnly => "cache",
            DownloadMode::InternetOnly => "internet",
            DownloadMode::CacheAndInternet => "cache_internet",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            DownloadMode::LocalOnly => "Local",
            DownloadMode::CacheOnly => "Cache",
            DownloadMode::InternetOnly => "Internet",
            DownloadMode::CacheAndInternet => "Internet & Cache",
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
            3 => DownloadMode::LocalOnly,
            _ => DownloadMode::CacheAndInternet,
        }
    }

    pub fn set(&self, mode: DownloadMode) {
        let v = match mode {
            DownloadMode::CacheOnly => 1,
            DownloadMode::InternetOnly => 2,
            DownloadMode::LocalOnly => 3,
            DownloadMode::CacheAndInternet => 0,
        };
        self.0.store(v, Ordering::Relaxed);
    }
}

fn template(
    id: &str,
    name: &str,
    group: &str,
    url: &str,
    overlay: bool,
    max_zoom: u8,
    credit: &str,
) -> SourceDef {
    SourceDef {
        id: id.into(),
        name: name.into(),
        group: group.into(),
        hotkey: None,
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
        hotkey: match id {
            "navionics_sonar" => Some(b'S' as u16),
            "navionics" => Some(b'N' as u16),
            _ => None,
        },
        kind: SourceKind::Navionics { options },
        overlay,
        max_zoom: 22,
        referer: Some(navionics::REFERER.into()),
        origin: Some(navionics::ORIGIN.into()),
        credit: "Navionics, a Garmin brand".into(),
    }
}

/// Formats Delphi's `TShortCut` encoding used by SAS.Planet map definitions.
///
/// The low 13 bits contain the virtual-key code. The high bits are the
/// Windows modifier flags: Shift `$2000`, Ctrl `$4000`, and Alt `$8000`.
pub fn shortcut_label(shortcut: u16) -> Option<String> {
    if shortcut == 0 {
        return None;
    }
    let key = shortcut & 0x1fff;
    let key_label = match key {
        0x08 => "Backspace".to_owned(),
        0x09 => "Tab".to_owned(),
        0x0d => "Enter".to_owned(),
        0x1b => "Esc".to_owned(),
        0x20 => "Space".to_owned(),
        0x21 => "PgUp".to_owned(),
        0x22 => "PgDn".to_owned(),
        0x23 => "End".to_owned(),
        0x24 => "Home".to_owned(),
        0x25 => "Left".to_owned(),
        0x26 => "Up".to_owned(),
        0x27 => "Right".to_owned(),
        0x28 => "Down".to_owned(),
        0x2d => "Insert".to_owned(),
        0x2e => "Delete".to_owned(),
        0x70..=0x7b => format!("F{}", key - 0x6f),
        0x30..=0x39 | 0x41..=0x5a => char::from_u32(key as u32)?.to_string(),
        _ => format!("Key 0x{key:02X}"),
    };
    let mut parts = Vec::with_capacity(4);
    if shortcut & 0x4000 != 0 {
        parts.push("Ctrl");
    }
    if shortcut & 0x8000 != 0 {
        parts.push("Alt");
    }
    if shortcut & 0x2000 != 0 {
        parts.push("Shift");
    }
    parts.push(&key_label);
    Some(parts.join("+"))
}

/// The built-in sources, in SAS.Planet's submenu order.
pub fn builtin_sources(nav: NavionicsOptions) -> Vec<SourceDef> {
    let sonar = NavionicsOptions { sonar: true, ..nav };
    let sonar_layer = NavionicsOptions {
        sonar: true,
        transparent: true,
        ..nav
    };
    let layer = NavionicsOptions {
        transparent: true,
        ..nav
    };
    let mut v = vec![
        navionic("navionics", "Navionics Marine Charts", nav, false),
        navionic("navionics_sonar", "Navionics SonarChart", sonar, false),
        navionic("navionics_layer", "Navionics Marine Charts (overlay)", layer, true),
        navionic("navionics_sonar_layer", "Navionics SonarChart (overlay)", sonar_layer, true),
        SourceDef {
            id: "navionics_mcv_test".into(),
            name: "Navionics MCV (test)".into(),
            group: "Marine maps".into(),
            hotkey: None,
            kind: SourceKind::NavionicsMcv,
            overlay: false,
            max_zoom: 22,
            referer: Some(navionics::REFERER.into()),
            origin: Some(navionics::ORIGIN.into()),
            credit: "Navionics, a Garmin brand (experimental endpoint)".into(),
        },
        SourceDef {
            id: "cmap_high_zoom_test".into(),
            name: "C-MAP High Zoom (test)".into(),
            group: "Marine maps".into(),
            hotkey: None,
            kind: SourceKind::CMapHighZoom {
                url: "https://tiles.c-map.com/wmts/maxnp_noaa/webmercator/{z}/{x}/{y}.png".into(),
            },
            overlay: false,
            max_zoom: 20,
            referer: Some("https://www.c-map.com/chartexplorer".into()),
            origin: None,
            credit: "C-MAP / NOAA (experimental high-zoom source)".into(),
        },
        SourceDef {
            id: "aqua_maps_pbf_test".into(),
            name: "Aqua Maps (Vector data test)".into(),
            group: "Marine maps".into(),
            hotkey: None,
            kind: SourceKind::VectorMap {
                low_zoom_url: "https://open-maps.gec-it.com/pbf/aqua?z={z}&x={x}&y={y}".into(),
                high_zoom_url: "https://open-maps.gec-it.com/pbf/aqua?z={z}&x={x}&y={y}".into(),
            },
            overlay: false,
            max_zoom: 14,
            referer: Some("https://www.globalterramaps.com/".into()),
            origin: Some("https://www.globalterramaps.com".into()),
            credit: "Aqua Maps / Global Terra Maps (experimental PBF renderer)".into(),
        },
        SourceDef {
            id: "globalterra_pbf_test".into(),
            name: "Global Terra (Vector data test)".into(),
            group: "Marine maps".into(),
            hotkey: None,
            kind: SourceKind::VectorMap {
                low_zoom_url: "https://open-maps.gec-it.com/pbf/terra?z={z}&x={x}&y={y}".into(),
                high_zoom_url: "https://open-maps.gec-it.com/pbf/terra?z={z}&x={x}&y={y}".into(),
            },
            overlay: false,
            max_zoom: 14,
            referer: Some("https://www.globalterramaps.com/".into()),
            origin: Some("https://www.globalterramaps.com".into()),
            credit: "Global Terra Maps (experimental PBF renderer)".into(),
        },
        SourceDef {
            id: "google_sat".into(),
            name: "Satellite (Google maps)".into(),
            group: "Google".into(),
            hotkey: Some(b'G' as u16),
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
            group: "Google".into(),
            hotkey: None,
            kind: SourceKind::Template {
                url: "https://mt{s}.google.com/vt/lyrs=y&hl=en&x={x}&y={y}&z={z}".into(),
            },
            overlay: false,
            max_zoom: 21,
            referer: None,
            origin: None,
            credit: "Google".into(),
        },
        SourceDef {
            id: "google_earth".into(),
            name: "Earth (Google Earth)".into(),
            group: "GoogleEarth".into(),
            hotkey: None,
            kind: SourceKind::Google {
                versioned_url: "https://khms{s}.google.com/kh/v={v}&src=app&x={x}&y={y}&z={z}".into(),
                fallback_url: "https://mt{s}.google.com/vt/lyrs=s&hl=en&x={x}&y={y}&z={z}".into(),
            },
            overlay: false,
            max_zoom: 21,
            referer: None,
            origin: None,
            credit: "Google Earth".into(),
        },
        template(
            "google_earth_terrain",
            "Earth - Terrain (Google Earth)",
            "GoogleEarth",
            "https://mt{s}.google.com/vt/lyrs=p&hl=en&x={x}&y={y}&z={z}",
            false,
            16,
            "Google Earth",
        ),
        template(
            "bing_aerial",
            "Bing Maps - satellite",
            "Bing",
            "https://ecn.t{s}.tiles.virtualearth.net/tiles/a{q}.jpeg?g=1",
            false,
            20,
            "Bing Maps",
        ),
        template(
            "bing_hybrid",
            "Bing Maps - hybrid",
            "Bing",
            "https://ecn.t{s}.tiles.virtualearth.net/tiles/h{q}.jpeg?g=1",
            false,
            20,
            "Bing Maps",
        ),
        template(
            "esri_imagery",
            "ArcGIS.Imagery",
            "ESRI",
            "https://server.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer/tile/{z}/{y}/{x}",
            false,
            19,
            "Esri, Maxar, Earthstar Geographics",
        ),
        template(
            "yandex_sat",
            "Satellite (Yandex.Maps)",
            "Yandex",
            "https://core-sat.maps.yandex.net/tiles?l=sat&x={x}&y={y}&z={z}&scale=1&lang=en_RU",
            false,
            19,
            "Yandex",
        )
        .with_referer("https://yandex.ru/maps/"),
        template(
            "google_road",
            "Map (Google maps)",
            "Google",
            "https://mt{s}.google.com/vt/lyrs=m&hl=en&x={x}&y={y}&z={z}",
            false,
            21,
            "Google",
        ),
        template(
            "google_terrain",
            "Terrain (Google maps)",
            "Google",
            "https://mt{s}.google.com/vt/lyrs=p&hl=en&x={x}&y={y}&z={z}",
            false,
            16,
            "Google",
        ),
        template(
            "bing_road",
            "Bing Maps - road",
            "Bing",
            "https://ecn.t{s}.tiles.virtualearth.net/tiles/r{q}.jpeg?g=1",
            false,
            20,
            "Bing Maps",
        ),
    ];
    v.extend(builtin_overlays());
    v.retain(|s| !is_disabled_source(&s.id));
    v
}

/// Transparent layers offered in the Layers menu.
pub fn builtin_overlays() -> Vec<SourceDef> {
    vec![
        template(
            "esri_labels",
            "ArcGIS Hybrid labels (overlay)",
            "ESRI",
            "https://server.arcgisonline.com/ArcGIS/rest/services/Reference/World_Boundaries_and_Places/MapServer/tile/{z}/{y}/{x}",
            true,
            19,
            "Esri",
        ),
        template(
            "bing_labels",
            "Bing labels (overlay)",
            "Bing",
            "http://ak.dynamic.t{s}.tiles.virtualearth.net/comp/ch/{q}?mkt=en-US&it=Z,L",
            true,
            19,
            "Bing Maps",
        ),
        template(
            "openseamap",
            "OpenSeaMap seamarks (overlay)",
            "Marine maps",
            "https://tiles.openseamap.org/seamark/{z}/{x}/{y}.png",
            true,
            18,
            "OpenSeaMap contributors (CC-BY-SA)",
        ),
        template(
            "globalterra_dem_test",
            "Global Terra DEM RGB (test)",
            "Global Terra",
            "https://open-maps.gec-it.com/dem?z={z}&x={x}&y={y}",
            true,
            // Verified live: DEM tiles exist only at low zooms (z<=5);
            // z>=6 returns 404.
            5,
            "Global Terra Maps",
        )
        .with_referer("https://www.globalterramaps.com/")
        .with_origin("https://www.globalterramaps.com"),
    ]
}

impl SourceDef {
    fn with_referer(mut self, referer: &str) -> Self {
        self.referer = Some(referer.into());
        self
    }

    fn with_origin(mut self, origin: &str) -> Self {
        self.origin = Some(origin.into());
        self
    }
}
