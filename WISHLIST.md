# Wishlist

- [ ] **Map source repairs (live-audited 2026-12):** 67 of 112 sources
  (built-in + `.zmp` catalogue) failed a live tile check and are disabled
  in `src/sources/disabled.rs` until repaired. Re-run the audit any time
  with `cargo test live_sources -- --ignored --nocapture` (set
  `SAS_PLANET_MAPS_DIR` to include `.zmp` sources); re-enable a source
  only when it passes. Failure groups to work through:
  - Tile host unreachable (44 sources) — hosts appear defunct; research
    replacement endpoints or retire the sources.
  - HTTP 404 (11) — endpoints moved or retired; find current URLs.
  - HTTP 403 (3) — likely bot protection; investigate required headers.
  - HTTP 410 Gone (3) — services retired; retire or find successors.
  - HTTP 500 (2) and a redirect loop (1) — server-side breakage; monitor
    or find replacements.
  - Non-image responses (2) — endpoints return an error page instead of
    a tile (possibly scripted-source translation issues); investigate.
  - Expired embedded token (1) — Yandex tracks token from the original
    definition no longer works; needs a fresh token source or retirement.
  Also fixed from the same audit: the Global Terra DEM test source only
  serves tiles at zoom <= 5, so its `max_zoom` was corrected from 18 to 5.
- [ ] **Regional base-map coverage, generalised:** GoMap.az (Azerbaijan
  only) now has builder-maintained coverage bounds in
  `src/sources/coverage.rs` — the painter skips tiles outside them and
  the live audit probes inside them. Remaining work: derive coverage
  for other regional sources automatically (from `.zmp` parameters
  where available, otherwise extend the builder table) and apply the
  same skip/probe behaviour. Regional *overlay* sources (e.g. MTS
  coverage) are fine as-is — blank outside their region is the correct
  rendering for an overlay.

- [ ] **Official-chart catalogue coverage (builder-maintained):** The
  downloader ships only catalogues verified to serve zip-of-KAP downloads
  (NZ, Argentina, Belgium/Germany/Netherlands OSM raster). Before every
  release, run the live validation (`cargo test live_catalogues --
  --ignored`); fix broken sources, or disable them in
  `DISABLED_CHART_SOURCES` (`src/catalog.rs`) with a note here. Currently
  disabled, with the work needed to enable them:
  - Brasil RNC and US Pilot Charts ship `.tar.xz` archives — add tar/xz
    extraction to the downloader.
  - Peru RNC ships `.rar` archives — decide on RAR support (extraction
    library licensing/practicality) or find a zip source.
  - Inland ENC catalogues (e.g. Brasil) are not offered yet. Coastal
    ENC catalogues (USA All + Coast Guard districts) ARE downloadable
    into the shared chart folder for OpenCPN; rendering ENC (S-57) in
    this app is the remaining work to display them here.
  - Argentina RNC is currently served from a web.archive.org snapshot —
    monitor for a restored direct source.

- [ ] **Marine radar display (simulator-first):** Add an offline PPI radar simulator
  with a rotating sweep, range rings, and repeatable synthetic echoes so the UI
  can be developed and tested without a radar dome. Consider a real scanner
  gateway later; validating hardware compatibility and heading stabilization
  will require suitable equipment.
- [x] **OpenCPN navigation backup import/export:** Accept `navobj.xml` backups
  directly and exchange supported Marks, Routes, and Tracks.
- [x] **OpenCPN GPX layers:** Import/export layer files as named, toggleable,
  read-only groups instead of flattening their contents into editable objects.
