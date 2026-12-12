use super::decode::decode_tile;
use super::textures::{TextureCache, TileKey};
use super::viewport::Viewport;
use crate::app::loader::Loader;
use crate::sources::{DownloadMode, SourceDef, SourceKind};
use crate::storage::PackSet;
use eframe::egui::{pos2, Color32, Pos2, Rect, Ui};
use std::collections::HashSet;

fn full_uv() -> Rect {
    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))
}

#[derive(Debug, Default, Clone, Copy)]
pub struct PaintStats {
    pub drawn: usize,
    pub fallback: usize,
    pub requested: usize,
    pub missing: usize,
}

/// Everything one frame needs to draw a tile layer.
pub struct Painter<'a> {
    pub vp: &'a Viewport,
    pub sources: &'a [SourceDef],
    pub textures: &'a mut TextureCache,
    pub loader: &'a mut Loader,
    pub packs: &'a PackSet,
    pub kap_cache: &'a mut crate::kap_render::KapRenderCache,
    /// Tiles confirmed absent from the local packs, so the packs are not
    /// queried for them again this session.
    pub not_in_packs: &'a mut HashSet<TileKey>,
    /// View ▸ "Use Maps from Lower Zooms": scale ancestors into gaps.
    pub lower_zoom_fallback: bool,
    /// Ask for missing tiles (off while painting the overview).
    pub request_missing: bool,
    /// Source-menu mode: Internet-only bypasses local packs entirely.
    pub mode: DownloadMode,
    /// Max new KAP chart textures decoded+uploaded per frame (0 = draw
    /// only already-uploaded charts, e.g. the minimap).
    pub kap_decode_budget: usize,
    /// Screen position of the viewport's top-left corner (panels offset it).
    pub origin: Pos2,
}

impl Painter<'_> {
    pub fn paint_layer(&mut self, ui: &mut Ui, source: usize, tint: Color32) -> PaintStats {
        let mut stats = PaintStats::default();
        let source_def = &self.sources[source];
        let requested_zoom = self.vp.level();
        let z = match (&source_def.kind, requested_zoom) {
            (SourceKind::VectorMap { .. }, 6 | 7) => 5,
            _ => requested_zoom.min(source_def.max_zoom),
        };
        let tiles = self.vp.visible_tile_cells(z, 64);
        for (tile, wrap_k) in tiles {
            // Regional base maps have no tiles outside their coverage:
            // skip the request instead of painting their blank tile.
            if let Some(cov) = crate::sources::coverage::coverage_for(&source_def.id) {
                if !crate::sources::coverage::tile_intersects(&cov, tile) {
                    stats.missing += 1;
                    continue;
                }
            }
            if let SourceKind::LocalKap { root, prefix } = &source_def.kind {
                let (root, prefix) = (root.clone(), prefix.clone());
                stats.drawn += crate::kap_render::paint_kap_layer(
                    self, ui, source, &root, &prefix, tint,
                );
                continue;
            }
            let key: TileKey = (source, tile);
            let rect = self
                .vp
                .tile_rect_wrapped(tile, wrap_k)
                .translate(self.origin.to_vec2());
            if let Some(tex) = self.textures.get(&key) {
                ui.painter().image(tex, rect, full_uv(), tint);
                stats.drawn += 1;
                continue;
            }
            if self.mode != DownloadMode::InternetOnly && self.load_from_pack(ui, key, rect, tint) {
                stats.drawn += 1;
                continue;
            }
            if matches!(source_def.kind, SourceKind::LocalOnly) {
                // Local-only sources never fetch: pack miss stays blank
                // (or an upscaled ancestor, below).
                if self.lower_zoom_fallback && self.paint_ancestor(ui, key, rect, tint) {
                    stats.fallback += 1;
                } else {
                    stats.missing += 1;
                }
                continue;
            }
            if self.request_missing && self.loader.request(source, tile) {
                stats.requested += 1;
            }
            if self.lower_zoom_fallback && self.paint_ancestor(ui, key, rect, tint) {
                stats.fallback += 1;
            } else {
                stats.missing += 1;
            }
        }
        stats
    }

    fn load_from_pack(&mut self, ui: &mut Ui, key: TileKey, rect: Rect, tint: Color32) -> bool {
        if self.not_in_packs.contains(&key) {
            return false;
        }
        let source_id = self.sources[key.0].id.as_str();
        match self.packs.lookup(source_id, key.1) {
            Ok(Some(bytes)) => match decode_tile(&bytes) {
                Ok(image) => {
                    let image = if matches!(
                        self.sources[key.0].kind,
                        SourceKind::CMapHighZoom { .. }
                    ) {
                        super::decode::crop_quadrant(
                            image,
                            (key.1.x % 2) as usize,
                            (key.1.y % 2) as usize,
                        )
                    } else {
                        image
                    };
                    let tex = self.textures.insert(ui.ctx(), key, image);
                    ui.painter().image(tex, rect, full_uv(), tint);
                    true
                }
                Err(e) => {
                    log::warn!(
                        "pack tile {} z{} {}/{}: {e:#}",
                        source_id,
                        key.1.z,
                        key.1.x,
                        key.1.y
                    );
                    self.not_in_packs.insert(key);
                    false
                }
            },
            Ok(None) => {
                self.not_in_packs.insert(key);
                false
            }
            Err(e) => {
                log::warn!("pack lookup for {source_id}: {e:#}");
                self.not_in_packs.insert(key);
                false
            }
        }
    }

    /// Scales the nearest already-loaded ancestor into the gap, so zooming in
    /// shows a blurred chart instead of a hole while tiles load.
    fn paint_ancestor(&mut self, ui: &Ui, key: TileKey, rect: Rect, tint: Color32) -> bool {
        for levels in 1..=4u8 {
            let Some(ancestor) = key.1.ancestor(levels) else {
                break;
            };
            let Some(tex) = self.textures.get(&(key.0, ancestor)) else {
                continue;
            };
            let n = 1u32 << levels;
            let fx = (key.1.x - ancestor.x * n) as f32 / n as f32;
            let fy = (key.1.y - ancestor.y * n) as f32 / n as f32;
            let step = 1.0 / n as f32;
            let uv = Rect::from_min_max(pos2(fx, fy), pos2(fx + step, fy + step));
            ui.painter().image(tex, rect, uv, tint);
            return true;
        }
        false
    }
}
