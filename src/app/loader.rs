use crate::geo::TileId;
use crate::map::textures::{TextureCache, TileKey};
use crate::sources::downloader::{Downloader, TileRequest, TileResponse};
use crate::sources::{ModeSwitch, SourceDef};
use anyhow::Result;
use crossbeam_channel::{Receiver, Sender};
use eframe::egui::Context;
use std::collections::HashSet;
use std::path::Path;

/// The UI side of the download pipeline: deduplicates requests, tracks what is
/// in flight or has failed, and turns arrived tiles into textures.
pub struct Loader {
    requests: Sender<TileRequest>,
    responses: Receiver<TileResponse>,
    source_ids: Vec<String>,
    pending: HashSet<TileKey>,
    pub failed: HashSet<TileKey>,
    pub from_network: u64,
    pub from_cache: u64,
    pub downloaded_bytes: u64,
    pub failures: u64,
    pub last_error: Option<String>,
}

impl Loader {
    pub fn spawn(sources: Arc<Vec<SourceDef>>, cache_dir: &Path, workers: usize, mode: ModeSwitch) -> Result<Self> {
        let dl = Downloader::spawn(sources.clone(), cache_dir, workers, mode)?;
        Ok(Self {
            requests: dl.requests,
            responses: dl.responses,
            source_ids: sources.iter().map(|s| s.id.clone()).collect(),
            pending: HashSet::new(),
            failed: HashSet::new(),
            from_network: 0,
            from_cache: 0,
            downloaded_bytes: 0,
            failures: 0,
            last_error: None,
        })
    }

    /// Queues a tile unless it is already in flight or has failed. Returns
    /// `true` when a new request was sent.
    pub fn request(&mut self, source: usize, tile: TileId) -> bool {
        let key = (source, tile);
        if self.pending.contains(&key) || self.failed.contains(&key) {
            return false;
        }
        self.pending.insert(key);
        let _ = self.requests.send(TileRequest { source, tile });
        true
    }

    /// Moves every arrived tile into the texture cache; returns how many.
    pub fn drain(&mut self, textures: &mut TextureCache, ctx: &Context) -> usize {
        let mut arrived = 0;
        while let Ok(resp) = self.responses.try_recv() {
            arrived += 1;
            let key = (resp.source, resp.tile);
            self.pending.remove(&key);
            match resp.result {
                Ok(image) => {
                    if resp.from_network {
                        self.from_network += 1;
                        self.downloaded_bytes += resp.bytes as u64;
                    } else {
                        self.from_cache += 1;
                    }
                    textures.insert(ctx, key, image);
                }
                Err(e) => {
                    self.failed.insert(key);
                    self.failures += 1;
                    self.last_error = Some(format!("{}: {e}", self.source_ids[resp.source]));
                }
            }
        }
        arrived
    }

    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    /// Forget failures so a retry can be attempted.
    pub fn reset_failures(&mut self) {
        self.failed.clear();
        self.failures = 0;
        self.last_error = None;
    }
}

use std::sync::Arc;
