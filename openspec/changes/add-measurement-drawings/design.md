## Context

`add-map-view` built the view — scenes, renderer, controller — and the geodesic circle. This change adds geodesic paths and the scenes of the three measurement tools.

## Decisions

### Paths

`geometry/paths.ts` draws a geodesic between two points: `geodesicInverse` gives its length and initial azimuth, and `geodesicDirect` places vertices at equal steps along it, as many segments as keep each at most 100 km and at least one; the last vertex is the end point itself. Longitudes are unwrapped along the path — each vertex's longitude is the previous one's plus their difference brought into [-180, 180) — so that Leaflet draws a path across the antimeridian the short way, and the scene's bounds use the unwrapped values. Between antipodal points GeographicLib picks one of the shortest geodesics, and the drawing follows it.

### Drawings

- `measure_distance`: markers at `from` and `to` from the arguments, and the geodesic between them whatever the method: the haversine and chord measures differ from the geodesic by less than a percent, and a chord has no path on the surface. A label at the path's midpoint gives the distance and the method; the popups of the ends give the initial and final azimuths when the result has them.
- `find_destination`: markers at the origin from the arguments and at the destination from the result, and the geodesic from one to the other. The label gives the distance and the initial azimuth from the arguments, and the final azimuth from the result.
- `measure_area`: the polygon through the vertices of the arguments, each edge a path, closed back to the first vertex. A label at the center of its bounds gives the area and the perimeter. Areas read in square meters below 1 km², and in square kilometers to three decimals above.

### Tests

- `geometry/paths.ts`: every vertex lies on the geodesic, at its step's distance from the start by `geodesicInverse` within a millimeter; no segment exceeds 100 km; a path from longitude 170 to longitude -170 spans 20 degrees; a path of zero length has its two ends.
- The three scenes from fixtures: a distance with and without azimuths, a destination, an area of four vertices, and arguments missing a field.
- Integration: the three tools carry the metadata in the listing; the updated snapshots.

## Risks

- [A polygon that encloses a pole has no faithful outline on Web Mercator] → its edges are drawn unwrapped, and its label gives the measured values.
