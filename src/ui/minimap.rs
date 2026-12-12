use crate::app::App;
use crate::map::painter::Painter;
use crate::map::viewport::Viewport;
use eframe::egui;

/// Overview map in the bottom-right corner: the base layer four zooms out,
/// with a rectangle showing the main view.
pub fn show(ctx: &egui::Context, app: &mut App) {
    let size = egui::vec2(220.0, 150.0);
    // Areas are anchored to the full viewport, while the status bar is a
    // bottom panel inside it. Reserve the panel's actual height plus a small
    // visual gap so the overview map never covers the status text.
    let panel_height = (ctx.screen_rect().bottom() - ctx.available_rect().bottom()).max(0.0);
    let bottom_inset = panel_height + 8.0;
    egui::Area::new(egui::Id::new("overview-map"))
        .anchor(
            egui::Align2::RIGHT_BOTTOM,
            egui::vec2(-10.0, -bottom_inset),
        )
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .fill(egui::Color32::from_rgb(34, 46, 58))
                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(120, 120, 120)))
                .show(ui, |ui| {
                    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
                    ui.set_clip_rect(rect);
                    ui.painter().rect_filled(rect, 0.0, egui::Color32::from_rgb(34, 46, 58));
                    let mini = Viewport {
                        center: app.viewport.center,
                        zoom: (app.viewport.zoom - 4.0).max(0.0),
                        screen: size,
                    };
                    let base = app.base;
                    let fallback = app.cfg.ui.lower_zoom_fallback;
                    let mode = app.download_mode();
                    let mut painter = Painter {
                        vp: &mini,
                        sources: &app.sources,
                        textures: &mut app.textures,
                        loader: &mut app.loader,
                        packs: &app.packs,
                        kap_cache: &mut app.kap_cache,
                        not_in_packs: &mut app.not_in_packs,
                        lower_zoom_fallback: fallback,
                        request_missing: true,
                        mode,
                        kap_decode_budget: 0,
                        origin: rect.min,
                    };
                    painter.paint_layer(ui, base, egui::Color32::WHITE);
                    paint_view_rect(ui, &mini, rect.min, app);
                    if resp.clicked() {
                        if let Some(p) = resp.interact_pointer_pos() {
                            let rel = p - rect.min;
                            app.viewport.set_center(mini.screen_to_lonlat(egui::pos2(rel.x, rel.y)));
                        }
                    }
                });
        });
}

fn paint_view_rect(ui: &egui::Ui, mini: &Viewport, origin: egui::Pos2, app: &App) {
    let half = app.viewport.half();
    let corners = [
        app.viewport.screen_to_lonlat(egui::pos2(0.0, 0.0)),
        app.viewport.screen_to_lonlat(egui::pos2(half.x * 2.0, 0.0)),
        app.viewport.screen_to_lonlat(egui::pos2(half.x * 2.0, half.y * 2.0)),
        app.viewport.screen_to_lonlat(egui::pos2(0.0, half.y * 2.0)),
        app.viewport.screen_to_lonlat(egui::pos2(0.0, 0.0)),
    ];
    let points: Vec<egui::Pos2> = corners.iter().map(|c| mini.lonlat_to_screen(*c) + origin.to_vec2()).collect();
    ui.painter().add(egui::Shape::line(points, egui::Stroke::new(1.5, egui::Color32::from_rgb(255, 80, 80))));
}
