use crate::app::App;
use eframe::egui::{self, RichText, Ui};

mod zoom;
pub use zoom::zoom_bar;

/// The visible SAS.Planet-style toolbar groups as one row.
pub fn bar(ui: &mut Ui, app: &mut App) {
    ui.horizontal(|ui| {
        let mut first = true;
        if app.cfg.ui.toolbar_main {
            toolbar_group(ui, &mut first, "TOOLS", |ui| main_toolbar(ui, app));
        }
        if app.cfg.ui.toolbar_sources {
            toolbar_group(ui, &mut first, "MAP", |ui| sources_toolbar(ui, app));
        }
        if app.cfg.ui.toolbar_marks {
            toolbar_group(ui, &mut first, "PLACES", |ui| marks_toolbar(ui, app));
        }
        if app.cfg.ui.toolbar_navigation {
            toolbar_group(ui, &mut first, "NAVIGATION", |ui| {
                navigation_toolbar(ui, app)
            });
        }
        if app.cfg.ui.toolbar_gps {
            toolbar_group(ui, &mut first, "GPS", |ui| gps_toolbar(ui, app));
        }
        if app.cfg.ui.toolbar_sensors {
            toolbar_group(ui, &mut first, "SENSORS", |ui| sensors_toolbar(ui, app));
        }
    });
}

fn toolbar_group(ui: &mut Ui, first: &mut bool, title: &str, contents: impl FnOnce(&mut Ui)) {
    if !*first {
        ui.separator();
    }
    *first = false;
    egui::Frame::group(ui.style())
        .inner_margin(egui::Margin::symmetric(5, 3))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(title).small().weak());
                ui.horizontal(contents);
            });
        });
}

fn main_toolbar(ui: &mut Ui, app: &mut App) {
    if ui
        .add(crate::ui::icons::IconButtonProxy::new(
            crate::ui::icons::Icon::Ruler,
            "Dist",
            app.tool == crate::app::Tool::MeasureDistance,
            0.0,
        ))
        .on_hover_text("Distance calculation (Ctrl+L)")
        .clicked()
    {
        app.set_tool(crate::app::Tool::MeasureDistance);
    }
    if ui
        .add(
            egui::Button::new(RichText::new("Circle"))
                .selected(app.tool == crate::app::Tool::MeasureCircle),
        )
        .on_hover_text("Circle measurement")
        .clicked()
    {
        app.set_tool(crate::app::Tool::MeasureCircle);
    }
    if ui
        .small_button("Go to")
        .on_hover_text("Go to coordinates (Ctrl+G)")
        .clicked()
    {
        app.win.go_to = true;
    }
    if ui
        .small_button("Fit")
        .on_hover_text("Zoom to the charts on disk (Home)")
        .clicked()
    {
        app.fit_to_packs();
    }
    if ui
        .small_button("Full")
        .on_hover_text("Full screen (F11)")
        .clicked()
    {
        crate::ui::menu::toggle_fullscreen(ui.ctx());
    }
}

fn sources_toolbar(ui: &mut Ui, app: &mut App) {
    let selected = app
        .sources
        .get(app.base)
        .map(|source| source.name.clone())
        .unwrap_or_else(|| "No map".into());
    if ui
        .add(crate::ui::icons::IconButtonProxy::new(
            crate::ui::icons::Icon::Map,
            selected,
            false,
            112.0,
        ))
        .on_hover_text("Open the map source manager")
        .clicked()
    {
        app.win.maps = true;
    }
    ui.menu_button("v", |ui| {
        if ui.button("Map source manager…").clicked() {
            app.win.maps = true;
            ui.close_menu();
        }
        ui.separator();
        ui.label(RichText::new("Quick select").weak());
        crate::ui::dialogs::source_list(ui, app, false);
    });
}

fn marks_toolbar(ui: &mut Ui, app: &mut App) {
    if ui
        .add(crate::ui::icons::IconButtonProxy::new(
            crate::ui::icons::Icon::Bookmark,
            "Marks",
            false,
            88.0,
        ))
        .on_hover_text("Open Marks manager")
        .clicked()
    {
        app.win.marks = true;
    }
    places_menu(ui, app);
}

fn navigation_toolbar(ui: &mut Ui, app: &mut App) {
    if ui
        .small_button("Routes")
        .on_hover_text("Open Routes manager")
        .clicked()
    {
        app.win.routes = true;
    }
    if ui
        .small_button("Create Route")
        .on_hover_text(
            "Start from a fresh GPS fix when available, then click the chart to add Waypoints",
        )
        .clicked()
    {
        app.start_route();
    }
    if ui
        .small_button("Tracks")
        .on_hover_text("Open Tracks manager")
        .clicked()
    {
        app.win.tracks = true;
    }
    if ui
        .small_button("POIs")
        .on_hover_text("Search nearby OpenStreetMap places")
        .clicked()
    {
        app.win.poi_search = true;
    }
    if app.recording_track.is_some() {
        if ui.small_button("Stop recording").clicked() {
            app.stop_track_recording();
        }
    } else if ui
        .small_button("Record Track")
        .on_hover_text("Start recording from a fresh GPS fix")
        .clicked()
    {
        app.win.gps = true;
    }
}

fn gps_toolbar(ui: &mut Ui, app: &mut App) {
    let live = app.gps_live();
    if ui
        .add(crate::ui::icons::IconButtonProxy::new(
            crate::ui::icons::Icon::Gps,
            if live { "Disconnect" } else { "Connect" },
            live,
            0.0,
        ))
        .on_hover_text("Connect or disconnect GPS")
        .clicked()
    {
        if live {
            app.gps_disconnect();
        } else {
            app.gps_connect(None, None);
        }
    }
    if ui
        .add(crate::ui::icons::IconButtonProxy::new(
            crate::ui::icons::Icon::Track,
            format!(
                "GPS trail {}",
                if app.cfg.ui.show_gps_track {
                    "on"
                } else {
                    "off"
                }
            ),
            app.cfg.ui.show_gps_track,
            0.0,
        ))
        .on_hover_text("Show or hide the temporary GPS trail")
        .clicked()
    {
        app.cfg.ui.show_gps_track = !app.cfg.ui.show_gps_track;
    }
    if ui
        .add(crate::ui::icons::IconButtonProxy::new(
            crate::ui::icons::Icon::Follow,
            format!(
                "Follow {}",
                if app.cfg.ui.follow_gps { "on" } else { "off" }
            ),
            app.cfg.ui.follow_gps,
            0.0,
        ))
        .on_hover_text("Follow the GPS position")
        .clicked()
    {
        app.cfg.ui.follow_gps = !app.cfg.ui.follow_gps;
    }
    if ui
        .add(crate::ui::icons::IconButtonProxy::new(
            crate::ui::icons::Icon::Compass,
            "Compass",
            app.cfg.ui.show_compass,
            0.0,
        ))
        .on_hover_text("Show or hide the on-screen GPS course compass")
        .clicked()
    {
        app.cfg.ui.show_compass = !app.cfg.ui.show_compass;
    }
    gps_menu(ui, app, live);
}

fn places_menu(ui: &mut Ui, app: &mut App) {
    ui.menu_button("v", |ui| {
        if ui.button("Add mark at map center").clicked() {
            let position = app.viewport.center;
            app.open_mark_at(position);
            ui.close_menu();
        }
        if ui.button("Manage Marks…").clicked() {
            app.win.marks = true;
            ui.close_menu();
        }
        if !app.cfg.marks.is_empty() {
            ui.separator();
            for mark in app.cfg.marks.clone() {
                ui.menu_button(&mark.name, |ui| {
                    if ui.button("Go").clicked() {
                        app.go_to(mark.lon, mark.lat, None);
                        ui.close_menu();
                    }
                    if ui.button("Navigate").clicked() {
                        app.navigate_to(crate::geo::LonLat::new(mark.lon, mark.lat));
                        ui.close_menu();
                    }
                });
            }
        }
    });
}

fn gps_menu(ui: &mut Ui, app: &mut App, live: bool) {
    ui.menu_button("v", |ui| {
        if ui.button("GPS status…").clicked() {
            app.win.gps = true;
            ui.close_menu();
        }
        if ui.button("GPS Options…").clicked() {
            app.refresh_ports();
            app.win.gps_options = true;
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Add mark at GPS position").clicked()
            && live
            && app.gps_fix().is_some_and(|fix| fix.valid)
        {
            if let Some(position) = app
                .gps_fix()
                .filter(|fix| fix.valid)
                .map(|fix| fix.position())
            {
                app.open_mark_at(position);
            }
            ui.close_menu();
        }
        if ui.button("Clear GPS track").clicked() {
            app.gps_clear_track();
            ui.close_menu();
        }
    });
}

fn sensors_toolbar(ui: &mut Ui, app: &mut App) {
    let gps_label = if app.gps_live() {
        "GPS live"
    } else {
        "GPS offline"
    };
    if ui
        .add(crate::ui::icons::IconButtonProxy::new(
            crate::ui::icons::Icon::Gps,
            gps_label,
            false,
            0.0,
        ))
        .on_hover_text("Open GPS status")
        .clicked()
    {
        app.win.gps = true;
    }
    if ui
        .add(crate::ui::icons::IconButtonProxy::new(
            crate::ui::icons::Icon::Sensor,
            "Depth —",
            false,
            0.0,
        ))
        .on_hover_text("Depth sensor is not connected")
        .clicked()
    {
        app.notice("No depth sensor is connected");
    }
    if ui
        .add(crate::ui::icons::IconButtonProxy::new(
            crate::ui::icons::Icon::Sensor,
            "Heading —",
            false,
            0.0,
        ))
        .on_hover_text("Heading sensor is not connected")
        .clicked()
    {
        app.notice("No heading sensor is connected");
    }
}
