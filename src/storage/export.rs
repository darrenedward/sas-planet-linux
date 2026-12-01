use crate::geo::TileId;
use crate::map::selection::Selection;
use crate::sources::SourceDef;
use crate::storage::mbtiles::Mbtiles;
use anyhow::{bail, Context, Result};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Progress of an export running on a worker thread.
#[derive(Debug, Default)]
pub struct ExportProgress {
    pub written: AtomicU64,
    pub bytes: AtomicU64,
    pub cancel: AtomicBool,
    pub done: AtomicBool,
    pub error: Mutex<Option<String>>,
}

pub struct ExportRequest {
    pub cache_path: PathBuf,
    pub source: SourceDef,
    pub selection: Selection,
    /// Zoom levels to include, in any order.
    pub zooms: Vec<u8>,
    pub out_path: PathBuf,
    /// Name the user typed, e.g. "Cook Strait".
    pub title: String,
}

/// SAS.Planet's export naming: `Title.Source Name.Z12-Z22.mbtiles`.
pub fn default_file_name(title: &str, source: &SourceDef, zooms: &[u8]) -> String {
    let (z_min, z_max) = (zooms.iter().min().copied().unwrap_or(1), zooms.iter().max().copied().unwrap_or(1));
    let clean: String = title
        .trim()
        .chars()
        .map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c })
        .collect();
    let title = if clean.is_empty() { "Export" } else { &clean[..] };
    format!("{title}.{}.Z{z_min}-Z{z_max}.mbtiles", source.name)
}

/// Spawns the export and returns its shared progress.
pub fn spawn(req: ExportRequest) -> Result<Arc<ExportProgress>> {
    let progress = Arc::new(ExportProgress::default());
    let p = progress.clone();
    std::thread::Builder::new()
        .name("mbtiles-export".into())
        .spawn(move || {
            if let Err(e) = run(&req, &p) {
                *p.error.lock().unwrap_or_else(|e| e.into_inner()) = Some(format!("{e:#}"));
            }
            p.done.store(true, Ordering::SeqCst);
        })?;
    Ok(progress)
}

fn run(req: &ExportRequest, p: &ExportProgress) -> Result<()> {
    let cache = Mbtiles::open(&req.cache_path, false)
        .with_context(|| format!("opening cache {}", req.cache_path.display()))?;
    if let Some(parent) = req.out_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if req.out_path.exists() {
        std::fs::remove_file(&req.out_path).with_context(|| format!("replacing {}", req.out_path.display()))?;
    }
    let out = Mbtiles::open(&req.out_path, true)?;
    let mut bounds: Option<[f64; 4]> = None;
    let mut zooms: Option<(u8, u8)> = None;
    let mut format: Option<&'static str> = None;
    for z in req.zooms.iter().copied().collect::<std::collections::BTreeSet<u8>>() {
        if p.cancel.load(Ordering::SeqCst) {
            break;
        }
        let (x0, y0, x1, y1) = req.selection.bounds().tile_range(z);
        let row_lo = TileId::new(z, 0, y1).tms_row() as i64;
        let row_hi = TileId::new(z, 0, y0).tms_row() as i64;
        cache.for_tiles_in_range(z, x0 as i64, x1 as i64, row_lo, row_hi, |tile, data| {
            if p.cancel.load(Ordering::SeqCst) {
                return Ok(());
            }
            if !req.selection.contains_tile(tile) {
                return Ok(());
            }
            out.put_tile(tile, data)?;
            if format.is_none() {
                format = Some(sniff_format(data));
            }
            zooms = Some(match zooms {
                Some((lo, hi)) => (lo.min(z), hi.max(z)),
                None => (z, z),
            });
            let (nw, se) = crate::geo::mercator::tile_bounds(tile);
            bounds = Some(match bounds {
                None => [nw.lon, se.lat, se.lon, nw.lat],
                Some(b) => [b[0].min(nw.lon), b[1].min(se.lat), b[2].max(se.lon), b[3].max(nw.lat)],
            });
            p.written.fetch_add(1, Ordering::SeqCst);
            p.bytes.fetch_add(data.len() as u64, Ordering::SeqCst);
            Ok(())
        })?;
    }
    let Some([minx, miny, maxx, maxy]) = bounds else {
        drop(out);
        let _ = std::fs::remove_file(&req.out_path);
        bail!("no cached tiles for this selection and zoom range; download it first");
    };
    let (z_min, z_max) = zooms.unwrap_or((req.zooms.iter().min().copied().unwrap_or(1), req.zooms.iter().max().copied().unwrap_or(1)));
    let center = crate::geo::LonLat::new((minx + maxx) / 2.0, (miny + maxy) / 2.0);
    out.set_metadata("name", &format!("{}.{}.Z{z_min}-Z{z_max}", req.title, req.source.name))?;
    out.set_metadata("format", format.unwrap_or("png"))?;
    out.set_metadata("bounds", &format!("{minx:.8},{miny:.8},{maxx:.8},{maxy:.8}"))?;
    out.set_metadata("center", &format!("{:.8},{:.8},{}", center.lon, center.lat, z_min))?;
    out.set_metadata("minzoom", &z_min.to_string())?;
    out.set_metadata("maxzoom", &z_max.to_string())?;
    out.set_metadata("type", if req.source.overlay { "overlay" } else { "baselayer" })?;
    out.set_metadata("version", "1.3")?;
    out.set_metadata("scheme", "tms")?;
    out.set_metadata("attribution", &req.source.credit)?;
    out.set_metadata("description", &format!("Exported by sas-planet-rs from {}", req.source.name))?;
    out.vacuum()?;
    Ok(())
}

fn sniff_format(data: &[u8]) -> &'static str {
    if data.starts_with(&[0x89, b'P', b'N', b'G']) {
        "png"
    } else if data.starts_with(&[0xFF, 0xD8]) {
        "jpg"
    } else if data.starts_with(b"RIFF") {
        "webp"
    } else {
        "png"
    }
}

/// Human-readable byte counts.
pub fn format_bytes(bytes: u64) -> String {
    match bytes {
        b if b >= 1 << 30 => format!("{:.2} GB", b as f64 / (1u64 << 30) as f64),
        b if b >= 1 << 20 => format!("{:.2} MB", b as f64 / (1u64 << 20) as f64),
        b if b >= 1 << 10 => format!("{:.1} KB", b as f64 / (1u64 << 10) as f64),
        b => format!("{b} B"),
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::{builtin_sources, downloader::Downloader, ModeSwitch};
    use std::sync::atomic::Ordering;

    /// Real network: pulls a few ESRI tiles through the downloader, exports
    /// them, and checks the MBTiles a chart plotter would read.
    #[test]
    #[ignore = "needs network access"]
    fn download_then_export_round_trip() {
        let dir = std::env::temp_dir().join(format!("sas-export-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("cache")).unwrap();
        let sources = std::sync::Arc::new(builtin_sources(Default::default()));
        let idx = sources.iter().position(|s| s.id == "esri_imagery").unwrap();
        let dl = Downloader::spawn(sources.clone(), &dir.join("cache"), 2, ModeSwitch::default()).unwrap();
        let sel = Selection::new(176.20, -40.94, 176.22, -40.92);
        let tiles: Vec<TileId> = {
            let mut v = Vec::new();
            for z in 13..=14u8 {
                let (x0, y0, x1, y1) = sel.tile_range(z);
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        v.push(TileId::new(z, x, y));
                    }
                }
            }
            v
        };
        for t in &tiles {
            dl.requests.send(crate::sources::downloader::TileRequest {
                source: idx,
                tile: *t,
                generation: 0,
            }).unwrap();
        }
        let mut ok = 0;
        for _ in 0..tiles.len() {
            let resp = dl.responses.recv_timeout(std::time::Duration::from_secs(30)).expect("downloader response");
            if resp.result.is_ok() {
                ok += 1;
            }
        }
        assert!(ok >= tiles.len() - 1, "only {ok} of {} tiles downloaded", tiles.len());
        drop(dl);

        let out = dir.join("Castle Point.ArcGIS.Imagery.Z13-Z14.mbtiles");
        let req = ExportRequest {
            cache_path: dir.join("cache").join("esri_imagery.mbtiles"),
            source: sources[idx].clone(),
            selection: sel,
            zooms: vec![13, 14],
            out_path: out.clone(),
            title: "Castle Point".into(),
        };
        let progress = spawn(req).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while !progress.done.load(Ordering::SeqCst) && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(progress.error.lock().unwrap().is_none(), "{:?}", progress.error.lock().unwrap());
        assert_eq!(progress.written.load(Ordering::SeqCst), ok as u64);

        let db = Mbtiles::open(&out, false).unwrap();
        let meta = db.metadata().unwrap();
        assert_eq!(meta["format"], "jpg");
        assert_eq!(meta["scheme"], "tms");
        assert_eq!(meta["minzoom"], "13");
        assert_eq!(meta["maxzoom"], "14");
        assert_eq!(meta["type"], "baselayer");
        assert!(meta["name"].starts_with("Castle Point.ArcGIS.Imagery.Z13-Z14"));
        let b: Vec<f64> = meta["bounds"].split(',').map(|v| v.parse().unwrap()).collect();
        assert!(b[0] >= 176.0 && b[2] <= 176.4 && b[1] >= -41.2 && b[3] <= -40.8, "{b:?}");
        assert_eq!(db.zoom_range().unwrap(), Some((13, 14)));
        let sample = db.get_tile(tiles[tiles.len() - 1]).unwrap().unwrap();
        assert!(sample.starts_with(&[0xFF, 0xD8]), "tile is not JPEG");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_names_follow_sas_planet() {
        let sources = builtin_sources(Default::default());
        let n = sources.iter().find(|s| s.id == "navionics_sonar").unwrap();
        assert_eq!(default_file_name("Cook Strait", n, &[12, 22]), "Cook Strait.Navionics SonarChart.Z12-Z22.mbtiles");
        assert_eq!(default_file_name("a/b:c", n, &[1, 2]), "a_b_c.Navionics SonarChart.Z1-Z2.mbtiles");
        assert_eq!(default_file_name("X", n, &[14]), "X.Navionics SonarChart.Z14-Z14.mbtiles");
        assert_eq!(format_bytes(1536), "1.5 KB");
    }
}
