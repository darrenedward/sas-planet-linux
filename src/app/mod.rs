pub mod input;
pub mod loader;
pub mod navigation;
pub mod region_job;

use crate::config::Config;
use crate::geo::LonLat;
use crate::gps::{Command, GpsHandle, GpsSnapshot, Status};
use crate::map::painter::{PaintStats, Painter};
use crate::map::selection::Selection;
use crate::map::textures::{TextureCache, TileKey};
use crate::map::viewport::Viewport;
use crate::map::BACKGROUND;
use crate::sources::{self, url, DownloadMode, ModeSwitch, SourceDef};
use crate::storage::export::{ExportProgress, ExportRequest};
use crate::storage::PackSet;
use anyhow::Result;
use eframe::egui;
use loader::Loader;
use region_job::RegionJob;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Read-only summary of one offline map opened by the user.
pub struct PackInfo {
    pub label: String,
    pub zoom: Option<(u8, u8)>,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Windows {
    pub go_to: bool,
    pub anchor_watch: bool,
    pub about: bool,
    pub gps: bool,
    pub gps_options: bool,
    pub options: bool,
    pub favorites: bool,
    pub placemarks: bool,
    pub add_placemark: bool,
    pub add_favorite: bool,
    pub maps: bool,
    pub layers: bool,
    pub cache_info: bool,
    pub command_line: bool,
    pub selection_manager: bool,
    pub by_coordinates: bool,
    pub open_offline: bool,
    pub import: bool,
}

/// The mouse tool, as on SAS.Planet's Main toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Move,
    RectSelect,
    PolygonSelect,
    MeasureDistance,
    MeasureCircle,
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
    pub import_path: String,
    pub coords: [f64; 4],
    pub nmea_out: String,
    pub map_filter: String,
    pub options_tab: usize,
    pub mark_position: Option<LonLat>,
    pub mark_lon: f64,
    pub mark_lat: f64,
    pub mark_form_initialized: bool,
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
            log::info!("loaded {} .zmp templates from {} (skipped {skipped})", extra.len(), dir.display());
            zmp_loaded = Some((extra.len(), skipped));
            sources.extend(extra);
        }
        let sources = Arc::new(sources);
        let entries: Vec<(String, PathBuf)> = cfg
            .packs
            .iter()
            .map(|p| (p.source.clone(), crate::config::expand_tilde(&p.path.to_string_lossy())))
            .collect();
        let (packs, pack_problems) = PackSet::open(&entries);
        let pack_infos = packs
            .iter()
            .map(|p| PackInfo { label: p.label.clone(), zoom: p.db.zoom_range().ok().flatten() })
            .collect();
        let cache_dir = cfg.cache_dir();
        let mode = ModeSwitch::default();
        mode.set(DownloadMode::from_id(&cfg.ui.download_mode));
        let mut loader = Loader::spawn(sources.clone(), &cache_dir, cfg.general.workers, mode.clone())?;
        let base = sources
            .iter()
            .position(|s| !s.overlay && s.id == cli.base(&cfg))
            .or_else(|| sources.iter().position(|s| !s.overlay))
            .unwrap_or(0);
        loader.set_active_source(base);
        cfg.ui.overlays.retain(|o| sources.iter().any(|s| &s.id == o && s.overlay));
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
            gps_baud: cfg.gps.baud.map(|b| b.to_string()).unwrap_or_else(|| "Auto".into()),
            gps_udp: cfg.gps.udp_port.map(|p| p.to_string()).unwrap_or_default(),
            zooms: vec![cli.zoom(&cfg).round().clamp(1.0, sources[base].max_zoom as f32) as u8],
            export_title: "Export".into(),
            export_dir: cfg.general.export_dir.clone(),
            offline_path: crate::config::expand_tilde(&cfg.general.export_dir).to_string_lossy().to_string(),
            offline_source: sources[base].id.clone(),
            import_path: crate::config::expand_tilde("~/Charts").to_string_lossy().to_string(),
            ..Forms::default()
        };
        log::info!("start: {} sources, {} offline maps ({} problems), cache {}", sources.len(), packs.len(), pack_problems.len(), cache_dir.display());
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
            win: Windows::default(),
            forms,
            navigation: navigation::State::default(),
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
            last_persist: Instant::now(),
        })
    }

    pub fn notice(&mut self, msg: impl Into<String>) {
        self.notice = Some((msg.into(), Instant::now()));
    }

    pub fn set_base(&mut self, idx: usize) {
        if self.sources[idx].overlay {
            return;
        }
        let previous = self.base;
        if previous != idx
            && self
                .job
                .as_ref()
                .is_some_and(|job| job.source == previous)
        {
            self.job = None;
            self.notice("Base map changed; the previous chart download was cancelled");
        }
        self.base = idx;
        self.selection_source = idx;
        self.loader.set_active_source(idx);
        self.cfg.general.base_source = self.sources[idx].id.clone();
        let max = self.sources[idx].max_zoom.max(1);
        self.forms.zooms.retain(|z| *z <= max);
        if self.forms.zooms.is_empty() {
            self.forms.zooms.push(max);
        }
    }

    pub fn overlay_on(&self, idx: usize) -> bool {
        let id = &self.sources[idx].id;
        self.cfg.ui.overlays.iter().any(|o| o == id)
    }

    pub fn overlay_indices(&self) -> Vec<usize> {
        self.cfg.ui.overlays.iter().filter_map(|o| self.sources.iter().position(|s| &s.id == o)).collect()
    }

    pub fn toggle_overlay(&mut self, idx: usize) {
        let id = self.sources[idx].id.clone();
        if let Some(pos) = self.cfg.ui.overlays.iter().position(|o| o == &id) {
            self.cfg.ui.overlays.remove(pos);
        } else {
            self.cfg.ui.overlays.push(id);
        }
    }

    pub fn download_mode(&self) -> DownloadMode {
        self.mode.get()
    }

    pub fn set_download_mode(&mut self, mode: DownloadMode) {
        self.mode.set(mode);
        self.cfg.ui.download_mode = mode.id().into();
        self.loader.reset_failures();
        self.notice(format!("Source: {}", mode.label()));
    }

    pub fn zoom_step(&mut self, steps: f32) {
        let anchor = self.zoom_anchor();
        self.viewport.zoom_to(self.viewport.zoom + steps, anchor);
    }

    pub fn go_to(&mut self, lon: f64, lat: f64, zoom: Option<f32>) {
        self.viewport.set_center(LonLat::new(lon, lat));
        if let Some(z) = zoom {
            let half = self.viewport.half();
            self.viewport.zoom_to(z, egui::pos2(half.x, half.y));
        }
    }

    pub fn navigate_to(&mut self, position: LonLat) {
        self.navigation.set_destination(position);
        self.notice(format!("Direct destination set: {}", position.format()));
    }

    pub fn clear_navigation(&mut self) {
        self.navigation.clear_destination();
        self.notice("Direct navigation cleared");
    }

    pub fn drop_anchor(&mut self, position: LonLat) {
        self.navigation.set_anchor(position, self.cfg.navigation.anchor_radius_m);
        self.win.anchor_watch = true;
        self.notice(format!("Anchor watch set at {}", position.format()));
    }

    pub fn drop_anchor_at_gps(&mut self) -> bool {
        let Some(position) = self.gps_fix().filter(|fix| fix.valid).map(|fix| fix.position()) else {
            self.notice("Anchor watch needs a valid GPS fix");
            return false;
        };
        self.drop_anchor(position);
        true
    }

    pub fn clear_anchor(&mut self) {
        self.navigation.clear_anchor();
        self.win.anchor_watch = false;
        self.notice("Anchor watch cleared");
    }

    pub fn update_anchor_alarm(&mut self) -> bool {
        if let Some(position) = self.fresh_gps_position() {
            if let Some(distance) = self.navigation.update_anchor(position) {
                let radius = self.navigation.anchor.map(|anchor| anchor.radius_m).unwrap_or_default();
                self.notice(format!(
                    "ANCHOR ALARM: vessel is {} from the anchor (limit {})",
                    crate::gps::format_distance(distance),
                    crate::gps::format_distance(radius),
                ));
                return true;
            }
        }
        false
    }

    pub fn add_placemark(&mut self, name: &str, p: LonLat) {
        self.cfg.placemarks.push(crate::config::Placemark { name: name.to_owned(), lon: p.lon, lat: p.lat });
        self.notice(format!("Mark \"{name}\" added at {}", p.format()));
    }

    pub fn open_mark_at(&mut self, position: LonLat) {
        self.forms.mark_position = Some(position);
        self.forms.mark_form_initialized = false;
        self.forms.name.clear();
        self.win.add_placemark = true;
    }

    pub fn add_favorite(&mut self, name: &str) {
        self.cfg.favorites.push(crate::config::Favorite { name: name.to_owned(), center: (self.viewport.center.lon, self.viewport.center.lat), zoom: self.viewport.zoom });
        self.notice(format!("Saved view \"{name}\" added"));
    }

    /// Writes the config back, remembering the current view.
    pub fn persist(&mut self) {
        self.cfg.general.center = (self.viewport.center.lon, self.viewport.center.lat);
        self.cfg.general.zoom = self.viewport.zoom;
        self.cfg.general.export_dir = self.forms.export_dir.clone();
        if let Err(e) = self.cfg.save() {
            log::warn!("save config: {e:#}");
        }
    }

    // ----- selection -------------------------------------------------------

    pub fn set_tool(&mut self, tool: Tool) {
        if let Some(mode) = match tool {
            Tool::MeasureDistance => Some(crate::map::measurement::Mode::Distance),
            Tool::MeasureCircle => Some(crate::map::measurement::Mode::Circle),
            _ => None,
        } {
            self.measurement.activate(mode);
        } else if self.measurement.mode.is_some() {
            self.measurement.deactivate();
        }
        self.tool = tool;
        self.drag_start = None;
        if tool != Tool::PolygonSelect {
            self.poly_points.clear();
        }
    }

    /// Close the in-progress polygon into a `Selection::Polygon`.
    pub fn finish_polygon(&mut self) {
        if self.poly_points.len() >= 3 {
            let pts = std::mem::take(&mut self.poly_points);
            self.set_selection(Selection::Polygon(pts));
            self.win.selection_manager = true;
        } else {
            self.poly_points.clear();
        }
        self.set_tool(Tool::Move);
    }

    /// Cancel an in-progress polygon.
    pub fn cancel_polygon(&mut self) {
        self.poly_points.clear();
        self.set_tool(Tool::Move);
    }

    pub fn set_selection(&mut self, sel: Selection) {
        if !sel.is_empty() {
            self.last_selection = Some(sel.clone());
        }
        self.selection = Some(sel.clone());
        let b = sel.bounds();
        self.forms.coords = [b.west, b.south, b.east, b.north];
    }

    pub fn select_visible(&mut self) {
        let sel = Selection::from_visible(&self.viewport);
        self.set_selection(sel);
    }

    pub fn open_offline_map(&mut self, path: &str, source_id: &str) {
        let path = crate::config::expand_tilde(path);
        match self.packs.add(source_id, &path) {
            Ok(()) => {
                let label = path.file_stem().and_then(|s| s.to_str()).unwrap_or("offline map").to_owned();
                self.pack_infos.push(PackInfo { label, zoom: None });
                self.not_in_packs.clear();
                self.notice(format!("Opened {} as {}", path.display(), source_id));
            }
            Err(e) => self.notice(format!("Could not open {}: {e:#}", path.display())),
        }
    }

    pub fn import_file(&mut self, path: &str) -> bool {
        let path = crate::config::expand_tilde(path);
        match crate::import::from_file(&path) {
            Ok(document) => {
                let placemarks = document.placemarks.len();
                let paths = document.paths.len();
                let areas = document.areas.len();
                self.cfg.placemarks.extend(document.placemarks.into_iter().map(|mark| crate::config::Placemark {
                    name: mark.name,
                    lon: mark.position.lon,
                    lat: mark.position.lat,
                }));
                self.imported_paths.extend(document.paths);
                self.imported_areas.extend(document.areas);
                if let Some(area) = self.imported_areas.last() {
                    self.set_selection(Selection::Polygon(area.points.clone()));
                    self.win.selection_manager = true;
                }
                if placemarks == 0 && paths == 0 && areas == 0 {
                    self.notice(format!("No supported geometry found in {}", path.display()));
                } else {
                    self.notice(format!("Imported {placemarks} placemarks, {paths} paths, {areas} areas"));
                }
                true
            }
            Err(error) => {
                self.notice(format!("Could not import {}: {error:#}", path.display()));
                false
            }
        }
    }

    // ----- download / export ----------------------------------------------

    pub fn start_download(&mut self) {
        let Some(sel) = self.selection.clone().filter(|s| !s.is_empty()) else {
            self.notice("No selection to download");
            return;
        };
        if self.download_mode() == DownloadMode::CacheOnly {
            self.notice("Source is set to Cache only; switch to Internet && Cache to download");
            return;
        }
        if self.forms.zooms.is_empty() {
            self.notice("Select at least one zoom level");
            return;
        }
        let zooms = self.forms.zooms.clone();
        self.loader.reset_failures();
        self.job = Some(RegionJob::new(self.selection_source, sel, zooms));
    }

    pub fn cancel_job(&mut self) {
        if let Some(job) = &mut self.job {
            job.cancel = true;
        }
    }

    /// Feeds the downloader from the running job and counts its arrivals.
    fn drive_job(&mut self, arrivals: &[loader::Arrival]) {
        let Some(job) = &mut self.job else { return };
        for a in arrivals {
            if a.source == job.source {
                job.on_response(a.tile, a.ok, a.bytes);
            }
        }
        let source = job.source;
        let want = (region_job::IN_FLIGHT_LIMIT - job.in_flight()).min(job.remaining());
        let batch = if job.cancel { Vec::new() } else { job.next_batch(want) };
        for tile in batch {
            self.loader.request_raw(source, tile);
        }
        if job.finished() {
            let (done, failed, bytes, cancel) = (job.done, job.failed, job.bytes, job.cancel);
            self.notice(format!(
                "Download {} — {done} tiles ({} failed, {})",
                if cancel { "cancelled" } else { "finished" },
                failed,
                crate::storage::export::format_bytes(bytes)
            ));
            self.loader.reset_failures();
            self.job = None;
        }
    }

    pub fn start_export(&mut self) {
        let Some(sel) = self.selection.clone() else { return };
        if self.forms.zooms.is_empty() {
            self.export_result = Some(Err("Select at least one zoom level".into()));
            return;
        }
        let zooms = self.forms.zooms.clone();
        let source = self.sources[self.selection_source].clone();
        let dir = crate::config::expand_tilde(&self.forms.export_dir);
        let file = crate::storage::export::default_file_name(&self.forms.export_title, &source, &zooms);
        let out_path = dir.join(file);
        let req = ExportRequest {
            cache_path: self.cache_dir.join(format!("{}.mbtiles", source.id)),
            source,
            selection: sel.clone(),
            zooms,
            out_path: out_path.clone(),
            title: self.forms.export_title.trim().to_owned(),
        };
        match crate::storage::export::spawn(req) {
            Ok(progress) => {
                self.export_result = None;
                self.export = Some(ExportState { progress, out_path });
            }
            Err(e) => self.export_result = Some(Err(format!("{e:#}"))),
        }
    }

    pub fn cancel_export(&mut self) {
        if let Some(ex) = &self.export {
            ex.progress.cancel.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }

    fn check_export(&mut self) {
        let Some(ex) = &self.export else { return };
        if !ex.progress.done.load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        let result = match ex.progress.error.lock().ok().and_then(|e| e.clone()) {
            Some(err) => Err(err),
            None => Ok(ex.out_path.clone()),
        };
        self.export = None;
        self.export_result = Some(result);
    }

    // ----- gps -------------------------------------------------------------

    pub fn refresh_ports(&mut self) {
        self.forms.ports = crate::gps::device::list_ports();
    }

    pub fn gps_snapshot(&self) -> Option<GpsSnapshot> {
        self.gps.as_ref().and_then(|g| g.with_state(|s| s.snapshot()))
    }
    pub fn gps_status(&self) -> Option<Status> {
        self.gps_snapshot().map(|s| s.status)
    }
    pub fn gps_fix(&self) -> Option<crate::gps::Fix> {
        self.gps_snapshot().and_then(|s| s.fix)
    }
    pub fn fresh_gps_position(&self) -> Option<LonLat> {
        self.gps_snapshot()
            .filter(|snapshot| snapshot.status.is_live() && !snapshot.is_stale(Duration::from_secs(5)))
            .and_then(|snapshot| snapshot.fix)
            .filter(|fix| fix.valid)
            .map(|fix| fix.position())
    }
    pub fn gps_live(&self) -> bool {
        self.gps_status().map(|s| s.is_live()).unwrap_or(false)
    }
    pub fn gps_connect(&self, device: Option<String>, baud: Option<u32>) {
        if let Some(g) = &self.gps {
            // Fall back to the saved GPS options when no explicit choice is passed,
            // so a port/baud picked in GPS Options is actually used on connect (B1).
            let (device, baud) = resolve_connect(&self.cfg.gps, device, baud);
            g.send(Command::ConnectSerial { device, baud });
        }
    }
    /// Push current GPS options to the running GPS service (B2 / G5).
    /// Send a raw NMEA/command line to a serial receiver (G8).
    pub fn gps_send_nmea(&self, line: &str) {
        if let Some(g) = &self.gps {
            g.send(Command::SendNmea(line.to_owned()));
        }
    }
    pub fn gps_apply_config(&self) {
        if let Some(g) = &self.gps {
            g.send(Command::UpdateConfig(self.cfg.gps.clone()));
        }
    }
    pub fn gps_disconnect(&self) {
        if let Some(g) = &self.gps {
            g.send(Command::Disconnect);
        }
    }
    pub fn gps_clear_track(&self) {
        if let Some(g) = &self.gps {
            g.send(Command::ClearTrail);
        }
    }
    pub fn gps_simulate(&self) {
        if let Some(g) = &self.gps {
            g.send(Command::Simulate);
        }
    }
    pub fn gps_listen_udp(&self, port: u16) {
        if let Some(g) = &self.gps {
            g.send(Command::ListenUdp(port));
        }
    }

    /// Centre and zoom so every offline map of the base source fits the window.
    pub fn fit_to_packs(&mut self) {
        let source_id = self.sources[self.base].id.clone();
        let mut bounds: Option<[f64; 4]> = None;
        for pack in self.packs.iter().filter(|p| p.source_id == source_id) {
            let Ok(meta) = pack.db.metadata() else { continue };
            let Some(b) = meta.get("bounds").and_then(|b| parse_bounds(b)) else { continue };
            bounds = Some(match bounds {
                None => b,
                Some(o) => [o[0].min(b[0]), o[1].min(b[1]), o[2].max(b[2]), o[3].max(b[3])],
            });
        }
        let Some(b) = bounds else {
            self.notice("No offline map for this source; nothing to fit");
            return;
        };
        let (minx, miny, maxx, maxy) = (b[0], b[1], b[2], b[3]);
        let (wx0, wy0) = crate::geo::mercator::lonlat_to_world(LonLat::new(minx, maxy), 0);
        let (wx1, wy1) = crate::geo::mercator::lonlat_to_world(LonLat::new(maxx, miny), 0);
        let (w_px, h_px) = ((wx1 - wx0).max(1e-6), (wy1 - wy0).max(1e-6));
        let fit = (self.viewport.screen.x as f64 / w_px).min(self.viewport.screen.y as f64 / h_px);
        let zoom = (fit.log2() - 0.25).clamp(0.0, 22.0) as f32;
        self.viewport.set_center(LonLat::new((minx + maxx) / 2.0, (miny + maxy) / 2.0));
        let half = self.viewport.half();
        self.viewport.zoom_to(zoom, egui::pos2(half.x, half.y));
    }

    fn expire_notice(&mut self) {
        if self.notice.as_ref().is_some_and(|(_, at)| at.elapsed() > Duration::from_secs(6)) {
            self.notice = None;
        }
    }
}

fn parse_bounds(text: &str) -> Option<[f64; 4]> {
    let mut parts = text.split(',').map(|p| p.trim().parse::<f64>().ok());
    Some([parts.next()??, parts.next()??, parts.next()??, parts.next()??])
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.textures.tick();
        crate::ui::apply_style(ctx, self.cfg.ui.night_mode);
        self.expire_notice();
        self.follow_fix();
        if self.update_anchor_alarm() {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                egui::UserAttentionType::Critical,
            ));
        }
        self.check_export();

        egui::TopBottomPanel::top("top-chrome").show(ctx, |ui| {
            ui.add_space(2.0);
            crate::ui::menu::bar(ui, self);
            ui.add_space(2.0);
            crate::ui::toolbar::bar(ui, self);
            ui.add_space(2.0);
        });
        if self.cfg.ui.layers_panel {
            crate::ui::layers_panel::show(ctx, self);
        }

        let mut map_response = None;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
                self.map_rect = rect;
                self.viewport.screen = rect.size();
                ui.painter().rect_filled(rect, 0.0, BACKGROUND);
                let tint = crate::ui::night_tint(self.cfg.ui.night_mode);
                let overlays = self.overlay_indices();
                let opacity = self.cfg.ui.opacity;
                let base = self.base;
                let fallback = self.cfg.ui.lower_zoom_fallback;
                let mut painter = Painter {
                    vp: &self.viewport,
                    sources: &self.sources,
                    textures: &mut self.textures,
                    loader: &mut self.loader,
                    packs: &self.packs,
                    not_in_packs: &mut self.not_in_packs,
                    lower_zoom_fallback: fallback,
                    request_missing: true,
                    origin: rect.min,
                };
                self.stats = painter.paint_layer(ui, base, tint);
                let overlay_tint = egui::Color32::from_white_alpha((opacity.clamp(0.0, 1.0) * 255.0) as u8);
                for overlay in overlays {
                    painter.paint_layer(ui, overlay, overlay_tint);
                }
                crate::map::grid::paint(
                    ui,
                    &self.viewport,
                    rect.min,
                    crate::map::grid::Mode::from_id(&self.cfg.ui.lat_lon_grid),
                    self.cfg.ui.tile_boundaries,
                    self.cfg.ui.night_mode,
                );
                let trail: Vec<LonLat> = if self.cfg.ui.show_gps_track {
                    self.gps.as_ref().and_then(|g| g.with_state(|s| s.trail.iter().copied().collect())).unwrap_or_default()
                } else {
                    Vec::new()
                };
                let fix = self.gps_fix();
                let marks = std::mem::take(&mut self.cfg.placemarks);
                let favorites = std::mem::take(&mut self.cfg.favorites);
                crate::map::overlay::paint_overlays(
                    ui,
                    &self.viewport,
                    &crate::map::overlay::Overlays {
                        origin: rect.min,
                        trail: &trail,
                        fix,
                        marks: &marks,
                        favorites: &favorites,
                        paths: &self.imported_paths,
                        areas: &self.imported_areas,
                        destination: self.navigation.destination,
                        anchor: self.navigation.anchor.map(|anchor| crate::map::overlay::AnchorOverlay {
                            position: anchor.position,
                            radius_m: anchor.radius_m,
                            alarmed: anchor.alarmed,
                        }),
                        labels: self.cfg.ui.show_placemark_names,
                    },
                );
                self.cfg.placemarks = marks;
                self.cfg.favorites = favorites;
        if let Some(sel) = &self.selection {
            sel.paint(ui, &self.viewport, rect.min);
        }
        crate::map::measurement::paint(ui, &self.viewport, rect.min, &self.measurement);
                if self.tool == Tool::PolygonSelect && !self.poly_points.is_empty() {
                    let origin = rect.min.to_vec2();
                    let mut pts: Vec<egui::Pos2> = self.poly_points.iter().map(|p| self.viewport.lonlat_to_screen(*p) + origin).collect();
                    if let Some(m) = self.mouse { pts.push(self.viewport.lonlat_to_screen(m) + origin); }
                    crate::map::selection::paint_shape(ui, &pts, false);
                }
                if self.cfg.ui.scale_legend {
                    crate::ui::status::scale_legend(ui, self, rect.min, rect.size());
                }
                crate::ui::navigation::map_context_menu(ctx, self, &resp);
                map_response = Some(resp);
            });

        if let Some(resp) = map_response {
            self.handle_input(ctx, &resp);
        }
        if self.cfg.ui.status_bar {
            egui::TopBottomPanel::bottom("status-bar").show(ctx, |ui| crate::ui::status::bar(ui, self));
        }
        if self.cfg.ui.minimap {
            crate::ui::minimap::show(ctx, self);
        }
        if self.cfg.ui.show_compass {
            crate::ui::compass::show(ctx, self);
        }
        if self.cfg.ui.toolbar_zoom {
            crate::ui::toolbar::zoom_bar(ctx, self);
        }
        crate::ui::gps_panel::windows(ctx, self);
        crate::ui::measurement::window(ctx, self);
        crate::ui::selection_manager::window(ctx, self);
        crate::ui::manager_windows::windows(ctx, self);
        crate::ui::dialogs::windows(ctx, self);
        crate::ui::navigation::alarm_banner(ctx, self);

        let arrivals = self.loader.drain(&mut self.textures, ctx);
        self.drive_job(&arrivals);
        if self.last_persist.elapsed() > Duration::from_secs(5) {
            self.persist();
            self.last_persist = Instant::now();
        }
        if self.loader.pending_len() > 0 || !arrivals.is_empty() {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }
}

/// B1: explicit choice wins; otherwise fall back to saved GPS options.
fn resolve_connect(cfg: &crate::config::GpsConfig, device: Option<String>, baud: Option<u32>) -> (Option<String>, Option<u32>) {
    (device.or_else(|| cfg.device.clone()), baud.or(cfg.baud))
}

#[cfg(test)]
mod gps_connect_tests {
    use super::*;

    #[test]
    fn b1_explicit_choice_wins_else_saved_options() {
        let cfg = crate::config::GpsConfig { device: Some("/dev/ttyUSB1".into()), baud: Some(9600), ..Default::default() };
        assert_eq!(resolve_connect(&cfg, None, None), (Some("/dev/ttyUSB1".into()), Some(9600)));
        assert_eq!(resolve_connect(&cfg, Some("/dev/ttyUSB9".into()), Some(115200)), (Some("/dev/ttyUSB9".into()), Some(115200)));
        assert_eq!(resolve_connect(&cfg, None, Some(4800)), (Some("/dev/ttyUSB1".into()), Some(4800)));
    }
}
