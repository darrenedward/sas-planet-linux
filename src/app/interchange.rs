use super::App;
use crate::config::Mark;
use crate::map::selection::Selection;
use anyhow::{Context, Result};
use std::path::PathBuf;

impl App {
    pub fn import_file(&mut self, path: &str) -> bool {
        let path = crate::config::expand_tilde(path);
        match crate::import::from_file(&path) {
            Ok(document) => {
                let marks = document.placemarks.len();
                let routes = document.routes.len();
                let tracks = document.tracks.len();
                let paths = document.paths.len();
                let areas = document.areas.len();

                self.cfg
                    .marks
                    .extend(document.placemarks.into_iter().map(|mark| Mark {
                        name: mark.name,
                        lon: mark.position.lon,
                        lat: mark.position.lat,
                        description: mark.description,
                        category: mark.category,
                        symbol: mark.symbol,
                        time: mark.time,
                    }));
                self.cfg.routes.extend(document.routes);
                self.cfg.tracks.extend(document.tracks);
                self.imported_paths.extend(document.paths);
                self.imported_areas.extend(document.areas);
                if let Some(area) = self.imported_areas.last() {
                    self.set_selection(Selection::Polygon(area.points.clone()));
                    self.win.selection_manager = true;
                }
                if marks + routes + tracks + paths + areas == 0 {
                    self.notice(format!("No supported geometry found in {}", path.display()));
                } else {
                    self.notice(format!(
                        "Imported {marks} Marks, {routes} Routes, {tracks} Tracks, {paths} paths, {areas} areas"
                    ));
                }
                true
            }
            Err(error) => {
                self.notice(format!("Could not import {}: {error:#}", path.display()));
                false
            }
        }
    }

    pub fn import_routes_gpx_file(&mut self, path: &str) -> bool {
        let path = crate::config::expand_tilde(path);
        match crate::import::routes_from_file(&path) {
            Ok(routes) if routes.is_empty() => {
                self.notice(format!("No Routes found in {}", path.display()));
                false
            }
            Ok(routes) => {
                let count = routes.len();
                self.cfg.routes.extend(routes);
                self.notice(format!("Imported {count} Routes from {}", path.display()));
                self.persist();
                true
            }
            Err(error) => {
                self.notice(format!(
                    "Could not import Routes from {}: {error:#}",
                    path.display()
                ));
                false
            }
        }
    }

    pub fn export_navigation_gpx(&mut self, path: &str) -> Result<PathBuf> {
        let path = crate::config::expand_tilde(path);
        let contents = crate::navigation_objects::gpx::export_gpx(
            &self.cfg.marks,
            &self.cfg.routes,
            &self.cfg.tracks,
        )?;
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        std::fs::write(&path, contents).with_context(|| format!("writing {}", path.display()))?;
        self.notice(format!("Exported navigation objects to {}", path.display()));
        Ok(path)
    }

    pub fn export_route_gpx(&mut self, route_index: usize, path: &str) -> Result<PathBuf> {
        let route = self
            .cfg
            .routes
            .get(route_index)
            .ok_or_else(|| anyhow::anyhow!("Route no longer exists"))?;
        let contents = crate::navigation_objects::gpx::export_route_gpx(route)?;
        let path = crate::config::expand_tilde(path);
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        std::fs::write(&path, contents).with_context(|| format!("writing {}", path.display()))?;
        self.notice(format!("Exported Route to {}", path.display()));
        Ok(path)
    }
}
