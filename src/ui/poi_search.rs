use crate::app::poi_search::SearchCenter;
use crate::app::App;
use crate::geo::LonLat;
use crate::pois::overpass::{OverpassSource, ENDPOINT};
use crate::pois::{Poi, PoiCategory, PoiQuery, PoiSource};
use eframe::egui::{self, RichText};

pub fn show(ctx: &egui::Context, app: &mut App) {
    if !app.win.poi_search {
        return;
    }
    let gps = app.fresh_gps_position();
    let center = app.poi_search.center(app.viewport.center, gps);
    let mut open = true;
    egui::Window::new("Search OpenStreetMap POIs")
        .id(egui::Id::new("poi-search"))
        .open(&mut open)
        .default_width(600.0)
        .resizable(true)
        .show(ctx, |ui| {
            ui.label(
                RichText::new("Search provider-owned place data; results are not personal Marks.")
                    .weak(),
            );

            ui.horizontal(|ui| {
                ui.label("Search around");
                egui::ComboBox::from_id_salt("poi-search-center")
                    .selected_text(match app.poi_search.center_mode {
                        SearchCenter::Chart => "Chart center",
                        SearchCenter::Gps => "Fresh GPS position",
                        SearchCenter::Clicked => "Clicked map point",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut app.poi_search.center_mode,
                            SearchCenter::Chart,
                            "Chart center",
                        );
                        ui.add_enabled_ui(gps.is_some(), |ui| {
                            ui.selectable_value(
                                &mut app.poi_search.center_mode,
                                SearchCenter::Gps,
                                "Fresh GPS position",
                            );
                        });
                        ui.add_enabled_ui(app.poi_search.clicked_center.is_some(), |ui| {
                            ui.selectable_value(
                                &mut app.poi_search.center_mode,
                                SearchCenter::Clicked,
                                "Clicked map point",
                            );
                        });
                    });
            });
            ui.horizontal(|ui| {
                ui.label("Category");
                egui::ComboBox::from_id_salt("poi-search-category")
                    .selected_text(app.poi_search.category.label())
                    .show_ui(ui, |ui| {
                        for category in PoiCategory::ALL {
                            ui.selectable_value(
                                &mut app.poi_search.category,
                                category,
                                category.label(),
                            );
                        }
                    });
                ui.label("Radius");
                ui.add(
                    egui::DragValue::new(&mut app.poi_search.radius_m)
                        .range(100..=10_000)
                        .speed(100)
                        .suffix(" m"),
                );
            });
            ui.horizontal(|ui| {
                ui.label("Name contains");
                ui.add(
                    egui::TextEdit::singleline(&mut app.poi_search.name)
                        .desired_width(230.0)
                        .hint_text("Optional"),
                );
            });

            if let Some(center) = center {
                ui.label(format!("Search origin: {}", center.format()));
            } else {
                ui.colored_label(
                    egui::Color32::from_rgb(190, 75, 50),
                    "A fresh GPS fix is not available; choose the chart center instead.",
                );
            }
            ui.label(
                RichText::new(format!(
                    "No request is sent until Search is pressed. The POST sends the displayed \
                     coordinates (rounded to 5 decimals), radius, category tags, and optional \
                     name filter to {ENDPOINT}. The service operator also receives your IP \
                     address and standard request metadata."
                ))
                .small(),
            );
            ui.label(
                RichText::new(
                    "OSM place coverage and freshness vary; results are not marine navigation \
                     advice. The client applies an 80-request/8.96 MB rolling 24-hour budget \
                     per process; identical successful searches are cached for 15 minutes.",
                )
                .small()
                .weak(),
            );
            ui.horizontal(|ui| {
                let can_search = center.is_some() && !app.poi_search.in_flight;
                if ui
                    .add_enabled(can_search, egui::Button::new("Search Overpass"))
                    .clicked()
                {
                    let query = PoiQuery {
                        center: center.unwrap(),
                        radius_m: app.poi_search.radius_m,
                        category: app.poi_search.category,
                        name: Some(app.poi_search.name.trim().to_owned())
                            .filter(|name| !name.is_empty()),
                    };
                    app.poi_search.search(query);
                }
                if app.poi_search.in_flight {
                    ui.spinner();
                    ui.label("Searching OpenStreetMap via Overpass…");
                }
                if let Some(wait) = app.poi_search.wait_before_next_request() {
                    ui.label(
                        RichText::new(format!("Next network search in {} s", wait.as_secs() + 1))
                            .small()
                            .weak(),
                    );
                }
            });
            if let Some(error) = &app.poi_search.error {
                ui.colored_label(egui::Color32::from_rgb(190, 50, 45), error);
            }
            if let Some(notice) = &app.poi_search.notice {
                ui.label(RichText::new(notice).weak());
            }

            ui.separator();
            ui.horizontal(|ui| {
                ui.heading(format!("{} results", app.poi_search.results.len()));
                ui.label(RichText::new(OverpassSource.attribution()).small().weak());
            });
            if let Some(timestamp) = app.poi_search.result_timestamp {
                ui.label(
                    RichText::new(format!(
                        "Retrieved {} seconds ago; cached data may be out of date.",
                        timestamp.elapsed().as_secs()
                    ))
                    .small()
                    .weak(),
                );
            }
            if app.poi_search.results.is_empty()
                && !app.poi_search.in_flight
                && app.poi_search.error.is_none()
            {
                if app.poi_search.result_timestamp.is_some() {
                    ui.label("No places found. Try a larger radius or a different category.");
                } else {
                    ui.label("Run a nearby search to show places here.");
                }
            }
            egui::ScrollArea::vertical()
                .max_height(360.0)
                .show(ui, |ui| {
                    for poi in app.poi_search.results.clone() {
                        show_result(ui, app, &poi);
                    }
                });
            ui.separator();
            ui.hyperlink_to(
                "OpenStreetMap attribution and licence details",
                "https://www.openstreetmap.org/copyright",
            );
        });
    if !open {
        app.win.poi_search = false;
    }
}

fn show_result(ui: &mut egui::Ui, app: &mut App, poi: &Poi) {
    ui.group(|ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(&poi.name).strong());
                ui.label(
                    RichText::new(format!(
                        "{} · {} · bearing {:.0}° · OSM {}",
                        poi.category,
                        crate::gps::format_distance(poi.distance_m),
                        poi.bearing_deg,
                        poi.object_id
                    ))
                    .small()
                    .weak(),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Save as Mark…").clicked() {
                    app.open_mark_at(poi.position);
                    app.forms.name = poi.name.clone();
                    app.forms.mark_description =
                        format!("{} · {} · {}", poi.source_name, poi.category, poi.object_id);
                }
                if ui.button("Show on chart").clicked() {
                    app.poi_search.show_on_chart(&mut app.viewport, poi.clone());
                }
            });
        });
    });
}

pub fn select_clicked_center(app: &mut App, point: LonLat) {
    app.poi_search.clicked_center = Some(point);
    app.poi_search.center_mode = SearchCenter::Clicked;
    app.win.poi_search = true;
}
