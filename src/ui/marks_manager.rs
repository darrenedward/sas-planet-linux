use crate::app::App;
use eframe::egui::{self, RichText};

enum Action {
    Navigate(usize),
    Edit(usize),
    Delete(usize),
    Add,
}

pub fn show(ctx: &egui::Context, app: &mut App) {
    if !app.win.marks {
        return;
    }

    let mut open = true;
    let mut action = None;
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
        Some(Action::Delete(index)) if index < app.cfg.marks.len() => {
            let mark = app.cfg.marks.remove(index);
            app.notice(format!("Mark \"{}\" deleted", mark.name));
        }
        Some(Action::Delete(_)) => {}
        None => {}
    }
}
