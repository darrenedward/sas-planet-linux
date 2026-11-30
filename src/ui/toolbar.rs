use crate::app::App;
use eframe::egui::{self, RichText, Ui};

/// The two SAS.Planet toolbars (Main + Sources + Zoom) as one row.
pub fn bar(ui: &mut Ui, app: &mut App) {
    ui.horizontal(|ui| {
        if ui.add(egui::Button::new(RichText::new("Move")).selected(app.tool == crate::app::Tool::Move).min_size(egui::vec2(44.0, 0.0))).on_hover_text("Move map (drag)").clicked() {
            app.set_tool(crate::app::Tool::Move);
        }
        if ui.add(egui::Button::new(RichText::new("Rect")).selected(app.tool == crate::app::Tool::RectSelect).min_size(egui::vec2(44.0, 0.0))).on_hover_text("Rectangular selection: drag on the map, then Operations ▸ Selection Manager (Ctrl+Shift+R)").clicked() {
            app.set_tool(crate::app::Tool::RectSelect);
        }
        ui.add_enabled_ui(false, |ui| {
            tool(ui, "Dist", "Distance calculation");
            tool(ui, "Circle", "Circle calculation");
        });
        ui.separator();
        ui.label("Map");
        let selected = app.sources[app.base].name.clone();
        egui::ComboBox::from_id_salt("map-combo")
            .selected_text(RichText::new(selected).strong())
            .width(260.0)
            .show_ui(ui, |ui| {
                crate::ui::dialogs::source_list(ui, app, false);
            });
        if ui.small_button("»").on_hover_text("All maps").clicked() {
            app.win.maps = true;
        }
        ui.label("Layers");
        if ui.small_button("»").on_hover_text("Layers").clicked() {
            app.win.layers = true;
        }
        ui.separator();
        if ui.small_button("Fav").on_hover_text("Favorites").clicked() {
            app.win.favorites = true;
        }
        if ui.small_button("Go to").clicked() {
            app.win.go_to = true;
        }
        ui.separator();
        if ui.small_button("−").on_hover_text("Zoom out (PgDn)").clicked() {
            app.zoom_step(-1.0);
        }
        if ui.small_button("+").on_hover_text("Zoom in (PgUp)").clicked() {
            app.zoom_step(1.0);
        }
        if ui.small_button("Fit").on_hover_text("Zoom to the charts on disk (Home)").clicked() {
            app.fit_to_packs();
        }
        if ui.small_button("Full").on_hover_text("Full screen (F11)").clicked() {
            crate::ui::menu::toggle_fullscreen(ui.ctx());
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            gps_button(ui, app);
        });
    });
}

fn tool(ui: &mut Ui, text: &str, tip: &str) {
    if ui.add(egui::Button::new(RichText::new(text)).min_size(egui::vec2(38.0, 0.0))).on_hover_text(tip).clicked() {
        ui.close_menu();
    }
}

fn gps_button(ui: &mut Ui, app: &mut App) {
    let (color, text) = match app.gps_status() {
        Some(s) if s.is_live() => (egui::Color32::from_rgb(30, 170, 60), "GPS"),
        Some(_) => (egui::Color32::from_rgb(200, 120, 20), "GPS"),
        None => (egui::Color32::from_rgb(120, 120, 120), "GPS"),
    };
    let fix = app.gps_fix().map(|f| {
        let sog = f.sog_kn.map(|v| format!(" {v:.1} kn")).unwrap_or_default();
        let sats = f.satellites.map(|s| format!("  {s} sats")).unwrap_or_default();
        format!("{sog}{sats}")
    });
    if let Some(info) = fix {
        ui.label(RichText::new(info).monospace().small());
    }
    if ui.add(egui::Button::new(RichText::new(text).color(color).strong())).on_hover_text("GPS status").clicked() {
        app.win.gps = true;
    }
}

/// SAS.Planet's Zoom toolbar: a narrow rail docked to the left edge of the
/// window with +, a vertical slider, − and the zoom level.
pub fn zoom_bar(ctx: &egui::Context, app: &mut App) {
    egui::SidePanel::left("zoom-rail")
        .exact_width(40.0)
        .resizable(false)
        .frame(egui::Frame::side_top_panel(&ctx.style()).inner_margin(egui::Margin::symmetric(2, 6)))
        .show(ctx, |ui| {
            ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                ui.set_width(32.0);
                if ui.add_sized([32.0, 22.0], egui::Button::new("+")).on_hover_text("Zoom in (PgUp)").clicked() {
                    app.zoom_step(1.0);
                }
                let mut z = app.viewport.zoom;
                ui.add_space(4.0);
                let resp = ui.add(
                    egui::Slider::new(&mut z, 0.0..=24.0)
                        .vertical()
                        .show_value(false)
                        .handle_shape(egui::style::HandleShape::Rect { aspect_ratio: 1.4 }),
                );
                ui.add_space(4.0);
                if resp.changed() {
                    let half = app.viewport.half();
                    app.viewport.zoom_to(z, egui::pos2(half.x, half.y));
                }
                if ui.add_sized([32.0, 22.0], egui::Button::new("−")).on_hover_text("Zoom out (PgDn)").clicked() {
                    app.zoom_step(-1.0);
                }
                let (fill, border, text) = if app.cfg.ui.night_mode {
                    (
                        egui::Color32::from_rgb(32, 50, 72),
                        egui::Color32::from_rgb(108, 162, 224),
                        egui::Color32::from_rgb(231, 241, 255),
                    )
                } else {
                    (
                        egui::Color32::WHITE,
                        egui::Color32::from_rgb(75, 95, 120),
                        egui::Color32::from_rgb(15, 35, 60),
                    )
                };
                egui::Frame::new()
                    .fill(fill)
                    .stroke(egui::Stroke::new(1.0, border))
                    .inner_margin(egui::Margin::symmetric(4, 2))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("z{}", app.viewport.level()))
                                .monospace()
                                .strong()
                                .color(text),
                        )
                    })
                    .response
                    .on_hover_text("Current zoom level");
            });
        });
}
