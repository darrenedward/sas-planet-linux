use crate::app::App;
use eframe::egui::{self, RichText};

/// Attach the chart-plotter context menu to the map response.
pub fn map_context_menu(ctx: &egui::Context, app: &mut App, response: &egui::Response) {
    let point = if response.secondary_clicked() {
        ctx.input(|input| input.pointer.interact_pos().or(input.pointer.latest_pos()))
            .and_then(|p| app.map_lonlat_at(p))
    } else {
        app.context_menu_point
    };
    if point.is_some() {
        app.context_menu_point = point;
    }

    response.context_menu(|ui| {
        let Some(point) = point else {
            return;
        };
        ui.label(RichText::new("Chart position").strong());
        ui.label(RichText::new(point.format()).monospace().small());
        ui.separator();

        if ui.button("Go to here").clicked() {
            app.go_to(point.lon, point.lat, None);
            ui.close_menu();
        }
        if ui.button("Navigate to here").clicked() {
            app.navigate_to(point);
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Add mark here…").clicked() {
            app.open_mark_at(point);
            ui.close_menu();
        }
        if ui.button("Search POIs near here…").clicked() {
            crate::ui::poi_search::select_clicked_center(app, point);
            ui.close_menu();
        }
        if app.route_draft.is_some() {
            if ui.button("Add Route Waypoint here").clicked() {
                app.add_route_waypoint(point);
                ui.close_menu();
            }
        } else if ui
            .button(if app.fresh_gps_position().is_some() {
                "Create Route from GPS to here"
            } else {
                "Create Route starting here"
            })
            .clicked()
        {
            app.start_route();
            app.add_route_waypoint(point);
            ui.close_menu();
        }
        if ui.button("Drop anchor here...").clicked() {
            app.drop_anchor(point);
            ui.close_menu();
        }
        if app.navigation.destination.is_some() && ui.button("Clear destination").clicked() {
            app.clear_navigation();
            ui.close_menu();
        }
        if app.navigation.anchor.is_some() && ui.button("Open anchor watch").clicked() {
            app.win.anchor_watch = true;
            ui.close_menu();
        }
    });
}

pub fn anchor_window(ctx: &egui::Context, app: &mut App) {
    if !app.win.anchor_watch {
        return;
    }
    let mut open = true;
    let anchor = app.navigation.anchor;
    let Some(anchor) = anchor else {
        app.win.anchor_watch = false;
        return;
    };
    let mut radius_m = anchor.radius_m;
    let gps_position = app.fresh_gps_position();
    let mut clear = false;
    let mut silence = false;
    let mut set_to_gps = None;

    egui::Window::new("Anchor watch")
        .id(egui::Id::new("anchor-watch"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.label(RichText::new("Direct GPS anchor alarm").strong());
            ui.label(format!("Anchor position: {}", anchor.position.format()));
            ui.horizontal(|ui| {
                ui.label("Alarm radius");
                ui.add(
                    egui::DragValue::new(&mut radius_m)
                        .speed(1.0)
                        .range(1.0..=100_000.0)
                        .suffix(" m"),
                );
            });
            ui.label(
                RichText::new(
                    "The alarm uses fresh valid GPS fixes and does not route around land.",
                )
                .small()
                .weak(),
            );

            if let Some(position) = gps_position {
                let distance = crate::map::measurement::distance_m(anchor.position, position);
                let color = if distance > radius_m {
                    egui::Color32::from_rgb(210, 35, 35)
                } else {
                    egui::Color32::from_rgb(35, 145, 75)
                };
                ui.colored_label(
                    color,
                    format!(
                        "Current distance: {}",
                        crate::gps::format_distance(distance)
                    ),
                );
            } else {
                ui.colored_label(
                    egui::Color32::from_rgb(180, 120, 20),
                    "Waiting for a valid GPS fix",
                );
            }
            if anchor.alarmed {
                ui.colored_label(
                    egui::Color32::from_rgb(220, 30, 30),
                    "ANCHOR ALARM: outside the set radius",
                );
            }

            ui.horizontal(|ui| {
                if ui.button("Set at current GPS").clicked() {
                    set_to_gps = gps_position;
                }
                if anchor.alarmed && ui.button("Silence until back inside").clicked() {
                    silence = true;
                }
                if ui.button("Clear").clicked() {
                    clear = true;
                }
            });
        });

    if let Some(position) = set_to_gps {
        app.drop_anchor(position);
    }
    if radius_m != anchor.radius_m {
        if let Some(current) = &mut app.navigation.anchor {
            current.radius_m = radius_m.clamp(1.0, 100_000.0);
        }
        app.cfg.navigation.anchor_radius_m = radius_m.clamp(1.0, 100_000.0);
    }
    if silence {
        app.navigation.silence_anchor();
    }
    if clear {
        app.clear_anchor();
    }
    if !open {
        app.win.anchor_watch = false;
    }
}

pub fn alarm_banner(ctx: &egui::Context, app: &mut App) {
    if !app.navigation.anchor.is_some_and(|anchor| anchor.alarmed) {
        return;
    }
    egui::Area::new(egui::Id::new("anchor-alarm-banner"))
        .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 62.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(egui::Color32::from_rgb(150, 25, 25))
                .stroke(egui::Stroke::new(1.0, egui::Color32::WHITE))
                .corner_radius(4)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("ANCHOR ALARM")
                                .strong()
                                .color(egui::Color32::WHITE),
                        );
                        if ui.button("Anchor watch").clicked() {
                            app.win.anchor_watch = true;
                        }
                        if ui.button("Silence").clicked() {
                            app.navigation.silence_anchor();
                        }
                    });
                });
        });
}
