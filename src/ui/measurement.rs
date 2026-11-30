use crate::app::{App, Tool};
use crate::map::measurement::Mode;
use eframe::egui::{self, RichText};

/// Instructions and results for the active distance/circle map tool.
pub fn window(ctx: &egui::Context, app: &mut App) {
    let Some(mode) = app.measurement.mode else {
        return;
    };
    let mut open = true;
    egui::Window::new(match mode {
        Mode::Distance => "Distance Measurement",
        Mode::Circle => "Circle Measurement",
    })
    .id(egui::Id::new("measurement"))
    .open(&mut open)
    .collapsible(false)
    .resizable(false)
    .show(ctx, |ui| {
        if app.measurement.anchor.is_some() {
            ui.label("Click a second point on the map to complete the measurement.");
        } else if app.measurement.result.is_some() {
            ui.label("Click the map to start another measurement.");
        } else {
            ui.label("Click the map to set the starting point.");
        }
        if let Some(result) = app.measurement.preview() {
            if mode == Mode::Circle {
                ui.label(
                    RichText::new(format!("Radius {}", format_distance(result.distance_m)))
                        .strong(),
                );
            } else {
                ui.label(
                    RichText::new(format!("Distance {}", format_distance(result.distance_m)))
                        .strong(),
                );
                ui.label(format!("Bearing {:.1}°", result.bearing_deg));
            }
            ui.label(
                RichText::new(format!(
                    "{} → {}",
                    result.start.format(),
                    result.end.format()
                ))
                .small()
                .weak(),
            );
        }
        ui.horizontal(|ui| {
            if ui.button("Clear").clicked() {
                app.measurement.activate(mode);
            }
            if ui.button("Close").clicked() {
                app.set_tool(Tool::Move);
            }
        });
    });
    if !open {
        app.set_tool(Tool::Move);
    }
}

fn format_distance(metres: f64) -> String {
    if metres >= 1_000.0 {
        format!("{:.2} km", metres / 1_000.0)
    } else {
        format!("{metres:.0} m")
    }
}
