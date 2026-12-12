pub mod input;
pub mod interchange;
pub mod loader;
pub mod marks;
pub mod navigation;
mod operations;

pub use operations::suggest_offline_source;
pub mod poi_search;
pub mod region_job;
mod route_draft;
pub mod routes;
pub mod tracks;
mod update;

use crate::config::Config;
use crate::geo::LonLat;
use crate::gps::{Command, GpsHandle};
use crate::map::painter::{PaintStats, Painter};
use crate::map::selection::Selection;
use crate::map::textures::{TextureCache, TileKey};
use crate::map::viewport::Viewport;
use crate::map::BACKGROUND;
use crate::sources::{self, url, DownloadMode, ModeSwitch, SourceDef};
use crate::storage::export::ExportProgress;
use crate::storage::PackSet;
use anyhow::Result;
use eframe::egui;
use loader::Loader;
use region_job::RegionJob;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

/// Read-only summary of one offline map opened by the user.
pub struct PackInfo {
    pub label: String,
    pub zoom: Option<(u8, u8)>,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Windows {
    pub first_run_wizard: bool,
    pub kap_import: bool,
    pub go_to: bool,
    pub anchor_watch: bool,
    pub about: bool,
    pub gps: bool,
    pub gps_options: bool,
    pub options: bool,
    pub marks: bool,
    pub add_mark: bool,
    pub maps: bool,
    pub layers: bool,
    pub cache_info: bool,
    pub command_line: bool,
    pub selection_manager: bool,
    pub by_coordinates: bool,
    pub open_offline: bool,
    pub chart_downloader: bool,
    pub import: bool,
    pub export_gpx: bool,
    pub routes: bool,
    pub tracks: bool,
    pub poi_search: bool,
}

/// The mouse tool, as on SAS.Planet's Main toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Move,
    RectSelect,
    PolygonSelect,
    MeasureDistance,
    MeasureCircle,
    RouteBuild,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SelectionTab {
    #[default]
    Download,
    Stitch,
    Generate,
    Delete,
    Export,
    Copy,
}

#[derive(Debug, Default)]
pub struct Forms {
    pub go_to_lon: f64,
    pub go_to_lat: f64,
    pub go_to_zoom: f32,
    pub name: String,
    pub gps_device: String,
    pub gps_baud: String,
    pub gps_udp: String,
    pub ports: Vec<crate::gps::device::PortInfo>,
    /// Zoom levels to download/export (SAS.Planet per-level checklist).
    pub zooms: Vec<u8>,
    pub export_title: String,
    pub export_dir: String,
    pub offline_path: String,
    pub offline_source: String,
    pub offline_preview: String,
    pub charts_dir_input: String,
    pub catalog_name_input: String,
    pub catalog_url_input: String,
    pub catalog_rescan: bool,
    /// 0 = Charts (installed), 1 = Download (browse sources).
    pub chart_downloader_tab: usize,
    pub catalog_filter: String,
    pub kap_folder_input: String,
    pub kap_name_input: String,
    pub first_run_choice: usize,
    pub first_run_ack: bool,
    pub import_path: String,
    pub import_routes_only: bool,
    pub import_as_layer: bool,
    pub gpx_export_path: String,
    pub gpx_export_navobj: bool,
    pub gpx_export_route_index: Option<usize>,
    pub gpx_export_layer_index: Option<usize>,
    pub remove_gpx_layer_index: Option<usize>,
    pub poi_geojson_path: String,
    pub route_name: String,
    pub route_description: String,
    pub track_name: String,
    pub track_tools_index: Option<usize>,
    pub track_split_after_point: usize,
    pub track_simplify_tolerance_m: f64,
    pub coords: [f64; 4],
    pub nmea_out: String,
    pub map_filter: String,
    pub options_tab: usize,
    pub mark_position: Option<LonLat>,
    pub mark_lon: f64,
    pub mark_lat: f64,
    pub mark_form_initialized: bool,
    pub mark_description: String,
    pub mark_category: String,
    pub mark_symbol: String,
    pub mark_edit_index: Option<usize>,
}

/// A chart-catalogue fetch/download running on its own thread.
pub struct ChartJobState {
    pub label: String,
    pub text: String,
    pub fraction: Option<f32>,
    pub done: bool,
    pub error: Option<String>,
    pub catalog: Option<(String, crate::catalog::Catalog)>,
    pub catalogs: Vec<(String, crate::catalog::Catalog)>,
    pub sources_updated: bool,
    /// (pack path, source id) converted by a finished KAP import job.
    pub kap_pack: Option<(PathBuf, String)>,
    pub cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl ChartJobState {
    pub fn new(label: &str) -> Self {
        Self {
            label: label.to_string(),
            text: String::new(),
            fraction: None,
            done: false,
            error: None,
            catalog: None,
            catalogs: Vec::new(),
            sources_updated: false,
            kap_pack: None,
            cancel: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        }
    }
}

/// An MBTiles export running on its own thread.
pub struct ExportState {
    pub progress: Arc<ExportProgress>,
    pub out_path: PathBuf,
}

pub struct App {
    pub cfg: Config,
    pub sources: Arc<Vec<SourceDef>>,
    pub packs: PackSet,
    pub pack_infos: Vec<PackInfo>,
    pub pack_problems: Vec<String>,
    pub viewport: Viewport,
    pub textures: TextureCache,
    pub loader: Loader,
    pub not_in_packs: HashSet<TileKey>,
    pub base: usize,
    /// Source selected in Selection Manager; may be a base map or overlay.
    pub selection_source: usize,
    pub selection_tab: SelectionTab,
    pub mode: ModeSwitch,
    pub gps: Option<GpsHandle>,
    pub map_rect: egui::Rect,
    pub pointer: Option<egui::Pos2>,
    pub mouse: Option<LonLat>,
    pub stats: PaintStats,
    pub cache_dir: PathBuf,
    pub win: Windows,
    pub forms: Forms,
    pub navigation: navigation::State,
    pub route_draft: Option<routes::DraftRoute>,
    pub active_route: Option<routes::ActiveRoute>,
    pub recording_track: Option<usize>,
    pub last_recorded_position: Option<Instant>,
    pub recording_gap_pending: bool,
    pub recording_trimmed: bool,
    pub poi_search: poi_search::PoiSearchState,
    pub context_menu_point: Option<LonLat>,
    pub notice: Option<(String, Instant)>,
    pub zmp_loaded: Option<(usize, usize)>,
    pub tool: Tool,
    /// In-progress polygon vertices while `Tool::PolygonSelect` is active.
    pub poly_points: Vec<LonLat>,
    pub measurement: crate::map::measurement::State,
    pub imported_paths: Vec<crate::import::ImportedPath>,
    pub imported_areas: Vec<crate::import::ImportedArea>,
    pub selection: Option<Selection>,
    pub last_selection: Option<Selection>,
    pub drag_start: Option<LonLat>,
    pub job: Option<RegionJob>,
    pub export: Option<ExportState>,
    pub export_result: Option<Result<PathBuf, String>>,
    pub chart_job: Option<std::sync::Arc<std::sync::Mutex<ChartJobState>>>,
    /// True until the first-run wizard is completed: no map tiles paint.
    pub first_run_pending: bool,
    /// Parsed catalogues: `(key, display name, catalogue)` where key is a
    /// local file path or a remote URL, for `catalog_cache_key` invalidation.
    pub catalog_views: Vec<(String, String, crate::catalog::Catalog)>,
    /// Tick-box selection in the Chart List tab, keyed by
    /// `selection_key(dest_root, chart number)`.
    pub catalog_selection: HashSet<String>,
    pub catalog_cache_key: Option<PathBuf>,
    pub kap_cache: crate::kap_render::KapRenderCache,
    last_persist: Instant,
}

impl App {
    pub fn new(mut cfg: Config, cli: crate::config::Overrides) -> Result<Self> {
        let mut sources = sources::builtin_sources(cfg.navionics.options());
        let mut zmp_loaded = None;
        if let Some(dir) = cfg.maps_dir() {
            let (extra, mut skipped) = url::templates_from_dir(&dir);
            let existing: HashSet<String> = sources.iter().map(|s| s.id.clone()).collect();
            let extra: Vec<SourceDef> = extra
                .into_iter()
                .filter(|s| {
                    let keep = !existing.contains(&s.id);
                    skipped += usize::from(!keep);
                    keep
                })
                .collect();
            log::info!(
                "loaded {} .zmp templates from {} (skipped {skipped})",
                extra.len(),
                dir.display()
            );
            zmp_loaded = Some((extra.len(), skipped));
            sources.extend(extra);
        }
        // Synthesize a Local Maps source for each imported pack whose
        // chart type is not a built-in/.zmp source (e.g. converted KAP
        // hydrographic packs registered under their own id).
        {
            let mut known: HashSet<String> = sources.iter().map(|s| s.id.clone()).collect();
            let mut synthesized: Vec<SourceDef> = Vec::new();
            for pack in &cfg.packs {
                if known.contains(&pack.source) {
                    continue;
                }
                known.insert(pack.source.clone());
                let path = crate::config::expand_tilde(&pack.path.to_string_lossy());
                let (mut name, mut max_zoom) = (pack.source.clone(), 19u8);
                if let Ok(db) = crate::storage::mbtiles::Mbtiles::open(&path, false) {
                    if let Ok(meta) = db.metadata() {
                        if let Some(n) = meta.get("name") {
                            name = n.clone();
                        }
                        if let Some(z) = meta.get("maxzoom").and_then(|v| v.parse().ok()) {
                            max_zoom = z;
                        }
                    }
                    if let Ok(Some((_, z))) = db.zoom_range() {
                        max_zoom = max_zoom.max(z);
                    }
                }
                synthesized.push(SourceDef {
                    id: pack.source.clone(),
                    name,
                    group: "Local Maps".to_string(),
                    hotkey: None,
                    kind: crate::sources::SourceKind::LocalOnly,
                    overlay: false,
                    max_zoom,
                    referer: None,
                    origin: None,
                    credit: "Local hydrographic charts".to_string(),
                });
            }
            if !synthesized.is_empty() {
                log::info!("synthesized {} local pack source(s) for Local Maps", synthesized.len());
                sources.extend(synthesized);
            }
        }
        // Synthesize Local Maps sources for KAP sets already downloaded
        // in the chart directory's BSB_ROOT (read directly, no import).
        if let Some(library) = cfg.library_dir() {
            let bsb_root = library.join("BSB_ROOT");
            if bsb_root.is_dir() {
                let mut known: HashSet<String> =
                    sources.iter().map(|s| s.id.clone()).collect();
                for set in crate::kap_render::discover_kap_sets(&bsb_root) {
                    let id = format!("kap_{}", set.prefix.to_lowercase());
                    if known.contains(&id) {
                        continue;
                    }
                    known.insert(id.clone());
                    let credit = if set.producer.is_empty() {
                        "Local KAP raster charts".to_string()
                    } else {
                        format!("Local KAP raster charts · {}", set.producer)
                    };
                    sources.push(SourceDef {
                        id,
                        name: set.name,
                        group: "Local Maps".to_string(),
                        hotkey: None,
                        kind: crate::sources::SourceKind::LocalKap {
                            root: bsb_root.clone(),
                            prefix: set.prefix,
                        },
                        overlay: false,
                        max_zoom: 19,
                        referer: None,
                        origin: None,
                        credit,
                    });
                }
            }
        }
        let sources = Arc::new(sources);
        let entries: Vec<(String, PathBuf)> = cfg
            .packs
            .iter()
            .map(|p| {
                (
                    p.source.clone(),
                    crate::config::expand_tilde(&p.path.to_string_lossy()),
                )
            })
            .collect();
        let (packs, pack_problems) = PackSet::open(&entries);
        let pack_infos = packs
            .iter()
            .map(|p| PackInfo {
                label: p.label.clone(),
                zoom: p.db.zoom_range().ok().flatten(),
            })
            .collect();
        let cache_dir = cfg.cache_dir();
        let mode = ModeSwitch::default();
        mode.set(DownloadMode::from_id(&cfg.ui.download_mode));
        let mut loader = Loader::spawn(
            sources.clone(),
            &cache_dir,
            cfg.general.workers,
            mode.clone(),
        )?;
        let base = sources
            .iter()
            .position(|s| !s.overlay && s.id == cli.base(&cfg))
            .or_else(|| sources.iter().position(|s| !s.overlay))
            .unwrap_or(0);
        loader.set_active_source(base);
        cfg.ui
            .overlays
            .retain(|o| sources.iter().any(|s| &s.id == o && s.overlay));
        let gps = match crate::gps::spawn(&cfg.gps, &cfg.gps_log_dir()) {
            Ok(h) => Some(h),
            Err(e) => {
                log::error!("gps service: {e:#}");
                None
            }
        };
        if cli.simulate_gps {
            cfg.gps.auto_connect = false;
            if let Some(g) = &gps {
                g.send(Command::Simulate);
            }
            cfg.ui.show_gps_track = true;
        }
        let (lon, lat) = cli.center(&cfg);
        let viewport = Viewport::new(LonLat::new(lon, lat), cli.zoom(&cfg));
        let forms = Forms {
            gps_device: cfg.gps.device.clone().unwrap_or_else(|| "Auto".into()),
            gps_baud: cfg
                .gps
                .baud
                .map(|b| b.to_string())
                .unwrap_or_else(|| "Auto".into()),
            gps_udp: cfg.gps.udp_port.map(|p| p.to_string()).unwrap_or_default(),
            zooms: vec![cli
                .zoom(&cfg)
                .round()
                .clamp(1.0, sources[base].max_zoom as f32) as u8],
            export_title: "Export".into(),
            export_dir: cfg.general.export_dir.clone(),
            offline_path: crate::config::expand_tilde(&cfg.general.export_dir)
                .to_string_lossy()
                .to_string(),
            offline_source: sources[base].id.clone(),
            import_path: crate::config::expand_tilde("~/Charts")
                .to_string_lossy()
                .to_string(),
            gpx_export_path: crate::config::expand_tilde("~/Charts/navigation.gpx")
                .to_string_lossy()
                .to_string(),
            poi_geojson_path: cfg.general.poi_geojson_path.clone().unwrap_or_default(),
            ..Forms::default()
        };
        log::info!(
            "start: {} sources, {} offline maps ({} problems), cache {}",
            sources.len(),
            packs.len(),
            pack_problems.len(),
            cache_dir.display()
        );
        let mut poi_search = poi_search::PoiSearchState::default();
        if let Some(path) = cfg.general.poi_geojson_path.as_deref() {
            let expanded = crate::config::expand_tilde(path);
            if let Err(error) = poi_search.load_local_geojson(&expanded) {
                log::warn!(
                    "could not load local POI GeoJSON {}: {error:#}",
                    expanded.display()
                );
                poi_search.notice = Some(format!(
                    "Could not reload saved local POI GeoJSON: {error:#}"
                ));
            }
        }
        let first_run_pending = !cfg.general.first_run_done;
        Ok(Self {
            cfg,
            sources,
            packs,
            pack_infos,
            pack_problems,
            viewport,
            textures: TextureCache::new(768),
            loader,
            not_in_packs: HashSet::new(),
            base,
            selection_source: base,
            selection_tab: SelectionTab::Download,
            mode,
            gps,
            map_rect: egui::Rect::NOTHING,
            pointer: None,
            mouse: None,
            stats: PaintStats::default(),
            cache_dir,
            win: Windows {
                first_run_wizard: first_run_pending,
                ..Default::default()
            },
            first_run_pending,
            forms,
            navigation: navigation::State::default(),
            route_draft: None,
            active_route: None,
            recording_track: None,
            last_recorded_position: None,
            recording_gap_pending: false,
            recording_trimmed: false,
            poi_search,
            context_menu_point: None,
            notice: None,
            zmp_loaded,
            tool: Tool::Move,
            poly_points: Vec::new(),
            measurement: crate::map::measurement::State::default(),
            imported_paths: Vec::new(),
            imported_areas: Vec::new(),
            selection: None,
            last_selection: None,
            drag_start: None,
            job: None,
            export: None,
            export_result: None,
            chart_job: None,
            catalog_views: Vec::new(),
            catalog_cache_key: None,
            kap_cache: crate::kap_render::KapRenderCache::default(),
            catalog_selection: HashSet::new(),
            last_persist: Instant::now(),
        })
    }
}
