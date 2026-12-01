use crate::geo::TileId;
use crate::map::textures::{TextureCache, TileKey};
use crate::sources::downloader::{Downloader, TileRequest, TileResponse};
use crate::sources::{ModeSwitch, SourceDef};
use anyhow::Result;
use crossbeam_channel::{Receiver, Sender};
use eframe::egui::Context;
use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;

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
    source_labels: Vec<String>,
    pending: HashSet<TileKey>,
    pub failed: HashSet<TileKey>,
    pub from_network: u64,
    pub from_cache: u64,
    pub downloaded_bytes: u64,
    pub failures: u64,
    pub last_error: Option<String>,
    source_generations: Arc<Vec<std::sync::atomic::AtomicU64>>,
    active_source: Option<usize>,
}

impl Loader {
    pub fn spawn(sources: Arc<Vec<SourceDef>>, cache_dir: &Path, workers: usize, mode: ModeSwitch) -> Result<Self> {
        let dl = Downloader::spawn(sources.clone(), cache_dir, workers, mode)?;
        Ok(Self {
            requests: dl.requests,
            responses: dl.responses,
            source_labels: sources
                .iter()
                .map(|s| {
                    format!(
                        "{} [{}]",
                        s.name,
                        if s.overlay { "layer" } else { "base map" }
                    )
                })
                .collect(),
            pending: HashSet::new(),
            failed: HashSet::new(),
            from_network: 0,
            from_cache: 0,
            downloaded_bytes: 0,
            failures: 0,
            last_error: None,
            source_generations: dl.source_generations.clone(),
            active_source: None,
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
        let generation = self.source_generations[source].load(Ordering::Acquire);
        let _ = self.requests.send(TileRequest {
            source,
            tile,
            generation,
        });
        true
    }

    /// Make one base source authoritative for visible tile errors and cancel
    /// requests already queued for the source being left.
    pub fn set_active_source(&mut self, source: usize) {
        if self.active_source == Some(source) {
            return;
        }
        if let Some(previous) = self.active_source {
            self.source_generations[previous].fetch_add(1, Ordering::AcqRel);
            self.pending
                .retain(|(request_source, _)| *request_source != previous);
            self.failed
                .retain(|(request_source, _)| *request_source != previous);
        }
        self.active_source = Some(source);
        self.last_error = None;
        self.failures = 0;
    }

    /// Moves every arrived tile into the texture cache; returns the arrivals
    /// so region jobs can count them.
    pub fn drain(&mut self, textures: &mut TextureCache, ctx: &Context) -> Vec<Arrival> {
        let mut arrived = Vec::new();
        while let Ok(resp) = self.responses.try_recv() {
            let key = (resp.source, resp.tile);
            let current = self.source_generations[resp.source].load(Ordering::Acquire) == resp.generation;
            self.pending.remove(&key);
            if !current {
                continue;
            }
            arrived.push(Arrival { source: resp.source, tile: resp.tile, ok: resp.result.is_ok(), bytes: resp.bytes as u64 });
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
                    self.last_error = Some(format!("{}: {e}", self.source_labels[resp.source]));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crossbeam_channel::unbounded;
    use eframe::egui::Context;
    use std::sync::atomic::AtomicU64;

    fn loader_for_test(
        responses: Receiver<TileResponse>,
        source_labels: Vec<String>,
        source_generations: Arc<Vec<AtomicU64>>,
    ) -> Loader {
        let (requests, _pending_requests) = unbounded();
        Loader {
            requests,
            responses,
            source_labels,
            pending: HashSet::new(),
            failed: HashSet::new(),
            from_network: 0,
            from_cache: 0,
            downloaded_bytes: 0,
            failures: 0,
            last_error: None,
            source_generations,
            active_source: Some(0),
        }
    }

    #[test]
    fn stale_source_error_is_not_reported_after_switch() {
        let (response_tx, response_rx) = unbounded();
        let generations = Arc::new(vec![AtomicU64::new(1)]);
        response_tx
            .send(TileResponse {
                source: 0,
                tile: TileId::new(3, 1, 2),
                generation: 0,
                result: Err("HTTP 500 from old source".into()),
                from_network: true,
                bytes: 0,
            })
            .unwrap();
        let mut loader =
            loader_for_test(response_rx, vec!["Garmin [base map]".into()], generations);
        let mut textures = TextureCache::new(4);
        let arrivals = loader.drain(&mut textures, &Context::default());
        assert!(arrivals.is_empty());
        assert!(loader.last_error.is_none());
    }

    #[test]
    fn current_layer_error_identifies_its_role() {
        let (response_tx, response_rx) = unbounded();
        let generations = Arc::new(vec![AtomicU64::new(0)]);
        response_tx
            .send(TileResponse {
                source: 0,
                tile: TileId::new(3, 1, 2),
                generation: 0,
                result: Err("HTTP 500".into()),
                from_network: true,
                bytes: 0,
            })
            .unwrap();
        let mut loader = loader_for_test(response_rx, vec!["Garmin [layer]".into()], generations);
        let mut textures = TextureCache::new(4);
        loader.drain(&mut textures, &Context::default());
        assert_eq!(loader.last_error.as_deref(), Some("Garmin [layer]: HTTP 500"));
    }
}
