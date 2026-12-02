use crate::app::App;
use eframe::egui::{self, RichText};

pub fn show(ctx: &egui::Context, app: &mut App) {
    let Some(draft) = app.route_draft.as_ref() else {
        return;
    };
    let is_editing = draft.editing_index.is_some();
    let route = draft.route.clone();
    let marks = app.cfg.marks.clone();
    let mut open = true;

    egui::Window::new(if is_editing {
        "Edit Route"
    } else {
        "Create Route"
    })
    .id(egui::Id::new("route-builder"))
    .open(&mut open)
    .default_width(490.0)
    .resizable(true)
    .show(ctx, |ui| {
        ui.label(
            RichText::new(
                "Click the chart to add ordered Waypoints. Drag a Waypoint to move it, or drag a leg to insert a detour Waypoint. Enter finishes; Escape cancels.",
            )
            .weak(),
        );
        ui.label(
            RichText::new(
                "Route legs are straight lines; this is manual planning, not depth or hazard avoidance.",
            )
            .small()
            .weak(),
        );
        ui.label(
            RichText::new("A Route is a plan; a Track is recorded GPS history.")
                .small()
                .weak(),
        );
        ui.horizontal(|ui| {
            ui.label("Route name");
            ui.text_edit_singleline(&mut app.forms.route_name);
        });
        ui.label("Description");
        ui.text_edit_singleline(&mut app.forms.route_description);

        if !marks.is_empty() {
            egui::ComboBox::from_id_salt("route-copy-mark")
                .selected_text("Copy Mark as Waypoint…")
                .show_ui(ui, |ui| {
                    for (index, mark) in marks.iter().enumerate() {
                        if ui.selectable_label(false, &mark.name).clicked() {
                            app.add_mark_to_draft(index);
                            ui.close_menu();
                        }
                    }
                });
        }

        ui.separator();
        ui.label(format!("{} Waypoints", route.waypoints.len()));
        egui::ScrollArea::vertical()
            .max_height(250.0)
            .show(ui, |ui| {
                for (index, waypoint) in route.waypoints.iter().enumerate() {
                    let mut name = waypoint.name.clone();
                    let mut lon = waypoint.lon;
                    let mut lat = waypoint.lat;
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{}.", index + 1)).strong());
                        let name_changed = ui
                            .add(
                                egui::TextEdit::singleline(&mut name)
                                    .desired_width(120.0)
                                    .hint_text("Waypoint name"),
                            )
                            .changed();
                        let lon_changed = ui
                            .add(
                                egui::DragValue::new(&mut lon)
                                    .speed(0.001)
                                    .range(-180.0..=180.0),
                            )
                            .changed();
                        let lat_changed = ui
                            .add(
                                egui::DragValue::new(&mut lat)
                                    .speed(0.001)
                                    .range(-90.0..=90.0),
                            )
                            .changed();
                        if name_changed || lon_changed || lat_changed {
                            app.update_draft_waypoint(index, name, lon, lat);
                        }
                        if ui.small_button("↑").clicked() {
                            app.move_draft_waypoint(index, -1);
                        }
                        if ui.small_button("↓").clicked() {
                            app.move_draft_waypoint(index, 1);
                        }
                        if ui.small_button("Remove").clicked() {
                            app.remove_draft_waypoint(index);
                        }
                    });
                }
            });
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Undo last").clicked() {
                app.undo_route_waypoint();
            }
            if ui.button("Finish Route").clicked() {
                app.finish_route_draft();
            }
            if ui.button("Cancel").clicked() {
                app.cancel_route_draft();
            }
        });
        if route.waypoints.len() < 2 {
            ui.label(
                RichText::new("A saved Route needs at least two Waypoints.")
                    .small()
                    .weak(),
            );
        }
    });

    if !open && app.route_draft.is_some() {
        app.cancel_route_draft();
    }
}
