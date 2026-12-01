use super::App;
use crate::config::Mark;
use crate::geo::LonLat;

impl App {
    pub fn open_mark_at(&mut self, position: LonLat) {
        self.forms.mark_position = Some(position);
        self.forms.mark_form_initialized = false;
        self.forms.mark_edit_index = None;
        self.forms.name.clear();
        self.forms.mark_description.clear();
        self.forms.mark_category = "Other".into();
        self.forms.mark_symbol = "pin".into();
        self.win.add_mark = true;
    }

    pub fn edit_mark(&mut self, index: usize) -> bool {
        let Some(mark) = self.cfg.marks.get(index).cloned() else {
            self.notice("That Mark no longer exists");
            return false;
        };
        self.forms.mark_position = Some(LonLat::new(mark.lon, mark.lat));
        self.forms.mark_form_initialized = false;
        self.forms.mark_edit_index = Some(index);
        self.forms.name = mark.name;
        self.forms.mark_description = mark.description;
        self.forms.mark_category = mark.category;
        self.forms.mark_symbol = mark.symbol;
        self.win.add_mark = true;
        true
    }

    pub fn save_mark(&mut self) -> bool {
        let position = LonLat::new(self.forms.mark_lon, self.forms.mark_lat);
        let Some(mark) = build_mark(
            &self.forms.name,
            position,
            &self.forms.mark_description,
            &self.forms.mark_category,
            &self.forms.mark_symbol,
        ) else {
            self.notice("Mark coordinates must be valid longitude and latitude");
            return false;
        };
        let name = mark.name.clone();

        if let Some(index) = self.forms.mark_edit_index {
            let Some(existing) = self.cfg.marks.get_mut(index) else {
                self.notice("That Mark no longer exists");
                return false;
            };
            *existing = mark;
            self.notice(format!("Mark \"{name}\" updated"));
        } else {
            self.cfg.marks.push(mark);
            self.notice(format!("Mark \"{name}\" added at {}", position.format()));
        }

        self.cancel_mark();
        true
    }

    pub fn cancel_mark(&mut self) {
        self.forms.mark_position = None;
        self.forms.mark_form_initialized = false;
        self.forms.mark_edit_index = None;
        self.forms.name.clear();
        self.forms.mark_description.clear();
        self.forms.mark_category.clear();
        self.forms.mark_symbol.clear();
        self.win.add_mark = false;
    }
}

fn build_mark(
    name: &str,
    position: LonLat,
    description: &str,
    category: &str,
    symbol: &str,
) -> Option<Mark> {
    if !position.lon.is_finite()
        || !position.lat.is_finite()
        || !(-180.0..=180.0).contains(&position.lon)
        || !(-90.0..=90.0).contains(&position.lat)
    {
        return None;
    }
    Some(Mark {
        name: if name.trim().is_empty() {
            "Mark".into()
        } else {
            name.trim().into()
        },
        lon: position.lon,
        lat: position.lat,
        description: description.trim().into(),
        category: category.into(),
        symbol: symbol.into(),
        time: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mark_form_preserves_annotation_fields_and_normalizes_text() {
        let mark = build_mark(
            "  South reef  ",
            LonLat::new(176.2, -40.9),
            "  Shallow at low tide  ",
            "Hazard",
            "cross",
        )
        .unwrap();

        assert_eq!(mark.name, "South reef");
        assert_eq!(mark.description, "Shallow at low tide");
        assert_eq!(mark.category, "Hazard");
        assert_eq!(mark.symbol, "cross");
        assert_eq!((mark.lon, mark.lat), (176.2, -40.9));
    }

    #[test]
    fn mark_form_rejects_invalid_coordinates() {
        assert!(build_mark("Bad", LonLat::new(181.0, 0.0), "", "Other", "pin").is_none());
        assert!(build_mark("Bad", LonLat::new(0.0, f64::NAN), "", "Other", "pin").is_none());
    }
}
