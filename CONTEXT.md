# Chart navigation context

This context defines the user-facing chart objects used for searchable places,
personal annotations, recorded movement, and planned navigation.

## Language

**POI**:
A searchable place supplied by chart or place data, such as a fuel dock,
marina, shop, or repair facility. A POI is not a personal annotation unless
the user explicitly saves it as a Mark. _Avoid_: Mark, Bookmark.

**Mark**:
A user-created chart annotation at explicit coordinates, such as a fishing
spot, rock, reef, or other place the user wants to remember. A Mark may have a
name, description, category, and symbol; category classifies the Mark while its
symbol is a separate visual pictogram. _Avoid_: POI, Bookmark, Placemark.

**Direct-to destination**:
A temporary navigation target for one destination, created by choosing
**Navigate to Mark** or **Navigate to here**. It does not change the Mark,
Route, Track, or POI. _Avoid_: Route when there is only one destination.

**Track**:
An ordered trail of recorded GPS positions from the vessel's past movement.
Track points are timestamped navigation history, not planned destinations.
_Avoid_: Route, waypoint list.

**Route**:
An ordered set of user-created waypoints intended for future planning or
navigation. It may begin at a captured current position, and its legs are
straight segments between waypoints rather than a claim of safe-water routing.
_Avoid_: Track, direct-to destination, POI.

**Waypoint**:
A geographic point that belongs to a route and has an order in that route. A
waypoint may originate from a Mark, POI, or captured current position, but
route membership makes it distinct from an independent point of interest.
_Avoid_: Track point, POI.
