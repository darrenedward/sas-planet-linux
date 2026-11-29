use crate::app::App;
use crate::geo::mercator;
use eframe::egui::{self, Color32, Layout, RichText};

pub fn top_bar(ctx: &egui::Context, app: &mut App) {
    egui::TopBottomPanel::top("top-bar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("SAS.Planet").strong());
            ui.label(RichText::new("rust").weak());
            ui.separator();
            ui.label("Base layer");
            let selected = app.sources[app.base].name.clone();
            egui::ComboBox::from_id_salt("base-layer")
                .selected_text(selected)
                .show_ui(ui, |ui| {
                    for (i, s) in app.sources.iter().enumerate() {
                        if !s.overlay {
                            ui.selectable_value(&mut app.base, i, &s.name);
                        }
                    }
                });
            ui.separator();
            if ui.button("−").on_hover_text("Zoom out (-)").clicked() {
                app.zoom_step(-1.0);
            }
            ui.label(format!("z{:.1}", app.viewport.zoom));
            if ui.button("+").on_hover_text("Zoom in (+)").clicked() {
                app.zoom_step(1.0);
            }
            if ui.button("Fit charts").on_hover_text("Zoom to the charts on disk (Home)").clicked() {
                app.fit_to_packs();
            }
            ui.separator();
            ui.label("Overlay opacity");
            ui.add(egui::Slider::new(&mut app.opacity, 0.0..=1.0).show_value(false));
        });
    });
}

pub fn side_panel(ctx: &egui::Context, app: &mut App) {
    egui::SidePanel::left("layers")
        .default_width(300.0)
        .width_range(220.0..=460.0)
        .resizable(true)
        .show(ctx, |ui| {
            ui.heading("Layers");
            ui.label("Base layer");
            for i in 0..app.sources.len() {
                if app.sources[i].overlay {
                    continue;
                }
                let name = app.sources[i].name.clone();
                if ui.radio(app.base == i, name).clicked() {
                    app.base = i;
                }
            }
            ui.separator();
            ui.label("Overlays");
            for i in 0..app.sources.len() {
                if !app.sources[i].overlay {
                    continue;
                }
                let name = app.sources[i].name.clone();
                let before = app.overlays.contains(&i);
                let mut on = before;
                if ui.checkbox(&mut on, name).changed() && on != before {
                    app.toggle_overlay(i);
                }
            }

            ui.separator();
            ui.heading("Charts on disk");
            if app.pack_infos.is_empty() {
                ui.label("No MBTiles found in ~/Charts");
            }
            for p in &app.pack_infos {
                ui.horizontal(|ui| {
                    ui.label(&p.label);
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        let z = match p.zoom {
                            Some((a, b)) => format!("z{a}–{b}"),
                            None => "empty".into(),
                        };
                        ui.label(RichText::new(z).weak());
                    });
                });
            }
            for problem in &app.pack_problems {
                ui.colored_label(Color32::RED, problem);
            }

            ui.separator();
            ui.heading("Tiles");
            ui.label(format!("Loading: {}", app.loader.pending_len()));
            ui.label(format!("From cache: {}", app.loader.from_cache));
            ui.label(format!("From network: {}", app.loader.from_network));
            ui.label(format!("In GPU memory: {} (evicted {})", app.textures.len(), app.textures.evictions));
            if app.loader.failures > 0 {
                ui.colored_label(Color32::YELLOW, format!("Failed: {}", app.loader.failures));
                if let Some(e) = &app.loader.last_error {
                    ui.label(RichText::new(e).small().monospace());
                }
                if ui.button("Retry failed tiles").clicked() {
                    app.loader.reset_failures();
                }
            }
            ui.separator();
            ui.label(RichText::new(format!("Cache: {}", app.cache_dir.display())).small().weak());
            ui.label(RichText::new("Drag to pan · wheel to zoom · +/- zoom · arrows pan · Home fits charts").small());
        });
}

pub fn status_bar(ctx: &egui::Context, app: &App) {
    egui::TopBottomPanel::bottom("status-bar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            let vp = &app.viewport;
            ui.label(format!("z{:.1}", vp.zoom));
            if let Some(m) = app.mouse {
                let mpp = mercator::metres_per_pixel(m.lat, vp.level()) / vp.scale() as f64;
                ui.label(m.format());
                ui.label(format!("{mpp:.1} m/px"));
            }
            ui.separator();
            ui.label(format!(
                "{} drawn · {} scaled · {} loading",
                app.stats.drawn,
                app.stats.fallback,
                app.loader.pending_len()
            ));
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                let s = &app.sources[app.base];
                ui.label(RichText::new(format!("{} · {}", s.name, s.credit)).weak());
            });
        });
    });
}
