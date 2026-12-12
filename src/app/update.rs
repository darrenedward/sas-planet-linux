use super::*;
use std::time::Duration;

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.textures.tick();
        crate::ui::apply_style(ctx, self.cfg.ui.night_mode);
        self.expire_notice();
        self.follow_fix();
        self.update_route_progress();
        self.capture_recording_fix();
        let poi_search_updated = self.poi_search.poll();
        if poi_search_updated {
            ctx.request_repaint();
        }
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
                let (rect, resp) =
                    ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
                self.map_rect = rect;
                self.viewport.screen = rect.size();
                ui.painter().rect_filled(rect, 0.0, BACKGROUND);
                let tint = crate::ui::night_tint(self.cfg.ui.night_mode);
                let overlays = self.overlay_indices();
                let opacity = self.cfg.ui.opacity;
                let base = self.base;
                let fallback = self.cfg.ui.lower_zoom_fallback;
                let mode = self.download_mode();
                let mut painter = Painter {
                    vp: &self.viewport,
                    sources: &self.sources,
                    textures: &mut self.textures,
                    loader: &mut self.loader,
                    packs: &self.packs,
                    kap_cache: &mut self.kap_cache,
                    not_in_packs: &mut self.not_in_packs,
                    lower_zoom_fallback: fallback,
                    request_missing: true,
                    mode,
                    kap_decode_budget: 2,
                    origin: rect.min,
                };
                // First run: show no provider tiles until the user has
                // chosen a starting map in the wizard.
                if !self.first_run_pending {
                    self.stats = painter.paint_layer(ui, base, tint);
                    let overlay_tint =
                        egui::Color32::from_white_alpha((opacity.clamp(0.0, 1.0) * 255.0) as u8);
                    for overlay in overlays {
                        painter.paint_layer(ui, overlay, overlay_tint);
                    }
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
                    self.gps
                        .as_ref()
                        .and_then(|g| g.with_state(|s| s.trail.iter().copied().collect()))
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                let fix = self.gps_fix();
                let marks = std::mem::take(&mut self.cfg.marks);
                crate::map::overlay::paint_overlays(
                    ui,
                    &self.viewport,
                    &crate::map::overlay::Overlays {
                        origin: rect.min,
                        trail: &trail,
                        fix,
                        marks: &marks,
                        routes: &self.cfg.routes,
                        draft_route: self.route_draft.as_ref().map(|draft| &draft.route),
                        draft_route_index: self
                            .route_draft
                            .as_ref()
                            .and_then(|draft| draft.editing_index),
                        tracks: &self.cfg.tracks,
                        gpx_layers: &self.cfg.gpx_layers,
                        focused_poi: self.poi_search.selected.as_ref(),
                        paths: &self.imported_paths,
                        areas: &self.imported_areas,
                        destination: self.navigation.destination,
                        anchor: self.navigation.anchor.map(|anchor| {
                            crate::map::overlay::AnchorOverlay {
                                position: anchor.position,
                                radius_m: anchor.radius_m,
                                alarmed: anchor.alarmed,
                            }
                        }),
                        labels: self.cfg.ui.show_mark_names,
                    },
                );
                self.cfg.marks = marks;
                if let Some(sel) = &self.selection {
                    sel.paint(ui, &self.viewport, rect.min);
                }
                crate::map::measurement::paint(ui, &self.viewport, rect.min, &self.measurement);
                if self.tool == Tool::PolygonSelect && !self.poly_points.is_empty() {
                    let origin = rect.min.to_vec2();
                    let mut pts: Vec<egui::Pos2> = self
                        .poly_points
                        .iter()
                        .map(|p| self.viewport.lonlat_to_screen(*p) + origin)
                        .collect();
                    if let Some(m) = self.mouse {
                        let mouse_screen = self.viewport.lonlat_to_screen(m);
                        // Near the first vertex the preview snaps shut, so
                        // the user can see that clicking there closes.
                        if crate::map::selection::click_closes_polygon(
                            self.viewport.lonlat_to_screen(self.poly_points[0]),
                            mouse_screen,
                            self.poly_points.len(),
                        ) {
                            pts.push(pts[0]);
                        } else {
                            pts.push(mouse_screen + origin);
                        }
                    }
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
            egui::TopBottomPanel::bottom("status-bar")
                .show(ctx, |ui| crate::ui::status::bar(ui, self));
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
        crate::ui::routes_manager::show(ctx, self);
        crate::ui::tracks_manager::show(ctx, self);
        crate::ui::poi_search::show(ctx, self);
        crate::ui::route_builder::show(ctx, self);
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
