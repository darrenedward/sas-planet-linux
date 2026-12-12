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
use crate::ui::chart_jobs::{poll_job, rebuild_local_catalogs};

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
pub(crate) fn section_box(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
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
pub(crate) fn filter_row(ui: &mut egui::Ui, app: &mut App) {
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
pub(crate) fn chart_directory_row(ui: &mut egui::Ui, app: &mut App, library: &std::path::Path) {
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
        let dark = ui.visuals().dark_mode;
        for (idx, title) in [(0, "Charts"), (1, "Chart List")] {
            let selected = app.forms.chart_downloader_tab == idx;
            let (fill, text_color) = if selected {
                (crate::ui::ACCENT, egui::Color32::WHITE)
            } else if dark {
                (
                    egui::Color32::TRANSPARENT,
                    egui::Color32::from_rgb(165, 160, 152),
                )
            } else {
                (
                    egui::Color32::TRANSPARENT,
                    egui::Color32::from_rgb(120, 115, 105),
                )
            };
            let text = RichText::new(title).strong().size(16.0).color(text_color);
            if ui
                .add(
                    egui::Button::new(text)
                        .fill(fill)
                        .stroke(egui::Stroke::NONE)
                        .min_size(egui::vec2(96.0, 32.0)),
                )
                .clicked()
            {
                app.forms.chart_downloader_tab = idx;
            }
            ui.add_space(8.0);
        }
    });
    ui.separator();

    section_box(ui, "Chart Location", |ui| {
        chart_directory_row(ui, app, &library);
    });

    job_progress(ui, app);

    let views: Vec<(String, String, Catalog)> = app.catalog_views.clone();
    if app.forms.chart_downloader_tab == 0 {
        crate::ui::chart_tabs::charts_tab(ui, app, &bsb_root, &views);
    } else {
        crate::ui::chart_tabs::download_tab(ui, app, &bsb_root, &views);
    }
}

/// Download folder for a fetched catalogue: the source's own subfolder
/// under `BSB_ROOT` (the NZ set uses the root, where it already lives).
pub(crate) fn dest_for_catalog(key: &str, bsb_root: &PathBuf) -> PathBuf {
    match catalog::chart_sources()
        .iter()
        .find(|s| s.location == key)
        .map(|s| s.dest_subdir.clone())
    {
        Some(sub) if !sub.is_empty() => bsb_root.join(sub),
        _ => bsb_root.clone(),
    }
}

pub(crate) fn add_catalogue(app: &mut App) {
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
