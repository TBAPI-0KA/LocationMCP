## Why

Measurements are lines and shapes on the Earth: the distance between two points, the path to a destination, the outline of an area. Drawn along the geodesics they were measured on, they show what the numbers mean.

## What Changes

- `measure_distance`, `find_destination` and `measure_area` open the map.
- The view draws both points of a distance and the geodesic between them; the origin and the destination of a destination and the geodesic from one to the other; and the polygon of an area with geodesic edges. Labels give what the result reports: distance and method, azimuths, area and perimeter.
- Paths are densified along the geodesic and keep their longitudes continuous across the antimeridian.

## Impact

- `mcp-map-view` gains the measurement drawings and the geodesic paths.
- The tool listing snapshots change for the three tools. No new dependency.
