use crate::app::App;
use eframe::egui::{self, RichText};

/// Windows shared by toolbar buttons, menus, and the Options dialog.
pub fn windows(ctx: &egui::Context, app: &mut App) {
    options(ctx, app);
    crate::ui::marks_manager::show(ctx, app);
    maps(ctx, app);
    layers(ctx, app);
}

fn maps(ctx: &egui::Context, app: &mut App) {
    if !app.win.maps {
        return;
    }
    let mut open = true;
    egui::Window::new("Map Sources")
        .id(egui::Id::new("maps-window"))
        .open(&mut open)
        .default_width(600.0)
        .resizable(true)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Search");
                ui.add(egui::TextEdit::singleline(&mut app.forms.map_filter).desired_width(220.0));
                if ui.button("Clear").clicked() {
                    app.forms.map_filter.clear();
                }
                if ui.button("Options…").clicked() {
                    app.win.options = true;
                    app.forms.options_tab = 1;
                }
            });
            ui.label(
                RichText::new("Choose a base map. Layers and overlays are managed separately.")
                    .weak(),
            );
            ui.separator();

            let filter = app.forms.map_filter.trim().to_ascii_lowercase();
            let mut groups: Vec<String> = app
                .sources
                .iter()
                .filter(|source| {
                    !source.overlay
                        && (filter.is_empty()
                            || source.name.to_ascii_lowercase().contains(&filter)
                            || source.group.to_ascii_lowercase().contains(&filter))
                })
                .map(|source| source.group.clone())
                .collect();
            groups.sort();
            groups.dedup();
            // Always show a Local Maps section so local/imported chart
            // choices are discoverable even before any local source exists.
            if !groups.iter().any(|g| g.eq_ignore_ascii_case("local maps"))
                && (filter.is_empty() || "local maps".contains(&filter))
            {
                groups.push("Local Maps".to_string());
                groups.sort();
            }
            if groups.is_empty() {
                ui.label("No map sources match this search.");
            }
            let available_height = ui.available_height();
            let list_height = if available_height.is_finite() {
                (available_height - 48.0).clamp(180.0, 620.0)
            } else {
                620.0
            };
            egui::ScrollArea::vertical()
                .id_salt("map-sources-list")
                .auto_shrink([false, false])
                .max_height(list_height)
                .show(ui, |ui| {
                    for group in groups {
                        ui.collapsing(group.clone(), |ui| {
                            let indices: Vec<usize> = app
                                .sources
                                .iter()
                                .enumerate()
                                .filter(|(_, source)| {
                                    !source.overlay
                                        && source.group == group
                                        && (filter.is_empty()
                                            || source.name.to_ascii_lowercase().contains(&filter)
                                            || source.group.to_ascii_lowercase().contains(&filter))
                                })
                                .map(|(index, _)| index)
                                .collect();
                            if indices.is_empty() {
                                ui.label("No local chart sets yet — download official KAP charts into your Chart Directory (they appear here), or import an offline pack.");
                                ui.horizontal(|ui| {
                                    if ui
                                        .add(
                                            crate::ui::icons::IconButtonProxy::new(
                                                crate::ui::icons::Icon::Folder,
                                                "Download official charts…",
                                                false,
                                                0.0,
                                            )
                                            .raised(),
                                        )
                                        .clicked()
                                    {
                                        if app.forms.charts_dir_input.is_empty() {
                                            app.forms.charts_dir_input =
                                                crate::config::expand_tilde(&app.cfg.general.export_dir)
                                                    .to_string_lossy()
                                                    .to_string();
                                        }
                                        app.win.chart_downloader = true;
                                    }
                                    if ui.button("Import offline pack…").clicked() {
                                        app.win.open_offline = true;
                                    }
                                });
                            }
                            for index in indices {
                                let (name, max_zoom, credit) = {
                                    let source = &app.sources[index];
                                    (source.name.clone(), source.max_zoom, source.credit.clone())
                                };
                                let selected = app.base == index;
                                ui.horizontal(|ui| {
                                    if ui.radio(selected, &name).clicked() {
                                        app.set_base(index);
                                    }
                                    ui.label(
                                        RichText::new(format!("z0–{max_zoom} · {credit}"))
                                            .small()
                                            .weak(),
                                    );
                                    if selected {
                                        ui.label(RichText::new("ACTIVE").small().strong());
                                    }
                                });
                            }
                        });
                    }
                });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Manage source folder…").clicked() {
                    app.win.options = true;
                    app.forms.options_tab = 1;
                }
                if ui.button("Layers…").clicked() {
                    app.win.layers = true;
                }
                ui.label(
                    RichText::new("New .zmp sources load after restarting the app.")
                        .small()
                        .weak(),
                );
            });
        });
    if !open {
        app.win.maps = false;
    }
}

fn layers(ctx: &egui::Context, app: &mut App) {
    if !app.win.layers {
        return;
    }
    let mut open = true;
    egui::Window::new("Layers")
        .id(egui::Id::new("layers-window"))
        .open(&mut open)
        .default_width(420.0)
        .resizable(true)
        .show(ctx, |ui| {
            ui.heading("Overlays");
            crate::ui::dialogs::source_list(ui, app, true);
            ui.separator();
            ui.add(egui::Slider::new(&mut app.cfg.ui.opacity, 0.0..=1.0).text("Overlay opacity"));
            if ui.button("Hide all overlays").clicked() {
                app.cfg.ui.overlays.clear();
            }
            imported_gpx_layers(ui, app);
        });
    if !open {
        app.win.layers = false;
    }
}

fn imported_gpx_layers(ui: &mut egui::Ui, app: &mut App) {
    ui.separator();
    ui.heading("Imported GPX layers");
    if ui.button("Import GPX layer…").clicked() {
        app.forms.import_path = crate::config::expand_tilde(&app.cfg.general.export_dir)
            .to_string_lossy()
            .to_string();
        app.forms.import_routes_only = false;
        app.forms.import_as_layer = true;
        app.win.import = true;
    }

    if app.cfg.gpx_layers.is_empty() {
        ui.label("No imported GPX layers.");
        return;
    }

    let mut visibility_changed = false;
    let mut export_index = None;
    let mut remove_index = None;
    for (index, layer) in app.cfg.gpx_layers.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            if ui.checkbox(&mut layer.visible, &layer.name).changed() {
                visibility_changed = true;
            }
            ui.label(
                RichText::new(format!("{} objects", layer.object_count()))
                    .small()
                    .weak(),
            );
            if ui.button("Export GPX…").clicked() {
                export_index = Some(index);
            }
            if ui.button("Remove…").clicked() {
                remove_index = Some(index);
            }
        });
    }
    if visibility_changed {
        app.persist();
    }
    if let Some(index) = export_index {
        if let Some(layer) = app.cfg.gpx_layers.get(index) {
            let filename = safe_layer_filename(&layer.name);
            app.forms.gpx_export_route_index = None;
            app.forms.gpx_export_layer_index = Some(index);
            app.forms.gpx_export_navobj = false;
            app.forms.gpx_export_path = crate::config::expand_tilde(&app.cfg.general.export_dir)
                .join(format!("{filename}.gpx"))
                .to_string_lossy()
                .to_string();
            app.win.export_gpx = true;
        }
    }
    if let Some(index) = remove_index {
        app.forms.remove_gpx_layer_index = Some(index);
    }

    let pending = app.forms.remove_gpx_layer_index.and_then(|index| {
        app.cfg
            .gpx_layers
            .get(index)
            .map(|layer| (index, layer.name.clone()))
    });
    if let Some((index, name)) = pending {
        ui.separator();
        ui.label(format!(
            "Remove “{name}” from this app? The original GPX file will not be changed."
        ));
        ui.horizontal(|ui| {
            if ui.button("Remove layer").clicked() {
                app.cfg.gpx_layers.remove(index);
                app.forms.remove_gpx_layer_index = None;
                app.persist();
                app.notice(format!("Removed GPX layer “{name}”"));
            }
            if ui.button("Keep layer").clicked() {
                app.forms.remove_gpx_layer_index = None;
            }
        });
    }
}

fn safe_layer_filename(name: &str) -> String {
    let filename: String = name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
                character
            } else {
                '_'
            }
        })
        .collect();
    if filename.is_empty() {
        "layer".into()
    } else {
        filename
    }
}

fn options(ctx: &egui::Context, app: &mut App) {
    if !app.win.options {
        return;
    }
    let mut open = true;
    egui::Window::new("Options")
        .id(egui::Id::new("options-window"))
        .open(&mut open)
        .default_width(620.0)
        .resizable(true)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (index, label) in ["General", "Maps", "GPS", "Interface"].iter().enumerate() {
                    if ui
                        .selectable_label(app.forms.options_tab == index, *label)
                        .clicked()
                    {
                        app.forms.options_tab = index;
                    }
                }
            });
            ui.separator();
            match app.forms.options_tab {
                1 => maps_options(ui, app),
                2 => gps_options(ui, app),
                3 => interface_options(ui, app),
                _ => general_options(ui, app),
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() {
                    app.persist();
                    app.notice("Settings saved");
                }
                if ui.button("Close").clicked() {
                    app.win.options = false;
                }
            });
        });
    if !open {
        app.win.options = false;
    }
}

fn general_options(ui: &mut egui::Ui, app: &mut App) {
    ui.heading("General");
    ui.checkbox(&mut app.cfg.ui.zoom_to_cursor, "Zoom to cursor");
    ui.checkbox(
        &mut app.cfg.ui.lower_zoom_fallback,
        "Use maps from lower zooms",
    );
    ui.checkbox(&mut app.cfg.ui.status_bar, "Show status bar");
    ui.checkbox(&mut app.cfg.ui.minimap, "Show overview map");
    ui.checkbox(&mut app.cfg.ui.scale_legend, "Show scale legend");
    ui.checkbox(&mut app.cfg.ui.show_compass, "Show compass");
    ui.checkbox(&mut app.cfg.ui.night_mode, "Night mode");
    ui.horizontal(|ui| {
        ui.label("Download mode");
        egui::ComboBox::from_id_salt("options-download-mode")
            .selected_text(crate::sources::DownloadMode::from_id(&app.cfg.ui.download_mode).label())
            .show_ui(ui, |ui| {
                for (id, label) in [
                    ("cache", "Cache"),
                    ("internet", "Internet"),
                    ("cache_internet", "Internet & Cache"),
                ] {
                    if ui
                        .selectable_label(app.cfg.ui.download_mode == id, label)
                        .clicked()
                    {
                        app.set_download_mode(crate::sources::DownloadMode::from_id(id));
                    }
                }
            });
    });
}

fn maps_options(ui: &mut egui::Ui, app: &mut App) {
    ui.heading("Maps and chart sources");
    ui.label("The selected source is the base map shown by the chart.");
    ui.horizontal(|ui| {
        ui.label("Base map");
        let selected = app
            .sources
            .get(app.base)
            .map(|source| source.name.as_str())
            .unwrap_or("None");
        if ui.button(selected).clicked() {
            app.win.maps = true;
        }
        if ui.button("Browse loaded sources…").clicked() {
            app.win.maps = true;
        }
    });
    ui.horizontal(|ui| {
        ui.label("Source folder (.zmp definitions)");
        let mut folder = app.cfg.general.maps_dir.clone().unwrap_or_default();
        if ui
            .add(egui::TextEdit::singleline(&mut folder).desired_width(330.0))
            .changed()
        {
            app.cfg.general.maps_dir = (!folder.trim().is_empty()).then_some(folder);
        }
    });
    ui.label(RichText::new("Point this at a folder of SAS.Planet .zmp definitions. Restart to load newly added sources.").small().weak());
    ui.add(egui::Slider::new(&mut app.cfg.ui.opacity, 0.0..=1.0).text("Overlay opacity"));
    ui.checkbox(
        &mut app.cfg.ui.lower_zoom_fallback,
        "Use a lower zoom when tiles are unavailable",
    );
}

fn gps_options(ui: &mut egui::Ui, app: &mut App) {
    ui.heading("GPS");
    ui.label("Connection, serial, UDP, and NMEA logging settings are in GPS Options.");
    if ui.button("Open GPS Options…").clicked() {
        app.refresh_ports();
        app.win.gps_options = true;
    }
    ui.checkbox(&mut app.cfg.ui.show_gps_track, "Show GPS track");
    ui.checkbox(&mut app.cfg.ui.follow_gps, "Follow GPS position");
    ui.checkbox(&mut app.cfg.ui.centered_gps, "Keep GPS position centred");
    ui.horizontal(|ui| {
        ui.label("Anchor alarm radius");
        ui.add(
            egui::DragValue::new(&mut app.cfg.navigation.anchor_radius_m)
                .range(1.0..=10000.0)
                .suffix(" m"),
        );
    });
}

fn interface_options(ui: &mut egui::Ui, app: &mut App) {
    ui.heading("Interface");
    ui.label("Toolbar visibility is also available from View → Toolbars.");
    ui.checkbox(&mut app.cfg.ui.toolbar_main, "Main");
    ui.checkbox(&mut app.cfg.ui.toolbar_zoom, "Zoom");
    ui.checkbox(&mut app.cfg.ui.toolbar_sources, "Map");
    ui.checkbox(&mut app.cfg.ui.toolbar_marks, "Marks");
    ui.checkbox(&mut app.cfg.ui.toolbar_navigation, "Navigation");
    ui.checkbox(&mut app.cfg.ui.toolbar_gps, "GPS");
    ui.checkbox(&mut app.cfg.ui.toolbar_sensors, "Sensors");
    if ui
        .checkbox(&mut app.cfg.ui.window_borders, "Window borders")
        .changed()
    {
        crate::ui::menu::set_window_borders(ui.ctx(), app.cfg.ui.window_borders);
    }
}
