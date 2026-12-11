use crate::app::App;
use crate::sources::DownloadMode;
use eframe::egui::{self, Ui};

mod navigation;

/// The menu bar, laid out exactly like SAS.Planet's `TBXMainMenu`.
pub fn bar(ui: &mut Ui, app: &mut App) {
    egui::menu::bar(ui, |ui| {
        operations(ui, app);
        view(ui, app);
        source(ui, app);
        maps(ui, app);
        layers(ui, app);
        marks(ui, app);
        navigation::navigation(ui, app);
        navigation::pois(ui, app);
        navigation::gps(ui, app);
        settings(ui, app);
        help(ui, app);
    });
}

fn operations(ui: &mut Ui, app: &mut App) {
    egui::menu::menu_button(ui, "Operations", |ui| {
        disabled(ui, "Create Shortcut");
        if ui.button("Open...\t(KML/GPX/OpenCPN backup)").clicked() {
            app.forms.import_routes_only = false;
            app.forms.import_as_layer = false;
            app.win.import = true;
            ui.close_menu();
        }
        if ui.button("Export Navigation Objects...\t(GPX)").clicked() {
            app.forms.gpx_export_route_index = None;
            app.forms.gpx_export_layer_index = None;
            app.forms.gpx_export_navobj = false;
            app.win.export_gpx = true;
            ui.close_menu();
        }
        if ui
            .button("Export OpenCPN NavObj backup...\t(XML)")
            .clicked()
        {
            app.forms.gpx_export_route_index = None;
            app.forms.gpx_export_layer_index = None;
            app.forms.gpx_export_navobj = true;
            app.forms.gpx_export_path = crate::config::expand_tilde("~/Charts/navobj.xml")
                .to_string_lossy()
                .to_string();
            app.win.export_gpx = true;
            ui.close_menu();
        }
        if ui.button("Open Offline Map...").clicked() {
            app.win.open_offline = true;
            ui.close_menu();
        }
        if ui.button("Download Official Charts (KAP)...").clicked() {
            if app.forms.charts_dir_input.is_empty() {
                app.forms.charts_dir_input =
                    crate::config::expand_tilde(&app.cfg.general.export_dir)
                        .to_string_lossy()
                        .to_string();
            }
            app.win.chart_downloader = true;
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Go to...\tCtrl+G").clicked() {
            app.win.go_to = true;
            ui.close_menu();
        }
        if ui.button("Distance Calculation\tCtrl+L").clicked() {
            app.set_tool(crate::app::Tool::MeasureDistance);
            ui.close_menu();
        }
        if ui.button("Circle Calculation").clicked() {
            app.set_tool(crate::app::Tool::MeasureCircle);
            ui.close_menu();
        }
        ui.separator();
        ui.menu_button("Selection Manager", |ui| {
            if ui
                .selectable_label(app.tool == crate::app::Tool::Move, "Navigate Map")
                .on_hover_text("Pan the map without creating a selection")
                .clicked()
            {
                app.set_tool(crate::app::Tool::Move);
                ui.close_menu();
            }
            if ui.button("Rectangular Selection\tAlt+R").clicked() {
                app.set_tool(crate::app::Tool::RectSelect);
                app.win.selection_manager = true;
                ui.close_menu();
            }
            if ui
                .selectable_label(
                    app.tool == crate::app::Tool::PolygonSelect,
                    "Polygonal Selection\tAlt+P",
                )
                .clicked()
            {
                app.set_tool(crate::app::Tool::PolygonSelect);
                app.win.selection_manager = true;
                ui.close_menu();
            }
            disabled(ui, "Polyline Selection");
            if ui.button("By Coordinates").clicked() {
                app.win.by_coordinates = true;
                ui.close_menu();
            }
            if ui.button("Visible Area\tCtrl+A").clicked() {
                app.select_visible();
                app.win.selection_manager = true;
                ui.close_menu();
            }
            if ui
                .add_enabled(
                    app.last_selection.is_some(),
                    egui::Button::new("Last Selection\tCtrl+B"),
                )
                .clicked()
            {
                let sel = app.last_selection.clone().unwrap_or_default();
                app.set_selection(sel);
                app.win.selection_manager = true;
                ui.close_menu();
            }
            if ui
                .add_enabled(
                    app.last_selection.is_some(),
                    egui::Button::new("Edit Last Selection"),
                )
                .clicked()
            {
                let sel = app.last_selection.clone().unwrap_or_default();
                app.set_selection(sel);
                app.set_tool(crate::app::Tool::RectSelect);
                ui.close_menu();
            }
            disabled(ui, "Load from File\tCtrl+F");
        });
        ui.separator();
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
        ui.menu_button("Toolbars", |ui| {
            ui.checkbox(&mut app.cfg.ui.toolbar_main, "Main");
            ui.checkbox(&mut app.cfg.ui.toolbar_zoom, "Zoom");
            ui.checkbox(&mut app.cfg.ui.toolbar_sources, "Map");
            ui.checkbox(&mut app.cfg.ui.toolbar_gps, "GPS");
            ui.checkbox(&mut app.cfg.ui.toolbar_marks, "Marks");
            ui.checkbox(&mut app.cfg.ui.toolbar_navigation, "Navigation");
            ui.checkbox(&mut app.cfg.ui.toolbar_sensors, "Sensors");
            disabled(ui, "Search");
            disabled(ui, "Search Results");
            disabled(ui, "Merge Polygons");
            disabled(ui, "Elevation Profile");
            disabled(ui, "Time Interval for Cached Tiles Map");
            ui.menu_button("Sensors", |ui| {
                ui.checkbox(&mut app.cfg.ui.toolbar_sensors, "Show Sensors toolbar");
                ui.separator();
                if ui.button("GPS status…").clicked() {
                    app.win.gps = true;
                    ui.close_menu();
                }
                ui.add_enabled(false, egui::Button::new("Depth — not connected"))
                    .on_disabled_hover_text("No depth sensor is configured");
                ui.add_enabled(false, egui::Button::new("Heading — not connected"))
                    .on_disabled_hover_text("No heading sensor is configured");
                ui.add_enabled(false, egui::Button::new("AIS — not connected"))
                    .on_disabled_hover_text("No AIS receiver is configured");
            });
            ui.separator();
            disabled(ui, "Lock Toolbars");
        });
        ui.menu_button("Interface", |ui| {
            ui.checkbox(&mut app.cfg.ui.status_bar, "Status Bar");
            ui.checkbox(&mut app.cfg.ui.minimap, "Overview Map");
            ui.checkbox(&mut app.cfg.ui.scale_legend, "Scale Legend");
            ui.checkbox(&mut app.cfg.ui.show_compass, "Compass");
            ui.checkbox(&mut app.cfg.ui.layers_panel, "Layers Panel");
            ui.checkbox(&mut app.cfg.ui.debug_info, "Debug Info");
        });
        ui.menu_button("Cached Tiles Map", |ui| disabled(ui, "Show cached tiles"));
        ui.menu_button("Tile Boundaries", |ui| {
            if ui
                .checkbox(&mut app.cfg.ui.tile_boundaries, "Show tile boundaries")
                .changed()
            {
                ui.close_menu();
            }
        });
        ui.menu_button("GenShtab Maps Boundaries", |ui| {
            disabled(ui, "Show map boundaries")
        });
        ui.menu_button("Lat/Lon Grid", |ui| {
            for (mode, label) in [
                (crate::map::grid::Mode::None, "No"),
                (crate::map::grid::Mode::Auto, "Auto"),
                (crate::map::grid::Mode::OneDegree, "1°"),
            ] {
                if ui
                    .radio(
                        crate::map::grid::Mode::from_id(&app.cfg.ui.lat_lon_grid) == mode,
                        label,
                    )
                    .clicked()
                {
                    app.cfg.ui.lat_lon_grid = mode.id().into();
                    ui.close_menu();
                }
            }
        });
        ui.menu_button("Projection", |ui| {
            disabled(ui, "Map Original Projection (from zmp)")
        });
        ui.menu_button("Maps", |ui| disabled(ui, "Map Settings"));
        ui.menu_button("Versions", |ui| disabled(ui, "Map versions"));
        ui.separator();
        if ui.button("Full screen\tF11").clicked() {
            toggle_fullscreen(ui.ctx());
            ui.close_menu();
        }
        if ui.button("Hide Window Borders\tAlt+F11").clicked() {
            app.cfg.ui.window_borders = !app.cfg.ui.window_borders;
            set_window_borders(ui.ctx(), app.cfg.ui.window_borders);
            ui.close_menu();
        }
        ui.checkbox(&mut app.cfg.ui.zoom_to_cursor, "Zoom to Cursor");
        ui.checkbox(
            &mut app.cfg.ui.lower_zoom_fallback,
            "Use Maps from Lower Zooms",
        );
        disabled(ui, "Use Layers from Lower Zooms");
        disabled(ui, "Use Vector Layers from Lower Zooms");
        disabled(ui, "Zoom Animation");
        disabled(ui, "Inertial Movement");
        disabled(ui, "Azimuth Circle");
        ui.checkbox(
            &mut app.cfg.ui.night_mode,
            "Night Mode (Color Inversion)\tAlt+N",
        );
        if ui
            .add_enabled(
                app.last_selection.is_some(),
                egui::Button::new("Previous Selection"),
            )
            .clicked()
        {
            let selection = app.last_selection.clone().unwrap_or_default();
            app.set_selection(selection);
            app.win.selection_manager = true;
            ui.close_menu();
        }
        disabled(ui, "Navigation Arrow");
        disabled(ui, "Sun Calculator");
        disabled(ui, "Moon Calculator");
    });
}

fn source(ui: &mut Ui, app: &mut App) {
    egui::menu::menu_button(ui, "Source", |ui| {
        let current = DownloadMode::from_id(&app.cfg.ui.download_mode);
        for (id, label) in [
            ("local", "Local\tAlt+L"),
            ("cache", "Cache\tAlt+C"),
            ("internet", "Internet\tAlt+I"),
            ("cache_internet", "Internet & Cache\tAlt+B"),
        ] {
            if ui
                .add(egui::Button::new(label).selected(current.id() == id))
                .clicked()
            {
                app.set_download_mode(DownloadMode::from_id(id));
                ui.close_menu();
            }
        }
    });
}

fn maps(ui: &mut Ui, app: &mut App) {
    egui::menu::menu_button(ui, "Maps", |ui| {
        if ui.button("Map Source Manager…").clicked() {
            app.win.maps = true;
            ui.close_menu();
        }
        ui.separator();
        egui::ScrollArea::vertical()
            .max_height(620.0)
            .show(ui, |ui| {
                crate::ui::dialogs::source_list(ui, app, false);
            });
    });
}

fn layers(ui: &mut Ui, app: &mut App) {
    egui::menu::menu_button(ui, "Layers", |ui| {
        if ui.button("Hide All").clicked() {
            app.cfg.ui.overlays.clear();
            ui.close_menu();
        }
        if ui.button("Manage layers…").clicked() {
            app.win.layers = true;
            ui.close_menu();
        }
        ui.separator();
        egui::ScrollArea::vertical()
            .max_height(580.0)
            .show(ui, |ui| {
                crate::ui::dialogs::source_list(ui, app, true);
            });
    });
}

fn marks(ui: &mut Ui, app: &mut App) {
    egui::menu::menu_button(ui, "Marks", |ui| {
        if ui.button("Add Mark").clicked() {
            let position = app.viewport.center;
            app.open_mark_at(position);
            ui.close_menu();
        }
        disabled(ui, "Add Path");
        disabled(ui, "Add Polygon");
        ui.separator();
        if ui.button("Marks Manager").clicked() {
            app.win.marks = true;
            ui.close_menu();
        }
        if ui.button("Hide All Marks").clicked() {
            app.cfg.ui.show_mark_names = false;
            ui.close_menu();
        }
        ui.separator();
        ui.menu_button("Marks Database", |ui| disabled(ui, "Default"));
        ui.separator();
        ui.checkbox(&mut app.cfg.ui.show_mark_names, "Show Mark Names");
        disabled(ui, "Merge Polygons");
        ui.separator();
        disabled(ui, "Icons Settings");
    });
}

fn settings(ui: &mut Ui, app: &mut App) {
    egui::menu::menu_button(ui, "Settings", |ui| {
        if ui.button("Options…").clicked() {
            app.win.options = true;
            ui.close_menu();
        }
        if ui.button("Map Source Manager…").clicked() {
            app.win.maps = true;
            ui.close_menu();
        }
        ui.menu_button("Layer Settings", |ui| disabled(ui, "OpenSeaMap"));
        ui.separator();
        disabled(ui, "Interface Options");
        ui.menu_button("Language", |ui| {
            ui.label("English (only available language)");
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
            (
                "Issue Tracker",
                "https://github.com/sasgis/sas.planet.src/issues",
            ),
            (
                "SAS.Planet source (Pascal)",
                "https://github.com/sasgis/sas.planet.src",
            ),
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
        if ui.button("Update instructions").clicked() {
            app.notice("Update: pull the git repository and rebuild");
            ui.close_menu();
        }
        if ui.button("About").clicked() {
            app.win.about = true;
            ui.close_menu();
        }
    });
}

fn disabled(ui: &mut Ui, label: &str) {
    if ui
        .add_enabled(false, egui::Button::new(label))
        .on_disabled_hover_text("Not implemented in this port yet")
        .clicked()
    {
        ui.close_menu();
    }
}

pub fn toggle_fullscreen(ctx: &egui::Context) {
    let now = ctx.input(|i| i.viewport().fullscreen).unwrap_or(false);
    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!now));
}

pub fn set_window_borders(ctx: &egui::Context, decorated: bool) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(decorated));
}
