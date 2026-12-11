//! "Download Official Charts (KAP)" window.
//!
//! The downloader stays locked until the user selects a charts library
//! folder. Downloads then land in `<library>/BSB_ROOT/` in the same
//! layout/state format OpenCPN's chart-downloader plugin uses, so one
//! downloaded set serves both apps.

use crate::app::App;
use crate::catalog::{self, Catalog};
use eframe::egui::{self, RichText};
use std::path::PathBuf;
use crate::ui::chart_jobs::{poll_job, rebuild_local_catalogs, start_fetch, start_download};

pub fn chart_downloader_window(ctx: &egui::Context, app: &mut App) {
    if !app.win.chart_downloader {
        return;
    }
    poll_job(app);
    rebuild_local_catalogs(app);
    let mut open = true;
    egui::Window::new("Download Official Charts (KAP)")
        .id(egui::Id::new("chart-downloader"))
        .open(&mut open)
        .default_size([760.0, 620.0])
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            egui::ScrollArea::vertical().show(ui, |ui| {
                if app.cfg.library_dir().is_none() {
                    folder_setup(ui, app);
                } else {
                    downloader(ui, app);
                }
            });
        });
    if !open {
        app.win.chart_downloader = false;
    }
}

/// Step 1: pick the charts library folder. Nothing is downloaded (and the
/// catalogue list stays disabled) until a folder has been selected here.
fn folder_setup(ui: &mut egui::Ui, app: &mut App) {
    ui.label(
        "First choose your charts folder. Official KAP chart downloads will \
         be stored in a BSB_ROOT subfolder inside it — the same layout \
         OpenCPN's chart downloader uses, so one download serves both apps. \
         The folder is only created once you confirm.",
    );
    if app.forms.charts_dir_input.is_empty() {
        app.forms.charts_dir_input = crate::config::expand_tilde(&app.cfg.general.export_dir)
            .to_string_lossy()
            .to_string();
    }
    ui.horizontal(|ui| {
        ui.label("Charts folder");
        ui.add(
            egui::TextEdit::singleline(&mut app.forms.charts_dir_input)
                .desired_width(420.0)
                .hint_text("~/Charts"),
        );
    });
    ui.label(
        RichText::new("Tip: do not choose a folder inside ~/.cache — cache folders may be cleaned automatically.")
            .small()
            .weak(),
    );
    if ui.button("Use this folder").clicked() {
        let input = app.forms.charts_dir_input.trim().to_string();
        if input.is_empty() {
            app.notice("Type a charts folder first (for example ~/Charts)");
            return;
        }
        let dir = crate::config::expand_tilde(&input);
        match std::fs::create_dir_all(dir.join("BSB_ROOT")) {
            Ok(()) => {
                app.cfg.general.library_dir = Some(input);
                if let Err(e) = app.cfg.save() {
                    app.notice(format!("Could not save settings: {e:#}"));
                }
                app.catalog_cache_key = None;
                app.notice(format!(
                    "Charts folder set to {}; downloads are now enabled",
                    dir.display()
                ));
            }
            Err(e) => app.notice(format!("Could not create {}: {e}", dir.display())),
        }
    }
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(10.0);
    ui.label(RichText::new(title).strong().size(16.0));
    ui.separator();
}

fn downloader(ui: &mut egui::Ui, app: &mut App) {
    let Some(library) = app.cfg.library_dir() else {
        return;
    };
    let bsb_root = library.join("BSB_ROOT");
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.horizontal(|ui| {
            let mut clicked = false;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Change…").clicked() {
                    clicked = true;
                }
            });
            ui.label(RichText::new("Charts folder").strong());
            if clicked {
                app.forms.charts_dir_input = library.to_string_lossy().to_string();
                app.cfg.general.library_dir = None;
                let _ = app.cfg.save();
                app.catalog_cache_key = None;
            }
        });
        ui.label(library.display().to_string());
        ui.label(
            RichText::new(format!(
                "Downloads go to {} (shared with OpenCPN).",
                bsb_root.display()
            ))
            .small()
            .weak(),
        );
    });
    job_progress(ui, app);

    section(ui, "Catalogues in BSB_ROOT");
    let views: Vec<(String, String, Catalog)> = app.catalog_views.clone();
    let local: Vec<_> = views.iter().filter(|(key, _, _)| !key.starts_with("http")).collect();
    if local.is_empty() {
        ui.label("No catalogue files found in BSB_ROOT yet. Add an online catalogue below, or download charts with OpenCPN first — its catalogue files will appear here.");
    }
    for (_, name, cat) in &local {
        chart_rows(ui, app, name, cat, &bsb_root);
        ui.add_space(4.0);
    }

    section(ui, "Chart sources");
    ui.label(
        RichText::new("Predefined by the OpenCPN chartdownloader list (RNC/KAP sets). Fetch a source to see its downloadable charts.")
            .weak(),
    );
    let mut fetch_source: Option<(String, String)> = None;
    for src in catalog::chart_sources() {
        let fetched = views.iter().any(|(key, _, _)| key == &src.location);
        ui.horizontal(|ui| {
            let mut clicked = false;
            if !fetched {
                let job_busy = app.chart_job.is_some();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add_enabled(!job_busy, egui::Button::new("Fetch")).clicked() {
                        clicked = true;
                    }
                });
            }
            ui.label(format!("{} ({})", src.name, src.kind));
            if fetched {
                ui.label(RichText::new("fetched below").small().weak());
            }
            if clicked {
                fetch_source = Some((src.name.clone(), src.location.clone()));
            }
        });
    }
    if let Some((name, url)) = fetch_source {
        start_fetch(app, &name, &url);
    }
    ui.add_space(4.0);
    ui.label(RichText::new("Unavailable for now:").weak());
    for (name, _, reason) in catalog::DISABLED_CHART_SOURCES {
        ui.label(RichText::new(format!("• {name} — {reason}")).small().weak());
    }

    section(ui, "Online catalogues");
    let mut remove_idx: Option<usize> = None;
    let mut fetch_entry: Option<(String, String)> = None;
    for (i, entry) in app.cfg.chart_catalogs.iter().enumerate() {
        let job_busy = app.chart_job.is_some();
        ui.horizontal(|ui| {
            let mut fetch_clicked = false;
            let mut remove_clicked = false;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Remove").clicked() {
                    remove_clicked = true;
                }
                if ui.add_enabled(!job_busy, egui::Button::new("Fetch")).clicked() {
                    fetch_clicked = true;
                }
            });
            ui.vertical(|ui| {
                ui.label(RichText::new(&entry.name).strong());
                ui.label(RichText::new(&entry.url).small().weak());
            });
            if fetch_clicked {
                fetch_entry = Some((entry.name.clone(), entry.url.clone()));
            }
            if remove_clicked {
                remove_idx = Some(i);
            }
        });
    }
    if let Some((name, url)) = fetch_entry {
        start_fetch(app, &name, &url);
    }
    if let Some(i) = remove_idx {
        app.cfg.chart_catalogs.remove(i);
        let _ = app.cfg.save();
    }
    ui.add_space(6.0);
    ui.label(RichText::new("Add your own catalogue").strong());
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.forms.catalog_name_input)
                .desired_width(180.0)
                .hint_text("Name (e.g. NOAA USA)"),
        );
        ui.add(
            egui::TextEdit::singleline(&mut app.forms.catalog_url_input)
                .desired_width(320.0)
                .hint_text("Catalogue URL"),
        );
        if ui.button("Add catalogue").clicked() {
            add_catalogue(app);
        }
    });

    // Fetched catalogues that duplicate a local BSB_ROOT catalogue (same
    // title) are shown once, in the local section above.
    let local_titles: std::collections::HashSet<&str> =
        local.iter().map(|(_, name, _)| name.as_str()).collect();
    let remote: Vec<_> = views
        .iter()
        .filter(|(key, name, _)| key.starts_with("http") && !local_titles.contains(name.as_str()))
        .collect();
    if !remote.is_empty() {
        section(ui, "Fetched catalogues");
        for (key, name, cat) in &remote {
            let dest_root = dest_for_catalog(key, &bsb_root);
            chart_rows(ui, app, name, cat, &dest_root);
            ui.add_space(4.0);
        }
    }
}

fn chart_rows(
    ui: &mut egui::Ui,
    app: &mut App,
    name: &str,
    cat: &Catalog,
    dest_root: &PathBuf,
) {
    let state = catalog::read_state(&dest_root.join("chartdldr_pi.dat"));
    ui.label(RichText::new(name).strong().size(15.0));
    if cat.charts.len() > 1 {
        ui.label(
            RichText::new(format!("{} downloadable chart sets", cat.charts.len()))
                .small()
                .weak(),
        );
    }
    for chart in &cat.charts {
        let needs = catalog::needs_download(chart, &state);
        let downloaded_epoch = state.get(&chart.number.to_lowercase()).copied().unwrap_or(0);
        let (status_text, status_color) = if downloaded_epoch == 0 {
            ("Not downloaded".to_string(), egui::Color32::from_rgb(90, 130, 170))
        } else if needs {
            (format!("Update available · {}", chart.zip_datetime_iso), egui::Color32::from_rgb(200, 130, 30))
        } else {
            (format!("Up to date · {}", chart.zip_datetime_iso), egui::Color32::from_rgb(70, 160, 80))
        };
        let title = if chart.title.is_empty() {
            chart.number.clone()
        } else {
            chart.title.clone()
        };
        let job_busy = app.chart_job.is_some();
        let mut clicked = false;
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if needs {
                        let label = if downloaded_epoch == 0 { "Download" } else { "Update" };
                        if ui.add_enabled(!job_busy, egui::Button::new(label)).clicked() {
                            clicked = true;
                        }
                    } else {
                        ui.label(RichText::new("Up to date").color(status_color));
                    }
                });
                ui.vertical(|ui| {
                    ui.label(RichText::new(title).strong());
                    ui.label(RichText::new(status_text).small().color(status_color));
                });
            });
        });
        if clicked {
            start_download(app, chart.clone(), dest_root.clone());
        }
    }
}

/// Download folder for a fetched catalogue: the source's own subfolder
/// under `BSB_ROOT` (the NZ set uses the root, where it already lives).
fn dest_for_catalog(key: &str, bsb_root: &PathBuf) -> PathBuf {
    match catalog::chart_sources()
        .iter()
        .find(|s| s.location == key)
        .map(|s| s.dest_subdir.clone())
    {
        Some(sub) if !sub.is_empty() => bsb_root.join(sub),
        _ => bsb_root.clone(),
    }
}

fn add_catalogue(app: &mut App) {
    let name = app.forms.catalog_name_input.trim().to_string();
    let url = app.forms.catalog_url_input.trim().to_string();
    if name.is_empty() || !(url.starts_with("https://") || url.starts_with("http://")) {
        app.notice("Give the catalogue a name and a valid http(s) URL");
        return;
    }
    app.cfg
        .chart_catalogs
        .push(crate::config::CatalogConfig { name, url });
    if let Err(e) = app.cfg.save() {
        app.notice(format!("Could not save settings: {e:#}"));
    }
    app.forms.catalog_name_input.clear();
    app.forms.catalog_url_input.clear();
}

fn job_progress(ui: &mut egui::Ui, app: &mut App) {
    let Some(job) = app.chart_job.clone() else {
        return;
    };
    let (label, text, fraction, cancel) = {
        let guard = job.lock().unwrap();
        (
            guard.label.clone(),
            guard.text.clone(),
            guard.fraction,
            guard.cancel.clone(),
        )
    };
    ui.horizontal(|ui| {
        ui.spinner();
        ui.label(format!("{label}: {text}"));
        if ui.button("Cancel").clicked() {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    });
    if let Some(fraction) = fraction {
        ui.add(egui::ProgressBar::new(fraction).show_percentage());
    }
}
