## Why

Every endpoint of stage 2 rests on geodesy: frame conversions, geodesic measurements and nearby search. A pure library without I/O keeps that math in one place, testable against published references and properties without a server or a database.

## What Changes

A new package, `service/packages/geodesy` (`@location-mcp/geodesy`), a pure TypeScript library:

- WGS 84 constants: the defining a and f, the derived b, e² and mean radius.
- LLH ↔ ECEF in closed form; ECEF ↔ ENU around an LLH origin, and LLH ↔ ENU through them.
- The inverse geodesic problem (distance, initial and final azimuth), the direct problem (destination and final azimuth) and geodesic polygon area and perimeter: Karney's algorithms through `geographiclib-geodesic`.
- Haversine distance with great-circle azimuths on the mean sphere; the straight chord between ECEF points.
- Unit tests against published reference values with stated tolerances, and property-based round trips with `fast-check`.
- The workspace's type checks and test scripts cover every package; the development guide names the package and where its tests live.

## Impact

- New capability: `geodesy`.
- New dependencies: `geographiclib-geodesic`, and `fast-check` for tests.
- No endpoint yet: the service starts using the package in `add-measurement-endpoints`.
