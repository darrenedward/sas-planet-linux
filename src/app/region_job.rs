use crate::geo::TileId;
use crate::map::selection::Selection;
use std::time::Instant;

/// Requests in flight per region download; keeps the HTTP workers busy
/// without queuing a million tiles ahead of time.
pub const IN_FLIGHT_LIMIT: u64 = 48;

/// Downloads every tile of a selection over a zoom range into the cache.
/// The UI loop feeds requests in bounded batches and reports arrivals back.
pub struct RegionJob {
    pub source: usize,
    pub selection: Selection,
    pub z_min: u8,
    pub z_max: u8,
    pub total: u64,
    pub fed: u64,
    pub done: u64,
    pub failed: u64,
    pub bytes: u64,
    pub cancel: bool,
    pub started: Instant,
    z: u8,
    y: u32,
    x: u32,
    range: (u32, u32, u32, u32),
}

impl RegionJob {
    pub fn new(source: usize, selection: Selection, z_min: u8, z_max: u8) -> Self {
        let total = selection.tile_count(z_min, z_max);
        let range = selection.tile_range(z_min);
        Self {
            source,
            selection,
            z_min,
            z_max,
            total,
            fed: 0,
            done: 0,
            failed: 0,
            bytes: 0,
            cancel: false,
            started: Instant::now(),
            z: z_min,
            y: range.1,
            x: range.0,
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
        if self.total == 0 {
            1.0
        } else {
            self.done as f32 / self.total as f32
        }
    }

    pub fn tiles_per_second(&self) -> f64 {
        let secs = self.started.elapsed().as_secs_f64().max(1e-3);
        self.done as f64 / secs
    }

    /// Up to `n` tiles not yet handed to the downloader, in zoom-row order.
    pub fn next_batch(&mut self, n: u64) -> Vec<TileId> {
        let mut out = Vec::new();
        while (out.len() as u64) < n && self.z <= self.z_max {
            let (x0, _, x1, y1) = self.range;
            out.push(TileId::new(self.z, self.x, self.y));
            self.fed += 1;
            self.x += 1;
            if self.x > x1 {
                self.x = x0;
                self.y += 1;
                if self.y > y1 {
                    self.z += 1;
                    self.range = self.selection.tile_range(self.z);
                    self.x = self.range.0;
                    self.y = self.range.1;
                }
            }
        }
        out
    }

    /// A response arrived for `tile`; counts it when it belongs to this job.
    pub fn on_response(&mut self, tile: TileId, ok: bool, bytes: u64) {
        if tile.z < self.z_min || tile.z > self.z_max {
            return;
        }
        let (x0, y0, x1, y1) = self.selection.tile_range(tile.z);
        if tile.x < x0 || tile.x > x1 || tile.y < y0 || tile.y > y1 {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batching_covers_everything_exactly_once() {
        let sel = Selection::new(176.13, -40.98, 176.31, -40.85);
        let mut job = RegionJob::new(0, sel, 13, 14);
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
        assert!(seen.iter().filter(|t| t.z == 14).count() == 90);
        assert!(seen.iter().all(|t| sel.tile_range(t.z).0 <= t.x && t.x <= sel.tile_range(t.z).2));
        assert!(job.finished());
        assert_eq!(job.failed, 0);
        assert_eq!(job.bytes, 12_000);
    }

    #[test]
    fn responses_outside_the_selection_are_ignored() {
        let sel = Selection::new(176.13, -40.98, 176.31, -40.85);
        let mut job = RegionJob::new(0, sel, 14, 14);
        job.on_response(TileId::new(14, 0, 0), true, 1);
        assert_eq!(job.done, 0);
    }
}
