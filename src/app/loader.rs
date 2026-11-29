use crate::geo::TileId;
use crate::map::textures::{TextureCache, TileKey};
use crate::sources::downloader::{Downloader, TileRequest, TileResponse};
use crate::sources::{ModeSwitch, SourceDef};
use anyhow::Result;
use crossbeam_channel::{Receiver, Sender};
use eframe::egui::Context;
use std::collections::HashSet;
use std::path::Path;

/// One tile the downloader resolved this frame.
#[derive(Debug, Clone, Copy)]
pub struct Arrival {
    pub source: usize,
    pub tile: TileId,
    pub ok: bool,
    pub bytes: u64,
}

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
        if self.failed.contains(&(source, tile)) {
            return false;
        }
        self.request_raw(source, tile)
    }

    /// Like [`request`](Self::request) but retries tiles that failed before;
    /// region downloads use it so one 404 does not abort an area.
    pub fn request_raw(&mut self, source: usize, tile: TileId) -> bool {
        let key = (source, tile);
        if self.pending.contains(&key) {
            return false;
        }
        self.pending.insert(key);
        let _ = self.requests.send(TileRequest { source, tile });
        true
    }

    /// Moves every arrived tile into the texture cache; returns the arrivals
    /// so region jobs can count them.
    pub fn drain(&mut self, textures: &mut TextureCache, ctx: &Context) -> Vec<Arrival> {
        let mut arrived = Vec::new();
        while let Ok(resp) = self.responses.try_recv() {
            let key = (resp.source, resp.tile);
            arrived.push(Arrival { source: resp.source, tile: resp.tile, ok: resp.result.is_ok(), bytes: resp.bytes as u64 });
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
