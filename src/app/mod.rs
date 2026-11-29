pub mod loader;

use crate::config::Config;
use crate::geo::mercator;
use crate::geo::LonLat;
use crate::map::painter::{PaintStats, Painter};
use crate::map::textures::{TextureCache, TileKey};
use crate::map::viewport::Viewport;
use crate::map::BACKGROUND;
use crate::sources::{self, SourceDef};
use crate::storage::PackSet;
use anyhow::Result;
use eframe::egui;
use loader::Loader;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

/// Read-only summary of one pack for the side panel.
pub struct PackInfo {
    pub label: String,
    pub source: String,
    pub zoom: Option<(u8, u8)>,
}

pub struct App {
    pub sources: Arc<Vec<SourceDef>>,
    pub packs: PackSet,
    pub pack_infos: Vec<PackInfo>,
    pub pack_problems: Vec<String>,
    pub viewport: Viewport,
    pub textures: TextureCache,
    pub loader: Loader,
    pub not_in_packs: HashSet<TileKey>,
    pub base: usize,
    pub overlays: Vec<usize>,
    pub opacity: f32,
    pub map_rect: egui::Rect,
    pub mouse: Option<LonLat>,
    pub stats: PaintStats,
    pub cache_dir: PathBuf,
}

const KEYBOARD_PAN: f32 = 120.0;

impl App {
    pub fn new(cfg: &Config) -> Result<Self> {
        let sources = Arc::new(sources::builtin_sources(cfg.navionics.options()));
        let entries: Vec<(String, PathBuf)> = cfg
            .packs
            .iter()
            .map(|p| (p.source.clone(), crate::config::expand_tilde(&p.path.to_string_lossy())))
            .collect();
        let (packs, pack_problems) = PackSet::open(&entries);
        let pack_infos = packs
            .iter()
            .map(|p| PackInfo {
                label: p.label.clone(),
                source: p.source_id.clone(),
                zoom: p.db.zoom_range().ok().flatten(),
            })
            .collect();
        let cache_dir = cfg.cache_dir();
        let loader = Loader::spawn(&sources, &cache_dir, cfg.general.workers)?;
        let base = sources
            .iter()
            .position(|s| !s.overlay && s.id == cfg.general.base_source)
            .unwrap_or(0);
        let overlays: Vec<usize> = sources
            .iter()
            .position(|s| s.id == "openseamap")
            .into_iter()
            .collect();
        let viewport = Viewport::new(LonLat::new(cfg.general.center.0, cfg.general.center.1), cfg.general.zoom);
        log::info!(
            "start: {} sources, {} packs ({} problems), cache {}",
            sources.len(),
            packs.len(),
            pack_problems.len(),
            cache_dir.display()
        );
        Ok(Self {
            sources,
            packs,
            pack_infos,
            pack_problems,
            viewport,
            textures: TextureCache::new(768),
            loader,
            not_in_packs: HashSet::new(),
            base,
            overlays,
            opacity: 0.8,
            map_rect: egui::Rect::NOTHING,
            mouse: None,
            stats: PaintStats::default(),
            cache_dir,
        })
    }

    pub fn zoom_step(&mut self, steps: f32) {
        let half = self.viewport.half();
        self.viewport.zoom_to(self.viewport.zoom + steps, egui::pos2(half.x, half.y));
    }

    pub fn toggle_overlay(&mut self, idx: usize) {
        if let Some(pos) = self.overlays.iter().position(|&o| o == idx) {
            self.overlays.remove(pos);
        } else {
            self.overlays.push(idx);
        }
    }

    /// Centre and zoom so every pack of the base source fits the window.
    pub fn fit_to_packs(&mut self) {
        let source_id = self.sources[self.base].id.clone();
        let mut bounds: Option<[f64; 4]> = None;
        for pack in self.packs.iter().filter(|p| p.source_id == source_id) {
            let Ok(meta) = pack.db.metadata() else { continue };
            let Some(b) = meta.get("bounds").and_then(|b| parse_bounds(b)) else { continue };
            bounds = Some(match bounds {
                None => b,
                Some(o) => [o[0].min(b[0]), o[1].min(b[1]), o[2].max(b[2]), o[3].max(b[3])],
            });
        }
        let Some(b) = bounds else { return };
        let (minx, miny, maxx, maxy) = (b[0], b[1], b[2], b[3]);
        let (wx0, wy0) = mercator::lonlat_to_world(LonLat::new(minx, maxy), 0);
        let (wx1, wy1) = mercator::lonlat_to_world(LonLat::new(maxx, miny), 0);
        let (w_px, h_px) = ((wx1 - wx0).max(1e-6), (wy1 - wy0).max(1e-6));
        let fit = (self.viewport.screen.x as f64 / w_px).min(self.viewport.screen.y as f64 / h_px);
        let zoom = (fit.log2() - 0.25).clamp(0.0, 22.0) as f32;
        self.viewport.set_center(LonLat::new((minx + maxx) / 2.0, (miny + maxy) / 2.0));
        let half = self.viewport.half();
        self.viewport.zoom_to(zoom, egui::pos2(half.x, half.y));
    }

    fn relative(&self, p: egui::Pos2) -> egui::Pos2 {
        let d = p - self.map_rect.min;
        egui::pos2(d.x, d.y)
    }

    fn handle_input(&mut self, ctx: &egui::Context, resp: &egui::Response) {
        if resp.dragged() {
            self.viewport.pan_by(resp.drag_delta());
        }
        let hovered = resp.hovered();
        let (scroll, pinch, pointer) =
            ctx.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta(), i.pointer.latest_pos()));
        if hovered {
            if scroll != 0.0 {
                if let Some(p) = pointer {
                    self.viewport.zoom_by(2f32.powf(scroll / 300.0), self.relative(p));
                }
            }
            if pinch != 1.0 {
                if let Some(p) = pointer {
                    self.viewport.zoom_to(self.viewport.zoom + pinch.log2(), self.relative(p));
                }
            }
        }
        if let Some(p) = pointer {
            if self.map_rect.contains(p) {
                self.mouse = Some(self.viewport.screen_to_lonlat(self.relative(p)));
            }
        }
        let keys = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals),
                i.key_pressed(egui::Key::Minus),
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
                i.key_pressed(egui::Key::Home),
            )
        });
        if keys.0 {
            self.zoom_step(1.0);
        }
        if keys.1 {
            self.zoom_step(-1.0);
        }
        if keys.2 {
            self.viewport.pan_by(egui::vec2(0.0, KEYBOARD_PAN));
        }
        if keys.3 {
            self.viewport.pan_by(egui::vec2(0.0, -KEYBOARD_PAN));
        }
        if keys.4 {
            self.viewport.pan_by(egui::vec2(KEYBOARD_PAN, 0.0));
        }
        if keys.5 {
            self.viewport.pan_by(egui::vec2(-KEYBOARD_PAN, 0.0));
        }
        if keys.6 {
            self.fit_to_packs();
        }
    }
}

fn parse_bounds(text: &str) -> Option<[f64; 4]> {
    let mut parts = text.split(',').map(|p| p.trim().parse::<f64>().ok());
    let a = parts.next()??;
    let b = parts.next()??;
    let c = parts.next()??;
    let d = parts.next()??;
    Some([a, b, c, d])
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.textures.tick();
        crate::ui::top_bar(ctx, self);
        crate::ui::side_panel(ctx, self);

        let mut map_response = None;
        egui::CentralPanel::default()
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::drag());
                self.map_rect = rect;
                self.viewport.screen = rect.size();
                ui.painter().rect_filled(rect, 0.0, BACKGROUND);
                let overlays = self.overlays.clone();
                let opacity = self.opacity;
                let base = self.base;
                let mut painter = Painter {
                    vp: &self.viewport,
                    sources: &self.sources,
                    textures: &mut self.textures,
                    loader: &mut self.loader,
                    packs: &self.packs,
                    not_in_packs: &mut self.not_in_packs,
                };
                self.stats = painter.paint_layer(ui, base, egui::Color32::WHITE);
                let tint = egui::Color32::from_white_alpha((opacity.clamp(0.0, 1.0) * 255.0) as u8);
                for overlay in overlays {
                    painter.paint_layer(ui, overlay, tint);
                }
                map_response = Some(resp);
            });

        if let Some(resp) = map_response {
            self.handle_input(ctx, &resp);
        }
        let arrived = self.loader.drain(&mut self.textures, ctx);
        crate::ui::status_bar(ctx, self);

        if self.loader.pending_len() > 0 || arrived > 0 {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
    }
}
