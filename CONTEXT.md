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
An ordered trail of recorded GPS positions. _Avoid_: Route, waypoint list.

**Route**:
An ordered set of user-created waypoints intended for planning or navigation.
_Avoid_: Track when the points were entered manually.
