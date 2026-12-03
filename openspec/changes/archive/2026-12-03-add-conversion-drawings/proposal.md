## Why

A converted point is a position, whatever frame it is written in, and ECEF or ENU coordinates mean little to a reader until the point is on a map. A batch is many such points, and the largest batches do not fit in a result.

## What Changes

- `convert_coordinates`, `convert_points` and `convert_file` open the map.
- The view places each point at its geodetic position: from the LLH side of the conversion, or from its ECEF or ENU side converted in the view with `@location-mcp/geodesy`, an ENU point with the origin of the call or of the batch job, which is drawn too. Popups give the point in every frame the view knows.
- A batch of up to 100 points is drawn from the result. For a larger one the view reads `location://jobs/{id}/result` through the host when the host offers server resources, and otherwise names that URI.

## Impact

- `mcp-map-view` gains the conversion drawings and the large batches.
- The view makes its first request to the host: `resources/read`.
- The tool listing snapshots change for the three tools. No new dependency.
