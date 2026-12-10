# Sat2Chart gaps for sas-planet-rs

## Background

Sat2Chart (Paul Higgins, formerly GE2KAP; Windows/ooRexx, installer
`Sat2Chart.V19.0.3.0.exe`) sits downstream of SAS.Planet: SAS.Planet downloads
tile caches, Sat2Chart packages them into georeferenced charts (MBTiles/KAP)
for plotters such as OpenCPN. The reference Rexx sources were extracted from
the installer MSI (`Sat2Chart.rex`, `Common_Routines.rex`, `Add_Depths.rex`,
`Landsat2mbtiles.rex`, `Merge_Mbtiles.rex`, cache converters) and reviewed
with REA CLI (`rea inspect-artifact`, Evidence `ev_580a217c…`).

## Current state of sas-planet-rs (verified 2026-12-10)

- Download cache is per-source MBTiles-format SQLite DBs under
  `~/.cache/sas-planet/` (`sources/downloader.rs`).
- Selection → MBTiles export already works (`src/storage/export.rs`,
  `src/storage/mbtiles.rs`), using SAS.Planet naming
  `Title.Source.Zmin-Zmax.mbtiles`. `~/Charts/mbtiles/` holds 51 GB of outputs.
- Existing external MBTiles work offline as read-only "packs"
  (`src/storage/mod.rs`, consulted before network in `src/map/painter.rs`),
  but registration is manual only: `[[packs]]` in
  `~/.config/sas-planet/config.toml` (5 of 9 files in `~/Charts/mbtiles/`
  registered) or session-only *Open Offline Map*
  (`src/app/operations.rs`). No folder auto-discovery, no persistence.
- No PMTiles writer (phone pipeline uses an external converter;
  `~/Charts/pmtiles/` 2.7 GB fed to the iPhone app via SMB,
  `~/Charts/upload_iphone.py`). No KAP/BSB code in `src/`.
- Legacy Windows `cache_sqlite` Navionics blocks
  (`~/Charts/sasplanet-cache/navionics-caches/…/zNN/x/y/*.sqlitedb`,
  table `t(x,y,v,c,s,h,d,b)`) are converted by
  `~/Charts/rebuild_navionics.py` (SAS zoom = slippy zoom + 1, TMS row flip).

## Target pipelines

- OpenCPN (desktop): `.mbtiles` import. In OpenCPN's Chart Bar
  ("piano keys" above the status bar), each MBTiles set appears as a
  pink/purple key ordered by the scale of its largest (maxzoom) image;
  keys are clicked to toggle that set's visibility, hover highlights its
  coverage, and multiple sets render smallest-to-largest scale above the
  RNC/ENC quilt. Correct `name`/`bounds`/`minzoom`/`maxzoom` metadata and
  one file per area+source+zoom-range are therefore acceptance criteria:
  each output must appear as its own correctly placed piano key.
- Phone app (iPhone SMB Documents): `.pmtiles` import.
- Optional/legacy: `.kap`/BSB only if a BSB-only plotter is required.

## Principles

- Do not build a standalone Sat2Chart GUI clone; port only the missing
  capabilities into sas-planet-rs (`src/storage/` and export workflow).
- Never modify source caches on import/export; depth tinting and packaging
  happen on export copies.
- Keep the SAS.Planet export file naming and MBTiles metadata conventions.
- Every pack/chart output must be verifiable in its target app
  (OpenCPN import, `pmtiles_server.py` + MapLibre test page) and by
  tile-count/metadata queries.

## Explicitly out of scope

Keyboard-driving SAS.Planet automation, ooRexx/GDAL-2.4 dependencies, the
Windows ooDialog GUI and viewers, NordVPN switching, removal/shortcut tools.
