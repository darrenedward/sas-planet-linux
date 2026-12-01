# Navigation objects: marks, views, tracks, and routes

## Problem

The application currently exposes saved map views, marks, and a live GPS trail,
but the user-facing model does not yet clearly distinguish a camera preset,
an independent point of interest, recorded movement, and a planned sequence of
navigation points. OpenCPN uses these distinctions consistently through its
Route & Mark Manager and GPX workflows.

This specification defines the vocabulary and workflows before the Rust
implementation is expanded.

## Domain model

### Saved View

A named map camera preset. It stores the map center and zoom and may later
include the active base source, visible layers, and display settings.

A Saved View has no geographic path and no navigation intent. It cannot be
converted into a route without separately creating waypoints.

Current implementation:

- Stored internally as `Config.favorites` for compatibility.
- User-facing labels are **Saved Views**.
- Saves center, latitude/longitude, and zoom.
- Can be opened or deleted from the Saved Views manager.

### Mark

A named geographic point of interest with explicit coordinates. A Mark can be
created from a map click, map center, GPS fix, or manually entered coordinates.

Marks are independent objects. They do not imply travel history or an ordered
navigation plan.

Current implementation:

- Stored internally as `Config.placemarks` for compatibility.
- User-facing labels are **Marks**.
- Supports map right-click creation, coordinate editing, jump-to, delete, and
  optional labels.
- Imported GPX waypoints and KML points currently become Marks.

### Track

An ordered record of where the vessel has travelled. Each Track Point should
preserve position and, when available, timestamp, speed, course, and related
GPS data.

A Track is historical evidence. It is not a route merely because it contains
many points. Converting a Track into a Route must be an explicit operation.

Current implementation:

- GPS recording exists as one bounded in-memory trail.
- The trail can be shown, followed, and cleared.
- It is not yet named, persisted as separate Track objects, managed, or
  exported by the application.

### Route

An ordered plan made from two or more Waypoints. A Route represents intended
future travel and may be edited, activated, deactivated, reversed, or
navigated one waypoint at a time.

Current implementation:

- Route geometry can be read from imported GPX and drawn as an imported path.
- There is no editable Route object, route builder, active-route console, or
  route persistence.

### Waypoint

A point belonging to a Route and having an order within that Route. A Mark may
be copied into a Route as a Waypoint, but the independent Mark remains a
separate object unless the user explicitly removes it.

## User-facing organization

### Toolbar

Keep the existing Places group for:

- **Saved Views**
- **Marks**

Add a Navigation group when Route and Track management is implemented:

- **Routes**
- **Tracks**
- **Start/Stop Track**
- **Active Route** or **Navigate Route**

The Compass remains in the GPS group and reports GPS course over ground unless
a true heading source is available.

### Menus

Use these labels consistently:

- **Saved Views**: Save current view; Manage Saved Views.
- **Marks**: Add Mark; Manage Marks; Show Mark Names.
- **GPS**: Show Track; Start/Stop Track; Clear Track.
- **Navigation**: Create Route; Manage Routes; Activate Route; Cancel Route.

Do not use **Favorites**, **Bookmarks**, or **Placemarks** as user-facing
names. Internal compatibility names may remain until storage migration is
complete.

### Map interactions

- Right-click **Add Mark Here** creates an independent Mark.
- **Create Route** enters route-building mode.
- Clicking the map in route-building mode adds an ordered Waypoint.
- An existing Mark may be selected as a Route Waypoint.
- Finish, cancel, undo, and remove-waypoint actions must be explicit.
- Activating a Route selects the next Waypoint and exposes route progress.

## Persistence and interchange

The target storage model should contain separate collections for:

- Saved Views
- Marks
- Tracks
- Routes and their ordered Waypoints

Existing `favorites` and `placemarks` configuration entries must remain
readable. A later migration may write canonical names while preserving old
configuration files.

GPX interchange must preserve source semantics:

- Marks and standalone waypoints use `<wpt>`.
- Route Waypoints use `<rtept>` inside `<rte>`.
- Track Points use `<trkpt>` inside `<trk>`.

Import must not silently turn Tracks into Routes or Routes into Tracks.
Export must preserve names, order, timestamps, and coordinates where available.

## Planned manager capabilities

### Saved Views manager

- List, open, rename, and delete Saved Views.
- Show center and zoom.
- Later show source and layer state.

### Marks manager

- List, add, edit, rename, open, and delete Marks.
- Show coordinates and optional descriptions/symbols.
- Add a selected Mark to a new or existing Route.

### Tracks manager

- Start and stop recording.
- Name and save a Track.
- Show/hide, open, rename, delete, and export.
- Display distance, duration, average speed, and point count.
- Split or simplify a Track.
- Convert a Track to a Route explicitly.

### Routes manager

- Create, edit, reorder, reverse, rename, and delete Routes.
- Add existing Marks or new Waypoints.
- Activate/deactivate a Route.
- Show current leg, bearing, distance, ETA, and completion state.
- Export and import GPX without changing Track semantics.

## Acceptance criteria

1. The UI never describes a Saved View as a Mark, Track, Route, or Waypoint.
2. The UI never describes a recorded Track as a Route.
3. A Mark created by right-click stores the clicked coordinates.
4. Route-building mode creates ordered Waypoints and does not mutate the
   original Marks unless the user explicitly requests it.
5. Track recording preserves historical GPS points separately from Routes.
6. GPX import/export preserves `<wpt>`, `<rte>/<rtept>`, and `<trk>/<trkpt>`
   semantics.
7. Existing Saved Views and Marks remain readable after the new model is added.

## Non-goals

- Autopilot control or sending routes to external hardware.
- Automatic land/depth-safe routing.
- AIS, weather routing, tides, or current prediction.
- Treating a Saved View as a geographic navigation object.
