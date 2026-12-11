pub mod chart_downloader;
pub mod first_run;
pub mod chart_jobs;
pub mod compass;
pub mod dialogs;
pub mod gps_panel;
pub mod icons;
pub mod layers_panel;
pub mod manager_windows;
pub mod mark_symbol_picker;
pub mod marks_manager;
pub mod measurement;
pub mod menu;
pub mod minimap;
pub mod navigation;
pub mod poi_search;
pub mod route_builder;
pub mod routes_manager;
pub mod selection_manager;
pub mod status;
pub mod toolbar;
pub mod tracks_manager;

use eframe::egui;

/// SAS.Planet runs a light Windows theme; mirror it unless night mode is on.
pub fn apply_style(ctx: &egui::Context, night: bool) {
    let mut visuals = if night {
        let mut v = egui::Visuals::dark();
        v.window_fill = egui::Color32::from_rgb(20, 28, 40);
        v.panel_fill = egui::Color32::from_rgb(28, 36, 50);
        v
    } else {
        let mut v = egui::Visuals::light();
        v.window_fill = egui::Color32::from_rgb(240, 240, 240);
        v.panel_fill = egui::Color32::from_rgb(225, 225, 225);
        v.window_stroke.color = egui::Color32::from_rgb(160, 160, 160);
        v
    };
    visuals.selection.bg_fill = egui::Color32::from_rgb(51, 153, 255);
    visuals.selection.stroke.color = egui::Color32::WHITE;
    ctx.set_visuals(visuals);
    let mut style = (*ctx.style()).clone();
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(13.5));
    style.spacing.button_padding = egui::vec2(7.0, 3.0);
    style.spacing.item_spacing = egui::vec2(8.0, 4.0);
    style.spacing.menu_margin = egui::Margin::symmetric(6, 4);
    style.spacing.indent = 16.0;
    ctx.set_style(style);
}

/// Tint applied to every tile in night mode to dim the chart.
pub fn night_tint(night: bool) -> egui::Color32 {
    if night {
        egui::Color32::from_rgb(120, 140, 210)
    } else {
        egui::Color32::WHITE
    }
}
