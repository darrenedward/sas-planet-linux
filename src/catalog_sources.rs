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
    (
        "All GSHHG basemaps",
        "https://raw.githubusercontent.com/chartcatalogs/catalogs/master/GSHHG_Catalog.xml",
        "catalogue ships .tar.xz shapefiles; downloader needs tar/xz support",
    ),
    (
        "All OSM basemaps",
        "https://raw.githubusercontent.com/chartcatalogs/catalogs/master/OSMSHP_Catalog.xml",
        "catalogue ships .tar.xz shapefiles; downloader needs tar/xz support",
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
    // ("Brasil Inland ENC Charts", BR_IENC_Catalog.xml) — inland ENC
    // ("All GSHHG basemaps" / "All OSM basemaps") — .tar.xz shapefiles
    // Verified live 2026-12: RNC zips of KAP, NOAA ENC <cell> catalogues
    // (zip of S-57 .000 cells), NOAA/GEBCO MBTiles catalogues.
    [
        ("New Zealand RNC Nautical Charts", "RNC", "https://raw.githubusercontent.com/chartcatalogs/catalogs/master/NZ_RNC_Catalog.xml", ""),
        ("Argentina RNC Nautical Charts", "RNC", "https://raw.githubusercontent.com/chartcatalogs/catalogs/master/AR_RNC_Catalog.xml", "ARGENTINA"),
        ("Belgium OSM Raster Charts", "RNC", "https://charts.openwaterkaart.nl/OSM-raster-be/OSM-raster-be-catalog.xml", "BE_OSMRASTER"),
        ("Germany OSM Raster Charts", "RNC", "https://charts.openwaterkaart.nl/OSM-raster-de/OSM-raster-de-catalog.xml", "DE_OSMRASTER"),
        ("The Netherlands OSM Raster Charts", "RNC", "https://charts.openwaterkaart.nl/OSM-raster-nl/OSM-raster-nl-catalog.xml", "NL_OSMRASTER"),
        ("USA ENC Charts (All)", "ENC", "https://www.charts.noaa.gov/ENCs/ENCProdCat.xml", "ENC/US"),
        ("USA ENC 01 CGD (New England)", "ENC", "https://www.charts.noaa.gov/ENCs/01CGD_ENCProdCat.xml", "ENC/US_CGD01"),
        ("USA ENC 05 CGD", "ENC", "https://www.charts.noaa.gov/ENCs/05CGD_ENCProdCat.xml", "ENC/US_CGD05"),
        ("USA ENC 07 CGD (Southeast)", "ENC", "https://www.charts.noaa.gov/ENCs/07CGD_ENCProdCat.xml", "ENC/US_CGD07"),
        ("USA ENC 08 CGD (Gulf/Inland)", "ENC", "https://www.charts.noaa.gov/ENCs/08CGD_ENCProdCat.xml", "ENC/US_CGD08"),
        ("USA ENC 09 CGD (Great Lakes)", "ENC", "https://www.charts.noaa.gov/ENCs/09CGD_ENCProdCat.xml", "ENC/US_CGD09"),
        ("USA ENC 11 CGD (California)", "ENC", "https://www.charts.noaa.gov/ENCs/11CGD_ENCProdCat.xml", "ENC/US_CGD11"),
        ("USA ENC 13 CGD (Pacific NW)", "ENC", "https://www.charts.noaa.gov/ENCs/13CGD_ENCProdCat.xml", "ENC/US_CGD13"),
        ("USA ENC 14 CGD (Hawaii/Pacific)", "ENC", "https://www.charts.noaa.gov/ENCs/14CGD_ENCProdCat.xml", "ENC/US_CGD14"),
        ("USA ENC 17 CGD (Alaska)", "ENC", "https://www.charts.noaa.gov/ENCs/17CGD_ENCProdCat.xml", "ENC/US_CGD17"),
        ("NOAA MBTiles", "MBTiles", "https://raw.githubusercontent.com/chartcatalogs/catalogs/master/NOAA_MBTiles_Catalog.xml", "NOAA"),
        ("GEBCO shaded relief MBTiles", "MBTiles", "https://raw.githubusercontent.com/chartcatalogs/catalogs/refs/heads/master/GEBCO_MBTiles_Catalog.xml", "GEBCO"),
    ]
    .into_iter()
    .map(|(name, kind, location, dest_subdir)| ChartSourceDef {
        name: name.to_string(),
        kind: kind.to_string(),
        location: location.to_string(),
        dest_subdir: dest_subdir.to_string(),
    })
    .collect()
}

/// Parse an OpenCPN `chart_sources.xml`, keeping the kinds this
/// downloader can consume: RNC (KAP zips), ENC (NOAA <cell> catalogues
/// of S-57 zips), and MBTiles catalogues.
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
                        // Inland ENC is not offered yet (see WISHLIST.md);
                        // coastal ENC downloads to the shared folder are.
                        let inland_enc = src.name.contains("Inland ENC")
                            || src.location.contains("_IENC_");
                        let supported = src.kind.eq_ignore_ascii_case("RNC")
                            || src.kind.eq_ignore_ascii_case("ENC")
                            || src.kind.eq_ignore_ascii_case("MBTiles");
                        if supported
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

/// Remote sources list (builder-maintained, in this repo). The
/// downloader's "Update sources list" fetches it so new publisher
/// addresses reach users without an app rebuild.
pub const SOURCES_LIST_URL: &str =
    "https://raw.githubusercontent.com/darrenedward/sas-planet-linux/main/assets/chart_sources.xml";

/// Where the fetched sources list is saved (config dir).
pub fn saved_sources_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("sas-planet").join("chart_sources.xml"))
}

fn saved_chart_sources() -> Vec<ChartSourceDef> {
    let Some(path) = saved_sources_path() else { return Vec::new() };
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            let parsed = parse_chart_sources(&text);
            if !parsed.is_empty() {
                log::info!("loaded {} chart sources from {}", parsed.len(), path.display());
            }
            parsed
        }
        Err(_) => Vec::new(),
    }
}

/// Fetch the remote sources list and save it to the config dir.
pub fn fetch_and_save_sources_list() -> anyhow::Result<Vec<ChartSourceDef>> {
    use anyhow::Context;
    let client = reqwest::blocking::Client::builder()
        .user_agent(crate::sources::user_agent())
        .build()?;
    let text = client
        .get(SOURCES_LIST_URL)
        .send()
        .and_then(|r| r.error_for_status())
        .with_context(|| format!("fetching sources list {SOURCES_LIST_URL}"))?
        .text()?;
    let parsed = parse_chart_sources(&text);
    if parsed.is_empty() {
        anyhow::bail!("remote sources list contained no usable sources");
    }
    let path = saved_sources_path().context("no config directory on this system")?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&path, &text)
        .with_context(|| format!("writing {}", path.display()))?;
    Ok(parsed)
}

fn normalize_dest(mut src: ChartSourceDef) -> ChartSourceDef {
    if src.dest_subdir == "NZ" {
        src.dest_subdir = String::new();
    } else if src.kind.eq_ignore_ascii_case("ENC")
        && !src.dest_subdir.is_empty()
        && !src.dest_subdir.starts_with("ENC/")
    {
        src.dest_subdir = format!("ENC/{}", src.dest_subdir);
    }
    src
}

/// Skip redundant ENC subsets (per-state / per-region catalogues):
/// the All + Coast-Guard-District catalogues cover the same cells.
fn redundant_enc_subset(src: &ChartSourceDef) -> bool {
    if !src.kind.eq_ignore_ascii_case("ENC") {
        return false;
    }
    let is_all = src.name == "All" || src.name.contains("(All)");
    let is_cgd = src.name[..2.min(src.name.len())]
        .chars()
        .all(|c| c.is_ascii_digit());
    !is_all && !is_cgd
}

fn merged_chart_sources() -> Vec<ChartSourceDef> {
    let mut merged: Vec<ChartSourceDef> = Vec::new();
    // Priority: saved remote list, then installed OpenCPN plugin list,
    // then built-ins. Deduplicated by catalogue URL.
    for src in saved_chart_sources()
        .into_iter()
        .chain(system_chart_sources())
    {
        if merged.iter().any(|s| s.location == src.location) || redundant_enc_subset(&src) {
            continue;
        }
        merged.push(normalize_dest(src));
    }
    for src in builtin_chart_sources() {
        if !merged.iter().any(|s| s.location == src.location) {
            merged.push(src);
        }
    }
    merged
}

/// Built-in sources merged with any found in an installed OpenCPN
/// plugin (deduplicated by catalogue URL). The NZ set downloads into the
/// `BSB_ROOT` root; other sets get their own subfolder. Redundant ENC
/// subsets from the plugin list (per-state and per-region catalogues)
/// are skipped — the All/CGD-district catalogues cover the same cells.
fn sources_cache() -> &'static std::sync::RwLock<Option<Vec<ChartSourceDef>>> {
    static CACHE: std::sync::RwLock<Option<Vec<ChartSourceDef>>> =
        std::sync::RwLock::new(None);
    &CACHE
}

pub fn chart_sources() -> Vec<ChartSourceDef> {
    if let Some(cached) = sources_cache().read().unwrap().clone() {
        return cached;
    }
    let merged = merged_chart_sources();
    *sources_cache().write().unwrap() = Some(merged.clone());
    merged
}

/// Re-read the sources list (after "Update sources list" saved a fresh
/// copy) so the UI picks up new addresses without a restart.
pub fn refresh_chart_sources() {
    *sources_cache().write().unwrap() = Some(merged_chart_sources());
}
