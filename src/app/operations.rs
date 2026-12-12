use super::*;
use crate::gps::{Command, GpsSnapshot, Status};
use crate::sources::DownloadMode;
use crate::storage::export::ExportRequest;
use std::time::Duration;

/// Suggest the chart type (source id) for an MBTiles file from its name,
/// e.g. `Napier.Navionics Marine Charts.Z10-Z24.mbtiles` -> `navionics`.
/// Matches whole dot-separated segments against source names/ids, then
/// falls back to a substring search (longest matching name wins).
pub fn suggest_offline_source(sources: &[SourceDef], path: &std::path::Path) -> Option<String> {
    let stem = path.file_stem()?.to_str()?;
    fn name_of(s: &SourceDef) -> &str {
        s.name.split(" (").next().unwrap_or(&s.name).trim()
    }
    for segment in stem.split('.') {
        let segment = segment.trim();
        if let Some(s) = sources
            .iter()
            .find(|s| segment.eq_ignore_ascii_case(&s.id) || segment.eq_ignore_ascii_case(name_of(s)))
        {
            return Some(s.id.clone());
        }
    }
    let lower = stem.to_lowercase();
    sources
        .iter()
        .filter(|s| lower.contains(&name_of(s).to_lowercase()))
        .max_by_key(|s| name_of(s).len())
        .map(|s| s.id.clone())
}

impl App {
    pub fn notice(&mut self, msg: impl Into<String>) {
        self.notice = Some((msg.into(), Instant::now()));
    }

    pub fn set_base(&mut self, idx: usize) {
        if self.sources[idx].overlay {
            return;
        }
        let previous = self.base;
        if previous != idx && self.job.as_ref().is_some_and(|job| job.source == previous) {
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
        self.cfg
            .ui
            .overlays
            .iter()
            .filter_map(|o| self.sources.iter().position(|s| &s.id == o))
            .collect()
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
        self.notice(match mode {
            DownloadMode::LocalOnly => {
                "Source: Local only — only your imported packs will show (no downloads)"
                    .to_string()
            }
            DownloadMode::CacheOnly => {
                "Source: Cache only — online tiles are off; uncached areas will be blank"
                    .to_string()
            }
            _ => format!("Source: {}", mode.label()),
        });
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
        self.active_route = None;
        self.navigation.set_destination(position);
        self.notice(format!("Direct destination set: {}", position.format()));
    }

    pub fn clear_navigation(&mut self) {
        self.active_route = None;
        self.navigation.clear_destination();
        self.notice("Direct navigation cleared");
    }

    pub fn drop_anchor(&mut self, position: LonLat) {
        self.navigation
            .set_anchor(position, self.cfg.navigation.anchor_radius_m);
        self.win.anchor_watch = true;
        self.notice(format!("Anchor watch set at {}", position.format()));
    }

    pub fn drop_anchor_at_gps(&mut self) -> bool {
        let Some(position) = self
            .gps_fix()
            .filter(|fix| fix.valid)
            .map(|fix| fix.position())
        else {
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
                let radius = self
                    .navigation
                    .anchor
                    .map(|anchor| anchor.radius_m)
                    .unwrap_or_default();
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
        if self.tool == Tool::RouteBuild && tool != Tool::RouteBuild {
            self.route_draft = None;
            self.forms.route_name.clear();
            self.forms.route_description.clear();
        }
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

    /// Import an offline MBTiles pack under a chart type (source).
    /// Saved to config so it is still there next start. When that source
    /// is selected as the base map, tiles inside the pack's coverage are
    /// painted from this file instead of the internet.
    pub fn open_offline_map(&mut self, path: &str, source_id: &str) -> bool {
        let path = crate::config::expand_tilde(path);
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        if ext == "kap" || ext == "bsb" {
            self.notice(
                "KAP charts are official raster charts, not MBTiles packs. \
                 Download them with Operations > Download Official Charts, \
                 then use the Charts tab — rendering them in the app is the next step.",
            );
            return false;
        }
        if ext == "pmtiles" {
            self.notice("PMTiles import is not supported yet; convert the file to MBTiles first.");
            return false;
        }
        match self.packs.add(source_id, &path) {
            Ok(()) => {
                let label = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("offline map")
                    .to_owned();
                self.pack_infos.push(PackInfo { label, zoom: None });
                self.not_in_packs.clear();
                // Persist so the import survives a restart.
                let stored = path.to_string_lossy().to_string();
                if !self
                    .cfg
                    .packs
                    .iter()
                    .any(|p| p.source == source_id && p.path.to_string_lossy() == stored)
                {
                    self.cfg.packs.push(crate::config::PackConfig {
                        path: path.clone(),
                        source: source_id.to_string(),
                    });
                    if let Err(e) = self.cfg.save() {
                        self.notice(format!(
                            "Opened {} as {source_id} (could not save settings: {e:#})",
                            path.display()
                        ));
                        return true;
                    }
                }
                self.notice(format!("Imported {} as {}", path.display(), source_id));
                true
            }
            Err(e) => {
                self.notice(format!("Could not open {}: {e:#}", path.display()));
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
        match self.download_mode() {
            DownloadMode::CacheOnly => {
                self.notice("Source is set to Cache only; switch to Internet && Cache to download");
                return;
            }
            DownloadMode::LocalOnly => {
                self.notice("Source is set to Local only; switch to Internet && Cache to download");
                return;
            }
            _ => {}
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
    pub(super) fn drive_job(&mut self, arrivals: &[loader::Arrival]) {
        let Some(job) = &mut self.job else { return };
        for a in arrivals {
            if a.source == job.source {
                job.on_response(a.tile, a.ok, a.bytes);
            }
        }
        let source = job.source;
        let want = (region_job::IN_FLIGHT_LIMIT - job.in_flight()).min(job.remaining());
        let batch = if job.cancel {
            Vec::new()
        } else {
            job.next_batch(want)
        };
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
        let Some(sel) = self.selection.clone() else {
            return;
        };
        if self.forms.zooms.is_empty() {
            self.export_result = Some(Err("Select at least one zoom level".into()));
            return;
        }
        let zooms = self.forms.zooms.clone();
        let source = self.sources[self.selection_source].clone();
        let dir = crate::config::expand_tilde(&self.forms.export_dir);
        let file =
            crate::storage::export::default_file_name(&self.forms.export_title, &source, &zooms);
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
            ex.progress
                .cancel
                .store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }

    pub(super) fn check_export(&mut self) {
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
        self.gps
            .as_ref()
            .and_then(|g| g.with_state(|s| s.snapshot()))
    }
    pub fn gps_status(&self) -> Option<Status> {
        self.gps_snapshot().map(|s| s.status)
    }
    pub fn gps_fix(&self) -> Option<crate::gps::Fix> {
        self.gps_snapshot().and_then(|s| s.fix)
    }
    pub fn fresh_gps_position(&self) -> Option<LonLat> {
        self.gps_snapshot()
            .filter(|snapshot| {
                snapshot.status.is_live() && !snapshot.is_stale(Duration::from_secs(5))
            })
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
            let Ok(meta) = pack.db.metadata() else {
                continue;
            };
            let Some(b) = meta.get("bounds").and_then(|b| parse_bounds(b)) else {
                continue;
            };
            bounds = Some(match bounds {
                None => b,
                Some(o) => [
                    o[0].min(b[0]),
                    o[1].min(b[1]),
                    o[2].max(b[2]),
                    o[3].max(b[3]),
                ],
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
        self.viewport
            .set_center(LonLat::new((minx + maxx) / 2.0, (miny + maxy) / 2.0));
        let half = self.viewport.half();
        self.viewport.zoom_to(zoom, egui::pos2(half.x, half.y));
    }

    pub(super) fn expire_notice(&mut self) {
        if self
            .notice
            .as_ref()
            .is_some_and(|(_, at)| at.elapsed() > Duration::from_secs(6))
        {
            self.notice = None;
        }
    }
}

fn parse_bounds(text: &str) -> Option<[f64; 4]> {
    let mut parts = text.split(',').map(|p| p.trim().parse::<f64>().ok());
    Some([
        parts.next()??,
        parts.next()??,
        parts.next()??,
        parts.next()??,
    ])
}

/// B1: explicit choice wins; otherwise fall back to saved GPS options.
pub(super) fn resolve_connect(
    cfg: &crate::config::GpsConfig,
    device: Option<String>,
    baud: Option<u32>,
) -> (Option<String>, Option<u32>) {
    (device.or_else(|| cfg.device.clone()), baud.or(cfg.baud))
}

#[cfg(test)]
mod gps_connect_tests {
    use super::*;

    #[test]
    fn b1_explicit_choice_wins_else_saved_options() {
        let cfg = crate::config::GpsConfig {
            device: Some("/dev/ttyUSB1".into()),
            baud: Some(9600),
            ..Default::default()
        };
        assert_eq!(
            resolve_connect(&cfg, None, None),
            (Some("/dev/ttyUSB1".into()), Some(9600))
        );
        assert_eq!(
            resolve_connect(&cfg, Some("/dev/ttyUSB9".into()), Some(115200)),
            (Some("/dev/ttyUSB9".into()), Some(115200))
        );
        assert_eq!(
            resolve_connect(&cfg, None, Some(4800)),
            (Some("/dev/ttyUSB1".into()), Some(4800))
        );
    }
}

#[cfg(test)]
mod suggest_tests {
    use super::*;

    fn source(id: &str, name: &str) -> SourceDef {
        SourceDef {
            id: id.into(),
            name: name.into(),
            group: "Marine maps".into(),
            hotkey: None,
            kind: crate::sources::SourceKind::Template {
                url: "https://example.invalid/{z}/{x}/{y}.png".into(),
            },
            overlay: false,
            max_zoom: 18,
            referer: None,
            origin: None,
            credit: String::new(),
        }
    }

    #[test]
    fn suggest_matches_filename_segments_to_source_names() {
        let sources = vec![
            source("navionics", "Navionics Marine Charts"),
            source("navionics_sonar", "Navionics SonarChart"),
            source("C-Map_Basic", "C-Map_Basic (https://example.invalid)"),
        ];
        assert_eq!(
            suggest_offline_source(&sources, std::path::Path::new("Napier.Navionics Marine Charts.Z10-Z24.mbtiles")),
            Some("navionics".to_string())
        );
        assert_eq!(
            suggest_offline_source(&sources, std::path::Path::new("Cook Strait.Navionics SonarChart.Z12-Z22.mbtiles")),
            Some("navionics_sonar".to_string())
        );
        assert_eq!(
            suggest_offline_source(&sources, std::path::Path::new("C-Map_Basic.h55.mbtiles")),
            Some("C-Map_Basic".to_string())
        );
        assert_eq!(
            suggest_offline_source(&sources, std::path::Path::new("mystery.mbtiles")),
            None
        );
    }
}
