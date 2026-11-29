use crate::app::App;
use crate::map::selection::Selection;
use crate::storage::export::{default_file_name, format_bytes};
use eframe::egui::{self, RichText};

/// Operations ▸ Selection Manager: pick an area, choose zooms, download it
/// into the cache, then export it as an MBTiles chart for OpenCPN.
pub fn window(ctx: &egui::Context, app: &mut App) {
    if !app.win.selection_manager {
        return;
    }
    let mut open = true;
    egui::Window::new("Selection Manager")
        .id(egui::Id::new("selection-manager"))
        .open(&mut open)
        .default_width(440.0)
        .resizable(true)
        .show(ctx, |ui| {
            selection_section(ui, app);
            ui.separator();
            download_section(ui, app);
            ui.separator();
            export_section(ui, app);
        });
    if !open {
        app.win.selection_manager = false;
    }
}

fn five(v: f64, _: std::ops::RangeInclusive<usize>) -> String {
    format!("{v:.5}")
}

fn selection_section(ui: &mut egui::Ui, app: &mut App) {
    ui.label(RichText::new("Selection").strong());
    ui.horizontal(|ui| {
        if ui.button("Visible Area\tCtrl+Shift+Z").clicked() {
            app.select_visible();
        }
        if ui.button("By Coordinates...").clicked() {
            app.win.by_coordinates = true;
        }
        if ui.add_enabled(app.last_selection.is_some(), egui::Button::new("Last Selection")).clicked() {
            let sel = app.last_selection.unwrap_or_default();
            app.set_selection(sel);
        }
        if ui.add_enabled(app.selection.is_some(), egui::Button::new("Clear")).clicked() {
            app.selection = None;
        }
    });
    let Some(sel) = app.selection else {
        ui.label("No selection. Drag on the map with the Rect tool, or use the buttons above.");
        return;
    };
    let mut s = sel;
    egui::Grid::new("selection-bounds").num_columns(4).spacing([6.0, 4.0]).show(ui, |ui| {
        ui.label("W");
        ui.add(egui::DragValue::new(&mut s.west).speed(0.002).range(-180.0..=180.0).custom_formatter(five));
        ui.label("S");
        ui.add(egui::DragValue::new(&mut s.south).speed(0.002).range(-85.0..=85.0).custom_formatter(five));
        ui.end_row();
        ui.label("E");
        ui.add(egui::DragValue::new(&mut s.east).speed(0.002).range(-180.0..=180.0).custom_formatter(five));
        ui.label("N");
        ui.add(egui::DragValue::new(&mut s.north).speed(0.002).range(-85.0..=85.0).custom_formatter(five));
        ui.end_row();
    });
    app.selection = Some(Selection::new(s.west, s.south, s.east, s.north));

    let max_zoom = app.sources[app.base].max_zoom;
    ui.horizontal(|ui| {
        ui.label("Zoom");
        ui.add(egui::DragValue::new(&mut app.forms.z_min).range(1..=max_zoom).suffix(""));
        ui.label("to");
        ui.add(egui::DragValue::new(&mut app.forms.z_max).range(1..=max_zoom).suffix(""));
        if app.forms.z_min > app.forms.z_max {
            app.forms.z_min = app.forms.z_max;
        }
        let count = app.selection.map(|s| s.tile_count(app.forms.z_min, app.forms.z_max)).unwrap_or(0);
        ui.label(RichText::new(format!("· {count} tiles")).strong());
    });
    let source = &app.sources[app.base];
    ui.label(RichText::new(format!("Map: {} (max zoom {})", source.name, max_zoom)).small().weak());
}

fn download_section(ui: &mut egui::Ui, app: &mut App) {
    ui.label(RichText::new("Download to cache").strong());
    let job = app.job.as_ref().map(|j| {
        (j.done, j.total, j.failed, j.bytes, j.progress(), j.tiles_per_second(), j.finished(), j.cancel, j.in_flight())
    });
    if let Some((done, total, failed, bytes, progress, tps, finished, cancel, in_flight)) = job {
        ui.add(egui::ProgressBar::new(progress).show_percentage());
        ui.label(format!("{done} / {total} tiles · {failed} failed · {} · {tps:.0} tiles/s", format_bytes(bytes)));
        ui.horizontal(|ui| {
            if finished {
                if ui.button("Dismiss").clicked() {
                    app.job = None;
                }
                ui.label(if cancel { "Download cancelled." } else { "Download finished." });
            } else {
                if ui.button("Cancel").clicked() {
                    app.cancel_job();
                }
                ui.label(RichText::new(format!("{in_flight} in flight")).small().weak());
            }
        });
    } else if ui.add_enabled(app.selection.is_some(), egui::Button::new("Download selection")).clicked() {
        app.start_download();
    }
    ui.label(RichText::new(format!("Source mode: {} · cache {}", app.download_mode().label(), app.cache_dir.display())).small().weak());
}

fn export_section(ui: &mut egui::Ui, app: &mut App) {
    ui.label(RichText::new("Export to MBTiles (for OpenCPN)").strong());
    ui.horizontal(|ui| {
        ui.label("Title");
        ui.text_edit_singleline(&mut app.forms.export_title);
    });
    ui.horizontal(|ui| {
        ui.label("Folder");
        ui.text_edit_singleline(&mut app.forms.export_dir);
    });
    let Some(sel) = app.selection else { return };
    let source = app.sources[app.base].clone();
    let file = default_file_name(&app.forms.export_title, &source, app.forms.z_min, app.forms.z_max);
    ui.label(RichText::new(format!("→ {}/{}", app.forms.export_dir.trim_end_matches('/'), file)).small());
    let _ = sel;
    let ex = app.export.as_ref().map(|e| {
        (e.progress.written.load(std::sync::atomic::Ordering::SeqCst), e.progress.bytes.load(std::sync::atomic::Ordering::SeqCst))
    });
    if let Some((written, bytes)) = ex {
        ui.add(egui::ProgressBar::new(0.0).show_percentage().text(format!("{written} tiles · {}", format_bytes(bytes))));
        if ui.button("Cancel export").clicked() {
            app.cancel_export();
        }
    } else if ui.button("Export selection").clicked() {
        app.start_export();
    }
    match &app.export_result {
        Some(Ok(path)) => {
            ui.colored_label(egui::Color32::from_rgb(20, 120, 40), format!("Saved {}", path.display()));
        }
        Some(Err(e)) => {
            ui.colored_label(egui::Color32::from_rgb(180, 40, 40), e);
        }
        None => {}
    }
}
