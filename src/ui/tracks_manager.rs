use crate::app::App;
use eframe::egui::{self, RichText};

pub fn show(ctx: &egui::Context, app: &mut App) {
    if !app.win.tracks {
        return;
    }
    let tracks = app.cfg.tracks.clone();
    let mut open = true;
    egui::Window::new("Tracks")
        .id(egui::Id::new("tracks-manager"))
        .open(&mut open)
        .default_width(590.0)
        .resizable(true)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Tracks");
                ui.label(RichText::new("Recorded movement history").weak());
            });
            if let Some(index) = app.recording_track {
                if let Some(track) = tracks.get(index) {
                    ui.colored_label(
                        egui::Color32::from_rgb(190, 40, 40),
                        format!("Recording: {}", track.name),
                    );
                    if app.recording_trimmed {
                        ui.label("Keeping the most recent 10,000 points");
                    }
                }
                if ui.button("Stop recording").clicked() {
                    app.stop_track_recording();
                }
            } else {
                ui.horizontal(|ui| {
                    ui.label("New Track");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.forms.track_name)
                            .desired_width(180.0)
                            .hint_text("Track name"),
                    );
                    if ui.button("Start recording").clicked() {
                        app.start_track_recording();
                    }
                });
            }
            ui.horizontal(|ui| {
                if ui.button("Export all as GPX…").clicked() {
                    app.forms.gpx_export_route_index = None;
                    app.forms.gpx_export_layer_index = None;
                    app.forms.gpx_export_navobj = false;
                    app.win.export_gpx = true;
                }
            });
            ui.separator();
            if tracks.is_empty() {
                ui.label("No saved Tracks yet. Start recording from a fresh GPS fix.");
            }
            egui::ScrollArea::vertical()
                .max_height(430.0)
                .show(ui, |ui| {
                    for (index, track) in tracks.iter().enumerate() {
                        let stats = crate::app::tracks::track_stats(track);
                        ui.group(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                let mut name = track.name.clone();
                                if ui
                                    .add(egui::TextEdit::singleline(&mut name).desired_width(180.0))
                                    .changed()
                                {
                                    if let Some(saved) = app.cfg.tracks.get_mut(index) {
                                        saved.name = name;
                                    }
                                }
                                let is_recording = app.recording_track == Some(index);
                                if is_recording {
                                    ui.colored_label(
                                        egui::Color32::from_rgb(190, 40, 40),
                                        "Recording",
                                    );
                                }
                                if ui
                                    .button(if track.visible { "Hide" } else { "Show" })
                                    .clicked()
                                {
                                    if let Some(saved) = app.cfg.tracks.get_mut(index) {
                                        saved.visible = !saved.visible;
                                    }
                                }
                                if ui
                                    .add_enabled(
                                        stats.point_count >= 2,
                                        egui::Button::new("Convert to Route"),
                                    )
                                    .clicked()
                                {
                                    app.convert_track_to_route(index);
                                }
                                if ui
                                    .add_enabled(
                                        !is_recording && stats.point_count >= 2,
                                        egui::Button::new("Track tools…"),
                                    )
                                    .clicked()
                                {
                                    app.forms.track_tools_index = Some(index);
                                    app.forms.track_split_after_point =
                                        (stats.point_count / 2).max(1);
                                    if app.forms.track_simplify_tolerance_m <= 0.0 {
                                        app.forms.track_simplify_tolerance_m = 5.0;
                                    }
                                }
                                if ui.button("Delete").clicked() {
                                    app.delete_track(index);
                                }
                            });
                            ui.horizontal_wrapped(|ui| {
                                ui.label(format!("{} points", stats.point_count));
                                ui.separator();
                                ui.label(crate::gps::format_distance(stats.distance_m));
                                ui.separator();
                                ui.label(
                                    stats
                                        .duration_s
                                        .map(format_duration)
                                        .unwrap_or_else(|| "duration —".into()),
                                );
                                ui.separator();
                                ui.label(
                                    stats
                                        .average_speed_kn
                                        .map(|speed| format!("avg {speed:.1} kn"))
                                        .unwrap_or_else(|| "avg speed —".into()),
                                );
                            });
                            ui.label(
                                RichText::new(format!("{} segments", track.segments.len()))
                                    .small()
                                    .weak(),
                            );
                        });
                    }
                });
        });
    if !open {
        app.win.tracks = false;
        app.forms.track_tools_index = None;
    } else {
        track_tools(ctx, app);
    }
}

fn track_tools(ctx: &egui::Context, app: &mut App) {
    let Some(index) = app.forms.track_tools_index else {
        return;
    };
    let Some(track) = app.cfg.tracks.get(index).cloned() else {
        app.forms.track_tools_index = None;
        return;
    };
    let point_count: usize = track.segments.iter().map(Vec::len).sum();
    let is_recording = app.recording_track == Some(index);
    let mut open = true;

    egui::Window::new(format!("Track tools — {}", track.name))
        .id(egui::Id::new("track-geometry-tools"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.label(format!("{point_count} points across {} segments", track.segments.len()));
            if is_recording {
                ui.colored_label(
                    egui::Color32::from_rgb(190, 40, 40),
                    "Stop recording before editing Track geometry.",
                );
            }

            ui.separator();
            ui.label(RichText::new("Split Track").strong());
            if point_count >= 2 {
                                ui.horizontal_wrapped(|ui| {
                    ui.label("After point");
                    ui.add(
                        egui::DragValue::new(&mut app.forms.track_split_after_point)
                            .range(1..=point_count - 1),
                    );
                    if ui
                        .add_enabled(!is_recording, egui::Button::new("Split"))
                        .clicked()
                        && app.split_track_after(index, app.forms.track_split_after_point)
                    {
                        app.forms.track_tools_index = None;
                    }
                });
                ui.label(
                    RichText::new(
                        "The split keeps both sides' point data and existing segment gaps.",
                    )
                    .small()
                    .weak(),
                );
            } else {
                ui.label("At least two points are required to split a Track.");
            }

            ui.separator();
            ui.label(RichText::new("Simplify geometry").strong());
            ui.horizontal(|ui| {
                ui.label("Tolerance");
                ui.add(
                    egui::DragValue::new(&mut app.forms.track_simplify_tolerance_m)
                        .range(0.1..=1_000.0)
                        .speed(0.5)
                        .suffix(" m"),
                );
                if ui
                    .add_enabled(!is_recording, egui::Button::new("Simplify Track"))
                    .clicked()
                {
                    app.simplify_track_geometry(index, app.forms.track_simplify_tolerance_m);
                }
            });
            ui.label(
                RichText::new(
                    "Simplification is applied separately to each segment, preserving endpoints and point metadata.",
                )
                .small()
                .weak(),
            );
        });

    if !open {
        app.forms.track_tools_index = None;
    }
}

fn format_duration(seconds: i64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    if hours > 0 {
        format!("{hours} h {minutes} min")
    } else {
        format!("{minutes} min")
    }
}
