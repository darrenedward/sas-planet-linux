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
use crate::ui::chart_catalogues::chart_rows;
use crate::ui::chart_jobs::{poll_job, rebuild_local_catalogs, start_fetch};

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
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .default_size([900.0, 680.0])
        .max_width(940.0)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            // While a job runs, the page behind is disabled (tabs,
            // buttons, fields unresponsive); the modal below is the
            // only interactive element (progress + Cancel).
            let busy = app.chart_job.is_some();
            ui.add_enabled_ui(!busy, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if app.cfg.library_dir().is_none() {
                        folder_setup(ui, app);
                    } else {
                        downloader(ui, app);
                    }
                });
            });
        });
    if !open {
        app.win.chart_downloader = false;
    }
    job_modal(ctx, app);
}

/// Centred modal progress popup shown while a fetch/download job runs.
/// Blocks interaction with the page behind it; Cancel is the only action.
fn job_modal(ctx: &egui::Context, app: &mut App) {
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
    egui::Area::new(egui::Id::new("chart-job-modal"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_min_width(340.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(label).strong());
                });
                if !text.is_empty() {
                    ui.label(&text);
                }
                if let Some(fraction) = fraction {
                    ui.add(egui::ProgressBar::new(fraction).show_percentage());
                }
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                });
            });
        });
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
    if ui
        .add(
            crate::ui::icons::IconButtonProxy::new(
                crate::ui::icons::Icon::Folder,
                "Use this folder",
                false,
                0.0,
            )
            .raised(),
        )
        .clicked()
    {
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

/// A framed section box with a fieldset-style legend: the title sits
/// on the box's top border at the left (border masked behind the text),
/// content padded inside, aligned left.
fn section_box(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(6.0);
    // Span the full window width (minus the frame's own margins) with
    // even side margins, instead of shrinking to the widest content.
    let avail_w = ui.available_width();
    let inner = egui::Frame::group(ui.style())
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_min_width((avail_w - 30.0).max(0.0));
            body(ui);
        });
    let rect = inner.response.rect;
    let dark = ui.visuals().dark_mode;
    let color = if dark {
        crate::ui::ACCENT_BRIGHT
    } else {
        crate::ui::ACCENT_DARK
    };
    let font = egui::FontId::proportional(13.0);
    let label = title.to_uppercase();
    let tw = ui.painter().layout_no_wrap(label.clone(), font.clone(), color).size().x;
    // Mask the border segment behind the title, then draw the title on it.
    let mask = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 10.0, rect.top() - 8.0),
        egui::vec2(tw + 12.0, 16.0),
    );
    ui.painter().rect_filled(mask, 0.0, ui.visuals().window_fill);
    ui.painter().text(
        egui::pos2(mask.left() + 6.0, mask.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        color,
    );
    ui.add_space(10.0);
}

/// Filter field shown at the top of each catalogue-list box, so it is
/// clear which list it filters.
fn filter_row(ui: &mut egui::Ui, app: &mut App) {
    ui.horizontal(|ui| {
        ui.label("Filter");
        ui.add(
            egui::TextEdit::singleline(&mut app.forms.catalog_filter)
                .desired_width(300.0)
                .hint_text("chart number or name…"),
        );
        if !app.forms.catalog_filter.is_empty() && ui.button("Clear").clicked() {
            app.forms.catalog_filter.clear();
        }
    });
    ui.add_space(6.0);
}

/// Chart directory picker row: label, path, and Browse… on one line.
/// Changing it returns to the folder-setup step (nothing is deleted).
fn chart_directory_row(ui: &mut egui::Ui, app: &mut App, library: &std::path::Path) {
    let mut change_clicked = false;
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 25.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.label(RichText::new("Chart Directory:").strong());
            ui.label(RichText::new(library.display().to_string()).monospace());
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
                change_clicked = true;
            }
        },
    );
    if change_clicked {
        app.forms.charts_dir_input = library.to_string_lossy().to_string();
        app.cfg.general.library_dir = None;
        let _ = app.cfg.save();
        app.catalog_cache_key = None;
    }
}

fn downloader(ui: &mut egui::Ui, app: &mut App) {
    let Some(library) = app.cfg.library_dir() else {
        return;
    };
    let bsb_root = library.join("BSB_ROOT");

    // Tabs at the very top: Charts = installed sets + updates;
    // Download = browse and fetch new chart sets from online sources.
    ui.horizontal(|ui| {
        for (idx, title) in [(0, "Charts"), (1, "Chart List")] {
            let selected = app.forms.chart_downloader_tab == idx;
            let color = if selected {
                crate::ui::ACCENT_BRIGHT
            } else {
                egui::Color32::from_rgb(165, 160, 152)
            };
            let resp = ui.add(
                egui::Label::new(RichText::new(title).strong().size(16.0).color(color))
                    .sense(egui::Sense::click()),
            );
            if resp.clicked() {
                app.forms.chart_downloader_tab = idx;
            }
            if selected {
                let r = resp.rect;
                ui.painter().rect_filled(
                    egui::Rect::from_min_max(
                        egui::pos2(r.left(), r.bottom() + 3.0),
                        egui::pos2(r.right(), r.bottom() + 6.0),
                    ),
                    1.0,
                    crate::ui::ACCENT,
                );
            }
            ui.add_space(14.0);
        }
    });
    ui.separator();

    job_progress(ui, app);

    let views: Vec<(String, String, Catalog)> = app.catalog_views.clone();
    if app.forms.chart_downloader_tab == 0 {
        charts_tab(ui, app, &bsb_root, &views);
    } else {
        chart_directory_row(ui, app, &library);
        download_tab(ui, app, &bsb_root, &views);
    }
}

fn charts_tab(ui: &mut egui::Ui, app: &mut App, bsb_root: &PathBuf, views: &[(String, String, Catalog)]) {
    section_box(ui, "Updates", |ui| {
        if let Some(library) = app.cfg.library_dir() {
            chart_directory_row(ui, app, &library);
            ui.add_space(6.0);
        }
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

fn download_tab(ui: &mut egui::Ui, app: &mut App, bsb_root: &PathBuf, views: &[(String, String, Catalog)]) {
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
        ui.label(
            RichText::new("Predefined by the OpenCPN chartdownloader list (RNC/KAP sets). Fetch a source to see its downloadable charts — fetched catalogues are saved into BSB_ROOT and appear in the Charts tab.")
                .weak(),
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
    });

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
        });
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
