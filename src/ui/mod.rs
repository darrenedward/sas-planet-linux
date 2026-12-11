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

/// Marine teal accent used across the UI (primary actions, selection,
/// headings) so the app reads as a chartplotter, not a grey form.
pub const ACCENT: egui::Color32 = egui::Color32::from_rgb(0, 116, 140);
pub const ACCENT_BRIGHT: egui::Color32 = egui::Color32::from_rgb(64, 180, 205);

/// A filled primary action button (Download / Update / Continue / …).
pub fn primary_button(text: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(text.into()).color(egui::Color32::WHITE)).fill(ACCENT)
}

/// SAS.Planet runs a light Windows theme; mirror it unless night mode is on.
pub fn apply_style(ctx: &egui::Context, night: bool) {
    let mut visuals = if night {
        let mut v = egui::Visuals::dark();
        v.window_fill = egui::Color32::from_rgb(18, 32, 42);
        v.panel_fill = egui::Color32::from_rgb(24, 42, 54);
        v.selection.bg_fill = ACCENT_BRIGHT;
        v.hyperlink_color = ACCENT_BRIGHT;
        v.widgets.hovered.bg_fill = egui::Color32::from_rgb(30, 70, 85);
        v.widgets.active.bg_fill = ACCENT;
        v
    } else {
        let mut v = egui::Visuals::light();
        v.window_fill = egui::Color32::from_rgb(243, 244, 242);
        v.panel_fill = egui::Color32::from_rgb(227, 232, 230);
        v.window_stroke.color = egui::Color32::from_rgb(140, 160, 160);
        v.selection.bg_fill = ACCENT;
        v.hyperlink_color = ACCENT;
        v.widgets.hovered.bg_fill = egui::Color32::from_rgb(185, 222, 230);
        v.widgets.active.bg_fill = egui::Color32::from_rgb(140, 200, 214);
        v.widgets.inactive.bg_fill = egui::Color32::from_rgb(250, 250, 248);
        v
    };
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
