use crate::app::App;
use eframe::egui::{self, RichText};

/// Optional left panel (View ▸ Interface ▸ Layers Panel).
pub fn show(ctx: &egui::Context, app: &mut App) {
    egui::SidePanel::left("layers-panel")
        .default_width(300.0)
        .width_range(220.0..=460.0)
        .resizable(true)
        .show(ctx, |ui| {
            ui.heading("Maps");
            crate::ui::dialogs::source_list(ui, app, false);
            ui.separator();
            ui.heading("Layers");
            crate::ui::dialogs::source_list(ui, app, true);
            ui.add(egui::Slider::new(&mut app.cfg.ui.opacity, 0.0..=1.0).text("Opacity"));
            ui.separator();
            ui.heading("Charts on disk");
            if app.pack_infos.is_empty() {
                ui.label("No MBTiles found in ~/Charts");
            }
            for p in &app.pack_infos {
                ui.horizontal(|ui| {
                    ui.label(&p.label);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(match p.zoom { Some((a, b)) => format!("z{a}–{b}"), None => "empty".into() }).weak());
                    });
                });
            }
            ui.separator();
            ui.label(format!("Loading {}", app.loader.pending_len()));
            ui.label(format!("Cache {} · network {}", app.loader.from_cache, app.loader.from_network));
            ui.label(format!("GPU textures {} (evicted {})", app.textures.len(), app.textures.evictions));
            if app.loader.failures > 0 && ui.button("Retry failed tiles").clicked() {
                app.loader.reset_failures();
            }
        });
}
