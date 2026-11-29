use crate::app::App;
use crate::sources::DownloadMode;
use eframe::egui::{self, Ui};

/// The menu bar, laid out exactly like SAS.Planet's `TBXMainMenu`.
pub fn bar(ui: &mut Ui, app: &mut App) {
    egui::menu::bar(ui, |ui| {
        operations(ui, app);
        view(ui, app);
        source(ui, app);
        maps(ui, app);
        layers(ui, app);
        favorites(ui, app);
        placemarks(ui, app);
        gps(ui, app);
        settings(ui, app);
        help(ui, app);
    });
}

fn operations(ui: &mut Ui, app: &mut App) {
    egui::menu::menu_button(ui, "Operations", |ui| {
        if ui.button("Open...").clicked() {
            app.notice("Open (KML/GPX import) is not implemented yet");
            ui.close_menu();
        }
        if ui.button("Open Offline Map...").clicked() {
            app.win.open_offline = true;
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Zoom In\tPgUp").clicked() {
            app.zoom_step(1.0);
            ui.close_menu();
        }
        if ui.button("Zoom Out\tPgDn").clicked() {
            app.zoom_step(-1.0);
            ui.close_menu();
        }
        if ui.button("Go to...\tCtrl+G").clicked() {
            app.win.go_to = true;
            ui.close_menu();
        }
        disabled(ui, "Distance Calculation\tCtrl+R");
        disabled(ui, "Circle Calculation");
        egui::menu::menu_button(ui, "Selection Manager", |ui| {
            if ui.button("Selection Manager...").clicked() {
                app.win.selection_manager = true;
                ui.close_menu();
            }
            ui.separator();
            if ui.button("Rectangular Selection	Ctrl+Shift+R").clicked() {
                app.set_tool(crate::app::Tool::RectSelect);
                app.win.selection_manager = true;
                ui.close_menu();
            }
            if ui.selectable_label(app.tool == crate::app::Tool::PolygonSelect, "Polygonal Selection").clicked() {
                app.set_tool(crate::app::Tool::PolygonSelect);
                app.win.selection_manager = true;
                ui.close_menu();
            }
            disabled(ui, "Polyline Selection");
            if ui.button("By Coordinates").clicked() {
                app.win.by_coordinates = true;
                ui.close_menu();
            }
            if ui.button("Visible Area	Ctrl+Shift+Z").clicked() {
                app.select_visible();
                app.win.selection_manager = true;
                ui.close_menu();
            }
            if ui.add_enabled(app.last_selection.is_some(), egui::Button::new("Last Selection	Ctrl+Shift+L")).clicked() {
                let sel = app.last_selection.clone().unwrap_or_default();
                app.set_selection(sel);
                app.win.selection_manager = true;
                ui.close_menu();
            }
            if ui.add_enabled(app.last_selection.is_some(), egui::Button::new("Edit Last Selection")).clicked() {
                let sel = app.last_selection.clone().unwrap_or_default();
                app.set_selection(sel);
                app.set_tool(crate::app::Tool::RectSelect);
                ui.close_menu();
            }
            disabled(ui, "Load from File");
        });
        if ui.button("Cache Manager").clicked() {
            app.win.cache_info = true;
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Quit\tAlt+F4").clicked() {
            app.persist();
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    });
}

fn view(ui: &mut Ui, app: &mut App) {
    egui::menu::menu_button(ui, "View", |ui| {
        egui::menu::menu_button(ui, "Interface", |ui| {
            ui.checkbox(&mut app.cfg.ui.status_bar, "Status Bar");
            ui.checkbox(&mut app.cfg.ui.minimap, "Overview Map");
            ui.checkbox(&mut app.cfg.ui.scale_legend, "Scale Legend");
            ui.checkbox(&mut app.cfg.ui.layers_panel, "Layers Panel");
        });
        egui::menu::menu_button(ui, "Lat/Lon Grid", |ui| {
            if ui.add(egui::Button::new("No")).clicked() {
                app.notice("Grids arrive in a later milestone");
                ui.close_menu();
            }
            disabled(ui, "Auto");
            disabled(ui, "1°");
        });
        egui::menu::menu_button(ui, "Projection", |ui| {
            disabled(ui, "Map Original Projection (from zmp)");
        });
        ui.separator();
        ui.checkbox(&mut app.cfg.ui.zoom_to_cursor, "Zoom to Cursor");
        ui.checkbox(&mut app.cfg.ui.lower_zoom_fallback, "Use Maps from Lower Zooms");
        ui.checkbox(&mut app.cfg.ui.night_mode, "Night Mode (Color Inversion)\tCtrl+I");
        ui.separator();
        if ui.button("Full screen\tF11").clicked() {
            toggle_fullscreen(ui.ctx());
            ui.close_menu();
        }
        if ui.button("Debug Info").clicked() {
            app.cfg.ui.debug_info = !app.cfg.ui.debug_info;
            ui.close_menu();
        }
    });
}

fn source(ui: &mut Ui, app: &mut App) {
    egui::menu::menu_button(ui, "Source", |ui| {
        let current = DownloadMode::from_id(&app.cfg.ui.download_mode);
        for (id, label) in [("cache", "Cache\tCtrl+F5"), ("internet", "Internet\tCtrl+F6"), ("cache_internet", "Internet && Cache\tCtrl+F7")] {
            if ui.add(egui::Button::new(label).selected(current.id() == id)).clicked() {
                app.set_download_mode(DownloadMode::from_id(id));
                ui.close_menu();
            }
        }
    });
}

fn maps(ui: &mut Ui, app: &mut App) {
    egui::menu::menu_button(ui, "Maps", |ui| {
        crate::ui::dialogs::source_list(ui, app, false);
        ui.separator();
        disabled(ui, "Map Settings\tCtrl+Shift+H");
    });
}

fn layers(ui: &mut Ui, app: &mut App) {
    egui::menu::menu_button(ui, "Layers", |ui| {
        crate::ui::dialogs::source_list(ui, app, true);
        ui.separator();
        if ui.button("Hide All").clicked() {
            app.cfg.ui.overlays.clear();
            ui.close_menu();
        }
        disabled(ui, "Layer Settings");
    });
}

fn favorites(ui: &mut Ui, app: &mut App) {
    egui::menu::menu_button(ui, "Favorites", |ui| {
        if ui.button("Add").clicked() {
            app.win.add_favorite = true;
            ui.close_menu();
        }
        if ui.button("Manage").clicked() {
            app.win.favorites = true;
            ui.close_menu();
        }
        if !app.cfg.favorites.is_empty() {
            ui.separator();
            let items = app.cfg.favorites.clone();
            for f in &items {
                if ui.button(&f.name).clicked() {
                    app.go_to(f.center.0, f.center.1, Some(f.zoom));
                    ui.close_menu();
                }
            }
        }
    });
}

fn placemarks(ui: &mut Ui, app: &mut App) {
    egui::menu::menu_button(ui, "Placemarks", |ui| {
        if ui.button("Add Placemark").clicked() {
            app.win.add_placemark = true;
            ui.close_menu();
        }
        disabled(ui, "Add Path");
        disabled(ui, "Add Polygon");
        if ui.button("Placemark Manager").clicked() {
            app.win.placemarks = true;
            ui.close_menu();
        }
        if ui.button("Hide All Placemarks").clicked() {
            app.cfg.ui.show_placemark_names = false;
            ui.close_menu();
        }
        egui::menu::menu_button(ui, "Marks Database", |ui| disabled(ui, "Default"));
        ui.checkbox(&mut app.cfg.ui.show_placemark_names, "Show Placemark Names");
    });
}

fn gps(ui: &mut Ui, app: &mut App) {
    egui::menu::menu_button(ui, "GPS", |ui| {
        let live = app.gps_live();
        if ui.button(if live { "Disconnect\tCtrl+Alt+G" } else { "Connect to GPS Receiver\tCtrl+Alt+G" }).clicked() {
            if live {
                app.gps_disconnect();
            } else {
                app.gps_connect(None, None);
            }
            ui.close_menu();
        }
        if ui.button("Listen on UDP...").clicked() {
            app.win.gps_options = true;
            ui.close_menu();
        }
        ui.separator();
        ui.checkbox(&mut app.cfg.ui.show_gps_track, "Show GPS Track\tCtrl+Alt+T");
        ui.checkbox(&mut app.cfg.ui.follow_gps, "Follow GPS Position");
        ui.checkbox(&mut app.cfg.ui.centered_gps, "Centered GPS Position");
        ui.separator();
        if ui.add_enabled(app.gps_live() && app.gps_fix().is_some(), egui::Button::new("Add Placemark\tCtrl+Alt+R")).clicked() {
            if app.gps_live() {
                if let Some(p) = app.gps_fix().map(|f| f.position()) {
                    app.add_placemark("GPS point", p);
                }
            }
            ui.close_menu();
        }
        disabled(ui, "Add Track to Database");
        if ui.button("Delete Track").clicked() {
            app.gps_clear_track();
            ui.close_menu();
        }
        ui.separator();
        if ui.button("GPS Status").clicked() {
            app.win.gps = true;
            ui.close_menu();
        }
        if ui.button("Options").clicked() {
            app.win.gps_options = true;
            ui.close_menu();
        }
    });
}

fn settings(ui: &mut Ui, app: &mut App) {
    egui::menu::menu_button(ui, "Settings", |ui| {
        disabled(ui, "Map Settings");
        egui::menu::menu_button(ui, "Layer Settings", |ui| {
            disabled(ui, "Options");
            disabled(ui, "Interface Options");
        });
        egui::menu::menu_button(ui, "Language", |ui| {
            if ui.add(egui::Button::new("English").selected(true)).clicked() {
                ui.close_menu();
            }
        });
        ui.separator();
        if ui.button("Save settings").clicked() {
            app.persist();
            app.notice("Settings saved");
            ui.close_menu();
        }
    });
}

fn help(ui: &mut Ui, app: &mut App) {
    egui::menu::menu_button(ui, "Help", |ui| {
        for (label, url) in [
            ("Online Help", "https://www.sasgis.org/wikisasiya/"),
            ("Web Site", "https://www.sasgis.org/"),
            ("Community", "https://www.sasgis.org/forum/"),
            ("Issue Tracker", "https://github.com/sasgis/sas.planet.src/issues"),
            ("SAS.Planet source (Pascal)", "https://github.com/sasgis/sas.planet.src"),
        ] {
            if ui.button(label).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                ui.close_menu();
            }
        }
        ui.separator();
        if ui.button("Command Line Parameters").clicked() {
            app.win.command_line = true;
            ui.close_menu();
        }
        if ui.button("Check for Updates").clicked() {
            app.notice("Updates: pull the git repository and rebuild");
            ui.close_menu();
        }
        if ui.button("About").clicked() {
            app.win.about = true;
            ui.close_menu();
        }
    });
}

fn disabled(ui: &mut Ui, label: &str) {
    if ui.add_enabled(false, egui::Button::new(label)).on_disabled_hover_text("Not implemented in this port yet").clicked() {
        ui.close_menu();
    }
}

pub fn toggle_fullscreen(ctx: &egui::Context) {
    let now = ctx.input(|i| i.viewport().fullscreen).unwrap_or(false);
    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!now));
}
