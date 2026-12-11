# Wishlist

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
  - Inland ENC catalogues (e.g. Brasil) are S-57 vector charts — needs
    ENC rendering in the app before enabling.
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
