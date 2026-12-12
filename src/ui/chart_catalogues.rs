//! Catalogue chart lists for the downloader window: filtering,
//! collapsed catalogue sections, and per-chart cards.

use crate::app::App;
use crate::catalog::{self, Catalog, CatalogChart};
use crate::ui::chart_jobs::start_download;
use eframe::egui::{self, RichText};
use std::path::PathBuf;

pub fn chart_matches(chart: &CatalogChart, filter: &str) -> bool {
    let needle = filter.trim().to_lowercase();
    needle.is_empty()
        || chart.number.to_lowercase().contains(&needle)
        || chart.title.to_lowercase().contains(&needle)
}

/// A visible tick-box: white fill, grey border, amber tick when checked
/// (the stock egui checkbox is nearly invisible at this size).
pub fn tick_box(ui: &mut egui::Ui, selected: &mut bool) -> egui::Response {
    let size = egui::vec2(18.0, 18.0);
    let (rect, mut response) = ui.allocate_exact_size(size, egui::Sense::click());
    if response.clicked() {
        *selected = !*selected;
        response.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let dark = ui.visuals().dark_mode;
        let (fill, border) = if *selected {
            // Selected: orange fill, grey border, white tick.
            (
                if dark { crate::ui::ACCENT_BRIGHT } else { crate::ui::ACCENT },
                egui::Color32::from_rgb(if dark { 140 } else { 120 }, if dark { 130 } else { 115 }, if dark { 120 } else { 105 }),
            )
        } else if dark {
            (
                egui::Color32::from_rgb(52, 48, 44),
                egui::Color32::from_rgb(150, 140, 128),
            )
        } else {
            // Unchecked: Gainsboro grey fill so the box stays visible on
            // both white window areas and silver card surfaces; the
            // darker grey border defines its edge either way.
            (
                egui::Color32::from_rgb(220, 218, 219),
                egui::Color32::from_rgb(150, 145, 140),
            )
        };
        let painter = ui.painter();
        painter.rect_filled(rect, 3.0, fill);
        painter.rect_stroke(rect, 3.0, egui::Stroke::new(1.5, border), egui::StrokeKind::Inside);
        if *selected {
            let tick = egui::Stroke::new(2.0, egui::Color32::WHITE);
            painter.line_segment(
                [
                    egui::pos2(rect.left() + 3.5, rect.center().y + 0.5),
                    egui::pos2(rect.left() + 7.5, rect.bottom() - 4.0),
                ],
                tick,
            );
            painter.line_segment(
                [
                    egui::pos2(rect.left() + 7.5, rect.bottom() - 4.0),
                    egui::pos2(rect.right() - 3.5, rect.top() + 4.0),
                ],
                tick,
            );
        }
    }
    response
}

/// Selection key for a chart in the Chart List tab.
pub fn selection_key(dest_root: &std::path::Path, number: &str) -> String {
    format!("{}|{number}", dest_root.display())
}

/// Charts to show for a catalogue: filter matches, and on the Charts
/// (installed) tab only charts that have actually been downloaded
/// (present in the state file) — new downloads live in the Download tab.
fn visible_charts<'a>(
    cat: &'a Catalog,
    state: &catalog::ChartdldrState,
    filter: &str,
    installed_only: bool,
) -> Vec<&'a CatalogChart> {
    cat.charts
        .iter()
        .filter(|c| chart_matches(c, filter))
        .filter(|c| !installed_only || state.get(&c.number.to_lowercase()).copied().unwrap_or(0) > 0)
        .collect()
}

pub fn chart_rows(
    ui: &mut egui::Ui,
    app: &mut App,
    name: &str,
    cat: &Catalog,
    dest_root: &PathBuf,
    filter: &str,
    installed_only: bool,
) -> usize {
    let state = catalog::read_state(&dest_root.join("chartdldr_pi.dat"));
    let matching = visible_charts(cat, &state, filter, installed_only);
    if matching.is_empty() {
        return 0;
    }
    let shown = matching.len();
    let header_title = if installed_only {
        let downloaded = cat
            .charts
            .iter()
            .filter(|c| state.get(&c.number.to_lowercase()).copied().unwrap_or(0) > 0)
            .count();
        format!("{name} \u{00b7} {downloaded} downloaded")
    } else if cat.charts.len() > 1 {
        format!("{name} \u{00b7} {} chart sets", cat.charts.len())
    } else {
        name.to_string()
    };
    let mut header = egui::CollapsingHeader::new(RichText::new(header_title).strong().size(15.0))
        .id_salt(format!("catalogue-{dest_root:?}-{name}"));
    header = if filter.trim().is_empty() {
        header.default_open(false)
    } else {
        header.open(Some(true))
    };
    let update_items: Vec<(CatalogChart, PathBuf)> = matching
        .iter()
        .filter(|c| {
            state.get(&c.number.to_lowercase()).copied().unwrap_or(0) > 0
                && catalog::needs_download(c, &state)
        })
        .map(|c| ((*c).clone(), dest_root.clone()))
        .collect();
    let mut update_clicked = false;
    header.show_unindented(ui, |ui| {
        if installed_only && !update_items.is_empty() {
            if ui
                .add(
                    crate::ui::icons::IconButtonProxy::new(
                        crate::ui::icons::Icon::Refresh,
                        format!("Update all ({} updates)", update_items.len()),
                        false,
                        0.0,
                    )
                    .enabled(app.chart_job.is_none()),
                )
                .clicked()
            {
                update_clicked = true;
            }
            ui.add_space(4.0);
        }
        let shown_total = matching.len();
        for chart in matching.into_iter().take(100) {
            let needs = catalog::needs_download(chart, &state);
            let downloaded_epoch = state.get(&chart.number.to_lowercase()).copied().unwrap_or(0);
            let (status_text, status_color) = if downloaded_epoch == 0 {
                ("Not downloaded".to_string(), egui::Color32::from_rgb(90, 130, 170))
            } else if needs {
                (format!("Update available \u{00b7} {}", chart.zip_datetime_iso), egui::Color32::from_rgb(200, 130, 30))
            } else {
                (format!("Up to date \u{00b7} {}", chart.zip_datetime_iso), egui::Color32::from_rgb(70, 160, 80))
            };
            let title = if chart.title.is_empty() {
                chart.number.clone()
            } else {
                chart.title.clone()
            };
            let job_busy = app.chart_job.is_some();
            let mut clicked = false;
            egui::Frame::group(ui.style())
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), 42.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            if !installed_only {
                                let key = selection_key(dest_root, &chart.number);
                                let mut selected = app.catalog_selection.contains(&key);
                                if tick_box(ui, &mut selected).clicked() {
                                    if selected {
                                        app.catalog_selection.insert(key);
                                    } else {
                                        app.catalog_selection.remove(&key);
                                    }
                                }
                            }
                            ui.vertical(|ui| {
                                ui.label(RichText::new(title).strong());
                                ui.label(RichText::new(status_text).small().color(status_color));
                            });
                            if needs && installed_only {
                                let (label, icon) = if downloaded_epoch == 0 {
                                    ("Download", crate::ui::icons::Icon::Download)
                                } else {
                                    ("Update", crate::ui::icons::Icon::Refresh)
                                };
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui
                                        .add(
                                            crate::ui::icons::IconButtonProxy::new(icon, label, false, 0.0)
                                                .enabled(!job_busy)
                                                .raised(),
                                        )
                                        .clicked()
                                    {
                                        clicked = true;
                                    }
                                });
                            }
                        },
                    );
                });
            ui.add_space(4.0);
            if clicked {
                start_download(app, chart.clone(), dest_root.clone());
            }
        }
        ui.add_space(4.0);
        if shown_total > 100 {
            ui.label(
                RichText::new(format!(
                    "Showing first 100 of {shown_total} matching charts — use the Filter box to narrow down."
                ))
                .small()
                .weak(),
            );
        }
    });
    if update_clicked {
        crate::ui::chart_jobs::start_download_many(
            app,
            format!("Updating {name}"),
            update_items,
        );
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_matches_number_and_title_case_insensitively() {
        let chart = CatalogChart {
            number: "H-130".into(),
            title: "Delta del Paraná".into(),
            ..Default::default()
        };
        assert!(chart_matches(&chart, ""));
        assert!(chart_matches(&chart, "h-130"));
        assert!(chart_matches(&chart, "PARANÁ"));
        assert!(!chart_matches(&chart, "wellington"));
    }
}

#[cfg(test)]
mod visible_charts_tests {
    use super::*;

    #[test]
    fn installed_only_hides_not_downloaded_charts() {
        let mut state = catalog::ChartdldrState::new();
        state.insert("base1".into(), 1686913140);
        let cat = Catalog {
            title: "Test".into(),
            date_created: String::new(),
            charts: vec![
                CatalogChart { number: "Base1".into(), title: "Base".into(), ..Default::default() },
                CatalogChart { number: "Update".into(), title: "Update".into(), ..Default::default() },
            ],
        };
        let installed = visible_charts(&cat, &state, "", true);
        assert_eq!(installed.len(), 1);
        assert_eq!(installed[0].number, "Base1");
        let all = visible_charts(&cat, &state, "", false);
        assert_eq!(all.len(), 2);
        let filtered = visible_charts(&cat, &state, "update", true);
        assert!(filtered.is_empty(), "not-downloaded update stays hidden on Charts tab");
    }
}
