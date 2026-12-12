use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, Widget};

#[derive(Debug, Clone, Copy)]
pub enum Icon {
    Map,
    Bookmark,
    Gps,
    Track,
    Follow,
    Sensor,
    Compass,
    Ruler,
    Folder,
    Refresh,
    Download,
    Check,
}

pub struct IconButtonProxy {
    icon: Icon,
    label: String,
    selected: bool,
    min_width: f32,
    enabled: bool,
    /// Paint on the grey panel surface instead of the standard button
    /// fill, so the button stays distinct inside white content areas
    /// (dialogs) rather than blending into the window background.
    raised: bool,
}

impl IconButtonProxy {
    pub fn new(icon: Icon, label: impl Into<String>, selected: bool, min_width: f32) -> Self {
        Self {
            icon,
            label: label.into(),
            selected,
            min_width,
            enabled: true,
            raised: false,
        }
    }

    /// Use the grey panel surface as the button background (for buttons
    /// sitting in white content areas, e.g. dialogs).
    pub fn raised(mut self) -> Self {
        self.raised = true;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

impl Widget for IconButtonProxy {
    fn ui(self, ui: &mut Ui) -> Response {
        let text_color = ui.visuals().text_color();
        let font = ui
            .style()
            .text_styles
            .get(&egui::TextStyle::Button)
            .cloned()
            .unwrap_or_else(|| FontId::proportional(13.0));
        let text_width = ui
            .painter()
            .layout_no_wrap(self.label.clone(), font.clone(), text_color)
            .size()
            .x;
        let height = ui.spacing().interact_size.y.max(25.0);
        let width = self.min_width.max(text_width + 34.0);
        let sense = if self.enabled { Sense::click() } else { Sense::hover() };
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), sense);

        if ui.is_rect_visible(rect) {
            let widget = if self.selected {
                &ui.visuals().widgets.active
            } else if response.hovered() {
                &ui.visuals().widgets.hovered
            } else {
                &ui.visuals().widgets.inactive
            };
            let fill = if self.selected {
                ui.visuals().selection.bg_fill
            } else if self.raised && !response.hovered() {
                if ui.visuals().dark_mode {
                    // Raised card surface on dark windows.
                    ui.visuals().faint_bg_color
                } else {
                    // White inside the button, like the GPS toolbar
                    // buttons; the grey border below gives the edge.
                    Color32::WHITE
                }
            } else {
                widget.bg_fill
            };
            let stroke = if self.selected {
                ui.visuals().selection.stroke
            } else if self.raised && !response.hovered() && !ui.visuals().dark_mode {
                Stroke::new(1.0, Color32::from_rgb(193, 191, 192)) // Argent border
            } else {
                widget.bg_stroke
            };
            ui.painter().rect_filled(rect, 3.0, fill);
            ui.painter().rect_stroke(rect, 3.0, stroke, egui::StrokeKind::Inside);

            let icon_rect = Rect::from_center_size(
                Pos2::new(rect.left() + 15.0, rect.center().y),
                Vec2::new(16.0, 16.0),
            );
            let icon_color = accent_color(ui.visuals().dark_mode, self.icon);
            let icon_color = if self.enabled {
                icon_color
            } else {
                icon_color.gamma_multiply(0.45)
            };
            paint(ui.painter(), self.icon, icon_rect, icon_color);
            ui.painter().text(
                Pos2::new(icon_rect.right() + 5.0, rect.center().y),
                Align2::LEFT_CENTER,
                self.label,
                font,
                if self.enabled {
                    text_color
                } else {
                    text_color.gamma_multiply(0.55)
                },
            );
        }
        response
    }
}

fn accent_color(dark_mode: bool, icon: Icon) -> Color32 {
    if dark_mode {
        match icon {
            Icon::Map => Color32::from_rgb(105, 190, 255),
            Icon::Bookmark => Color32::from_rgb(255, 132, 150),
            Icon::Gps => Color32::from_rgb(105, 225, 145),
            Icon::Track => Color32::from_rgb(80, 210, 220),
            Icon::Follow => Color32::from_rgb(190, 165, 255),
            Icon::Sensor => Color32::from_rgb(215, 145, 255),
            Icon::Compass => Color32::from_rgb(255, 170, 105),
            Icon::Ruler => Color32::from_rgb(255, 205, 120),
            Icon::Folder => Color32::from_rgb(255, 205, 120),
            Icon::Refresh => Color32::from_rgb(255, 170, 105),
            Icon::Download => Color32::from_rgb(255, 205, 120),
            Icon::Check => Color32::from_rgb(105, 225, 145),
        }
    } else {
        match icon {
            Icon::Map => Color32::from_rgb(27, 105, 170),
            Icon::Bookmark => Color32::from_rgb(177, 67, 89),
            Icon::Gps => Color32::from_rgb(24, 132, 75),
            Icon::Track => Color32::from_rgb(0, 125, 145),
            Icon::Follow => Color32::from_rgb(93, 74, 170),
            Icon::Sensor => Color32::from_rgb(115, 57, 155),
            Icon::Compass => Color32::from_rgb(176, 83, 25),
            Icon::Ruler => Color32::from_rgb(170, 105, 0),
            Icon::Folder => Color32::from_rgb(170, 105, 0),
            Icon::Refresh => Color32::from_rgb(176, 83, 25),
            Icon::Download => Color32::from_rgb(170, 105, 0),
            Icon::Check => Color32::from_rgb(24, 132, 75),
        }
    }
}

fn paint(painter: &egui::Painter, icon: Icon, rect: Rect, color: Color32) {
    let stroke = Stroke::new(1.45, color);
    let point = |x: f32, y: f32| {
        Pos2::new(
            rect.left() + x / 24.0 * rect.width(),
            rect.top() + y / 24.0 * rect.height(),
        )
    };
    let line = |points: &[(f32, f32)]| {
        painter.line(
            points.iter().map(|&(x, y)| point(x, y)).collect(),
            stroke,
        );
    };

    match icon {
        Icon::Map => {
            line(&[(3.0, 5.0), (8.5, 3.0), (15.5, 6.0), (21.0, 4.0), (21.0, 19.0), (15.5, 21.0), (8.5, 18.0), (3.0, 20.0), (3.0, 5.0)]);
            line(&[(8.5, 3.0), (8.5, 18.0)]);
            line(&[(15.5, 6.0), (15.5, 21.0)]);
        }
        Icon::Bookmark => {
            line(&[(6.0, 4.0), (6.0, 20.5), (12.0, 17.0), (18.0, 20.5), (18.0, 4.0), (6.0, 4.0)]);
            painter.line_segment([point(6.0, 4.0), point(18.0, 4.0)], stroke);
        }
        Icon::Gps => {
            painter.circle_stroke(rect.center(), rect.width() * 0.29, stroke);
            painter.circle_filled(rect.center(), rect.width() * 0.09, color);
            painter.line_segment([point(12.0, 1.5), point(12.0, 6.0)], stroke);
            painter.line_segment([point(12.0, 18.0), point(12.0, 22.5)], stroke);
            painter.line_segment([point(1.5, 12.0), point(6.0, 12.0)], stroke);
            painter.line_segment([point(18.0, 12.0), point(22.5, 12.0)], stroke);
        }
        Icon::Track => {
            line(&[(3.0, 18.0), (7.0, 11.0), (11.0, 16.0), (15.0, 8.0), (21.0, 5.0)]);
            painter.circle_filled(point(3.0, 18.0), 1.8, color);
            painter.circle_filled(point(21.0, 5.0), 1.8, color);
        }
        Icon::Follow => {
            painter.circle_stroke(rect.center(), rect.width() * 0.37, stroke);
            line(&[(12.0, 5.0), (16.0, 12.0), (12.0, 19.0), (8.0, 12.0), (12.0, 5.0)]);
        }
        Icon::Sensor => {
            painter.circle_filled(rect.center(), 2.0, color);
            painter.circle_stroke(rect.center(), 5.0, stroke);
            painter.circle_stroke(rect.center(), 8.5, stroke);
        }
        Icon::Compass => {
            painter.circle_stroke(rect.center(), rect.width() * 0.37, stroke);
            painter.line_segment([point(12.0, 3.0), point(12.0, 21.0)], stroke);
            painter.line_segment([point(3.0, 12.0), point(21.0, 12.0)], stroke);
            painter.line_segment([point(12.0, 3.0), point(9.5, 8.0)], stroke);
            painter.line_segment([point(12.0, 3.0), point(14.5, 8.0)], stroke);
        }
        Icon::Ruler => {
            line(&[(4.0, 7.0), (17.0, 20.0), (20.0, 17.0), (7.0, 4.0), (4.0, 7.0)]);
            line(&[(8.0, 6.5), (6.5, 8.0)]);
            line(&[(11.0, 9.5), (9.5, 11.0)]);
            line(&[(14.0, 12.5), (12.5, 14.0)]);
            line(&[(17.0, 15.5), (15.5, 17.0)]);
        }
        Icon::Folder => {
            line(&[(4.0, 5.0), (9.5, 5.0), (11.5, 8.0), (20.0, 8.0), (20.0, 19.0), (4.0, 19.0), (4.0, 5.0)]);
        }
        Icon::Refresh => {
            painter.circle_stroke(rect.center(), rect.width() * 0.36, stroke);
            // Arrowheads at top-right and bottom-left of the circle.
            line(&[(14.5, 2.5), (20.5, 2.5), (20.5, 8.5), (14.5, 2.5)]);
            line(&[(9.5, 21.5), (3.5, 21.5), (3.5, 15.5), (9.5, 21.5)]);
        }
        Icon::Download => {
            painter.line_segment([point(12.0, 3.0), point(12.0, 15.0)], stroke);
            line(&[(6.5, 10.5), (12.0, 16.0), (17.5, 10.5)]);
            line(&[(4.0, 16.0), (4.0, 20.0), (20.0, 20.0), (20.0, 16.0)]);
        }
        Icon::Check => {
            line(&[(4.0, 12.5), (9.5, 18.0), (20.0, 6.0)]);
        }
    }
}
