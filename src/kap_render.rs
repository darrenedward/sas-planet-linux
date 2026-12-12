//! Native KAP rendering: decode chart images on demand (GDAL via
//! python3, cached PNGs in the kap-cache) and warp each chart quad
//! into screen space in the painter. Charts already downloaded in
//! BSB_ROOT are read directly — no conversion/import step needed.

use crate::geo::{mercator, LonLat, TileId};
use crate::kap_import::{collect_kap_files, metres_to_lonlat, WORLD_METRES};
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// Native KAP rendering: decode on demand (GDAL via python3, cached PNGs)
// and warp each chart quad into screen space. Charts already downloaded
// in BSB_ROOT are read directly — no conversion/import step needed.

const BATCH_SCRIPT: &str = r#"
import sys, os, json
from osgeo import gdal
gdal.UseExceptions()
root, prefix, outdir = sys.argv[1], sys.argv[2], sys.argv[3]
os.makedirs(outdir, exist_ok=True)
def fnv(s):
    h = 1469598103934665603
    for b in s.encode():
        h ^= b
        h = (h * 1099511628211) & ((1 << 64) - 1)
    return format(h, '016x')
files = []
for dp, _, fns in os.walk(root):
    for f in fns:
        stem = os.path.splitext(f)[0]
        pfx = ''.join(ch for ch in stem if ch.isalpha()).upper()
        if f.lower().endswith('.kap') and pfx == prefix.upper():
            files.append(os.path.join(dp, f))
files.sort()
for path in files:
    st = os.stat(path)
    key = fnv(f"{path}:{st.st_size}:{int(st.st_mtime)}")
    png = os.path.join(outdir, key + '.png')
    js = os.path.join(outdir, key + '.json')
    if os.path.exists(png) and os.path.exists(js):
        continue
    ds = gdal.Open(path)
    if ds is None:
        continue
    sgt = ds.GetGeoTransform()
    w = gdal.Warp('', ds, dstSRS='EPSG:3857', format='MEM')
    if w is None:
        continue
    tmp_png = png + '.tmp'
    gdal.Translate(tmp_png, w, format='PNG')
    os.rename(tmp_png, png)
    gt = w.GetGeoTransform()
    meta = {"width": w.RasterXSize, "height": w.RasterYSize, "gt": list(gt), "src_dx": abs(sgt[1])}
    with open(js + '.tmp', 'w') as fh:
        json.dump(meta, fh)
    os.rename(js + '.tmp', js)
    ds = None
    w = None
"#;

fn fnv1a64(text: &str) -> u64 {
    let mut h: u64 = 1469598103934665603;
    for b in text.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(1099511628211);
    }
    h
}

pub fn kap_cache_key(path: &Path) -> String {
    let meta = std::fs::metadata(path).ok();
    let len = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let mtime = meta
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!(
        "{:016x}",
        fnv1a64(&format!("{}:{len}:{mtime}", path.display()))
    )
}

pub fn kap_cache_dir() -> Option<PathBuf> {
    dirs::cache_dir().map(|d| d.join("sas-planet").join("kap-cache"))
}

/// Alphabetic filename prefix of a chart file (NZ463401 -> NZ).
pub fn alpha_prefix(stem: &str) -> String {
    stem.chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect::<String>()
        .to_uppercase()
}

pub struct KapSetInfo {
    pub prefix: String,
    pub name: String,
    pub producer: String,
}

fn set_display_name(prefix: &str) -> String {
    match prefix {
        "NZ" => "New Zealand Hydrographic Charts (KAP)".to_string(),
        "CK" => "Cook Islands Charts (KAP)".to_string(),
        "NU" => "Niue Charts (KAP)".to_string(),
        "TK" => "Tokelau Charts (KAP)".to_string(),
        "TO" => "Tonga Charts (KAP)".to_string(),
        "WS" => "Samoa Charts (KAP)".to_string(),
        other => format!("{other} Hydrographic Charts (KAP)"),
    }
}

fn header_producer(path: &Path) -> String {
    let Ok(mut f) = std::fs::File::open(path) else { return String::new() };
    use std::io::Read;
    let mut buf = vec![0u8; 4096];
    let Ok(n) = f.read(&mut buf) else { return String::new() };
    let text = String::from_utf8_lossy(&buf[..n]);
    for line in text.lines() {
        if let Some(rest) = line.trim().strip_prefix("CRR/") {
            return rest.trim().to_string();
        }
    }
    String::new()
}

/// KAP sets present under `bsb_root`, grouped by filename prefix.
pub fn discover_kap_sets(bsb_root: &Path) -> Vec<KapSetInfo> {
    let mut by_prefix: std::collections::BTreeMap<String, PathBuf> =
        std::collections::BTreeMap::new();
    for path in collect_kap_files(bsb_root) {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let prefix = alpha_prefix(stem);
        if !prefix.is_empty() {
            by_prefix.entry(prefix).or_insert(path);
        }
    }
    by_prefix
        .into_iter()
        .map(|(prefix, first)| KapSetInfo {
            name: set_display_name(&prefix),
            producer: header_producer(&first),
            prefix,
        })
        .collect()
}

#[derive(Clone)]
struct KapGeom {
    /// (minx, miny, maxx, maxy) in EPSG:3857 metres.
    bounds: (f64, f64, f64, f64),
    /// Native source resolution (metres/pixel, larger = smaller scale).
    /// Used for quilting order: coarsest chart first, finest on top.
    scale_dx: f64,
    /// Zoom level matching the native resolution at the chart centre.
    native_zoom: u8,
    /// Texture sub-rectangle (u0, v0, u1, v1) of the chart area inside
    /// the neatline (from the REF grid extent), trimming raster margins.
    trim_uv: (f64, f64, f64, f64),
}

/// OpenCPN quilt scale ranges (`Quilt::AdjustRefOnZoom` in quilt.cpp),
/// expressed in zoom levels. A chart's display-scale denominator D
/// (relative to its native scale S) must lie in (S/4, S*mod], with:
/// - the largest-scale chart always visible (unlimited overzoom),
/// - the smallest-scale chart extended x24 on the zoom-out side,
/// - other charts extended up to x2 on the zoom-out side so ranges
///   overlap with no holes.
/// `zoom` is the fractional viewport zoom; `native` is this chart's
/// native zoom (display denominator == native scale there).
pub fn kap_chart_visible(native: u8, zoom: f32, is_smallest: bool, is_largest: bool) -> bool {
    if is_largest {
        return true;
    }
    let ratio = 2f32.powf(native as f32 - zoom); // D / S
    let max_ratio = if is_smallest { 24.0 * 1.05 } else { 2.0 * 1.05 };
    ratio > 0.25 && ratio <= max_ratio
}

/// Per-session cache of KAP chart lists, decoded-image geometry, and
/// which sets have had their decode batch started.
#[derive(Default)]
pub struct KapRenderCache {
    sets: std::collections::HashMap<String, Vec<PathBuf>>,
    geom: std::collections::HashMap<PathBuf, KapGeom>,
    started: std::collections::HashSet<String>,
    /// Background PNG decode worker (decoding multi-megapixel chart
    /// images on the UI thread froze the app; decode off-thread and
    /// only upload finished textures in the painter).
    decode_tx: Option<std::sync::mpsc::Sender<PathBuf>>,
    decode_rx: Option<std::sync::mpsc::Receiver<(PathBuf, eframe::egui::ColorImage)>>,
    inflight: std::collections::HashSet<PathBuf>,
    decoded: std::collections::HashMap<PathBuf, eframe::egui::ColorImage>,
}

impl KapRenderCache {
    fn ensure_worker(&mut self) {
        if self.decode_tx.is_some() {
            return;
        }
        let (req_tx, req_rx) = std::sync::mpsc::channel::<PathBuf>();
        let (res_tx, res_rx) =
            std::sync::mpsc::channel::<(PathBuf, eframe::egui::ColorImage)>();
        std::thread::spawn(move || {
            while let Ok(path) = req_rx.recv() {
                let key = kap_cache_key(&path);
                let Some(cache_dir) = kap_cache_dir() else { continue };
                let png = cache_dir.join(format!("{key}.png"));
                let Ok(decoded) = image::open(&png) else { continue };
                let decoded = if decoded.width() > 8192 || decoded.height() > 8192 {
                    decoded.resize(8192, 8192, image::imageops::FilterType::Triangle)
                } else {
                    decoded
                };
                let rgba = decoded.to_rgba8();
                let (w, h) = rgba.dimensions();
                let img = eframe::egui::ColorImage::from_rgba_unmultiplied(
                    [w as usize, h as usize],
                    rgba.as_raw(),
                );
                if res_tx.send((path, img)).is_err() {
                    break;
                }
            }
        });
        self.decode_tx = Some(req_tx);
        self.decode_rx = Some(res_rx);
    }

    /// Drain finished decodes into the stash; returns how many arrived.
    fn drain_decoded(&mut self) -> usize {
        let mut n = 0;
        if let Some(rx) = &self.decode_rx {
            while let Ok((path, img)) = rx.try_recv() {
                self.inflight.remove(&path);
                self.decoded.insert(path, img);
                n += 1;
            }
        }
        n
    }

    /// Queue a background decode for `path` if not already in flight.
    fn queue_decode(&mut self, path: &Path) -> bool {
        self.ensure_worker();
        if self.inflight.contains(path) {
            return false;
        }
        self.inflight.insert(path.to_path_buf());
        match &self.decode_tx {
            Some(tx) => tx.send(path.to_path_buf()).is_ok(),
            None => false,
        }
    }
}

impl KapRenderCache {
    pub fn charts_for(&mut self, root: &Path, prefix: &str) -> Vec<PathBuf> {
        self.sets
            .entry(prefix.to_string())
            .or_insert_with(|| {
                collect_kap_files(root)
                    .into_iter()
                    .filter(|p| {
                        p.file_stem()
                            .and_then(|s| s.to_str())
                            .is_some_and(|stem| alpha_prefix(stem) == prefix)
                    })
                    .collect()
            })
            .clone()
    }

    fn geom_for(&mut self, path: &Path, cache_dir: &Path) -> Option<KapGeom> {
        if let Some(g) = self.geom.get(path) {
            return Some(g.clone());
        }
        let key = kap_cache_key(path);
        let json_path = cache_dir.join(format!("{key}.json"));
        let text = std::fs::read_to_string(&json_path).ok()?;
        let v: serde_json::Value = serde_json::from_str(&text).ok()?;
        let gt = v["gt"].as_array()?;
        let get = |i: usize| gt.get(i).and_then(|n| n.as_f64()).unwrap_or(0.0);
        let (w, h) = (
            v["width"].as_u64()? as f64,
            v["height"].as_u64()? as f64,
        );
        let scale_dx = v["src_dx"]
            .as_f64()
            .filter(|d| *d > 0.0)
            .unwrap_or_else(|| get(1).abs());
        // Trim to the REF-grid extent (chart area inside the neatline),
        // like OpenCPN's candidate region: geo bounds and UVs shrink to
        // the trimmed pixel rectangle, so printed margins/title blocks
        // of finer charts never cover the chart beneath.
        let (mut bounds, mut trim_uv) = (
            (get(0), get(3) + get(5) * h, get(0) + get(1) * w, get(3)),
            (0.0, 0.0, 1.0, 1.0),
        );
        if let Some((rx0, ry0, rx1, ry1)) = crate::kap_import::ref_pixel_extent(path) {
            if w > 0.0 && h > 0.0 && rx1 > rx0 && ry1 > ry0 {
                trim_uv = (rx0 / w, ry0 / h, rx1 / w, ry1 / h);
                let corners = [
                    (rx0, ry0),
                    (rx1, ry0),
                    (rx1, ry1),
                    (rx0, ry1),
                ]
                .map(|(px, py)| (get(0) + px * get(1) + py * get(2), get(3) + px * get(4) + py * get(5)));
                bounds = (
                    corners.iter().map(|c| c.0).fold(f64::INFINITY, f64::min),
                    corners.iter().map(|c| c.1).fold(f64::INFINITY, f64::min),
                    corners.iter().map(|c| c.0).fold(f64::NEG_INFINITY, f64::max),
                    corners.iter().map(|c| c.1).fold(f64::NEG_INFINITY, f64::max),
                );
            }
        }
        let centre = metres_to_lonlat(
            (bounds.0 + bounds.2) / 2.0,
            (bounds.1 + bounds.3) / 2.0,
        );
        let geom = KapGeom {
            bounds,
            scale_dx,
            native_zoom: crate::kap_import::native_zoom(scale_dx, centre.lat),
            trim_uv,
        };
        self.geom.insert(path.to_path_buf(), geom.clone());
        Some(geom)
    }

    fn ensure_index(&mut self, root: &Path, prefix: &str, cache_dir: &Path) {
        if !self.started.insert(prefix.to_string()) {
            return;
        }
        let charts = self.charts_for(root, prefix);
        let missing = charts.iter().any(|p| {
            !cache_dir
                .join(format!("{}.json", kap_cache_key(p)))
                .exists()
        });
        if !missing {
            return;
        }
        let (root, prefix, cache_dir) = (root.to_path_buf(), prefix.to_string(), cache_dir.to_path_buf());
        std::thread::spawn(move || {
            let _ = std::fs::create_dir_all(&cache_dir);
            let script = cache_dir.join("batch_convert.py");
            if std::fs::write(&script, BATCH_SCRIPT).is_err() {
                return;
            }
            let _ = std::process::Command::new("python3")
                .arg(&script)
                .arg(&root)
                .arg(&prefix)
                .arg(&cache_dir)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
        });
    }
}

fn lonlat_to_metres(lon: f64, lat: f64) -> (f64, f64) {
    let x = lon / 360.0 * WORLD_METRES;
    let y = (std::f64::consts::PI / 4.0 + lat.to_radians() / 2.0)
        .tan()
        .ln()
        * WORLD_METRES
        / (2.0 * std::f64::consts::PI);
    (x, y)
}

fn metres_to_screen(
    vp: &crate::map::viewport::Viewport,
    x: f64,
    y: f64,
    origin: eframe::egui::Pos2,
) -> eframe::egui::Pos2 {
    let z = vp.level();
    let (cx, cy) = vp.centre_world(z);
    let s = vp.scale_at(z) as f64;
    let size = mercator::world_size(z);
    let px = (x / WORLD_METRES + 0.5) * size;
    let py = (0.5 - y / WORLD_METRES) * size;
    let half = vp.half();
    eframe::egui::pos2(
        (half.x as f64 + (px - cx) * s) as f32,
        (half.y as f64 + (py - cy) * s) as f32,
    ) + origin.to_vec2()
}

/// Paint every chart of a KAP set intersecting the viewport, decoding
/// (via the cached GDAL PNGs) and uploading textures lazily.
pub fn paint_kap_layer(
    painter: &mut crate::map::painter::Painter,
    ui: &mut eframe::egui::Ui,
    source_idx: usize,
    root: &Path,
    prefix: &str,
    tint: eframe::egui::Color32,
) -> usize {
    let Some(cache_dir) = kap_cache_dir() else { return 0 };
    painter.kap_cache.ensure_index(root, prefix, &cache_dir);
    painter.kap_cache.drain_decoded();
    let charts = painter.kap_cache.charts_for(root, prefix);
    // Viewport extent in EPSG:3857 metres (unwrapped, from the centre).
    let vp = painter.vp;
    let (cx_m, cy_m) = lonlat_to_metres(vp.center.lon, vp.center.lat);
    let mpp = WORLD_METRES / (256.0 * (1u64 << vp.level()) as f64) / vp.scale() as f64;
    let (hw, hh) = (
        vp.screen.x as f64 / 2.0 * mpp,
        vp.screen.y as f64 / 2.0 * mpp,
    );
    let view = (cx_m - hw, cy_m - hh, cx_m + hw, cy_m + hh);
    // Chart quilting (as in OpenCPN): collect every intersecting chart
    // quad, then paint coarsest-scale first so the largest-scale
    // (most detailed) chart wins where they overlap.
    struct Quad {
        scale_dx: f64,
        corners: [(f64, f64); 4],
        tex_id: eframe::egui::TextureId,
        uv: (f64, f64, f64, f64),
    }
    let mut budget = painter.kap_decode_budget;
    let mut pending = false;
    // Pass 1: intersecting charts with loaded geometry, to learn the
    // set's smallest/largest native scales among what's on screen.
    let mut candidates: Vec<(usize, PathBuf, KapGeom)> = Vec::new();
    for (idx, path) in charts.iter().enumerate() {
        let Some(geom) = painter.kap_cache.geom_for(path, &cache_dir) else {
            continue;
        };
        let (minx, miny, maxx, maxy) = geom.bounds;
        let intersects = [-WORLD_METRES, 0.0, WORLD_METRES]
            .iter()
            .any(|off| {
                let (x0, x1) = (minx + off, maxx + off);
                !(x1 < view.0 || x0 > view.2 || maxy < view.1 || miny > view.3)
            });
        if intersects {
            candidates.push((idx, path.clone(), geom));
        }
    }
    let smallest = candidates.iter().map(|c| c.2.native_zoom).min().unwrap_or(0);
    let largest = candidates.iter().map(|c| c.2.native_zoom).max().unwrap_or(0);
    // Pass 2: scale-filter (OpenCPN ranges), texture, collect quads.
    let mut quads: Vec<Quad> = Vec::new();
    for (idx, path, geom) in &candidates {
        let idx = *idx;
        if !kap_chart_visible(geom.native_zoom, painter.vp.zoom, geom.native_zoom == smallest, geom.native_zoom == largest) {
            continue;
        }
        let (minx, miny, maxx, maxy) = geom.bounds;
        for offset in [-WORLD_METRES, 0.0, WORLD_METRES] {
            let (x0, x1) = (minx + offset, maxx + offset);
            if x1 < view.0 || x0 > view.2 || maxy < view.1 || miny > view.3 {
                continue;
            }
            let key = (source_idx, TileId::new(0, idx as u32, 0));
            let tex_id = match painter.textures.get(&key) {
                Some(id) => id,
                None => {
                    // Decoded on the background worker; upload at most
                    // `budget` finished textures this frame.
                    match painter.kap_cache.decoded.remove(path) {
                        Some(img) => {
                            if budget == 0 {
                                pending = true;
                                painter.kap_cache.decoded.insert(path.clone(), img);
                                continue;
                            }
                            budget -= 1;
                            painter.textures.insert(ui.ctx(), key, img)
                        }
                        None => {
                            if painter.kap_cache.inflight.len() < 4 {
                                painter.kap_cache.queue_decode(path);
                            }
                            pending = true;
                            continue;
                        }
                    }
                }
            };
            quads.push(Quad {
                scale_dx: geom.scale_dx,
                corners: [(x0, maxy), (x1, maxy), (x1, miny), (x0, miny)],
                tex_id,
                uv: geom.trim_uv,
            });
        }
    }
    quads.sort_by(|a, b| {
        b.scale_dx
            .partial_cmp(&a.scale_dx)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut drawn = 0;
    for quad in quads {
        let mut mesh = eframe::egui::Mesh::default();
        mesh.texture_id = quad.tex_id;
        mesh.indices = vec![0, 1, 2, 0, 2, 3];
        mesh.vertices = quad
            .corners
            .iter()
            .enumerate()
            .map(|(i, &(x, y))| {
                let (u0, v0, u1, v1) = quad.uv;
                let uv = match i {
                    0 => eframe::egui::pos2(u0 as f32, v0 as f32),
                    1 => eframe::egui::pos2(u1 as f32, v0 as f32),
                    2 => eframe::egui::pos2(u1 as f32, v1 as f32),
                    _ => eframe::egui::pos2(u0 as f32, v1 as f32),
                };
                eframe::egui::epaint::Vertex {
                    pos: metres_to_screen(painter.vp, x, y, painter.origin),
                    uv,
                    color: tint,
                }
            })
            .collect();
        ui.painter().add(eframe::egui::Shape::mesh(mesh));
        drawn += 1;
    }
    if pending || !painter.kap_cache.inflight.is_empty() {
        // More chart textures are decoding/queued behind the per-frame
        // budget; keep repainting so they appear progressively.
        ui.ctx().request_repaint();
    }
    drawn
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::viewport::Viewport;

    #[test]
    fn metres_to_screen_matches_lonlat_to_screen() {
        // The KAP quad placement must agree with the tile painter's
        // projection at every zoom, or charts land in the wrong place.
        for zoom in [9.0f32, 12.0, 16.0, 18.5] {
            let vp = Viewport::new(LonLat::new(176.9, -39.5), zoom);
            // Same-side points only: cross-seam placement is handled by
            // the ±world offset copies in paint_kap_layer, not by
            // metres_to_screen unwrapping.
            for (lon, lat) in [(176.9, -39.5), (174.84, -41.29), (0.0, 0.0)] {
                let (x, y) = lonlat_to_metres(lon, lat);
                let via_metres = metres_to_screen(&vp, x, y, eframe::egui::Pos2::ZERO);
                let direct = vp.lonlat_to_screen(LonLat::new(lon, lat));
                assert!(
                    (via_metres.x - direct.x).abs() < 1.0 && (via_metres.y - direct.y).abs() < 1.0,
                    "zoom {zoom} lonlat ({lon},{lat}): metres {via_metres:?} vs direct {direct:?}"
                );
            }
        }
    }
    #[test]
    fn kap_visibility_matches_opencpn_scale_ranges() {
        // Mid-scale chart (native 14): visible at native and 2 in, not 3 in.
        assert!(kap_chart_visible(14, 14.0, false, false));
        assert!(kap_chart_visible(14, 15.9, false, false));
        assert!(!kap_chart_visible(14, 16.0, false, false));
        assert!(!kap_chart_visible(14, 17.0, false, false));
        // Zoomed out: mid chart visible ~1 level below native (x2 overlap).
        assert!(kap_chart_visible(14, 13.0, false, false));
        assert!(!kap_chart_visible(14, 12.0, false, false));
        // Smallest-scale chart: x24 extension (~4.6 levels out).
        assert!(kap_chart_visible(9, 4.5, true, false));
        assert!(!kap_chart_visible(9, 4.0, true, false));
        // Largest-scale chart: unlimited overzoom.
        assert!(kap_chart_visible(18, 22.0, false, true));
        assert!(kap_chart_visible(18, 5.0, false, true));
    }

}
