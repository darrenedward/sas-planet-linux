use crate::app::{App, SelectionTab};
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
        .default_width(600.0)
        .default_height(450.0)
        .resizable(true)
        .show(ctx, |ui| {
            tabs(ui, app);
            ui.separator();
            match app.selection_tab {
                SelectionTab::Download => {
                    selection_section(ui, app);
                    ui.separator();
                    download_section(ui, app);
                }
                SelectionTab::Export => {
                    selection_section(ui, app);
                    ui.separator();
                    export_section(ui, app);
                }
                _ => {
                    ui.label("This Selection Manager operation is not implemented in the Linux port yet.");
                }
            }
        });
    if !open {
        app.win.selection_manager = false;
    }
}

fn tabs(ui: &mut egui::Ui, app: &mut App) {
    ui.horizontal(|ui| {
        for (tab, label, enabled) in [
            (SelectionTab::Download, "Download", true),
            (SelectionTab::Stitch, "Stitch", false),
            (SelectionTab::Generate, "Generate", false),
            (SelectionTab::Delete, "Delete", false),
            (SelectionTab::Export, "Export", true),
            (SelectionTab::Copy, "Copy", false),
        ] {
            if enabled {
                ui.selectable_value(&mut app.selection_tab, tab, label);
            } else {
                ui.add_enabled(false, egui::Button::new(label));
            }
        }
    });
}

fn five(v: f64, _: std::ops::RangeInclusive<usize>) -> String {
    format!("{v:.5}")
}

fn selection_section(ui: &mut egui::Ui, app: &mut App) {
    let source_choices: Vec<(usize, String)> = app
        .sources
        .iter()
        .enumerate()
        .map(|(i, source)| {
            let hotkey = source
                .hotkey
                .and_then(crate::sources::shortcut_label)
                .map(|key| format!("\t{key}"))
                .unwrap_or_default();
            (i, format!("{}{}", source.name, hotkey))
        })
        .collect();
    if app.selection_source >= app.sources.len() {
        app.selection_source = app.base;
    }
    ui.horizontal(|ui| {
        ui.label("Map/Overlay layer:");
        let selected = source_choices
            .iter()
            .find(|(i, _)| *i == app.selection_source)
            .map(|(_, name)| name.as_str())
            .unwrap_or("None");
        let mut changed = None;
        egui::ComboBox::from_id_salt("selection-source")
            .selected_text(selected)
            .width(330.0)
            .show_ui(ui, |ui| {
                for (i, name) in &source_choices {
                    if ui.selectable_label(app.selection_source == *i, name).clicked() {
                        changed = Some(*i);
                    }
                }
            });
        if let Some(index) = changed {
            app.selection_source = index;
            let max_zoom = app.sources[index].max_zoom;
            app.forms.zooms.retain(|zoom| *zoom <= max_zoom);
            if app.forms.zooms.is_empty() {
                app.forms.zooms.push(max_zoom);
            }
        }
    });
    let max_zoom = app.sources[app.selection_source].max_zoom;
    ui.label(RichText::new("Selection").strong());
    ui.horizontal(|ui| {
        if ui.button("Visible Area\tCtrl+Shift+Z").clicked() {
            app.select_visible();
        }
        if ui.button("By Coordinates...").clicked() {
            app.win.by_coordinates = true;
        }
        if ui.add_enabled(app.last_selection.is_some(), egui::Button::new("Last Selection")).clicked() {
            let sel = app.last_selection.clone().unwrap_or_default();
            app.set_selection(sel);
        }
        if ui.add_enabled(app.selection.is_some(), egui::Button::new("Clear")).clicked() {
            app.selection = None;
        }
    });
    let Some(sel) = app.selection.clone() else {
        ui.label(
            "No selection. Choose Rectangular Selection or Polygonal Selection from Operations, \
             or use the buttons above.",
        );
        zooms_section(ui, app, max_zoom);
        return;
    };
    let c = sel.bounds().center();
    ui.label(RichText::new(format!("{} · {} vertices · center {:.5}, {:.5}", sel.label(), sel.vertex_count(), c.lon, c.lat)).small().weak());
    match sel {
        Selection::Rect(mut b) => {
            egui::Grid::new("selection-bounds").num_columns(4).spacing([6.0, 4.0]).show(ui, |ui| {
                ui.label("W");
                ui.add(egui::DragValue::new(&mut b.west).speed(0.002).range(-180.0..=180.0).custom_formatter(five));
                ui.label("S");
                ui.add(egui::DragValue::new(&mut b.south).speed(0.002).range(-85.0..=85.0).custom_formatter(five));
                ui.end_row();
                ui.label("E");
                ui.add(egui::DragValue::new(&mut b.east).speed(0.002).range(-180.0..=180.0).custom_formatter(five));
                ui.label("N");
                ui.add(egui::DragValue::new(&mut b.north).speed(0.002).range(-85.0..=85.0).custom_formatter(five));
                ui.end_row();
            });
            app.selection = Some(Selection::Rect(b));
        }
        Selection::Polygon(points) => {
            ui.label(RichText::new(format!("Polygon, {} points", points.len())).small());
            if let Some(b) = crate::map::selection::Bounds::around(&points) {
                ui.label(RichText::new(b.describe()).small().weak());
            }
        }
    }
    ui.separator();
    zooms_section(ui, app, max_zoom);
    let source = &app.sources[app.selection_source];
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
    let Some(sel) = app.selection.clone() else { return };
    let source = app.sources[app.selection_source].clone();
    let file = default_file_name(&app.forms.export_title, &source, &app.forms.zooms);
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

/// SAS.Planet `frZoomsSelect`: per-level checklist with tile counts,
/// All / None / Invert, applied to both download and export.
fn zooms_section(ui: &mut egui::Ui, app: &mut App, max_zoom: u8) {
    let sel = app.selection.clone();
    let tiles_at = |z: u8| sel.as_ref().map(|s| s.tile_count_at(z)).unwrap_or(0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Zoom levels").strong());
        if ui.button("All").clicked() {
            app.forms.zooms = (1..=max_zoom).collect();
        }
        if ui.button("None").clicked() {
            app.forms.zooms.clear();
        }
        if ui.button("Invert").clicked() {
            app.forms.zooms = (1..=max_zoom).filter(|z| !app.forms.zooms.contains(z)).collect();
        }
    });
    egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
        ui.columns(3, |cols| {
            for z in 1..=max_zoom {
                let checked = app.forms.zooms.contains(&z);
                let mut on = checked;
                if cols[(z as usize - 1) % 3].checkbox(&mut on, format!("Z{z} · {}", tiles_at(z))).changed() {
                    if on {
                        app.forms.zooms.push(z);
                        app.forms.zooms.sort_unstable();
                        app.forms.zooms.dedup();
                    } else {
                        app.forms.zooms.retain(|x| *x != z);
                    }
                }
            }
        });
    });
    let total = sel.as_ref().map(|s| s.tile_count(&app.forms.zooms)).unwrap_or(0);
    ui.label(RichText::new(format!("· {total} tiles across {} level(s)", app.forms.zooms.len())).strong());
    if app.forms.zooms.is_empty() {
        ui.colored_label(egui::Color32::from_rgb(180, 40, 40), "Select at least one zoom level");
    }
}
