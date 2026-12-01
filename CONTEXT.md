# Chart navigation context

This context defines the user-facing chart objects used for saved places,
recorded movement, and planned navigation.

## Language

**Saved View**:
A named map viewport preset containing a center and zoom, optionally extended
later with the active source and layer visibility. _Avoid_: Favorite when
describing the user-facing feature.

**Mark**:
A named geographic point with explicit coordinates, created from the map,
GPS position, or entered coordinates. _Avoid_: Bookmark, Placemark in the
user-facing UI.

**Track**:
An ordered trail of recorded GPS positions from the vessel's past movement.
Track points are timestamped navigation history, not planned destinations.
_Avoid_: Route, waypoint list.

**Route**:
An ordered set of user-created waypoints intended for future planning or
navigation. A route may be activated and navigated one waypoint at a time.
_Avoid_: Track, Saved View.

**Waypoint**:
A geographic point that belongs to a route and has an order in that route. A
waypoint may originate from a Mark, but route membership makes it distinct from
an independent point of interest. _Avoid_: Track point, Saved View.
