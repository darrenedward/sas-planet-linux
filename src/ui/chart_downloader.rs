//! "Download Official Charts (KAP)" window.
//!
//! The downloader stays locked until the user selects a charts library
//! folder. Downloads then land in `<library>/BSB_ROOT/` in the same
//! layout/state format OpenCPN's chart-downloader plugin uses, so one
//! downloaded set serves both apps.

use crate::app::{App, ChartJobState};
use crate::catalog::{self, Catalog, CatalogChart};
use eframe::egui::{self, RichText};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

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
        .default_width(660.0)
        .show(ctx, |ui| {
            if app.cfg.library_dir().is_none() {
                folder_setup(ui, app);
            } else {
                downloader(ui, app);
            }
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

fn downloader(ui: &mut egui::Ui, app: &mut App) {
    let Some(library) = app.cfg.library_dir() else {
        return;
    };
    let bsb_root = library.join("BSB_ROOT");
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("Charts folder: {}", library.display())).strong());
        if ui.button("Change…").clicked() {
            app.forms.charts_dir_input = library.to_string_lossy().to_string();
            app.cfg.general.library_dir = None;
            let _ = app.cfg.save();
            app.catalog_cache_key = None;
        }
    });
    ui.label(
        RichText::new(format!(
            "Downloads go to {} (shared with OpenCPN).",
            bsb_root.display()
        ))
        .small()
        .weak(),
    );
    job_progress(ui, app);
    ui.separator();
    ui.label(RichText::new("Catalogues in BSB_ROOT").strong());
    let views: Vec<(String, String, Catalog)> = app.catalog_views.clone();
    let local: Vec<_> = views.iter().filter(|(key, _, _)| !key.starts_with("http")).collect();
    if local.is_empty() {
        ui.label("No catalogue files found in BSB_ROOT yet. Add an online catalogue below, or download charts with OpenCPN first — its catalogue files will appear here.");
    }
    for (_, name, cat) in &local {
        chart_rows(ui, app, name, cat, &bsb_root);
    }
    ui.separator();
    ui.label(RichText::new("Chart sources").strong());
    ui.label(
        RichText::new("Predefined by the OpenCPN chartdownloader list (RNC/KAP sets). Fetch a source to see its downloadable charts.")
            .small()
            .weak(),
    );
    let mut fetch_source: Option<(String, String)> = None;
    for src in catalog::chart_sources() {
        let fetched = views.iter().any(|(key, _, _)| key == &src.location);
        ui.horizontal(|ui| {
            ui.label(format!("{} ({})", src.name, src.kind));
            if fetched {
                ui.label(RichText::new("fetched below").small().weak());
            } else if ui
                .add_enabled(app.chart_job.is_none(), egui::Button::new("Fetch"))
                .clicked()
            {
                fetch_source = Some((src.name.clone(), src.location.clone()));
            }
        });
    }
    if let Some((name, url)) = fetch_source {
        start_fetch(app, &name, &url);
    }
    ui.label(RichText::new("Unavailable for now:").small().weak());
    for (name, _, reason) in catalog::DISABLED_CHART_SOURCES {
        ui.label(RichText::new(format!("{name} — {reason}")).small().weak());
    }
    ui.separator();
    ui.label(RichText::new("Online catalogues").strong());
    let mut remove_idx: Option<usize> = None;
    let mut fetch_entry: Option<(String, String)> = None;
    for (i, entry) in app.cfg.chart_catalogs.iter().enumerate() {
        let job_busy = app.chart_job.is_some();
        ui.horizontal(|ui| {
            ui.label(format!("{} — {}", entry.name, entry.url));
            if ui.add_enabled(!job_busy, egui::Button::new("Fetch")).clicked() {
                fetch_entry = Some((entry.name.clone(), entry.url.clone()));
            }
            if ui.button("Remove").clicked() {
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
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut app.forms.catalog_name_input).desired_width(140.0).hint_text("Name (e.g. NOAA USA)"));
        ui.add(egui::TextEdit::singleline(&mut app.forms.catalog_url_input).desired_width(300.0).hint_text("Catalogue URL"));
        if ui.button("Add catalogue").clicked() {
            add_catalogue(app);
        }
    });
    let remote: Vec<_> = views.iter().filter(|(key, _, _)| key.starts_with("http")).collect();
    if !remote.is_empty() {
        ui.separator();
        ui.label(RichText::new("Fetched catalogues").strong());
        for (key, name, cat) in &remote {
            let dest_root = dest_for_catalog(key, &bsb_root);
            chart_rows(ui, app, name, cat, &dest_root);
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

fn chart_rows(
    ui: &mut egui::Ui,
    app: &mut App,
    name: &str,
    cat: &Catalog,
    dest_root: &PathBuf,
) {
    let state = catalog::read_state(&dest_root.join("chartdldr_pi.dat"));
    ui.label(RichText::new(name).strong());
    if cat.charts.len() > 1 {
        ui.label(RichText::new(format!("{} downloadable chart sets", cat.charts.len())).small().weak());
    }
    for chart in &cat.charts {
        let needs = catalog::needs_download(chart, &state);
        let downloaded_epoch = state.get(&chart.number.to_lowercase()).copied().unwrap_or(0);
        let status = if downloaded_epoch == 0 {
            "Not downloaded".to_string()
        } else if needs {
            format!("Update available ({})", chart.zip_datetime_iso)
        } else {
            format!("Up to date ({})", chart.zip_datetime_iso)
        };
        let label = if downloaded_epoch == 0 { "Download" } else { "Update" };
        ui.horizontal(|ui| {
            ui.add_enabled(
                needs && app.chart_job.is_none(),
                egui::Button::new(label),
            )
            .clicked()
            .then(|| start_download(app, chart.clone(), dest_root.clone()));
            ui.label(format!(
                "{} — {} · {}",
                chart.number,
                if chart.title.is_empty() { chart.format.as_str() } else { &chart.title },
                status
            ));
        });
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

fn poll_job(app: &mut App) {
    let Some(job) = app.chart_job.clone() else {
        return;
    };
    let finished = {
        let mut guard = job.lock().unwrap();
        if !guard.done {
            return;
        }
        let error = guard.error.take();
        let fetched = guard.catalog.take();
        let label = guard.label.clone();
        (error, fetched, label)
    };
    let (error, fetched, label) = finished;
    app.chart_job = None;
    if let Some(error) = error {
        app.notice(format!("{label} failed: {error}"));
    } else if let Some((key, cat)) = fetched {
        let name = if cat.title.is_empty() { key.clone() } else { cat.title.clone() };
        app.catalog_views.retain(|(k, _, _)| k != &key);
        app.catalog_views.push((key, name, cat));
        app.notice(format!("{label} loaded"));
    } else {
        app.notice(format!("{label} finished"));
        app.forms.catalog_rescan = true;
    }
}

/// (Re)parse catalogue files found in BSB_ROOT when the folder changes.
fn rebuild_local_catalogs(app: &mut App) {
    let Some(bsb_root) = app.cfg.bsb_root() else {
        return;
    };
    if app.catalog_cache_key.as_deref() == Some(bsb_root.as_path()) && !app.forms.catalog_rescan {
        return;
    }
    app.forms.catalog_rescan = false;
    app.catalog_cache_key = Some(bsb_root.clone());
    let mut views: Vec<(String, String, Catalog)> = app
        .catalog_views
        .drain(..)
        .filter(|(key, _, _)| key.starts_with("http"))
        .collect();
    for path in catalog::discover_local_catalogs(&bsb_root) {
        match std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|text| catalog::parse_catalog(&text).map_err(|e| e.to_string()))
        {
            Ok(cat) => {
                let name = if cat.title.is_empty() {
                    path.file_name().and_then(|n| n.to_str()).unwrap_or("Catalogue").to_string()
                } else {
                    cat.title.clone()
                };
                views.push((path.to_string_lossy().to_string(), name, cat));
            }
            Err(e) => log::warn!("could not parse {}: {e}", path.display()),
        }
    }
    app.catalog_views = views;
}

fn start_fetch(app: &mut App, name: &str, url: &str) {
    let job = Arc::new(Mutex::new(ChartJobState::new(&format!("Fetching {name}"))));
    app.chart_job = Some(job.clone());
    let url = url.to_string();
    std::thread::spawn(move || {
        {
            let mut guard = job.lock().unwrap();
            guard.text = "Contacting catalogue…".into();
        }
        let result = catalog::fetch_catalog(&url);
        let mut guard = job.lock().unwrap();
        match result {
            Ok(cat) => {
                guard.text = "Catalogue loaded".into();
                guard.catalog = Some((url, cat));
            }
            Err(e) => guard.error = Some(format!("{e:#}")),
        }
        guard.done = true;
    });
}

fn start_download(app: &mut App, chart: CatalogChart, bsb_root: PathBuf) {
    let job = Arc::new(Mutex::new(ChartJobState::new(&format!(
        "Downloading {}",
        chart.number
    ))));
    app.chart_job = Some(job.clone());
    let cancel = job.lock().unwrap().cancel.clone();
    std::thread::spawn(move || {
        let progress_job = job.clone();
        let progress = move |bytes: u64, total: Option<u64>| {
            let mut guard = progress_job.lock().unwrap();
            guard.text = match total {
                Some(t) if t > 0 => format!("{:.1} MB saved", bytes as f64 / 1e6),
                _ => format!("{:.1} MB saved", bytes as f64 / 1e6),
            };
            guard.fraction = total.filter(|t| *t > 0).map(|t| bytes as f32 / t as f32);
        };
        let result = catalog::download_chart(&chart, &bsb_root, &cancel, &progress);
        let mut guard = job.lock().unwrap();
        match result {
            Ok(outcome) => {
                guard.text = format!(
                    "Done: {} files extracted, {} skipped",
                    outcome.extracted, outcome.skipped
                );
            }
            Err(e) => guard.error = Some(format!("{e:#}")),
        }
        guard.fraction = None;
        guard.done = true;
    });
}
