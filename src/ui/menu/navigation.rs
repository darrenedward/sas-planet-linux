use super::disabled;
use crate::app::App;
use eframe::egui::{self, Ui};

pub(super) fn navigation(ui: &mut Ui, app: &mut App) {
    egui::menu::menu_button(ui, "Navigation", |ui| {
        if ui.button("Create Route").clicked() {
            app.start_route();
            ui.close_menu();
        }
        if ui.button("Routes Manager").clicked() {
            app.win.routes = true;
            ui.close_menu();
        }
        if let Some(active) = app.active_route {
            if active.complete {
                if ui.button("Clear Route status").clicked() {
                    app.cancel_active_route();
                    ui.close_menu();
                }
            } else if ui.button("Cancel Route").clicked() {
                app.cancel_active_route();
                ui.close_menu();
            }
        }
        if app.recording_track.is_some() {
            if ui.button("Stop Track recording").clicked() {
                app.stop_track_recording();
                ui.close_menu();
            }
        } else if ui.button("Start Track recording…").clicked() {
            app.win.gps = true;
            ui.close_menu();
        }
        if ui.button("Tracks Manager").clicked() {
            app.win.tracks = true;
            ui.close_menu();
        }
        if !app.cfg.routes.is_empty() {
            ui.separator();
            ui.label("Navigate Route");
            let routes: Vec<String> = app
                .cfg
                .routes
                .iter()
                .map(|route| route.name.clone())
                .collect();
            for (index, name) in routes.iter().enumerate() {
                if ui.button(name).clicked() {
                    app.activate_route(index);
                    ui.close_menu();
                }
            }
        }
    });
}

pub(super) fn pois(ui: &mut Ui, app: &mut App) {
    egui::menu::menu_button(ui, "POIs", |ui| {
        if ui.button("Search nearby…").clicked() {
            app.win.poi_search = true;
            ui.close_menu();
        }
    });
}

pub(super) fn gps(ui: &mut Ui, app: &mut App) {
    egui::menu::menu_button(ui, "GPS", |ui| {
        let live = app.gps_live();
        if ui
            .button(if live {
                "Disconnect\tCtrl+Alt+G"
            } else {
                "Connect to GPS Receiver\tCtrl+Alt+G"
            })
            .clicked()
        {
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
        ui.checkbox(&mut app.cfg.ui.show_gps_track, "Show GPS Trail\tCtrl+Alt+T");
        ui.checkbox(&mut app.cfg.ui.follow_gps, "Follow GPS Position");
        ui.checkbox(&mut app.cfg.ui.centered_gps, "Centered GPS Position");
        ui.separator();
        if ui
            .add_enabled(
                app.gps_live() && app.gps_fix().is_some_and(|fix| fix.valid),
                egui::Button::new("Add Mark\tCtrl+Alt+S"),
            )
            .clicked()
        {
            if let Some(p) = app
                .gps_fix()
                .filter(|fix| fix.valid)
                .map(|fix| fix.position())
            {
                app.open_mark_at(p);
            }
            ui.close_menu();
        }
        if ui
            .add_enabled(
                app.gps_live() && app.gps_fix().is_some_and(|fix| fix.valid),
                egui::Button::new("Drop Anchor at GPS Position"),
            )
            .clicked()
        {
            app.drop_anchor_at_gps();
            ui.close_menu();
        }
        if app.navigation.anchor.is_some() && ui.button("Anchor Watch...").clicked() {
            app.win.anchor_watch = true;
            ui.close_menu();
        }
        disabled(ui, "Add Track to Database");
        if ui.button("Clear GPS trail").clicked() {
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
