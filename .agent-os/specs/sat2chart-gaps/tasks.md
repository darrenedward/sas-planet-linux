# Tasks — Sat2Chart gaps (build in order, one at a time)

## Phase 1 — MBTiles packs auto-discovery + persistence (start here)

- [ ] 1. Add a configurable packs directory (defaulting to the existing
  `~/Charts/mbtiles` convention) and scan it at startup for regular files
  matching `*.mbtiles` (non-recursive; skip `*.mbtiles-wal/-shm/-journal`
  sidecars and partial/temp files). Open each candidate read-only and
  validate the schema (`tiles`, or normalised `map`+`images`) plus
  `metadata` before registering; skip and log anything invalid.
- [ ] 2. Infer each discovered pack's `source_id` in priority order:
  explicit `[[packs]]` entry for that canonical path → filename
  (`Title.Source Name.Zmin-Zmax.mbtiles` → matching `SourceDef` name) →
  MBTiles metadata (`name`/`format`) fallback; skip and log unknowns.
- [ ] 3. Deduplicate, in this order (explicit config entries always win):
  - canonical absolute path (same file reached directly, relatively, or
    via symlink registers once);
  - `(device, inode)` from `stat` (hardlinks under different names
    register once, via the first/explicit path);
  - log registered pack count, skipped aliases, and problems.
  Byte-identical copies under different names/inodes are **not** hashed
  at startup (multi-GB files); an on-demand duplicate finder (streaming
  SHA-256 over files, reported groups only, never auto-deletes) is a
  separate later task — see Phase 8 note. Logically identical tiles in
  differently-written SQLite files are likewise not detected at startup;
  duplicate packs are harmless because `PackSet::lookup` is
  first-hit-wins per source.
- [ ] 4. Persist packs opened via *Open Offline Map* into config on save,
  so manual opens survive restart (today they are session-only).
- [ ] 5. Tests: temp-dir discovery, source inference, dedupe, TMS tile
  lookup in both `tiles` and normalised schemas.
- [ ] 6. Verify on the real folder: all 9 files in `~/Charts/mbtiles/`
  (incl. Great Barrier Island, North/South Island, Whitianga Harbour)
  register at startup and render offline in Cache-Only/pack lookup.

## Phase 2 — PMTiles export (phone pipeline)

- [ ] 7. Spike: hand-written PMTiles v3 writer vs existing Rust crate;
  pick the smallest dependency that produces spec-valid archives.
- [ ] 8. Add output-format choice (MBTiles/PMTiles) to the export request
  in `src/storage/export.rs`, reusing selection, zooms, naming, progress.
- [ ] 9. Tests: header/root-directory validity, tile count and zoom range
  parity with the MBTiles export of the same selection.
- [ ] 10. Verify with `~/Charts/pmtiles_server.py` + MapLibre test page,
  then upload one chart to the phone app via `upload_iphone.py`.

## Phase 3 — Batch chart jobs

- [ ] 11. Define a persisted chart job: title, source(s), rectangular or
  KML-polygon region, zoom range, output formats (MBTiles/PMTiles).
- [ ] 12. Run jobs sequentially from the GUI/CLI path with existing
  `ExportProgress` reporting; skip tiles already exported on re-runs.
- [ ] 13. Port the KML point-in-polygon tile filter from
  `~/Charts/rebuild_navionics.py` (reuse existing KML import in
  `src/import/` where possible) with unit tests.
- [ ] 14. Verify one job produces correctly named MBTiles + PMTiles
  side-by-side in `~/Charts/mbtiles/` and `~/Charts/pmtiles/`, and that
  in OpenCPN each MBTiles output appears as its own pink/purple Chart Bar
  piano key at the correct scale position (by maxzoom), with hover
  coverage highlight matching `bounds` and click toggling visibility.

## Phase 4 — Depth tinting on export (Sat2Chart `Add_Depths`)

- [ ] 15. Identify the depth source available locally (legacy `t.d` column
  semantics vs GEBCO GeoTIFF) against `Add_Depths.rex` behaviour; record
  the chosen source and colour/depth ramp.
- [ ] 16. Apply depth tinting at export time only (source cache untouched),
  with depth range/ramp options in the export request.
- [ ] 17. Tests: pixel-level tint assertions on synthetic tiles; verify
  tinted output visually in OpenCPN and on the phone.

## Phase 5 — Legacy sqlitedb cache converter (Rust port of rebuild_navionics.py)

- [ ] 18. Read `cache_sqlite` blocks (`zNN/<x>/<y>/*.sqlitedb`, table
  `t(x,y,v,c,s,h,d,b)`), apply SAS zoom − 1 and TMS row flip, filter by
  bounds/KML region, stream into MBTiles/PMTiles writers with progress
  and `--dry-run` tile counting.
- [ ] 19. Verify tile-set equality (zoom/x/y + blob hashes) against the
  Python script's output for one small region/zoom before retiring it.

## Phase 6 — Optional: KAP/BSB export (defer unless a BSB-only plotter needs it)

- [ ] 20. Stitch selection at one zoom to a single image; write BSB header
  with WGS-84 calibration corners, datum and chart metadata.
- [ ] 21. Verify OpenCPN loads and quilts the KAP against the MBTiles
  charts in `~/Charts/BSB_ROOT/`.

## Phase 7 — Optional: Landsat 7/8 import (defer)

- [ ] 22. Spike GeoTIFF handling (pure-Rust decode vs system
  `gdal_translate` subprocess) against `Landsat2mbtiles.rex` band
  combinations; georeference via the file's own CRS/transform.
- [ ] 23. Emit MBTiles/PMTiles like Phase 2/3 outputs; verify bounds and
  a spot-checked tile against a known Landsat scene.

## Phase 8 — Optional: chart utilities (defer)

- [ ] 24. Merge multiple MBTiles into one (bounds/zoom union, tile
  precedence options), following `Merge_Mbtiles.rex`.
- [ ] 25. List/inventory chart files in the packs/charts folders
  (name, bounds, zooms, size, format) and edit MBTiles metadata safely.
  Include an on-demand duplicate finder: streaming SHA-256 groups over
  `*.mbtiles` files, report-only (never delete/rename automatically),
  flagging same-content/different-name copies for manual cleanup.
