//! KAP (BSB raster chart) import: convert a folder of KAP charts into
//! one MBTiles pack that registers as a Local Maps source.
//!
//! The BSB decoding/warping step shells out to python3 + GDAL (`osgeo`)
//! when available — the same library OpenCPN/GDAL uses to read BSB —
//! producing a Web-Mercator PNG per chart. Tile slicing, the zoom
//! pyramid, and MBTiles writing are done natively here. A pure-Rust
//! BSB decoder can replace the GDAL step later (see WISHLIST.md).

use crate::geo::{mercator, LonLat, TileId};
use anyhow::{bail, Context, Result};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub const WORLD_METRES: f64 = 40_075_016.68557849;

const PYTHON_SCRIPT: &str = r#"
import sys, json
from osgeo import gdal
gdal.UseExceptions()
src, out_png, out_json = sys.argv[1], sys.argv[2], sys.argv[3]
ds = gdal.Open(src)
if ds is None:
    sys.exit(2)
src_gt = ds.GetGeoTransform()
warped = gdal.Warp('', ds, dstSRS='EPSG:3857', format='MEM')
if warped is None:
    sys.exit(3)
out = gdal.Translate(out_png, warped, format='PNG')
if out is None:
    sys.exit(4)
gt = warped.GetGeoTransform()
meta = {
  "width": warped.RasterXSize,
  "height": warped.RasterYSize,
  "gt": list(gt),
  "src_dx": abs(src_gt[1]),
}
with open(out_json, 'w') as f:
    json.dump(meta, f)
"#;

/// Is python3 with GDAL (`osgeo`) available?
pub fn gdal_python_available() -> bool {
    std::process::Command::new("python3")
        .args(["-c", "from osgeo import gdal"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// URL/file-safe slug for a source id, e.g. "New Zealand Hydrographic
/// Charts" -> "new-zealand-hydrographic-charts".
pub fn slugify(name: &str) -> String {
    let mut slug = String::new();
    let mut last_dash = false;
    for ch in name.to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
            last_dash = false;
        } else if !last_dash && !slug.is_empty() {
            slug.push('-');
            last_dash = true;
        }
    }
    let slug = slug.trim_matches('-').to_string();
    if slug.is_empty() { "local-hydrographic".to_string() } else { slug }
}

/// EPSG:3857 metres to lon/lat.
pub fn metres_to_lonlat(x: f64, y: f64) -> LonLat {
    let lon = x / WORLD_METRES * 360.0;
    // EPSG:3857 y grows northward from the equator, so the inverse
    // Mercator latitude is atan(sinh(2π·y/world)) — sign follows y.
    let lat = (std::f64::consts::PI * 2.0 * y / WORLD_METRES)
        .sinh()
        .atan()
        .to_degrees();
    LonLat::new(lon, lat)
}

/// Tile range (x0, x1, y0, y1 inclusive) covering a lon/lat bounds at zoom z.
pub fn tile_range(west: f64, south: f64, east: f64, north: f64, z: u8) -> (u32, u32, u32, u32) {
    let (x0w, y0w) = mercator::lonlat_to_world(LonLat::new(west, north), z);
    let (x1w, y1w) = mercator::lonlat_to_world(LonLat::new(east, south), z);
    let max = TileId::max_index(z);
    let tx0 = ((x0w / 256.0).floor() as i64).clamp(0, max as i64) as u32;
    let tx1 = ((x1w / 256.0).floor() as i64).clamp(0, max as i64) as u32;
    let ty0 = ((y0w / 256.0).floor() as i64).clamp(0, max as i64) as u32;
    let ty1 = ((y1w / 256.0).floor() as i64).clamp(0, max as i64) as u32;
    (tx0, tx1, ty0, ty1)
}

/// Native tile zoom for a source resolution (metres/pixel) at a latitude:
/// the zoom whose Web-Mercator resolution is closest to (not finer than
/// much beyond) the source.
pub fn native_zoom(src_dx: f64, lat: f64) -> u8 {
    if src_dx <= 0.0 {
        return 14;
    }
    let mut z = 0u8;
    while z < 20 && mercator::metres_per_pixel(lat, z) > src_dx {
        z += 1;
    }
    z.clamp(5, 20)
}

/// Pixel extent (min_x, min_y, max_x, max_y) covered by the BSB REF
/// reference-point grid in a KAP header. The grid spans the chart area
/// inside the neatline, inset from the raster edges by the margins —
/// OpenCPN derives its chart region from these points, and so do we
/// when trimming quads (see `kap_render`).
pub fn ref_pixel_extent(path: &Path) -> Option<(f64, f64, f64, f64)> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).ok()?;
    let mut buf = vec![0u8; 262_144];
    let n = f.read(&mut buf).ok()?;
    let text = String::from_utf8_lossy(&buf[..n]);
    let mut extent: Option<(f64, f64, f64, f64)> = None;
    for line in text.lines() {
        let Some(rest) = line.trim().strip_prefix("REF/") else { continue };
        let fields: Vec<&str> = rest.split(',').collect();
        if fields.len() < 5 {
            continue;
        }
        let (Ok(x), Ok(y)) = (fields[1].trim().parse::<f64>(), fields[2].trim().parse::<f64>()) else {
            continue;
        };
        extent = Some(match extent {
            None => (x, y, x, y),
            Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
        });
    }
    extent
}

pub fn collect_kap_files(folder: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    fn visit(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
        if depth > 6 {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                visit(&path, out, depth + 1);
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("kap"))
            {
                out.push(path);
            }
        }
    }
    visit(folder, &mut out, 0);
    out.sort();
    out
}

fn collect_kaps(folder: &Path) -> Result<Vec<PathBuf>> {
    let out = collect_kap_files(folder);
    if out.is_empty() {
        bail!("no .KAP charts found under {}", folder.display());
    }
    Ok(out)
}

struct WarpedMeta {
    width: u32,
    height: u32,
    gt: [f64; 6],
    src_dx: f64,
}

fn warp_one(
    script: &Path,
    kap: &Path,
    workdir: &Path,
    stem: &str,
) -> Result<(image::DynamicImage, WarpedMeta)> {
    let png = workdir.join(format!("{stem}.png"));
    let json = workdir.join(format!("{stem}.json"));
    let status = std::process::Command::new("python3")
        .arg(script)
        .arg(kap)
        .arg(&png)
        .arg(&json)
        .status()
        .context("running python3/GDAL converter")?;
    if !status.success() {
        bail!("GDAL conversion failed for {} (exit {status})", kap.display());
    }
    let meta_text = std::fs::read_to_string(&json)?;
    let v: serde_json::Value = serde_json::from_str(&meta_text)?;
    let gt_arr = v["gt"].as_array().context("missing geotransform in converter output")?;
    let mut gt = [0.0; 6];
    for (i, n) in gt_arr.iter().enumerate().take(6) {
        gt[i] = n.as_f64().unwrap_or(0.0);
    }
    let meta = WarpedMeta {
        width: v["width"].as_u64().unwrap_or(0) as u32,
        height: v["height"].as_u64().unwrap_or(0) as u32,
        gt,
        src_dx: v["src_dx"].as_f64().unwrap_or(1.0),
    };
    let image = image::open(&png)
        .with_context(|| format!("decoding converted chart {}", png.display()))?;
    Ok((image, meta))
}

/// Convert a folder of KAP charts into one MBTiles pack at `out_path`.
/// `progress(done, total, current_name)` is called per chart.
pub fn convert_set(
    folder: &Path,
    out_path: &Path,
    display_name: &str,
    cancel: &AtomicBool,
    progress: &dyn Fn(usize, usize, &str),
) -> Result<(usize, usize)> {
    if !gdal_python_available() {
        bail!(
            "python3 with GDAL (osgeo) not found. On Debian/Ubuntu install it with: \
             sudo apt install python3-gdal"
        );
    }
    let kaps = collect_kaps(folder)?;
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let workdir = std::env::temp_dir().join(format!(
        "sas-planet-kap-import-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&workdir)?;
    let script = workdir.join("convert_one.py");
    std::fs::write(&script, PYTHON_SCRIPT)?;

    let result = (|| {
        let db = crate::storage::mbtiles::Mbtiles::open(out_path, true)?;
        let total = kaps.len();
        let mut tiles_written = 0usize;
        let mut min_zoom = u8::MAX;
        let mut max_zoom = 0u8;
        let mut bounds: Option<(f64, f64, f64, f64)> = None; // w,s,e,n lon/lat
        for (i, kap) in kaps.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                bail!("import cancelled");
            }
            let stem = kap
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("chart")
                .to_string();
            progress(i + 1, total, &stem);
            let (mut image, meta) = warp_one(&script, kap, &workdir, &stem)?;
            let gt = meta.gt;
            let minx = gt[0];
            let maxx = gt[0] + gt[1] * meta.width as f64;
            let maxy = gt[3];
            let miny = gt[3] + gt[5] * meta.height as f64;
            let nw = metres_to_lonlat(minx, maxy);
            let se = metres_to_lonlat(maxx, miny);
            let (west, east) = (nw.lon.min(se.lon), nw.lon.max(se.lon));
            let (south, north) = (se.lat.min(nw.lat), se.lat.max(nw.lat));
            bounds = Some(match bounds {
                None => (west, south, east, north),
                Some((w, s, e, n)) => (w.min(west), s.min(south), e.max(east), n.max(north)),
            });
            let centre_lat = (north + south) / 2.0;
            let native = native_zoom(meta.src_dx, centre_lat);
            let z_lo = native.saturating_sub(4).max(5);
            min_zoom = min_zoom.min(z_lo);
            max_zoom = max_zoom.max(native);
            for z in z_lo..=native {
                let (tx0, tx1, ty0, ty1) = tile_range(west, south, east, north, z);
                let ts = WORLD_METRES / (1u64 << z) as f64;
                for ty in ty0..=ty1 {
                    for tx in tx0..=tx1 {
                        if cancel.load(Ordering::Relaxed) {
                            bail!("import cancelled");
                        }
                        let tile_minx = -WORLD_METRES / 2.0 + tx as f64 * ts;
                        let tile_maxy = WORLD_METRES / 2.0 - ty as f64 * ts;
                        let px0 = ((tile_minx - gt[0]) / gt[1]).floor();
                        let px1 = ((tile_minx + ts - gt[0]) / gt[1]).ceil();
                        let py0 = ((tile_maxy - gt[3]) / gt[5]).floor();
                        let py1 = ((tile_maxy - ts - gt[3]) / gt[5]).ceil();
                        let (cx0, cx1) = (px0.max(0.0), px1.min(meta.width as f64));
                        let (cy0, cy1) = (py0.min(py1).max(0.0), py0.max(py1).min(meta.height as f64));
                        if cx1 <= cx0 || cy1 <= cy0 {
                            continue;
                        }
                        let cropped = image.crop(
                            cx0 as u32,
                            cy0 as u32,
                            (cx1 - cx0) as u32,
                            (cy1 - cy0) as u32,
                        );
                        let tile_img = if cropped.width() == 256 && cropped.height() == 256 {
                            cropped
                        } else {
                            cropped.resize_exact(
                                256,
                                256,
                                image::imageops::FilterType::Triangle,
                            )
                        };
                        let mut buf = Cursor::new(Vec::new());
                        tile_img.write_to(&mut buf, image::ImageFormat::Png)?;
                        db.put_tile(TileId::new(z, tx, ty), &buf.into_inner())?;
                        tiles_written += 1;
                    }
                }
            }
        }
        db.set_metadata("name", display_name)?;
        db.set_metadata("format", "png")?;
        if let Some((w, s, e, n)) = bounds {
            db.set_metadata("bounds", &format!("{w},{s},{e},{n}"))?;
        }
        db.set_metadata("minzoom", &min_zoom.to_string())?;
        db.set_metadata("maxzoom", &max_zoom.to_string())?;
        db.set_metadata("scheme", "tms")?;
        Ok((tiles_written, total))
    })();
    let _ = std::fs::remove_dir_all(&workdir);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metres_to_lonlat_known_values() {
        let origin = metres_to_lonlat(0.0, 0.0);
        assert!(origin.lon.abs() < 1e-9 && origin.lat.abs() < 1e-9);
        let east = metres_to_lonlat(WORLD_METRES / 2.0, 0.0);
        assert!((east.lon - 180.0).abs() < 1e-9);
        // Round-trip via the standard forward Web-Mercator formulas.
        let (lon, lat): (f64, f64) = (174.84, -41.29);
        let x = lon / 360.0 * WORLD_METRES;
        let y = (std::f64::consts::PI / 4.0 + lat.to_radians() / 2.0)
            .tan()
            .ln()
            * WORLD_METRES
            / (2.0 * std::f64::consts::PI);
        let ll = metres_to_lonlat(x, y);
        assert!((ll.lon - lon).abs() < 1e-6, "lon {}", ll.lon);
        assert!((ll.lat - lat).abs() < 1e-6, "lat {}", ll.lat);
    }

    #[test]
    fn tile_range_and_native_zoom() {
        let (x0, x1, y0, y1) = tile_range(174.8, -41.37, 174.96, -41.29, 14);
        assert!(x1 >= x0 && y1 >= y0 && (x1 - x0) <= 10 && (y1 - y0) <= 8);
        assert_eq!(x0, 16147); // floor((174.8+180)/360 * 16384)
        // 1.25 m/px at Wellington latitude lands around zoom 16.
        let z = native_zoom(1.25, -41.3);
        assert!((15..=18).contains(&z), "native zoom {z}");
        assert_eq!(slugify("New Zealand Hydrographic Charts (KAP)"), "new-zealand-hydrographic-charts-kap");
        assert_eq!(slugify("  --Weird__Name!! "), "weird-name");
    }

    /// Manual end-to-end check (needs python3+GDAL): convert one real KAP
    /// chart to a temp MBTiles and confirm tiles were written.
    /// Run: SAS_PLANET_KAP_TEST=/path/to/chart.KAP cargo test kap_convert -- --ignored --nocapture
    #[test]
    #[ignore = "manual KAP conversion check — needs GDAL python bindings"]
    fn kap_convert_one_chart() {
        let kap = std::env::var("SAS_PLANET_KAP_TEST").expect("set SAS_PLANET_KAP_TEST to a .KAP path");
        let folder = Path::new(&kap).parent().unwrap().to_path_buf();
        let out = std::env::temp_dir().join("sas-planet-kap-test.mbtiles");
        let _ = std::fs::remove_file(&out);
        let cancel = AtomicBool::new(false);
        let (tiles, _) = convert_set(&folder, &out, "Test Chart", &cancel, &|done, total, name| {
            eprintln!("converting {done}/{total}: {name}");
        })
        .unwrap();
        eprintln!("wrote {tiles} tiles to {}", out.display());
        assert!(tiles > 0);
    }
}
