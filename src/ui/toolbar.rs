use crate::app::App;
use eframe::egui::{self, RichText, Ui};

/// The visible SAS.Planet-style toolbar groups as one row.
pub fn bar(ui: &mut Ui, app: &mut App) {
    ui.horizontal(|ui| {
        let mut first = true;
        if app.cfg.ui.toolbar_main {
            toolbar_group(ui, &mut first, "TOOLS", |ui| main_toolbar(ui, app));
        }
        if app.cfg.ui.toolbar_sources {
            toolbar_group(ui, &mut first, "MAP", |ui| sources_toolbar(ui, app));
        }
        if app.cfg.ui.toolbar_favorites || app.cfg.ui.toolbar_placemarks {
            toolbar_group(ui, &mut first, "PLACES", |ui| {
                if app.cfg.ui.toolbar_favorites {
                    favorites_toolbar(ui, app);
                }
                if app.cfg.ui.toolbar_placemarks {
                    placemarks_toolbar(ui, app);
                }
            });
        }
        if app.cfg.ui.toolbar_gps {
            toolbar_group(ui, &mut first, "GPS", |ui| gps_toolbar(ui, app));
        }
        if app.cfg.ui.toolbar_sensors {
            toolbar_group(ui, &mut first, "SENSORS", |ui| sensors_toolbar(ui, app));
        }
    });
}

fn toolbar_group(ui: &mut Ui, first: &mut bool, title: &str, contents: impl FnOnce(&mut Ui)) {
    if !*first {
        ui.separator();
    }
    *first = false;
    egui::Frame::group(ui.style())
        .inner_margin(egui::Margin::symmetric(5, 3))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(title).small().weak());
                ui.horizontal(contents);
            });
        });
}

fn main_toolbar(ui: &mut Ui, app: &mut App) {
    if ui
        .add(
            egui::Button::new(RichText::new("Move"))
                .selected(app.tool == crate::app::Tool::Move)
                .min_size(egui::vec2(44.0, 0.0)),
        )
        .on_hover_text("Move map (drag)")
        .clicked()
    {
        app.set_tool(crate::app::Tool::Move);
    }
    if ui
        .add(
            egui::Button::new(RichText::new("Rect"))
                .selected(app.tool == crate::app::Tool::RectSelect)
                .min_size(egui::vec2(44.0, 0.0)),
        )
        .on_hover_text("Rectangular selection: drag on the map, then Operations ▸ Selection Manager (Ctrl+Shift+R)")
        .clicked()
    {
        app.set_tool(crate::app::Tool::RectSelect);
    }
    if ui
        .add(
            egui::Button::new(RichText::new("Dist"))
                .selected(app.tool == crate::app::Tool::MeasureDistance),
        )
        .on_hover_text("Distance calculation (Ctrl+L)")
        .clicked()
    {
        app.set_tool(crate::app::Tool::MeasureDistance);
    }
    if ui
        .add(
            egui::Button::new(RichText::new("Circle"))
                .selected(app.tool == crate::app::Tool::MeasureCircle),
        )
        .on_hover_text("Circle measurement")
        .clicked()
    {
        app.set_tool(crate::app::Tool::MeasureCircle);
    }
    if ui
        .small_button("Go to")
        .on_hover_text("Go to coordinates (Ctrl+G)")
        .clicked()
    {
        app.win.go_to = true;
    }
    if ui
        .small_button("-")
        .on_hover_text("Zoom out (PgDn)")
        .clicked()
    {
        app.zoom_step(-1.0);
    }
    if ui
        .small_button("+")
        .on_hover_text("Zoom in (PgUp)")
        .clicked()
    {
        app.zoom_step(1.0);
    }
    if ui
        .small_button("Fit")
        .on_hover_text("Zoom to the charts on disk (Home)")
        .clicked()
    {
        app.fit_to_packs();
    }
    if ui
        .small_button("Full")
        .on_hover_text("Full screen (F11)")
        .clicked()
    {
        crate::ui::menu::toggle_fullscreen(ui.ctx());
    }
}

fn sources_toolbar(ui: &mut Ui, app: &mut App) {
    let selected = app.sources.get(app.base).map(|source| source.name.clone()).unwrap_or_else(|| "No map".into());
    if ui
        .add(crate::ui::icons::IconButtonProxy::new(crate::ui::icons::Icon::Map, selected, false, 112.0))
        .on_hover_text("Open the map source manager")
        .clicked()
    {
        app.win.maps = true;
    }
    ui.menu_button("v", |ui| {
        if ui.button("Map source manager…").clicked() {
            app.win.maps = true;
            ui.close_menu();
        }
        ui.separator();
        ui.label(RichText::new("Quick select").weak());
        crate::ui::dialogs::source_list(ui, app, false);
    });
}

fn favorites_toolbar(ui: &mut Ui, app: &mut App) {
    if ui
        .add(crate::ui::icons::IconButtonProxy::new(crate::ui::icons::Icon::Star, "Saved Views", false, 112.0))
        .on_hover_text("Open Saved Views manager")
        .clicked()
    {
        app.win.favorites = true;
    }
    places_menu(ui, app, true);
}

fn placemarks_toolbar(ui: &mut Ui, app: &mut App) {
    if ui
        .add(crate::ui::icons::IconButtonProxy::new(crate::ui::icons::Icon::Bookmark, "Marks", false, 88.0))
        .on_hover_text("Open Marks manager")
        .clicked()
    {
        app.win.placemarks = true;
    }
    places_menu(ui, app, false);
}

fn gps_toolbar(ui: &mut Ui, app: &mut App) {
    let live = app.gps_live();
    if ui
        .add(crate::ui::icons::IconButtonProxy::new(
            crate::ui::icons::Icon::Gps,
            if live { "Disconnect" } else { "Connect" },
            false,
            0.0,
        ))
        .on_hover_text("Connect or disconnect GPS")
        .clicked()
    {
        if live {
            app.gps_disconnect();
        } else {
            app.gps_connect(None, None);
        }
    }
    if ui
        .add(crate::ui::icons::IconButtonProxy::new(
            crate::ui::icons::Icon::Track,
            format!("Track {}", if app.cfg.ui.show_gps_track { "on" } else { "off" }),
            app.cfg.ui.show_gps_track,
            0.0,
        ))
        .on_hover_text("Show or hide the GPS track")
        .clicked()
    {
        app.cfg.ui.show_gps_track = !app.cfg.ui.show_gps_track;
    }
    if ui
        .add(crate::ui::icons::IconButtonProxy::new(
            crate::ui::icons::Icon::Follow,
            format!("Follow {}", if app.cfg.ui.follow_gps { "on" } else { "off" }),
            app.cfg.ui.follow_gps,
            0.0,
        ))
        .on_hover_text("Follow the GPS position")
        .clicked()
    {
        app.cfg.ui.follow_gps = !app.cfg.ui.follow_gps;
    }
    gps_menu(ui, app, live);
}

fn places_menu(ui: &mut Ui, app: &mut App, favorites: bool) {
    ui.menu_button("v", |ui| {
        if favorites {
            if ui.button("Save current view").clicked() {
                app.win.add_favorite = true;
                ui.close_menu();
            }
            if ui.button("Manage Saved Views…").clicked() {
                app.win.favorites = true;
                ui.close_menu();
            }
            if !app.cfg.favorites.is_empty() {
                ui.separator();
                for favorite in app.cfg.favorites.clone() {
                    if ui.button(&favorite.name).clicked() {
                        app.go_to(favorite.center.0, favorite.center.1, Some(favorite.zoom));
                        ui.close_menu();
                    }
                }
            }
        } else {
            if ui.button("Add mark at map center").clicked() {
                let position = app.viewport.center;
                app.open_mark_at(position);
                ui.close_menu();
            }
            if ui.button("Manage Marks…").clicked() {
                app.win.placemarks = true;
                ui.close_menu();
            }
            if !app.cfg.placemarks.is_empty() {
                ui.separator();
                for mark in app.cfg.placemarks.clone() {
                    if ui.button(&mark.name).clicked() {
                        app.go_to(mark.lon, mark.lat, None);
                        ui.close_menu();
                    }
                }
            }
        }
    });
}

fn gps_menu(ui: &mut Ui, app: &mut App, live: bool) {
    ui.menu_button("v", |ui| {
        if ui.button("GPS status…").clicked() {
            app.win.gps = true;
            ui.close_menu();
        }
        if ui.button("GPS Options…").clicked() {
            app.refresh_ports();
            app.win.gps_options = true;
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Add mark at GPS position").clicked()
            && live
            && app.gps_fix().is_some_and(|fix| fix.valid)
        {
            if let Some(position) = app.gps_fix().filter(|fix| fix.valid).map(|fix| fix.position()) {
                app.open_mark_at(position);
            }
            ui.close_menu();
        }
        if ui.button("Clear GPS track").clicked() {
            app.gps_clear_track();
            ui.close_menu();
        }
    });
}

fn sensors_toolbar(ui: &mut Ui, app: &mut App) {
    let gps_label = if app.gps_live() { "GPS live" } else { "GPS offline" };
    if ui
        .add(crate::ui::icons::IconButtonProxy::new(
            crate::ui::icons::Icon::Gps,
            gps_label,
            false,
            0.0,
        ))
        .on_hover_text("Open GPS status")
        .clicked()
    {
        app.win.gps = true;
    }
    if ui.add(crate::ui::icons::IconButtonProxy::new(crate::ui::icons::Icon::Sensor, "Depth —", false, 0.0)).on_hover_text("Depth sensor is not connected").clicked() {
        app.notice("No depth sensor is connected");
    }
    if ui.add(crate::ui::icons::IconButtonProxy::new(crate::ui::icons::Icon::Sensor, "Heading —", false, 0.0)).on_hover_text("Heading sensor is not connected").clicked() {
        app.notice("No heading sensor is connected");
    }
}

/// SAS.Planet's Zoom toolbar: a narrow rail docked to the left edge of the
/// window with +, a vertical slider, − and the zoom level.
pub fn zoom_bar(ctx: &egui::Context, app: &mut App) {
    let night = app.cfg.ui.night_mode;
    let (rail_fill, rail_stroke, control_fill, control_stroke, control_text, track, handle) =
        if night {
            (
                egui::Color32::from_rgb(28, 36, 50),
                egui::Color32::from_rgb(80, 96, 120),
                egui::Color32::from_rgb(32, 50, 72),
                egui::Color32::from_rgb(108, 162, 224),
                egui::Color32::from_rgb(231, 241, 255),
                egui::Color32::from_rgb(65, 82, 105),
                egui::Color32::from_rgb(132, 184, 242),
            )
        } else {
            (
                egui::Color32::from_rgb(237, 241, 246),
                egui::Color32::from_rgb(125, 140, 158),
                egui::Color32::WHITE,
                egui::Color32::from_rgb(50, 75, 105),
                egui::Color32::from_rgb(12, 30, 52),
                egui::Color32::from_rgb(190, 202, 216),
                egui::Color32::from_rgb(35, 78, 120),
            )
        };
    egui::SidePanel::left("zoom-rail")
        .exact_width(56.0)
        .resizable(false)
        .frame(
            egui::Frame::side_top_panel(&ctx.style())
                .fill(rail_fill)
                .stroke(egui::Stroke::new(1.0, rail_stroke))
                .inner_margin(egui::Margin::symmetric(6, 8)),
        )
        .show(ctx, |ui| {
            ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                ui.set_width(44.0);
                let mut compact_style = (**ui.style()).clone();
                compact_style.spacing.interact_size = egui::vec2(24.0, 22.0);
                compact_style.spacing.button_padding = egui::vec2(4.0, 2.0);
                ui.set_style(compact_style);
                ui.label(
                    RichText::new("ZOOM")
                        .size(10.0)
                        .strong()
                        .color(control_text),
                )
                .on_hover_text("Map zoom controls");
                if ui
                    .add_sized(
                        [24.0, 22.0],
                        egui::Button::new(
                            RichText::new("+").size(13.0).strong().color(control_text),
                        )
                        .fill(control_fill)
                        .stroke(egui::Stroke::new(1.0, control_stroke)),
                    )
                    .on_hover_text("Zoom in (PgUp)")
                    .clicked()
                {
                    app.zoom_step(1.0);
                }
                let mut z = app.viewport.zoom;
                ui.add_space(4.0);
                let slot = egui::vec2(44.0, 150.0);
                let (slot_rect, mut resp) =
                    ui.allocate_exact_size(slot, egui::Sense::click_and_drag());
                let old_z = z;
                let handle_half_height = 13.0;
                if resp.clicked() || resp.dragged() {
                    if let Some(pointer) = resp.interact_pointer_pos() {
                        z = egui::emath::remap_clamp(
                            pointer.y,
                            (slot_rect.top() + handle_half_height)
                                ..=(slot_rect.bottom() - handle_half_height),
                            24.0..=0.0,
                        );
                    }
                }
                if resp.has_focus() {
                    let (up, down) = ui.input(|input| {
                        (
                            input.num_presses(egui::Key::ArrowUp),
                            input.num_presses(egui::Key::ArrowDown),
                        )
                    });
                    z = (z + (up as f32 - down as f32) * 0.25).clamp(0.0, 24.0);
                }
                let center_x = slot_rect.center().x;
                let rail = egui::Rect::from_center_size(
                    egui::pos2(center_x, slot_rect.center().y),
                    egui::vec2(6.0, slot_rect.height()),
                );
                ui.painter().rect_filled(rail, 2.0, track);
                let normalized = z / 24.0;
                let handle_y = egui::lerp(
                    (slot_rect.bottom() - handle_half_height)
                        ..=(slot_rect.top() + handle_half_height),
                    normalized,
                );
                let handle_rect = egui::Rect::from_center_size(
                    egui::pos2(center_x, handle_y),
                    egui::vec2(14.0, handle_half_height * 2.0),
                );
                ui.painter().rect_filled(handle_rect, 2.0, handle);
                ui.painter().rect_stroke(
                    handle_rect,
                    2.0,
                    egui::Stroke::new(1.0, control_stroke),
                    egui::StrokeKind::Inside,
                );
                if (z - old_z).abs() > f32::EPSILON {
                    resp.mark_changed();
                }
                let resp = resp.on_hover_text("Zoom level");
                ui.add_space(4.0);
                if resp.changed() {
                    let half = app.viewport.half();
                    app.viewport.zoom_to(z, egui::pos2(half.x, half.y));
                }
                if ui
                    .add_sized(
                        [24.0, 22.0],
                        egui::Button::new(
                            RichText::new("-").size(13.0).strong().color(control_text),
                        )
                        .fill(control_fill)
                        .stroke(egui::Stroke::new(1.0, control_stroke)),
                    )
                    .on_hover_text("Zoom out (PgDn)")
                    .clicked()
                {
                    app.zoom_step(-1.0);
                }
                let (level_rect, level_response) =
                    ui.allocate_exact_size(egui::vec2(32.0, 22.0), egui::Sense::hover());
                ui.painter().rect_filled(level_rect, 0.0, control_fill);
                ui.painter().rect_stroke(
                    level_rect,
                    0.0,
                    egui::Stroke::new(1.5, control_stroke),
                    egui::StrokeKind::Inside,
                );
                ui.painter().text(
                    level_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("Z{}", app.viewport.level()),
                    egui::FontId::monospace(12.0),
                    control_text,
                );
                level_response
                    .on_hover_text(format!("Current zoom level: {:.1}", app.viewport.zoom));
            });
        });
}
