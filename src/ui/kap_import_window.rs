//! "Import KAP Charts" window: convert a folder of BSB/KAP raster
//! charts (e.g. the OpenCPN downloader's `BSB_ROOT`) into an offline
//! MBTiles pack registered as a Local Maps source.

use crate::app::App;
use eframe::egui::{self, RichText};

pub fn kap_import_window(ctx: &egui::Context, app: &mut App) {
    if !app.win.kap_import {
        return;
    }
    if app.forms.kap_folder_input.is_empty() {
        if let Some(bsb_root) = app.cfg.bsb_root() {
            app.forms.kap_folder_input = bsb_root.to_string_lossy().to_string();
        }
    }
    let mut open = true;
    egui::Window::new("Import KAP Charts")
        .id(egui::Id::new("kap-import"))
        .open(&mut open)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(560.0)
        .max_width(620.0)
        .collapsible(false)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label("Convert official raster charts (KAP/BSB files, e.g. downloaded with the Chart List) into an offline tile pack. The pack appears in Maps > Local Maps after restarting the app. Your original KAP files are only read, never modified.");
            egui::Grid::new("kap-import-grid")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Folder:").strong());
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut app.forms.kap_folder_input)
                                .desired_width(320.0)
                                .hint_text("Folder containing .KAP charts"),
                        );
                        if ui
                            .add(
                                crate::ui::icons::IconButtonProxy::new(
                                    crate::ui::icons::Icon::Folder,
                                    "Browse…",
                                    false,
                                    0.0,
                                )
                                .raised(),
                            )
                            .clicked()
                        {
                            if let Some(bsb_root) = app.cfg.bsb_root() {
                                app.forms.kap_folder_input =
                                    bsb_root.to_string_lossy().to_string();
                            }
                        }
                    });
                    ui.label(RichText::new("Name:").strong());
                    ui.add(
                        egui::TextEdit::singleline(&mut app.forms.kap_name_input)
                            .desired_width(320.0)
                            .hint_text("e.g. New Zealand Hydrographic Charts"),
                    );
                });
            ui.label(
                RichText::new("Requires python3 with GDAL (osgeo) for BSB decoding — on Debian/Ubuntu: sudo apt install python3-gdal.")
                    .small()
                    .weak(),
            );
            let ready = !app.forms.kap_folder_input.trim().is_empty()
                && !app.forms.kap_name_input.trim().is_empty()
                && app.chart_job.is_none();
            if ui
                .add(
                    crate::ui::icons::IconButtonProxy::new(
                        crate::ui::icons::Icon::Download,
                        "Convert charts",
                        false,
                        0.0,
                    )
                    .raised()
                    .enabled(ready),
                )
                .clicked()
            {
                start_convert(app);
            }
        });
    if !open {
        app.win.kap_import = false;
    }
}

fn start_convert(app: &mut App) {
    let Some(library) = app.cfg.library_dir() else {
        app.notice("Choose a chart directory first (Download Official Charts)");
        return;
    };
    let folder = crate::config::expand_tilde(&app.forms.kap_folder_input);
    let name = app.forms.kap_name_input.trim().to_string();
    if name.is_empty() {
        app.notice("Give the chart set a name first");
        return;
    }
    let slug = crate::kap_import::slugify(&name);
    let out_path = library.join("mbtiles").join(format!("{slug}.mbtiles"));
    crate::ui::chart_jobs::start_kap_import(app, folder, name, slug, out_path);
}
