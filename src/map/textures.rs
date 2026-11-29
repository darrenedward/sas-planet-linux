use crate::geo::TileId;
use eframe::egui::{ColorImage, Context, TextureFilter, TextureHandle, TextureId, TextureOptions, TextureWrapMode};
use std::collections::HashMap;

pub type TileKey = (usize, TileId);

struct Entry {
    handle: TextureHandle,
    last_used: u64,
}

/// GPU textures for decoded tiles, evicting the least recently used once full.
/// Parents stay available as fallbacks while their children load.
pub struct TextureCache {
    entries: HashMap<TileKey, Entry>,
    clock: u64,
    capacity: usize,
    pub evictions: u64,
}

impl TextureCache {
    pub fn new(capacity: usize) -> Self {
        Self { entries: HashMap::with_capacity(capacity), clock: 0, capacity: capacity.max(16), evictions: 0 }
    }

    pub fn tick(&mut self) {
        self.clock = self.clock.wrapping_add(1);
    }

    pub fn get(&mut self, key: &TileKey) -> Option<TextureId> {
        let clock = self.clock;
        self.entries.get_mut(key).map(|e| {
            e.last_used = clock;
            e.handle.id()
        })
    }

    pub fn insert(&mut self, ctx: &Context, key: TileKey, image: ColorImage) -> TextureId {
        if self.entries.len() >= self.capacity {
            if let Some(oldest) = self.entries.iter().min_by_key(|(_, e)| e.last_used).map(|(k, _)| *k) {
                self.entries.remove(&oldest);
                self.evictions += 1;
            }
        }
        let options = TextureOptions {
            magnification: TextureFilter::Linear,
            minification: TextureFilter::Linear,
            wrap_mode: TextureWrapMode::ClampToEdge,
        };
        let handle = ctx.load_texture(format!("tile-{}-{}-{}", key.1.z, key.1.x, key.1.y), image, options);
        let id = handle.id();
        self.entries.insert(key, Entry { handle, last_used: self.clock });
        id
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
