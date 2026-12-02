use crate::app::App;
use eframe::egui::{self, RichText};

enum Action {
    Navigate(usize),
    Edit(usize),
    Delete(usize),
    RouteFromMark(usize),
    AddToRoute(usize, usize),
    Add,
}

pub fn show(ctx: &egui::Context, app: &mut App) {
    if !app.win.marks {
        return;
    }

    let mut open = true;
    let mut action = None;
    let routes = app.cfg.routes.clone();
    egui::Window::new("Marks")
        .id(egui::Id::new("marks"))
        .open(&mut open)
        .default_width(560.0)
        .resizable(true)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Marks");
                ui.label(RichText::new("Personal chart notes and saved coordinates.").weak());
            });
            ui.separator();
            if app.cfg.marks.is_empty() {
                ui.label("No Marks yet. Right-click the chart to add one.");
            }

            let marks = app.cfg.marks.clone();
            egui::ScrollArea::vertical()
                .max_height(360.0)
                .show(ui, |ui| {
                    for (index, mark) in marks.iter().enumerate() {
                        ui.group(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&mark.name).strong());
                                ui.label(
                                    RichText::new(format!(
                                        "{} · {}",
                                        mark.category,
                                        crate::map::mark_symbols::display_label(&mark.symbol)
                                    ))
                                    .small()
                                    .weak(),
                                );
                            });
                            ui.label(
                                RichText::new(crate::geo::LonLat::new(mark.lon, mark.lat).format())
                                    .monospace()
                                    .small(),
                            );
                            if !mark.description.is_empty() {
                                ui.label(&mark.description);
                            }
                            ui.horizontal(|ui| {
                                if ui.button("Go").clicked() {
                                    app.go_to(mark.lon, mark.lat, None);
                                }
                                if ui.button("Navigate").clicked() {
                                    action = Some(Action::Navigate(index));
                                }
                                if ui.button("Edit").clicked() {
                                    action = Some(Action::Edit(index));
                                }
                                ui.menu_button("Add to Route…", |ui| {
                                    if ui.button("New Route from this Mark…").clicked() {
                                        action = Some(Action::RouteFromMark(index));
                                        ui.close_menu();
                                    }
                                    if !routes.is_empty() {
                                        ui.separator();
                                        for (route_index, route) in routes.iter().enumerate() {
                                            if ui.button(&route.name).clicked() {
                                                action =
                                                    Some(Action::AddToRoute(index, route_index));
                                                ui.close_menu();
                                            }
                                        }
                                    }
                                });
                                if ui.button("Delete").clicked() {
                                    action = Some(Action::Delete(index));
                                }
                            });
                        });
                    }
                });

            ui.separator();
            if ui.button("Add Mark at map center…").clicked() {
                action = Some(Action::Add);
            }
        });

    if !open {
        app.win.marks = false;
    }
    match action {
        Some(Action::Navigate(index)) => {
            if let Some(mark) = app.cfg.marks.get(index) {
                app.navigate_to(crate::geo::LonLat::new(mark.lon, mark.lat));
            }
        }
        Some(Action::Add) => app.open_mark_at(app.viewport.center),
        Some(Action::Edit(index)) => {
            app.edit_mark(index);
        }
        Some(Action::RouteFromMark(index)) => {
            app.start_route_from_mark(index);
        }
        Some(Action::AddToRoute(mark_index, route_index)) => {
            app.copy_mark_to_route(mark_index, route_index);
        }
        Some(Action::Delete(index)) if index < app.cfg.marks.len() => {
            let mark = app.cfg.marks.remove(index);
            app.notice(format!("Mark \"{}\" deleted", mark.name));
        }
        Some(Action::Delete(_)) => {}
        None => {}
    }
}
