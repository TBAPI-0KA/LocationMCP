## Context

The first package in `service/packages/`. The service consumes it from `add-measurement-endpoints` on; the stage design holds the cross-cutting decisions.

## Decisions

### Package

`@location-mcp/geodesy`, private, with `exports` pointing at `src/index.ts`: Bun runs and bundles TypeScript directly, so the package has no build step, and `tsc` resolves the sources through `moduleResolution: bundler`. Its `tsconfig.json` extends `tsconfig.base.json` and includes `src` and `test`. The workspace scripts grow to every member: `check:types` runs `tsc` once per project, `test:unit` and `test:integration` take each member's `test/unit` and `test/integration`.

### Types and functions

Readonly interfaces `Llh`, `Ecef` and `Enu` with the API's member names, and free functions without state:

- `WGS84`: a, f, b, e² and the mean radius R1 = (2a + b) / 3.
- `llhToEcef`, `ecefToLlh`; `ecefToEnu`, `enuToEcef`, `llhToEnu`, `enuToLlh`, each taking the origin as `Llh`.
- `geodesicInverse(from, to)` → distance, initial and final azimuth; `geodesicDirect(origin, azimuth, distance)` → point and final azimuth; `geodesicPolygon(vertices)` → area and perimeter.
- `sphericalInverse(from, to)` → haversine distance and great-circle azimuths on the mean sphere; `chordDistance(a, b)` between ECEF points.

### ECEF to LLH

A port of GeographicLib's `Geocentric` reverse transformation: Vermeille's closed form (2002) with Karney's treatment of the region inside the evolute, so every point gets finite coordinates without iteration, the Earth's center included. GeographicLib's JavaScript package carries only the geodesic classes, hence the port; GeographicLib is MIT-licensed, and the ported file carries its copyright notice. Points on the polar axis get longitude 0, and longitudes come out in [−180, 180].

Rejected: Bowring's iteration, which needs a stopping rule; Heikkinen's closed form, which breaks down near the center.

### ENU

The rotation of the ECEF difference vector by the origin's latitude and longitude; the origin's height counts. LLH ↔ ENU composes it with the ECEF conversions.

### Geodesics and polygons

`Geodesic.WGS84` from `geographiclib-geodesic`: `Inverse` and `Direct` with the standard output mask, and `Polygon(false)` for areas. GeographicLib's unsigned area of a clockwise polygon is the rest of the Earth, so the polygon is computed signed and its absolute value taken: the vertex order does not matter. GeographicLib closes the polygon itself; a repeated first vertex adds a zero-length edge.

### Azimuths

GeographicLib reports azimuths in (−180, 180]; they are mapped to [0, 360), and a value that rounds to 360 becomes 0. Coincident points get no azimuth (`undefined`), on the ellipsoid and on the sphere alike.

### Tests

Under `packages/geodesy/test/unit`, mirroring `src/`:

- References: the worked examples of EPSG Guidance Note 7-2 (IOGP publication 373-7-2) for geographic/geocentric (method 9602) and geocentric/topocentric (method 9836) conversions; a few lines of Karney's geodesic test set (GeodTest) for the inverse and direct problems; analytic cases — the octant triangle's area is one eighth of the ellipsoid's surface, quarter great circles, chords between equatorial points. Each assertion states its tolerance.
- Properties with `fast-check`: LLH → ECEF → LLH, ENU → ECEF → ENU and LLH → ENU → LLH round trips; direct then inverse; azimuths in [0, 360); polygon area under vertex rotation and reversal; finite results for inputs within ±1e9 m. Generators include the poles, longitudes across the antimeridian, and heights from −10 km to 1000 km.

## Dependencies

| Package | Why |
|---|---|
| `geographiclib-geodesic` | Karney's geodesic algorithms — inverse and direct problems, polygon areas — accurate to nanometers on the ellipsoid; ships its own type definitions |
| `fast-check` | Property-based tests of the geodesy invariants (dev dependency of the package) |
