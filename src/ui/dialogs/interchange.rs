use crate::app::App;
use eframe::egui::{self, RichText};
use std::path::{Path, PathBuf};

pub(super) fn import_file(ctx: &egui::Context, app: &mut App) {
    if !app.win.import {
        return;
    }
    let routes_only = app.forms.import_routes_only;
    let selected_path = crate::config::expand_tilde(&app.forms.import_path);
    let can_import_as_layer = !routes_only
        && (selected_path.is_dir()
            || (!crate::import::is_opencpn_navobj_path(&selected_path)
                && selected_path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("gpx"))));
    if !can_import_as_layer {
        app.forms.import_as_layer = false;
    }
    let mut open = true;
    egui::Window::new(if routes_only {
        "Import Routes from GPX / OpenCPN backup"
    } else if app.forms.import_as_layer {
        "Import GPX as Read-only Layer"
    } else {
        "Open KML/GPX/OpenCPN backup"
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
            ui.label("KML areas become a selection; GPX and OpenCPN backups add navigation data.");
        }
        ui.horizontal(|ui| {
            ui.label("File");
            ui.add(egui::TextEdit::singleline(&mut app.forms.import_path).desired_width(380.0));
        });
        if !routes_only {
            ui.add_enabled_ui(can_import_as_layer, |ui| {
                ui.checkbox(
                    &mut app.forms.import_as_layer,
                    "Import GPX as a read-only layer",
                );
            });
            if can_import_as_layer {
                ui.label(
                    "The layer stays grouped and can be hidden; its objects are not editable.",
                );
            }
        }
        ui.horizontal(|ui| {
            if ui.button("Import").clicked() {
                let path = app.forms.import_path.clone();
                let imported = if routes_only {
                    app.import_routes_gpx_file(&path)
                } else if app.forms.import_as_layer {
                    app.import_gpx_layer_file(&path)
                } else {
                    app.import_file(&path)
                };
                if imported {
                    app.win.import = false;
                    app.forms.import_routes_only = false;
                    app.forms.import_as_layer = false;
                }
            }
            if ui.button("Cancel").clicked() {
                app.win.import = false;
                app.forms.import_routes_only = false;
                app.forms.import_as_layer = false;
            }
        });
        ui.separator();
        ui.label(
            RichText::new(if routes_only {
                "GPX or OpenCPN backup files under the selected folder"
            } else {
                "KML, GPX, or OpenCPN backup files under the selected folder"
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
                        || crate::import::is_opencpn_navobj_path(path)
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
        app.forms.import_as_layer = false;
    }
}

pub(super) fn export_gpx(ctx: &egui::Context, app: &mut App) {
    if !app.win.export_gpx {
        return;
    }
    let route_index = app.forms.gpx_export_route_index;
    let layer_index = app.forms.gpx_export_layer_index;
    let navobj = app.forms.gpx_export_navobj && route_index.is_none() && layer_index.is_none();
    let mut open = true;
    egui::Window::new(if route_index.is_some() {
        "Export Route as GPX"
    } else if layer_index.is_some() {
        "Export GPX Layer"
    } else if navobj {
        "Export OpenCPN NavObj Backup"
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
        } else if let Some(index) = layer_index {
            if let Some(layer) = app.cfg.gpx_layers.get(index) {
                ui.label(format!("Layer: {}", layer.name));
                ui.label(format!("{} navigation objects", layer.object_count()));
                ui.label("Exports this read-only layer as one GPX file.");
            } else {
                ui.colored_label(
                    egui::Color32::RED,
                    "The selected GPX layer no longer exists.",
                );
            }
        } else {
            ui.label(format!(
                "{} Marks · {} Routes · {} Tracks",
                app.cfg.marks.len(),
                app.cfg.routes.len(),
                app.cfg.tracks.len()
            ));
            if navobj {
                ui.label(
                    "Writes supported navigation data in OpenCPN's GPX-based navobj.xml format.",
                );
            } else {
                ui.label("Exports navigation objects, not imported KML geometry.");
            }
        }
        ui.horizontal(|ui| {
            ui.label("File");
            ui.add(egui::TextEdit::singleline(&mut app.forms.gpx_export_path).desired_width(380.0));
        });
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    route_index.is_none_or(|index| index < app.cfg.routes.len())
                        && layer_index.is_none_or(|index| index < app.cfg.gpx_layers.len()),
                    egui::Button::new(if layer_index.is_some() {
                        "Export GPX layer"
                    } else if navobj {
                        "Export navobj.xml"
                    } else {
                        "Export GPX"
                    }),
                )
                .clicked()
            {
                let path = app.forms.gpx_export_path.clone();
                let result = if let Some(index) = route_index {
                    app.export_route_gpx(index, &path)
                } else if let Some(index) = layer_index {
                    app.export_gpx_layer(index, &path)
                } else if navobj {
                    app.export_navigation_navobj_xml(&path)
                } else {
                    app.export_navigation_gpx(&path)
                };
                match result {
                    Ok(_) => {
                        app.win.export_gpx = false;
                        app.forms.gpx_export_route_index = None;
                        app.forms.gpx_export_layer_index = None;
                        app.forms.gpx_export_navobj = false;
                    }
                    Err(error) => {
                        app.notice(format!("Could not export navigation data: {error:#}"))
                    }
                }
            }
            if ui.button("Cancel").clicked() {
                app.win.export_gpx = false;
                app.forms.gpx_export_route_index = None;
                app.forms.gpx_export_layer_index = None;
                app.forms.gpx_export_navobj = false;
            }
        });
    });
    if !open {
        app.win.export_gpx = false;
        app.forms.gpx_export_route_index = None;
        app.forms.gpx_export_layer_index = None;
        app.forms.gpx_export_navobj = false;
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
        } else if crate::import::is_opencpn_navobj_path(&path)
            || matches!(
                path.extension()
                    .and_then(|extension| extension.to_str())
                    .map(|extension| extension.to_ascii_lowercase())
                    .as_deref(),
                Some("kml" | "gpx")
            )
        {
            paths.push(path);
        }
    }
}
