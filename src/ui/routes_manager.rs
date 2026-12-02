use crate::app::App;
use eframe::egui::{self, RichText};

pub fn show(ctx: &egui::Context, app: &mut App) {
    if !app.win.routes {
        return;
    }
    let routes = app.cfg.routes.clone();
    let marks = app.cfg.marks.clone();
    let mut open = true;

    egui::Window::new("Routes")
        .id(egui::Id::new("routes-manager"))
        .open(&mut open)
        .default_width(600.0)
        .resizable(true)
        .show(ctx, |ui| {
            if let Some(active) = app.active_route {
                if let Some(route) = routes.get(active.route_index) {
                    ui.group(|ui| {
                        ui.label(RichText::new("Active Route").strong());
                        if active.complete {
                            ui.colored_label(
                                egui::Color32::from_rgb(40, 150, 75),
                                format!("{} · Complete", route.name),
                            );
                        } else {
                            ui.label(format!(
                                "{} · Waypoint {} of {}",
                                route.name,
                                active.waypoint_index + 1,
                                route.waypoints.len()
                            ));
                            if let Some((_, _, _, distance, bearing)) = app.active_route_metrics() {
                                let eta = crate::app::routes::format_eta(
                                    distance,
                                    app.gps_fix().and_then(|fix| fix.sog_kn),
                                )
                                .unwrap_or_else(|| "—".into());
                                ui.label(format!(
                                    "{} · bearing {:.0}° · ETA {eta}",
                                    crate::gps::format_distance(distance),
                                    bearing
                                ));
                            } else {
                                ui.label("Waiting for a fresh GPS fix");
                            }
                        }
                        if ui.button("Cancel Route navigation").clicked() {
                            app.cancel_active_route();
                        }
                    });
                }
            }
            ui.horizontal(|ui| {
                ui.heading("Routes");
                ui.label(RichText::new("Planned Waypoint sequences").weak());
            });
            ui.separator();
            if routes.is_empty() {
                ui.label(
                    "No Routes yet. Create one; a fresh GPS fix starts it, then click the chart to add Waypoints.",
                );
            }
            egui::ScrollArea::vertical()
                .max_height(460.0)
                .show(ui, |ui| {
                    for (route_index, route) in routes.iter().enumerate() {
                        ui.group(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(&route.name).strong());
                                ui.label(
                                    RichText::new(format!(
                                        "{} Waypoints · {}",
                                        route.waypoints.len(),
                                        crate::gps::format_distance(
                                            crate::app::routes::route_length_m(route)
                                        )
                                    ))
                                    .small()
                                    .weak(),
                                );
                            });
                            if !route.description.is_empty() {
                                ui.label(&route.description);
                            }
                            ui.horizontal(|ui| {
                                if ui.button("Go to").clicked() {
                                    if let Some(point) = route.waypoints.first() {
                                        app.go_to(point.lon, point.lat, None);
                                    }
                                }
                                if ui.button("Edit").clicked() {
                                    app.edit_route(route_index);
                                }
                                if ui.button("Export GPX…").clicked() {
                                    app.forms.gpx_export_route_index = Some(route_index);
                                    app.forms.gpx_export_layer_index = None;
                                    app.forms.gpx_export_navobj = false;
                                    app.forms.gpx_export_path = crate::config::expand_tilde(
                                        &app.forms.export_dir,
                                    )
                                    .join(format!("route-{}.gpx", route_index + 1))
                                    .to_string_lossy()
                                    .into_owned();
                                    app.win.export_gpx = true;
                                }
                                let active = app
                                    .active_route
                                    .is_some_and(|state| state.route_index == route_index);
                                if active {
                                    if ui.button("Deactivate").clicked() {
                                        app.cancel_active_route();
                                    }
                                } else if ui.button("Navigate").clicked() {
                                    app.activate_route(route_index);
                                }
                                if ui.button("Reverse").clicked() {
                                    app.reverse_route(route_index);
                                }
                                if ui.button("Delete").clicked() {
                                    app.delete_route(route_index);
                                }
                            });
                            if !marks.is_empty() {
                                ui.menu_button("Add Mark as Waypoint…", |ui| {
                                    for (mark_index, mark) in marks.iter().enumerate() {
                                        if ui.selectable_label(false, &mark.name).clicked() {
                                            app.copy_mark_to_route(mark_index, route_index);
                                            ui.close_menu();
                                        }
                                    }
                                });
                            }
                            egui::CollapsingHeader::new("Waypoints")
                                .default_open(false)
                                .show(ui, |ui| {
                                    for (waypoint_index, waypoint) in
                                        route.waypoints.iter().enumerate()
                                    {
                                        ui.horizontal(|ui| {
                                            ui.label(format!("{}.", waypoint_index + 1));
                                            ui.label(&waypoint.name);
                                            ui.label(
                                                RichText::new(
                                                    crate::geo::LonLat::new(
                                                        waypoint.lon,
                                                        waypoint.lat,
                                                    )
                                                    .format(),
                                                )
                                                .monospace()
                                                .small()
                                                .weak(),
                                            );
                                            if ui.small_button("↑").clicked() {
                                                app.move_route_waypoint(
                                                    route_index,
                                                    waypoint_index,
                                                    -1,
                                                );
                                            }
                                            if ui.small_button("↓").clicked() {
                                                app.move_route_waypoint(
                                                    route_index,
                                                    waypoint_index,
                                                    1,
                                                );
                                            }
                                            if ui
                                                .add_enabled(
                                                    route.waypoints.len() > 2,
                                                    egui::Button::new("Remove"),
                                                )
                                                .clicked()
                                            {
                                                app.remove_route_waypoint(
                                                    route_index,
                                                    waypoint_index,
                                                );
                                            }
                                        });
                                    }
                                });
                        });
                    }
                });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Create Route…").clicked() {
                    app.start_route();
                }
                if ui.button("Import Routes from GPX/NavObj…").clicked() {
                    app.forms.import_routes_only = true;
                    app.win.import = true;
                }
            });
        });

    if !open {
        app.win.routes = false;
    }
}
