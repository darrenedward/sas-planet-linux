use super::{App, Tool};
use eframe::egui;

const KEYBOARD_PAN: f32 = 120.0;

impl App {
    /// Wheel/keyboard zoom centres on the pointer unless Zoom to Cursor is off.
    pub(crate) fn zoom_anchor(&self) -> egui::Pos2 {
        if self.cfg.ui.zoom_to_cursor {
            if let Some(p) = self.pointer_over_map() {
                return self.relative(p);
            }
        }
        let half = self.viewport.half();
        egui::pos2(half.x, half.y)
    }

    fn pointer_over_map(&self) -> Option<egui::Pos2> {
        let p = self.pointer?;
        self.map_rect.contains(p).then_some(p)
    }

    fn relative(&self, p: egui::Pos2) -> egui::Pos2 {
        let d = p - self.map_rect.min;
        egui::pos2(d.x, d.y)
    }

    pub(crate) fn map_lonlat_at(&self, p: egui::Pos2) -> Option<crate::geo::LonLat> {
        self.map_rect
            .contains(p)
            .then(|| self.viewport.screen_to_lonlat(self.relative(p)))
    }

    pub(crate) fn follow_fix(&mut self) {
        if !self.cfg.ui.follow_gps && !self.cfg.ui.centered_gps {
            return;
        }
        if !self.gps_live() {
            return; // B4: don't follow a stale/disconnected GPS
        }
        if let Some(snap) = self.gps_snapshot() {
            if snap.is_stale(std::time::Duration::from_secs(5)) {
                return;
            }
        }
        let Some(fix) = self.gps_fix().filter(|f| f.valid) else {
            return;
        };
        if self.cfg.ui.centered_gps {
            self.viewport.set_center(fix.position());
            return;
        }
        let screen = self.viewport.screen;
        let margin = screen * 0.1;
        let inner =
            egui::Rect::from_min_size(egui::pos2(margin.x, margin.y), screen - 2.0 * margin);
        if !inner.contains(self.viewport.lonlat_to_screen(fix.position())) {
            self.viewport.set_center(fix.position());
        }
    }

    pub(crate) fn handle_input(&mut self, ctx: &egui::Context, resp: &egui::Response) {
        self.pointer = ctx.input(|i| i.pointer.latest_pos());
        let drag_origin = ctx
            .input(|i| i.pointer.press_origin())
            .filter(|p| self.map_rect.contains(*p))
            .map(|p| self.relative(p));
        let pos = self.pointer_over_map().map(|p| self.relative(p));
        let lonlat = pos.map(|p| self.viewport.screen_to_lonlat(p));
        match self.tool {
            Tool::Move => {
                if resp.dragged() {
                    self.viewport.pan_by(resp.drag_delta());
                }
            }
            Tool::PolygonSelect => {
                // Click adds a vertex; clicking the first vertex (or
                // double-click / Enter) closes the loop, Esc cancels.
                if resp.clicked() && !resp.double_clicked() {
                    if let (Some(p), Some(pos)) = (lonlat, pos) {
                        let closes = self.poly_points.first().is_some_and(|first| {
                            crate::map::selection::click_closes_polygon(
                                self.viewport.lonlat_to_screen(*first),
                                pos,
                                self.poly_points.len(),
                            )
                        });
                        if closes {
                            self.finish_polygon();
                        } else {
                            self.poly_points.push(p);
                        }
                    }
                }
                if resp.double_clicked() {
                    self.finish_polygon();
                }
                if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.finish_polygon();
                }
                if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.cancel_polygon();
                }
            }
            Tool::MeasureDistance | Tool::MeasureCircle => {
                self.measurement.update_cursor(lonlat);
                if resp.clicked() && !resp.double_clicked() {
                    if let Some(point) = lonlat {
                        self.measurement.record(point);
                    }
                }
                if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.set_tool(Tool::Move);
                }
            }
            Tool::RouteBuild => {
                if resp.drag_started() {
                    if let Some(origin) = drag_origin {
                        self.begin_draft_route_drag(origin);
                    }
                }
                if resp.dragged() {
                    if let Some(pointer) = pos {
                        self.drag_draft_route_to(pointer);
                    }
                }
                if resp.drag_stopped() {
                    self.end_draft_route_drag();
                }
                if resp.clicked() && !resp.double_clicked() && !resp.drag_stopped() {
                    if let Some(point) = lonlat {
                        self.add_route_waypoint(point);
                    }
                }
                if !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.finish_route_draft();
                }
                if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.cancel_route_draft();
                }
            }
            Tool::RectSelect => {
                if resp.drag_started() {
                    self.drag_start = lonlat;
                }
                if resp.dragged() {
                    if let (Some(start), Some(now)) = (self.drag_start, lonlat) {
                        let sel = crate::map::selection::Selection::between(start, now);
                        if !sel.is_empty() {
                            self.selection = Some(sel);
                        }
                    }
                }
                if resp.drag_stopped() {
                    if let Some(sel) = self.selection.clone() {
                        self.set_selection(sel);
                        self.win.selection_manager = true;
                    }
                    self.drag_start = None;
                }
            }
        }
        if resp.hovered() {
            let (scroll, pinch) = ctx.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let anchor = self.zoom_anchor();
            if scroll != 0.0 {
                self.viewport.zoom_by(2f32.powf(scroll / 300.0), anchor);
            }
            if pinch != 1.0 {
                self.viewport
                    .zoom_to(self.viewport.zoom + pinch.log2(), anchor);
            }
        }
        self.mouse = lonlat;
        self.handle_keys(ctx);
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        let (ctrl, none) = (egui::Modifiers::CTRL, egui::Modifiers::NONE);
        if ctx.input_mut(|i| {
            i.consume_key(none, egui::Key::Plus)
                | i.consume_key(none, egui::Key::Equals)
                | i.consume_key(none, egui::Key::PageUp)
        }) {
            self.zoom_step(1.0);
        }
        if ctx.input_mut(|i| {
            i.consume_key(none, egui::Key::Minus) | i.consume_key(none, egui::Key::PageDown)
        }) {
            self.zoom_step(-1.0);
        }
        if ctx.input_mut(|i| i.consume_key(none, egui::Key::Home)) {
            self.fit_to_packs();
        }
        if ctx.input_mut(|i| i.consume_key(none, egui::Key::F11)) {
            crate::ui::menu::toggle_fullscreen(ctx);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::ALT, egui::Key::F11)) {
            self.cfg.ui.window_borders = !self.cfg.ui.window_borders;
            crate::ui::menu::set_window_borders(ctx, self.cfg.ui.window_borders);
        }
        if ctx.input_mut(|i| {
            i.consume_key(egui::Modifiers::ALT, egui::Key::N) | i.consume_key(ctrl, egui::Key::I)
        }) {
            self.cfg.ui.night_mode = !self.cfg.ui.night_mode;
        }
        if ctx.input_mut(|i| i.consume_key(ctrl, egui::Key::G)) {
            self.win.go_to = true;
        }
        if ctx.input_mut(|i| i.consume_key(ctrl, egui::Key::L)) {
            self.set_tool(Tool::MeasureDistance);
        }
        if ctx.input_mut(|i| i.consume_key(ctrl | egui::Modifiers::ALT, egui::Key::G)) {
            if self.gps_live() {
                self.gps_disconnect();
            } else {
                self.gps_connect(None, None);
            }
        }
        if ctx.input_mut(|i| i.consume_key(ctrl | egui::Modifiers::ALT, egui::Key::T)) {
            self.cfg.ui.show_gps_track = !self.cfg.ui.show_gps_track;
        }
        if ctx.input_mut(|i| i.consume_key(ctrl | egui::Modifiers::ALT, egui::Key::S))
            && self.gps_live()
        {
            if let Some(position) = self
                .gps_fix()
                .filter(|fix| fix.valid)
                .map(|fix| fix.position())
            {
                self.open_mark_at(position);
            }
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::F5)) {
            self.set_download_mode(crate::sources::DownloadMode::LocalOnly);
        }
        for (key, mode) in [
            (egui::Key::F5, crate::sources::DownloadMode::CacheOnly),
            (egui::Key::F6, crate::sources::DownloadMode::InternetOnly),
            (
                egui::Key::F7,
                crate::sources::DownloadMode::CacheAndInternet,
            ),
        ] {
            if ctx.input_mut(|i| i.consume_key(ctrl, key)) {
                self.set_download_mode(mode);
            }
        }
        for (key, mode) in [
            (egui::Key::L, crate::sources::DownloadMode::LocalOnly),
            (egui::Key::C, crate::sources::DownloadMode::CacheOnly),
            (egui::Key::I, crate::sources::DownloadMode::InternetOnly),
            (egui::Key::B, crate::sources::DownloadMode::CacheAndInternet),
        ] {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::ALT, key)) {
                self.set_download_mode(mode);
            }
        }
        if ctx.input_mut(|i| i.consume_key(ctrl | egui::Modifiers::SHIFT, egui::Key::Z)) {
            self.select_visible();
            self.win.selection_manager = true;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::ALT, egui::Key::R)) {
            self.set_tool(Tool::RectSelect);
            self.win.selection_manager = true;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::ALT, egui::Key::P)) {
            self.set_tool(Tool::PolygonSelect);
            self.win.selection_manager = true;
        }
        if ctx.input_mut(|i| i.consume_key(ctrl, egui::Key::A)) {
            self.select_visible();
            self.win.selection_manager = true;
        }
        if ctx.input_mut(|i| i.consume_key(ctrl, egui::Key::B)) {
            let sel = self.last_selection.clone().unwrap_or_default();
            self.set_selection(sel);
            self.win.selection_manager = true;
        }
        if ctx.input_mut(|i| i.consume_key(ctrl | egui::Modifiers::SHIFT, egui::Key::R)) {
            self.set_tool(Tool::RectSelect);
            self.win.selection_manager = true;
        }
        if ctx.input_mut(|i| i.consume_key(ctrl | egui::Modifiers::SHIFT, egui::Key::L)) {
            let sel = self.last_selection.clone().unwrap_or_default();
            self.set_selection(sel);
            self.win.selection_manager = true;
        }
        for index in 0..self.sources.len() {
            let Some(shortcut) = self.sources[index].hotkey else {
                continue;
            };
            if consume_source_shortcut(ctx, shortcut) {
                if self.sources[index].overlay {
                    self.toggle_overlay(index);
                } else {
                    self.set_base(index);
                }
                break;
            }
        }
        let (pan_x, pan_y) = ctx.input_mut(|i| {
            let left = i.consume_key(none, egui::Key::ArrowLeft);
            let right = i.consume_key(none, egui::Key::ArrowRight);
            let up = i.consume_key(none, egui::Key::ArrowUp);
            let down = i.consume_key(none, egui::Key::ArrowDown);
            (right as i32 - left as i32, down as i32 - up as i32)
        });
        if pan_x != 0 || pan_y != 0 {
            self.viewport.pan_by(egui::vec2(
                pan_x as f32 * KEYBOARD_PAN,
                pan_y as f32 * KEYBOARD_PAN,
            ));
        }
    }
}

fn consume_source_shortcut(ctx: &egui::Context, shortcut: u16) -> bool {
    let key = match shortcut & 0x1fff {
        0x30 => egui::Key::Num0,
        0x31 => egui::Key::Num1,
        0x32 => egui::Key::Num2,
        0x33 => egui::Key::Num3,
        0x34 => egui::Key::Num4,
        0x35 => egui::Key::Num5,
        0x36 => egui::Key::Num6,
        0x37 => egui::Key::Num7,
        0x38 => egui::Key::Num8,
        0x39 => egui::Key::Num9,
        0x41 => egui::Key::A,
        0x42 => egui::Key::B,
        0x43 => egui::Key::C,
        0x44 => egui::Key::D,
        0x45 => egui::Key::E,
        0x46 => egui::Key::F,
        0x47 => egui::Key::G,
        0x48 => egui::Key::H,
        0x49 => egui::Key::I,
        0x4a => egui::Key::J,
        0x4b => egui::Key::K,
        0x4c => egui::Key::L,
        0x4d => egui::Key::M,
        0x4e => egui::Key::N,
        0x4f => egui::Key::O,
        0x50 => egui::Key::P,
        0x51 => egui::Key::Q,
        0x52 => egui::Key::R,
        0x53 => egui::Key::S,
        0x54 => egui::Key::T,
        0x55 => egui::Key::U,
        0x56 => egui::Key::V,
        0x57 => egui::Key::W,
        0x58 => egui::Key::X,
        0x59 => egui::Key::Y,
        0x5a => egui::Key::Z,
        _ => return false,
    };
    let modifiers = egui::Modifiers {
        alt: shortcut & 0x8000 != 0,
        ctrl: shortcut & 0x4000 != 0,
        shift: shortcut & 0x2000 != 0,
        mac_cmd: false,
        command: false,
    };
    ctx.input_mut(|input| input.consume_key(modifiers, key))
}
