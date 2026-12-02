use crate::app::App;
use eframe::egui::{self, RichText};
use std::path::{Path, PathBuf};

pub(super) fn import_file(ctx: &egui::Context, app: &mut App) {
    if !app.win.import {
        return;
    }
    let routes_only = app.forms.import_routes_only;
    let mut open = true;
    egui::Window::new(if routes_only {
        "Import Routes from GPX"
    } else {
        "Open KML/GPX"
    })
    .id(egui::Id::new("import-file"))
    .open(&mut open)
    .collapsible(false)
    .resizable(true)
    .default_width(520.0)
    .show(ctx, |ui| {
        if routes_only {
            ui.label("Import only Route objects; Marks and Tracks in the file are left untouched.");
        } else {
            ui.label("Import geographic shapes without changing the tile cache.");
            ui.label(
                "KML areas become a selection; points and GPX tracks are displayed on the map.",
            );
        }
        ui.horizontal(|ui| {
            ui.label("File");
            ui.add(egui::TextEdit::singleline(&mut app.forms.import_path).desired_width(380.0));
        });
        ui.horizontal(|ui| {
            if ui.button("Import").clicked() {
                let path = app.forms.import_path.clone();
                let imported = if routes_only {
                    app.import_routes_gpx_file(&path)
                } else {
                    app.import_file(&path)
                };
                if imported {
                    app.win.import = false;
                    app.forms.import_routes_only = false;
                }
            }
            if ui.button("Cancel").clicked() {
                app.win.import = false;
                app.forms.import_routes_only = false;
            }
        });
        ui.separator();
        ui.label(
            RichText::new(if routes_only {
                "GPX files under the selected folder"
            } else {
                "KML/GPX files under the selected folder"
            })
            .strong(),
        );
        let selected = crate::config::expand_tilde(&app.forms.import_path);
        let directory = if selected.is_dir() {
            selected
        } else {
            selected
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .to_path_buf()
        };
        egui::ScrollArea::vertical()
            .max_height(220.0)
            .show(ui, |ui| {
                for path in import_candidates(&directory).into_iter().filter(|path| {
                    !routes_only
                        || path
                            .extension()
                            .and_then(|extension| extension.to_str())
                            .is_some_and(|extension| extension.eq_ignore_ascii_case("gpx"))
                }) {
                    let label = path
                        .strip_prefix(&directory)
                        .unwrap_or(&path)
                        .display()
                        .to_string();
                    if ui.selectable_label(false, label).clicked() {
                        app.forms.import_path = path.to_string_lossy().to_string();
                    }
                }
            });
    });
    if !open {
        app.win.import = false;
        app.forms.import_routes_only = false;
    }
}

pub(super) fn export_gpx(ctx: &egui::Context, app: &mut App) {
    if !app.win.export_gpx {
        return;
    }
    let route_index = app.forms.gpx_export_route_index;
    let mut open = true;
    egui::Window::new(if route_index.is_some() {
        "Export Route as GPX"
    } else {
        "Export Navigation Objects as GPX"
    })
    .id(egui::Id::new("export-navigation-gpx"))
    .open(&mut open)
    .collapsible(false)
    .resizable(false)
    .show(ctx, |ui| {
        if let Some(index) = route_index {
            if let Some(route) = app.cfg.routes.get(index) {
                ui.label(format!("Route: {}", route.name));
                ui.label("Exports this Route only.");
            } else {
                ui.colored_label(egui::Color32::RED, "The selected Route no longer exists.");
            }
        } else {
            ui.label(format!(
                "{} Marks · {} Routes · {} Tracks",
                app.cfg.marks.len(),
                app.cfg.routes.len(),
                app.cfg.tracks.len()
            ));
            ui.label("Exports navigation objects, not imported KML geometry.");
        }
        ui.horizontal(|ui| {
            ui.label("File");
            ui.add(egui::TextEdit::singleline(&mut app.forms.gpx_export_path).desired_width(380.0));
        });
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    route_index.is_none_or(|index| index < app.cfg.routes.len()),
                    egui::Button::new("Export GPX"),
                )
                .clicked()
            {
                let path = app.forms.gpx_export_path.clone();
                let result = if let Some(index) = route_index {
                    app.export_route_gpx(index, &path)
                } else {
                    app.export_navigation_gpx(&path)
                };
                match result {
                    Ok(_) => {
                        app.win.export_gpx = false;
                        app.forms.gpx_export_route_index = None;
                    }
                    Err(error) => app.notice(format!("Could not export GPX: {error:#}")),
                }
            }
            if ui.button("Cancel").clicked() {
                app.win.export_gpx = false;
                app.forms.gpx_export_route_index = None;
            }
        });
    });
    if !open {
        app.win.export_gpx = false;
        app.forms.gpx_export_route_index = None;
    }
}

fn import_candidates(directory: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    collect_import_candidates(directory, 0, &mut paths);
    paths.sort();
    paths
}

fn collect_import_candidates(directory: &Path, depth: usize, paths: &mut Vec<PathBuf>) {
    if depth > 1 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_import_candidates(&path, depth + 1, paths);
        } else if matches!(
            path.extension()
                .and_then(|extension| extension.to_str())
                .map(|extension| extension.to_ascii_lowercase())
                .as_deref(),
            Some("kml" | "gpx")
        ) {
            paths.push(path);
        }
    }
}
