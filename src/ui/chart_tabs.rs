//! Charts and Chart List tab bodies for the downloader window.

use crate::app::App;
use crate::catalog::{self, Catalog};
use crate::ui::chart_catalogues::chart_rows;
use crate::ui::chart_downloader::{
    add_catalogue, dest_for_catalog, filter_row, section_box,
};
use crate::ui::chart_jobs::start_fetch;
use eframe::egui::{self, RichText};
use std::path::PathBuf;

pub fn charts_tab(ui: &mut egui::Ui, app: &mut App, bsb_root: &PathBuf, views: &[(String, String, Catalog)]) {
    section_box(ui, "Updates", |ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), 25.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
            if ui
                .add(
                    crate::ui::icons::IconButtonProxy::new(
                        crate::ui::icons::Icon::Refresh,
                        "Update maps",
                        false,
                        0.0,
                    )
                    .enabled(app.chart_job.is_none()).raised(),
                )
                .on_hover_text("Check publisher catalogues for newer chart editions")
                .clicked()
            {
                let bsb_root = bsb_root.clone();
                crate::ui::chart_jobs::start_update_all(app, bsb_root);
            }
            ui.label(
                RichText::new("Checks publishers' latest catalogues and downloads updates for installed charts.")
                    .small()
                    .weak(),
            );
        });
        ui.add_space(6.0);
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), 25.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                if ui
                    .add(
                        crate::ui::icons::IconButtonProxy::new(
                            crate::ui::icons::Icon::Folder,
                            "Import KAP charts…",
                            false,
                            0.0,
                        )
                        .raised()
                        .enabled(app.chart_job.is_none()),
                    )
                    .clicked()
                {
                    app.win.kap_import = true;
                }
                ui.label(
                    RichText::new("Convert .KAP files in your chart folder to a Local Maps source.")
                        .small()
                        .weak(),
                );
            },
        );
    });

    section_box(ui, "Installed Catalogues in BSB_ROOT", |ui| {
        filter_row(ui, app);
        let local: Vec<_> = views.iter().filter(|(key, _, _)| !key.starts_with("http")).collect();
        if local.is_empty() {
            ui.label("No chart catalogues found in BSB_ROOT yet. Switch to the Download tab to fetch charts from a publisher.");
        }
        let filter = app.forms.catalog_filter.clone();
        for (key, name, cat) in &local {
            let dest = PathBuf::from(key)
                .parent()
                .map(PathBuf::from)
                .unwrap_or_else(|| bsb_root.clone());
            chart_rows(ui, app, name, cat, &dest, &filter, true);
        }
    });
}

pub fn download_tab(ui: &mut egui::Ui, app: &mut App, bsb_root: &PathBuf, views: &[(String, String, Catalog)]) {
    section_box(ui, "Chart Sources", |ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), 25.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                if ui
                    .add(
                        crate::ui::icons::IconButtonProxy::new(
                            crate::ui::icons::Icon::Refresh,
                            "Update sources list",
                            false,
                            0.0,
                        )
                        .raised()
                        .enabled(app.chart_job.is_none()),
                    )
                    .on_hover_text("Fetch the latest publisher addresses from GitHub (no app rebuild needed)")
                    .clicked()
                {
                    crate::ui::chart_jobs::start_update_sources_list(app);
                }
                ui.label(
                    RichText::new("Downloads below go to your Chart Directory (shared with OpenCPN).")
                        .small()
                        .weak(),
                );
            },
        );
        ui.add_space(4.0);
        let mut fetch_source: Option<(String, String, PathBuf)> = None;
        let avail_w = ui.available_width();
        for src in catalog::chart_sources() {
            let fetched = views.iter().any(|(key, _, _)| key == &src.location);
            let job_busy = app.chart_job.is_some();
            let dest = bsb_root.join(&src.dest_subdir);
            let base = src.location.rsplit('/').next().unwrap_or("");
            let saved = dest.join(base).exists();
            let mut clicked = false;
            egui::Frame::group(ui.style())
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_min_width((avail_w - 30.0).max(0.0));
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), 25.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            let key = format!("source|{}", src.location);
                            let mut selected = app.catalog_selection.contains(&key);
                            if crate::ui::chart_catalogues::tick_box(ui, &mut selected).clicked() {
                                if selected {
                                    app.catalog_selection.insert(key);
                                } else {
                                    app.catalog_selection.remove(&key);
                                }
                            }
                            ui.label(format!("{} ({})", src.name, src.kind));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if fetched {
                                    ui.label(RichText::new("fetched below").small().weak());
                                } else {
                                    let (label, icon) = if saved {
                                        ("Update", crate::ui::icons::Icon::Refresh)
                                    } else {
                                        ("Fetch", crate::ui::icons::Icon::Download)
                                    };
                                    if ui
                                        .add(
                                            crate::ui::icons::IconButtonProxy::new(icon, label, false, 0.0)
                                                .enabled(!job_busy)
                                                .raised(),
                                        )
                                        .clicked()
                                    {
                                        clicked = true;
                                    }
                                }
                            });
                        },
                    );
                });
            ui.add_space(2.0);
            if clicked {
                fetch_source = Some((src.name.clone(), src.location.clone(), dest.clone()));
            }
        }
        if let Some((name, url, dest)) = fetch_source {
            start_fetch(app, &name, &url, dest);
        }
        ui.separator();
        let selected_sources: Vec<(String, String, PathBuf)> = catalog::chart_sources()
            .into_iter()
            .filter(|s| app.catalog_selection.contains(&format!("source|{}", s.location)))
            .map(|s| (s.name.clone(), s.location.clone(), bsb_root.join(&s.dest_subdir)))
            .collect();
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), 25.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                if ui
                    .add(
                        crate::ui::icons::IconButtonProxy::new(
                            crate::ui::icons::Icon::Download,
                            format!("Fetch selected ({})", selected_sources.len()),
                            false,
                            0.0,
                        )
                        .raised()
                        .enabled(!selected_sources.is_empty() && app.chart_job.is_none()),
                    )
                    .clicked()
                {
                    let items = selected_sources.clone();
                    for s in &items {
                        app.catalog_selection.remove(&format!("source|{}", s.1));
                    }
                    crate::ui::chart_jobs::start_fetch_many(app, items);
                }
                ui.label(
                    RichText::new("Tick sources above, then fetch them together.")
                        .small()
                        .weak(),
                );
            },
        );
    });

    // Hide fetched previews for catalogues already installed (they live
    // in the Charts tab now); keep previews for catalogues with nothing
    // downloaded yet, where the Download buttons are needed.
    let installed_titles: std::collections::HashSet<&str> = views
        .iter()
        .filter(|(key, _, _)| !key.starts_with("http"))
        .filter(|(key, _, cat)| {
            let dest = PathBuf::from(key)
                .parent()
                .map(PathBuf::from)
                .unwrap_or_else(|| bsb_root.clone());
            let state = catalog::read_state(&dest.join("chartdldr_pi.dat"));
            cat.charts
                .iter()
                .any(|c| state.get(&c.number.to_lowercase()).copied().unwrap_or(0) > 0)
        })
        .map(|(_, name, _)| name.as_str())
        .collect();
    let remote: Vec<_> = views
        .iter()
        .filter(|(key, name, _)| {
            key.starts_with("http") && !installed_titles.contains(name.as_str())
        })
        .collect();
    if !remote.is_empty() {
        section_box(ui, "Fetched Catalogues", |ui| {
            filter_row(ui, app);
            let filter = app.forms.catalog_filter.clone();
            for (key, name, cat) in &remote {
                let dest_root = dest_for_catalog(key, bsb_root);
                chart_rows(ui, app, name, cat, &dest_root, &filter, false);
            }
            // Batch download bar: tick charts above, download them here.
            let mut selected_items: Vec<(crate::catalog::CatalogChart, PathBuf)> = Vec::new();
            for (key, _, cat) in &remote {
                let dest = dest_for_catalog(key, bsb_root);
                let state = catalog::read_state(&dest.join("chartdldr_pi.dat"));
                for c in &cat.charts {
                    let downloaded = state.get(&c.number.to_lowercase()).copied().unwrap_or(0);
                    if app
                        .catalog_selection
                        .contains(&crate::ui::chart_catalogues::selection_key(&dest, &c.number))
                        && downloaded == 0
                        && catalog::needs_download(c, &state)
                    {
                        selected_items.push((c.clone(), dest.clone()));
                    }
                }
            }
            ui.separator();
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), 25.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    let job_busy = app.chart_job.is_some();
                    if ui
                        .add(
                            crate::ui::icons::IconButtonProxy::new(
                                crate::ui::icons::Icon::Download,
                                format!("Download selected ({})", selected_items.len()),
                                false,
                                0.0,
                            )
                            .raised()
                            .enabled(!job_busy && !selected_items.is_empty()),
                        )
                        .clicked()
                    {
                        crate::ui::chart_jobs::start_download_many(
                            app,
                            "Downloading selected charts".to_string(),
                            selected_items.clone(),
                        );
                        app.catalog_selection.clear();
                    }
                    if ui.button("Select all matching").clicked() {
                        for (key, _, cat) in &remote {
                            let dest = dest_for_catalog(key, bsb_root);
                            let state = catalog::read_state(&dest.join("chartdldr_pi.dat"));
                            for c in &cat.charts {
                                let downloaded =
                                    state.get(&c.number.to_lowercase()).copied().unwrap_or(0);
                                if downloaded == 0
                                    && crate::ui::chart_catalogues::chart_matches(c, &filter)
                                {
                                    app.catalog_selection.insert(
                                        crate::ui::chart_catalogues::selection_key(&dest, &c.number),
                                    );
                                }
                            }
                        }
                    }
                    if !app.catalog_selection.is_empty() && ui.button("Clear").clicked() {
                        app.catalog_selection.clear();
                    }
                    ui.label(
                        RichText::new("Tick charts, then download them together.")
                            .small()
                            .weak(),
                    );
                },
            );

    section_box(ui, "Online Catalogues", |ui| {
        let mut remove_idx: Option<usize> = None;
        let mut fetch_entry: Option<(String, String, PathBuf)> = None;
        for (i, entry) in app.cfg.chart_catalogs.iter().enumerate() {
            let job_busy = app.chart_job.is_some();
            let dest = dest_for_catalog(&entry.url, bsb_root);
            egui::Frame::group(ui.style())
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&entry.name).strong());
                        ui.label(RichText::new(&entry.url).small().weak());
                        ui.horizontal(|ui| {
                            if ui.add_enabled(!job_busy, egui::Button::new("Fetch")).clicked() {
                                fetch_entry = Some((entry.name.clone(), entry.url.clone(), dest.clone()));
                            }
                            if ui.button("Remove").clicked() {
                                remove_idx = Some(i);
                            }
                        });
                    });
                });
            ui.add_space(4.0);
        }
        if let Some((name, url, dest)) = fetch_entry {
            start_fetch(app, &name, &url, dest);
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
    });

        });
    }
}

