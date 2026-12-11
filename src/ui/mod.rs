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

/// Warm amber accent used across the UI (primary actions, selection,
/// headings) over layered charcoal surfaces.
pub const ACCENT: egui::Color32 = egui::Color32::from_rgb(217, 119, 38);
pub const ACCENT_BRIGHT: egui::Color32 = egui::Color32::from_rgb(245, 166, 62);
/// Darker amber for text/headings on light backgrounds.
pub const ACCENT_DARK: egui::Color32 = egui::Color32::from_rgb(165, 90, 25);

/// Primary action button in the toolbar style: pale amber-tinted surface
/// with an amber stroke and amber text (not a solid block of colour).
pub fn primary_button(text: impl Into<String>, dark: bool) -> egui::Button<'static> {
    let (fill, stroke, txt) = if dark {
        (
            egui::Color32::from_rgb(58, 44, 30),
            ACCENT_BRIGHT,
            ACCENT_BRIGHT,
        )
    } else {
        (
            egui::Color32::from_rgb(246, 232, 208),
            ACCENT_DARK,
            ACCENT_DARK,
        )
    };
    egui::Button::new(egui::RichText::new(text.into()).strong().color(txt))
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, stroke))
}

/// Light theme for the day built on a layered grey palette — Cultured
/// #F8F8F8 windows, Gainsboro #DCDADB panels, American Silver #D1D1D1
/// cards, Argent #C1BFC0 borders — with bright-white form fields and an
/// amber accent. Night mode drops to a dimmer, red-tinted dark variant.
pub fn apply_style(ctx: &egui::Context, night: bool) {
    let mut visuals = egui::Visuals::dark();
    if night {
        visuals.window_fill = egui::Color32::from_rgb(16, 15, 14);
        visuals.panel_fill = egui::Color32::from_rgb(10, 12, 14);
        visuals.faint_bg_color = egui::Color32::from_rgb(24, 20, 18);
        visuals.extreme_bg_color = egui::Color32::from_rgb(8, 8, 8);
        visuals.window_stroke.color = egui::Color32::from_rgb(52, 40, 36);
        visuals.selection.bg_fill = egui::Color32::from_rgb(150, 70, 48);
        visuals.hyperlink_color = egui::Color32::from_rgb(217, 142, 95);
        visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(28, 24, 22);
        visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(44, 34, 30);
        visuals.widgets.active.bg_fill = egui::Color32::from_rgb(130, 62, 42);
    } else {
        visuals = egui::Visuals::light();
        visuals.window_fill = egui::Color32::from_rgb(248, 248, 248); // Cultured
        visuals.panel_fill = egui::Color32::from_rgb(220, 218, 219); // Gainsboro
        visuals.faint_bg_color = egui::Color32::from_rgb(209, 209, 209); // American Silver
        visuals.extreme_bg_color = egui::Color32::WHITE;
        visuals.code_bg_color = egui::Color32::WHITE;
        visuals.window_stroke.color = egui::Color32::from_rgb(193, 191, 192); // Argent
        visuals.selection.bg_fill = ACCENT;
        visuals.hyperlink_color = ACCENT_DARK;
        visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(248, 248, 248);
        visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(209, 209, 209);
        visuals.widgets.active.bg_fill = egui::Color32::from_rgb(217, 150, 70);
    }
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
