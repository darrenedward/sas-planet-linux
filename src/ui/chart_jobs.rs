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
        let catalogs = std::mem::take(&mut guard.catalogs);
        let sources_updated = guard.sources_updated;
        let kap_pack = guard.kap_pack.take();
        let label = guard.label.clone();
        let text = guard.text.clone();
        (error, fetched, catalogs, sources_updated, kap_pack, label, text)
    };
    let (error, fetched, catalogs, sources_updated, kap_pack, label, text) = finished;
    app.chart_job = None;
    if !catalogs.is_empty() {
        for (key, cat) in catalogs {
            let name = if cat.title.is_empty() { key.clone() } else { cat.title.clone() };
            app.catalog_views.retain(|(k, _, _)| k != &key);
            app.catalog_views.push((key, name, cat));
        }
        app.forms.catalog_rescan = true;
        app.notice(if error.is_some() {
            format!("{label}: {text}")
        } else {
            format!("{label} loaded")
        });
    } else if let Some(error) = error {
        app.notice(format!("{label} failed: {error}"));
    } else if sources_updated {
        crate::catalog_sources::refresh_chart_sources();
        app.notice("Sources list updated from GitHub");
    } else if let Some((path, source_id)) = kap_pack {
        match app.packs.add(&source_id, &path) {
            Ok(()) => {
                let label = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("pack")
                    .to_string();
                app.pack_infos.push(crate::app::PackInfo { label: label.clone(), zoom: None });
                app.not_in_packs.clear();
                if !app
                    .cfg
                    .packs
                    .iter()
                    .any(|p| p.source == source_id && p.path == path)
                {
                    app.cfg.packs.push(crate::config::PackConfig {
                        path: path.clone(),
                        source: source_id.clone(),
                    });
                    let _ = app.cfg.save();
                }
                app.notice(format!(
                    "{label}: {text} — restart the app to see it in Maps > Local Maps"
                ));
            }
            Err(e) => app.notice(format!("{label} failed: {e:#}")),
        }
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

/// Download a list of charts sequentially (single Download/Update
/// buttons and per-catalogue "Update all" both go through here).
pub fn start_download_many(
    app: &mut App,
    label: String,
    items: Vec<(CatalogChart, PathBuf)>,
) {
    let job = Arc::new(Mutex::new(ChartJobState::new(&label)));
    app.chart_job = Some(job.clone());
    let cancel = job.lock().unwrap().cancel.clone();
    std::thread::spawn(move || {
        let total = items.len().max(1);
        let mut failures: Vec<String> = Vec::new();
        for (i, (chart, dest)) in items.iter().enumerate() {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                failures.push("cancelled".to_string());
                break;
            }
            let progress_job = job.clone();
            let base = i as f32 / total as f32;
            let progress = move |bytes: u64, total_bytes: Option<u64>| {
                let mut guard = progress_job.lock().unwrap();
                guard.text = format!(
                    "{} ({}/{total}): {:.1} MB saved",
                    chart.number,
                    i + 1,
                    bytes as f64 / 1e6
                );
                let inner = total_bytes
                    .filter(|t| *t > 0)
                    .map(|t| bytes as f32 / t as f32)
                    .unwrap_or(0.0);
                guard.fraction = Some(base + inner / total as f32);
            };
            match catalog::download_chart(chart, dest, &cancel, &progress) {
                Ok(_) => {}
                Err(e) => failures.push(format!("{}: {e:#}", chart.number)),
            }
        }
        let mut guard = job.lock().unwrap();
        guard.fraction = None;
        if failures.is_empty() {
            guard.text = format!("Done: {} chart sets updated", items.len());
        } else {
            guard.text = format!("Finished with {} failure(s)", failures.len());
            guard.error = Some(failures.join("; "));
        }
        guard.done = true;
    });
}

pub fn start_download(app: &mut App, chart: CatalogChart, dest_root: PathBuf) {
    let label = format!("Downloading {}", chart.number);
    start_download_many(app, label, vec![(chart, dest_root)]);
}

/// Fetch and save every predefined catalogue into `BSB_ROOT`.
/// Returns per-source failures; stops early when cancelled.
fn fetch_all_sources(
    job: &Arc<Mutex<ChartJobState>>,
    cancel: &std::sync::atomic::AtomicBool,
    bsb_root: &PathBuf,
    sources: &[crate::catalog_sources::ChartSourceDef],
) -> Vec<String> {
    let total = sources.len();
    let mut failures = Vec::new();
    for (i, src) in sources.iter().enumerate() {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            failures.push("cancelled".to_string());
            break;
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
    failures
}

/// "Update maps": refetch all catalogues, then download newer editions
/// of every chart that is already installed (state file present).
pub fn start_update_all(app: &mut App, bsb_root: PathBuf) {
    let job = Arc::new(Mutex::new(ChartJobState::new("Updating maps")));
    app.chart_job = Some(job.clone());
    let cancel = job.lock().unwrap().cancel.clone();
    std::thread::spawn(move || {
        // Only check catalogues with charts actually installed
        // (downloads recorded in the source folder's state file).
        // Checking all 17 publishers when only NZ is installed is
        // wasted work and confusing progress.
        let relevant: Vec<crate::catalog_sources::ChartSourceDef> =
            catalog::chart_sources()
                .into_iter()
                .filter(|src| {
                    let dest = bsb_root.join(&src.dest_subdir);
                    !catalog::read_state(&dest.join("chartdldr_pi.dat")).is_empty()
                })
                .collect();
        let had_relevant = !relevant.is_empty();
        let mut failures = if relevant.is_empty() {
            Vec::new()
        } else {
            fetch_all_sources(&job, &cancel, &bsb_root, &relevant)
        };
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            failures.push("cancelled".to_string());
        }
        // Collect installed charts with newer editions from local catalogues.
        let mut items: Vec<(CatalogChart, PathBuf)> = Vec::new();
        for path in catalog::discover_local_catalogs(&bsb_root) {
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            let Ok(cat) = catalog::parse_catalog(&text) else { continue };
            let Some(dest) = path.parent().map(PathBuf::from) else { continue };
            let state = catalog::read_state(&dest.join("chartdldr_pi.dat"));
            for chart in cat.charts {
                let downloaded = state.get(&chart.number.to_lowercase()).copied().unwrap_or(0);
                if downloaded > 0 && catalog::needs_download(&chart, &state) {
                    items.push((chart, dest.clone()));
                }
            }
        }
        let total = items.len().max(1);
        for (i, (chart, dest)) in items.iter().enumerate() {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                failures.push("cancelled".to_string());
                break;
            }
            let progress_job = job.clone();
            let base = i as f32 / total as f32;
            let progress = move |bytes: u64, total_bytes: Option<u64>| {
                let mut guard = progress_job.lock().unwrap();
                guard.text = format!(
                    "Updating {} ({}/{total}): {:.1} MB saved",
                    chart.number,
                    i + 1,
                    bytes as f64 / 1e6
                );
                let inner = total_bytes
                    .filter(|t| *t > 0)
                    .map(|t| bytes as f32 / t as f32)
                    .unwrap_or(0.0);
                guard.fraction = Some(base + inner / total as f32);
            };
            if let Err(e) = catalog::download_chart(chart, dest, &cancel, &progress) {
                failures.push(format!("{}: {e:#}", chart.number));
            }
        }
        let mut guard = job.lock().unwrap();
        guard.fraction = None;
        if failures.is_empty() {
            guard.text = if items.is_empty() {
                if had_relevant {
                    "All installed charts are up to date".to_string()
                } else {
                    "Nothing installed to update yet — download charts from the Download tab".to_string()
                }
            } else {
                format!("Done: {} chart sets updated", items.len())
            };
        } else {
            guard.text = format!("Finished with {} failure(s)", failures.len());
            guard.error = Some(failures.join("; "));
        }
        guard.done = true;
    });
}

/// Fetch the builder-maintained sources list from GitHub and save it to
/// the config dir (separate from user-added catalogue links, which live
/// in the config's `chart_catalogs` list and are never overwritten).
pub fn start_update_sources_list(app: &mut App) {
    let job = Arc::new(Mutex::new(ChartJobState::new("Updating sources list")));
    app.chart_job = Some(job.clone());
    std::thread::spawn(move || {
        {
            let mut guard = job.lock().unwrap();
            guard.text = "Contacting GitHub…".into();
        }
        let result = crate::catalog_sources::fetch_and_save_sources_list();
        let mut guard = job.lock().unwrap();
        match result {
            Ok(list) => {
                guard.text = format!("{} sources available", list.len());
                guard.sources_updated = true;
            }
            Err(e) => guard.error = Some(format!("{e:#}")),
        }
        guard.done = true;
    });
}

/// Fetch several sources' catalogues sequentially, saving each into its
/// destination folder (the "Fetch selected" batch action).
pub fn start_fetch_many(
    app: &mut App,
    items: Vec<(String, String, PathBuf)>,
) {
    let label = format!("Fetching {} catalogues", items.len());
    let job = Arc::new(Mutex::new(ChartJobState::new(&label)));
    app.chart_job = Some(job.clone());
    let cancel = job.lock().unwrap().cancel.clone();
    std::thread::spawn(move || {
        let total = items.len().max(1);
        let mut failures: Vec<String> = Vec::new();
        for (i, (name, url, dest)) in items.iter().enumerate() {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                failures.push("cancelled".to_string());
                break;
            }
            {
                let mut guard = job.lock().unwrap();
                guard.text = format!("Fetching {name} ({}/{total})…", i + 1);
                guard.fraction = Some(i as f32 / total as f32);
            }
            match catalog::fetch_catalog_raw(url)
                .and_then(|(cat, raw)| {
                    catalog::save_catalog_file(dest, url, &raw)?;
                    Ok(cat)
                }) {
                Ok(cat) => {
                    let mut guard = job.lock().unwrap();
                    guard.catalogs.push((url.clone(), cat));
                }
                Err(e) => failures.push(format!("{name}: {e:#}")),
            }
        }
        let mut guard = job.lock().unwrap();
        guard.fraction = None;
        if !failures.is_empty() {
            guard.text = format!("Finished with {} failure(s)", failures.len());
            guard.error = Some(failures.join("; "));
        } else {
            guard.text = "All catalogues fetched".to_string();
        }
        guard.done = true;
    });
}

/// Convert a folder of KAP charts to an MBTiles pack and queue it for
/// registration (handled in `poll_job` on the UI thread).
pub fn start_kap_import(
    app: &mut App,
    folder: PathBuf,
    display_name: String,
    source_id: String,
    out_path: PathBuf,
) {
    let job = Arc::new(Mutex::new(ChartJobState::new(&format!(
        "Converting {display_name}"
    ))));
    app.chart_job = Some(job.clone());
    let cancel = job.lock().unwrap().cancel.clone();
    std::thread::spawn(move || {
        let progress_job = job.clone();
        let progress = move |done: usize, total: usize, name: &str| {
            let mut guard = progress_job.lock().unwrap();
            guard.text = format!("Converting {name} ({done}/{total})…");
            guard.fraction = Some(done as f32 / total.max(1) as f32);
        };
        let result = crate::kap_import::convert_set(
            &folder,
            &out_path,
            &display_name,
            &cancel,
            &progress,
        );
        let mut guard = job.lock().unwrap();
        guard.fraction = None;
        match result {
            Ok((tiles, charts)) => {
                guard.text = format!(
                    "Converted {charts} charts ({tiles} tiles)"
                );
                guard.kap_pack = Some((out_path, source_id));
            }
            Err(e) => guard.error = Some(format!("{e:#}")),
        }
        guard.done = true;
    });
}
