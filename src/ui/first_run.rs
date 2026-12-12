//! First-run wizard: shown on first startup until the user chooses a
//! starting map and acknowledges the map-data disclaimer. No provider
//! tiles are painted while this is pending (see `App::first_run_pending`).

use crate::app::App;
use eframe::egui::{self, RichText};

const DISCLAIMER: &str = "Map and chart data belongs to its respective publishers. This app only displays data obtained from the sources you choose; it does not warrant the accuracy, completeness, or fitness of any map or chart, and they must not be relied on for navigation. Use of each source is subject to that provider's terms. By continuing you accept that you use this software and any map data at your own risk, and the authors and distributors accept no responsibility or liability for it.";

pub fn first_run_window(ctx: &egui::Context, app: &mut App) {
    if !app.win.first_run_wizard {
        return;
    }
    let mut open = true;
    egui::Window::new("Welcome to SAS Planet Linux")
        .id(egui::Id::new("first-run-wizard"))
        .open(&mut open)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(560.0)
        .max_width(620.0)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label(
                RichText::new("Choose your starting map")
                    .strong()
                    .size(18.0)
                    .color(crate::ui::ACCENT_DARK),
            );
            ui.label("Nothing is shown from any provider until you choose — and you can change the map any time later in the Maps menu.");
            let has_packs = !app.cfg.packs.is_empty();
            ui.radio_value(&mut app.forms.first_run_choice, 0, "Free global satellite basemap (ESRI World Imagery)");
            ui.radio_value(&mut app.forms.first_run_choice, 1, "Free global street basemap (Bing Maps)");
            ui.add_enabled_ui(has_packs, |ui| {
                ui.radio_value(&mut app.forms.first_run_choice, 2, "My offline chart packs (Local)");
            });
            if !has_packs {
                ui.label(RichText::new("No offline packs imported yet — import one any time with Operations > Open Offline Map.").small().weak());
            }
            ui.radio_value(&mut app.forms.first_run_choice, 3, "Download official hydrographic charts for my country (KAP)");
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(RichText::new(DISCLAIMER).small());
            });
            ui.checkbox(
                &mut app.forms.first_run_ack,
                "I understand and accept the above",
            );
            if ui
                .add(
                    crate::ui::icons::IconButtonProxy::new(
                        crate::ui::icons::Icon::Check,
                        "Continue",
                        false,
                        0.0,
                    )
                    .enabled(app.forms.first_run_ack).raised(),
                )
                .clicked()
            {
                finish(app);
            }
        });
    // Closing the window without choosing just reopens it next frame:
    // a starting map choice is required before any tiles are shown.
    if !open {
        app.win.first_run_wizard = true;
    }
}

fn set_base_by_id(app: &mut App, id: &str) {
    if let Some(idx) = app.sources.iter().position(|s| s.id == id) {
        app.set_base(idx);
    }
}

fn finish(app: &mut App) {
    let open_downloader = app.forms.first_run_choice == 3;
    match app.forms.first_run_choice {
        0 => set_base_by_id(app, "esri_imagery"),
        1 => set_base_by_id(app, "bing_road"),
        2 => {
            if let Some(pack) = app.cfg.packs.first() {
                set_base_by_id(app, &pack.source.clone());
            }
        }
        _ => set_base_by_id(app, "esri_imagery"),
    }
    app.cfg.general.first_run_done = true;
    app.first_run_pending = false;
    app.win.first_run_wizard = false;
    if let Err(e) = app.cfg.save() {
        app.notice(format!("Could not save settings: {e:#}"));
    }
    if open_downloader {
        if app.forms.charts_dir_input.is_empty() {
            app.forms.charts_dir_input =
                crate::config::expand_tilde(&app.cfg.general.export_dir)
                    .to_string_lossy()
                    .to_string();
        }
        app.win.chart_downloader = true;
    }
}
