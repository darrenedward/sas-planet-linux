use crate::map::mark_symbols::{category_color, display_label, paint_mark_symbol, MARK_SYMBOLS};
use eframe::egui::{self, Ui};

pub fn show(ui: &mut Ui, selected: &mut String, category: &str) {
    let color = category_color(category);
    let selected_id = selected.clone();
    ui.horizontal(|ui| {
        egui::ComboBox::from_label("Symbol")
            .selected_text(display_label(&selected_id))
            .show_ui(ui, |ui| {
                for symbol in MARK_SYMBOLS {
                    ui.horizontal(|ui| {
                        let (icon_rect, icon_response) =
                            ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::click());
                        paint_mark_symbol(ui.painter(), icon_rect.center(), color, symbol.id);
                        let label_response =
                            ui.selectable_label(selected.as_str() == symbol.id, symbol.label);
                        if icon_response.clicked() || label_response.clicked() {
                            *selected = symbol.id.into();
                            ui.close_menu();
                        }
                    });
                }
            });

        let (preview_rect, _) =
            ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::hover());
        paint_mark_symbol(ui.painter(), preview_rect.center(), color, &selected_id);
    });
}
