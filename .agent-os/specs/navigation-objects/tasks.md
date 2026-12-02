# Tasks

## Phase 1 — Personal Marks and direct-to navigation

- [x] Add editable Mark descriptions, categories, and symbols with backward-
  compatible config loading.
- [x] Add **Navigate to Mark** to the Marks manager; preserve the Mark and use
  the existing direct-to destination workflow.
- [x] Support editing and renaming existing Marks from the manager.
- [x] Remove Saved Views from the user-facing UI and map overlays while keeping
  legacy config readable and avoiding accidental data conversion.
- [x] Update the user guide and add config migration regression coverage.

## Phase 2 — Canonical navigation objects and GPX semantics

- [x] Define persisted Track, Route, and ordered Waypoint types without
  breaking existing configuration loading.
- [x] Preserve GPX object names, point order, timestamps, and the distinction
  between `<wpt>`, `<rte>/<rtept>`, and `<trk>/<trkpt>`.
- [x] Import GPX Routes and Tracks as their corresponding objects rather than
  display-only generic paths.
- [x] Add GPX export for Marks, Routes, and Tracks.
- [x] Add import/export round-trip and legacy-config regression tests.

## Phase 3 — Route planning and navigation

- [x] Add route-building mode with ordered map-click Waypoints, undo, finish,
  cancel, and remove-waypoint actions.
- [x] Allow existing Marks to be copied into Routes as Waypoints.
- [x] Add a Routes manager for create, edit, reorder, reverse, rename, and
  delete operations.
- [x] Add route activation, current-leg progress, bearing, distance, ETA, and
  completion state.

## Phase 4 — Recorded Tracks

- [x] Add explicit start/stop recording and persist separate Track sessions.
- [x] Record timestamps with positions, retain the GPS trail display
  independently, and keep at most the latest 10,000 live-recording points.
- [x] Add a Tracks manager with show/hide, rename, delete, statistics, and GPX
  export.
- [x] Add explicit Track-to-Route conversion and regression coverage.

## Phase 5 — Searchable POIs

- [x] Select and document a POI data source, including coverage, attribution,
  request limits, and the location data sent to it.
  - Decision: OpenStreetMap via the FOSSGIS Overpass API; see
    `docs/overpass-poi-source-policy.md`.
- [x] Define a source-owned POI search contract.
- [x] Add nearby/name/category search with distance and bearing.
- [x] Make **Save as Mark** explicit and test that viewing a POI does not
  silently create or modify a Mark.

## Phase 6 — GPS-started Route planning and detours

- [x] Seed a new Route from the latest fresh GPS fix when available; preserve
  manual map-click starts when no fresh fix is available.
- [x] Allow dragging a Route Waypoint to reposition it and dragging a Route leg
  to insert a detour Waypoint in order.
- [x] Keep direct-to destinations separate and clearly state that manual Route
  geometry does not calculate hazard/depth-safe paths.
- [x] Clarify in the Route builder that a Route is a plan and a Track is
  recorded GPS history.
- [x] Add route-draft regression tests and document the workflow.

## Phase 7 — Nautical Mark symbols

- [x] Add a symbol catalog for common marine Marks while retaining existing
  `pin`, `star`, and `cross` IDs.
- [x] Draw each nautical pictogram on the chart and show labeled previews in the
  Mark symbol picker.
- [x] Keep Mark category independent from symbol and preserve unknown imported
  GPX/config symbol IDs with a safe display fallback.
- [x] Add catalog/fallback regression tests and document the available symbols.

## Phase 8 — Navigation manager follow-ups

- [x] Add Track splitting and geometry simplification, preserving Track
  metadata, segment boundaries, and endpoints.
- [x] Add Route-manager GPX import/export actions while retaining the existing
  bulk import/export workflows.
- [x] Let the Marks manager add a Mark as a Waypoint to a new or existing Route
  without changing the source Mark.
- [x] Add searchable chart-local POIs using a user-loaded GeoJSON file; current
  MBTiles packs contain raster tile images, not place records.

## Phase 9 — OpenCPN navigation interchange

- [x] Import `navobj.xml` and numbered OpenCPN backups as navigation objects;
  keep route-only import semantics.
- [x] Export supported Marks, Routes, and Tracks as an OpenCPN-compatible
  `navobj.xml` backup.
- [x] Import GPX files as named, persisted, read-only layers without flattening
  their contents into editable navigation objects.
- [x] Toggle, remove, and export GPX layers; preserve normal editable GPX
  import/export alongside layer operations.
- [x] Add parser, export, persistence, and backward-compatibility tests; update
  the user guide and changelog.
