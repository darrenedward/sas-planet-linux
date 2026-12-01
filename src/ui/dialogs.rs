use crate::app::App;
use eframe::egui::{self, RichText};
use std::path::{Path, PathBuf};

/// Base maps (radio) or overlays (checkboxes), in SAS.Planet-style submenus.
pub fn source_list(ui: &mut egui::Ui, app: &mut App, overlays: bool) {
    let mut groups: Vec<String> = Vec::new();
    for s in app.sources.iter().filter(|s| s.overlay == overlays) {
        if !groups.contains(&s.group) {
            groups.push(s.group.clone());
        }
    }
    groups.sort_by_key(|group| (group_rank(group), group.to_lowercase()));
    for group in groups {
        if group.is_empty() {
            source_items(ui, app, overlays, "");
        } else {
            ui.menu_button(&group, |ui| source_items(ui, app, overlays, &group));
        }
    }
}

fn source_items(ui: &mut egui::Ui, app: &mut App, overlays: bool, group: &str) {
    let indices: Vec<usize> = app.sources.iter().enumerate().filter(|(_, s)| s.overlay == overlays && s.group == group).map(|(i, _)| i).collect();
    for i in indices {
        let name = app.sources[i]
            .hotkey
            .and_then(crate::sources::shortcut_label)
            .map(|key| format!("{}\t{key}", app.sources[i].name))
            .unwrap_or_else(|| app.sources[i].name.clone());
        if overlays {
            let before = app.overlay_on(i);
            let mut on = before;
            if ui.checkbox(&mut on, &name).changed() && on != before {
                app.toggle_overlay(i);
            }
        } else if ui.radio(app.base == i, &name).clicked() {
            app.set_base(i);
            ui.close_menu();
        }
    }
}

fn group_rank(group: &str) -> usize {
    const ORDER: &[&str] = &[
        "Google", "Yandex", "Kosmosnimki.ru", "Nokia", "Navteq", "GeoHub",
        "Genplan of Moscow (Yabloko)", "Bing", "Geoportal", "Yahoo!", "Other maps",
        "Historic", "Tourism", "Marine maps", "Water maps", "Space", "Local Maps",
        "OSM", "Genshtab", "ESRI", "Fly maps", "GoogleEarth", "Rosreestr", "Here",
        "ITO Map (OSM)", "Hillshade", "Mapbox", "Mobile coverage area",
    ];
    ORDER.iter().position(|candidate| candidate.eq_ignore_ascii_case(group)).unwrap_or(ORDER.len())
}

pub fn windows(ctx: &egui::Context, app: &mut App) {
    go_to(ctx, app);
    crate::ui::navigation::anchor_window(ctx, app);
    about(ctx, app);
    add_mark(ctx, app);
    cache_info(ctx, app);
    command_line(ctx, app);
    by_coordinates(ctx, app);
    import_file(ctx, app);
    export_gpx(ctx, app);
    open_offline(ctx, app);
}

fn go_to(ctx: &egui::Context, app: &mut App) {
    let mut open = app.win.go_to;
    if !open {
        return;
    }
    egui::Window::new("Go to").id(egui::Id::new("go-to")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
        if app.forms.go_to_lon == 0.0 && app.forms.go_to_lat == 0.0 {
            app.forms.go_to_lon = app.viewport.center.lon;
            app.forms.go_to_lat = app.viewport.center.lat;
            app.forms.go_to_zoom = app.viewport.zoom;
        }
        ui.label("Longitude / latitude (WGS 84) and zoom");
        ui.horizontal(|ui| {
            ui.label("Lon");
            ui.add(egui::DragValue::new(&mut app.forms.go_to_lon).speed(0.01).range(-180.0..=180.0).custom_formatter(|v, _| format!("{v:.5}")));
            ui.label("Lat");
            ui.add(egui::DragValue::new(&mut app.forms.go_to_lat).speed(0.01).range(-90.0..=90.0).custom_formatter(|v, _| format!("{v:.5}")));
            ui.label("Zoom");
            ui.add(egui::DragValue::new(&mut app.forms.go_to_zoom).speed(0.1).range(0.0..=24.0).custom_formatter(|v, _| format!("{v:.1}")));
        });
        ui.horizontal(|ui| {
            if ui.button("Go").clicked() {
                app.go_to(app.forms.go_to_lon, app.forms.go_to_lat, Some(app.forms.go_to_zoom));
                app.win.go_to = false;
            }
            if ui.button("Navigate").clicked() {
                let point = crate::geo::LonLat::new(app.forms.go_to_lon, app.forms.go_to_lat);
                app.go_to(point.lon, point.lat, Some(app.forms.go_to_zoom));
                app.navigate_to(point);
                app.win.go_to = false;
            }
            if ui.button("Cancel").clicked() {
                app.win.go_to = false;
            }
        });
    });
    if !open {
        app.win.go_to = false;
    }
}

fn about(ctx: &egui::Context, app: &mut App) {
    if !app.win.about {
        return;
    }
    let mut open = true;
    egui::Window::new("About").id(egui::Id::new("about")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
        ui.set_max_width(420.0);
        ui.heading("SAS.Planet");
        ui.label(RichText::new("Linux port in Rust").weak());
        ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
        ui.add_space(6.0);
        ui.label("A chart viewer and tile downloader built from the SAS.Planet map-source definitions: Navionics marine charts, satellite imagery, seamarks, GPS/NMEA input.");
        ui.add_space(6.0);
        ui.label(RichText::new("Map data © their respective providers: Navionics, Esri, Maxar, Google, Bing, Yandex, OpenSeaMap contributors.").small());
        ui.label(RichText::new("Original SAS.Planet is GPL-3.0 by the SAS.GIS team; this port is GPL-3.0-or-later.").small());
        ui.horizontal(|ui| {
            if ui.small_button("SAS.Planet source").clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab("https://github.com/sasgis/sas.planet.src"));
            }
            if ui.small_button("Close").clicked() {
                app.win.about = false;
            }
        });
    });
    if !open {
        app.win.about = false;
    }
}

fn add_mark(ctx: &egui::Context, app: &mut App) {
    if !app.win.add_mark {
        return;
    }
    let mut open = true;
    if let Some(position) = app.forms.mark_position.take() {
        app.forms.mark_lon = position.lon;
        app.forms.mark_lat = position.lat;
        app.forms.mark_form_initialized = true;
    }
    if !app.forms.mark_form_initialized {
        app.forms.mark_lon = app.viewport.center.lon;
        app.forms.mark_lat = app.viewport.center.lat;
        app.forms.mark_form_initialized = true;
    }
    let editing = app.forms.mark_edit_index.is_some();
    egui::Window::new(if editing { "Edit Mark" } else { "Add Mark" }).id(egui::Id::new("add-mark")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label("Longitude");
            ui.add(egui::DragValue::new(&mut app.forms.mark_lon).speed(0.001).range(-180.0..=180.0).custom_formatter(|v, _| format!("{v:.5}")));
            ui.label("Latitude");
            ui.add(egui::DragValue::new(&mut app.forms.mark_lat).speed(0.001).range(-90.0..=90.0).custom_formatter(|v, _| format!("{v:.5}")));
        });
        ui.label("Name");
        ui.text_edit_singleline(&mut app.forms.name);
        ui.label("Description");
        ui.add(egui::TextEdit::multiline(&mut app.forms.mark_description).desired_rows(3));
        ui.horizontal(|ui| {
            egui::ComboBox::from_label("Category")
                .selected_text(&app.forms.mark_category)
                .show_ui(ui, |ui| {
                    for category in ["Fishing", "Hazard", "Anchorage", "Other"] {
                        ui.selectable_value(&mut app.forms.mark_category, category.into(), category);
                    }
                });
            egui::ComboBox::from_label("Symbol")
                .selected_text(&app.forms.mark_symbol)
                .show_ui(ui, |ui| {
                    for (symbol, label) in [("pin", "Pin"), ("star", "Star"), ("cross", "Cross")] {
                        ui.selectable_value(&mut app.forms.mark_symbol, symbol.into(), label);
                    }
                });
        });
        ui.horizontal(|ui| {
            if ui.button(if editing { "Save" } else { "Add" }).clicked() {
                app.save_mark();
            }
            if ui.button("Cancel").clicked() {
                app.cancel_mark();
            }
        });
    });
    if !open {
        app.cancel_mark();
    }
}

fn cache_info(ctx: &egui::Context, app: &mut App) {
    if !app.win.cache_info {
        return;
    }
    let mut open = true;
    egui::Window::new("Cache Manager").id(egui::Id::new("cache-info")).open(&mut open).default_width(480.0).show(ctx, |ui| {
        ui.label(RichText::new("Offline charts (read-only MBTiles)").strong());
        for p in &app.pack_infos {
            ui.horizontal(|ui| {
                ui.label(&p.label);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(match p.zoom { Some((a, b)) => format!("z{a}–{b}"), None => "empty".into() }).weak());
                });
            });
        }
        for problem in &app.pack_problems {
            ui.colored_label(egui::Color32::RED, problem);
        }
        ui.separator();
        ui.label(RichText::new("Download cache").strong());
        ui.label(format!("Folder: {}", app.cache_dir.display()));
        ui.label(format!("Tiles from cache this session: {}", app.loader.from_cache));
        ui.label(format!("Tiles downloaded this session: {} ({:.1} KB)", app.loader.from_network, app.loader.downloaded_bytes as f64 / 1024.0));
        if let Some((loaded, skipped)) = app.zmp_loaded {
            ui.label(format!(".zmp sources loaded as templates: {loaded} (skipped {skipped} scripted ones)"));
        }
        if app.loader.failures > 0 {
            ui.colored_label(egui::Color32::from_rgb(180, 40, 40), format!("Failed tiles: {}", app.loader.failures));
            if let Some(e) = &app.loader.last_error {
                ui.label(RichText::new(e).small().monospace());
            }
            if ui.button("Retry failed tiles").clicked() {
                app.loader.reset_failures();
            }
        }
    });
    if !open {
        app.win.cache_info = false;
    }
}

fn command_line(ctx: &egui::Context, app: &mut App) {
    if !app.win.command_line {
        return;
    }
    let mut open = true;
    egui::Window::new("Command Line Parameters").id(egui::Id::new("cmdline")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
        ui.label(RichText::new("sas-planet [--base <source-id>] [--zoom <n>] [--center <lon>,<lat>] [--gps-sim]").monospace());
        ui.label("Source ids are listed in Maps; for example navionics, navionics_sonar, esri_imagery, bing_aerial, google_sat.");
    });
    if !open {
        app.win.command_line = false;
    }
}

fn by_coordinates(ctx: &egui::Context, app: &mut App) {
    if !app.win.by_coordinates {
        return;
    }
    let mut open = true;
    let sel = app.selection.clone().unwrap_or_else(|| {
        let c = app.viewport.center;
        crate::map::selection::Selection::new(c.lon - 0.1, c.lat - 0.1, c.lon + 0.1, c.lat + 0.1)
    });
    if app.forms.coords == [0.0; 4] {
        let b = sel.bounds();
        app.forms.coords = [b.west, b.south, b.east, b.north];
    }
    egui::Window::new("Selection by Coordinates")
        .id(egui::Id::new("by-coordinates"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            let c = &mut app.forms.coords;
            egui::Grid::new("coord-grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                ui.label("West"); ui.add(egui::DragValue::new(&mut c[0]).speed(0.002).range(-180.0..=180.0)); ui.end_row();
                ui.label("South"); ui.add(egui::DragValue::new(&mut c[1]).speed(0.002).range(-85.0..=85.0)); ui.end_row();
                ui.label("East"); ui.add(egui::DragValue::new(&mut c[2]).speed(0.002).range(-180.0..=180.0)); ui.end_row();
                ui.label("North"); ui.add(egui::DragValue::new(&mut c[3]).speed(0.002).range(-85.0..=85.0)); ui.end_row();
            });
            ui.label("Degrees, WGS 84.");
            ui.horizontal(|ui| {
                if ui.button("Select").clicked() {
                    let c = app.forms.coords;
                    app.set_selection(crate::map::selection::Selection::new(c[0], c[1], c[2], c[3]));
                    app.win.by_coordinates = false;
                    app.win.selection_manager = true;
                }
                if ui.button("Cancel").clicked() {
                    app.win.by_coordinates = false;
                }
            });
        });
    if !open {
        app.win.by_coordinates = false;
    }
}

fn import_file(ctx: &egui::Context, app: &mut App) {
    if !app.win.import {
        return;
    }
    let mut open = true;
    egui::Window::new("Open KML/GPX")
        .id(egui::Id::new("import-file"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(520.0)
        .show(ctx, |ui| {
            ui.label("Import geographic shapes without changing the tile cache.");
            ui.label("KML areas become a selection; points and GPX tracks are displayed on the map.");
            ui.horizontal(|ui| {
                ui.label("File");
                ui.add(egui::TextEdit::singleline(&mut app.forms.import_path).desired_width(380.0));
            });
            ui.horizontal(|ui| {
                if ui.button("Import").clicked() && app.import_file(&app.forms.import_path.clone()) {
                    app.win.import = false;
                }
                if ui.button("Cancel").clicked() {
                    app.win.import = false;
                }
            });
            ui.separator();
            ui.label(RichText::new("KML/GPX files under the selected folder").strong());
            let selected = crate::config::expand_tilde(&app.forms.import_path);
            let directory = if selected.is_dir() {
                selected
            } else {
                selected.parent().unwrap_or_else(|| Path::new(".")).to_path_buf()
            };
            egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                for path in import_candidates(&directory) {
                    let label = path.strip_prefix(&directory).unwrap_or(&path).display().to_string();
                    if ui.selectable_label(false, label).clicked() {
                        app.forms.import_path = path.to_string_lossy().to_string();
                    }
                }
            });
        });
    if !open {
        app.win.import = false;
    }
}

fn export_gpx(ctx: &egui::Context, app: &mut App) {
    if !app.win.export_gpx {
        return;
    }
    let mut open = true;
    egui::Window::new("Export Navigation Objects as GPX")
        .id(egui::Id::new("export-navigation-gpx"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.label(format!(
                "{} Marks · {} Routes · {} Tracks",
                app.cfg.marks.len(),
                app.cfg.routes.len(),
                app.cfg.tracks.len()
            ));
            ui.label("Exports navigation objects, not imported KML geometry.");
            ui.horizontal(|ui| {
                ui.label("File");
                ui.add(
                    egui::TextEdit::singleline(&mut app.forms.gpx_export_path)
                        .desired_width(380.0),
                );
            });
            ui.horizontal(|ui| {
                if ui.button("Export GPX").clicked() {
                    match app.export_navigation_gpx(&app.forms.gpx_export_path.clone()) {
                        Ok(_) => app.win.export_gpx = false,
                        Err(error) => app.notice(format!("Could not export GPX: {error:#}")),
                    }
                }
                if ui.button("Cancel").clicked() {
                    app.win.export_gpx = false;
                }
            });
        });
    if !open {
        app.win.export_gpx = false;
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
        } else if matches!(path.extension().and_then(|extension| extension.to_str()).map(|extension| extension.to_ascii_lowercase()).as_deref(), Some("kml" | "gpx")) {
            paths.push(path);
        }
    }
}

fn open_offline(ctx: &egui::Context, app: &mut App) {
    if !app.win.open_offline {
        return;
    }
    let mut open = true;
    egui::Window::new("Open Offline Map")
        .id(egui::Id::new("open-offline"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.label("View an MBTiles file as if it were downloaded cache. This is for checking a chart; the app normally works from its own cache.");
            ui.horizontal(|ui| {
                ui.label("File");
                ui.add(egui::TextEdit::singleline(&mut app.forms.offline_path).desired_width(420.0));
            });
            ui.horizontal(|ui| {
                ui.label("Treat as");
                let current = app.sources.iter().find(|s| s.id == app.forms.offline_source).map(|s| s.name.clone()).unwrap_or_default();
                egui::ComboBox::from_id_salt("offline-source").selected_text(current).show_ui(ui, |ui| {
                    for s in app.sources.iter().filter(|s| !s.overlay) {
                        if ui.selectable_label(app.forms.offline_source == s.id, &s.name).clicked() {
                            app.forms.offline_source = s.id.clone();
                        }
                    }
                });
                if ui.button("Open").clicked() {
                    let path = app.forms.offline_path.clone();
                    let source = app.forms.offline_source.clone();
                    app.open_offline_map(&path, &source);
                    app.win.open_offline = false;
                }
                if ui.button("Cancel").clicked() {
                    app.win.open_offline = false;
                }
            });
        });
    if !open {
        app.win.open_offline = false;
    }
}
