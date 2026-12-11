//! Live source audit (builder tool, not part of normal tests).
//!
//! Run with:
//! `SAS_PLANET_MAPS_DIR=~/Charts/.../Maps cargo test live_sources -- --ignored --nocapture`
//!
//! Tries one real tile per source at a few representative locations and
//! checks the response decodes as an image. Prints a PASS/FAIL line per
//! source and writes a TSV report. Fails the test if any *enabled*
//! source (not in `DISABLED_SOURCES`) does not work, so a release cannot
//! ship broken sources unnoticed. URLs/tokens are never printed.

use super::{builtin_sources, is_disabled_source, navionics, url::Keys, SourceDef, SourceKind};
use crate::geo::mercator::lonlat_to_world;
use crate::geo::{LonLat, TileId};
use std::io::Read;
use std::time::Duration;

const COORDS: [(f64, f64); 14] = [
    (176.9, -39.5),   // Napier, NZ
    (13.405, 52.52),  // Berlin
    (-122.42, 37.77), // San Francisco
    (37.62, 55.76),   // Moscow
    (104.28, 52.29),  // Irkutsk
    (86.08, 55.35),   // Kemerovo
    (47.25, 56.14),   // Cheboksary
    (51.92, 47.12),   // Atyrau
    (53.21, 56.85),   // Izhevsk
    (55.99, 54.74),   // Ufa
    (23.51, 49.35),   // Drogobych
    (30.52, 50.45),   // Kyiv
    (82.0, 45.0),     // Dzungaria
    (49.87, 40.41),   // Baku
];

fn tile_at(lon: f64, lat: f64, z: u8) -> TileId {
    let w = lonlat_to_world(LonLat::new(lon, lat), z);
    TileId::new(
        z,
        ((w.0 / 256.0) as u32).min(TileId::max_index(z)),
        ((w.1 / 256.0) as u32).min(TileId::max_index(z)),
    )
}

/// True when sampled pixels across the tile are all the same colour.
fn is_blank(image: &eframe::egui::ColorImage) -> bool {
    let [w, h] = image.size;
    if w == 0 || h == 0 {
        return true;
    }
    let first = image[(0, 0)];
    let mut y = 0;
    while y < h {
        let mut x = 0;
        while x < w {
            if image[(x, y)] != first {
                return false;
            }
            x += 16;
        }
        y += 16;
    }
    true
}

fn check_source(
    client: &reqwest::blocking::Client,
    def: &SourceDef,
    keys: &Keys,
) -> (bool, String) {
    let z = def.max_zoom.min(10).max(1);
    let mut last_detail = String::new();
    // Regional sources are probed in their coverage area first.
    let mut probes: Vec<(f64, f64)> = Vec::with_capacity(COORDS.len() + 1);
    if let Some(cov) = super::coverage::coverage_for(&def.id) {
        probes.push(((cov.west + cov.east) / 2.0, (cov.south + cov.north) / 2.0));
    }
    probes.extend(COORDS);
    for &(lon, lat) in &probes {
        let tile = tile_at(lon, lat, z);
        let url = match super::url::tile_url(def, tile, keys) {
            Ok(u) => u,
            Err(e) => {
                last_detail = format!("no URL: {e:#}");
                continue;
            }
        };
        let mut request = client.get(&url);
        for (name, value) in super::url::headers_for(def, keys) {
            request = request.header(name, value);
        }
        let mut response = match request.send() {
            Ok(r) => r,
            Err(e) => {
                last_detail = format!("request error: {e}");
                continue;
            }
        };
        let status = response.status();
        if !status.is_success() {
            // The MCV test source needs a user-supplied token; without
            // one a 401 is expected and is not a dead source.
            if def.id == "navionics_mcv_test"
                && status == reqwest::StatusCode::UNAUTHORIZED
                && keys.navionics_mcv_token.is_none()
            {
                return (true, "skipped: needs SAS_PLANET_NAVIONICS_MCV_TOKEN".to_string());
            }
            last_detail = format!("HTTP {status} at z{z}");
            continue;
        }
        let mut bytes = Vec::new();
        if let Err(e) = response.by_ref().take(2_000_000).read_to_end(&mut bytes) {
            last_detail = format!("read error: {e}");
            continue;
        }
        if bytes.is_empty() {
            last_detail = "empty body".to_string();
            continue;
        }
        let decoded = if matches!(def.kind, SourceKind::VectorMap { .. }) {
            crate::map::vector::decode_vector_tile(&bytes, z)
        } else {
            crate::map::decode::decode_tile(&bytes)
        };
        match decoded {
            Ok(image) => {
                // A blank (single-colour) base-map tile means dead service
                // or a regional source outside its coverage — not working.
                // Overlays are exempt: transparent blank tiles are legit.
                if !def.overlay && is_blank(&image) {
                    last_detail = format!("blank tile at z{z} ({lon}, {lat})");
                    continue;
                }
                return (true, format!("HTTP 200, {} bytes at z{z}", bytes.len()));
            }
            Err(e) => return (false, format!("decode failed: {e:#}")),
        }
    }
    (false, last_detail)
}

#[test]
#[ignore = "live source audit — run manually before a release"]
fn live_sources_report() {
    let mut sources = builtin_sources(Default::default());
    let builtin_count = sources.len();
    if let Ok(dir) = std::env::var("SAS_PLANET_MAPS_DIR") {
        let (extra, skipped) = super::url::templates_from_dir(std::path::Path::new(&dir));
        eprintln!("zmp templates from {dir}: {} loaded, {skipped} skipped", extra.len());
        let existing: std::collections::HashSet<String> =
            sources.iter().map(|s| s.id.clone()).collect();
        sources.extend(extra.into_iter().filter(|s| !existing.contains(&s.id)));
    } else {
        eprintln!("SAS_PLANET_MAPS_DIR not set — auditing built-in sources only");
    }

    // Shared per-kind keys, resolved once like the downloader does.
    let mut keys = Keys::default();
    match navionics::TokenManager::default().get() {
        Ok(creds) => keys.navionics = Some(creds),
        Err(e) => eprintln!("navionics tokens unavailable: {e:#}"),
    }
    keys.google_version = super::google::VersionManager::default().get();
    keys.navionics_mcv_token = super::navionics_mcv::token_from_env();

    let client = reqwest::blocking::Client::builder()
        .user_agent(super::user_agent())
        .timeout(Duration::from_secs(20))
        .build()
        .unwrap();

    // 8 scoped workers over partitioned indices.
    let sources = &sources;
    let results: Vec<(String, String, bool, String)> = std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for worker in 0..8 {
            let client = &client;
            let keys = &keys;
            handles.push(scope.spawn(move || {
                let mut out = Vec::new();
                let mut i = worker;
                while i < sources.len() {
                    let def = &sources[i];
                    let (ok, detail) = check_source(client, def, keys);
                    out.push((def.id.clone(), def.name.clone(), ok, detail));
                    i += 8;
                }
                out
            }));
        }
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect::<Vec<_>>()
    });

    let mut failures: Vec<String> = Vec::new();
    let mut report = format!("id\tname\tstatus\tdetail\n");
    let mut sorted = results;
    sorted.sort();
    for (id, name, ok, detail) in &sorted {
        let status = if *ok { "PASS" } else { "FAIL" };
        eprintln!("{status} {id} ({name}): {detail}");
        report.push_str(&format!("{id}\t{name}\t{status}\t{detail}\n"));
        if !ok && !is_disabled_source(id) {
            failures.push(format!("{id} ({name}): {detail}"));
        }
    }
    let report_path = std::env::var("SAS_PLANET_LIVE_REPORT")
        .unwrap_or_else(|_| "/tmp/sas-planet-live-sources.tsv".to_string());
    let _ = std::fs::write(&report_path, &report);
    eprintln!(
        "audited {} built-in + {} zmp sources, {} enabled failures; report: {report_path}",
        builtin_count,
        sources.len() - builtin_count,
        failures.len()
    );
    assert!(failures.is_empty(), "enabled sources failing live check:\n{}", failures.join("\n"));
}
