//! Predefined official-chart sources (the OpenCPN chartdownloader
//! plugin's `chart_sources.xml` list): built-in RNC fallbacks plus
//! whatever an installed OpenCPN plugin provides on this machine.

use quick_xml::events::Event;
use quick_xml::Reader;
use std::path::PathBuf;

/// One predefined chart source, as listed in OpenCPN chartdownloader
/// plugin's `chart_sources.xml` (name/type/catalogue URL/target dir).
#[derive(Debug, Clone)]
pub struct ChartSourceDef {
    pub name: String,
    pub kind: String,
    pub location: String,
    /// Subfolder under `BSB_ROOT` this source downloads into ("" = root).
    pub dest_subdir: String,
}

/// Sources that are known but deliberately not offered for download yet,
/// with the reason. Keep this list honest: entries move off it only when
/// the blocker is actually resolved (see WISHLIST.md). Builder release
/// check: `cargo test live_catalogues -- --ignored` must pass for every
/// enabled source before a release.
pub const DISABLED_CHART_SOURCES: &[(&str, &str, &str)] = &[
    (
        "Brasil RNC Nautical Charts",
        "https://raw.githubusercontent.com/chartcatalogs/catalogs/master/BR_RNC_Catalog.xml",
        "catalogue ships .tar.xz archives; downloader needs tar/xz support",
    ),
    (
        "Peru RNC Nautical Charts",
        "https://raw.githubusercontent.com/chartcatalogs/catalogs/master/PE_RNC_Catalog.xml",
        "catalogue ships .rar archives; downloader needs RAR support",
    ),
    (
        "US Pilot Charts",
        "https://raw.githubusercontent.com/chartcatalogs/catalogs/master/PILOT_Catalog.xml",
        "catalogue ships .tar.xz archives; downloader needs tar/xz support",
    ),
    (
        "Brasil Inland ENC Charts",
        "https://raw.githubusercontent.com/chartcatalogs/catalogs/master/BR_IENC_Catalog.xml",
        "S-57 ENC charts, not KAP; needs ENC support in the app",
    ),
];

fn is_disabled(location: &str) -> bool {
    DISABLED_CHART_SOURCES.iter().any(|(_, loc, _)| *loc == location)
}

/// RNC (KAP) sources from the plugin's `chart_sources.xml`, as fallback
/// for machines without OpenCPN installed. Every entry here is verified
/// to serve zip-of-KAP downloads (live-checked 2026-12); sources that
/// failed validation are commented out below and listed in
/// `DISABLED_CHART_SOURCES` with the reason.
pub fn builtin_chart_sources() -> Vec<ChartSourceDef> {
    // Disabled until the blocker is resolved (see DISABLED_CHART_SOURCES):
    // ("Brasil RNC Nautical Charts", BR_RNC_Catalog.xml) — .tar.xz archives
    // ("Peru RNC Nautical Charts", PE_RNC_Catalog.xml) — .rar archives
    // ("US Pilot Charts", PILOT_Catalog.xml) — .tar.xz archives
    // ("Brasil Inland ENC Charts", BR_IENC_Catalog.xml) — ENC, not KAP
    [
        ("New Zealand RNC Nautical Charts", "https://raw.githubusercontent.com/chartcatalogs/catalogs/master/NZ_RNC_Catalog.xml", ""),
        ("Argentina RNC Nautical Charts", "https://raw.githubusercontent.com/chartcatalogs/catalogs/master/AR_RNC_Catalog.xml", "ARGENTINA"),
        ("Belgium OSM Raster Charts", "https://charts.openwaterkaart.nl/OSM-raster-be/OSM-raster-be-catalog.xml", "BE_OSMRASTER"),
        ("Germany OSM Raster Charts", "https://charts.openwaterkaart.nl/OSM-raster-de/OSM-raster-de-catalog.xml", "DE_OSMRASTER"),
        ("The Netherlands OSM Raster Charts", "https://charts.openwaterkaart.nl/OSM-raster-nl/OSM-raster-nl-catalog.xml", "NL_OSMRASTER"),
    ]
    .into_iter()
    .map(|(name, location, dest_subdir)| ChartSourceDef {
        name: name.to_string(),
        kind: "RNC".to_string(),
        location: location.to_string(),
        dest_subdir: dest_subdir.to_string(),
    })
    .collect()
}

/// Parse an OpenCPN `chart_sources.xml`, keeping only RNC/KAP sources
/// (the only kind this downloader can consume).
pub fn parse_chart_sources(text: &str) -> Vec<ChartSourceDef> {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(true);
    let mut sources = Vec::new();
    let mut current: Option<ChartSourceDef> = None;
    let mut field = String::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if name == "catalog" {
                    current = Some(ChartSourceDef {
                        name: String::new(),
                        kind: String::new(),
                        location: String::new(),
                        dest_subdir: String::new(),
                    });
                }
                field = name;
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if name == "catalog" {
                    if let Some(src) = current.take() {
                        // Inland ENC catalogues are S-57 vector charts, not
                        // KAP zips — never offer them to this downloader.
                        let inland_enc = src.name.contains("Inland ENC")
                            || src.location.contains("_IENC_");
                        if src.kind.eq_ignore_ascii_case("RNC")
                            && !src.location.is_empty()
                            && !inland_enc
                            && !is_disabled(&src.location)
                        {
                            sources.push(src);
                        }
                    }
                }
                field.clear();
            }
            Ok(Event::Text(e)) => {
                let value = quick_xml::escape::unescape(e.decode().unwrap_or_default().as_ref())
                    .unwrap_or_default()
                    .to_string();
                if let Some(src) = current.as_mut() {
                    match field.as_str() {
                        "name" => src.name = value,
                        "type" => src.kind = value,
                        "location" => src.location = value,
                        "dir" => {
                            // Plugin dirs look like {USERDATA}/RNC/NZ; keep
                            // the tail after RNC (NZ maps to the BSB_ROOT
                            // root, where the NZ set already lives).
                            let tail = value.rsplit('/').next().unwrap_or("").to_string();
                            src.dest_subdir = tail;
                        }
                        _ => {}
                    }
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(_) => break,
        }
    }
    sources
}

/// Chart sources from an installed OpenCPN chartdownloader plugin, if any.
pub fn system_chart_sources() -> Vec<ChartSourceDef> {
    let mut candidates = vec![PathBuf::from(
        "/usr/share/opencpn/plugins/chartdldr_pi/data/chart_sources.xml",
    )];
    if let Some(home) = dirs::home_dir() {
        candidates.push(
            home.join(".local/share/opencpn/plugins/chartdldr_pi/data/chart_sources.xml"),
        );
        candidates.push(
            home.join(".var/app/org.opencpn.OpenCPN/share/opencpn/plugins/chartdldr_pi/data/chart_sources.xml"),
        );
    }
    for path in candidates {
        if let Ok(text) = std::fs::read_to_string(&path) {
            let parsed = parse_chart_sources(&text);
            if !parsed.is_empty() {
                log::info!("loaded {} chart sources from {}", parsed.len(), path.display());
                return parsed;
            }
        }
    }
    Vec::new()
}

/// Built-in RNC sources merged with any found in an installed OpenCPN
/// plugin (deduplicated by catalogue URL). The NZ set downloads into the
/// `BSB_ROOT` root; other sets get their own subfolder.
pub fn chart_sources() -> Vec<ChartSourceDef> {
    static CACHE: std::sync::OnceLock<Vec<ChartSourceDef>> = std::sync::OnceLock::new();
    CACHE
        .get_or_init(|| {
            let mut merged = builtin_chart_sources();
            for src in system_chart_sources() {
                if merged.iter().any(|s| s.location == src.location) {
                    continue;
                }
                let mut src = src;
                if src.dest_subdir == "NZ" {
                    src.dest_subdir = String::new();
                }
                merged.push(src);
            }
            merged
        })
        .clone()
}

