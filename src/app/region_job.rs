use crate::geo::TileId;
use crate::map::selection::Selection;
use std::time::Instant;

/// Requests in flight per region download; keeps the HTTP workers busy
/// without queuing a million tiles ahead of time.
pub const IN_FLIGHT_LIMIT: u64 = 48;

/// Downloads every tile of a selection over a chosen set of zoom levels into
/// the cache. The UI loop feeds requests in bounded batches and reports
/// arrivals back. Zooms need not be contiguous (SAS.Planet's per-level
/// checklist); they are sorted, de-duplicated and processed in order.
pub struct RegionJob {
    pub source: usize,
    pub selection: Selection,
    /// Zoom levels to fetch, ascending.
    pub zooms: Vec<u8>,
    pub total: u64,
    pub fed: u64,
    pub done: u64,
    pub failed: u64,
    pub bytes: u64,
    pub cancel: bool,
    pub started: Instant,
    zi: usize,
    x: u32,
    y: u32,
    range: (u32, u32, u32, u32),
}

impl RegionJob {
    pub fn new(source: usize, selection: Selection, zooms: Vec<u8>) -> Self {
        let zooms = normalize_zooms(zooms);
        let total = selection.tile_count(&zooms);
        let first = zooms.first().copied().unwrap_or(1);
        let range = selection.tile_range(first);
        Self {
            source,
            selection,
            zooms,
            total,
            fed: 0,
            done: 0,
            failed: 0,
            bytes: 0,
            cancel: false,
            started: Instant::now(),
            zi: 0,
            x: range.0,
            y: range.1,
            range,
        }
    }

    pub fn in_flight(&self) -> u64 {
        self.fed - self.done
    }

    pub fn remaining(&self) -> u64 {
        self.total.saturating_sub(self.fed)
    }

    pub fn finished(&self) -> bool {
        self.done >= self.fed && (self.fed >= self.total || self.cancel)
    }

    pub fn progress(&self) -> f32 {
        if self.total == 0 { 1.0 } else { self.done as f32 / self.total as f32 }
    }

    pub fn tiles_per_second(&self) -> f64 {
        let secs = self.started.elapsed().as_secs_f64().max(1e-3);
        self.done as f64 / secs
    }

    /// Up to `n` tiles not yet handed to the downloader, in zoom-row order.
    /// Tiles outside the selection (e.g. inside a polygon's bounds) are skipped.
    pub fn next_batch(&mut self, n: u64) -> Vec<TileId> {
        let mut out = Vec::new();
        while (out.len() as u64) < n && self.zi < self.zooms.len() {
            let z = self.zooms[self.zi];
            let (x0, _, x1, y1) = self.range;
            let tile = TileId::new(z, self.x, self.y);
            self.advance(x0, x1, y1, z);
            if !self.selection.contains_tile(tile) {
                continue;
            }
            out.push(tile);
            self.fed += 1;
        }
        out
    }

    fn advance(&mut self, x0: u32, x1: u32, y1: u32, _z: u8) {
        self.x += 1;
        if self.x > x1 {
            self.x = x0;
            self.y += 1;
            if self.y > y1 {
                self.zi += 1;
                if self.zi < self.zooms.len() {
                    self.range = self.selection.tile_range(self.zooms[self.zi]);
                    self.x = self.range.0;
                    self.y = self.range.1;
                }
            }
        }
    }

    /// A response arrived for `tile`; counts it when it belongs to this job.
    pub fn on_response(&mut self, tile: TileId, ok: bool, bytes: u64) {
        if !self.zooms.contains(&tile.z) {
            return;
        }
        if !self.selection.contains_tile(tile) {
            return;
        }
        self.done += 1;
        if ok {
            self.bytes += bytes;
        } else {
            self.failed += 1;
        }
    }
}

/// Sorted, de-duplicated, non-empty zoom list.
pub fn normalize_zooms(mut zooms: Vec<u8>) -> Vec<u8> {
    zooms.sort_unstable();
    zooms.dedup();
    zooms
}

#[cfg(test)]
mod tests {
    use super::*;

    fn castle() -> Selection {
        Selection::new(176.13, -40.98, 176.31, -40.85)
    }

    #[test]
    fn batching_covers_everything_exactly_once() {
        let sel = castle();
        let mut job = RegionJob::new(0, sel.clone(), vec![13, 14]);
        assert_eq!(job.total, 30 + 90);
        let mut seen = Vec::new();
        while job.remaining() > 0 {
            for t in job.next_batch(2) {
                seen.push(t);
                job.on_response(t, true, 100);
            }
        }
        assert_eq!(seen.len(), 120);
        assert_eq!(seen.iter().filter(|t| t.z == 13).count(), 30);
        assert_eq!(seen.iter().filter(|t| t.z == 14).count(), 90);
        assert!(seen.iter().all(|t| sel.tile_range(t.z).0 <= t.x && t.x <= sel.tile_range(t.z).2));
        assert!(job.finished());
        assert_eq!(job.failed, 0);
        assert_eq!(job.bytes, 12_000);
    }

    #[test]
    fn sparse_zooms_are_supported() {
        let sel = castle();
        let mut job = RegionJob::new(0, sel.clone(), vec![14, 12]);
        assert_eq!(job.zooms, vec![12, 14]);
        let mut seen = Vec::new();
        while job.remaining() > 0 {
            for t in job.next_batch(7) {
                seen.push(t);
                job.on_response(t, true, 1);
            }
        }
        assert_eq!(seen.iter().filter(|t| t.z == 12).count() as u64, sel.tile_count(&[12]));
        assert_eq!(seen.iter().filter(|t| t.z == 14).count() as u64, sel.tile_count(&[14]));
        assert_eq!(job.total, sel.tile_count(&[12, 14]));
        assert!(job.finished());
    }

    #[test]
    fn responses_outside_the_selection_are_ignored() {
        let sel = castle();
        let mut job = RegionJob::new(0, sel, vec![14]);
        job.on_response(TileId::new(14, 0, 0), true, 1);
        assert_eq!(job.done, 0);
    }
}
