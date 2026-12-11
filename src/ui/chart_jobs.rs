//! Background jobs for the chart downloader window: catalogue fetch,
//! chart-zip download, and local catalogue (re)scanning.

use crate::app::{App, ChartJobState};
use crate::catalog::{self, Catalog, CatalogChart};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub fn poll_job(app: &mut App) {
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
pub fn rebuild_local_catalogs(app: &mut App) {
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

pub fn start_fetch(app: &mut App, name: &str, url: &str) {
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

pub fn start_download(app: &mut App, chart: CatalogChart, bsb_root: PathBuf) {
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
