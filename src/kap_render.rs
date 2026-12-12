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
from osgeo import gdal, osr
gdal.UseExceptions()
root, prefix, outdir = sys.argv[1], sys.argv[2], sys.argv[3]
clon = float(sys.argv[4]) if len(sys.argv) > 4 else None
clat = float(sys.argv[5]) if len(sys.argv) > 5 else None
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
if clon is not None:
    # Decode centre-first so the charts around the viewport appear in
    # seconds; the rest pre-warm in angular-distance order.
    def _dist(path):
        try:
            _st = os.stat(path)
            _k = fnv(f"{path}:{_st.st_size}:{int(_st.st_mtime)}:v5")
            if os.path.exists(os.path.join(outdir, _k + '.png')) and os.path.exists(os.path.join(outdir, _k + '.json')):
                return 1e17  # already decoded; order irrelevant
            _ds = gdal.Open(path)
            _gt = _ds.GetGeoTransform()
            _cx = _gt[0] + (_ds.RasterXSize / 2) * _gt[1] + (_ds.RasterYSize / 2) * _gt[2]
            _cy = _gt[3] + (_ds.RasterXSize / 2) * _gt[4] + (_ds.RasterYSize / 2) * _gt[5]
            _s = osr.SpatialReference(_ds.GetProjection())
            _s.SetAxisMappingStrategy(osr.OAMS_TRADITIONAL_GIS_ORDER)
            _g = _s.CloneGeogCS()
            _g.SetAxisMappingStrategy(osr.OAMS_TRADITIONAL_GIS_ORDER)
            _ct = osr.CoordinateTransformation(_s, _g)
            _lon, _lat = _ct.TransformPoint(_cx, _cy)[:2]
            _ds = None
            _dx = ((_lon - clon + 540) % 360) - 180
            return _dx * _dx + (_lat - clat) * (_lat - clat)
        except Exception:
            return 1e18
    files.sort(key=_dist)
for path in files:
    st = os.stat(path)
    key = fnv(f"{path}:{st.st_size}:{int(st.st_mtime)}:v5")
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
    tmp_png = png + '.tmp' + str(os.getpid())
    gdal.Translate(tmp_png, w, format='PNG')
    os.rename(tmp_png, png)
    gt = w.GetGeoTransform()
    meta = {"width": w.RasterXSize, "height": w.RasterYSize, "gt": list(gt), "src_dx": abs(sgt[1])}
    # Trim to the REF-grid extent (chart area inside the neatline),
    # computed in warped-PNG pixel space via the source geotransform.
    # Also store the PLY coverage polygon in EPSG:3857: OpenCPN clips
    # each chart to this polygon when quilting (its candidate region),
    # which matters for charts whose coverage is not a full rectangle
    # (notches where a neighbouring chart/inset takes over).
    try:
        import re as _re
        from osgeo import osr as _osr
        _data = open(path, 'rb').read(262144)
        _s = _osr.SpatialReference(ds.GetProjection()); _s.SetAxisMappingStrategy(_osr.OAMS_TRADITIONAL_GIS_ORDER)
        _t = _osr.SpatialReference(); _t.ImportFromEPSG(3857); _t.SetAxisMappingStrategy(_osr.OAMS_TRADITIONAL_GIS_ORDER)
        _ct = _osr.CoordinateTransformation(_s, _t)
        _refs = [(float(m.group(1)), float(m.group(2))) for m in _re.finditer(rb'REF/\d+,([\d.]+),([\d.]+),', _data)]
        if _refs:
            _xs = [r[0] for r in _refs]; _ys = [r[1] for r in _refs]
            _pts = []
            for (_px, _py) in [(min(_xs), min(_ys)), (max(_xs), min(_ys)), (max(_xs), max(_ys)), (min(_xs), max(_ys))]:
                _X = sgt[0] + _px * sgt[1] + _py * sgt[2]
                _Y = sgt[3] + _px * sgt[4] + _py * sgt[5]
                _pts.append(_ct.TransformPoint(_X, _Y)[:2])
            _minx = min(p[0] for p in _pts); _maxx = max(p[0] for p in _pts)
            _miny = min(p[1] for p in _pts); _maxy = max(p[1] for p in _pts)
            _u0 = (_minx - gt[0]) / gt[1] / w.RasterXSize; _u1 = (_maxx - gt[0]) / gt[1] / w.RasterXSize
            _v0 = (_maxy - gt[3]) / gt[5] / w.RasterYSize; _v1 = (_miny - gt[3]) / gt[5] / w.RasterYSize
            _cl = lambda v: max(0.0, min(1.0, v))
            meta["trim_uv"] = [_cl(min(_u0, _u1)), _cl(min(_v0, _v1)), _cl(max(_u0, _u1)), _cl(max(_v0, _v1))]
            meta["bounds3857"] = [_minx, _miny, _maxx, _maxy]
        _plys = [(float(m.group(1)), float(m.group(2))) for m in _re.finditer(rb'PLY/\d+,(-?[\d.]+),(-?[\d.]+)', _data)]
        if len(_plys) >= 3:
            # PLY points are geographic (lat/lon in the chart datum), but
            # the GDAL BSB source CRS is projected, so transform from the
            # datum's geographic CRS instead of the pixel CRS.
            _gs = _s.CloneGeogCS(); _gs.SetAxisMappingStrategy(_osr.OAMS_TRADITIONAL_GIS_ORDER)
            _ctply = _osr.CoordinateTransformation(_gs, _t)
            _ply3857 = []
            for (_lat, _lon) in _plys:
                _pt = _ctply.TransformPoint(_lon, _lat)
                _ply3857.append([_pt[0], _pt[1]])
            # Unwrap the antimeridian (GDAL normalizes lon>180 back to
            # negative x): walk the polygon adjusting x by +-world so
            # consecutive points take the short way. Unwrapped points
            # may exceed the world edge; the painter's +-world copies
            # and UV clamping handle the seam.
            _W = 40075016.68557849
            for _i in range(1, len(_ply3857)):
                while _ply3857[_i][0] - _ply3857[_i-1][0] > _W / 2:
                    _ply3857[_i][0] -= _W
                while _ply3857[_i][0] - _ply3857[_i-1][0] < -_W / 2:
                    _ply3857[_i][0] += _W
            if len(_ply3857) > 1 and (_ply3857[0] == _ply3857[-1] or abs(_ply3857[0][0] - _ply3857[-1][0]) > _W / 2 and _ply3857[0][1] == _ply3857[-1][1]):
                _ply3857.pop()
            if len(_ply3857) >= 3:
                meta["ply3857"] = _ply3857
    except Exception:
        pass
    with open(js + '.tmp' + str(os.getpid()), 'w') as fh:
        json.dump(meta, fh)
    os.rename(js + '.tmp' + str(os.getpid()), js)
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

fn kap_hash_input(path: &Path) -> String {
    let meta = std::fs::metadata(path).ok();
    let len = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let mtime = meta
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{}:{len}:{mtime}:v5", path.display())
}

pub fn kap_cache_key(path: &Path) -> String {
    format!("{:016x}", fnv1a64(&kap_hash_input(path)))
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
    /// Coverage polygon from the header PLY lines, as (EPSG:3857 xy,
    /// warped-PNG uv) pairs. OpenCPN quilts against this polygon (the
    /// candidate region), so non-rectangular coverage — notches where a
    /// neighbouring chart or inset takes over — is clipped correctly
    /// instead of drawing the chart's full bounding rectangle.
    ply: Vec<((f64, f64), (f32, f32))>,
}

/// OpenCPN quilt inclusion, expressed in zoom levels. In
/// `Quilt::BuildChartStack` (quilt.cpp) a chart joins the quilt while
/// its zoom factor (display ppm / native ppm) stays above 0.2 — i.e.
/// display-scale denominator D <= 5x native scale S — with two
/// extensions: the smallest-scale chart is extended x24 on the
/// zoom-out side (`GetNomScaleMin` x24 for KAP), and charts in the
/// centre stack (containing the viewport centre) are included down
/// to zoom factor 0.004 (ratio 250). No zoom-in limit: smaller-scale
/// charts always fill the gaps/notches left by finer ones. The
/// reference-chart range (S/4..S, overlap-extended x2) picks which
/// chart is the reference; it does not hide fill charts.
/// `zoom` is the fractional viewport zoom; `native` is this chart's
/// native zoom (display denominator == native scale there).
pub fn kap_chart_visible(native: u8, zoom: f32, is_smallest: bool, contains_centre: bool) -> bool {
    let ratio = 2f32.powf(native as f32 - zoom); // D / S
    let max_ratio = if contains_centre {
        250.0
    } else if is_smallest {
        24.0 * 1.05
    } else {
        5.0 * 1.05
    };
    ratio <= max_ratio
}

/// Ray-casting point-in-polygon test in EPSG:3857 xy space.
fn point_in_polygon(poly: &[(f64, f64)], x: f64, y: f64) -> bool {
    let mut inside = false;
    let n = poly.len();
    for i in 0..n {
        let (x1, y1) = poly[i];
        let (x2, y2) = poly[(i + 1) % n];
        if (y1 > y) != (y2 > y) && x < (x2 - x1) * (y - y1) / (y2 - y1) + x1 {
            inside = !inside;
        }
    }
    inside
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
                if !png.exists() {
                    // On-demand decode for a visible chart whose PNG the
                    // background batch has not produced yet (same script,
                    // scoped to the chart's folder/prefix).
                    let _ = std::fs::create_dir_all(&cache_dir);
                    let script = cache_dir.join("batch_convert.py");
                    let tmp_script = script.with_extension("py.tmp");
                    if std::fs::write(&tmp_script, BATCH_SCRIPT).is_ok() {
                        let _ = std::fs::rename(&tmp_script, &script);
                    }
                    if let Some(parent) = path.parent() {
                        let stem = path
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or_default();
                        let _ = std::process::Command::new("python3")
                            .arg(&script)
                            .arg(parent)
                            .arg(alpha_prefix(stem))
                            .arg(&cache_dir)
                            .stdout(std::process::Stdio::null())
                            .stderr(std::process::Stdio::null())
                            .status();
                    }
                }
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
                let mut files: Vec<PathBuf> = collect_kap_files(root)
                    .into_iter()
                    .filter(|p| {
                        p.file_stem()
                            .and_then(|s| s.to_str())
                            .is_some_and(|stem| alpha_prefix(stem) == prefix)
                    })
                    .collect();
                // Dedupe identical copies (e.g. a nested BSB_ROOT/BSB_ROOT
                // duplicate tree): keep the shallowest path per
                // (stem, size, mtime) so decode work is not doubled and
                // the same chart is not drawn twice.
                files.sort_by_key(|p| p.components().count());
                let mut seen = std::collections::HashSet::new();
                files.retain(|p| {
                    let stem = p
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or_default()
                        .to_uppercase();
                    let meta = std::fs::metadata(p).ok();
                    let len = meta.as_ref().map(|m| m.len()).unwrap_or(0);
                    let mtime = meta
                        .and_then(|m| m.modified().ok())
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    seen.insert((stem, len, mtime))
                });
                files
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
        // Trimmed bounds/UVs computed by the batch decoder in warped
        // pixel space (REF extent -> 3857 -> warped pixels); older
        // cache entries without them fall back to the full raster.
        let (mut bounds, mut trim_uv) = (
            (get(0), get(3) + get(5) * h, get(0) + get(1) * w, get(3)),
            (0.0, 0.0, 1.0, 1.0),
        );
        if let (Some(tu), Some(b)) = (v["trim_uv"].as_array(), v["bounds3857"].as_array()) {
            if tu.len() >= 4 && b.len() >= 4 {
                let f = |arr: &[serde_json::Value], i: usize| arr[i].as_f64().unwrap_or(0.0);
                trim_uv = (f(tu, 0), f(tu, 1), f(tu, 2), f(tu, 3));
                bounds = (f(b, 0), f(b, 1), f(b, 2), f(b, 3));
            }
        }
        // Coverage polygon (PLY) with UVs in the warped PNG.
        let mut ply: Vec<((f64, f64), (f32, f32))> = Vec::new();
        if let Some(arr) = v["ply3857"].as_array() {
            for p in arr {
                let Some(xy) = p.as_array() else { continue };
                if xy.len() < 2 {
                    continue;
                }
                let (x, y) = (xy[0].as_f64().unwrap_or(0.0), xy[1].as_f64().unwrap_or(0.0));
                let u_raw = (x - get(0)) / (get(1) * w);
                let v_raw = (y - get(3)) / (get(5) * h);
                ply.push((
                    (x, y),
                    (u_raw.clamp(0.0, 1.0) as f32, v_raw.clamp(0.0, 1.0) as f32),
                ));
            }
        }
        // Sanity: every polygon point must lie (nearly) inside the warped
        // raster. A transform mix-up in the decoder would put points far
        // outside; discard the polygon and use the rectangle instead.
        if ply.len() < 3
            || ply.iter().any(|&((x, y), _)| {
                let u = (x - get(0)) / (get(1) * w);
                let v = (y - get(3)) / (get(5) * h);
                !(-0.1..=1.1).contains(&u) || !(-0.1..=1.1).contains(&v)
            })
        {
            ply.clear();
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
            ply,
        };
        self.geom.insert(path.to_path_buf(), geom.clone());
        Some(geom)
    }

    fn ensure_index(&mut self, root: &Path, prefix: &str, cache_dir: &Path, centre: (f64, f64)) {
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
                .arg(centre.0.to_string())
                .arg(centre.1.to_string())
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

/// Ear-clipping triangulation of a simple polygon (the PLY coverage
/// outline). Returns triangle vertex indices into `points`, or an empty
/// vec if the polygon is degenerate/self-intersecting enough that no
/// valid triangulation was found (caller falls back to the rectangle).
fn triangulate_polygon(points: &[(f64, f64)]) -> Vec<u32> {
    fn cross(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> f64 {
        (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
    }
    fn point_in_triangle(p: (f64, f64), a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> bool {
        let d1 = cross(a, b, p);
        let d2 = cross(b, c, p);
        let d3 = cross(c, a, p);
        let eps = -1e-9;
        (d1 >= eps && d2 >= eps && d3 >= eps) || (d1 <= -eps && d2 <= -eps && d3 <= -eps)
    }
    // Drop consecutive duplicates and a duplicated closing point.
    let mut pts: Vec<(usize, (f64, f64))> = Vec::new();
    for (i, &p) in points.iter().enumerate() {
        if pts.last().is_some_and(|&(_, q)| q == p) {
            continue;
        }
        pts.push((i, p));
    }
    if pts.len() > 1 && pts.first().map(|&(_, q)| q) == pts.last().map(|&(_, q)| q) {
        pts.pop();
    }
    if pts.len() < 3 {
        return Vec::new();
    }
    // Work counter-clockwise (positive signed area) in xy space.
    let area2: f64 = pts
        .iter()
        .zip(pts.iter().cycle().skip(1))
        .map(|(&(_, a), &(_, b))| a.0 * b.1 - b.0 * a.1)
        .sum();
    if area2 == 0.0 {
        return Vec::new();
    }
    if area2 < 0.0 {
        pts.reverse();
    }
    let mut indices: Vec<u32> = Vec::new();
    let mut guard = pts.len() * pts.len() * 4 + 16;
    while pts.len() > 3 {
        if guard == 0 {
            return Vec::new();
        }
        guard -= 1;
        let mut clipped = false;
        for i in 0..pts.len() {
            let prev = pts[(i + pts.len() - 1) % pts.len()];
            let cur = pts[i];
            let next = pts[(i + 1) % pts.len()];
            if cross(prev.1, cur.1, next.1) <= 0.0 {
                continue; // reflex or collinear: not an ear tip
            }
            let ear_blocked = pts.iter().enumerate().any(|(j, &(_, p))| {
                j != (i + pts.len() - 1) % pts.len()
                    && j != i
                    && j != (i + 1) % pts.len()
                    && point_in_triangle(p, prev.1, cur.1, next.1)
            });
            if ear_blocked {
                continue;
            }
            indices.extend([prev.0 as u32, cur.0 as u32, next.0 as u32]);
            pts.remove(i);
            clipped = true;
            break;
        }
        if !clipped {
            return Vec::new();
        }
    }
    indices.extend([pts[0].0 as u32, pts[1].0 as u32, pts[2].0 as u32]);
    indices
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
    painter.kap_cache.ensure_index(
        root,
        prefix,
        &cache_dir,
        (painter.vp.center.lon, painter.vp.center.lat),
    );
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
        /// ((EPSG:3857 xy with world offset applied), warped-PNG uv).
        verts: Vec<((f64, f64), (f32, f32))>,
        indices: Vec<u32>,
        tex_id: eframe::egui::TextureId,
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
    // Pass 2: scale-filter (OpenCPN ranges), texture, collect quads.
    let mut quads: Vec<Quad> = Vec::new();
    for (idx, path, geom) in &candidates {
        let idx = *idx;
        // Centre-stack test (OpenCPN includes charts containing the
        // viewport centre down to zoom factor 0.004).
        let contains_centre = [-WORLD_METRES, 0.0, WORLD_METRES].iter().any(|off| {
            if geom.ply.len() >= 3 {
                let poly: Vec<(f64, f64)> =
                    geom.ply.iter().map(|p| (p.0.0 + off, p.0.1)).collect();
                point_in_polygon(&poly, cx_m, cy_m)
            } else {
                cx_m >= geom.bounds.0 + off
                    && cx_m <= geom.bounds.2 + off
                    && cy_m >= geom.bounds.1
                    && cy_m <= geom.bounds.3
            }
        });
        if !kap_chart_visible(
            geom.native_zoom,
            painter.vp.zoom,
            geom.native_zoom == smallest,
            contains_centre,
        ) {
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
            // PLY coverage polygon if we have one (OpenCPN clips each
            // chart to it); otherwise the REF-trimmed rectangle.
            let tris = if geom.ply.len() >= 3 {
                triangulate_polygon(&geom.ply.iter().map(|p| p.0).collect::<Vec<_>>())
            } else {
                Vec::new()
            };
            let (verts, indices) = if tris.is_empty() {
                let (u0, v0, u1, v1) = geom.trim_uv;
                (
                    vec![
                        ((x0, maxy), (u0 as f32, v0 as f32)),
                        ((x1, maxy), (u1 as f32, v0 as f32)),
                        ((x1, miny), (u1 as f32, v1 as f32)),
                        ((x0, miny), (u0 as f32, v1 as f32)),
                    ],
                    vec![0, 1, 2, 0, 2, 3],
                )
            } else {
                (
                    geom.ply
                        .iter()
                        .map(|&((x, y), uv)| ((x + offset, y), uv))
                        .collect(),
                    tris,
                )
            };
            quads.push(Quad {
                scale_dx: geom.scale_dx,
                verts,
                indices,
                tex_id,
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
        mesh.indices = quad.indices;
        mesh.vertices = quad
            .verts
            .iter()
            .map(|&((x, y), uv)| eframe::egui::epaint::Vertex {
                pos: metres_to_screen(painter.vp, x, y, painter.origin),
                uv: eframe::egui::pos2(uv.0, uv.1),
                color: tint,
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
    fn triangulate_ply_polygon_with_notch() {
        // Simplified NZ561202-like coverage: rectangle with a rectangular
        // notch bitten out of the bottom edge (neighbouring chart's area).
        let poly = [
            (0.0, 0.0),
            (4.0, 0.0),
            (4.0, 1.0),
            (3.0, 1.0),
            (3.0, 2.0),
            (1.0, 2.0),
            (1.0, 1.0),
            (0.0, 1.0),
        ];
        let tris = triangulate_polygon(&poly);
        assert_eq!(tris.len(), (poly.len() - 2) * 3);
        // Triangle areas must sum to the polygon area (8 - 2 = 6).
        let tri_area = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| {
            ((b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)).abs() / 2.0
        };
        let total: f64 = tris
            .chunks(3)
            .map(|t| tri_area(poly[t[0] as usize], poly[t[1] as usize], poly[t[2] as usize]))
            .sum();
        assert!((total - 6.0).abs() < 1e-9, "triangulated area {total} != 6");
        // Clockwise input (reversed) triangulates identically in area.
        let mut rev = poly;
        rev.reverse();
        let tris = triangulate_polygon(&rev);
        assert_eq!(tris.len(), (poly.len() - 2) * 3);
    }

    #[test]
    fn kap_visibility_matches_opencpn_scale_ranges() {
        // Mid-scale chart (native 14): included while zoom factor > 0.2
        // (ratio D/S <= ~5, i.e. down to ~2.3 levels below native), and
        // at any zoom-in (smaller charts fill gaps under finer ones).
        assert!(kap_chart_visible(14, 14.0, false, false));
        assert!(kap_chart_visible(14, 20.0, false, false));
        assert!(kap_chart_visible(14, 12.0, false, false));
        assert!(!kap_chart_visible(14, 11.5, false, false));
        // Smallest-scale chart: x24 extension (~4.6 levels out).
        assert!(kap_chart_visible(9, 4.5, true, false));
        assert!(!kap_chart_visible(9, 4.0, true, false));
        // Harbour-scale chart (native 18): hidden at wide zooms (no
        // inset clutter), appears once zoomed within ~2 levels.
        assert!(!kap_chart_visible(18, 12.0, false, false));
        assert!(kap_chart_visible(18, 16.0, false, false));
        assert!(kap_chart_visible(18, 22.0, false, false));
        // Centre-stack chart: included down to zoom factor 0.004
        // (ratio 250, ~8 levels below native) — e.g. an Approaches
        // chart stays crisp at Z9 instead of swapping to a planning
        // chart or blank.
        assert!(kap_chart_visible(14, 9.0, false, true));
        assert!(kap_chart_visible(18, 11.0, false, true));
        assert!(!kap_chart_visible(18, 9.0, false, true));
    }

    #[test]
    fn point_in_polygon_handles_notched_ply() {
        let poly = [
            (0.0, 0.0),
            (4.0, 0.0),
            (4.0, 1.0),
            (3.0, 1.0),
            (3.0, 2.0),
            (1.0, 2.0),
            (1.0, 1.0),
            (0.0, 1.0),
        ];
        assert!(point_in_polygon(&poly, 2.0, 0.5)); // bottom bar
        assert!(point_in_polygon(&poly, 2.0, 1.5)); // top bar
        assert!(!point_in_polygon(&poly, 0.5, 1.5)); // notch
        assert!(!point_in_polygon(&poly, 3.5, 1.5)); // notch
        assert!(!point_in_polygon(&poly, 5.0, 0.5)); // outside
    }

}
