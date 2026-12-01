# Tasks

- [ ] Define canonical Rust types for Mark, Track, Route, and Waypoint without
  breaking existing configuration loading.
- [ ] Remove the Saved Views UI and decide how legacy `favorites` data is
  migrated or ignored.
- [ ] Define a POI search contract and source ownership for searchable place
  data.
- [ ] Add nearest-POI search with explicit “Save as Mark” behavior.
- [ ] Add Mark descriptions, categories, and symbols.
- [ ] Add **Navigate to Mark** from the Marks manager and mark context menu.
- [ ] Add persistent Track objects and a Track Manager.
- [ ] Add route-building mode with ordered Waypoints, undo, finish, and cancel.
- [ ] Add Routes manager and active-route progress display.
- [ ] Allow existing Marks to be copied into Routes as Waypoints.
- [ ] Preserve Track and Route distinctions during GPX import and export.
- [ ] Add explicit Track-to-Route conversion.
- [ ] Add manager and workflow regression tests for all five object types.
