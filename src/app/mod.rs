pub mod loader;

use crate::config::Config;
use crate::geo::mercator;
use crate::geo::LonLat;
use crate::gps::{Command, Fix, GpsHandle, GpsSnapshot, Status};

use crate::map::overlay::{paint_overlays, Overlays};
use crate::map::painter::{PaintStats, Painter};
use crate::map::textures::{TextureCache, TileKey};
use crate::map::viewport::Viewport;
use crate::map::BACKGROUND;
use crate::sources::{self, url, DownloadMode, ModeSwitch, SourceDef};
use crate::storage::PackSet;
use anyhow::Result;
use eframe::egui;
use loader::Loader;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Read-only summary of one pack for the cache manager.
pub struct PackInfo {
    pub label: String,
    pub zoom: Option<(u8, u8)>,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Windows {
    pub go_to: bool,
    pub about: bool,
    pub gps: bool,
    pub gps_options: bool,
    pub favorites: bool,
    pub placemarks: bool,
    pub add_placemark: bool,
    pub add_favorite: bool,
    pub maps: bool,
    pub layers: bool,
    pub cache_info: bool,
    pub command_line: bool,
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
    pub mode: ModeSwitch,
    pub gps: Option<GpsHandle>,
    pub map_rect: egui::Rect,
    /// Last pointer position anywhere on screen, for Zoom to Cursor.
    pub pointer: Option<egui::Pos2>,
    pub mouse: Option<LonLat>,
    pub stats: PaintStats,
    pub cache_dir: PathBuf,
    pub win: Windows,
    pub forms: Forms,
    pub notice: Option<(String, Instant)>,
    pub zmp_loaded: Option<(usize, usize)>,
    last_persist: Instant,
}

const KEYBOARD_PAN: f32 = 120.0;

impl App {
    pub fn new(mut cfg: Config, cli: crate::config::Overrides) -> Result<Self> {
        let mut sources = sources::builtin_sources(cfg.navionics.options());
        let mut zmp_loaded = None;
        if let Some(dir) = cfg.maps_dir() {
            let (extra, skipped) = url::templates_from_dir(&dir);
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
        let loader = Loader::spawn(sources.clone(), &cache_dir, cfg.general.workers, mode.clone())?;
        let base = sources
            .iter()
            .position(|s| !s.overlay && s.id == cli.base(&cfg))
            .or_else(|| sources.iter().position(|s| !s.overlay))
            .unwrap_or(0);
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
            ..Forms::default()
        };
        log::info!("start: {} sources, {} packs ({} problems), cache {}", sources.len(), packs.len(), pack_problems.len(), cache_dir.display());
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
            mode,
            gps,
            map_rect: egui::Rect::NOTHING,
            pointer: None,
            mouse: None,
            stats: PaintStats::default(),
            cache_dir,
            win: Windows::default(),
            forms,
            notice: None,
            zmp_loaded,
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
        self.base = idx;
        self.cfg.general.base_source = self.sources[idx].id.clone();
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

    /// Wheel/keyboard zoom centres on the pointer unless Zoom to Cursor is off.
    fn zoom_anchor(&self) -> egui::Pos2 {
        if self.cfg.ui.zoom_to_cursor {
            if let Some(p) = self.pointer_over_map() {
                return self.relative(p);
            }
        }
        let half = self.viewport.half();
        egui::pos2(half.x, half.y)
    }

    pub fn go_to(&mut self, lon: f64, lat: f64, zoom: Option<f32>) {
        self.viewport.set_center(LonLat::new(lon, lat));
        if let Some(z) = zoom {
            let half = self.viewport.half();
            self.viewport.zoom_to(z, egui::pos2(half.x, half.y));
        }
    }

    pub fn add_placemark(&mut self, name: &str, p: LonLat) {
        self.cfg.placemarks.push(crate::config::Placemark { name: name.to_owned(), lon: p.lon, lat: p.lat });
        self.notice(format!("Placemark \"{name}\" added at {}", p.format()));
    }

    pub fn add_favorite(&mut self, name: &str) {
        self.cfg.favorites.push(crate::config::Favorite { name: name.to_owned(), center: (self.viewport.center.lon, self.viewport.center.lat), zoom: self.viewport.zoom });
        self.notice(format!("Favorite \"{name}\" added"));
    }

    /// Writes the config back, remembering the current view. The base map is
    /// only recorded when the user chose it in the UI; a `--base` override
    /// must not leak into the saved settings.
    pub fn persist(&mut self) {
        self.cfg.general.center = (self.viewport.center.lon, self.viewport.center.lat);
        self.cfg.general.zoom = self.viewport.zoom;
        if let Err(e) = self.cfg.save() {
            log::warn!("save config: {e:#}");
        }
    }

    pub fn refresh_ports(&mut self) {
        self.forms.ports = crate::gps::device::list_ports();
    }

    pub fn gps_snapshot(&self) -> Option<GpsSnapshot> {
        self.gps.as_ref().and_then(|g| g.with_state(|s| s.snapshot()))
    }
    pub fn gps_status(&self) -> Option<Status> {
        self.gps_snapshot().map(|s| s.status)
    }
    pub fn gps_fix(&self) -> Option<Fix> {
        self.gps_snapshot().and_then(|s| s.fix)
    }
    pub fn gps_live(&self) -> bool {
        self.gps_status().map(|s| s.is_live()).unwrap_or(false)
    }
    pub fn gps_connect(&self, device: Option<String>, baud: Option<u32>) {
        if let Some(g) = &self.gps {
            g.send(Command::ConnectSerial { device, baud });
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

    /// Centre and zoom so every pack of the base source fits the window.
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
            self.notice("No offline charts for this map; nothing to fit");
            return;
        };
        let (minx, miny, maxx, maxy) = (b[0], b[1], b[2], b[3]);
        let (wx0, wy0) = mercator::lonlat_to_world(LonLat::new(minx, maxy), 0);
        let (wx1, wy1) = mercator::lonlat_to_world(LonLat::new(maxx, miny), 0);
        let (w_px, h_px) = ((wx1 - wx0).max(1e-6), (wy1 - wy0).max(1e-6));
        let fit = (self.viewport.screen.x as f64 / w_px).min(self.viewport.screen.y as f64 / h_px);
        let zoom = (fit.log2() - 0.25).clamp(0.0, 22.0) as f32;
        self.viewport.set_center(LonLat::new((minx + maxx) / 2.0, (miny + maxy) / 2.0));
        let half = self.viewport.half();
        self.viewport.zoom_to(zoom, egui::pos2(half.x, half.y));
    }

    fn pointer_over_map(&self) -> Option<egui::Pos2> {
        let p = self.pointer?;
        self.map_rect.contains(p).then_some(p)
    }

    fn relative(&self, p: egui::Pos2) -> egui::Pos2 {
        let d = p - self.map_rect.min;
        egui::pos2(d.x, d.y)
    }

    fn follow_fix(&mut self) {
        if !self.cfg.ui.follow_gps && !self.cfg.ui.centered_gps {
            return;
        }
        let Some(fix) = self.gps_fix().filter(|f| f.valid) else { return };
        let on_screen = self.viewport.lonlat_to_screen(fix.position());
        if self.cfg.ui.centered_gps {
            self.viewport.set_center(fix.position());
        } else {
            let screen = self.viewport.screen;
            let margin = screen * 0.1;
            let inner = egui::Rect::from_min_size(egui::pos2(margin.x, margin.y), screen - 2.0 * margin);
            if !inner.contains(on_screen) {
                self.viewport.set_center(fix.position());
            }
        }
    }

    fn handle_input(&mut self, ctx: &egui::Context, resp: &egui::Response) {
        self.pointer = ctx.input(|i| i.pointer.latest_pos());
        if resp.dragged() {
            self.viewport.pan_by(resp.drag_delta());
        }
        if resp.hovered() {
            let (scroll, pinch) = ctx.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let anchor = self.zoom_anchor();
            if scroll != 0.0 {
                self.viewport.zoom_by(2f32.powf(scroll / 300.0), anchor);
            }
            if pinch != 1.0 {
                self.viewport.zoom_to(self.viewport.zoom + pinch.log2(), anchor);
            }
        }
        self.mouse = self.pointer_over_map().map(|p| self.viewport.screen_to_lonlat(self.relative(p)));
        self.handle_keys(ctx);
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        let (ctrl, none) = (egui::Modifiers::CTRL, egui::Modifiers::NONE);
        let consumed = ctx.input_mut(|i| {
            let mut c = false;
            c |= i.consume_key(none, egui::Key::Plus) | i.consume_key(none, egui::Key::Equals) | i.consume_key(none, egui::Key::PageUp);
            c
        });
        if consumed {
            self.zoom_step(1.0);
        }
        if ctx.input_mut(|i| i.consume_key(none, egui::Key::Minus) | i.consume_key(none, egui::Key::PageDown)) {
            self.zoom_step(-1.0);
        }
        if ctx.input_mut(|i| i.consume_key(none, egui::Key::Home)) {
            self.fit_to_packs();
        }
        if ctx.input_mut(|i| i.consume_key(none, egui::Key::ArrowUp)) {
            self.viewport.pan_by(egui::vec2(0.0, KEYBOARD_PAN));
        }
        if ctx.input_mut(|i| i.consume_key(none, egui::Key::ArrowDown)) {
            self.viewport.pan_by(egui::vec2(0.0, -KEYBOARD_PAN));
        }
        if ctx.input_mut(|i| i.consume_key(none, egui::Key::ArrowLeft)) {
            self.viewport.pan_by(egui::vec2(KEYBOARD_PAN, 0.0));
        }
        if ctx.input_mut(|i| i.consume_key(none, egui::Key::ArrowRight)) {
            self.viewport.pan_by(egui::vec2(-KEYBOARD_PAN, 0.0));
        }
        if ctx.input_mut(|i| i.consume_key(none, egui::Key::F11)) {
            crate::ui::menu::toggle_fullscreen(ctx);
        }
        if ctx.input_mut(|i| i.consume_key(ctrl, egui::Key::I)) {
            self.cfg.ui.night_mode = !self.cfg.ui.night_mode;
        }
        if ctx.input_mut(|i| i.consume_key(ctrl, egui::Key::G)) {
            self.win.go_to = true;
        }
        if ctx.input_mut(|i| i.consume_key(ctrl | egui::Modifiers::ALT, egui::Key::G)) {
            if self.gps_live() { self.gps_disconnect(); } else { self.gps_connect(None, None); }
        }
        if ctx.input_mut(|i| i.consume_key(ctrl | egui::Modifiers::ALT, egui::Key::T)) {
            self.cfg.ui.show_gps_track = !self.cfg.ui.show_gps_track;
        }
        for (key, mode) in [(egui::Key::F5, DownloadMode::CacheOnly), (egui::Key::F6, DownloadMode::InternetOnly), (egui::Key::F7, DownloadMode::CacheAndInternet)] {
            if ctx.input_mut(|i| i.consume_key(ctrl, key)) {
                self.set_download_mode(mode);
            }
        }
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
                let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::drag());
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
                let trail: Vec<LonLat> = if self.cfg.ui.show_gps_track {
                    self.gps.as_ref().and_then(|g| g.with_state(|s| s.trail.iter().copied().collect())).unwrap_or_default()
                } else {
                    Vec::new()
                };
                let fix = self.gps_fix();
                let overlays = Overlays {
                    origin: rect.min,
                    trail: &trail,
                    fix,
                    marks: &self.cfg.placemarks,
                    favorites: &self.cfg.favorites,
                    labels: self.cfg.ui.show_placemark_names,
                };
                paint_overlays(ui, &self.viewport, &overlays);
                if self.cfg.ui.scale_legend {
                    crate::ui::status::scale_legend(ui, self, rect.min, rect.size());
                }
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
        crate::ui::toolbar::zoom_bar(ctx, self);
        crate::ui::gps_panel::windows(ctx, self);
        crate::ui::dialogs::windows(ctx, self);

        let arrived = self.loader.drain(&mut self.textures, ctx);
        if self.last_persist.elapsed() > Duration::from_secs(5) {
            self.persist();
            self.last_persist = Instant::now();
        }
        if self.loader.pending_len() > 0 || arrived > 0 {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }

}
