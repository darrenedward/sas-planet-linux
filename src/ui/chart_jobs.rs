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
        // The fetch saved the catalogue into BSB_ROOT; rescan so the
        // Charts tab shows the fresh local copy too.
        app.forms.catalog_rescan = true;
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

pub fn start_fetch(app: &mut App, name: &str, url: &str, dest_root: PathBuf) {
    let job = Arc::new(Mutex::new(ChartJobState::new(&format!("Fetching {name}"))));
    app.chart_job = Some(job.clone());
    let url = url.to_string();
    std::thread::spawn(move || {
        {
            let mut guard = job.lock().unwrap();
            guard.text = "Contacting catalogue…".into();
        }
        let result = catalog::fetch_catalog_raw(&url).and_then(|(cat, raw)| {
            catalog::save_catalog_file(&dest_root, &url, &raw)?;
            Ok(cat)
        });
        let mut guard = job.lock().unwrap();
        match result {
            Ok(cat) => {
                guard.text = "Catalogue loaded and saved".into();
                guard.catalog = Some((url, cat));
            }
            Err(e) => guard.error = Some(format!("{e:#}")),
        }
        guard.done = true;
    });
}

/// Refetch every predefined chart source, saving each catalogue into
/// `BSB_ROOT` so the Charts tab statuses reflect the latest editions.
pub fn start_check_all(app: &mut App, bsb_root: PathBuf) {
    let job = Arc::new(Mutex::new(ChartJobState::new("Checking for updates")));
    app.chart_job = Some(job.clone());
    let cancel = job.lock().unwrap().cancel.clone();
    std::thread::spawn(move || {
        let sources = catalog::chart_sources();
        let total = sources.len();
        let mut failures: Vec<String> = Vec::new();
        for (i, src) in sources.iter().enumerate() {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                let mut guard = job.lock().unwrap();
                guard.error = Some("update check cancelled".to_string());
                guard.done = true;
                return;
            }
            {
                let mut guard = job.lock().unwrap();
                guard.text = format!("Checking {} ({}/{total})…", src.name, i + 1);
                guard.fraction = Some(i as f32 / total.max(1) as f32);
            }
            let dest = bsb_root.join(&src.dest_subdir);
            match catalog::fetch_catalog_raw(&src.location)
                .and_then(|(_cat, raw)| catalog::save_catalog_file(&dest, &src.location, &raw))
            {
                Ok(_) => {}
                Err(e) => failures.push(format!("{}: {e:#}", src.name)),
            }
        }
        let mut guard = job.lock().unwrap();
        guard.fraction = None;
        if failures.is_empty() {
            guard.text = format!("All {total} catalogues up to date");
        } else {
            guard.text = format!(
                "Checked {total} catalogues, {} failed",
                failures.len()
            );
            guard.error = Some(failures.join("; "));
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
