//! Official-chart catalogues and the built-in KAP downloader.
//!
//! Catalogues follow the NOAA RNC product-catalog XML schema that
//! hydrographic authorities (and OpenCPN's chart-downloader plugin)
//! publish: a header plus one entry per downloadable zip. Downloads are
//! extracted into `BSB_ROOT/` in the same layout OpenCPN uses, and the
//! `chartdldr_pi.dat` state file is read/written in the plugin's format
//! (`<number> <epoch>` per line) so both apps share one downloaded set.

use anyhow::{anyhow, bail, Context, Result};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Default)]
pub struct CatalogChart {
    pub number: String,
    pub title: String,
    pub format: String,
    pub zip_url: String,
    /// ISO-8601 zip timestamp (`zipfile_datetime_iso8601`), preferred.
    pub zip_datetime_iso: String,
    /// Compact zip timestamp (`zipfile_datetime`, e.g. `20230616_105900`).
    pub zip_datetime: String,
    pub ntm_edition: String,
}

impl CatalogChart {
    /// Download timestamp as a Unix epoch, or 0 when unknown.
    pub fn epoch(&self) -> i64 {
        iso_to_epoch(&self.zip_datetime_iso)
            .or_else(|| compact_to_epoch(&self.zip_datetime))
            .unwrap_or(0)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Catalog {
    pub title: String,
    pub date_created: String,
    pub charts: Vec<CatalogChart>,
}

/// Parse an RNC product-catalogue XML document.
pub fn parse_catalog(text: &str) -> Result<Catalog> {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(true);
    let mut catalog = Catalog::default();
    let mut in_header = false;
    let mut current: Option<CatalogChart> = None;
    let mut field = String::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if name == "Header" {
                    in_header = true;
                } else if name == "chart" || name == "cell" {
                    // <cell> is the NOAA ENC product-catalog entry shape.
                    current = Some(CatalogChart::default());
                }
                field = name;
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if name == "Header" {
                    in_header = false;
                } else if name == "chart" || name == "cell" {
                    if let Some(chart) = current.take() {
                        if !chart.number.is_empty() && !chart.zip_url.is_empty() {
                            catalog.charts.push(chart);
                        }
                    }
                }
                field.clear();
            }
            Ok(Event::Text(e)) => {
                let value = quick_xml::escape::unescape(e.decode().unwrap_or_default().as_ref())
                    .unwrap_or_default()
                    .to_string();
                if in_header {
                    match field.as_str() {
                        "title" => catalog.title = value,
                        "date_created" => catalog.date_created = value,
                        _ => {}
                    }
                } else if let Some(chart) = current.as_mut() {
                    match field.as_str() {
                        "number" | "name" => chart.number = value,
                        "title" | "lname" => chart.title = value,
                        "format" => chart.format = value,
                        "zipfile_location" => chart.zip_url = value,
                        "zipfile_datetime_iso8601" => chart.zip_datetime_iso = value,
                        "zipfile_datetime" => chart.zip_datetime = value,
                        "ntm_edition_last_correction" => chart.ntm_edition = value,
                        _ => {}
                    }
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => return Err(anyhow!("reading chart catalogue: {e}")),
        }
    }
    if catalog.charts.is_empty() {
        bail!("no downloadable charts found in catalogue");
    }
    Ok(catalog)
}

/// `chartdldr_pi.dat` state: lower-cased chart number -> download epoch.
pub type ChartdldrState = BTreeMap<String, i64>;

pub fn read_state(path: &Path) -> ChartdldrState {
    let mut state = ChartdldrState::new();
    if let Ok(text) = std::fs::read_to_string(path) {
        for line in text.lines() {
            let mut parts = line.split_whitespace();
            if let (Some(key), Some(epoch)) = (parts.next(), parts.next()) {
                if let Ok(epoch) = epoch.parse::<i64>() {
                    state.insert(key.to_lowercase(), epoch);
                }
            }
        }
    }
    state
}

pub fn write_state(path: &Path, state: &ChartdldrState) -> Result<()> {
    let mut text = String::new();
    for (key, epoch) in state {
        text.push_str(&format!("{key} {epoch}\n"));
    }
    let tmp = path.with_extension("dat.tmp");
    std::fs::write(&tmp, text).with_context(|| format!("writing {}", tmp.display()))?;
    std::fs::rename(&tmp, path).with_context(|| format!("writing {}", path.display()))?;
    Ok(())
}

pub fn needs_download(chart: &CatalogChart, state: &ChartdldrState) -> bool {
    chart.epoch() > state.get(&chart.number.to_lowercase()).copied().unwrap_or(0)
}

pub use crate::catalog_sources::{chart_sources, DISABLED_CHART_SOURCES};
#[cfg(test)]
pub use crate::catalog_sources::{builtin_chart_sources, parse_chart_sources};

/// Catalogue XML files sitting in `BSB_ROOT` or one level below it
/// (per-source subfolders), e.g. downloaded by OpenCPN or saved by this
/// app's fetcher.
pub fn discover_local_catalogs(bsb_root: &Path) -> Vec<PathBuf> {
    fn scan(dir: &Path, found: &mut Vec<PathBuf>) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                let lower = name.to_lowercase();
                if path.is_file() && lower.ends_with(".xml") && lower.contains("catalog") {
                    found.push(path);
                }
            }
        }
    }
    let mut found = Vec::new();
    scan(bsb_root, &mut found);
    if let Ok(entries) = std::fs::read_dir(bsb_root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                scan(&path, &mut found);
            }
        }
    }
    found.sort();
    found
}

/// Fetch and parse a remote catalogue.
pub fn fetch_catalog(url: &str) -> Result<Catalog> {
    Ok(fetch_catalog_raw(url)?.0)
}

/// Fetch a remote catalogue, returning both the parsed form and the raw
/// XML (so callers can save it next to the downloaded charts, like
/// OpenCPN's plugin does, keeping the local copy fresh).
pub fn fetch_catalog_raw(url: &str) -> Result<(Catalog, String)> {
    let client = reqwest::blocking::Client::builder()
        .user_agent(crate::sources::user_agent())
        .build()?;
    let text = client
        .get(url)
        .send()
        .and_then(|r| r.error_for_status())
        .with_context(|| format!("fetching catalogue {url}"))?
        .text()
        .with_context(|| format!("reading catalogue {url}"))?;
    let catalog = parse_catalog(&text)?;
    Ok((catalog, text))
}

/// Save a fetched catalogue XML under `dest_root` using the URL's file
/// name (sanitised), returning the written path.
pub fn save_catalog_file(dest_root: &Path, url: &str, raw: &str) -> Result<PathBuf> {
    std::fs::create_dir_all(dest_root)?;
    let name = url
        .rsplit('/')
        .next()
        .unwrap_or("catalog.xml")
        .split('?')
        .next()
        .unwrap_or("catalog.xml");
    let safe: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' { c } else { '_' })
        .collect();
    let file_name = if safe.ends_with(".xml") && safe.len() > 4 { safe } else { "catalog.xml".to_string() };
    let path = dest_root.join(file_name);
    std::fs::write(&path, raw).with_context(|| format!("writing {}", path.display()))?;
    Ok(path)
}

#[derive(Debug, Default)]
pub struct DownloadOutcome {
    pub extracted: usize,
    pub skipped: usize,
    pub bytes: u64,
}

/// Download one catalogue zip and extract chart files into `bsb_root`.
/// Only chart-shaped entries (KAP/BSB + catalogue/docs) are extracted and
/// all entry paths are forced inside `bsb_root`. On success the
/// `chartdldr_pi.dat` state is updated like OpenCPN's plugin does.
pub fn download_chart(
    chart: &CatalogChart,
    bsb_root: &Path,
    cancel: &AtomicBool,
    progress: &dyn Fn(u64, Option<u64>),
) -> Result<DownloadOutcome> {
    std::fs::create_dir_all(bsb_root)?;
    let tmp_zip = bsb_root.join(format!(".chartdl-{}.zip.tmp", chart.number.to_lowercase()));
    let mut outcome = DownloadOutcome::default();
    let result = (|| {
        // Direct .mbtiles downloads (e.g. NOAA MBTiles catalogue) are a
        // single file, not a zip: stream them straight to their name.
        let url_path = chart.zip_url.split('?').next().unwrap_or("");
        if url_path.to_lowercase().ends_with(".mbtiles") {
            let client = reqwest::blocking::Client::builder()
                .user_agent(crate::sources::user_agent())
                .build()?;
            let mut response = client
                .get(&chart.zip_url)
                .send()
                .and_then(|r| r.error_for_status())
                .with_context(|| format!("downloading {}", chart.zip_url))?;
            let total = response.content_length();
            let raw_name = url_path.rsplit('/').next().unwrap_or("chart.mbtiles");
            let safe: String = raw_name
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' { c } else { '_' })
                .collect();
            let dest = bsb_root.join(if safe.to_lowercase().ends_with(".mbtiles") { safe } else { "chart.mbtiles".to_string() });
            let mut file = std::fs::File::create(&dest)?;
            let mut buf = [0u8; 64 * 1024];
            loop {
                if cancel.load(Ordering::Relaxed) {
                    bail!("download cancelled");
                }
                let n = response.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                file.write_all(&buf[..n])?;
                outcome.bytes += n as u64;
                progress(outcome.bytes, total);
            }
            outcome.extracted = 1;
            return Ok(());
        }
        let client = reqwest::blocking::Client::builder()
            .user_agent(crate::sources::user_agent())
            .build()?;
        let mut response = client
            .get(&chart.zip_url)
            .send()
            .and_then(|r| r.error_for_status())
            .with_context(|| format!("downloading {}", chart.zip_url))?;
        let total = response.content_length();
        let mut file = std::fs::File::create(&tmp_zip)?;
        let mut buf = [0u8; 64 * 1024];
        loop {
            if cancel.load(Ordering::Relaxed) {
                bail!("download cancelled");
            }
            let n = response.read(&mut buf)?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n])?;
            outcome.bytes += n as u64;
            progress(outcome.bytes, total);
        }
        drop(file);
        // .tar.xz archives (Brasil RNC, US Pilot, GSHHG/OSM basemaps):
        // stream-decompress and extract the same chart-shaped entries.
        let lower_url = url_path.to_lowercase();
        if lower_url.ends_with(".tar.xz") || lower_url.ends_with(".txz") {
            let file = std::fs::File::open(&tmp_zip)?;
            let mut archive = tar::Archive::new(xz2::read::XzDecoder::new(file));
            for entry in archive.entries()? {
                if cancel.load(Ordering::Relaxed) {
                    bail!("download cancelled");
                }
                let mut entry = entry?;
                let Some(rel) = entry
                    .path()
                    .ok()
                    .and_then(|p| safe_entry_path(&p.to_string_lossy()))
                else {
                    outcome.skipped += 1;
                    continue;
                };
                if !is_chart_file(&rel) {
                    outcome.skipped += 1;
                    continue;
                }
                let dest = bsb_root.join(&rel);
                if let Some(parent) = dest.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let mut out = std::fs::File::create(&dest)?;
                std::io::copy(&mut entry, &mut out)?;
                outcome.extracted += 1;
            }
            return Ok(());
        }
        let zip_file = std::fs::File::open(&tmp_zip)?;
        let mut archive = zip::ZipArchive::new(zip_file)
            .with_context(|| format!("opening downloaded zip for {}", chart.number))?;
        for i in 0..archive.len() {
            if cancel.load(Ordering::Relaxed) {
                bail!("download cancelled");
            }
            let mut entry = archive.by_index(i)?;
            let Some(rel) = safe_entry_path(entry.name()) else {
                outcome.skipped += 1;
                continue;
            };
            if !is_chart_file(&rel) {
                outcome.skipped += 1;
                continue;
            }
            let dest = bsb_root.join(&rel);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out = std::fs::File::create(&dest)?;
            std::io::copy(&mut entry, &mut out)?;
            outcome.extracted += 1;
        }
        Ok(())
    })();
    let _ = std::fs::remove_file(&tmp_zip);
    result?;
    let state_path = bsb_root.join("chartdldr_pi.dat");
    let mut state = read_state(&state_path);
    state.insert(chart.number.to_lowercase(), chart.epoch());
    write_state(&state_path, &state)?;
    Ok(outcome)
}

fn is_chart_file(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(str::to_lowercase)
            .as_deref(),
        Some(
            "kap" | "bsb" | "xml" | "dat" | "txt" | "pdf" | "000" | "031" | "mbtiles" | "shp"
            | "shx" | "dbf" | "prj" | "gshhg",
        )
    )
}

/// A zip entry path that is safe to extract under a destination root:
/// relative, no drive/root prefixes, no `..` escapes.
pub fn safe_entry_path(name: &str) -> Option<PathBuf> {
    let path = Path::new(name);
    if path.is_absolute() {
        return None;
    }
    let mut clean = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => clean.push(part),
            _ => return None,
        }
    }
    if clean.as_os_str().is_empty() {
        None
    } else {
        Some(clean)
    }
}

/// Days since 1970-01-01 for a civil date (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Parse `2023-06-16T10:59:00Z` (also date-only) into a Unix epoch.
pub fn iso_to_epoch(text: &str) -> Option<i64> {
    let text = text.trim();
    let date = text.split('T').next()?;
    let mut ymd = date.split('-');
    let year: i64 = ymd.next()?.parse().ok()?;
    let month: i64 = ymd.next()?.parse().ok()?;
    let day: i64 = ymd.next()?.parse().ok()?;
    let mut secs = days_from_civil(year, month, day) * 86400;
    if let Some(time) = text.split('T').nth(1) {
        let mut hms = time.trim_end_matches('Z').split(':');
        let h: i64 = hms.next()?.parse().ok()?;
        let m: i64 = hms.next().unwrap_or("0").parse().ok()?;
        let s: i64 = hms.next().unwrap_or("0").split('.').next()?.parse().ok()?;
        secs += h * 3600 + m * 60 + s;
    }
    Some(secs)
}

/// Parse compact `20230616_105900` into a Unix epoch.
pub fn compact_to_epoch(text: &str) -> Option<i64> {
    let (date, time) = text.trim().split_once('_')?;
    if date.len() != 8 {
        return None;
    }
    let year: i64 = date[0..4].parse().ok()?;
    let month: i64 = date[4..6].parse().ok()?;
    let day: i64 = date[6..8].parse().ok()?;
    let mut secs = days_from_civil(year, month, day) * 86400;
    if time.len() >= 6 {
        let h: i64 = time[0..2].parse().ok()?;
        let m: i64 = time[2..4].parse().ok()?;
        let s: i64 = time[4..6].parse().ok()?;
        secs += h * 3600 + m * 60 + s;
    }
    Some(secs)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<RncProductCatalogChartCatalogs><Header><title>New Zealand NZMariner RNC Charts</title><date_created>2023-06-22</date_created></Header>
    <chart><number>Base1</number><title>2023/24 Chart Base File 12/2023</title><format>Sailing Chart, International Chart</format><zipfile_location>https://example.invalid/BSB_Base.zip</zipfile_location><zipfile_datetime>20230616_105900</zipfile_datetime><zipfile_datetime_iso8601>2023-06-16T10:59:00Z</zipfile_datetime_iso8601><ntm_edition_last_correction>2023-12</ntm_edition_last_correction></chart>
    <!--<chart><number>Update</number><zipfile_location>https://example.invalid/U.zip</zipfile_location></chart>-->
    </RncProductCatalogChartCatalogs>"#;

    #[test]
    fn parses_catalogue_and_skips_commented_entries() {
        let catalog = parse_catalog(SAMPLE).unwrap();
        assert_eq!(catalog.title, "New Zealand NZMariner RNC Charts");
        assert_eq!(catalog.charts.len(), 1);
        let chart = &catalog.charts[0];
        assert_eq!(chart.number, "Base1");
        assert_eq!(chart.epoch(), 1686913140);
    }

    #[test]
    fn epoch_parsing_matches_known_values() {
        assert_eq!(iso_to_epoch("2023-06-16T10:59:00Z"), Some(1686913140));
        assert_eq!(compact_to_epoch("20230616_105900"), Some(1686913140));
        assert_eq!(iso_to_epoch("1970-01-01"), Some(0));
    }

    #[test]
    fn state_roundtrip_and_need_logic() {
        let mut state = ChartdldrState::new();
        state.insert("base1".into(), 1686913140);
        let dir = std::env::temp_dir().join("sas-planet-catalog-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("chartdldr_pi.dat");
        write_state(&path, &state).unwrap();
        let back = read_state(&path);
        assert_eq!(back.get("base1"), Some(&1686913140));
        let catalog = parse_catalog(SAMPLE).unwrap();
        assert!(!needs_download(&catalog.charts[0], &back));
        let mut newer = catalog.charts[0].clone();
        newer.zip_datetime_iso = "2024-03-25T00:00:00Z".into();
        assert!(needs_download(&newer, &back));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_opencpn_chart_sources_keeping_only_rnc() {
        let text = r#"<ChartCatalog><sections><section><name>ChartCatalogs</name><catalogs>
        <catalog><name>New Zealand RNC Nautical Charts</name><type>RNC</type><location>https://example.invalid/NZ_RNC_Catalog.xml</location><dir>{USERDATA}/RNC/NZ</dir></catalog>
        <catalog><name>All</name><type>ENC</type><location>https://example.invalid/ENCProdCat.xml</location><dir>{USERDATA}/ENC/US</dir></catalog>
        <catalog><name>All GSHHG basemaps</name><type>GSHHG</type><location>https://example.invalid/GSHHG_Catalog.xml</location><dir>{USERDATA}/GSHHG</dir></catalog>
        </catalogs></section></sections></ChartCatalog>"#;
        let sources = parse_chart_sources(text);
        assert_eq!(sources.len(), 3);
        assert_eq!(sources[0].name, "New Zealand RNC Nautical Charts");
        assert_eq!(sources[0].dest_subdir, "NZ");
        assert_eq!(sources[1].kind, "ENC");
        assert_eq!(sources[2].kind, "GSHHG");
        assert!(builtin_chart_sources().iter().any(|s| s.location.contains("NZ_RNC_Catalog")));
        assert!(builtin_chart_sources().iter().any(|s| s.kind == "ENC"));
    }

    /// Builder release check (manual, needs network): every enabled
    /// source's catalogue must fetch and parse, and its first chart zip
    /// must be reachable. Fix or disable (with a note in
    /// DISABLED_CHART_SOURCES + WISHLIST.md) any source that fails here.
    #[test]
    #[ignore = "live catalogue validation — run manually before a release"]
    fn live_catalogues_fetch_and_parse() {
        // The remote sources list must cover every built-in source, so
        // "Update sources list" never loses a publisher we ship.
        let remote = crate::catalog_sources::fetch_and_save_sources_list()
            .expect("remote sources list must fetch and parse");
        for src in crate::catalog_sources::builtin_chart_sources() {
            assert!(
                remote.iter().any(|r| r.location == src.location),
                "remote sources list is missing built-in {} ({})",
                src.name,
                src.location
            );
        }
        let client = reqwest::blocking::Client::builder()
            .user_agent(crate::sources::user_agent())
            .build()
            .unwrap();
        for src in chart_sources() {
            let catalog = fetch_catalog(&src.location)
                .unwrap_or_else(|e| panic!("{}: catalogue fetch failed: {e:#}", src.name));
            assert!(!catalog.charts.is_empty(), "{}: no charts", src.name);
            let first = &catalog.charts[0];
            let status = client.head(&first.zip_url).send().unwrap_or_else(|e| {
                panic!("{}: zip HEAD {} failed: {e}", src.name, first.zip_url)
            });
            assert!(
                status.status().is_success() || status.status() == reqwest::StatusCode::FORBIDDEN,
                "{}: zip {} returned {}",
                src.name,
                first.zip_url,
                status.status()
            );
            eprintln!("OK {}: {} charts, first zip reachable", src.name, catalog.charts.len());
        }
    }

    #[test]
    fn save_catalog_file_sanitises_name() {
        let dir = std::env::temp_dir().join("sas-planet-catalog-save-test");
        let _ = std::fs::remove_dir_all(&dir);
        let path = save_catalog_file(&dir, "https://example.invalid/a/NZ_RNC_Catalog.xml?x=1", "<x/>").unwrap();
        assert_eq!(path.file_name().unwrap(), "NZ_RNC_Catalog.xml");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "<x/>");
        let path = save_catalog_file(&dir, "https://example.invalid/../evil", "<x/>").unwrap();
        assert_eq!(path.parent().unwrap(), dir.as_path());
        assert!(path.file_name().unwrap().to_string_lossy().ends_with(".xml"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unsafe_zip_paths_are_rejected() {
        assert!(safe_entry_path("../escape.KAP").is_none());
        assert!(safe_entry_path("/absolute.KAP").is_none());
        assert!(safe_entry_path("NZ4634/../NZ463401.KAP").is_none());
        assert_eq!(
            safe_entry_path("NZ4634/NZ463401.KAP"),
            Some(PathBuf::from("NZ4634/NZ463401.KAP"))
        );
    }
}
