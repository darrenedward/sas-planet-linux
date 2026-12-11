//! "Download Official Charts (KAP)" window.
//!
//! The downloader stays locked until the user selects a charts library
//! folder. Downloads then land in `<library>/BSB_ROOT/` in the same
//! layout/state format OpenCPN's chart-downloader plugin uses, so one
//! downloaded set serves both apps.

use crate::app::App;
use crate::catalog::{self, Catalog, CatalogChart};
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
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .default_size([720.0, 560.0])
        .max_width(760.0)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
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
    if ui
        .add(crate::ui::icons::IconButtonProxy::new(
            crate::ui::icons::Icon::Folder,
            "Use this folder",
            false,
            0.0,
        ))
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

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(16.0);
    let color = if ui.visuals().dark_mode {
        crate::ui::ACCENT_BRIGHT
    } else {
        crate::ui::ACCENT_DARK
    };
    ui.label(RichText::new(title).strong().size(16.0).color(color));
    ui.separator();
}

fn downloader(ui: &mut egui::Ui, app: &mut App) {
    let Some(library) = app.cfg.library_dir() else {
        return;
    };
    let bsb_root = library.join("BSB_ROOT");

    // Tabs at the very top: Charts = installed sets + updates;
    // Download = browse and fetch new chart sets from online sources.
    // Rendered as text tabs with an accent underline, not buttons.
    ui.horizontal(|ui| {
        for (idx, title) in [(0, "Charts"), (1, "Download")] {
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

    // Chart directory on a single line: label, path, Browse button.
    let mut change_clicked = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Chart Directory:").strong());
        ui.label(RichText::new(library.display().to_string()).monospace());
        if ui
            .add(crate::ui::icons::IconButtonProxy::new(
                crate::ui::icons::Icon::Folder,
                "Browse…",
                false,
                0.0,
            ))
            .clicked()
        {
            change_clicked = true;
        }
    });
    if change_clicked {
        app.forms.charts_dir_input = library.to_string_lossy().to_string();
        app.cfg.general.library_dir = None;
        let _ = app.cfg.save();
        app.catalog_cache_key = None;
    }
    ui.label(
        RichText::new(format!(
            "Downloads go to {} (shared with OpenCPN).",
            bsb_root.display()
        ))
        .small()
        .weak(),
    );
    job_progress(ui, app);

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

    let views: Vec<(String, String, Catalog)> = app.catalog_views.clone();
    if app.forms.chart_downloader_tab == 0 {
        charts_tab(ui, app, &bsb_root, &views);
    } else {
        download_tab(ui, app, &bsb_root, &views);
    }
}

fn charts_tab(ui: &mut egui::Ui, app: &mut App, bsb_root: &PathBuf, views: &[(String, String, Catalog)]) {
    ui.horizontal(|ui| {
        if ui
            .add(
                crate::ui::icons::IconButtonProxy::new(
                    crate::ui::icons::Icon::Refresh,
                    "Update maps",
                    false,
                    0.0,
                )
                .enabled(app.chart_job.is_none()),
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
    section(ui, "Installed catalogues in BSB_ROOT");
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
}

fn download_tab(ui: &mut egui::Ui, app: &mut App, bsb_root: &PathBuf, views: &[(String, String, Catalog)]) {
    section(ui, "Chart sources");
    ui.label(
        RichText::new("Predefined by the OpenCPN chartdownloader list (RNC/KAP sets). Fetch a source to see its downloadable charts — fetched catalogues are saved into BSB_ROOT and appear in the Charts tab.")
            .weak(),
    );
    let mut fetch_source: Option<(String, String, PathBuf)> = None;
    for src in catalog::chart_sources() {
        let fetched = views.iter().any(|(key, _, _)| key == &src.location);
        let job_busy = app.chart_job.is_some();
        egui::Frame::group(ui.style())
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(format!("{} ({})", src.name, src.kind));
                    if fetched {
                        ui.label(RichText::new("fetched below").small().weak());
                    } else if ui.add_enabled(!job_busy, egui::Button::new("Fetch")).clicked() {
                        fetch_source = Some((
                            src.name.clone(),
                            src.location.clone(),
                            bsb_root.join(&src.dest_subdir),
                        ));
                    }
                });
            });
    }
    if let Some((name, url, dest)) = fetch_source {
        start_fetch(app, &name, &url, dest);
    }
    ui.add_space(4.0);
    ui.label(RichText::new("Unavailable for now:").weak());
    for (name, _, reason) in catalog::DISABLED_CHART_SOURCES {
        ui.label(RichText::new(format!("• {name} — {reason}")).small().weak());
    }

    section(ui, "Online catalogues");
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

    let remote: Vec<_> = views.iter().filter(|(key, _, _)| key.starts_with("http")).collect();
    if !remote.is_empty() {
        section(ui, "Fetched catalogues");
        let filter = app.forms.catalog_filter.clone();
        for (key, name, cat) in &remote {
            let dest_root = dest_for_catalog(key, bsb_root);
            chart_rows(ui, app, name, cat, &dest_root, &filter, false);
        }
    }
}

fn chart_matches(chart: &CatalogChart, filter: &str) -> bool {
    let needle = filter.trim().to_lowercase();
    needle.is_empty()
        || chart.number.to_lowercase().contains(&needle)
        || chart.title.to_lowercase().contains(&needle)
}

/// Charts to show for a catalogue: filter matches, and on the Charts
/// (installed) tab only charts that have actually been downloaded
/// (present in the state file) — new downloads live in the Download tab.
fn visible_charts<'a>(
    cat: &'a Catalog,
    state: &catalog::ChartdldrState,
    filter: &str,
    installed_only: bool,
) -> Vec<&'a CatalogChart> {
    cat.charts
        .iter()
        .filter(|c| chart_matches(c, filter))
        .filter(|c| !installed_only || state.get(&c.number.to_lowercase()).copied().unwrap_or(0) > 0)
        .collect()
}

fn chart_rows(
    ui: &mut egui::Ui,
    app: &mut App,
    name: &str,
    cat: &Catalog,
    dest_root: &PathBuf,
    filter: &str,
    installed_only: bool,
) -> usize {
    let state = catalog::read_state(&dest_root.join("chartdldr_pi.dat"));
    let matching = visible_charts(cat, &state, filter, installed_only);
    if matching.is_empty() {
        return 0;
    }
    let shown = matching.len();
    let header_title = if installed_only {
        let downloaded = cat
            .charts
            .iter()
            .filter(|c| state.get(&c.number.to_lowercase()).copied().unwrap_or(0) > 0)
            .count();
        format!("{name} \u{00b7} {downloaded} downloaded")
    } else if cat.charts.len() > 1 {
        format!("{name} \u{00b7} {} chart sets", cat.charts.len())
    } else {
        name.to_string()
    };
    let mut header = egui::CollapsingHeader::new(RichText::new(header_title).strong().size(15.0))
        .id_salt(format!("catalogue-{dest_root:?}-{name}"));
    header = if filter.trim().is_empty() {
        header.default_open(false)
    } else {
        header.open(Some(true))
    };
    let update_items: Vec<(CatalogChart, PathBuf)> = matching
        .iter()
        .filter(|c| {
            state.get(&c.number.to_lowercase()).copied().unwrap_or(0) > 0
                && catalog::needs_download(c, &state)
        })
        .map(|c| ((*c).clone(), dest_root.clone()))
        .collect();
    let mut update_clicked = false;
    header.show(ui, |ui| {
        if installed_only && !update_items.is_empty() {
            if ui
                .add(
                    crate::ui::icons::IconButtonProxy::new(
                        crate::ui::icons::Icon::Refresh,
                        format!("Update all ({} updates)", update_items.len()),
                        false,
                        0.0,
                    )
                    .enabled(app.chart_job.is_none()),
                )
                .clicked()
            {
                update_clicked = true;
            }
            ui.add_space(4.0);
        }
        let shown_total = matching.len();
        for chart in matching.into_iter().take(100) {
            let needs = catalog::needs_download(chart, &state);
            let downloaded_epoch = state.get(&chart.number.to_lowercase()).copied().unwrap_or(0);
            let (status_text, status_color) = if downloaded_epoch == 0 {
                ("Not downloaded".to_string(), egui::Color32::from_rgb(90, 130, 170))
            } else if needs {
                (format!("Update available \u{00b7} {}", chart.zip_datetime_iso), egui::Color32::from_rgb(200, 130, 30))
            } else {
                (format!("Up to date \u{00b7} {}", chart.zip_datetime_iso), egui::Color32::from_rgb(70, 160, 80))
            };
            let title = if chart.title.is_empty() {
                chart.number.clone()
            } else {
                chart.title.clone()
            };
            let job_busy = app.chart_job.is_some();
            let mut clicked = false;
            egui::Frame::group(ui.style())
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.columns(2, |cols| {
                        cols[0].label(RichText::new(title).strong());
                        cols[0].label(RichText::new(status_text).small().color(status_color));
                        if needs {
                            let (label, icon) = if downloaded_epoch == 0 {
                                ("Download", crate::ui::icons::Icon::Download)
                            } else {
                                ("Update", crate::ui::icons::Icon::Refresh)
                            };
                            cols[1].with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .add(
                                        crate::ui::icons::IconButtonProxy::new(icon, label, false, 0.0)
                                            .enabled(!job_busy),
                                    )
                                    .clicked()
                                {
                                    clicked = true;
                                }
                            });
                        }
                    });
                });
            ui.add_space(4.0);
            if clicked {
                start_download(app, chart.clone(), dest_root.clone());
            }
        }
        ui.add_space(4.0);
        if shown_total > 100 {
            ui.label(
                RichText::new(format!(
                    "Showing first 100 of {shown_total} matching charts — use the Filter box to narrow down."
                ))
                .small()
                .weak(),
            );
        }
    });
    if update_clicked {
        crate::ui::chart_jobs::start_download_many(
            app,
            format!("Updating {name}"),
            update_items,
        );
    }
    shown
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_matches_number_and_title_case_insensitively() {
        let chart = CatalogChart {
            number: "H-130".into(),
            title: "Delta del Paraná".into(),
            ..Default::default()
        };
        assert!(chart_matches(&chart, ""));
        assert!(chart_matches(&chart, "h-130"));
        assert!(chart_matches(&chart, "PARANÁ"));
        assert!(!chart_matches(&chart, "wellington"));
    }
}

#[cfg(test)]
mod visible_charts_tests {
    use super::*;

    #[test]
    fn installed_only_hides_not_downloaded_charts() {
        let mut state = catalog::ChartdldrState::new();
        state.insert("base1".into(), 1686913140);
        let cat = Catalog {
            title: "Test".into(),
            date_created: String::new(),
            charts: vec![
                CatalogChart { number: "Base1".into(), title: "Base".into(), ..Default::default() },
                CatalogChart { number: "Update".into(), title: "Update".into(), ..Default::default() },
            ],
        };
        let installed = visible_charts(&cat, &state, "", true);
        assert_eq!(installed.len(), 1);
        assert_eq!(installed[0].number, "Base1");
        let all = visible_charts(&cat, &state, "", false);
        assert_eq!(all.len(), 2);
        let filtered = visible_charts(&cat, &state, "update", true);
        assert!(filtered.is_empty(), "not-downloaded update stays hidden on Charts tab");
    }
}
